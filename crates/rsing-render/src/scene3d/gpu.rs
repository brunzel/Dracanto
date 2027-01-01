use super::{Asset, Playback, Vertex};
use crate::{Color, Gpu, Rect, Target};
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;
/// Model units covered by the height of a mascot rect: room for a jump with a hat.
const OVERLAY_VIEW: f32 = 6.;
/// Where his feet stand in a mascot rect, as a fraction of its height from the top.
pub const MASCOT_FLOOR: f32 = 0.94;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Camera {
    view_projection: [f32; 16],
    ground: [f32; 4],
    options: [f32; 4],
    glow: [f32; 4],
    eye: [f32; 4],
    light: [f32; 4],
}
struct Buffers {
    vertex: wgpu::Buffer,
    index: wgpu::Buffer,
    count: u32,
    node: u32,
    /// Corners of the node-local bounding box.
    bounds: [Vec3; 8],
}

/// Samples per pixel. WebGPU guarantees four for every format used here.
const SAMPLES: u32 = 4;

/// Multisampled scene and its resolved, premultiplied image. Only as large as
/// the drawn region, so antialiasing never allocates for the whole window.
struct Layer {
    width: u32,
    height: u32,
    samples: wgpu::TextureView,
    resolved: wgpu::TextureView,
    depth: wgpu::TextureView,
    bind: wgpu::BindGroup,
}

/// Pixels of the target covered by a scene, plus the layer size it needs.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Region {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    layer: (u32, u32),
}

impl Region {
    /// Clip pixel bounds to the target. The layer size ignores that clipping:
    /// a character entering from offscreen allocates once, not on every step.
    fn new(min: [f32; 2], max: [f32; 2], target: (u32, u32)) -> Option<Self> {
        let clip = |v: f32, limit: u32| v.clamp(0., limit as f32) as u32;
        let [x, y] = [
            clip(min[0].floor(), target.0),
            clip(min[1].floor(), target.1),
        ];
        let [r, b] = [clip(max[0].ceil(), target.0), clip(max[1].ceil(), target.1)];
        let size = |min: f32, max: f32, limit: u32| {
            let size = (max.ceil() - min.floor()).clamp(1., limit as f32) as u32;
            size.next_multiple_of(128).min(limit)
        };
        (r > x && b > y).then(|| Self {
            x,
            y,
            w: r - x,
            h: b - y,
            layer: (
                size(min[0], max[0], target.0),
                size(min[1], max[1], target.1),
            ),
        })
    }

    fn layer_slot(&self) -> usize {
        usize::from(self.layer.0 <= 128 && self.layer.1 <= 128)
    }

    /// Whether a layer of this size fits without holding on to far more memory
    /// than needed (a closed inspection screen, a finished fire plume).
    fn fits(&self, width: u32, height: u32) -> bool {
        let area = |w: u32, h: u32| u64::from(w) * u64::from(h);
        self.layer.0 <= width
            && self.layer.1 <= height
            && area(width, height) <= 4 * area(self.layer.0, self.layer.1)
    }

