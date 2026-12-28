//! Measures the delay of one microphone on the microphone page: the loudspeakers play a
//! row of tones, and the microphone hears them exactly as it hears a song.

use super::microphones::{BLOCK_SIZE, SAMPLE_RATE};
use super::*;
use rsing_library::{MIC_DELAY_MAX_MS, MIC_DELAY_STEP_MS};
use rsing_platform::mic::{self, RemotePitch};
use rsing_render::{GOLD, PANEL_BORDER, SURFACE_SOFT, TEXT, TEXT_DIM};
use rsing_scoring::delay_tones::{self, Heard, Outcome, TONES};
use rsing_ui::{pad, starlight};

/// Distance between two looks at the sound, 12 ms. The blocks of the microphone alone
/// would be too coarse for the beginning of a tone.
const HOP: usize = BLOCK_SIZE / 4;
/// The tones may be quieter than the noise gate, which protects from them in a song.
const FLOOR_DB: f64 = -66.0;
/// A clock that stands still this long means that no sound comes out.
const SILENT_AFTER_MS: f64 = 4000.0;

/// What the measured microphone hears.
#[derive(Default)]
struct Ear {
    /// The end of the sound, which the next window needs again.
    sound: Vec<f32>,
    heard: Vec<Heard>,
}

impl Ear {
    /// `samples` ended when the song clock stood at `arrived_ms`.
    fn listen(&mut self, samples: &[f32], arrived_ms: f64) {
        let detector = rsing_pitch::PitchDetector {
            sample_rate: SAMPLE_RATE,
            silence_threshold: rsing_pitch::db_to_rms(FLOOR_DB),
            ..Default::default()
        };
        self.sound.extend_from_slice(samples);
        let mut first = 0;
        while let Some(window) = self.sound.get(first..first + BLOCK_SIZE) {
            // The scoring also takes the middle of a block for the time of its pitch.
            let to_end = self.sound.len() - first - BLOCK_SIZE / 2;
            self.heard.push(Heard {
                time_ms: arrived_ms - to_end as f64 * 1000.0 / f64::from(SAMPLE_RATE),
                arrived_ms,
                pitch: detector.detect(window),
            });
            first += HOP;
        }
        self.sound.drain(..first.min(self.sound.len()));
    }
}

/// A running measurement.
pub(super) struct DelayTest {
    tones: AudioPlayer,
    ear: Ear,
    /// Relates the tones to the clock of a phone.
    timeline: rsing_audio::SongTimeline,
    /// The microphone, and a player who sings into it.
    pub(super) input: rsing_ui::mic_test::Assignment,
    pub(super) player: usize,
    position_ms: f64,
    still_ms: f64,
}

impl DelayTest {
    pub(super) fn start(input: rsing_ui::mic_test::Assignment, player: usize) -> Self {
        let mut tones = AudioPlayer::new(None);
        tones.load_decoded(Arc::new(rsing_audio::DecodedAudio {
            samples: delay_tones::track(SAMPLE_RATE),
            channels: 2,
            sample_rate: SAMPLE_RATE,
        }));
        if !cfg!(test) {
            tones.start();
        }
        DelayTest {
            tones,
            ear: Ear::default(),
            timeline: Default::default(),
            input,
            player,
            position_ms: 0.0,
            still_ms: 0.0,
        }
    }

    pub(super) fn set_volume(&self, volume: f32) {
        self.tones.set_volume(volume);
    }

    /// Take over everything that every player's microphone has recorded since the last call,
    /// as `sound` that ended `ages_ms` ago or, from a phone, as `pitches`. Returns the result
    /// at the end.
    pub(super) fn listen(
        &mut self,
        sound: &[Vec<f32>],
        ages_ms: &[f64],
        pitches: &[Vec<RemotePitch>],
        dt_ms: f64,
        old_ms: i64,
    ) -> Option<Finding> {
        let position_ms = self.tones.position_ms();
        if let Some(samples) = sound.get(self.player) {
            let age_ms = ages_ms.get(self.player).copied().unwrap_or(0.0);
            self.ear.listen(samples, position_ms - age_ms);
        }
        if position_ms > 0.0 {
            self.timeline.look(mic::clock_ms(), position_ms);
        }
        for heard in pitches.get(self.player).into_iter().flatten() {
            if let Some(time_ms) = self.timeline.song_ms(heard.recorded_ms) {
                self.ear.heard.push(Heard {
                    time_ms,
                    arrived_ms: position_ms,
                    pitch: heard.pitch,
                });
            }
        }
        self.still_ms = match position_ms > self.position_ms {
            true => 0.0,
            false => self.still_ms + dt_ms,
        };
        self.position_ms = position_ms;
        // The last tone has long been heard before the very end.
        let done = position_ms >= delay_tones::duration_ms() - 100.0;
        let silent = !done && self.still_ms > SILENT_AFTER_MS;
        (done || silent).then(|| self.judge(silent, old_ms))
    }

