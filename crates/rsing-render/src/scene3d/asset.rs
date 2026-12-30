use glam::{Mat4, Quat, Vec3};

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}
impl Pose {
    pub fn matrix(self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }
    pub fn blend(self, other: Self, t: f32) -> Self {
        Self {
            translation: self.translation.lerp(other.translation, t),
            rotation: self.rotation.slerp(other.rotation, t).normalize(),
            // Collapsed (hidden) parts such as swapped expressions snap instead
            // of showing two half-sized faces during a clip transition.
            scale: if self.scale.x < 0.01 || other.scale.x < 0.01 {
                if t < 0.5 {
                    self.scale
                } else {
                    other.scale
                }
            } else {
                self.scale.lerp(other.scale, t)
            },
        }
    }
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 4],
}
pub struct Mesh {
    pub node: usize,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}
pub struct Node {
    pub name: String,
    pub parent: Option<usize>,
    pub rest: Pose,
}
pub enum Values {
    Translation(Vec<Vec3>),
    Rotation(Vec<Quat>),
    Scale(Vec<Vec3>),
}
pub struct Track {
    pub node: usize,
    pub times: Vec<f32>,
    pub values: Values,
    pub step: bool,
}
pub struct Clip {
    pub name: String,
    pub duration: f32,
    pub tracks: Vec<Track>,
}
pub struct Asset {
    pub nodes: Vec<Node>,
    pub meshes: Vec<Mesh>,
    pub clips: Vec<Clip>,
    pub order: Vec<usize>,
    pub triangles: usize,
}
fn require(ok: bool, why: &str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(why.into())
    }
}
impl Asset {
    pub fn load(bytes: &[u8]) -> Result<Self, String> {
        require(bytes.len() <= 5 * 1024 * 1024, "Model exceeds 5 MiB")?;
        let gltf = gltf::Gltf::from_slice(bytes).map_err(|e| e.to_string())?;
        let blob = gltf.blob.as_deref().ok_or("GLB binary buffer required")?;
        require(
            gltf.extensions_required().next().is_none(),
            "Required extensions unsupported",
        )?;
        require(
            gltf.nodes().count() > 0 && gltf.nodes().count() <= 48,
            "Node budget exceeded",
        )?;
        require(
            gltf.buffers().count() == 1
                && gltf.buffers().all(|b| {
                    matches!(b.source(), gltf::buffer::Source::Bin) && b.length() <= blob.len()
                }),
            "External or invalid buffer",
        )?;
        require(
            gltf.skins().next().is_none()
                && gltf.images().next().is_none()
                && gltf.textures().next().is_none(),
            "Skins and textures unsupported",
        )?;
        // Readers assume valid ranges. Bound allocation counts and every byte range first.
        for view in gltf.views() {
            require(
                view.offset()
                    .checked_add(view.length())
                    .is_some_and(|end| end <= blob.len()),
                "Buffer view out of bounds",
            )?;
        }
        for a in gltf.accessors() {
            require(
                a.sparse().is_none() && a.count() > 0 && a.count() <= 60000,
                "Unsupported accessor or count",
            )?;
            let v = a.view().ok_or("Accessor has no view")?;
            let stride = v.stride().unwrap_or(a.size());
            let end = a
                .offset()
                .checked_add(
                    (a.count() - 1)
                        .checked_mul(stride)
                        .ok_or("Accessor overflow")?,
                )
                .and_then(|n| n.checked_add(a.size()));
            require(
                stride >= a.size() && end.is_some_and(|e| e <= v.length()),
                "Accessor out of bounds",
            )?;
        }
        let mut nodes = Vec::new();
        for n in gltf.nodes() {
            require(n.skin().is_none(), "Skin unsupported")?;
            let (t, r, s) = n.transform().decomposed();
            let rotation = Quat::from_array(r);
            require(
                t.iter()
                    .chain(s.iter())
                    .chain(r.iter())
                    .all(|v| v.is_finite())
                    && rotation.length() > 0.99
                    && rotation.length() < 1.01
                    && s.iter().all(|v| *v > 0.0001)
                    && (s[0] - s[1]).abs() < 0.0001
                    && (s[1] - s[2]).abs() < 0.0001,
                "Invalid node transform",
            )?;
            nodes.push(Node {
                name: n.name().unwrap_or("node").into(),
                parent: None,
                rest: Pose {
                    translation: Vec3::from(t),
                    rotation: rotation.normalize(),
                    scale: Vec3::from(s),
                },
            });
        }
        for n in gltf.nodes() {
            for c in n.children() {
                require(nodes[c.index()].parent.is_none(), "Multiple parents")?;
                nodes[c.index()].parent = Some(n.index());
            }
        }
        let mut order = Vec::new();
        while order.len() < nodes.len() {
            let before = order.len();
            for (i, n) in nodes.iter().enumerate() {
                if !order.contains(&i) && n.parent.is_none_or(|p| order.contains(&p)) {
                    order.push(i);
                }
            }
            require(order.len() > before, "Cyclic hierarchy")?;
        }
        require(gltf.scenes().count() == 1, "Exactly one scene required")?;
        let roots: Vec<_> = gltf
            .scenes()
            .next()
            .unwrap()
            .nodes()
            .map(|n| n.index())
            .collect();
        require(
            nodes
                .iter()
                .enumerate()
                .all(|(i, n)| n.parent.is_some() || roots.contains(&i))
                && roots.iter().all(|i| nodes[*i].parent.is_none()),
            "Scene roots do not cover hierarchy",
        )?;
        let mut meshes = Vec::new();
        let mut triangles = 0;
        let mut vertex_count = 0;
        for n in gltf.nodes() {
            if let Some(mesh) = n.mesh() {
                for p in mesh.primitives() {
                    require(
                        p.mode() == gltf::mesh::Mode::Triangles
                            && p.morph_targets().next().is_none(),
                        "Only rigid triangles supported",
                    )?;
                    require(meshes.len() < 32, "Primitive budget exceeded")?;
                    require(
                        p.material().alpha_mode() == gltf::material::AlphaMode::Opaque,
                        "Transparent model materials unsupported",
                    )?;
                    let reader = p.reader(|_| Some(blob));
                    let positions: Vec<_> = reader
                        .read_positions()
                        .ok_or("Missing positions")?
                        .collect();
                    vertex_count += positions.len();
                    require(vertex_count <= 60000, "Vertex budget exceeded")?;
                    let normals: Vec<_> = reader.read_normals().ok_or("Missing normals")?.collect();
                    let factor = p.material().pbr_metallic_roughness().base_color_factor();
                    let colors: Vec<_> = reader
                        .read_colors(0)
                        .map(|c| c.into_rgba_f32().collect())
                        .unwrap_or_else(|| vec![[1.; 4]; positions.len()]);
                    require(
                        positions.len() == normals.len() && colors.len() == positions.len(),
                        "Attribute length mismatch",
                    )?;
                    let indices: Vec<_> = reader
                        .read_indices()
                        .ok_or("Missing indices")?
                        .into_u32()
                        .collect();
                    require(
                        indices.len() % 3 == 0
                            && indices.iter().all(|i| (*i as usize) < positions.len()),
                        "Invalid triangle indices",
                    )?;
                    triangles += indices.len() / 3;
                    require(triangles <= 24000, "Triangle budget exceeded")?;
                    let mut vertices = Vec::with_capacity(positions.len());
                    for ((position, normal), mut color) in
                        positions.into_iter().zip(normals).zip(colors)
                    {
                        for i in 0..4 {
                            color[i] *= factor[i];
                        }
                        require(
                            position
                                .iter()
                                .chain(normal.iter())
                                .chain(color.iter())
                                .all(|v| v.is_finite())
                                && Vec3::from(normal).length_squared() > 0.01,
                            "Invalid vertex",
                        )?;
                        vertices.push(Vertex {
                            position,
                            normal,
                            color,
                        });
                    }
                    meshes.push(Mesh {
                        node: n.index(),
                        vertices,
                        indices,
                    });
                }
            }
        }
        require(!meshes.is_empty(), "No meshes")?;
        require(gltf.animations().count() <= 24, "Animation budget exceeded")?;
        let mut clips = Vec::new();
        for a in gltf.animations() {
            let mut tracks = Vec::new();
            let mut targets = std::collections::HashSet::new();
            let mut duration = 0_f32;
            for c in a.channels() {
                require(tracks.len() < 144, "Track budget exceeded")?;
                require(
                    targets.insert((c.target().node().index(), c.target().property() as u8)),
                    "Duplicate animation target",
                )?;
                let interpolation = c.sampler().interpolation();
                require(
                    interpolation != gltf::animation::Interpolation::CubicSpline,
                    "Cubic tracks unsupported",
                )?;
                let reader = c.reader(|_| Some(blob));
                let times: Vec<_> = reader
                    .read_inputs()
                    .ok_or("Missing animation times")?
                    .collect();
                require(
                    times.len() <= 4096
                        && times.iter().all(|t| t.is_finite() && *t >= 0. && *t <= 60.)
                        && times.windows(2).all(|v| v[0] < v[1]),
                    "Invalid animation times",
                )?;
                let end = *times.last().ok_or("Empty animation")?;
                duration = duration.max(end);
                use gltf::animation::util::ReadOutputs;
                let values = match reader.read_outputs().ok_or("Missing animation values")? {
                    ReadOutputs::Translations(v) => {
                        Values::Translation(v.map(Vec3::from).collect())
                    }
                    ReadOutputs::Scales(v) => Values::Scale(v.map(Vec3::from).collect()),
                    ReadOutputs::Rotations(v) => {
                        Values::Rotation(v.into_f32().map(Quat::from_array).collect())
                    }
                    _ => return Err("Morph tracks unsupported".into()),
                };
                let valid = match &values {
                    Values::Translation(v) => {
                        v.len() == times.len() && v.iter().all(|v| v.is_finite())
                    }
                    Values::Scale(v) => {
                        v.len() == times.len()
                            && v.iter().all(|v| {
                                v.is_finite()
                                    && v.min_element() > 0.0001
                                    && (v.max_element() - v.min_element()).abs() < 0.0001
                            })
                    }
                    Values::Rotation(v) => {
                        v.len() == times.len()
                            && v.iter()
                                .all(|v| v.is_finite() && (v.length() - 1.).abs() < 0.01)
                    }
                };
                require(valid, "Invalid animation values")?;
                tracks.push(Track {
                    node: c.target().node().index(),
                    times,
                    values,
                    step: interpolation == gltf::animation::Interpolation::Step,
                });
            }
            require(duration > 0., "Empty clip")?;
            clips.push(Clip {
                name: a.name().unwrap_or("clip").into(),
                duration,
                tracks,
            });
        }
        Ok(Self {
            nodes,
            meshes,
            clips,
            order,
            triangles,
        })
    }
    pub fn sample(&self, clip: usize, time: f32) -> Vec<Pose> {
        let mut poses: Vec<_> = self.nodes.iter().map(|n| n.rest).collect();
        if let Some(clip) = self.clips.get(clip) {
            for track in &clip.tracks {
                let upper = track
                    .times
                    .partition_point(|t| *t <= time)
                    .min(track.times.len() - 1);
                let lower = upper.saturating_sub(1);
                let span = track.times[upper] - track.times[lower];
                let t = if span > 0. && !track.step {
                    ((time - track.times[lower]) / span).clamp(0., 1.)
                } else {
                    0.
                };
                let lower = if track.step && time >= track.times[upper] {
                    upper
                } else {
                    lower
                };
                let pose = &mut poses[track.node];
                match &track.values {
                    Values::Translation(v) => pose.translation = v[lower].lerp(v[upper], t),
                    Values::Scale(v) => pose.scale = v[lower].lerp(v[upper], t),
                    Values::Rotation(v) => {
                        pose.rotation = v[lower]
                            .normalize()
                            .slerp(v[upper].normalize(), t)
                            .normalize()
                    }
                }
            }
        }
        poses
    }
    pub fn world(&self, poses: &[Pose]) -> Vec<Mat4> {
        let mut world = vec![Mat4::IDENTITY; self.nodes.len()];
        for &i in &self.order {
            let local = poses[i].matrix();
            world[i] = self.nodes[i].parent.map_or(local, |p| world[p] * local);
        }
        world
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const MODEL: &[u8] = include_bytes!("../../../../assets/models/plush_dragon/dragon.glb");
    fn altered(change: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
        let size = u32::from_le_bytes(MODEL[12..16].try_into().unwrap()) as usize;
        let mut json: serde_json::Value = serde_json::from_slice(&MODEL[20..20 + size]).unwrap();
        change(&mut json);
        let mut raw = serde_json::to_vec(&json).unwrap();
        while !raw.len().is_multiple_of(4) {
            raw.push(b' ');
        }
        let tail = &MODEL[20 + size..];
        let length = 20 + raw.len() + tail.len();
        let mut bytes = Vec::new();
        for word in [0x46546c67, 2, length as u32, raw.len() as u32, 0x4e4f534a] {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
        bytes.extend(raw);
        bytes.extend(tail);
        bytes
    }
    #[test]
    fn rejects_cycles_external_buffers_and_bad_ranges() {
        for bad in [
            altered(|j| {
                j["nodes"][0]["children"]
                    .as_array_mut()
                    .unwrap()
                    .push(0.into())
            }),
            altered(|j| j["buffers"][0]["uri"] = "https://example.invalid/asset".into()),
            altered(|j| j["accessors"][0]["count"] = 999999.into()),
            altered(|j| j["bufferViews"][0]["byteOffset"] = 99999999.into()),
            altered(|j| j["animations"][0]["samplers"][0]["interpolation"] = "CUBICSPLINE".into()),
        ] {
            assert!(Asset::load(&bad).is_err());
        }
    }
    #[test]
    fn ground_clearance_and_pose_bounds() {
        let a = Asset::load(MODEL).unwrap();
        for (clip, c) in a.clips.iter().enumerate() {
            for frame in 0..49 {
                let w = a.world(&a.sample(clip, c.duration * frame as f32 / 48.));
                let mut bottom = f32::INFINITY;
                for m in &a.meshes {
                    for v in &m.vertices {
                        let p = w[m.node].transform_point3(Vec3::from(v.position));
                        assert!(p.is_finite() && p.length() < 10.);
                        bottom = bottom.min(p.y);
                    }
                }
                assert!(
                    bottom >= -0.025,
                    "{} frame {frame}: below ground {bottom}",
                    c.name
                );
            }
        }
    }
    /// Canti performs upright toward the audience: head over hips over feet, both
    /// eyes on the front of the head, and a mouth that opens wide while singing.
    #[test]
    fn canti_stands_upright_and_sings_toward_the_audience() {
        let a = Asset::load(MODEL).unwrap();
        let node = |name: &str| a.nodes.iter().position(|n| n.name == name).unwrap();
        let clip = |name: &str| a.clips.iter().position(|c| c.name == name).unwrap();
        let points = |world: &[Mat4], name: &str| -> Vec<Vec3> {
            let n = node(name);
            a.meshes
                .iter()
                .filter(|m| m.node == n)
                .flat_map(|m| &m.vertices)
                .map(|v| world[n].transform_point3(Vec3::from(v.position)))
                .collect()
        };
        let lowest = |p: &[Vec3]| p.iter().map(|v| v.y).fold(f32::INFINITY, f32::min);
        let highest = |p: &[Vec3]| p.iter().map(|v| v.y).fold(f32::NEG_INFINITY, f32::max);
        let world = a.world(&a.sample(clip("idle"), 0.));
        let head = points(&world, "head");
        let body = points(&world, "body");
        assert!(highest(&head) > 3.8 && lowest(&head) > 1.7, "head on top");
        assert!(lowest(&body) > 0.2, "standing on his legs");
        for side in ["left", "right"] {
            assert!(lowest(&points(&world, &format!("back_{side}"))) < 0.02);
            assert!(lowest(&points(&world, &format!("front_{side}"))) > 0.6);
        }
        // He faces -X: seen from the front, both eyes lie inside the head outline.
        let eyes = points(&world, "face_open");
        let head_half = head.iter().map(|v| v.z.abs()).fold(0., f32::max);
        let eye_half = eyes.iter().map(|v| v.z.abs()).fold(0., f32::max);
        assert!(eyes.iter().any(|v| v.z > 0.) && eyes.iter().any(|v| v.z < 0.));
        assert!(eye_half < head_half * 0.75, "eyes face forward");
        // One wide note per beat into the microphone.
        let gape = |t: f32| {
            let (_, angle) = a.sample(clip("bob"), t)[node("jaw")]
                .rotation
                .to_axis_angle();
            angle
        };
        assert!(gape(0.) < 0.25 && gape(0.25) > 0.5, "wide singing mouth");
        // Twice in one loop: `preview_bob_phase` counts on that.
        assert!(gape(0.5) < 0.25 && gape(0.75) > 0.5, "a second bounce");
        let world = a.world(&a.sample(clip("bob"), 0.25));
        let mouth = world[node("mouth_socket")].transform_point3(Vec3::ZERO);
        let nearest = points(&world, "prop_mic")
            .iter()
            .map(|p| p.distance(mouth))
            .fold(f32::INFINITY, f32::min);
        assert!(nearest < 0.5, "microphone at the mouth: {nearest}");
    }
    /// Every closed shell faces outward and its normals agree. An inside-out eye
    /// or cheek is lit from the wrong side (gray gloss, rim-colored blush).
    #[test]
    fn closed_shells_face_outward() {
        use std::collections::HashMap;
        let a = Asset::load(MODEL).unwrap();
        let mut closed = 0;
        for m in &a.meshes {
            // Weld vertices that were duplicated at material boundaries.
            let mut ids = HashMap::new();
            let welded: Vec<usize> = m
                .vertices
                .iter()
                .map(|v| {
                    let next = ids.len();
                    *ids.entry(v.position.map(f32::to_bits)).or_insert(next)
                })
                .collect();
            let mut shell: Vec<usize> = (0..ids.len()).collect();
            fn root(shell: &mut [usize], mut i: usize) -> usize {
                while shell[i] != i {
                    shell[i] = shell[shell[i]];
                    i = shell[i];
                }
                i
            }
            for t in m.indices.chunks_exact(3) {
                let [x, y, z] = [t[0], t[1], t[2]].map(|i| root(&mut shell, welded[i as usize]));
                shell[y] = x;
                let z = root(&mut shell, z);
                shell[z] = root(&mut shell, x);
            }
            // Per shell: signed volume, edge balance and normal agreement.
            let mut volume: HashMap<usize, f32> = HashMap::new();
            let mut agreement: HashMap<usize, f32> = HashMap::new();
            let mut edges: HashMap<(usize, usize), (usize, i32)> = HashMap::new();
            let mut origin: HashMap<usize, Vec3> = HashMap::new();
            for t in m.indices.chunks_exact(3) {
                let v = [t[0], t[1], t[2]].map(|i| &m.vertices[i as usize]);
                let w = [t[0], t[1], t[2]].map(|i| welded[i as usize]);
                let id = root(&mut shell, w[0]);
                let [p, q, r] = v.map(|v| Vec3::from(v.position));
                let o = *origin.entry(id).or_insert(p);
                *volume.entry(id).or_default() += (p - o).dot((q - o).cross(r - o));
                let normal: Vec3 = v.iter().map(|v| Vec3::from(v.normal)).sum();
                *agreement.entry(id).or_default() += (q - p).cross(r - p).dot(normal);
                for (from, to) in [(w[0], w[1]), (w[1], w[2]), (w[2], w[0])] {
                    let edge = edges.entry((from.min(to), from.max(to))).or_insert((id, 0));
                    edge.1 += if from < to { 1 } else { -1 };
                }
            }
            let open: std::collections::HashSet<_> = edges
                .values()
                .filter(|(_, balance)| *balance != 0)
                .map(|(id, _)| *id)
                .collect();
            for (id, volume) in volume {
                let name = &a.nodes[m.node].name;
                assert!(agreement[&id] > 0., "{name}: normals oppose the faces");
                if !open.contains(&id) {
                    closed += 1;
                    assert!(volume > 0., "{name}: inside-out shell");
                }
            }
        }
        assert!(closed > 40, "only {closed} closed shells checked");
    }
    #[test]
    fn faces_star_microphone_and_costumes() {
        let a = Asset::load(MODEL).unwrap();
        let node = |name: &str| a.nodes.iter().position(|n| n.name == name).unwrap();
        let faces = ["face_open", "face_happy", "face_closed"].map(node);
        for theme in crate::BUILTIN_THEME_NAMES {
            node(&format!("costume_{theme}"));
        }
        let star = node("tail_star");
        assert!(
            a.meshes
                .iter()
                .any(|m| m.node == star && m.vertices.iter().all(|v| v.color[3] > 1.5)),
            "the star at the tail uses the emissive marker"
        );
        // Exactly one expression is shown at every sampled moment of every clip.
        for (clip, c) in a.clips.iter().enumerate() {
            for frame in 0..=96 {
                let poses = a.sample(clip, c.duration * frame as f32 / 96.);
                let shown = faces.iter().filter(|&&f| poses[f].scale.x > 0.5).count();
                let hidden = faces.iter().filter(|&&f| poses[f].scale.x < 0.01).count();
                assert!(
                    shown <= 1 && shown + hidden >= 2,
                    "{} frame {frame}",
                    c.name
                );
            }
        }
        let blink = a.clips.iter().position(|c| c.name == "idle").unwrap();
        assert!(a.sample(blink, 1.77)[faces[2]].scale.x > 0.5, "idle blinks");
        // The left paw holds the microphone unless both paws are busy or resting.
        let mic = node("prop_mic");
        for c in &a.clips {
            let clip = a.clips.iter().position(|x| x.name == c.name).unwrap();
            let shown = a.sample(clip, c.duration * 0.5)[mic].scale.x > 0.5;
            assert_eq!(
                shown,
                !["chase", "sleep", "wake", "guitar", "sad"].contains(&c.name.as_str()),
                "{}",
                c.name
            );
        }
        assert_eq!(a.nodes[mic].parent, Some(node("front_left")));
        let sleep = a.clips.iter().position(|c| c.name == "sleep").unwrap();
        assert!(
            a.sample(sleep, 3.9)[faces[2]].scale.x > 0.5,
            "eyes shut while asleep"
        );
        let sad = a.clips.iter().position(|c| c.name == "sad").unwrap();
        for (seconds, face) in [(0.5, faces[2]), (2.6, faces[0]), (4.8, faces[2])] {
            assert!(
                a.sample(sad, seconds)[face].scale.x > 0.5,
                "he looks up only while he asks: {seconds}"
            );
        }
        // Only the active theme's costume is drawn; other meshes always are.
        let costume_meshes: Vec<_> = (0..a.meshes.len())
            .filter(|&i| a.nodes[a.meshes[i].node].name.starts_with("costume_"))
            .collect();
        assert_eq!(costume_meshes.len(), crate::BUILTIN_THEME_NAMES.len());
        for theme in [
            Some("starlight"),
            Some("retro_blue"),
            Some("my_custom_theme"),
            None,
        ] {
            let drawn = costume_meshes
                .iter()
                .filter(|&&i| super::super::costume_visible(&a, i, theme))
                .count();
            let built_in = theme.is_some_and(|name| crate::BUILTIN_THEME_NAMES.contains(&name));
            assert_eq!(drawn, usize::from(built_in));
        }
        assert!(
            super::super::costume_visible(&a, a.meshes.len(), None),
            "floor"
        );
    }
}
