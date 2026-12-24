use super::{Asset, Pose};
use glam::Vec3;

#[derive(serde::Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct ClipMetadata {
    pub version: u32,
    pub socket: String,
    pub fire_start: f32,
    pub fire_end: f32,
}
impl ClipMetadata {
    pub fn load(bytes: &[u8], asset: &Asset) -> Result<Self, String> {
        let m: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        let duration = asset
            .clips
            .iter()
            .find(|c| c.name == "fire")
            .ok_or("Missing fire clip")?
            .duration;
        if m.version != 1
            || !asset.nodes.iter().any(|n| n.name == m.socket)
            || !m.fire_start.is_finite()
            || !m.fire_end.is_finite()
            || m.fire_start < 0.
            || m.fire_start >= m.fire_end
            || m.fire_end > duration
        {
            return Err("Invalid fire metadata".into());
        }
        Ok(m)
    }
}
#[derive(Clone)]
pub struct Particle {
    pub position: Vec3,
    pub velocity: Vec3,
    pub age: f32,
    pub lifetime: f32,
    pub size: f32,
}
pub struct Playback {
    pub clip: usize,
    pub time: f32,
    pub paused: bool,
    pub speed: f32,
    pub poses: Vec<Pose>,
    pub particles: Vec<Particle>,
    previous: Vec<Pose>,
    blend: f32,
    accumulator: f32,
    sequence: u32,
    socket: usize,
    pub metadata: ClipMetadata,
}
impl Playback {
    pub fn new(asset: &Asset, metadata: ClipMetadata) -> Self {
        let clip = asset
            .clips
            .iter()
            .position(|c| c.name == "idle")
            .unwrap_or(0);
        let poses = asset.sample(clip, 0.);
        let socket = asset
            .nodes
            .iter()
            .position(|n| n.name == metadata.socket)
            .unwrap_or(0);
        Self {
            clip,
            time: 0.,
            paused: false,
            speed: 1.,
            previous: poses.clone(),
            poses,
            particles: Vec::with_capacity(128),
            blend: 1.,
            accumulator: 0.,
            sequence: 0,
            socket,
            metadata,
        }
    }
    pub fn select(&mut self, asset: &Asset, clip: usize) {
        if clip >= asset.clips.len() {
            return;
        }
        self.previous.clone_from(&self.poses);
        self.clip = clip;
        self.time = 0.;
        self.blend = 0.;
        self.accumulator = 0.;
        self.sequence = 0;
        self.particles.clear();
        if self.paused {
            self.poses = asset.sample(clip, 0.);
            self.previous.clone_from(&self.poses);
            self.blend = 1.;
        }
    }
    pub fn advance(&mut self, asset: &Asset, delta: f32) {
        if self.paused || !delta.is_finite() {
            return;
        }
        let dt = delta.clamp(0., 0.1) * self.speed.clamp(0.25, 1.);
        self.accumulator += dt;
        // Fixed effect steps make emission stable across render rates and slow motion.
        while self.accumulator >= 1. / 120. {
            self.accumulator -= 1. / 120.;
            self.step(asset, 1. / 120.);
        }
    }
    /// Sample an externally owned presentation time (audio beat or countdown).
    /// These clips have no particles; never advance or write the source clock.
    pub fn synchronize(&mut self, asset: &Asset, seconds: f32) {
        if self.paused || !seconds.is_finite() {
            return;
        }
        let clip = &asset.clips[self.clip];
        self.time = if super::clip_loops(&clip.name) {
            seconds.rem_euclid(clip.duration)
        } else {
            seconds.clamp(0., clip.duration)
        };
        self.poses = asset.sample(self.clip, self.time);
        self.previous.clone_from(&self.poses);
        self.blend = 1.;
        self.accumulator = 0.;
        self.particles.clear();
    }
    fn step(&mut self, asset: &Asset, dt: f32) {
        let clip = &asset.clips[self.clip];
        self.time += dt;
        if self.time >= clip.duration {
            if clip.name == "sleep" {
                self.time = clip.duration;
            } else if !super::clip_loops(&clip.name) {
                let idle = asset
                    .clips
                    .iter()
                    .position(|c| c.name == "idle")
                    .unwrap_or(0);
                self.select(asset, idle);
                return;
            } else {
                self.time %= clip.duration;
            }
        }
        self.blend = (self.blend + dt / 0.2).min(1.);
        let weight = self.blend * self.blend * (3. - 2. * self.blend);
        let next = asset.sample(self.clip, self.time);
        for (i, p) in next.iter().enumerate() {
            self.poses[i] = self.previous[i].blend(*p, weight);
        }
        for p in &mut self.particles {
            p.age += dt;
            p.position += p.velocity * dt;
            p.velocity.y += dt * 0.6;
        }
        self.particles.retain(|p| p.age < p.lifetime);
        let flame = match clip.name.as_str() {
            "fire" => Some((self.metadata.fire_start, self.metadata.fire_end)),
            "sneeze" => Some((0.87, 1.04)),
            _ => None,
        };
        if flame.is_some_and(|(start, end)| self.time >= start && self.time < end) {
            self.sequence += 1;
            if self.sequence.is_multiple_of(2) && self.particles.len() < 128 {
                let transform = asset.world(&self.poses)[self.socket];
                let seed = self.sequence as f32 * 2.399963;
                let direction = transform
                    .transform_vector3(Vec3::new(-1., seed.sin() * 0.09, seed.cos() * 0.09))
                    .normalize();
                self.particles.push(Particle {
                    position: transform.transform_point3(Vec3::ZERO),
                    velocity: direction * 4.2,
                    age: 0.,
                    lifetime: 0.55,
                    size: 0.13 + 0.025 * seed.sin(),
                });
            }
        }
        if clip.name == "chase" {
            let phase = self.time / clip.duration * std::f32::consts::TAU;
            let mouth = asset.world(&self.poses)[self.socket];
            self.particles.clear();
            self.particles.push(Particle {
                position: mouth.transform_point3(Vec3::new(-0.55, 0., 0.))
                    + Vec3::Y * (0.15 + 0.12 * (phase * 3.).sin()),
                velocity: Vec3::ZERO,
                age: 0.,
                lifetime: 1.,
                size: 0.12,
            });
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn asset() -> Asset {
        Asset::load(include_bytes!(
            "../../../../assets/models/plush_dragon/dragon.glb"
        ))
        .unwrap()
    }
    fn player(a: &Asset) -> Playback {
        Playback::new(
            a,
            ClipMetadata::load(
                include_bytes!("../../../../assets/models/plush_dragon/clips.json"),
                a,
            )
            .unwrap(),
        )
    }
    #[test]
    fn bundled_asset_and_loops() {
        let a = asset();
        assert!(a.triangles <= 22000);
        assert_eq!(a.clips.len(), super::super::CLIPS.len());
        for (i, c) in a
            .clips
            .iter()
            .enumerate()
            .filter(|(_, c)| super::super::clip_loops(&c.name))
        {
            let start = a.sample(i, 0.);
            let end = a.sample(i, c.duration);
            for (s, e) in start.iter().zip(end) {
                assert!((s.translation - e.translation).length() < 1e-4);
                assert!(s.rotation.dot(e.rotation).abs() > 0.9999);
            }
        }
    }
    #[test]
    fn expressions_finish_hold_sleep_and_keep_effects_bounded() {
        let a = asset();
        for name in super::super::CLIPS {
            let clip = a.clips.iter().position(|c| c.name == name).unwrap();
            let mut p = player(&a);
            p.select(&a, clip);
            let mut peak = 0;
            for _ in 0..((a.clips[clip].duration + 0.5) * 120.) as usize {
                p.advance(&a, 1. / 120.);
                peak = peak.max(p.particles.len());
                assert!(p.particles.len() <= 128);
            }
            if name == "sleep" {
                assert_eq!(p.clip, clip);
                assert_eq!(p.time, a.clips[clip].duration);
            } else if !super::super::clip_loops(name) {
                assert_eq!(a.clips[p.clip].name, "idle", "{name}");
            }
            assert_eq!(
                peak > 0,
                matches!(name, "fire" | "sneeze" | "chase"),
                "{name}"
            );
            p.select(&a, 0);
            assert!(p.particles.is_empty());
        }
    }

    #[test]
    fn synchronized_pose_reads_exact_external_time_and_handles_seeks() {
        let a = asset();
        let mut p = player(&a);
        let bob = a.clips.iter().position(|c| c.name == "bob").unwrap();
        p.select(&a, bob);
        for time in [0.1, 0.8, 0.2, 5.25] {
            p.synchronize(&a, time);
            let expected = a.sample(bob, time % 1.);
            assert_eq!(p.poses[0].translation, expected[0].translation);
            assert!(p.particles.is_empty());
        }
        let held = p.time;
        p.paused = true;
        p.synchronize(&a, 0.7);
        assert_eq!(p.time, held);
    }
    #[test]
    fn walking_feet_swing_toward_the_head_and_push_back_on_the_ground() {
        let a = asset();
        let walk = a.clips.iter().position(|c| c.name == "walk").unwrap();
        let duration = a.clips[walk].duration;
        for name in ["back_left", "back_right"] {
            let node = a.nodes.iter().position(|n| n.name == name).unwrap();
            let mesh = a.meshes.iter().find(|m| m.node == node).unwrap();
            let foot = mesh
                .vertices
                .iter()
                .min_by(|a, b| a.position[1].total_cmp(&b.position[1]))
                .unwrap();
            let sample = |fraction| {
                let world = a.world(&a.sample(walk, duration * fraction));
                let floor = mesh
                    .vertices
                    .iter()
                    .map(|v| world[node].transform_point3(Vec3::from(v.position)).y)
                    .fold(f32::INFINITY, f32::min);
                (
                    world[node].transform_point3(Vec3::from(foot.position)),
                    floor,
                )
            };
            // Two legs alternate. Head is -X: lifted feet reach toward it;
            // planted feet push toward +X relative to the forward-moving body.
            let (stance, swing) = if name == "back_left" {
                ([0.375, 0.625], [0.875, 0.125])
            } else {
                ([0.875, 0.125], [0.375, 0.625])
            };
            let (start, floor_start) = sample(stance[0]);
            let (end, floor_end) = sample(stance[1]);
            assert!(end.x > start.x + 0.05, "{name}: backward ground stroke");
            assert!(
                (floor_start - 0.005).abs() < 0.002,
                "{name}: ground contact"
            );
            assert!((floor_end - 0.005).abs() < 0.002, "{name}: ground contact");
            let (start, floor_start) = sample(swing[0]);
            let (end, floor_end) = sample(swing[1]);
            assert!(end.x < start.x - 0.05, "{name}: backward lifted stroke");
            assert!(floor_start > 0.05 && floor_end > 0.05, "{name}: foot lift");
        }
    }
    #[test]
    fn pause_speed_interrupt_and_fire_bounds() {
        let a = asset();
        let mut p = player(&a);
        let fire = a.clips.iter().position(|c| c.name == "fire").unwrap();
        p.select(&a, fire);
        p.advance(&a, 0.1);
        p.paused = true;
        let t = p.time;
        p.advance(&a, 10.);
        assert_eq!(p.time, t);
        p.paused = false;
        for _ in 0..10 {
            p.advance(&a, 0.1);
        }
        assert!(!p.particles.is_empty());
        assert!(p.particles.len() <= 128);
        let pose = p.poses.clone();
        p.select(&a, 0);
        assert_eq!(p.poses[0].translation, pose[0].translation);
        assert!(p.particles.is_empty());
        p.select(&a, fire);
        for _ in 0..40 {
            p.advance(&a, 0.1);
        }
        assert_eq!(a.clips[p.clip].name, "idle");
        assert!(p.particles.is_empty());
        p.select(&a, 0);
        p.speed = 0.25;
        for _ in 0..10 {
            p.advance(&a, 0.1);
        }
        assert!((p.time - 0.25).abs() < 0.01);
    }
    #[test]
    fn hierarchy_socket_and_malformed_input() {
        let a = asset();
        let w = a.world(&a.sample(0, 0.));
        let i = a
            .nodes
            .iter()
            .position(|n| n.name == "mouth_socket")
            .unwrap();
        // Just in front of the upper lip of the upright figure.
        let mouth = w[i].transform_point3(Vec3::ZERO);
        assert!(
            (mouth - Vec3::new(-1.36, 2.36, 0.)).length() < 0.05,
            "{mouth}"
        );
        assert!(Asset::load(b"bad").is_err());
        let bytes = include_bytes!("../../../../assets/models/plush_dragon/dragon.glb");
        assert!(Asset::load(&bytes[..bytes.len() / 2]).is_err());
    }
}
