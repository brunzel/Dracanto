//! What players may add to the singing screen or take away from it, and the
//! extra display on the score cards. It is decoration: nothing here changes
//! points.

use crate::i18n::{message, tr};
use crate::inks::good;
use crate::lyric_look::LyricLook;
use crate::starlight::{fit_width, label, score_label, Fitted};
use rsing_library::{ExtraDisplay, SingScreen, SingingPrefs};
use rsing_render::*;

/// The choices of the player for the picture of a song.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StageOptions {
    pub screen: SingScreen,
    pub extra: ExtraDisplay,
    /// Sparks, rings, flying points and the light of the chorus.
    pub effects: bool,
    /// The time bar counts down instead of naming the length of the song.
    pub time_remaining: bool,
    /// A title for the score on the results page.
    pub old_titles: bool,
    pub look: LyricLook,
}

impl Default for StageOptions {
    fn default() -> Self {
        Self::from(&SingingPrefs::default())
    }
}

impl From<&SingingPrefs> for StageOptions {
    fn from(prefs: &SingingPrefs) -> Self {
        Self {
            screen: prefs.screen,
            extra: prefs.extra_display,
            effects: prefs.effects,
            time_remaining: prefs.time_remaining,
            old_titles: prefs.old_titles,
            look: LyricLook {
                effect: prefs.lyric_effect,
                golden: prefs.golden_syllables,
                names: prefs.note_names,
                tildes: prefs.tildes,
            },
        }
    }
}

/// The rating bar after a line. It begins at 50 and stays between 0 and 99; a
/// line lifts it from two thirds of its notes on.
pub fn next_rating(rating: i32, share: f64) -> i32 {
    (rating + (share * 40.0 - 26.0).floor() as i32).clamp(0, 99)
}

/// Loudness of the last seconds.
const SIGNAL_STEPS: usize = 32;
const SIGNAL_STEP_MS: f64 = 50.0;

/// The values behind the extra display of one singer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extras {
    rating: i32,
    /// The needle follows the rating.
    needle: f32,
    /// Oldest first.
    signal: [f32; SIGNAL_STEPS],
    since_step_ms: f64,
}

impl Default for Extras {
    fn default() -> Self {
        Self {
            rating: 50,
            needle: 50.0,
            signal: [0.0; SIGNAL_STEPS],
            since_step_ms: 0.0,
        }
    }
}

impl Extras {
    pub fn rating(&self) -> i32 {
        self.rating
    }

    /// The same between two ratings, from 0 to 1.
    pub(crate) fn share(&self) -> f32 {
        (self.needle / 99.0).clamp(0.0, 1.0)
    }

    pub(crate) fn line_finished(&mut self, share: f64) {
        self.rating = next_rating(self.rating, share);
    }

    pub(crate) fn advance(&mut self, dt_ms: f64, level: f32) {
        self.needle += (self.rating as f32 - self.needle) * (1.0 - (-dt_ms / 250.0).exp()) as f32;
        self.since_step_ms += dt_ms;
        while self.since_step_ms >= SIGNAL_STEP_MS {
            self.since_step_ms -= SIGNAL_STEP_MS;
            self.signal.rotate_left(1);
            self.signal[SIGNAL_STEPS - 1] = 0.0;
        }
        let newest = &mut self.signal[SIGNAL_STEPS - 1];
        *newest = newest.max(level.clamp(0.0, 1.0));
    }
}

/// One extra display in `place`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_extra(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    display: ExtraDisplay,
    extras: &Extras,
    attainable: Option<i64>,
    color: Color,
    place: Rect,
    s: f32,
) {
    match display {
        ExtraDisplay::Off => {}
        ExtraDisplay::Rating => draw_rating(list, extras.share(), place, s),
        ExtraDisplay::Microphone => draw_signal(list, &extras.signal, color, place),
        ExtraDisplay::Reachable => {
            let Some(attainable) = attainable else {
                return;
            };
            let (shown, font, w) = reachable(text, attainable, place.w, s);
            let (x, y) = (place.right() - w, place.centery() - font.size * 0.64);
            label(text, gpu, list, &shown, x, y, font, TEXT_DIM, w + s);
        }
    }
}

