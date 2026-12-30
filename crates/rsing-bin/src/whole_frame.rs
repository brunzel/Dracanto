//! The window only ever gets whole frames.
//!
//! A frame takes several submissions to the graphics card, and the first of them
//! covers everything with the background. Drawn straight on the image of the
//! window, such an unfinished frame can be seen where the system shows the image
//! too early: as a veil in the color of the theme over all covers and texts. So a
//! frame is drawn on a sheet of its own, and the window gets it in one step.

use rsing_render::Gpu;
use std::sync::Arc;
use wgpu::util::TextureBlitter;

/// Knows how the window takes a frame, and keeps the sheet from frame to frame as
/// long as the window stays the same.
pub(crate) struct WholeFrames {
    offered: wgpu::TextureUsages,
    sheet: Option<Sheet>,
}

/// What a frame for the window is drawn on.
#[derive(Clone)]
pub(crate) struct Sheet {
    texture: wgpu::Texture,
    /// Draws the frame on a window that takes no copies.
    painter: Option<Arc<TextureBlitter>>,
}

impl WholeFrames {
    /// For a window whose images offer these usages.
    pub(crate) fn new(offered: wgpu::TextureUsages) -> Self {
        Self {
            offered,
            sheet: None,
        }
    }

    /// How the window is set up. `Fifo` exists everywhere and never shows parts of
    /// two frames. `AutoVsync` would take `FifoRelaxed` where the driver offers it,
    /// which shows a late frame in the middle of the picture.
    pub(crate) fn window_setup(
        &self,
        format: wgpu::TextureFormat,
        alpha_mode: wgpu::CompositeAlphaMode,
        size: winit::dpi::PhysicalSize<u32>,
    ) -> wgpu::SurfaceConfiguration {
        wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | (self.offered & wgpu::TextureUsages::COPY_DST),
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        }
    }

    /// A sheet in the size and format of the image that the window shows next.
    pub(crate) fn sheet(&mut self, device: &wgpu::Device, window: &wgpu::Texture) -> Sheet {
        let copies = window.usage().contains(wgpu::TextureUsages::COPY_DST);
        let fits = |sheet: &Sheet| {
            sheet.texture.size() == window.size()
                && sheet.texture.format() == window.format()
                && sheet.painter.is_none() == copies
        };
        if let Some(sheet) = self.sheet.as_ref().filter(|sheet| fits(sheet)) {
            return sheet.clone();
        }
        let sheet = Sheet {
            texture: device.create_texture(&wgpu::TextureDescriptor {
                label: Some("rsing-whole-frame"),
                size: window.size(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: window.format(),
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | if copies {
                        wgpu::TextureUsages::COPY_SRC
                    } else {
                        wgpu::TextureUsages::TEXTURE_BINDING
                    },
                view_formats: &[],
            }),
            painter: (!copies).then(|| Arc::new(TextureBlitter::new(device, window.format()))),
        };
        self.sheet.insert(sheet).clone()
    }
}

