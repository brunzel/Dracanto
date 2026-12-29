//! A fresh, uncached run on the local selection, without opening an output device.
use super::*;

pub struct Trial {
    pub mix: Arc<DecodedAudio>,
    pub backing: Arc<Backing>,
    pub speed: f64,
    pub load_seconds: f64,
}

pub fn benchmark(
    model: PathBuf,
    song: &Path,
    preview: Option<f64>,
    active: impl Fn() -> bool,
    progress: impl FnMut(u8),
) -> Result<Trial, String> {
    if !active() {
        return Err("cancelled".into());
    }
    let audio = rsing_audio::decode_song_limited(song, MAX_PCM)?;
    let mix = Arc::new(excerpt(&audio, preview)?);
    drop(audio);
    let backing = Arc::new(Backing::new(&mix));
    let job = Request {
        mix: mix.clone(),
        length_ms: mix.duration_ms(),
        output: Arc::downgrade(&backing),
        instrumental: None,
        vocals: None,
        gain: 1.,
        model: Some(model),
        cache: PathBuf::new(),
    };
    let mut engine = Engine::default();
    let start = Instant::now();
    engine.run(&job, active, progress)?;
    let elapsed = start
        .elapsed()
        .saturating_sub(engine.load_time)
        .as_secs_f64()
        .max(0.001);
    if backing.ready_frames() != mix.frames() {
        return Err("incomplete trial".into());
    }
    Ok(Trial {
        speed: mix.duration_ms() / 1000. / elapsed,
        load_seconds: engine.load_time.as_secs_f64(),
        mix,
        backing,
    })
}

fn excerpt(audio: &DecodedAudio, preview: Option<f64>) -> Result<DecodedAudio, String> {
    let rate = audio.sample_rate as usize;
    if !(1..=2).contains(&audio.channels) || rate == 0 || audio.frames() < rate * 5 {
        return Err("no suitable sample".into());
    }
    let frames = audio.frames().min(rate * 30);
    let first = preview
        .map_or(audio.frames() / 3, |s| (s * rate as f64) as usize)
        .min(audio.frames() - frames);
    let samples = audio.samples[first * audio.channels..(first + frames) * audio.channels].to_vec();
    Ok(DecodedAudio {
        sample_rate: audio.sample_rate,
        channels: audio.channels,
        samples,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trial_uses_thirty_seconds_and_clamps_near_the_end() {
        let a = DecodedAudio {
            sample_rate: 10,
            channels: 2,
            samples: (0..1200).map(|i| i as f32).collect(),
        };
        assert_eq!(excerpt(&a, Some(12.)).unwrap().samples, a.samples[240..840]);
        assert_eq!(excerpt(&a, Some(59.)).unwrap().samples, a.samples[600..]);
    }
}