/// The points that can still be reached. Narrow cards have only room for the
/// number. The largest one decides, so that the text does not change in a song.
fn reachable(text: &mut TextRenderer, attainable: i64, room: f32, s: f32) -> Fitted {
    const FLOOR: f32 = 0.7;
    let font = FontSpec::body(18.0 * s);
    let line = |points| message("up to {n}", &[("n", score_label(points))]);
    let smallest = FontSpec::body(font.size * FLOOR);
    let shown = if text.measure(&line(10_000), smallest, None).0 <= room {
        line(attainable)
    } else {
        score_label(attainable)
    };
    fit_width(text, &shown, font, room, FLOOR)
}

/// From weak on the left to strong on the right, with a needle.
fn draw_rating(list: &mut DrawList, share: f32, place: Rect, s: f32) {
    let h = 8.0 * s;
    let y = place.centery() - h / 2.0;
    let half = place.w / 2.0;
    let radius = h / 2.0;
    list.rrect(place.x, y, place.w, h, radius, GOLD);
    list.gradient(place.x, y, half, h, radius, DANGER, GOLD, true);
    let middle = place.x + half;
    list.gradient(middle, y, half, h, radius, GOLD, good(), true);
    let (w, tall) = (4.0 * s, 18.0 * s);
    let x = place.x + place.w * share.clamp(0.0, 1.0) - w / 2.0;
    let top = place.centery() - tall / 2.0;
    list.rrect(x - s, top - s, w + 2.0 * s, tall + 2.0 * s, w, PANEL);
    list.rrect(x, top, w, tall, w / 2.0, TEXT);
}

/// The loudness as bars around the middle, the newest on the right.
fn draw_signal(list: &mut DrawList, signal: &[f32], color: Color, place: Rect) {
    let step = place.w / signal.len() as f32;
    let w = step * 0.6;
    for (i, level) in signal.iter().enumerate() {
        let h = (place.h * level).max(w);
        let age = i as f32 / signal.len() as f32;
        let x = place.x + i as f32 * step;
        let shade = color.with_alpha(0.35 + 0.65 * age);
        list.rrect(x, place.centery() - h / 2.0, w, h, w / 2.0, shade);
    }
}

/// The phase and the requested level are independent. While a block is missing
/// the master can be audible even with the slider at zero.
pub(crate) fn vocal_caption(source: rsing_audio::VocalSource) -> String {
    use rsing_audio::VocalSource::*;
    let name = tr("Original vocals");
    match source {
        Off => format!("{} · {}", tr("Vocal separation"), tr("Off")),
        StereoCenter => format!("Stereo · {name}"),
        Preparing => format!("{} · {}", name, tr("Loading…")),
        Separated => format!("HTDemucs · {name}"),
        Supplied => format!("{} · {name}", tr("Backing track")),
        Unavailable => format!("{} · {}", name, tr("Playing the original mix")),
    }
}

/// Temporary level indicator to the left of the recording indicator, below the timeline.
pub(crate) fn draw_vocals(
    status: rsing_audio::VocalStatus,
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    w: f32,
    h: f32,
) {
    use rsing_audio::VocalSource;
    if status.source == VocalSource::Off {
        return;
    }
    let s = crate::viewport_scale(w, h);
    let font = FontSpec::body(15. * s);
    let caption = vocal_caption(status.source);
    let value = format!("{} %", status.level);
    let width = text.measure(&value, font, None).0;
    let x = 30. * s;
    let y = h - 28. * s;
    let room = (w * 0.33 - x - width - 56. * s).max(s);
    let name_width = text.measure(&caption, font, None).0.min(room);
    let value_x = x + name_width + 18. * s;
    list.rrect(
        x - 10. * s,
        y,
        value_x + width - x + 23. * s,
        24. * s,
        10. * s,
        SCRIM.with_alpha(0.86),
    );
    label(
        text,
        gpu,
        list,
        &caption,
        x,
        y + 2. * s,
        font,
        ON_SCRIM,
        room + s,
    );
    label(
        text,
        gpu,
        list,
        &value,
        value_x,
        y + 2. * s,
        font,
        ACCENT_HOT,
        width + s,
    );
}