    fn judge(&self, silent: bool, old_ms: i64) -> Finding {
        let result = match delay_tones::evaluate(&self.ear.heard, 0.0) {
            _ if silent => Result::Silent,
            Outcome::Measured { delay_ms, .. } => Result::Set {
                old_ms,
                new_ms: setting(delay_ms),
                measured_ms: delay_ms,
            },
            Outcome::Unsteady { .. } => Result::Unsteady,
            Outcome::TooQuiet { tones } => Result::TooQuiet(tones),
        };
        Finding {
            input: self.input.clone(),
            player: self.player,
            result,
        }
    }

    fn progress(&self) -> f32 {
        (self.position_ms / delay_tones::duration_ms()).clamp(0.0, 1.0) as f32
    }
}

/// The nearest value that the setting can take.
fn setting(delay_ms: f64) -> i64 {
    let steps = (delay_ms / MIC_DELAY_STEP_MS as f64).round() as i64;
    (steps * MIC_DELAY_STEP_MS).clamp(0, MIC_DELAY_MAX_MS)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Result {
    Set {
        old_ms: i64,
        new_ms: i64,
        /// Before it became a step of the setting.
        measured_ms: f64,
    },
    /// So many tones were heard.
    TooQuiet(usize),
    Unsteady,
    /// The loudspeakers do not play.
    Silent,
}

/// What a measurement has found.
pub(super) struct Finding {
    pub(super) input: rsing_ui::mic_test::Assignment,
    pub(super) player: usize,
    result: Result,
}

impl Finding {
    /// The new delay of the microphone for the settings.
    pub(super) fn delay_ms(&self) -> Option<i64> {
        match self.result {
            Result::Set { new_ms, .. } => Some(new_ms),
            _ => None,
        }
    }

    fn message(&self) -> String {
        match self.result {
            Result::Set { old_ms, new_ms, .. } => message(
                "The mic delay is now {new} ms. Before, it was {old} ms.",
                &[("new", new_ms.to_string()), ("old", old_ms.to_string())],
            ),
            Result::TooQuiet(tones) => message(
                "Heard {n} of {all} tones. Turn up the volume or hold the microphone closer to the loudspeakers.",
                &[("n", tones.to_string()), ("all", TONES.len().to_string())],
            ),
            Result::Unsteady => tr("The tones arrived too unevenly. Please measure again.").into(),
            Result::Silent => tr("No sound comes out of the loudspeakers.").into(),
        }
    }
}

/// What the card of the microphone delay shows.
pub(super) enum Card<'a> {
    Offer,
    Running(f32),
    Done(&'a Finding),
}

impl<'a> Card<'a> {
    pub(super) fn new(test: Option<&DelayTest>, finding: Option<&'a Finding>) -> Self {
        match (test, finding) {
            (Some(test), _) => Card::Running(test.progress()),
            (None, Some(finding)) => Card::Done(finding),
            (None, None) => Card::Offer,
        }
    }
}

/// Text size of the card at 720p.
const TEXT_SIZE: f32 = 16.0;

/// The parts of the card.
struct Places {
    button: Rect,
    text: Rect,
    /// The measured value, above a shorter text.
    value: Rect,
    message: Rect,
}

impl Places {
    fn new(card: Rect, s: f32) -> Self {
        let (width, height) = (184.0 * s, 42.0 * s);
        let button = Rect::new(
            card.right() - 22.0 * s - width,
            card.centery() + 8.0 * s - height / 2.0,
            width,
            height,
        );
        let left = card.x + 26.0 * s;
        let line = |top: f32, bottom: f32| {
            let (top, bottom) = (card.y + top * s, card.bottom() - bottom * s);
            Rect::new(left, top, button.x - 22.0 * s - left, bottom - top)
        };
        Places {
            button,
            text: line(42.0, 14.0),
            value: line(40.0, 72.0),
            message: line(80.0, 14.0),
        }
    }
}

const OFFER: &str = "Twelve tones show how late this microphone hears the loudspeakers. Hold it as if you were singing, and be quiet.";
const RUNNING: &str = "Measuring… Please be quiet.";

/// The measurement in place of the pitch.
pub(super) fn draw(
    view: &Card,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    card: Rect,
    s: f32,
    hits: &mut Vec<HitRegion>,
) {
    let places = Places::new(card, s);
    let font = FontSpec::body(TEXT_SIZE * s);
    let title = Rect::new(card.x, card.y + 8.0 * s, card.w, 32.0 * s);
    let name = tr("Mic delay");
    starlight::button_content(text, gpu, list, name, title, font, TEXT_DIM, None);

    let running = matches!(view, Card::Running(_));
    let button = places.button;
    let radius = 10.0 * s;
    list.rrect(button.x, button.y, button.w, button.h, radius, SURFACE_SOFT);
    list.rrect_stroke(
        button.x,
        button.y,
        button.w,
        button.h,
        radius,
        s,
        PANEL_BORDER,
    );
    let caption = button_caption(running);
    starlight::button_content(text, gpu, list, &caption, button, font, TEXT, None);
    hits.push(HitRegion::new(button, Action::MicMeasure).rounded(radius));

    match view {
        Card::Offer => {
            starlight::paragraph(text, gpu, list, tr(OFFER), places.text, font, TEXT);
        }
        Card::Running(progress) => {
            starlight::paragraph(text, gpu, list, tr(RUNNING), places.message, font, TEXT);
            let (bar, height) = (places.value, 10.0 * s);
            let y = bar.centery() - height / 2.0;
            list.rrect(bar.x, y, bar.w, height, height / 2.0, SURFACE_SOFT);
            let filled = (bar.w * progress).max(height);
            list.rrect(bar.x, y, filled, height, height / 2.0, GOLD);
        }
        Card::Done(finding) => {
            let content = finding.message();
            let Result::Set { measured_ms, .. } = finding.result else {
                starlight::paragraph(text, gpu, list, &content, places.text, font, TEXT);
                return;
            };
            let big = FontSpec::heading(28.0 * s);
            let place = places.value;
            starlight::label(
                text,
                gpu,
                list,
                &format!("P{} · {measured_ms:.0} ms", finding.player + 1),
                place.x,
                place.y,
                big,
                rsing_ui::inks::ink(GOLD, 3.0),
                place.w,
            );
            starlight::paragraph(text, gpu, list, &content, places.message, font, TEXT);
        }
    }
}

fn button_caption(running: bool) -> String {
    pad::caption("Enter", tr(if running { "Stop" } else { "Measure" }))
}

/// Results to draw, without any sound.
#[cfg(test)]
pub(super) fn samples() -> [Finding; 2] {
    let finding = |result| Finding {
        input: Default::default(),
        player: 0,
        result,
    };
    let set = Result::Set {
        old_ms: 200,
        new_ms: 120,
        measured_ms: 124.0,
    };
    [finding(set), finding(Result::TooQuiet(4))]
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_platform::mic::MAX_PLAYERS;

    fn start(player: usize) -> DelayTest {
        DelayTest::start(("Radio".into(), 1), player)
    }

    /// Run a whole measurement with microphones that hear the loudspeakers late.
    fn measure(test: &mut DelayTest, late_ms: &[(usize, f64)], loudness: f32) -> Finding {
        const FRAME_MS: f64 = 1000.0 / 60.0;
        let track = delay_tones::track(SAMPLE_RATE);
        let clock = test.tones.clock().clone();
        let mut sent = 0;
        for frame in 1.. {
            let now = f64::from(frame) * FRAME_MS;
            clock.set_position_ms(now);
            // A frame gets all blocks that are complete.
            let complete = (now / 1000.0 * f64::from(SAMPLE_RATE)) as usize / BLOCK_SIZE;
            let mut sound = vec![Vec::new(); MAX_PLAYERS];
            for &(player, late) in late_ms {
                let late = (late / 1000.0 * f64::from(SAMPLE_RATE)) as usize;
                let samples = sent * BLOCK_SIZE..complete * BLOCK_SIZE;
                let at = |i: usize| {
                    let source = i.checked_sub(late).and_then(|i| track.get(i * 2));
                    source.copied().unwrap_or(0.0) * loudness
                };
                sound[player] = samples.map(at).collect();
            }
            sent = complete;
            if let Some(finding) = test.listen(&sound, &[], &[], FRAME_MS, 200) {
                return finding;
            }
        }
        unreachable!()
    }

    #[test]
    fn every_microphone_gets_its_own_delay() {
        for (player, late) in [(0, 150.0), (1, 180.0), (2, 60.0)] {
            let all = [(0, 150.0), (1, 180.0), (2, 60.0)];
            let finding = measure(&mut start(player), &all, 0.02);
            let Result::Set {
                old_ms,
                new_ms,
                measured_ms,
            } = finding.result
            else {
                panic!("{:?}", finding.result);
            };
            // What a frame waits for a block belongs to the delay as in a song.
            assert!(
                (measured_ms - late - 12.0).abs() < 20.0,
                "{player}: {measured_ms} instead of {late}"
            );
            assert_eq!((old_ms, finding.delay_ms()), (200, Some(new_ms)));
            assert!((new_ms as f64 - measured_ms).abs() <= 5.0);
            assert_eq!(new_ms % MIC_DELAY_STEP_MS, 0);
            assert_eq!((finding.input.1, finding.player), (1, player));
        }
    }

    #[test]
    fn without_tones_the_setting_stays() {
        let mut test = start(0);
        // Only the microphone of somebody else hears them.
        let finding = measure(&mut test, &[(1, 90.0)], 0.1);
        assert_eq!(finding.result, Result::TooQuiet(0));
        assert_eq!(finding.delay_ms(), None);

        // The loudspeakers do not play, so the clock does not move.
        let mut test = start(0);
        assert!(test.listen(&[], &[], &[], SILENT_AFTER_MS, 200).is_none());
        let finding = test.listen(&[], &[], &[], 1.0, 200).unwrap();
        assert_eq!((finding.result, finding.delay_ms()), (Result::Silent, None));
    }

    #[test]
    fn the_setting_gets_the_nearest_step_within_its_range() {
        assert_eq!(
            [-20.0, 4.0, 124.0, 126.0, 549.0].map(setting),
            [0, 0, 120, 130, MIC_DELAY_MAX_MS]
        );
    }

    #[test]
    fn every_language_has_room_for_the_measurement() {
        use rsing_ui::i18n::set_language;
        let mut text = TextRenderer::embedded_only();
        for language in rsing_library::Language::ALL {
            set_language(language);
            for (w, h) in [
                (1280.0, 720.0),
                (640.0, 360.0),
                (1024.0, 768.0),
                (3440.0, 1440.0),
            ] {
                let s = rsing_ui::viewport_scale(w, h);
                let card = microphones::Page::new(w, h).top;
                let places = Places::new(card, s);
                assert!(places.message.bottom() < card.bottom());
                let font = FontSpec::body(TEXT_SIZE * s);
                let result = |result| Finding {
                    input: Default::default(),
                    player: 0,
                    result,
                };
                let set = Result::Set {
                    old_ms: 200,
                    new_ms: 120,
                    measured_ms: 124.0,
                };
                for (content, room) in [
                    (tr(OFFER).to_string(), places.text),
                    (tr(RUNNING).to_string(), places.message),
                    (result(set).message(), places.message),
                    (result(Result::TooQuiet(10)).message(), places.text),
                    (result(Result::Unsteady).message(), places.text),
                    (result(Result::Silent).message(), places.text),
                ] {
                    let size = (room.w, room.h);
                    let font = starlight::paragraph_font(&mut text, &content, font, size, 0.65);
                    let (width, height) = text.measure(&content, font, Some(room.w));
                    let place = format!("{language:?} {w}x{h}: {content}");
                    assert!(width <= room.w + 0.01 && height <= room.h, "{place}");
                    assert!(font.size >= 12.0 * s, "{} px, {place}", font.size / s);
                }
                for running in [false, true] {
                    let caption = button_caption(running);
                    let room = places.button.w - font.size;
                    let shown = starlight::fit(&mut text, &caption, font, room, 0.65);
                    assert_eq!(shown.0, caption, "{language:?} {w}x{h}");
                }
            }
        }
        set_language(rsing_library::Language::default());
    }
}