    /// Maps clip space of a rect on the target to clip space of this region.
    fn rect_to_region(&self, rect: Rect) -> Mat4 {
        let (w, h) = (self.w as f32, self.h as f32);
        Mat4::from_translation(Vec3::new(
            (2. * (rect.x - self.x as f32) + rect.w) / w - 1.,
            1. - (2. * (rect.y - self.y as f32) + rect.h) / h,
            0.,
        )) * Mat4::from_scale(Vec3::new(rect.w / w, rect.h / h, 1.))
    }
}
pub struct SceneRenderer {
    opaque: wgpu::RenderPipeline,
    fire: wgpu::RenderPipeline,
    composite: wgpu::RenderPipeline,
    bind: wgpu::BindGroup,
    layer_layout: wgpu::BindGroupLayout,
    camera: wgpu::Buffer,
    worlds: wgpu::Buffer,
    meshes: Vec<Buffers>,
    particles: wgpu::Buffer,
    // Keep a small layer for icons so a simultaneous visit does not force
    // two texture reallocations per frame.
    layers: [Option<Layer>; 2],
    format: wgpu::TextureFormat,
}
impl SceneRenderer {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, asset: &Asset) -> Result<Self, String> {
        gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
        gpu.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let renderer = Self::create(gpu, format, asset);
        let memory_error = pollster::block_on(gpu.device.pop_error_scope());
        let validation_error = pollster::block_on(gpu.device.pop_error_scope());
        if let Some(error) = memory_error.or(validation_error) {
            Err(error.to_string())
        } else {
            Ok(renderer)
        }
    }
    fn create(gpu: &Gpu, format: wgpu::TextureFormat, asset: &Asset) -> Self {
        let d = &gpu.device;
        let camera = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("3D camera"),
            size: std::mem::size_of::<Camera>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let worlds = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("3D transforms"),
            size: 64 * 64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("3D layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("3D bind"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: worlds.as_entire_binding(),
                },
            ],
        });
        let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("3D shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("mesh.wgsl").into()),
        });
        let pipeline_layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3D pipeline layout"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = |fire: bool| {
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor{
            label:Some(if fire{"3D fire"}else{"3D opaque"}),layout:Some(&pipeline_layout),
            vertex:wgpu::VertexState{module:&shader,entry_point:Some(if fire{"vs_fire"}else{"vs_main"}),buffers:&[wgpu::VertexBufferLayout{array_stride:std::mem::size_of::<Vertex>() as u64,step_mode:wgpu::VertexStepMode::Vertex,attributes:&wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x4]}],compilation_options:Default::default()},
            fragment:Some(wgpu::FragmentState{module:&shader,entry_point:Some(if fire{"fs_fire"}else{"fs_main"}),targets:&[Some(wgpu::ColorTargetState{format,blend:if fire{Some(wgpu::BlendState::ALPHA_BLENDING)}else{None},write_mask:wgpu::ColorWrites::ALL})],compilation_options:Default::default()}),
            primitive:wgpu::PrimitiveState{cull_mode:None,..Default::default()},depth_stencil:Some(wgpu::DepthStencilState{format:wgpu::TextureFormat::Depth32Float,depth_write_enabled:!fire,depth_compare:wgpu::CompareFunction::LessEqual,stencil:Default::default(),bias:Default::default()}),multisample:wgpu::MultisampleState{count:SAMPLES,..Default::default()},multiview:None,cache:None
        })
        };
        let opaque = pipeline(false);
        let fire = pipeline(true);
        let layer_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("3D layer layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let composite = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("3D composite"),
            layout: Some(&d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("3D composite layout"),
                bind_group_layouts: &[&layout, &layer_layout],
                push_constant_ranges: &[],
            })),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_composite"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_composite"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let upload = |vertices: &[Vertex], indices: &[u32], node: usize| Buffers {
            vertex: d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("3D vertices"),
                contents: bytemuck::cast_slice(vertices),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            index: d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("3D indices"),
                contents: bytemuck::cast_slice(indices),
                usage: wgpu::BufferUsages::INDEX,
            }),
            count: indices.len() as u32,
            node: node as u32,
            bounds: {
                let points = || vertices.iter().map(|v| Vec3::from(v.position));
                let low = points().reduce(Vec3::min).unwrap_or_default();
                let high = points().reduce(Vec3::max).unwrap_or_default();
                std::array::from_fn(|i| {
                    let pick = |bit: usize, l: f32, h: f32| if i & bit == 0 { l } else { h };
                    Vec3::new(
                        pick(1, low.x, high.x),
                        pick(2, low.y, high.y),
                        pick(4, low.z, high.z),
                    )
                })
            },
        };
        let mut meshes: Vec<_> = asset
            .meshes
            .iter()
            .map(|m| upload(&m.vertices, &m.indices, m.node))
            .collect();
        let floor = [
            [-12., -0.02, -9.],
            [-12., -0.02, 9.],
            [12., -0.02, 9.],
            [12., -0.02, -9.],
        ]
        .map(|position| Vertex {
            position,
            normal: [0., 1., 0.],
            color: [0., 0., 0., -1.],
        });
        meshes.push(upload(&floor, &[0, 1, 2, 0, 2, 3], asset.nodes.len()));
        let particles = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("3D fire vertices"),
            size: (128 * 6 * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            opaque,
            fire,
            composite,
            bind,
            layer_layout,
            camera,
            worlds,
            meshes,
            particles,
            layers: [None, None],
            format,
        }
    }

    fn create_layer(&self, gpu: &Gpu, (width, height): (u32, u32)) -> Layer {
        let texture = |label, sample_count, format, usage| {
            gpu.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let attachment = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let resolved = texture(
            "3D resolved",
            1,
            self.format,
            attachment | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        Layer {
            width,
            height,
            samples: texture("3D samples", SAMPLES, self.format, attachment),
            depth: texture(
                "3D depth",
                SAMPLES,
                wgpu::TextureFormat::Depth32Float,
                attachment,
            ),
            bind: gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("3D layer"),
                layout: &self.layer_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&resolved),
                }],
            }),
            resolved,
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        target: &Target,
        rect: Rect,
        asset: &Asset,
        player: &Playback,
        yaw: f32,
        distance: f32,
        ground: Color,
        warm: Color,
        costume: Option<&str>,
    ) {
        self.draw_scene(
            gpu, target, rect, asset, player, yaw, distance, ground, warm, false, costume,
        );
    }

    /// Draw a floating character over existing UI, without the inspection floor.
    /// Offscreen travel is encoded in the projection, keeping the GPU viewport valid.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_mascot(
        &mut self,
        gpu: &Gpu,
        target: &Target,
        rect: Rect,
        asset: &Asset,
        player: &Playback,
        yaw: f32,
        costume: Option<&str>,
    ) {
        self.draw_scene(
            gpu,
            target,
            rect,
            asset,
            player,
            yaw,
            8.,
            crate::SURFACE,
            crate::GOLD,
            true,
            costume,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_scene(
        &mut self,
        gpu: &Gpu,
        target: &Target,
        rect: Rect,
        asset: &Asset,
        player: &Playback,
        yaw: f32,
        distance: f32,
        ground: Color,
        warm: Color,
        overlay: bool,
        costume: Option<&str>,
    ) {
        let w = target.width;
        let h = target.height;
        if w == 0 || h == 0 || rect.w < 1.0 || rect.h < 1.0 {
            return;
        }
        // Orbit about his own vertical axis, so turning around keeps him in place.
        let center = if overlay {
            Vec3::Y * (OVERLAY_VIEW * (MASCOT_FLOOR - 0.5))
        } else {
            Vec3::new(-0.2, 2.05, 0.)
        };
        let eye = center
            + Vec3::new(
                yaw.sin() * 0.92,
                if overlay { 0.08 } else { 0.40 },
                yaw.cos() * 0.92,
            ) * distance;
        let view = Mat4::look_at_rh(eye, center, Vec3::Y);
        let projection = if overlay {
            let aspect = rect.w / rect.h;
            let half = OVERLAY_VIEW * 0.5;
            Mat4::orthographic_rh(-half * aspect, half * aspect, -half, half, 0.1, 80.)
        } else {
            Mat4::perspective_rh(42_f32.to_radians(), rect.w / rect.h, 0.1, 80.)
        };
        fn linear(c: Color) -> [f32; 4] {
            let [r, g, b, a] = c.resolved().0;
            let [r, g, b] = [r, g, b].map(|v| {
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            });
            [r, g, b, a]
        }
        let mut matrices = asset.world(&player.poses);
        matrices.push(Mat4::IDENTITY);
        let right = view.inverse().x_axis.truncate();
        let up = view.inverse().y_axis.truncate();
        let mut particles: Vec<_> = player.particles.iter().collect();
        particles.sort_by(|a, b| {
            b.position
                .distance_squared(eye)
                .total_cmp(&a.position.distance_squared(eye))
        });
        let mut vertices = Vec::with_capacity(128 * 6);
        let fire_color = linear(warm);
        for p in particles {
            let age = p.age / p.lifetime;
            let size = p.size * (1. + age * 2.5);
            for [x, y] in [
                [-1., -1.],
                [1., -1.],
                [1., 1.],
                [-1., -1.],
                [1., 1.],
                [-1., 1.],
            ] {
                vertices.push(Vertex {
                    position: (p.position + right * x * size + up * y * size).to_array(),
                    normal: [x, y, 0.],
                    color: [
                        fire_color[0],
                        fire_color[1] * (1. - age * 0.5),
                        fire_color[2],
                        (1. - age) * 0.85,
                    ],
                });
            }
        }
        // The overlay may leave its rect (a jump, a fire plume, offscreen travel),
        // so its region follows the projected parts and particles.
        let visible: Vec<_> = self
            .meshes
            .iter()
            .enumerate()
            .take(asset.meshes.len() + usize::from(!overlay))
            .filter(|(i, _)| costume_visible(asset, *i, costume))
            .map(|(_, m)| m)
            .collect();
        let (low, high) = if overlay {
            let on_target = projection * view;
            let mut low = [f32::INFINITY; 2];
            let mut high = [f32::NEG_INFINITY; 2];
            let corners = visible.iter().flat_map(|m| {
                m.bounds
                    .map(|p| matrices[m.node as usize].transform_point3(p))
            });
            for p in corners.chain(vertices.iter().map(|v| Vec3::from(v.position))) {
                let p = on_target.project_point3(p);
                let pixel = [
                    rect.x + (p.x + 1.) * 0.5 * rect.w,
                    rect.y + (1. - p.y) * 0.5 * rect.h,
                ];
                for i in 0..2 {
                    low[i] = low[i].min(pixel[i]);
                    high[i] = high[i].max(pixel[i]);
                }
            }
            (low, high)
        } else {
            let (x, y) = (rect.x.trunc(), rect.y.trunc());
            ([x, y], [x + rect.w.trunc(), y + rect.h.trunc()])
        };
        let Some(region) = Region::new(low, high, (w, h)) else {
            return;
        };
        let slot = region.layer_slot();
        if !self.layers[slot]
            .as_ref()
            .is_some_and(|l| region.fits(l.width, l.height))
        {
            self.layers[slot] = Some(self.create_layer(gpu, region.layer));
        }
        let layer = self.layers[slot].as_ref().unwrap();
        let camera = Camera {
            view_projection: (region.rect_to_region(rect) * projection * view).to_cols_array(),
            ground: linear(ground),
            options: [
                if self.format.is_srgb() { 1. } else { 0. },
                (player.poses[0].translation.y - asset.nodes[0].rest.translation.y).max(0.),
                region.x as f32,
                region.y as f32,
            ],
            glow: {
                let [r, g, b, _] = linear(crate::CANTI_GLOW);
                [r, g, b, if overlay { 0.55 } else { 0.35 }]
            },
            eye: if overlay {
                let d = (eye - center).normalize();
                [d.x, d.y, d.z, 0.]
            } else {
                [eye.x, eye.y, eye.z, 1.]
            },
            // The key light orbits with the camera, so whichever side faces
            // the viewer (Canti turned left or right) is lit the same way.
            light: {
                let l = (glam::Quat::from_rotation_y(yaw) * Vec3::new(-0.5, 1., 0.7)).normalize();
                [l.x, l.y, l.z, 0.]
            },
        };
        gpu.queue
            .write_buffer(&self.camera, 0, bytemuck::bytes_of(&camera));
        let worlds: Vec<_> = matrices.iter().map(Mat4::to_cols_array).collect();
        gpu.queue
            .write_buffer(&self.worlds, 0, bytemuck::cast_slice(&worlds));
        if !vertices.is_empty() {
            gpu.queue
                .write_buffer(&self.particles, 0, bytemuck::cast_slice(&vertices));
        }
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("3D frame"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("3D stage"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &layer.samples,
                    depth_slice: None,
                    resolve_target: Some(&layer.resolved),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &layer.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_viewport(0., 0., region.w as f32, region.h as f32, 0., 1.);
            pass.set_scissor_rect(0, 0, region.w, region.h);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.set_pipeline(&self.opaque);
            for m in visible {
                pass.set_vertex_buffer(0, m.vertex.slice(..));
                pass.set_index_buffer(m.index.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..m.count, 0, m.node..m.node + 1);
            }
            if !vertices.is_empty() {
                pass.set_pipeline(&self.fire);
                pass.set_vertex_buffer(0, self.particles.slice(..));
                pass.draw(0..vertices.len() as u32, 0..1);
            }
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("3D composite"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let [x, y, w, h] = [region.x, region.y, region.w, region.h].map(|v| v as f32);
            pass.set_viewport(x, y, w, h, 0., 1.);
            pass.set_pipeline(&self.composite);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.set_bind_group(1, &layer.bind, &[]);
            pass.draw(0..3, 0..1);
        }
        gpu.queue.submit(Some(encoder.finish()));
    }
}

/// Costume nodes (`costume_<theme>`) are drawn only for the selected theme;
/// every other mesh, including the inspection floor, is always drawn.
pub fn costume_visible(asset: &Asset, mesh: usize, costume: Option<&str>) -> bool {
    let Some(m) = asset.meshes.get(mesh) else {
        return true;
    };
    match asset.nodes[m.node].name.strip_prefix("costume_") {
        Some(theme) => costume == Some(theme),
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_is_clipped_but_its_layer_size_is_stable() {
        let target = (1920, 1080);
        // Entering from the right: the visible part grows, the layer does not.
        for x in [1500., 1700.25, 1900.5] {
            let r = Region::new([x, 100.5], [x + 300., 220.], target).unwrap();
            assert_eq!((r.x, r.y, r.h), (x as u32, 100, 120));
            assert_eq!(r.w, (x + 300.).ceil().min(1920.) as u32 - r.x);
            assert_eq!(r.layer, (384, 128));
        }
        assert_eq!(Region::new([-400., 0.], [-10., 90.], target), None);
        assert_eq!(Region::new([1920., 0.], [2300., 90.], target), None);
        // Never larger than the target, even for a 1x1 image.
        let r = Region::new([-50., -50.], [5000., 5000.], (1, 1)).unwrap();
        assert_eq!((r.x, r.y, r.w, r.h, r.layer), (0, 0, 1, 1, (1, 1)));
    }

    #[test]
    fn layer_is_reused_until_it_is_too_small_or_far_too_large() {
        let r = Region::new([0., 0.], [500., 250.], (4000, 3000)).unwrap();
        let icon = Region::new([0., 0.], [30., 30.], (4000, 3000)).unwrap();
        assert_ne!(icon.layer_slot(), r.layer_slot());
        assert_eq!(r.layer, (512, 256));
        assert!(r.fits(512, 256) && r.fits(1024, 512));
        assert!(!r.fits(384, 256) && !r.fits(512, 128));
        assert!(!r.fits(2560, 2048), "releases the inspection stage");
    }

    #[test]
    fn rect_maps_to_its_pixels_inside_the_region() {
        let region = Region::new([90., 40.], [390., 240.], (800, 600)).unwrap();
        let rect = Rect::new(110.5, 60.25, 200., 100.);
        let map = region.rect_to_region(rect);
        for (corner, pixel) in [
            (Vec3::new(-1., 1., 0.), [110.5, 60.25]),
            (Vec3::new(1., -1., 0.), [310.5, 160.25]),
        ] {
            let p = map.project_point3(corner);
            let x = region.x as f32 + (p.x + 1.) * 0.5 * region.w as f32;
            let y = region.y as f32 + (1. - p.y) * 0.5 * region.h as f32;
            assert!((x - pixel[0]).abs() < 1e-3 && (y - pixel[1]).abs() < 1e-3);
        }
    }
}
