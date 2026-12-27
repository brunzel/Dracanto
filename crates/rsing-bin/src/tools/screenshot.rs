//! A picture of the screen. The frame is drawn on a texture of its own instead
//! of the window, and a thread reads it back and writes the file.

use super::*;
use rsing_platform::folders;
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};

type Saved = Result<PathBuf, String>;

#[derive(Default)]
pub struct Camera {
    /// The next frame becomes a picture in this folder.
    wanted: Option<PathBuf>,
    /// One picture at a time: a large one takes memory.
    developing: Option<Receiver<Saved>>,
}

impl Camera {
    pub fn want(&mut self, folder: PathBuf) {
        if self.developing.is_none() {
            self.wanted = Some(folder);
        }
    }

    #[cfg(test)]
    pub fn wants(&self) -> bool {
        self.wanted.is_some()
    }

    /// The texture to draw on, and where to send it afterwards.
    pub fn take(
        &mut self,
        gpu: &Gpu,
        format: wgpu::TextureFormat,
        [width, height]: [u32; 2],
    ) -> Option<(wgpu::Texture, Sender<wgpu::Texture>)> {
        let folder = self.wanted.take()?;
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rsing-screenshot"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let (send, drawn) = channel::<wgpu::Texture>();
        let (answer, saved) = channel();
        self.developing = Some(saved);
        let gpu = Gpu {
            instance: gpu.instance.clone(),
            adapter: gpu.adapter.clone(),
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
        };
        let develop = move || {
            // Without a picture nobody presses the button in vain: say so.
            let result = match drawn.recv() {
                Ok(texture) => develop(&gpu, &texture, &folder),
                Err(_) => Err("the frame was not drawn".into()),
            };
            let _ = answer.send(result);
        };
        let thread = std::thread::Builder::new().name("rsing-screenshot".into());
        // A thread that does not start drops its sender, and `poll` tells it.
        let _ = thread.spawn(develop);
        Some((texture, send))
    }

    /// The path of a finished picture, or why there is none.
    pub fn poll(&mut self) -> Option<Saved> {
        let result = match self.developing.as_ref()?.try_recv() {
            Err(TryRecvError::Empty) => return None,
            Ok(result) => result,
            Err(TryRecvError::Disconnected) => Err("the thread has ended".into()),
        };
        self.developing = None;
        Some(result)
    }
}

fn develop(gpu: &Gpu, texture: &wgpu::Texture, folder: &std::path::Path) -> Saved {
    let (width, height) = (texture.width(), texture.height());
    let mut pixels = rsing_render::readback_rgba8(gpu, texture, width, height);
    to_opaque_rgba(&mut pixels, texture.format())?;
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let name = format!("{} {}", rsing_ui::GAME_NAME, folders::file_time());
    let path = folders::free_path(folder, &name, "png");
    rsing_render::save_rgba8_png(&path, width, height, &pixels)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// The window has its own order of colors, and what lies behind it is nobody's
/// business.
fn to_opaque_rgba(pixels: &mut [u8], format: wgpu::TextureFormat) -> Result<(), String> {
    use wgpu::TextureFormat::{Bgra8Unorm, Bgra8UnormSrgb, Rgba8Unorm, Rgba8UnormSrgb};
    let swap = match format {
        Bgra8Unorm | Bgra8UnormSrgb => true,
        Rgba8Unorm | Rgba8UnormSrgb => false,
        other => return Err(format!("no pictures of {other:?}")),
    };
    for pixel in pixels.chunks_exact_mut(4) {
        if swap {
            pixel.swap(0, 2);
        }
        pixel[3] = 255;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_come_in_the_order_of_the_file() {
        let window = [1, 2, 3, 0, 4, 5, 6, 128];
        let mut pixels = window;
        to_opaque_rgba(&mut pixels, wgpu::TextureFormat::Bgra8Unorm).unwrap();
        assert_eq!(pixels, [3, 2, 1, 255, 6, 5, 4, 255]);
        let mut pixels = window;
        to_opaque_rgba(&mut pixels, wgpu::TextureFormat::Rgba8Unorm).unwrap();
        assert_eq!(pixels, [1, 2, 3, 255, 4, 5, 6, 255]);
        let wide = wgpu::TextureFormat::Rgba16Float;
        assert!(to_opaque_rgba(&mut pixels, wide).is_err());
    }

    #[test]
    fn a_picture_is_drawn_read_back_and_saved_beside_an_older_one() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let folder = std::env::temp_dir().join(format!("rsing-shot-{}", std::process::id()));
        let mut paths = Vec::new();
        for _ in 0..2 {
            let mut camera = Camera::default();
            let format = wgpu::TextureFormat::Bgra8Unorm;
            assert!(camera.take(&gpu, format, [70, 40]).is_none());
            camera.want(folder.clone());
            let (texture, develop) = camera.take(&gpu, format, [70, 40]).unwrap();
            let view = texture.create_view(&Default::default());
            let target = Target::from_texture(&view, &texture);
            let mut renderer = Renderer::new_with_format(gpu_of(&gpu), format);
            let mut text = TextRenderer::new();
            let red = rsing_render::Color::rgba(1.0, 0.0, 0.0, 1.0);
            renderer.render(&mut text.atlas, &target, Some(red), &DrawList::new());
            camera.want(folder.clone());
            assert!(!camera.wants(), "one after the other");
            develop.send(texture.clone()).unwrap();
            let path = loop {
                match camera.poll() {
                    Some(saved) => break saved.unwrap(),
                    None => std::thread::sleep(std::time::Duration::from_millis(5)),
                }
            };
            let picture = rsing_render::load_image_rgba8(&path).unwrap();
            assert_eq!((picture.width, picture.height), (70, 40));
            assert_eq!(picture.rgba[..4], [255, 0, 0, 255]);
            paths.push(path);
        }
        assert_ne!(paths[0], paths[1]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    fn gpu_of(gpu: &Gpu) -> Gpu {
        Gpu {
            instance: gpu.instance.clone(),
            adapter: gpu.adapter.clone(),
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
        }
    }

    #[test]
    fn a_frame_that_never_comes_ends_the_wait() {
        let mut camera = Camera::default();
        let (answer, saved) = channel();
        camera.developing = Some(saved);
        assert!(camera.poll().is_none());
        drop(answer);
        assert!(camera.poll().unwrap().is_err());
        camera.want("somewhere".into());
        assert!(camera.wants());
    }
}
