//! One background worker per game. Song time always belongs to the audio output.
//! Processing can stop, miss a deadline or fail without blocking the stage.

mod cache;
pub mod model;
pub mod trial;

use demucs_core::{
    demucs::SeparateOptions, Backend, Demucs, LoadOptions, ModelVariant, StemId, StemSelection,
};
use rsing_audio::{resample::resample_into, Backing, DecodedAudio};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex, Weak};
use std::time::{Duration, Instant};

const RATE: usize = 44_100;
const MAX_PCM: usize = 256 * 1024 * 1024;

pub struct Request {
    pub mix: Arc<DecodedAudio>,
    pub output: Weak<Backing>,
    pub instrumental: Option<PathBuf>,
    pub vocals: Option<PathBuf>,
    pub gain: f32,
    pub model: Option<PathBuf>,
    pub cache: PathBuf,
}

impl Request {
    fn block_len(&self) -> usize {
        self.mix.sample_rate as usize * self.mix.channels
    }
    fn publish(&self, data: Vec<f32>, vocals: Option<Vec<f32>>) -> bool {
        self.output
            .upgrade()
            .is_some_and(|o| o.publish(data, vocals))
    }
    fn live(&self) -> bool {
        self.output.strong_count() != 0
    }
    fn file(&self, path: Option<&Path>) -> Option<DecodedAudio> {
        let path = path?;
        let audio = rsing_audio::decode_audio_limited(path, MAX_PCM).ok()?;
        // Never attach a different edit or a truncated recording to the song clock.
        if !(1..=2).contains(&audio.channels)
            || audio.frames() == 0
            || (self.mix.duration_ms() - audio.duration_ms()).abs() > 1500.0
        {
            return None;
        }
        Some(audio)
    }
    fn provided(&self) -> bool {
        let inst = self.file(self.instrumental.as_deref());
        let vocals = self.file(self.vocals.as_deref());
        if inst.is_none() && vocals.is_none() {
            return false;
        }
        if let Some(output) = self.output.upgrade() {
            output.mark_supplied();
        }
        let mut a = (0usize, 0.0);
        let mut b = (0usize, 0.0);
        for original in self.mix.samples.chunks(self.block_len()) {
            let convert = |audio: &DecodedAudio, pos: &mut (usize, f64)| {
                let mut out = vec![0.; original.len()];
                pos.0 += resample_into(
                    &audio.samples[pos.0 * audio.channels..],
                    audio.sample_rate,
                    audio.channels,
                    &mut out,
                    self.mix.sample_rate,
                    self.mix.channels,
                    &mut pos.1,
                );
                for v in &mut out {
                    *v *= self.gain;
                }
                out
            };
            let voice = vocals.as_ref().map(|v| convert(v, &mut b));
            let backing = if let Some(source) = &inst {
                convert(source, &mut a)
            } else {
                original
                    .iter()
                    .zip(voice.as_ref().unwrap())
                    .map(|(x, v)| x - v)
                    .collect()
            };
            if !self.publish(backing, voice) {
                return false;
            }
        }
        true
    }
}

#[derive(Default)]
pub struct Engine {
    load_time: Duration,
    loaded: Option<(PathBuf, [u8; 32], Demucs)>,
}

impl Engine {
    /// Returns the path used for this job, for diagnostics and benchmarks.
    pub fn prepare(&mut self, job: &Request) -> Result<String, String> {
        self.run(job, || true, |_| {})
    }

