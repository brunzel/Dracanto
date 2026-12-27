//! Prototype of a phone as a microphone: what the browser of the phone computes.
//!
//! The page hands over blocks of samples and gets back a pitch with the time at
//! which it was sung. The same detector as in the game does the work, so a phone
//! hears the same notes as a microphone at the computer.
//!
//! The interface is plain C, because the page needs only a few numbers. Build it
//! with `tools/build-phone-wasm.sh`.

pub mod timing;

use rsing_pitch::{level_db, PitchDetector};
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
    detector: PitchDetector,
    window: Vec<f32>,
    frames: FrameClock,
    pub host: HostClock,
}

impl Phone {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            detector: PitchDetector {
                sample_rate,
                silence_threshold: FLOOR_RMS,
                ..PitchDetector::default()
            },
            window: Vec::with_capacity(WINDOW + MAX_BLOCK),
            frames: FrameClock::default(),
            host: HostClock::default(),
        }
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
        let half_ms = WINDOW as f64 * 500.0 / f64::from(self.detector.sample_rate);
        Some(Reading {
            time_ms: self.host.host_ms(end_ms - half_ms)?,
            pitch: self.detector.detect(&self.window),
            level_db: level_db(&self.window),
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
        reading: Option<Reading>,
    }

    thread_local! {
        static PAGE: RefCell<Page> = RefCell::new(Page {
            phone: Phone::new(48_000),
            block: vec![0.0; MAX_BLOCK],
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
