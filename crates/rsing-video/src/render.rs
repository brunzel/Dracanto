//! Video rendering: GPU upload of native YUV planes + YUV->RGB conversion
//! in the fragment shader (zero CPU color conversion).

use bytemuck::cast_slice;
use rsing_render::{Color, Gpu, Target};

use crate::frame::{chroma_size, Chroma, VideoFrame};

#[cfg(target_os = "macos")]
mod zero_copy {
    //! macOS VideoToolbox zero-copy path: wrap the frame's CVPixelBuffer
    //! (IOSurface-backed) as MTLTextures via CVMetalTextureCache and import
    //! them into wgpu — no CPU copy of the frame planes.

    use std::ffi::c_void;

    use metal::foreign_types::ForeignType as _;
    use metal::MTLPixelFormat;

    #[link(name = "CoreVideo", kind = "framework")]
    extern "C" {
        fn CVMetalTextureCacheCreate(
            allocator: *const c_void,
            cache_attributes: *const c_void,
            metal_device: *mut c_void,
            texture_attributes: *const c_void,
            cache_out: *mut *mut c_void,
        ) -> i32;
        fn CVMetalTextureCacheCreateTextureFromImage(
            allocator: *const c_void,
            cache: *mut c_void,
            source_image: *mut c_void,
            texture_attributes: *const c_void,
            pixel_format: u64,
            width: usize,
            height: usize,
            plane_index: usize,
            texture_out: *mut *mut c_void,
        ) -> i32;
        fn CVMetalTextureCacheFlush(cache: *mut c_void, options: u64);
        fn CVMetalTextureGetTexture(texture: *mut c_void) -> *mut c_void;
        fn CVBufferRelease(buffer: *mut c_void);
        fn CFRelease(cf: *mut c_void);
        fn objc_retain(obj: *mut c_void) -> *mut c_void;
    }

    /// Keeps a plane's CVMetalTexture, and through it the surface, from being
    /// reused while the GPU still reads it.
    pub struct PlaneGuard(*mut c_void);

    // SAFETY: the only use is the release, and CoreFoundation reference
    // counts are atomic.
    unsafe impl Send for PlaneGuard {}

    impl Drop for PlaneGuard {
        fn drop(&mut self) {
            unsafe { CVBufferRelease(self.0) };
        }
    }

    /// Per-renderer CoreVideo -> Metal texture cache.
    pub struct CvTextureCache {
        cache: *mut c_void,
    }

    impl CvTextureCache {
        /// # Safety
        /// `mtl_device` must be a valid MTLDevice pointer.
        pub unsafe fn new(mtl_device: *mut c_void) -> Option<Self> {
            let mut cache: *mut c_void = std::ptr::null_mut();
            let ret = CVMetalTextureCacheCreate(
                std::ptr::null(),
                std::ptr::null(),
                mtl_device,
                std::ptr::null(),
                &mut cache,
            );
            if ret != 0 || cache.is_null() {
                return None;
            }
            Some(CvTextureCache { cache })
        }

        /// Let the cache drop textures that are no longer in use.
        pub fn flush(&self) {
            // SAFETY: `cache` is valid for the lifetime of `self`.
            unsafe { CVMetalTextureCacheFlush(self.cache, 0) };
        }

        /// Wrap plane `plane` of the pixel buffer as an owning MTLTexture.
        /// The guard must live until the GPU has finished with the texture.
        ///
        /// # Safety
        /// `pixel_buffer` must be a valid CVPixelBuffer of the given size.
        pub unsafe fn texture_from_pixel_buffer(
            &self,
            pixel_buffer: *mut c_void,
            width: usize,
            height: usize,
            plane: usize,
            pixel_format: MTLPixelFormat,
        ) -> Option<(metal::Texture, PlaneGuard)> {
            let mut cv_tex: *mut c_void = std::ptr::null_mut();
            let ret = CVMetalTextureCacheCreateTextureFromImage(
                std::ptr::null(),
                self.cache,
                pixel_buffer,
                std::ptr::null(),
                pixel_format as u64,
                width,
                height,
                plane,
                &mut cv_tex,
            );
            if ret != 0 || cv_tex.is_null() {
                return None;
            }
            let guard = PlaneGuard(cv_tex);
            let raw = CVMetalTextureGetTexture(cv_tex);
            if raw.is_null() {
                return None;
            }
            // `metal::Texture` releases on drop, so it needs its own count.
            let texture = metal::Texture::from_ptr(objc_retain(raw) as *mut _);
            Some((texture, guard))
        }
    }

