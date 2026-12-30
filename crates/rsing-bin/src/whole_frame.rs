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

/// How the window is set up. `Fifo` exists everywhere and never shows parts of two
/// frames. `AutoVsync` would take `FifoRelaxed` where the driver offers it, which
/// shows a late frame in the middle of the picture.
pub(crate) fn window_setup(
    format: wgpu::TextureFormat,
    alpha_mode: wgpu::CompositeAlphaMode,
    size: winit::dpi::PhysicalSize<u32>,
) -> wgpu::SurfaceConfiguration {
    wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        width: size.width.max(1),
        height: size.height.max(1),
        present_mode: wgpu::PresentMode::Fifo,
        alpha_mode,
        view_formats: vec![],
        desired_maximum_frame_latency: 2,
    }
}

/// Keeps the sheet from frame to frame, as long as the window stays the same.
#[derive(Default)]
pub(crate) struct WholeFrames {
    sheet: Option<Sheet>,
}

/// What a frame for the window is drawn on.
#[derive(Clone)]
pub(crate) struct Sheet {
    texture: wgpu::Texture,
    copy: Arc<TextureBlitter>,
}

impl WholeFrames {
    /// A sheet in the size and format of the image that the window shows next.
    pub(crate) fn sheet(&mut self, device: &wgpu::Device, window: &wgpu::Texture) -> Sheet {
        let fits = |sheet: &Sheet| {
            sheet.texture.size() == window.size() && sheet.texture.format() == window.format()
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
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            }),
            copy: Arc::new(TextureBlitter::new(device, window.format())),
        };
        self.sheet.insert(sheet).clone()
    }
}

impl Sheet {
    pub(crate) fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }

    /// Puts the finished frame on the image of the window. It is drawn and not
    /// copied, because OpenGL allows nothing else there, and nothing is cleared
    /// before.
    pub(crate) fn hand_over(&self, gpu: &Gpu, window: &wgpu::Texture) {
        let view =
            |texture: &wgpu::Texture| texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("rsing-whole-frame"),
            });
        self.copy.copy(
            &gpu.device,
            &mut encoder,
            &view(&self.texture),
            &view(window),
        );
        gpu.queue.submit([encoder.finish()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_render::{
        create_gpu, offscreen_target, readback_rgba8, Color, DrawList, Renderer, Target,
        TextRenderer,
    };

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

    #[test]
    fn the_window_shows_a_frame_only_when_it_is_finished() {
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
        let (window, _) = offscreen_target(&gpu.device, w, h);
        draw(&window, Some(RED), &DrawList::new());
        let before = readback_rgba8(&gpu, &window, w, h);

        let sheet = WholeFrames::default().sheet(&gpu.device, &window);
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
        let window = |w, h| offscreen_target(&gpu.device, w, h).0;
        let mut frames = WholeFrames::default();
        let first = frames.sheet(&gpu.device, &window(64, 40)).texture;
        assert_eq!(
            first,
            frames.sheet(&gpu.device, &window(64, 40)).texture,
            "no new memory for every frame"
        );
        let larger = frames.sheet(&gpu.device, &window(80, 40)).texture;
        assert_ne!(first, larger);
        assert_eq!((larger.width(), larger.height()), (80, 40));
    }

    #[test]
    fn a_late_frame_never_cuts_the_picture() {
        let setup = |w, h| {
            window_setup(
                wgpu::TextureFormat::Bgra8Unorm,
                wgpu::CompositeAlphaMode::Auto,
                winit::dpi::PhysicalSize::new(w, h),
            )
        };
        assert_eq!(setup(1920, 1200).present_mode, wgpu::PresentMode::Fifo);
        // A minimized window has no size, and a surface needs one.
        assert_eq!((setup(0, 0).width, setup(0, 0).height), (1, 1));
    }
}
