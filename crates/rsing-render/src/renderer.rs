//! wgpu renderer: one instanced quad pipeline for everything (shapes and
//! text glyphs), straight-alpha blending, order-preserving draw lists.

use bytemuck::cast_slice;
use wgpu::util::DeviceExt;

use crate::draw::{Color, DrawList};
use crate::text::GlyphAtlas;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    target_size: [f32; 2],
    _pad: [f32; 2],
}

/// Instance + adapter + device + queue bundle shared by everything.
pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

/// Create the GPU (or `None` when no adapter is available — headless CI).
pub fn create_gpu() -> Option<Gpu> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
    }))
    .ok()?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("rsing-gpu"),
        required_features: wgpu::Features::empty(),
        required_limits: Default::default(),
        memory_hints: wgpu::MemoryHints::default(),
        trace: wgpu::Trace::Off,
    }))
    .ok()?;
    Some(Gpu {
        instance,
        adapter,
        device,
        queue,
    })
}

/// Render target for one frame: a texture view (surface or offscreen).
pub struct Target<'a> {
    pub view: &'a wgpu::TextureView,
    pub width: u32,
    pub height: u32,
}

impl<'a> Target<'a> {
    /// Use the acquired color texture's dimensions. A native window can already
    /// report its next size while the surface still delivers the previous size.
    pub fn from_texture(view: &'a wgpu::TextureView, texture: &wgpu::Texture) -> Self {
        Self {
            view,
            width: texture.width(),
            height: texture.height(),
        }
    }
}

/// Create an offscreen color texture + view (tests, screenshot smoke).
pub fn offscreen_target(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("rsing-offscreen"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

/// The 2D renderer. Holds the quad pipeline and per-frame GPU buffers.
pub struct Renderer {
    pipeline: wgpu::RenderPipeline,
    uniform_buf: wgpu::Buffer,
    instance_buf: wgpu::Buffer,
    instance_capacity: u64,
    gpu: Gpu,
}

impl Renderer {
    /// Create the renderer with a pipeline matching `target_format`
    /// (surface format for windowed rendering, Rgba8Unorm for offscreen).
    pub fn new_with_format(gpu: Gpu, target_format: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rsing-quad"),
            source: wgpu::ShaderSource::Wgsl(include_str!("quad.wgsl").into()),
        });

        let uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("rsing-uniforms"),
            contents: cast_slice(&[Uniforms {
                target_size: [1.0, 1.0],
                _pad: [0.0; 2],
            }]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let instance_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rsing-instances"),
            size: 64 * 1024,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("rsing-quad-pipeline"),
            layout: Some(
                &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("rsing-layout"),
                    bind_group_layouts: &[&Self::bind_group_layout(device)],
                    push_constant_ranges: &[],
                }),
            ),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        Renderer {
            pipeline,
            uniform_buf,
            instance_buf,
            instance_capacity: 64 * 1024,
            gpu,
        }
    }

    /// Rgba8Unorm (offscreen/readback) pipeline.
    pub fn new(gpu: Gpu) -> Self {
        Self::new_with_format(gpu, wgpu::TextureFormat::Rgba8Unorm)
    }

    fn bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rsing-bind"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        })
    }

    pub fn gpu(&self) -> &Gpu {
        &self.gpu
    }

    /// Render `list` into `target`. `None` preserves a previously drawn
    /// background (such as video); `Some(color)` clears the target first.
    pub fn render(
        &mut self,
        atlas: &mut GlyphAtlas,
        target: &Target<'_>,
        clear: Option<Color>,
        list: &DrawList,
    ) {
        let device = &self.gpu.device;
        let queue = &self.gpu.queue;

        queue.write_buffer(
            &self.uniform_buf,
            0,
            cast_slice(&[Uniforms {
                target_size: [target.width as f32, target.height as f32],
                _pad: [0.0; 2],
            }]),
        );

        let bytes = cast_slice(list.items.as_slice());
        if bytes.len() as u64 > self.instance_capacity {
            let mut cap = self.instance_capacity.max(64 * 1024);
            while cap < bytes.len() as u64 {
                cap *= 2;
            }
            self.instance_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("rsing-instances"),
                size: cap,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.instance_capacity = cap;
        }
        if !bytes.is_empty() {
            queue.write_buffer(&self.instance_buf, 0, bytes);
        }

        atlas.prepare(device, queue);
        let view_ref = atlas.view();
        let sampler_ref = atlas.sampler();
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rsing-bind-group"),
            layout: &Self::bind_group_layout(device),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(view_ref),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(sampler_ref),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self.instance_buf.as_entire_binding(),
                },
            ],
        });

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("rsing-frame"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("rsing-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target.view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: clear.map_or(wgpu::LoadOp::Load, |clear| {
                            let clear = clear.resolved();
                            wgpu::LoadOp::Clear(wgpu::Color {
                                r: clear.0[0] as f64,
                                g: clear.0[1] as f64,
                                b: clear.0[2] as f64,
                                a: clear.0[3] as f64,
                            })
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &bind, &[]);
            let count = list.items.len() as u32;
            if count > 0 {
                pass.draw(0..6, 0..count);
            }
        }
        queue.submit([encoder.finish()]);
    }
}

/// Read back an offscreen render target as RGBA8 (tests/screenshots).
pub fn readback_rgba8(gpu: &Gpu, texture: &wgpu::Texture, width: u32, height: u32) -> Vec<u8> {
    {
        let bytes_per_row = width * 4;
        let padded = bytes_per_row.div_ceil(256) * 256;
        let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rsing-readback"),
            size: padded as u64 * height as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        gpu.queue.submit([encoder.finish()]);
        let slice = buf.slice(..);
        pollster::block_on(async {
            let (tx, rx) = std::sync::mpsc::channel();
            slice.map_async(wgpu::MapMode::Read, move |r| tx.send(r).unwrap());
            let _ = gpu.device.poll(wgpu::PollType::Wait);
            rx.recv().unwrap().expect("map");
        });
        let data = slice.get_mapped_range().to_vec();
        buf.unmap();
        // Strip row padding.
        let mut out = Vec::with_capacity((width * height * 4) as usize);
        for row in 0..height {
            let start = (row * padded) as usize;
            out.extend_from_slice(&data[start..start + bytes_per_row as usize]);
        }
        out
    }
}