    impl Drop for CvTextureCache {
        fn drop(&mut self) {
            unsafe { CFRelease(self.cache) };
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
// Layout must match the WGSL Uniforms struct exactly: vec2 members pack
// back-to-back after the vec4 (Rust has no implicit alignment padding).
struct Uniforms {
    target_size: [f32; 2],
    _pad0: [f32; 2],
    rect: [f32; 4],
    /// x: layout (see the shader), y: opacity, z: circular mask.
    flags: [f32; 4],
    uv_offset: [f32; 2],
    uv_scale: [f32; 2],
    /// YUV->RGB factors, see `VideoFrame::color_factors`.
    color: [[f32; 4]; 2],
}

struct PlaneTex {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    w: u32,
    h: u32,
}

/// How a picture with other proportions is put into a place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fit {
    /// It fills the place, and what stands out is cropped.
    #[default]
    Cover,
    /// It fills the place and loses its proportions.
    Stretch,
    /// It is seen as a whole, with bars beside it.
    Contain,
}

/// The place of a whole picture of `size` in the middle of `rect`.
fn contained(size: (f32, f32), rect: [f32; 4]) -> [f32; 4] {
    let [x, y, w, h] = rect;
    let scale = (w / size.0).min(h / size.1);
    let (fw, fh) = (size.0 * scale, size.1 * scale);
    [x + (w - fw) / 2.0, y + (h - fh) / 2.0, fw, fh]
}

/// Renders one video frame per draw call (full background pass; UI is
/// drawn on top by `rsing-render` with `LoadOp::Load`).
pub struct VideoRenderer {
    pipeline: wgpu::RenderPipeline,
    uniform_buf: wgpu::Buffer,
    sampler: wgpu::Sampler,
    y: Option<PlaneTex>,
    uv_u: Option<PlaneTex>,
    v: Option<PlaneTex>,
    #[cfg(target_os = "macos")]
    cv_cache: Option<zero_copy::CvTextureCache>,
    /// Metal refused a surface: copy from now on instead of retrying.
    #[cfg(target_os = "macos")]
    pub(crate) import_failed: bool,
}

impl VideoRenderer {
    pub fn new_with_format(gpu: &Gpu, target_format: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rsing-video"),
            source: wgpu::ShaderSource::Wgsl(include_str!("video.wgsl").into()),
        });
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rsing-video-bind"),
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
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("rsing-video-pipeline"),
            layout: Some(
                &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("rsing-video-layout"),
                    bind_group_layouts: &[&bgl],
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
        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rsing-video-uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("rsing-video-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        VideoRenderer {
            pipeline,
            uniform_buf,
            sampler,
            y: None,
            uv_u: None,
            v: None,
            #[cfg(target_os = "macos")]
            cv_cache: None,
            #[cfg(target_os = "macos")]
            import_failed: false,
        }
    }

    pub fn new(gpu: &Gpu) -> Self {
        Self::new_with_format(gpu, wgpu::TextureFormat::Rgba8Unorm)
    }

    fn upload_plane(
        gpu: &Gpu,
        existing: Option<PlaneTex>,
        w: u32,
        h: u32,
        format: wgpu::TextureFormat,
        data: &[u8],
        bytes_per_row: u32,
    ) -> PlaneTex {
        let reuse = existing
            .as_ref()
            .is_some_and(|t| t.w == w && t.h == h && t.texture.format() == format);
        let tex = if reuse {
            existing.expect("checked")
        } else {
            let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("rsing-video-plane"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            PlaneTex {
                texture,
                view,
                w,
                h,
            }
        };
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &tex.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bytes_per_row),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        tex
    }

    /// Render `frame` stretched to fill `rect` (px), clearing with `clear`
    /// first.
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        target: &Target<'_>,
        clear: Color,
        frame: &VideoFrame,
        rect: [f32; 4],
    ) {
        self.draw_with_uv(
            gpu,
            target,
            Some(clear),
            frame,
            rect,
            [0.0, 0.0],
            [1.0, 1.0],
            1.0,
            false,
        );
    }

    /// Draw one frame cover-cropped into `rect`: scaled to fill, centered,
    /// overflow cropped.
    pub fn draw_cover(
        &mut self,
        gpu: &Gpu,
        target: &Target<'_>,
        clear: Color,
        frame: &VideoFrame,
        rect: [f32; 4],
    ) {
        self.draw_cover_composited(gpu, target, Some(clear), frame, rect, 1.0, false);
    }

