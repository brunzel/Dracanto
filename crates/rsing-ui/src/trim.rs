//! What a song leaves out by itself if the players want that: most of its intro,
//! its ending, and long breaks.
use rsing_format::{Line, Part, Song};
use rsing_library::SingingPrefs;

use crate::gameplay::{playback_range, GameplayEngine, RUN_UP_MS, SETTLE_MS, WORTHWHILE_MS};
use crate::SongVoice;

/// The song fades out for as long as this, at the end that it gets.
const FADE_OUT_MS: f64 = 3_000.0;
/// The same before it leaves a break, and while it comes in behind a cut.
const FADE_MS: f64 = 600.0;
/// How long the song stays after the last note before a break: the praise for the
/// line is read, and the phrase of the music ends.
const STAY_MS: f64 = 3_000.0;

/// The part of a song that is played.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Range {
    pub start_ms: f64,
    /// `None`: with the end of the audio.
    pub end_ms: Option<f64>,
    /// The start lies in the middle of the intro.
    pub fades_in: bool,
    /// The end comes before the one of the song.
    pub fades_out: bool,
}

impl Range {
    /// What is played of `song` for singers of these `parts`. As everywhere, a voice
    /// that nobody sings does not count. `audio_ms`: the length of the audio, if it is
    /// known.
    pub fn of(
        song: &Song,
        parts: &[Part],
        prefs: &SingingPrefs,
        mic_delay_ms: f64,
        audio_ms: Option<f64>,
    ) -> Self {
        let (start_ms, end_ms) = playback_range(song, mic_delay_ms);
        let mut range = Self {
            start_ms,
            end_ms,
            ..Default::default()
        };
        let (mut first_ms, mut last_ms) = (f64::INFINITY, f64::NEG_INFINITY);
        for line in sung_lines(song, parts) {
            for note in &line.notes {
                let (start, end) = crate::gameplay::span(song, note);
                first_ms = first_ms.min(start);
                last_ms = last_ms.max(end);
            }
        }
        if first_ms.is_infinite() {
            return range;
        }
        let start_ms = first_ms - prefs.intro_s as f64 * 1_000.0;
        if prefs.intro_s > 0 && start_ms > range.start_ms {
            range.start_ms = start_ms;
            range.fades_in = true;
        }
        let end_ms = last_ms + (prefs.outro_s as f64 * 1_000.0).max(mic_delay_ms + SETTLE_MS);
        let own_end_ms = range.end_ms.or(audio_ms).unwrap_or(f64::INFINITY);
        if prefs.outro_s > 0 && end_ms < own_end_ms {
            range.end_ms = Some(end_ms);
            range.fades_out = true;
        }
        range
    }

    /// Share of the volume at the end that the song gets.
    pub fn volume(&self, clock_ms: f64) -> f64 {
        let end_ms = self.end_ms.filter(|_| self.fades_out);
        end_ms.map_or(1.0, |end| ((end - clock_ms) / FADE_OUT_MS).clamp(0.0, 1.0))
    }
}

fn sung_lines<'a>(song: &'a Song, parts: &[Part]) -> impl Iterator<Item = &'a Line> {
    let of = |part, lines: &'a [Line]| if parts.contains(&part) { lines } else { &[] };
    let duet = of(Part::One, &song.p1_lines).iter();
    let duet = duet.chain(of(Part::Two, &song.p2_lines));
    song.lines.iter().chain(duet)
}

/// Share of the volume where the song came in behind a cut.
pub fn volume_behind(cut_ms: f64, clock_ms: f64) -> f64 {
    // A sample beside it is still the cut. Farther before it, a pause has led back.
    if clock_ms < cut_ms - 100.0 {
        return 1.0;
    }
    ((clock_ms - cut_ms) / FADE_MS).clamp(0.0, 1.0)
}

/// A break that is long enough to leave it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LongBreak {
    /// Where the song leaves ...
    pub from_ms: f64,
    /// ... and where it goes on.
    pub to_ms: f64,
}

impl LongBreak {
    /// Share of the volume before the song leaves.
    pub fn volume(&self, clock_ms: f64) -> f64 {
        ((self.from_ms - clock_ms) / FADE_MS).clamp(0.0, 1.0)
    }
}

