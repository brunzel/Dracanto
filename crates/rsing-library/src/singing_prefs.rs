//! Choices of the singing screen, the song sound, the song picture and the
//! microphones. Every default is what the game does without the choice.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

/// Bounds and step of [`SingingPrefs::mic_gain_db`].
pub const MIC_GAIN_MAX_DB: i64 = 18;
pub const MIC_GAIN_STEP_DB: i64 = 3;

/// Step of [`SingingPrefs::song_volume`], for the setting and the keys.
pub const SONG_VOLUME_STEP: i64 = 5;

/// Bounds of [`SingingPrefs::intro_s`], `break_s` and `outro_s` unless they are off.
/// Less would cut off the run-up to a note, or the praise for the last line.
pub const TRIM_MIN_S: i64 = 3;
pub const TRIM_MAX_S: i64 = 20;

/// Upper bound for [`SingingPrefs::song_fits`], so a damaged file stays harmless.
const SONG_FITS_MAX: usize = 10_000;

/// An enum of choices with a stored name for each. The first one is the default.
macro_rules! choices {
    ($(#[$doc:meta])* $name:ident { $($(#[$note:meta])* $variant:ident = $code:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name {
            $($(#[$note])* $variant),+
        }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            pub fn code(self) -> &'static str {
                match self {
                    $(Self::$variant => $code),+
                }
            }

            /// The default for a name that this version does not know.
            pub fn from_code(code: &str) -> Self {
                let known = Self::ALL.iter().find(|choice| choice.code() == code);
                known.copied().unwrap_or_default()
            }

            /// The choice `steps` further, around the end.
            pub fn step(self, steps: i64) -> Self {
                let count = Self::ALL.len() as i64;
                Self::ALL[(self as i64 + steps).rem_euclid(count) as usize]
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::ALL[0]
            }
        }
    };
}

choices! {
    /// What a score card shows in addition.
    ExtraDisplay {
        Off = "off",
        /// How well the last lines went.
        Rating = "rating",
        /// The sound that the microphone hears.
        Microphone = "microphone",
        /// The points that are still possible, as a number.
        Reachable = "reachable",
    }
}

choices! {
    /// How the singing screen is built.
    SingScreen {
        /// The notes run to a line.
        Normal = "normal",
        /// As in the UltraStar Deluxe CMD Mod: one line of the song at a time
        /// stands still, and every singer has own note lines.
        Retro = "retro",
    }
}

choices! {
    /// Which finished lines get a comment.
    LinePraise {
        Good = "good",
        /// The weak ones too.
        All = "all",
        Off = "off",
    }
}

choices! {
    /// How the words show what is being sung.
    LyricEffect {
        /// The color slides through the words.
        Slide = "slide",
        /// The whole syllable changes its color.
        Simple = "simple",
        /// The syllable starts large and shrinks into its place.
        Zoom = "zoom",
        /// A ball jumps from syllable to syllable.
        Ball = "ball",
    }
}

choices! {
    /// Names of notes in the place of the words.
    NoteNames {
        Off = "off",
        /// Do re mi fa sol la si.
        European = "european",
        /// Do re mi fa sol la ti.
        American = "american",
        /// Do re mi fa so la shi.
        Japanese = "japanese",
    }
}

choices! {
    /// Clicks that help with the rhythm. They are heard, never scored.
    Clicks {
        Off = "off",
        Notes = "notes",
        Beat = "beat",
        Both = "both",
    }
}

impl Clicks {
    pub fn on_notes(self) -> bool {
        matches!(self, Self::Notes | Self::Both)
    }

    pub fn on_beats(self) -> bool {
        matches!(self, Self::Beat | Self::Both)
    }
}

choices! {
    /// Where song videos play.
    VideoShow {
        Full = "full",
        /// While singing in half the size, in the middle of the picture.
        Half = "half",
        /// In the song selection only.
        Preview = "preview",
        Off = "off",
    }
}

impl VideoShow {
    pub fn while_singing(self) -> bool {
        matches!(self, Self::Full | Self::Half)
    }

    pub fn in_preview(self) -> bool {
        self != Self::Off
    }
}

