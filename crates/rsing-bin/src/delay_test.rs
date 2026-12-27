//! Measures the microphone delay on the microphone page: the loudspeakers play a row of
//! tones, and the microphones hear them exactly as they hear a song.

use super::microphones::{BLOCK_SIZE, SAMPLE_RATE};
use super::*;
use rsing_library::{MIC_DELAY_MAX_MS, MIC_DELAY_STEP_MS};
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

/// Device and channel of every player.
type Inputs = Vec<rsing_ui::mic_test::Assignment>;

/// One microphone, even if several players share it.
struct Ear {
    player: usize,
    /// The end of the sound, which the next window needs again.
    sound: Vec<f32>,
    heard: Vec<Heard>,
}

impl Ear {
    /// `samples` arrived when the song clock stood at `arrived_ms`.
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
    ears: Vec<Ear>,
    inputs: Inputs,
    /// Whose microphone sets the delay.
    player: usize,
    position_ms: f64,
    still_ms: f64,
}

impl DelayTest {
    pub(super) fn start(inputs: Inputs, player: usize) -> Self {
        let mut tones = AudioPlayer::new(None);
        tones.load_decoded(Arc::new(rsing_audio::DecodedAudio {
            samples: delay_tones::track(SAMPLE_RATE),
            channels: 2,
            sample_rate: SAMPLE_RATE,
        }));
        if !cfg!(test) {
            tones.start();
        }
        let mut ears: Vec<Ear> = Vec::new();
        for (number, input) in inputs.iter().enumerate() {
            let known = ears.iter().any(|ear| inputs[ear.player] == *input);
            if !known && !input.0.is_empty() {
                let chosen = inputs.get(player) == Some(input);
                ears.push(Ear {
                    player: if chosen { player } else { number },
                    sound: Vec::new(),
                    heard: Vec::new(),
                });
            }
        }
        DelayTest {
            tones,
            ears,
            inputs,
            player,
            position_ms: 0.0,
            still_ms: 0.0,
        }
    }

    pub(super) fn set_volume(&self, volume: f32) {
        self.tones.set_volume(volume);
    }

    /// Take over everything that the microphones have recorded since the last call.
    /// Returns the result at the end.
    pub(super) fn listen(
        &mut self,
        sound: &[Vec<f32>],
        dt_ms: f64,
        old_ms: i64,
    ) -> Option<Finding> {
        let position_ms = self.tones.position_ms();
        for ear in &mut self.ears {
            if let Some(samples) = sound.get(ear.player) {
                ear.listen(samples, position_ms);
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
        let outcomes: Vec<_> = self
            .ears
            .iter()
            .map(|ear| (ear.player, delay_tones::evaluate(&ear.heard, 0.0)))
            .collect();
        let own = outcomes.iter().find(|(player, _)| *player == self.player);
        let result = match own {
            _ if silent => Result::Silent,
            Some((_, Outcome::Measured { delay_ms, .. })) => Result::Set {
                old_ms,
                new_ms: setting(*delay_ms),
            },
            Some((_, Outcome::Unsteady { .. })) => Result::Unsteady,
            Some((_, Outcome::TooQuiet { tones })) => Result::TooQuiet(*tones),
            None => Result::TooQuiet(0),
        };
        Finding {
            inputs: self.inputs.clone(),
            player: self.player,
            measured: outcomes
                .into_iter()
                .filter_map(|(player, outcome)| match outcome {
                    Outcome::Measured { delay_ms, .. } if !silent => Some((player, delay_ms)),
                    _ => None,
                })
                .collect(),
            result,
        }
    }

    pub(super) fn belongs_to(&self, inputs: &Inputs) -> bool {
        self.inputs == *inputs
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
    },
    /// So many tones were heard.
    TooQuiet(usize),
    Unsteady,
    /// The loudspeakers do not play.
    Silent,
}

/// What a measurement has found.
pub(super) struct Finding {
    inputs: Inputs,
    player: usize,
    /// Player and delay of every microphone that heard the tones.
    measured: Vec<(usize, f64)>,
    result: Result,
}

impl Finding {
    /// The new delay for the settings.
    pub(super) fn delay_ms(&self) -> Option<i64> {
        match self.result {
            Result::Set { new_ms, .. } => Some(new_ms),
            _ => None,
        }
    }

    pub(super) fn belongs_to(&self, inputs: &Inputs) -> bool {
        self.inputs == *inputs
    }

    fn message(&self) -> String {
        match self.result {
            Result::Set { old_ms, new_ms } => message(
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
    /// The other microphones.
    others: Rect,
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
            message: line(80.0, 32.0),
            others: line(120.0, 8.0),
        }
    }
}

const OFFER: &str = "Twelve tones show how late this microphone hears the loudspeakers. Hold it as if you were singing, and be quiet.";
const RUNNING: &str = "Measuring … Please be quiet.";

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
            let shown = |(player, delay): &(usize, f64)| format!("P{} · {delay:.0} ms", player + 1);
            let is_own = |(player, _): &&(usize, f64)| *player == finding.player;
            let content = finding.message();
            let Some(own) = finding.measured.iter().find(is_own) else {
                starlight::paragraph(text, gpu, list, &content, places.text, font, TEXT);
                return;
            };
            let big = FontSpec::heading(28.0 * s);
            let place = places.value;
            starlight::label(
                text,
                gpu,
                list,
                &shown(own),
                place.x,
                place.y,
                big,
                GOLD,
                place.w,
            );
            starlight::paragraph(text, gpu, list, &content, places.message, font, TEXT);
            let others = finding.measured.iter().filter(|one| !is_own(one));
            let others: Vec<_> = others.map(shown).collect();
            let small = FontSpec::body(14.0 * s);
            let place = places.others;
            starlight::label(
                text,
                gpu,
                list,
                &others.join("   "),
                place.x,
                place.y,
                small,
                TEXT_DIM,
                place.w,
            );
        }
    }
}