impl GameplayEngine {
    /// The break at this place of the song that it leaves by itself, to go on `break_s`
    /// seconds before the next note. The last line has time to end, and as with
    /// [`Self::skip`] at least three seconds have to be won. The time before the first
    /// note is no break: it belongs to the intro.
    pub fn long_break(
        &self,
        voices: &[SongVoice],
        clock_ms: f64,
        break_s: i64,
    ) -> Option<LongBreak> {
        // Who comes back behind that place, as after a pause, hears the rest.
        const PASSING_MS: f64 = 1_000.0;
        let (sung_until, next) = self.around(voices, clock_ms);
        let from_ms = sung_until + STAY_MS.max(self.mic_delay_ms() + SETTLE_MS);
        let to_ms = next - break_s as f64 * 1_000.0;
        (break_s > 0
            && sung_until.is_finite()
            && next.is_finite()
            && (sung_until..from_ms + PASSING_MS).contains(&clock_ms)
            && to_ms - from_ms >= WORTHWHILE_MS - RUN_UP_MS)
            .then_some(LongBreak { from_ms, to_ms })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_audio::SongClock;
    use rsing_scoring::Difficulty;
    use std::sync::Arc;

    // 62.5 ms per beat from 20 s on. Part 1: 20-21 s and 45-46 s. Part 2: 30-31 s and
    // 60-61 s.
    const DUET: &str = "P1\n: 0 16 0 a\n- 16\n: 400 16 0 b\n- 416\n\
P2\n: 160 16 0 c\n- 176\n: 640 16 0 d\n- 656\nE\n";
    const BOTH: [Part; 2] = Part::ALL;

    fn song(tags: &str) -> Song {
        rsing_format::parse_song(&format!("#BPM:240\n#GAP:20000\n{tags}\n{DUET}"))
    }

    fn prefs(intro_s: i64, outro_s: i64) -> SingingPrefs {
        SingingPrefs {
            intro_s,
            outro_s,
            ..Default::default()
        }
    }

    fn range(tags: &str, parts: &[Part], prefs: &SingingPrefs) -> Range {
        Range::of(&song(tags), parts, prefs, 200.0, Some(90_000.0))
    }

    #[test]
    fn without_the_settings_the_song_stays_whole() {
        for tags in ["", "#START:12\n#END:70000", "#START:19\n#END:61000"] {
            let whole = range(tags, &BOTH, &SingingPrefs::default());
            let (start_ms, end_ms) = playback_range(&song(tags), 200.0);
            assert_eq!((whole.start_ms, whole.end_ms), (start_ms, end_ms), "{tags}");
            assert!(!whole.fades_in && !whole.fades_out);
            assert_eq!(whole.volume(89_999.0), 1.0);
        }
    }

    #[test]
    fn the_intro_and_the_ending_get_the_length_that_is_set() {
        let short = range("", &BOTH, &prefs(5, 0));
        assert_eq!((short.start_ms, short.end_ms), (15_000.0, None));
        assert!(short.fades_in && !short.fades_out);
        let short = range("", &BOTH, &prefs(0, 8));
        assert_eq!((short.start_ms, short.end_ms), (0.0, Some(69_000.0)));
        assert!(!short.fades_in && short.fades_out);
        // The fade ends with the song.
        let volumes = [65_999.0, 67_500.0, 69_000.0, 70_000.0].map(|ms| short.volume(ms));
        assert_eq!(volumes, [1.0, 0.5, 0.0, 0.0]);
    }

    #[test]
    fn a_song_that_is_shorter_already_stays_as_it_is() {
        let tagged = range("#START:17\n#END:63000", &BOTH, &prefs(5, 5));
        assert_eq!((tagged.start_ms, tagged.end_ms), (17_000.0, Some(63_000.0)));
        assert!(!tagged.fades_in && !tagged.fades_out);
        // The first note comes sooner, and the audio ends sooner.
        let whole = range("", &BOTH, &prefs(20, 0));
        assert_eq!((whole.start_ms, whole.fades_in), (0.0, false));
        let end = Range::of(&song(""), &BOTH, &prefs(0, 5), 200.0, Some(64_000.0));
        assert_eq!((end.end_ms, end.fades_out), (None, false));
    }

    #[test]
    fn a_voice_that_nobody_sings_is_no_reason_to_play_on() {
        let ends = |parts: &[Part]| {
            let range = range("", parts, &prefs(5, 5));
            (range.start_ms, range.end_ms.unwrap())
        };
        assert_eq!(ends(&BOTH), (15_000.0, 66_000.0));
        assert_eq!(ends(&[Part::One, Part::One]), (15_000.0, 51_000.0));
        assert_eq!(ends(&[Part::Two]), (25_000.0, 66_000.0));
    }

    #[test]
    fn a_long_break_ends_the_set_time_before_the_next_note() {
        let song = song("");
        let voices = SongVoice::all(&song);
        let at = |parts: &[Part], ms: f64, break_s: i64| {
            let clock = Arc::new(SongClock::new());
            let easy = Difficulty::Easy;
            let engine =
                GameplayEngine::with_voices(&song, &voices, parts, 44_100, 2_048, clock, easy);
            let found = engine.long_break(&voices, ms, break_s);
            found.map(|rest| (rest.from_ms, rest.to_ms))
        };
        // Alone: 24 s until the next note.
        let one = [Part::One];
        assert_eq!(at(&one, 22_000.0, 4), Some((24_000.0, 41_000.0)));
        assert_eq!(at(&one, 24_010.0, 10), Some((24_000.0, 35_000.0)));
        assert_eq!(at(&one, 22_000.0, 0), None, "switched off");
        // At least three seconds are won, or nothing happens.
        assert_eq!(at(&one, 22_000.0, 18), Some((24_000.0, 27_000.0)));
        assert_eq!(at(&one, 22_000.0, 19), None);
        // Not before the first note, in a note, behind the place or after the last note.
        for ms in [0.0, 20_500.0, 25_500.0, 41_000.0, 47_000.0] {
            assert_eq!(at(&one, ms, 4), None, "{ms}");
        }
        // Together everybody has to rest: nine seconds are too short here.
        assert_eq!(at(&BOTH, 22_000.0, 4), None);
        assert_eq!(at(&BOTH, 32_000.0, 4), Some((34_000.0, 41_000.0)));
    }

    #[test]
    fn the_song_leaves_and_comes_back_softly() {
        let rest = LongBreak {
            from_ms: 24_000.0,
            to_ms: 41_000.0,
        };
        let before = [23_000.0, 23_700.0, 24_000.0, 24_500.0].map(|ms| rest.volume(ms));
        assert_eq!(before, [1.0, 0.5, 0.0, 0.0]);
        let behind = [40_999.9, 41_000.0, 41_300.0, 45_000.0, 38_000.0];
        let behind = behind.map(|ms| volume_behind(41_000.0, ms));
        assert_eq!(
            behind,
            [0.0, 0.0, 0.5, 1.0, 1.0],
            "the last one after a pause"
        );
    }
}