    fn run(
        &mut self,
        job: &Request,
        active: impl Fn() -> bool,
        mut progress: impl FnMut(u8),
    ) -> Result<String, String> {
        let live = || job.live() && active();
        let mix = &job.mix;
        if !live()
            || mix.frames() == 0
            || !(1..=2).contains(&mix.channels)
            || mix.sample_rate == 0
            || mix.samples.len() > MAX_PCM / 4
        {
            return Err("unsupported or retired audio".into());
        }
        if job.provided() {
            return Ok("provided".into());
        }
        if !live() || job.output.upgrade().is_some_and(|o| o.ready_frames() > 0) {
            return Err("retired or incomplete backing".into());
        }
        let path = job.model.as_ref().ok_or("no local model")?;
        if path.extension().is_none_or(|x| x != "safetensors") {
            return Err("expected HTDemucs safetensors".into());
        }
        let mut hash = Sha256::new();
        let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        if file.metadata().map_err(|e| e.to_string())?.len() > 256 * 1024 * 1024 {
            return Err("unexpected model size".into());
        }
        std::io::copy(&mut file, &mut hash).map_err(|e| e.to_string())?;
        let signature: [u8; 32] = hash.finalize().into();
        if !model::verified(&signature) {
            return Err("unexpected HTDemucs checksum".into());
        }
        let cached = cache::path(job, &signature);
        if !job.cache.as_os_str().is_empty() && cache::restore(job, &cached) {
            return Ok("cache".into());
        }
        if !live() || job.output.upgrade().is_some_and(|o| o.ready_frames() > 0) {
            return Err("retired or incomplete cache".into());
        }
        // A dismissed benchmark can still be finishing a GPU dispatch.
        static INFERENCE: Mutex<()> = Mutex::new(());
        let _only = INFERENCE.lock().unwrap_or_else(|e| e.into_inner());
        if !live() {
            return Err("retired".into());
        }
        if !self
            .loaded
            .as_ref()
            .is_some_and(|(p, hash, _)| p == path && *hash == signature)
        {
            self.loaded = None;
            let load = Instant::now();
            let opts = LoadOptions {
                variant: ModelVariant::FourStem,
                stems: StemSelection::Some(vec![StemId::Vocals]),
            };
            let net = Demucs::load(path, opts, Backend::Auto).map_err(|e| e.to_string())?;
            self.load_time = load.elapsed();
            eprintln!(
                "[stems] {} loaded in {:.2}s",
                net.backend_tag(),
                load.elapsed().as_secs_f32()
            );
            self.loaded = Some((path.clone(), signature, net));
        }
        let net = &self.loaded.as_ref().unwrap().2;
        if !live() {
            return Err("retired".into());
        }
        let index = net
            .sources()
            .iter()
            .position(|k| k == "vocals")
            .ok_or("no vocals")?
            * 2;
        let frames = (mix.frames() * RATE).div_ceil(mix.sample_rate as usize);
        if frames > MAX_PCM / 8 {
            return Err("recording too long".into());
        }
        let mut pcm = vec![0.; frames * 2];
        resample_into(
            &mix.samples,
            mix.sample_rate,
            mix.channels,
            &mut pcm,
            RATE as u32,
            2,
            &mut 0.,
        );
        let mut input = ndarray::Array3::from_shape_vec((1, frames, 2), pcm)
            .map_err(|e| e.to_string())?
            .permuted_axes([0, 2, 1]);
        let mut writer = if job.cache.as_os_str().is_empty() {
            None
        } else {
            cache::Writer::new(cached)
        };
        let mut block = Vec::with_capacity(RATE * 2);
        let mut offset = 0;
        let options = SeparateOptions {
            shifts: 0,
            ..Default::default()
        };
        net.separate_streaming(
            &mut input,
            &options,
            &mut |p| progress((p.fraction() * 100.).round() as u8),
            &mut |t, frame| {
                if t % RATE == 0 && !live() {
                    return Err(demucs_core::Error::Audio("retired".into()));
                }
                block.extend_from_slice(&frame[index..index + 2]);
                if block.len() == 2 * RATE || t + 1 == frames {
                    let end = (offset + job.block_len()).min(mix.samples.len());
                    let mut data = vec![0.; end - offset];
                    resample_into(
                        &block,
                        RATE as u32,
                        2,
                        &mut data,
                        mix.sample_rate,
                        mix.channels,
                        &mut 0.,
                    );
                    for (v, s) in data.iter_mut().zip(&mix.samples[offset..end]) {
                        *v = *s - *v;
                    }
                    if writer.as_mut().is_some_and(|w| w.push(&data).is_err()) {
                        writer = None;
                    }
                    if !job.publish(data, None) {
                        return Err(demucs_core::Error::Audio(
                            "retired or invalid samples".into(),
                        ));
                    }
                    block.clear();
                    offset = end;
                }
                Ok(())
            },
        )
        .map_err(|e| e.to_string())?;
        if offset != mix.samples.len() {
            return Err("short separation".into());
        }
        if let Some(w) = writer {
            let _ = w.finish();
        }
        Ok(net.backend_tag().to_owned())
    }
}

/// Keep only the newest queued song. The output is weak so leaving the song
/// cancels a running inference at the next emitted block.
pub struct Worker {
    pending: Arc<Mutex<Option<Request>>>,
    wake: mpsc::SyncSender<()>,
}

