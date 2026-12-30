//! What the browser of a phone computes to be a microphone.
//!
//! The page hands over blocks of samples and gets back a pitch with the time at
//! which it was sung. The same detector as in the game does the work, so a phone
//! hears the same notes as a microphone at the computer.
//!
//! The interface is plain C, because the page needs only a few numbers. Build it
//! with `tools/build-phone-wasm.sh`.

pub mod timing;

use rsing_pitch::{
    echo::{Echo, Reference},
    level_db, Hybrid,
};
use timing::{FrameClock, HostClock};

/// Samples behind one pitch: 43 ms at 48 kHz, like a block of the game.
pub const WINDOW: usize = 2048;
/// The largest block that the page may hand over at once.
pub const MAX_BLOCK: usize = 1024;
/// Quieter than any gate of the game. The computer decides what counts as silence.
const FLOOR_RMS: f64 = 0.0005;

/// One pitch with its time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// Middle of the samples behind the pitch, in the clock of the computer.
    pub time_ms: f64,
    /// Semitones above C4.
    pub pitch: Option<f64>,
    pub level_db: f64,
}

pub struct Phone {
    detector: Hybrid,
    rate: u32,
    echo: Echo,
    reference: Reference,
    epoch: u32,
    anchor: f64,
    reference_end_ms: f64,
    window: Vec<f32>,
    frames: FrameClock,
    pub host: HostClock,
}

impl Phone {
    pub fn new(sample_rate: u32) -> Self {
        let mut detector = Hybrid::new(sample_rate);
        detector.silence_threshold = FLOOR_RMS;
        Self {
            detector,
            rate: sample_rate,
            echo: Echo::default(),
            reference: Reference::default(),
            epoch: 0,
            anchor: 0.,
            reference_end_ms: 0.,
            window: Vec::with_capacity(WINDOW + MAX_BLOCK),
            frames: FrameClock::default(),
            host: HostClock::default(),
        }
    }

    fn clear_reference(&mut self) {
        self.epoch = 0;
        self.echo.reset();
        self.reference.clear();
    }

    /// The socket carries only the current slice of playback, in song time.
    fn playback(&mut self, epoch: u32, first: u32, anchor: f64, frames: &[[i16; 2]]) {
        if self.epoch != epoch {
            self.clear_reference();
        }
        self.epoch = epoch;
        self.anchor = anchor;
        self.reference_end_ms = (first as f64 + frames.len() as f64) / 16.;
        self.reference.push(first as i64, frames);
    }

    /// A block that ends at `frame_ms` of the recording has arrived at `page_ms`.
    /// `None` until a whole window and an answer of the computer are there.
    pub fn hear(&mut self, block: &[f32], frame_ms: f64, page_ms: f64) -> Option<Reading> {
        let end_ms = self.frames.arrived(frame_ms, page_ms);
        self.window.extend_from_slice(block);
        let surplus = self.window.len().saturating_sub(WINDOW);
        self.window.drain(..surplus);
        if self.window.len() < WINDOW {
            return None;
        }
        let half_ms = WINDOW as f64 * 500.0 / f64::from(self.rate);
        let song_ms = self.host.host_ms(end_ms)? + self.anchor;
        // Never feed the filtered overlap back into the estimator.
        let mut cleaned = [0.; WINDOW];
        cleaned.copy_from_slice(&self.window);
        if self.epoch != 0 {
            if song_ms > self.reference_end_ms + 350. {
                self.clear_reference();
            } else {
                self.echo.process(
                    &self.reference,
                    self.rate,
                    song_ms,
                    block.len(),
                    &mut cleaned,
                );
            }
        }
        Some(Reading {
            time_ms: self.host.host_ms(end_ms - half_ms)?,
            pitch: self.detector.pitch_beside(&cleaned, self.echo.rest()),
            level_db: level_db(&cleaned),
        })
    }
}

/// The interface for the page. A page has one microphone and one thread.
mod page {
    use super::*;
    use std::cell::RefCell;

    struct Page {
        phone: Phone,
        block: Vec<f32>,
        stereo: Vec<[i16; 2]>,
        reading: Option<Reading>,
    }

    thread_local! {
        static PAGE: RefCell<Page> = RefCell::new(Page {
            phone: Phone::new(48_000),
            block: vec![0.0; MAX_BLOCK],
            stereo:vec![[0,0];4096],
            reading: None,
        });
    }

    fn with<T>(act: impl FnOnce(&mut Page) -> T) -> T {
        PAGE.with_borrow_mut(act)
    }

    /// Begin with the sample rate of the recording.
    #[no_mangle]
    pub extern "C" fn start(sample_rate: u32) {
        with(|page| page.phone = Phone::new(sample_rate));
    }

    /// Where the page writes the samples of the next block.
    #[no_mangle]
    pub extern "C" fn block() -> *mut f32 {
        with(|page| page.block.as_mut_ptr())
    }

    #[no_mangle]
    pub extern "C" fn stereo() -> *mut i16 {
        with(|page| page.stereo.as_mut_ptr().cast())
    }

    #[no_mangle]
    pub extern "C" fn playback(epoch: u32, first: u32, anchor: f64, length: usize) {
        with(|page| {
            if epoch == 0 || !anchor.is_finite() || length == 0 || length > page.stereo.len() {
                page.phone.clear_reference();
            } else {
                page.phone
                    .playback(epoch, first, anchor, &page.stereo[..length]);
            }
        });
    }

    #[no_mangle]
    pub extern "C" fn epoch() -> u32 {
        with(|page| page.phone.epoch)
    }

