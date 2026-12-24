//! Cover pictures of songs. Reading, decoding and scaling happen on worker
//! threads; the screens say what they show and draw what has arrived.

use std::cell::Cell;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Condvar, Mutex};

use rsing_render::{Gpu, ImageData, ImageTexture};

/// Pixels per side: as large as the selected cover on a 1440p screen.
const SIZE: u32 = 512;
/// Textures are a megabyte each.
const LIMIT: usize = 64;
const UPLOADS_PER_FRAME: usize = 2;
const FADE_MS: f64 = 120.0;
const WORKERS: usize = 2;

struct Cover {
    /// `None` when the file is missing or damaged, so that it is not tried
    /// again in every frame.
    texture: Option<ImageTexture>,
    age_ms: f64,
    used: Cell<u64>,
}

/// What the workers should do next, most urgent first. Every frame writes the
/// list anew, so songs that have scrolled away cost nothing.
#[derive(Default)]
struct Wanted {
    queue: VecDeque<PathBuf>,
    /// Taken by a worker and not yet collected.
    busy: Vec<PathBuf>,
    stop: bool,
}

type Shared = Arc<(Mutex<Wanted>, Condvar)>;

pub(super) struct Covers {
    cache: HashMap<PathBuf, Cover>,
    wanted: Shared,
    ready: mpsc::Receiver<(PathBuf, Option<ImageData>)>,
    frame: u64,
}

impl Covers {
    pub fn new() -> Self {
        let wanted = Shared::default();
        // The bound stops the workers while no screen collects the pictures.
        let (sender, ready) = mpsc::sync_channel(UPLOADS_PER_FRAME);
        for _ in 0..WORKERS {
            let (wanted, sender) = (Arc::clone(&wanted), sender.clone());
            std::thread::Builder::new()
                .name("rsing-covers".into())
                .spawn(move || work(&wanted, &sender))
                .expect("spawn cover worker");
        }
        Self {
            cache: HashMap::new(),
            wanted,
            ready,
            frame: 0,
        }
    }

    /// Take over finished pictures, a few per frame, and forget the ones that
    /// were not shown for the longest time.
    pub fn begin_frame(&mut self, gpu: &Gpu, dt_ms: f64) {
        self.frame += 1;
        for cover in self.cache.values_mut() {
            cover.age_ms += dt_ms.max(0.0);
        }
        for _ in 0..UPLOADS_PER_FRAME {
            let Ok((path, picture)) = self.ready.try_recv() else {
                break;
            };
            self.lock().busy.retain(|busy| *busy != path);
            let texture = picture.map(|data| ImageTexture::from_rgba8(gpu, &data));
            self.insert(path, texture);
        }
        while self.cache.len() > LIMIT {
            let oldest = self.cache.iter().min_by_key(|(_, cover)| cover.used.get());
            match oldest.map(|(path, cover)| (path.clone(), cover.used.get())) {
                // Shown in the last frame, so it will be needed again.
                Some((path, used)) if used + 1 < self.frame => self.cache.remove(&path),
                _ => break,
            };
        }
    }

    fn insert(&mut self, path: PathBuf, texture: Option<ImageTexture>) {
        let cover = Cover {
            texture,
            age_ms: 0.0,
            used: Cell::new(self.frame),
        };
        self.cache.insert(path, cover);
    }

    /// Load these pictures, most urgent first, instead of all earlier wishes.
    pub fn want<'a>(&self, paths: impl IntoIterator<Item = &'a Path>) {
        let mut wanted = self.lock();
        wanted.queue.clear();
        for path in paths {
            let known = self.cache.contains_key(path)
                || wanted.busy.iter().any(|busy| busy == path)
                || wanted.queue.iter().any(|queued| queued == path);
            if !known && wanted.queue.len() < LIMIT / 2 {
                wanted.queue.push_back(path.to_path_buf());
            }
        }
        if !wanted.queue.is_empty() {
            self.wanted.1.notify_all();
        }
    }

    /// The picture and how far it has faded in.
    pub fn get(&self, path: &Path) -> Option<(&ImageTexture, f32)> {
        let cover = self.cache.get(path)?;
        cover.used.set(self.frame);
        let alpha = if rsing_ui::motion::policy().reduced() {
            1.0
        } else {
            (cover.age_ms / FADE_MS).min(1.0) as f32
        };
        Some((cover.texture.as_ref()?, alpha))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Wanted> {
        self.wanted.0.lock().expect("cover queue")
    }

    /// Scenes show finished pictures without waiting for a worker.
    #[cfg(test)]
    pub fn set(&mut self, path: PathBuf, texture: ImageTexture) {
        self.insert(path.clone(), Some(texture));
        self.cache.get_mut(&path).unwrap().age_ms = FADE_MS;
    }

    /// Scenes stop in the middle of the fade.
    #[cfg(test)]
    pub fn fade_in(&mut self, share: f64) {
        for cover in self.cache.values_mut() {
            cover.age_ms = FADE_MS * share;
        }
    }
}

