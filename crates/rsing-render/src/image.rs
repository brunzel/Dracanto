//! Image rendering: RGBA8 textures (song covers) drawn as rounded, faded
//! quads in their own pass, so callers control z-order relative to the UI
//! draw list (background -> images -> UI).

use std::path::Path;

use bytemuck::cast_slice;
use wgpu::util::DeviceExt;

use crate::draw::Color;
use crate::renderer::{Gpu, Target};

/// Decoded image pixels ready for upload (straight RGBA8).
#[derive(Clone)]
pub struct ImageData {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Decode an image file (PNG/JPEG) to RGBA8; `None` on any failure
/// (missing file, corrupt data) so callers can fall back to placeholders.
/// The content decides about the format, because extensions are often wrong.
pub fn load_image_rgba8(path: &Path) -> Option<ImageData> {
    let reader = image::ImageReader::open(path).ok()?;
    let reader = reader.with_guessed_format().ok()?;
    Some(to_rgba8(reader.decode().ok()?))
}

/// Decode an image that is already in memory, such as an embedded one.
pub fn decode_image_rgba8(bytes: &[u8]) -> Option<ImageData> {
    Some(to_rgba8(image::load_from_memory(bytes).ok()?))
}

fn to_rgba8(img: image::DynamicImage) -> ImageData {
    let img = img.to_rgba8();
    ImageData {
        width: img.width(),
        height: img.height(),
        rgba: img.into_raw(),
    }
}

/// Save a tightly packed RGBA8 buffer as a directly viewable PNG.
pub fn save_rgba8_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> image::ImageResult<()> {
    image::save_buffer_with_format(
        path,
        rgba,
        width,
        height,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
}

/// Scale the centered square of an image (smooth) to `size x size`. Covers are
/// square; a wide background picture in their place must not be squeezed.
pub fn to_square(data: ImageData, size: u32) -> ImageData {
    let (width, height) = (data.width, data.height);
    let side = width.min(height);
    let img = image::RgbaImage::from_raw(width, height, data.rgba).expect("rgba buffer");
    let square =
        image::imageops::crop_imm(&img, (width - side) / 2, (height - side) / 2, side, side);
    let scaled =
        image::imageops::resize(&*square, size, size, image::imageops::FilterType::Triangle);
    ImageData {
        width: size,
        height: size,
        rgba: scaled.into_raw(),
    }
}

/// A GPU texture that is drawn as a picture, usually uploaded once.
pub struct ImageTexture {
    view: wgpu::TextureView,
    _texture: wgpu::Texture,
    sampler: wgpu::Sampler,
}

impl ImageTexture {
    pub fn from_rgba8(gpu: &Gpu, data: &ImageData) -> Self {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rsing-image"),
            size: wgpu::Extent3d {
                width: data.width,
                height: data.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        gpu.queue.write_texture(
            texture.as_image_copy(),
            &data.rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(data.width * 4),
                rows_per_image: Some(data.height),
            },
            wgpu::Extent3d {
                width: data.width,
                height: data.height,
                depth_or_array_layers: 1,
            },
        );
        Self::from_texture(gpu, texture)
    }

    /// Draw a texture that something else fills, such as an offscreen target.
    pub fn from_texture(gpu: &Gpu, texture: wgpu::Texture) -> Self {
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("rsing-image-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        ImageTexture {
            view,
            _texture: texture,
            sampler,
        }
    }
}

/// Per-image draw data for one pass.
#[derive(Clone, Copy)]
pub struct ImageDraw<'a> {
    pub texture: &'a ImageTexture,
    /// Destination rect (x, y, w, h) in px.
    pub rect: [f32; 4],
    /// Rounded-corner radius in px.
    pub radius: f32,
    /// 0..1 opacity.
    pub alpha: f32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ImageInstance {
    /// x, y, w, h of the destination rect.
    rect: [f32; 4],
    /// radius (x), alpha (y).
    params: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    target_size: [f32; 2],
    _pad: [f32; 2],
}

/// Draws rounded, alpha-blended image quads. One draw call per image.
pub struct ImageRenderer {
    pipeline: wgpu::RenderPipeline,
    uniform_buf: wgpu::Buffer,
    instance_buf: wgpu::Buffer,
    instance_capacity: u64,
    bind_layout: wgpu::BindGroupLayout,
    gpu: Gpu,
}

impl ImageRenderer {
    pub fn new_with_format(gpu: Gpu, target_format: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rsing-image"),
            source: wgpu::ShaderSource::Wgsl(include_str!("image.wgsl").into()),
        });
        let uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("rsing-image-uniforms"),
            contents: cast_slice(&[Uniforms {
                target_size: [1.0, 1.0],
                _pad: [0.0; 2],
            }]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let instance_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rsing-image-instances"),
            size: 64 * 1024,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rsing-image-bind"),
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
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("rsing-image-pipeline"),
            layout: Some(
                &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("rsing-image-layout"),
                    bind_group_layouts: &[&bind_layout],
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
        ImageRenderer {
            pipeline,
            uniform_buf,
            instance_buf,
            instance_capacity: 64 * 1024,
            bind_layout,
            gpu,
        }
    }

    pub fn new(gpu: Gpu) -> Self {
        Self::new_with_format(gpu, wgpu::TextureFormat::Rgba8Unorm)
    }

    /// Draw `items` (back-to-front). `None` preserves the existing target
    /// contents; `Some(color)` clears first. Images composite over it.
    pub fn draw(&mut self, target: &Target<'_>, clear: Option<Color>, items: &[ImageDraw<'_>]) {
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

        let instances: Vec<ImageInstance> = items
            .iter()
            .map(|it| ImageInstance {
                rect: it.rect,
                params: [it.radius, it.alpha.clamp(0.0, 1.0), 0.0, 0.0],
            })
            .collect();
        let bytes = cast_slice(&instances);
        if bytes.len() as u64 > self.instance_capacity {
            let mut cap = self.instance_capacity.max(64 * 1024);
            while cap < bytes.len() as u64 {
                cap *= 2;
            }
            self.instance_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("rsing-image-instances"),
                size: cap,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.instance_capacity = cap;
        }
        if !bytes.is_empty() {
            queue.write_buffer(&self.instance_buf, 0, bytes);
        }

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("rsing-image-frame"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("rsing-image-pass"),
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
            for (i, item) in items.iter().enumerate() {
                let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("rsing-image-bind-group"),
                    layout: &self.bind_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: self.uniform_buf.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: self.instance_buf.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::TextureView(&item.texture.view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::Sampler(&item.texture.sampler),
                        },
                    ],
                });
                pass.set_bind_group(0, &bind, &[]);
                pass.draw(0..6, i as u32..i as u32 + 1);
            }
        }
        queue.submit([encoder.finish()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_picture_is_cropped_to_its_centre_and_named_wrongly_still_read() {
        // Red sides around a blue square of 4 x 4 pixels.
        let rgba: Vec<u8> = (0..12 * 4)
            .flat_map(|i| {
                if (4..8).contains(&(i % 12)) {
                    [0, 0, 255, 255]
                } else {
                    [255, 0, 0, 255]
                }
            })
            .collect();
        let path = std::env::temp_dir().join(format!("rsing-wide-{}.jpg", std::process::id()));
        image::save_buffer_with_format(
            &path,
            &rgba,
            12,
            4,
            image::ColorType::Rgba8,
            image::ImageFormat::Png,
        )
        .unwrap();
        let square = to_square(load_image_rgba8(&path).unwrap(), 8);
        std::fs::remove_file(&path).unwrap();
        assert_eq!((square.width, square.height), (8, 8));
        assert!(square.rgba.chunks(4).all(|p| p == [0, 0, 255, 255]));
    }
}