    #[no_mangle]
    pub extern "C" fn delay_ms() -> f64 {
        with(|page| page.phone.echo.delay_ms().unwrap_or(f64::NAN))
    }

    /// Take over a block. Returns 1 if there is a reading.
    #[no_mangle]
    pub extern "C" fn hear(samples: usize, frame_ms: f64, page_ms: f64) -> i32 {
        with(|page| {
            let block = &page.block[..samples.min(MAX_BLOCK)];
            page.reading = page.phone.hear(block, frame_ms, page_ms);
            i32::from(page.reading.is_some())
        })
    }

    #[no_mangle]
    pub extern "C" fn reading_time() -> f64 {
        with(|page| page.reading.map_or(f64::NAN, |reading| reading.time_ms))
    }

    /// Not a number while nobody sings.
    #[no_mangle]
    pub extern "C" fn reading_pitch() -> f64 {
        let pitch = |page: &mut Page| page.reading.and_then(|reading| reading.pitch);
        with(pitch).unwrap_or(f64::NAN)
    }

    #[no_mangle]
    pub extern "C" fn reading_level() -> f64 {
        with(|page| page.reading.map_or(f64::NAN, |reading| reading.level_db))
    }

    #[no_mangle]
    pub extern "C" fn answered(sent_ms: f64, host_ms: f64, now_ms: f64) {
        with(|page| page.phone.host.answered(sent_ms, host_ms, now_ms));
    }

    /// Page time in the clock of the computer; not a number before the first answer.
    #[no_mangle]
    pub extern "C" fn host_time(page_ms: f64) -> f64 {
        with(|page| page.phone.host.host_ms(page_ms)).unwrap_or(f64::NAN)
    }

    #[no_mangle]
    pub extern "C" fn round_trip() -> f64 {
        with(|page| page.phone.host.round_trip_ms()).unwrap_or(f64::NAN)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sung_tone_gets_its_pitch_and_the_time_of_the_computer() {
        const RATE: u32 = 48_000;
        const BLOCK: usize = 512;
        let mut phone = Phone::new(RATE);
        let mut readings = Vec::new();
        // The page is 200 ms behind the computer. A4 begins after one second.
        phone.host.answered(0.0, 202.0, 4.0);
        for block in 0..200 {
            let first = block * BLOCK;
            let samples: Vec<f32> = (first..first + BLOCK)
                .map(|frame| {
                    let t = frame as f64 / f64::from(RATE);
                    let on = if t < 1.0 { 0.0 } else { 0.2 };
                    (on * (t * 440.0 * std::f64::consts::TAU).sin()) as f32
                })
                .collect();
            let end_ms = (first + BLOCK) as f64 * 1000.0 / f64::from(RATE);
            readings.extend(phone.hear(&samples, end_ms, end_ms));
        }
        let sung: Vec<_> = readings.iter().filter(|r| r.pitch.is_some()).collect();
        assert!(sung.len() > 50);
        // In the middle of the window that holds enough of the tone.
        assert!(
            (sung[0].time_ms - 1200.0).abs() < 25.0,
            "{}",
            sung[0].time_ms
        );
        let last = sung.last().unwrap();
        assert!((last.pitch.unwrap() - 9.0).abs() < 0.05);
        assert!(last.level_db > -20.0);
        assert_eq!(readings[0].level_db, rsing_pitch::LEVEL_FLOOR_DB);
    }

    #[test]
    fn without_an_answer_of_the_computer_there_is_no_reading() {
        let mut phone = Phone::new(48_000);
        for block in 1..10 {
            let ms = f64::from(block) * 10.0;
            assert_eq!(phone.hear(&[0.1; 512], ms, ms), None);
        }
    }
}

#[cfg(test)]
mod echo_tests {
    use super::*;
    #[test]
    fn phone_filters_overlapping_windows_and_stamps_the_original_middle() {
        let mut phone = Phone::new(48000);
        phone.host.answered(0., 100., 0.);
        let mut seed = 42u32;
        let mut smooth = 0.;
        let song: Vec<_> = (0..48000)
            .map(|i| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                smooth += 0.12 * ((seed >> 16) as i16 as f32 - smooth);
                [(smooth + 4000. * (i as f32 * 0.12).sin()) as i16; 2]
            })
            .collect();
        let mut sent = 0;
        for start in (0..144000).step_by(512).take(281) {
            let time = (start + 512) as f64 / 48.;
            // 30 ms of network transit, independent of the acoustic delay.
            let end = ((start + 512) / 3usize).saturating_sub(480);
            if sent < end {
                phone.playback(7, sent as u32, -100., &song[sent..end]);
                sent = end;
            }
            let mic: Vec<_> = (start..start + 512)
                .map(|i| {
                    let leak = if i >= 5760 {
                        song[(i - 5760) / 3][0] as f32 / 32768.
                    } else {
                        0.
                    };
                    let voice = if i > 96000 {
                        0.12 * (i as f32 * 440. * std::f32::consts::TAU / 48000.).sin()
                    } else {
                        0.
                    };
                    voice + leak
                })
                .collect();
            let Some(reading) = phone.hear(&mic, time, time) else {
                continue;
            };
            assert!((reading.time_ms - (time + 100. - 1024. / 48.)).abs() < 0.001);
            if (1500.0..1950.).contains(&time) {
                assert!(reading.pitch.is_none() || reading.level_db < -40.);
            }
            if time > 2200. {
                assert!((reading.pitch.unwrap() - 9.).abs() < 0.1);
            }
        }
        assert!((phone.echo.delay_ms().unwrap() - 120.).abs() < 1.);
        phone.clear_reference();
        assert_eq!(phone.echo.delay_ms(), None);
    }
}
