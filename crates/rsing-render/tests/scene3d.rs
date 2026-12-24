//! Synthetic depth, color-space, clipping and effect regression tests.
use rsing_render::{scene3d::*, *};
fn fixture(reverse: bool) -> Asset {
    let rest = Pose {
        translation: Vec3::ZERO,
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
    };
    let make = |z: f32, color: [f32; 4], node| Mesh {
        node,
        vertices: [[-2., 0.1, z], [1., 0.1, z], [-0.5, 3., z]]
            .map(|position| Vertex {
                position,
                normal: [0., 0., 1.],
                color,
            })
            .to_vec(),
        indices: vec![0, 1, 2],
    };
    let mut meshes = vec![
        make(0., [0., 0.8, 0., 1.], 0),
        make(0.8, [0.8, 0., 0., 1.], 1),
    ];
    if reverse {
        meshes.reverse();
    }
    Asset {
        nodes: vec![
            Node {
                name: "root".into(),
                parent: None,
                rest,
            },
            Node {
                name: "near".into(),
                parent: Some(0),
                rest,
            },
        ],
        meshes,
        clips: vec![Clip {
            name: "idle".into(),
            duration: 1.,
            tracks: Vec::new(),
        }],
        order: vec![0, 1],
        triangles: 2,
    }
}
fn player(a: &Asset) -> Playback {
    Playback::new(
        a,
        ClipMetadata {
            version: 1,
            socket: "root".into(),
            fire_start: 0.,
            fire_end: 0.5,
        },
    )
}
fn render(gpu: &Gpu, a: &Asset, p: &Playback, srgb: bool) -> Vec<u8> {
    let format = if srgb {
        wgpu::TextureFormat::Rgba8UnormSrgb
    } else {
        wgpu::TextureFormat::Rgba8Unorm
    };
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("synthetic model test"),
        size: wgpu::Extent3d {
            width: 512,
            height: 384,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let target = Target {
        view: &view,
        width: 512,
        height: 384,
    };
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    {
        let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
    }
    gpu.queue.submit(Some(encoder.finish()));
    let mut renderer = SceneRenderer::new(gpu, format, a).unwrap();
    renderer.draw(
        gpu,
        &target,
        Rect::new(64., 48., 384., 288.),
        a,
        p,
        0.,
        8.,
        Color::rgb8(35, 35, 35),
        GOLD,
        None,
    );
    readback_rgba8(gpu, &texture, 512, 384)
}
#[test]
fn depth_color_space_and_viewport() {
    let Some(gpu) = create_gpu() else {
        eprintln!("SKIP scene3d GPU: no adapter");
        return;
    };
    let a = fixture(false);
    let p = player(&a);
    let pixels = render(&gpu, &a, &p, false);
    let b = fixture(true);
    let reversed = render(&gpu, &b, &player(&b), false);
    assert_eq!(
        pixels, reversed,
        "Opaque depth must not depend on draw order"
    );
    assert!(
        pixels
            .chunks_exact(4)
            .filter(|p| p[0] > 120 && p[1] < 10)
            .count()
            > 1000
    );
    let srgb = render(&gpu, &a, &p, true);
    // Antialiased edges blend in the target's own space (linear for sRGB), so
    // only pixels whose neighbors all share their color must match.
    let at = |x: usize, y: usize| &pixels[(y * 512 + x) * 4..(y * 512 + x) * 4 + 4];
    let mut compared = 0;
    for y in 1..383 {
        for x in 1..511 {
            let flat = (y - 1..=y + 1).all(|v| {
                (x - 1..=x + 1).all(|u| {
                    at(u, v)
                        .iter()
                        .zip(at(x, y))
                        .all(|(a, b)| a.abs_diff(*b) <= 2)
                })
            });
            if flat {
                compared += 1;
                let other = &srgb[(y * 512 + x) * 4..(y * 512 + x) * 4 + 4];
                assert!(
                    at(x, y).iter().zip(other).all(|(a, b)| a.abs_diff(*b) <= 2),
                    "Lighting/output color conversion differs at {x},{y}"
                );
            }
        }
    }
    assert!(compared > 510 * 382 * 9 / 10, "only {compared} flat pixels");
    for y in 0..384 {
        for x in 0..512 {
            if !(64..448).contains(&x) || !(48..336).contains(&y) {
                assert_eq!(
                    &pixels[(y * 512 + x) * 4..(y * 512 + x) * 4 + 4],
                    &[0, 0, 0, 255]
                );
            }
        }
    }
}
#[test]
fn fire_is_occluded_and_transforms_move_geometry() {
    let Some(gpu) = create_gpu() else {
        eprintln!("SKIP scene3d GPU: no adapter");
        return;
    };
    let a = fixture(false);
    let mut p = player(&a);
    let baseline = render(&gpu, &a, &p, false);
    p.particles.push(Particle {
        position: Vec3::new(-0.5, 1.3, -1.),
        velocity: Vec3::ZERO,
        age: 0.,
        lifetime: 1.,
        size: 0.1,
    });
    assert_eq!(
        baseline,
        render(&gpu, &a, &p, false),
        "Fire behind model must be hidden"
    );
    p.particles[0].position.z = 1.5;
    assert_ne!(baseline, render(&gpu, &a, &p, false));
    p.particles.clear();
    p.poses[0].translation.x = 3.;
    assert_ne!(baseline, render(&gpu, &a, &p, false));
}

#[test]
fn resize_uses_acquired_color_extent_for_depth_and_viewport() {
    let Some(gpu) = create_gpu() else {
        eprintln!("SKIP scene3d GPU: no adapter");
        return;
    };
    let a = fixture(false);
    let p = player(&a);
    let mut renderer = SceneRenderer::new(&gpu, wgpu::TextureFormat::Rgba8Unorm, &a).unwrap();
    // A native window can already report its next size while the acquired
    // surface image still has the previous one. One renderer has to survive that.
    let pending_window_size = (4112, 2580);
    for (w, h) in [
        (2560, 1440),
        (4112, 2580),
        (1280, 720),
        (1, 1),
        (1920, 1080),
    ] {
        let (texture, view) = offscreen_target(&gpu.device, w, h);
        let target = Target::from_texture(&view, &texture);
        assert_eq!((target.width, target.height), (w, h));
        if w == 2560 {
            assert_ne!((target.width, target.height), pending_window_size);
        }
        renderer.draw(
            &gpu,
            &target,
            Rect::new(0., 0., w as f32, h as f32),
            &a,
            &p,
            0.,
            8.,
            BG,
            GOLD,
            None,
        );
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
    }
}

#[test]
fn mascot_preserves_background_and_accepts_offscreen_travel() {
    let Some(gpu) = create_gpu() else { return };
    let asset = fixture(false);
    let p = player(&asset);
    let mut scene = SceneRenderer::new(&gpu, wgpu::TextureFormat::Rgba8Unorm, &asset).unwrap();
    gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    for (w, h) in [(400, 240), (800, 480), (1, 1)] {
        let (texture, view) = offscreen_target(&gpu.device, w, h);
        let target = Target {
            view: &view,
            width: w,
            height: h,
        };
        for x in [-300., 110., 500.] {
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            {
                let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                r: 0.,
                                g: 0.,
                                b: 1.,
                                a: 1.,
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
            }
            gpu.queue.submit(Some(encoder.finish()));
            scene.draw_mascot(
                &gpu,
                &target,
                Rect::new(x, 70., 180., 110.),
                &asset,
                &p,
                0.,
                None,
            );
            let pixels = readback_rgba8(&gpu, &texture, w, h);
            assert_eq!(
                &pixels[..4],
                &[0, 0, 255, 255],
                "No inspection floor over the UI"
            );
            if x == 110. && w > 1 {
                assert!(
                    pixels
                        .chunks_exact(4)
                        .filter(|p| p[0] > 30 || p[1] > 30)
                        .count()
                        > 40
                );
            }
            if x == -300. {
                assert!(pixels.chunks_exact(4).all(|p| p == [0, 0, 255, 255]));
            }
        }
    }
    assert!(pollster::block_on(gpu.device.pop_error_scope()).is_none());
}

/// Canti is drawn over the analytically smooth UI, so his silhouette must blend
/// into it. A flat-lit triangle has one color: any other color is a soft edge.
#[test]
fn mascot_silhouette_is_antialiased() {
    let Some(gpu) = create_gpu() else {
        eprintln!("SKIP scene3d GPU: no adapter");
        return;
    };
    let mut asset = fixture(false);
    asset.meshes.truncate(1);
    let p = player(&asset);
    let mut scene = SceneRenderer::new(&gpu, wgpu::TextureFormat::Rgba8Unorm, &asset).unwrap();
    let (texture, view) = offscreen_target(&gpu.device, 400, 240);
    let target = Target::from_texture(&view, &texture);
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLUE),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    gpu.queue.submit(Some(encoder.finish()));
    let rect = Rect::new(60.5, 20.25, 280., 200.);
    scene.draw_mascot(&gpu, &target, rect, &asset, &p, 0., None);
    let pixels = readback_rgba8(&gpu, &texture, 400, 240);
    let mut colors = std::collections::HashMap::<[u8; 4], usize>::new();
    for pixel in pixels.chunks_exact(4) {
        *colors.entry(pixel.try_into().unwrap()).or_default() += 1;
    }
    let background = [0, 0, 255, 255];
    let solid = *colors
        .iter()
        .filter(|(c, _)| **c != background)
        .max_by_key(|(_, n)| **n)
        .unwrap()
        .0;
    let soft: usize = colors
        .iter()
        .filter(|(c, _)| **c != background && c.iter().zip(solid).any(|(a, b)| a.abs_diff(b) > 3))
        .map(|(c, n)| {
            // Partial coverage mixes the two colors without dark or bright fringes.
            for i in 0..4 {
                let (low, high) = (solid[i].min(background[i]), solid[i].max(background[i]));
                assert!(
                    (low..=high).contains(&c[i]),
                    "fringe {c:?} beside {solid:?}"
                );
            }
            n
        })
        .sum();
    assert!(soft > 100, "hard silhouette: only {soft} blended pixels");
}