/// Says at the lower edge that the voices are being kept.
pub fn draw_recording(text: &mut TextRenderer, gpu: &Gpu, list: &mut DrawList, w: f32, h: f32) {
    let s = crate::viewport_scale(w, h);
    let font = FontSpec::body(17.0 * s);
    let caption = tr("Recording the voices");
    let text_w = text.measure(caption, font, None).0;
    let dot = 11.0 * s;
    let x = (w - text_w - dot - 8.0 * s) / 2.0;
    let middle = h - 18.0 * s;
    let start = list.items.len();
    list.circle(x, middle - dot / 2.0, dot, DANGER);
    let left = x + dot + 8.0 * s;
    let y = middle - font.size * 0.64;
    label(
        text,
        gpu,
        list,
        caption,
        left,
        y,
        font,
        ON_SCRIM,
        text_w + s,
    );
    list.outline_since(start, 1.2 * s, Color::BLACK.with_alpha(0.6));
}

/// The title that belongs to a score, as karaoke games gave them in the past.
pub fn old_title(score: i64) -> &'static str {
    match score {
        ..=2000 => "Anti-talent",
        2001..=4000 => "Shower singer",
        4001..=6000 => "Newcomer",
        6001..=8000 => "Lead vocalist",
        8001..=9000 => "Chart topper",
        9001..=9800 => "Superstar",
        _ => "Ultrastar",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rating_begins_in_the_middle_and_stays_inside_its_bounds() {
        let mut extras = Extras::default();
        assert_eq!(extras.rating(), 50);
        for (share, expected) in [(1.0, 64), (0.65, 64), (0.64, 63), (0.0, 37), (0.0, 11)] {
            extras.line_finished(share);
            assert_eq!(extras.rating(), expected, "{share}");
        }
        assert_eq!(next_rating(11, 0.0), 0);
        assert_eq!(next_rating(90, 1.0), 99);
    }

    #[test]
    fn the_points_that_can_be_reached_are_never_cut_off() {
        use crate::i18n::set_language;
        use crate::stage_layout::StageLayout;
        use rsing_platform::mic::MAX_PLAYERS;
        let mut text = TextRenderer::embedded_only();
        for language in rsing_library::Language::ALL {
            set_language(language);
            for players in 1..=MAX_PLAYERS {
                let layout = StageLayout::new(players, false, 1280.0, 720.0);
                // The same place as on the score card.
                let room = (layout.card(0).w - 152.0).min(100.0);
                for points in [10_000, 9_850, 850] {
                    let (shown, _, w) = reachable(&mut text, points, room, 1.0);
                    let case = format!("{language:?} {players}: {shown}");
                    assert!(shown.contains(&score_label(points)), "{case}");
                    assert!(!shown.contains('…') && w <= room, "{case}");
                }
            }
        }
        set_language(rsing_library::Language::English);
        let mut shown = |room| reachable(&mut text, 850, room, 1.0).0;
        assert_eq!(shown(100.0), "up to 850");
        assert_eq!(shown(38.0), "850");
        set_language(rsing_library::Language::default());
    }

    #[test]
    fn the_signal_keeps_the_loudest_moment_of_every_step() {
        let mut extras = Extras::default();
        for level in [0.2, 0.9, 0.1] {
            extras.advance(10.0, level);
        }
        assert_eq!(extras.signal[SIGNAL_STEPS - 1], 0.9);
        extras.advance(SIGNAL_STEP_MS, 0.3);
        assert_eq!(extras.signal[SIGNAL_STEPS - 2..], [0.9, 0.3]);
        extras.advance(SIGNAL_STEP_MS * SIGNAL_STEPS as f64, 0.0);
        assert!(extras.signal.iter().all(|level| *level == 0.0));
    }

    #[test]
    fn every_score_has_a_title_and_better_ones_come_later() {
        let mut titles: Vec<_> = (0..=10_000).step_by(10).map(old_title).collect();
        titles.dedup();
        assert_eq!(titles.len(), 7);
        assert_eq!(old_title(2000), "Anti-talent");
        assert_eq!(old_title(2010), "Shower singer");
        assert_eq!(old_title(10_000), "Ultrastar");
    }

    #[test]
    fn nothing_is_added_or_missing_out_of_the_box() {
        let options = StageOptions::default();
        assert_eq!(options.extra, ExtraDisplay::Off);
        assert!(options.effects && !options.time_remaining && !options.old_titles);
        assert_eq!(options.look, LyricLook::default());
    }
}