choices! {
    /// How a song video of another shape fills the picture.
    VideoFit {
        /// Without bars; the edges are cut off.
        Fill = "fill",
        /// Everything is visible, but distorted.
        Stretch = "stretch",
        /// Everything is visible, with bars.
        Bars = "bars",
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SingingPrefs {
    pub screen: SingScreen,
    pub extra_display: ExtraDisplay,
    pub line_praise: LinePraise,
    /// Sparks, rings, flying points and the pulse of the light.
    pub effects: bool,
    /// The time bar counts down instead of naming the length.
    pub time_remaining: bool,
    /// Results carry the titles of the old karaoke games.
    pub old_titles: bool,
    /// Seconds of the song before its first note. 0 plays the whole intro.
    pub intro_s: i64,
    /// Seconds before the next note where the song goes on after a long break. 0 plays
    /// all breaks.
    pub break_s: i64,
    /// Seconds of the song after its last note. 0 plays it to its end.
    pub outro_s: i64,
    pub lyric_effect: LyricEffect,
    /// Mark the syllables that count twice.
    pub golden_syllables: bool,
    /// The lyrics show the tildes of the file, one for every held note.
    pub tildes: bool,
    pub note_names: NoteNames,
    /// C, C#, D … stand beside the notes, each at its own height.
    pub pitch_letters: bool,
    /// Without it the notes alone make the 10,000 points, and nothing becomes
    /// a record.
    pub line_bonus: bool,
    /// All singers share the average of their scores. Nothing becomes a record.
    pub sing_together: bool,
    /// Volume (0..100) of the song while singing.
    pub song_volume: i64,
    /// Original vocals on the stage, in percent.
    pub vocal_level: i64,
    /// The same in Karaoke, where the voice of the singer is not wanted at first.
    pub karaoke_vocals: i64,
    /// Bring all songs to a similar loudness.
    pub match_loudness: bool,
    pub clicks: Clicks,
    /// The notes of the song editor sound like a piano.
    pub editor_piano: bool,
    pub video: VideoShow,
    pub video_fit: VideoFit,
    /// Song key -> fit chosen for this song alone.
    pub song_fits: BTreeMap<String, VideoFit>,
    pub show_frame_rate: bool,
    /// Amplification of all microphones in dB.
    pub mic_gain_db: i64,
    /// Write what every singer sings into a file.
    pub record_voices: bool,
}

impl Default for SingingPrefs {
    fn default() -> Self {
        Self {
            screen: SingScreen::default(),
            extra_display: ExtraDisplay::default(),
            line_praise: LinePraise::default(),
            effects: true,
            time_remaining: false,
            old_titles: false,
            intro_s: 0,
            break_s: 0,
            outro_s: 0,
            lyric_effect: LyricEffect::default(),
            golden_syllables: true,
            tildes: true,
            note_names: NoteNames::default(),
            pitch_letters: false,
            line_bonus: true,
            sing_together: false,
            song_volume: 100,
            vocal_level: 100,
            karaoke_vocals: 0,
            match_loudness: true,
            clicks: Clicks::default(),
            editor_piano: true,
            video: VideoShow::default(),
            video_fit: VideoFit::default(),
            song_fits: BTreeMap::new(),
            show_frame_rate: false,
            mic_gain_db: 0,
            record_voices: false,
        }
    }
}

impl SingingPrefs {
    /// How the video of one song fills the picture.
    pub fn fit_of(&self, song: &str) -> VideoFit {
        self.song_fits.get(song).copied().unwrap_or(self.video_fit)
    }

    /// Choose the next fit for one song. The one of the settings needs no
    /// entry, so the song follows the settings again.
    pub fn next_fit(&mut self, song: &str) -> VideoFit {
        let fit = self.fit_of(song).step(1);
        if song.is_empty() || fit == self.video_fit {
            self.song_fits.remove(song);
        } else if self.song_fits.len() < SONG_FITS_MAX || self.song_fits.contains_key(song) {
            self.song_fits.insert(song.into(), fit);
        }
        fit
    }

    /// Both charts keep the choice, as they keep the mark as a favourite.
    pub(crate) fn copy_fit(&mut self, old: &str, new: &str) {
        if let Some(fit) = self.song_fits.get(old).copied() {
            self.song_fits.insert(new.into(), fit);
        }
    }

    pub(crate) fn from_json(data: &Map<String, Value>) -> Self {
        let mut prefs = Self::default();
        let text = |key: &str| data.get(key).and_then(Value::as_str);
        let switch = |key: &str, to: &mut bool| {
            if let Some(on) = data.get(key).and_then(Value::as_bool) {
                *to = on;
            }
        };
        let number = |key: &str, to: &mut i64, max: i64| {
            if let Some(value) = crate::settings::int_field(data, key) {
                *to = value.clamp(0, max);
            }
        };
        let code = |key: &str| text(key).unwrap_or_default();
        prefs.screen = SingScreen::from_code(code("sing_screen"));
        prefs.extra_display = ExtraDisplay::from_code(code("extra_display"));
        prefs.line_praise = LinePraise::from_code(code("line_praise"));
        switch("effects", &mut prefs.effects);
        switch("time_remaining", &mut prefs.time_remaining);
        switch("old_titles", &mut prefs.old_titles);
        for (key, to) in [
            ("intro_s", &mut prefs.intro_s),
            ("break_s", &mut prefs.break_s),
            ("outro_s", &mut prefs.outro_s),
        ] {
            number(key, to, TRIM_MAX_S);
            if *to > 0 {
                *to = (*to).max(TRIM_MIN_S);
            }
        }
        prefs.lyric_effect = LyricEffect::from_code(code("lyric_effect"));
        switch("golden_syllables", &mut prefs.golden_syllables);
        switch("lyric_tildes", &mut prefs.tildes);
        prefs.note_names = NoteNames::from_code(code("note_names"));
        switch("pitch_letters", &mut prefs.pitch_letters);
        switch("line_bonus", &mut prefs.line_bonus);
        switch("sing_together", &mut prefs.sing_together);
        number("song_volume", &mut prefs.song_volume, 100);
        number("vocal_level", &mut prefs.vocal_level, 100);
        number("karaoke_vocals", &mut prefs.karaoke_vocals, 100);
        switch("match_loudness", &mut prefs.match_loudness);
        prefs.clicks = Clicks::from_code(code("clicks"));
        switch("editor_piano", &mut prefs.editor_piano);
        prefs.video = VideoShow::from_code(code("video"));
        prefs.video_fit = VideoFit::from_code(code("video_fit"));
        if let Some(songs) = data.get("song_fits").and_then(Value::as_object) {
            prefs.song_fits = songs
                .iter()
                .take(SONG_FITS_MAX)
                .filter_map(|(song, fit)| Some((song.clone(), VideoFit::from_code(fit.as_str()?))))
                .collect();
        }
        switch("show_frame_rate", &mut prefs.show_frame_rate);
        number("mic_gain_db", &mut prefs.mic_gain_db, MIC_GAIN_MAX_DB);
        switch("record_voices", &mut prefs.record_voices);
        prefs
    }

    pub(crate) fn write_json(&self, data: &mut Map<String, Value>) {
        let fits: Map<String, Value> = self
            .song_fits
            .iter()
            .map(|(song, fit)| (song.clone(), fit.code().into()))
            .collect();
        let values: [(&str, Value); 28] = [
            ("sing_screen", self.screen.code().into()),
            ("extra_display", self.extra_display.code().into()),
            ("line_praise", self.line_praise.code().into()),
            ("effects", self.effects.into()),
            ("time_remaining", self.time_remaining.into()),
            ("old_titles", self.old_titles.into()),
            ("intro_s", self.intro_s.into()),
            ("break_s", self.break_s.into()),
            ("outro_s", self.outro_s.into()),
            ("lyric_effect", self.lyric_effect.code().into()),
            ("golden_syllables", self.golden_syllables.into()),
            ("lyric_tildes", self.tildes.into()),
            ("note_names", self.note_names.code().into()),
            ("pitch_letters", self.pitch_letters.into()),
            ("line_bonus", self.line_bonus.into()),
            ("sing_together", self.sing_together.into()),
            ("song_volume", self.song_volume.into()),
            ("vocal_level", self.vocal_level.into()),
            ("karaoke_vocals", self.karaoke_vocals.into()),
            ("match_loudness", self.match_loudness.into()),
            ("clicks", self.clicks.code().into()),
            ("editor_piano", self.editor_piano.into()),
            ("video", self.video.code().into()),
            ("video_fit", self.video_fit.code().into()),
            ("song_fits", fits.into()),
            ("show_frame_rate", self.show_frame_rate.into()),
            ("mic_gain_db", self.mic_gain_db.into()),
            ("record_voices", self.record_voices.into()),
        ];
        data.extend(values.map(|(key, value)| (key.to_string(), value)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changed() -> SingingPrefs {
        SingingPrefs {
            screen: SingScreen::Retro,
            extra_display: ExtraDisplay::Microphone,
            line_praise: LinePraise::All,
            effects: false,
            time_remaining: true,
            old_titles: true,
            intro_s: 5,
            break_s: 4,
            outro_s: 12,
            lyric_effect: LyricEffect::Ball,
            golden_syllables: false,
            tildes: false,
            note_names: NoteNames::Japanese,
            pitch_letters: true,
            line_bonus: false,
            sing_together: true,
            song_volume: 35,
            vocal_level: 45,
            karaoke_vocals: 15,
            match_loudness: false,
            clicks: Clicks::Both,
            editor_piano: false,
            video: VideoShow::Preview,
            video_fit: VideoFit::Bars,
            song_fits: [("a".to_string(), VideoFit::Stretch)].into(),
            show_frame_rate: true,
            mic_gain_db: 12,
            record_voices: true,
        }
    }

    #[test]
    fn everything_survives_saving_and_loading() {
        for prefs in [SingingPrefs::default(), changed()] {
            let mut data = Map::new();
            prefs.write_json(&mut data);
            assert_eq!(SingingPrefs::from_json(&data), prefs);
        }
    }

    #[test]
    fn a_damaged_file_falls_back_to_the_defaults() {
        assert_eq!(
            SingingPrefs::from_json(&Map::new()),
            SingingPrefs::default()
        );
        let damaged = serde_json::json!({
            "extra_display": 4, "line_praise": "loud", "effects": "yes",
            "song_volume": 900, "mic_gain_db": -7, "intro_s": -4, "break_s": true, "outro_s": "long", "song_fits": ["a"], "video": null,
        });
        let prefs = SingingPrefs::from_json(damaged.as_object().unwrap());
        assert_eq!(prefs, SingingPrefs::default());
        let loud = serde_json::json!({ "mic_gain_db": 60, "intro_s": 1, "outro_s": 99 });
        let prefs = SingingPrefs::from_json(loud.as_object().unwrap());
        assert_eq!(prefs.mic_gain_db, MIC_GAIN_MAX_DB);
        assert_eq!((prefs.intro_s, prefs.outro_s), (TRIM_MIN_S, TRIM_MAX_S));
    }

    #[test]
    fn stepping_visits_every_choice_in_both_directions() {
        let mut effect = LyricEffect::default();
        for wanted in LyricEffect::ALL {
            assert_eq!(effect, *wanted);
            assert_eq!(effect.step(1).step(-1), effect);
            effect = effect.step(1);
        }
        assert_eq!(effect, LyricEffect::default());
        assert_eq!(VideoFit::Fill.step(-1), VideoFit::Bars);
    }

    #[test]
    fn a_song_keeps_its_own_fit_until_it_is_the_one_of_the_settings() {
        let mut prefs = SingingPrefs::default();
        assert_eq!(prefs.next_fit("a"), VideoFit::Stretch);
        assert_eq!(prefs.fit_of("a"), VideoFit::Stretch);
        assert_eq!(prefs.fit_of("b"), VideoFit::Fill);
        assert_eq!(prefs.next_fit("a"), VideoFit::Bars);
        prefs.copy_fit("a", "c");
        assert_eq!(prefs.fit_of("c"), VideoFit::Bars);
        assert_eq!(prefs.next_fit("a"), VideoFit::Fill);
        assert!(!prefs.song_fits.contains_key("a"));
    }

    #[test]
    fn the_choices_say_what_plays_where() {
        assert!(Clicks::Both.on_notes() && Clicks::Both.on_beats());
        assert!(Clicks::Notes.on_notes() && !Clicks::Notes.on_beats());
        assert!(!Clicks::Off.on_notes() && !Clicks::Off.on_beats());
        assert!(VideoShow::Half.while_singing() && VideoShow::Half.in_preview());
        assert!(!VideoShow::Preview.while_singing() && VideoShow::Preview.in_preview());
        assert!(!VideoShow::Off.while_singing() && !VideoShow::Off.in_preview());
    }
}