fn button_caption(running: bool) -> String {
    pad::caption("Enter", tr(if running { "Stop" } else { "Measure" }))
}

/// Results to draw, without any sound.
#[cfg(test)]
pub(super) fn samples() -> [Finding; 2] {
    let finding = |measured: &[(usize, f64)], result| Finding {
        inputs: Vec::new(),
        player: 0,
        measured: measured.to_vec(),
        result,
    };
    let set = Result::Set {
        old_ms: 200,
        new_ms: 120,
    };
    [
        finding(&[(0, 124.0), (1, 131.0), (2, 58.0)], set),
        finding(&[(2, 58.0)], Result::TooQuiet(4)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_platform::mic::MAX_PLAYERS;

    fn inputs(names: &[(&str, i64)]) -> Inputs {
        let input = |(name, channel): &(&str, i64)| (name.to_string(), *channel);
        names.iter().map(input).collect()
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
            if let Some(finding) = test.listen(&sound, FRAME_MS, 200) {
                return finding;
            }
        }
        unreachable!()
    }

    #[test]
    fn the_delay_of_the_chosen_microphone_becomes_the_setting() {
        let inputs = inputs(&[("Radio", 0), ("Radio", 1), ("Laptop", 0), ("Radio", 0)]);
        let mut test = DelayTest::start(inputs, 1);
        assert_eq!(test.ears.len(), 3, "the fourth player shares a microphone");
        let finding = measure(&mut test, &[(0, 150.0), (1, 180.0), (2, 60.0)], 0.02);
        // What a frame waits for a block belongs to the delay as in a song.
        for (&(player, delay), expected) in finding.measured.iter().zip([150.0, 180.0, 60.0]) {
            assert!(
                (delay - expected - 12.0).abs() < 20.0,
                "{player}: {delay} instead of {expected}"
            );
        }
        assert_eq!(finding.measured.len(), 3);
        let new_ms = finding.delay_ms().unwrap();
        assert!((180..=210).contains(&new_ms), "{new_ms}");
        assert_eq!(new_ms % MIC_DELAY_STEP_MS, 0);
        assert_eq!(
            finding.result,
            Result::Set {
                old_ms: 200,
                new_ms
            }
        );
    }

    #[test]
    fn a_shared_microphone_counts_for_the_chosen_player() {
        let test = DelayTest::start(inputs(&[("A", 0), ("B", 0), ("A", 0)]), 2);
        let players: Vec<_> = test.ears.iter().map(|ear| ear.player).collect();
        assert_eq!(players, [2, 1]);
        assert!(DelayTest::start(inputs(&[("", 0)]), 0).ears.is_empty());
    }

    #[test]
    fn without_tones_the_setting_stays() {
        let mut test = DelayTest::start(inputs(&[("A", 0), ("B", 0)]), 0);
        // Only the microphone of somebody else hears them.
        let finding = measure(&mut test, &[(1, 90.0)], 0.1);
        assert_eq!(finding.result, Result::TooQuiet(0));
        assert_eq!((finding.delay_ms(), finding.measured.len()), (None, 1));

        // The loudspeakers do not play, so the clock does not move.
        let mut test = DelayTest::start(inputs(&[("A", 0)]), 0);
        assert!(test.listen(&[], SILENT_AFTER_MS, 200).is_none());
        let finding = test.listen(&[], 1.0, 200).unwrap();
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
                assert!(places.others.bottom() < card.bottom());
                let font = FontSpec::body(TEXT_SIZE * s);
                let result = |result| Finding {
                    inputs: Vec::new(),
                    player: 0,
                    measured: Vec::new(),
                    result,
                };
                let set = Result::Set {
                    old_ms: 200,
                    new_ms: 120,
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