impl Sheet {
    pub(crate) fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }

    /// Puts the finished frame on the image of the window. A copy of the whole image
    /// needs no clearing before. OpenGL takes no copies there; the frame is drawn
    /// then, and wgpu makes the image black in the same submission just before.
    pub(crate) fn hand_over(&self, gpu: &Gpu, window: &wgpu::Texture) {
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("rsing-whole-frame"),
            });
        if let Some(painter) = &self.painter {
            let view = |texture: &wgpu::Texture| {
                texture.create_view(&wgpu::TextureViewDescriptor::default())
            };
            painter.copy(
                &gpu.device,
                &mut encoder,
                &view(&self.texture),
                &view(window),
            );
        } else {
            encoder.copy_texture_to_texture(
                self.texture.as_image_copy(),
                window.as_image_copy(),
                window.size(),
            );
        }
        gpu.queue.submit([encoder.finish()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_render::{
        create_gpu, readback_rgba8, Color, DrawList, Renderer, Target, TextRenderer,
    };
    use wgpu::TextureUsages;

    const RED: Color = Color::rgb8(255, 0, 0);
    const GREEN: Color = Color::rgb8(0, 255, 0);
    const BLUE: Color = Color::rgb8(0, 0, 255);

    fn handles(gpu: &Gpu) -> Gpu {
        Gpu {
            instance: gpu.instance.clone(),
            adapter: gpu.adapter.clone(),
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
        }
    }

    /// An image as a window gives it: one that takes copies, or one that does not.
    fn window_image(gpu: &Gpu, [width, height]: [u32; 2], copies: bool) -> wgpu::Texture {
        let copied = if copies {
            TextureUsages::COPY_DST
        } else {
            TextureUsages::empty()
        };
        gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC | copied,
            view_formats: &[],
        })
    }

    #[test]
    fn a_window_that_takes_copies_shows_a_frame_only_when_it_is_finished() {
        shows_only_finished_frames(true);
    }

    #[test]
    fn a_window_without_copies_shows_a_frame_only_when_it_is_finished() {
        shows_only_finished_frames(false);
    }

    fn shows_only_finished_frames(copies: bool) {
        let Some(gpu) = create_gpu() else {
            eprintln!("skipped: no GPU");
            return;
        };
        let (w, h) = (64, 40);
        let mut renderer = Renderer::new(handles(&gpu));
        let mut text = TextRenderer::new();
        let mut draw = |texture: &wgpu::Texture, clear, list: &DrawList| {
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let target = Target::from_texture(&view, texture);
            renderer.render(&mut text.atlas, &target, clear, list);
        };
        let pixel = |pixels: &[u8], x: u32, y: u32| {
            let at = ((y * w + x) * 4) as usize;
            pixels[at..at + 4].to_vec()
        };
        // It still shows the frame before.
        let window = window_image(&gpu, [w, h], copies);
        draw(&window, Some(RED), &DrawList::new());
        let before = readback_rgba8(&gpu, &window, w, h);

        let sheet = WholeFrames::new(TextureUsages::RENDER_ATTACHMENT).sheet(&gpu.device, &window);
        assert_eq!(sheet.painter.is_none(), copies);
        draw(sheet.texture(), Some(BLUE), &DrawList::new());
        assert_eq!(
            readback_rgba8(&gpu, &window, w, h),
            before,
            "the background alone is not for the window"
        );
        let mut rest = DrawList::new();
        rest.rrect(0.0, 0.0, 32.0, 20.0, 0.0, GREEN);
        draw(sheet.texture(), None, &rest);
        assert_eq!(readback_rgba8(&gpu, &window, w, h), before);

        sheet.hand_over(&gpu, &window);
        let after = readback_rgba8(&gpu, &window, w, h);
        assert_eq!(pixel(&after, 8, 8), [0, 255, 0, 255], "upper left");
        for (x, y) in [(0, h - 1), (w - 1, 0), (w - 1, h - 1)] {
            assert_eq!(pixel(&after, x, y), [0, 0, 255, 255], "{x}, {y}");
        }
    }

    #[test]
    fn the_sheet_is_kept_until_the_window_changes() {
        let Some(gpu) = create_gpu() else {
            eprintln!("skipped: no GPU");
            return;
        };
        let window = |w, h| window_image(&gpu, [w, h], true);
        let mut frames = WholeFrames::new(TextureUsages::RENDER_ATTACHMENT);
        let first = frames.sheet(&gpu.device, &window(64, 40)).texture;
        assert_eq!(
            first,
            frames.sheet(&gpu.device, &window(64, 40)).texture,
            "no new memory for every frame"
        );
        let larger = frames.sheet(&gpu.device, &window(80, 40)).texture;
        assert_ne!(first, larger);
        assert_eq!((larger.width(), larger.height()), (80, 40));
        let painted = frames.sheet(&gpu.device, &window_image(&gpu, [80, 40], false));
        assert_ne!(larger, painted.texture, "it has to be drawn and not copied");
    }

    fn setup(offered: TextureUsages, w: u32, h: u32) -> wgpu::SurfaceConfiguration {
        WholeFrames::new(offered).window_setup(
            wgpu::TextureFormat::Bgra8Unorm,
            wgpu::CompositeAlphaMode::Auto,
            winit::dpi::PhysicalSize::new(w, h),
        )
    }

    #[test]
    fn a_late_frame_never_cuts_the_picture() {
        let window = setup(TextureUsages::RENDER_ATTACHMENT, 1920, 1200);
        assert_eq!(window.present_mode, wgpu::PresentMode::Fifo);
        // A minimized window has no size, and a surface needs one.
        let minimized = setup(TextureUsages::RENDER_ATTACHMENT, 0, 0);
        assert_eq!((minimized.width, minimized.height), (1, 1));
    }

    #[test]
    fn the_window_is_asked_for_copies_only_where_it_offers_them() {
        let drawn = TextureUsages::RENDER_ATTACHMENT;
        assert_eq!(setup(drawn, 64, 40).usage, drawn);
        let copied = drawn | TextureUsages::COPY_DST;
        let offered = copied | TextureUsages::COPY_SRC | TextureUsages::TEXTURE_BINDING;
        assert_eq!(setup(offered, 64, 40).usage, copied);
    }
}