impl Worker {
    pub fn spawn() -> std::io::Result<Self> {
        let pending: Arc<Mutex<Option<Request>>> = Arc::default();
        let slot = pending.clone();
        let (wake, events) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("rsing-stems".into())
            .spawn(move || {
                let mut engine = Engine::default();
                loop {
                    match events.recv_timeout(Duration::from_secs(90)) {
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            engine = Engine::default();
                            continue;
                        }
                        Ok(()) => {}
                    }
                    let Some(job) = slot.lock().unwrap().take() else {
                        continue;
                    };
                    let start = Instant::now();
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        engine.prepare(&job)
                    }));
                    if !matches!(&result, Ok(Ok(_))) {
                        if let Some(output) = job.output.upgrade() {
                            output.mark_failed();
                        }
                    }
                    match result {
                        Ok(Ok(source)) => {
                            eprintln!("[stems] {source} in {:.2}s", start.elapsed().as_secs_f32())
                        }
                        Ok(Err(e)) if job.live() => eprintln!("[stems] using original mix: {e}"),
                        Ok(Err(_)) => {}
                        Err(_) => {
                            engine = Engine::default();
                            eprintln!("[stems] separation failed, keeping original mix");
                        }
                    }
                }
            })?;
        Ok(Self { pending, wake })
    }
    pub fn submit(&self, request: Request) {
        *self.pending.lock().unwrap() = Some(request);
        let _ = self.wake.try_send(());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_audio::{AudioPlayer, WavWriter};
    #[test]
    fn provided_tracks_share_the_clock_and_gain_without_a_model() {
        let dir = tempfile::tempdir().unwrap();
        let make = |name: &str, a, b| {
            let path = dir.path().join(name);
            let mut wav = WavWriter::create(&path, 8000).unwrap();
            wav.write(&vec![a; 8000]).unwrap();
            wav.write(&vec![b; 8000]).unwrap();
            wav.finish().unwrap();
            Some(path)
        };
        let mix = Arc::new(DecodedAudio {
            sample_rate: 12000,
            channels: 1,
            samples: vec![0.9; 24000],
        });
        let mut player = AudioPlayer::new(None);
        player.load_decoded(mix.clone());
        let track = player.attach_backing().unwrap();
        let req = Request {
            mix,
            output: Arc::downgrade(&track),
            instrumental: make("a.wav", 0.2, 0.4),
            vocals: make("b.wav", 0.1, 0.1),
            gain: 0.5,
            model: Some(dir.path().join("absent.safetensors")),
            cache: dir.path().join("cache"),
        };
        let mut engine = Engine::default();
        assert_eq!(engine.prepare(&req).unwrap(), "provided");
        assert!(engine.loaded.is_none());
        assert_eq!(
            player.vocal_status().source,
            rsing_audio::VocalSource::Supplied
        );
        player.set_vocal_level(50);
        let mut out = vec![0.; 24000];
        player
            .core()
            .lock()
            .unwrap()
            .consume(&mut out, 12000, 1, player.clock());
        for (i, want) in [(1000, 0.125), (13000, 0.225)] {
            assert!((out[i] - want).abs() < 0.001, "{}", out[i]);
        }
        assert_eq!(player.core().lock().unwrap().frame_pos(), 24000);
        drop(track);
        drop(player);
        assert!(engine.prepare(&req).is_err());
    }
    #[test]
    fn cache_rejects_changed_inputs_and_corrupt_samples_before_publication() {
        let dir = tempfile::tempdir().unwrap();
        let mix = Arc::new(DecodedAudio {
            sample_rate: 10,
            channels: 1,
            samples: vec![0.1; 26],
        });
        let track = Arc::new(Backing::new(&mix));
        let req = Request {
            mix,
            output: Arc::downgrade(&track),
            instrumental: None,
            vocals: None,
            gain: 1.,
            model: None,
            cache: dir.path().to_owned(),
        };
        let path = cache::path(&req, b"one");
        assert_ne!(path, cache::path(&req, b"two"));
        let mut w = cache::Writer::new(path.clone()).unwrap();
        w.push(&req.mix.samples).unwrap();
        w.finish().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let mut broken = bytes.clone();
        broken[23] ^= 1;
        std::fs::write(&path, broken).unwrap();
        assert!(!cache::restore(&req, &path));
        assert_eq!(track.ready_frames(), 0);
        std::fs::write(&path, bytes).unwrap();
        assert!(cache::restore(&req, &path));
        assert_eq!(track.ready_frames(), 26);
    }
}