    /// Cover-crop and alpha-blend one frame over the existing target.
    pub fn draw_cover_alpha(
        &mut self,
        gpu: &Gpu,
        target: &Target<'_>,
        frame: &VideoFrame,
        rect: [f32; 4],
        alpha: f32,
    ) {
        self.draw_cover_composited(gpu, target, None, frame, rect, alpha, false);
    }

    /// Fit one frame into `rect` and blend it over the existing target.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_fitted(
        &mut self,
        gpu: &Gpu,
        target: &Target<'_>,
        frame: &VideoFrame,
        rect: [f32; 4],
        fit: Fit,
        alpha: f32,
    ) {
        let whole = ([0.0, 0.0], [1.0, 1.0]);
        let rect = match fit {
            Fit::Cover => return self.draw_cover_alpha(gpu, target, frame, rect, alpha),
            Fit::Stretch => rect,
            Fit::Contain => contained(frame.display_size(), rect),
        };
        self.draw_with_uv(
            gpu, target, None, frame, rect, whole.0, whole.1, alpha, false,
        );
    }

    /// Cover-crop one frame into a circular slot and alpha-blend it over the
    /// existing target. Used by the background collage of several videos.
    pub fn draw_cover_circle_alpha(
        &mut self,
        gpu: &Gpu,
        target: &Target<'_>,
        frame: &VideoFrame,
        rect: [f32; 4],
        alpha: f32,
    ) {
        self.draw_cover_composited(gpu, target, None, frame, rect, alpha, true);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_cover_composited(
        &mut self,
        gpu: &Gpu,
        target: &Target<'_>,
        clear: Option<Color>,
        frame: &VideoFrame,
        rect: [f32; 4],
        alpha: f32,
        circle_mask: bool,
    ) {
        let (sw, sh) = frame.display_size();
        let (rw, rh) = (rect[2], rect[3]);
        let scale = (rw / sw).max(rh / sh);
        // Fraction of the frame visible in each axis (<= 1 since scale fills
        // the rect); centered offsets crop the overflow symmetrically.
        let uw = (rw / (sw * scale)).min(1.0);
        let vh = (rh / (sh * scale)).min(1.0);
        let uv_scale = [uw, vh];
        let uv_offset = [(1.0 - uw) / 2.0, (1.0 - vh) / 2.0];
        self.draw_with_uv(
            gpu,
            target,
            clear,
            frame,
            rect,
            uv_offset,
            uv_scale,
            alpha,
            circle_mask,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_with_uv(
        &mut self,
        gpu: &Gpu,
        target: &Target<'_>,
        clear: Option<Color>,
        frame: &VideoFrame,
        rect: [f32; 4],
        uv_offset: [f32; 2],
        uv_scale: [f32; 2],
        alpha: f32,
        circle_mask: bool,
    ) {
        #[cfg(target_os = "macos")]
        let copied;
        #[cfg(target_os = "macos")]
        let frame = if frame.is_zero_copy() {
            if !self.import_failed
                && self.draw_zero_copy(
                    gpu,
                    target,
                    clear,
                    frame,
                    rect,
                    uv_offset,
                    uv_scale,
                    alpha,
                    circle_mask,
                )
            {
                return;
            }
            // Copy the surface instead of showing nothing.
            if !self.import_failed {
                self.import_failed = true;
                eprintln!("[video] zero-copy import failed; copying frames instead");
            }
            let Some(planes) = frame.to_cpu_planes() else {
                return;
            };
            copied = planes;
            &copied
        } else {
            frame
        };
        self.draw_planes(
            gpu,
            target,
            clear,
            frame,
            rect,
            uv_offset,
            uv_scale,
            alpha,
            circle_mask,
        );
    }

    /// Zero-copy path (macOS): wrap the CVPixelBuffer's planes as Metal
    /// textures imported into wgpu, then run the same NV12 shader. False when
    /// Metal refuses the surface; nothing was drawn then.
    #[cfg(target_os = "macos")]
    #[allow(clippy::too_many_arguments)]
    fn draw_zero_copy(
        &mut self,
        gpu: &Gpu,
        target: &Target<'_>,
        clear: Option<Color>,
        frame: &VideoFrame,
        rect: [f32; 4],
        uv_offset: [f32; 2],
        uv_scale: [f32; 2],
        alpha: f32,
        circle_mask: bool,
    ) -> bool {
        use metal::foreign_types::ForeignType as _;
        use metal::{MTLPixelFormat, MTLTextureType};
        use wgpu::hal::metal::Api as MetalApi;

        use zero_copy::CvTextureCache;

        if self.cv_cache.is_none() {
            let hal_dev = unsafe { gpu.device.as_hal::<MetalApi>() };
            self.cv_cache = hal_dev.and_then(|hal| {
                let mtl = hal.raw_device().lock();
                unsafe { CvTextureCache::new(mtl.as_ptr() as *mut std::ffi::c_void) }
            });
        }
        let Some(cache) = &self.cv_cache else {
            return false;
        };
        cache.flush();

        let pb = frame.cv_pixel_buffer as *mut std::ffi::c_void;
        let (cw, ch) = (chroma_size(frame.width), chroma_size(frame.height));
        let import = |plane, w: u32, h: u32, metal_format, format| {
            // SAFETY: `frame` retains the pixel buffer, whose format and plane
            // sizes were checked when the frame was created.
            unsafe {
                let (texture, guard) = cache.texture_from_pixel_buffer(
                    pb,
                    w as usize,
                    h as usize,
                    plane,
                    metal_format,
                )?;
                let size = wgpu::hal::CopyExtent {
                    width: w,
                    height: h,
                    depth: 1,
                };
                let texture = wgpu::hal::metal::Device::texture_from_raw(
                    texture,
                    format,
                    MTLTextureType::D2,
                    1,
                    1,
                    size,
                );
                Some((texture, guard))
            }
        };
        let y = import(
            0,
            frame.width,
            frame.height,
            MTLPixelFormat::R8Unorm,
            wgpu::TextureFormat::R8Unorm,
        );
        let uv = import(
            1,
            cw,
            ch,
            MTLPixelFormat::RG8Unorm,
            wgpu::TextureFormat::Rg8Unorm,
        );
        let (Some((hal_y, y_guard)), Some((hal_uv, uv_guard))) = (y, uv) else {
            return false;
        };
        let desc = |format, w, h| wgpu::TextureDescriptor {
            label: Some("rsing-video-zerocopy"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        };
        let y_tex = unsafe {
            gpu.device.create_texture_from_hal::<MetalApi>(
                hal_y,
                &desc(wgpu::TextureFormat::R8Unorm, frame.width, frame.height),
            )
        };
        let uv_tex = unsafe {
            gpu.device.create_texture_from_hal::<MetalApi>(
                hal_uv,
                &desc(wgpu::TextureFormat::Rg8Unorm, cw, ch),
            )
        };
        let y_view = y_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let uv_view = uv_tex.create_view(&wgpu::TextureViewDescriptor::default());

        submit_frame(
            gpu,
            target,
            clear,
            frame,
            rect,
            uv_offset,
            uv_scale,
            alpha,
            circle_mask,
            &self.pipeline,
            &self.uniform_buf,
            &self.sampler,
            &[&y_view, &uv_view, &y_view],
        );
        // wgpu keeps the textures alive for in-flight commands, but only the
        // guards keep the decoder from writing its next picture into them.
        gpu.queue
            .on_submitted_work_done(move || drop((y_guard, uv_guard)));
        true
    }

    /// CPU-planes path.
    #[allow(clippy::too_many_arguments)]
    fn draw_planes(
        &mut self,
        gpu: &Gpu,
        target: &Target<'_>,
        clear: Option<Color>,
        frame: &VideoFrame,
        rect: [f32; 4],
        uv_offset: [f32; 2],
        uv_scale: [f32; 2],
        alpha: f32,
        circle_mask: bool,
    ) {
        use wgpu::TextureFormat::{R8Unorm, Rg8Unorm, Rgba8Unorm};

        let (cw, ch) = (chroma_size(frame.width), frame.chroma_height() as u32);
        let (luma, chroma) = (&frame.planes[0], frame.planes.get(1));
        let (luma_fmt, luma_row) = match frame.chroma {
            Chroma::Packed { row_bytes } => (Rg8Unorm, row_bytes),
            _ => (R8Unorm, frame.width),
        };
        let chroma_row = frame.chroma_row_bytes() as u32;
        let (chroma_fmt, chroma, chroma_row) = match (frame.chroma, chroma) {
            (Chroma::Packed { row_bytes }, _) => (Rgba8Unorm, luma, row_bytes),
            (_, None) => return,
            (_, Some(chroma)) if frame.nv12 => (Rg8Unorm, chroma, chroma_row),
            (_, Some(chroma)) => (R8Unorm, chroma, chroma_row),
        };

        let mut old_y = self.y.take();
        let mut old_uv_u = self.uv_u.take();
        let mut old_v = self.v.take();
        self.y = Some(Self::upload_plane(
            gpu,
            old_y.take(),
            frame.width,
            frame.height,
            luma_fmt,
            luma,
            luma_row,
        ));
        self.uv_u = Some(Self::upload_plane(
            gpu,
            old_uv_u.take(),
            cw,
            ch,
            chroma_fmt,
            chroma,
            chroma_row,
        ));
        self.v =
            frame.planes.get(2).filter(|_| !frame.nv12).map(|plane| {
                Self::upload_plane(gpu, old_v.take(), cw, ch, R8Unorm, plane, chroma_row)
            });

        let y_ref = self.y.as_ref().expect("y uploaded");
        let uv_ref = self.uv_u.as_ref().expect("uv uploaded");
        // The others reuse the luma view for the (unused) third binding.
        let v_view = match &self.v {
            Some(v) => &v.view,
            None => &y_ref.view,
        };
        submit_frame(
            gpu,
            target,
            clear,
            frame,
            rect,
            uv_offset,
            uv_scale,
            alpha,
            circle_mask,
            &self.pipeline,
            &self.uniform_buf,
            &self.sampler,
            &[&y_ref.view, &uv_ref.view, v_view],
        );
    }
}

/// Write uniforms, build the bind group from the three plane views and run
/// the video render pass.
#[allow(clippy::too_many_arguments)]
fn submit_frame(
    gpu: &Gpu,
    target: &Target<'_>,
    clear: Option<Color>,
    frame: &VideoFrame,
    rect: [f32; 4],
    uv_offset: [f32; 2],
    uv_scale: [f32; 2],
    alpha: f32,
    circle_mask: bool,
    pipeline: &wgpu::RenderPipeline,
    uniform_buf: &wgpu::Buffer,
    sampler: &wgpu::Sampler,
    views: &[&wgpu::TextureView; 3],
) {
    let device = &gpu.device;
    let queue = &gpu.queue;
    // From the right edge to the left.
    let (uv_offset, uv_scale) = if frame.mirrored {
        (
            [uv_offset[0] + uv_scale[0], uv_offset[1]],
            [-uv_scale[0], uv_scale[1]],
        )
    } else {
        (uv_offset, uv_scale)
    };
    let layout = match frame.chroma {
        Chroma::Packed { .. } => 2.0,
        _ if frame.nv12 => 1.0,
        _ => 0.0,
    };
    queue.write_buffer(
        uniform_buf,
        0,
        cast_slice(&[Uniforms {
            target_size: [target.width as f32, target.height as f32],
            _pad0: [0.0; 2],
            rect,
            flags: [
                layout,
                alpha.clamp(0.0, 1.0),
                if circle_mask { 1.0 } else { 0.0 },
                0.0,
            ],
            uv_offset,
            uv_scale,
            color: frame.color_factors(),
        }]),
    );

    let entries = [
        wgpu::BindGroupEntry {
            binding: 0,
            resource: uniform_buf.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: 1,
            resource: wgpu::BindingResource::TextureView(views[0]),
        },
        wgpu::BindGroupEntry {
            binding: 2,
            resource: wgpu::BindingResource::TextureView(views[1]),
        },
        wgpu::BindGroupEntry {
            binding: 3,
            resource: wgpu::BindingResource::TextureView(views[2]),
        },
        wgpu::BindGroupEntry {
            binding: 4,
            resource: wgpu::BindingResource::Sampler(sampler),
        },
    ];
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("rsing-video-bind-group"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &entries,
    });

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("rsing-video-frame"),
    });
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("rsing-video-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target.view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: match clear {
                        Some(clear) => {
                            let clear = clear.resolved();
                            wgpu::LoadOp::Clear(wgpu::Color {
                                r: clear.0[0] as f64,
                                g: clear.0[1] as f64,
                                b: clear.0[2] as f64,
                                a: clear.0[3] as f64,
                            })
                        }
                        None => wgpu::LoadOp::Load,
                    },
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.draw(0..6, 0..1);
    }
    queue.submit([encoder.finish()]);
}