impl Drop for Covers {
    fn drop(&mut self) {
        self.lock().stop = true;
        self.wanted.1.notify_all();
    }
}

fn work(shared: &Shared, ready: &mpsc::SyncSender<(PathBuf, Option<ImageData>)>) {
    loop {
        let path = {
            let mut wanted = shared.0.lock().expect("cover queue");
            loop {
                if wanted.stop {
                    return;
                }
                if let Some(path) = wanted.queue.pop_front() {
                    wanted.busy.push(path.clone());
                    break path;
                }
                wanted = shared.1.wait(wanted).expect("cover queue");
            }
        };
        let picture =
            rsing_render::load_image_rgba8(&path).map(|data| rsing_render::to_square(data, SIZE));
        if ready.send((path, picture)).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn picture(folder: &Path, name: &str) -> PathBuf {
        let path = folder.join(name);
        rsing_render::save_rgba8_png(&path, 8, 8, &[200; 8 * 8 * 4]).unwrap();
        path
    }

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("rsing-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// Frames until `done`, with the number of pictures that arrived in each.
    fn frames(covers: &mut Covers, gpu: &Gpu, done: impl Fn(&Covers) -> bool) -> Vec<usize> {
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut arrived = Vec::new();
        while !done(covers) {
            assert!(Instant::now() < deadline, "covers never arrived");
            let before = covers.cache.len();
            covers.begin_frame(gpu, 16.0);
            arrived.push(covers.cache.len().saturating_sub(before));
            std::thread::sleep(Duration::from_millis(1));
        }
        arrived
    }

    #[test]
    fn pictures_arrive_in_portions_and_failures_are_remembered() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let folder = folder("covers");
        let mut paths: Vec<_> = (0..9)
            .map(|i| picture(&folder, &format!("{i}.png")))
            .collect();
        let broken = folder.join("broken.jpg");
        std::fs::write(&broken, b"no picture").unwrap();
        paths.push(broken.clone());
        paths.push(folder.join("missing.jpg"));

        let mut covers = Covers::new();
        covers.want(paths.iter().map(PathBuf::as_path));
        assert!(
            covers.get(&paths[0]).is_none(),
            "nothing is loaded in place"
        );
        let arrived = frames(&mut covers, &gpu, |c| c.cache.len() == paths.len());
        assert!(arrived.iter().all(|&n| n <= UPLOADS_PER_FRAME));

        covers.begin_frame(&gpu, FADE_MS);
        assert!(paths[..9].iter().all(|p| covers.get(p).unwrap().1 == 1.0));
        // Neither a damaged nor a missing file is asked for again.
        assert!(covers.get(&broken).is_none());
        covers.want(paths.iter().map(PathBuf::as_path));
        assert!(covers.lock().queue.is_empty());
        drop(covers);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn covers_fade_in_and_only_those_off_screen_are_forgotten() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let texture = || {
            let data = ImageData {
                width: 1,
                height: 1,
                rgba: vec![255; 4],
            };
            ImageTexture::from_rgba8(&gpu, &data)
        };
        let name = |i: usize| PathBuf::from(format!("{i}.png"));
        let mut covers = Covers::new();
        covers.insert(name(0), Some(texture()));
        for alpha in [0.0, 0.5, 1.0, 1.0] {
            assert_eq!(covers.get(&name(0)).unwrap().1, alpha);
            covers.begin_frame(&gpu, FADE_MS / 2.0);
        }
        for i in 0..LIMIT + 10 {
            covers.begin_frame(&gpu, 16.0);
            covers.get(&name(0)); // on screen all the time
            covers.set(name(i), texture());
        }
        covers.begin_frame(&gpu, 16.0);
        assert_eq!(covers.cache.len(), LIMIT);
        assert!(covers.get(&name(0)).is_some());
        assert!(covers.get(&name(1)).is_none());
        assert!(covers.get(&name(LIMIT + 9)).is_some());
        // A screen that shows more than the limit keeps all of it.
        for i in 0..LIMIT + 10 {
            covers.set(name(i), texture());
        }
        for _ in 0..3 {
            for i in 0..LIMIT + 10 {
                assert!(covers.get(&name(i)).is_some());
            }
            covers.begin_frame(&gpu, 16.0);
        }
        assert_eq!(covers.cache.len(), LIMIT + 10);
    }

    #[test]
    fn new_wishes_replace_old_ones() {
        let covers = Covers::new();
        // Keep the workers away from the queue.
        let names: Vec<_> = (0..100).map(|i| PathBuf::from(format!("/{i}"))).collect();
        let mut wanted = covers.lock();
        wanted.busy = names[98..].to_vec();
        drop(wanted);
        covers.want(names[..90].iter().map(PathBuf::as_path));
        covers.want(names[95..].iter().map(PathBuf::as_path));
        let wanted = covers.lock();
        assert!(wanted.queue.len() <= 3);
        assert!(wanted.queue.iter().all(|p| names[95..98].contains(p)));
    }
}
