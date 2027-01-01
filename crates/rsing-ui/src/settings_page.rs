//! The settings page: categories on the left, the rows of one category on the
//! right and a sentence about the selected row below them.
//!
//! A new setting is an entry of [`Row`]. The compiler asks for everything else
//! it needs: its category, its texts, its value and how that changes. Stored
//! values live in [`Settings`].

use rsing_library::settings::{
    CHALLENGE_JOKERS_MAX, COLLAGE_COUNT_MAX, COLLAGE_TENURE_MAX, COLLAGE_TENURE_MIN,
    COLLAGE_TENURE_STEP, DUEL_SHARE_STEP, MEDLEY_LEAD_MAX, MEDLEY_LEAD_MIN, MEDLEY_PAUSE_MAX,
    MIC_GATE_MAX_DB, MIC_GATE_MIN_DB, MIC_GATE_STEP_DB, MUSIC_OFF_STEP, PICTURE_OFFSET_MAX_MS,
    PICTURE_OFFSET_MIN_MS, PICTURE_OFFSET_STEP_MS, PREVIEW_FADE_MAX_MS, PREVIEW_FADE_STEP_MS,
    STICK_SENSITIVITY_MAX, STICK_SENSITIVITY_MIN,
};
use rsing_library::{
    BestList, CantiPlace, Clicks, ContestKind, ExtraDisplay, GroupBy, LinePraise, LyricEffect,
    MotionMode, NoteNames, NoteSize, PadSigns, Settings, SheetMode, ShuffleTime, SingScreen,
    SongSort, StageView, VideoFit, VideoShow, MIC_GAIN_MAX_DB, MIC_GAIN_STEP_DB, SONG_VOLUME_STEP,
    TRIM_MAX_S, TRIM_MIN_S,
};
use rsing_platform::config::display_path;
use rsing_platform::folders::{DESKTOP, DOCUMENTS, PICTURES};
use rsing_render::{
    draw_icon, DrawList, FontSpec, Gpu, Rect, TextRenderer, ACCENT, ACCENT_HOT, BG, PANEL_BORDER,
    SCRIM, SURFACE, SURFACE_SOFT, TEXT, TEXT_DIM,
};

use crate::contest::{save_modes, selected_modes};
use crate::i18n::tr;
use crate::pointer::{Action, HitRegion};
use crate::setting_list::SettingList;
use crate::starlight::{label, paragraph};
use crate::viewport_scale;

/// Percent of one step of a volume.
const VOLUME_STEP: i64 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    General,
    Songs,
    Singing,
    Text,
    Scoring,
    Sound,
    Picture,
    Microphones,
    Camera,
    Gamepad,
    Party,
    Advanced,
}

impl Category {
    pub const ALL: [Self; 12] = [
        Self::General,
        Self::Songs,
        Self::Singing,
        Self::Text,
        Self::Scoring,
        Self::Sound,
        Self::Picture,
        Self::Microphones,
        Self::Camera,
        Self::Gamepad,
        Self::Party,
        Self::Advanced,
    ];

    pub fn label(self) -> &'static str {
        tr(match self {
            Self::General => "General",
            Self::Songs => "Song selection",
            Self::Singing => "Singing",
            Self::Text => "Notes and lyrics",
            Self::Scoring => "Points",
            Self::Sound => "Sound",
            Self::Picture => "Picture and video",
            Self::Microphones => "Microphones",
            Self::Camera => "Camera",
            Self::Gamepad => "Gamepad",
            Self::Party => "Party",
            Self::Advanced => "Advanced",
        })
    }

    fn icon(self) -> &'static str {
        match self {
            Self::General => "gear",
            Self::Songs => "disc",
            Self::Singing => "mic",
            Self::Text => "music_note",
            Self::Scoring => "star",
            Self::Sound => "waveform",
            Self::Picture => "sparkle",
            Self::Microphones => "mic",
            Self::Camera => "camera",
            Self::Gamepad => "gamepad",
            Self::Party => "trophy",
            Self::Advanced => "gear",
        }
    }

    pub fn rows(self) -> impl Iterator<Item = Row> {
        Row::ALL.into_iter().filter(move |r| r.category() == self)
    }
}

/// One line of the page, in the order of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Row {
    Language,
    Canti,
    MeetCanti,
    AskToLeave,
    Fullscreen,
    ResetAll,
    GroupBy,
    SongSort,
    BestList,
    EveryVersion,
    PreviewFade,
    PreviewVideo,
    PreviewVolume,
    SearchLyrics,
    Shuffle,
    SkippedSongs,
    /// Results from UltraStar and back.
    UltraStar,
    SongCounter,
    SongDifficulty,
    SongFolders,
    ReadSongs,
    SingScreen,
    StageView,
    Streaks,
    Effects,
    ExtraDisplay,
    LinePraise,
    NoteSheets,
    NoteSize,
    OldTitles,
    TimeDisplay,
    TopList,
    SkipIntro,
    SkipBreaks,
    SkipOutro,
    LyricsSize,
    LyricEffect,
    GoldenSyllables,
    Tildes,
    NoteNames,
    PitchLetters,
    Difficulty,
    LineBonus,
    SingTogether,
    Sounds,
    Applause,
    CollageVolume,
    SongVolume,
    VocalLevel,
    KaraokeVocals,
    Demucs,
    MatchLoudness,
    Clicks,
    EditorNotes,
    Theme,
    Motion,
    Background,
    CollageCount,
    CollageTenure,
    PictureOffset,
    Video,
    VideoFit,
    FrameRate,
    Microphones,
    MicGate,
    AbortedDuel,
    Camera,
    CameraAuto,
    CameraMirror,
    CameraSize,
    ChallengeJokers,
    ChallengeModes,
    PartyModes,
    DuelShare,
    MusicOff,
    Gamepad,
    Handicap,
    MicGain,
    PadSigns,
    PadSwapped,
    Pairings,
    PointsBy,
    RecordVoices,
    StickSensitivity,
    MedleyLead,
    MedleyPause,
    HardwareDecoding,
    MedleyTagged,
    OutputFolder,
    SessionLog,
}

// The shared rows follow the first Challenge. Changing them here sets the
// value for all applicable contests. A single setup can still override it.
fn jokers(settings: &Settings) -> i64 {
    settings
        .contest_setups
        .kinds
        .get(ContestKind::Single.code())
        .and_then(|setup| setup.jokers)
        .map_or(settings.challenge_jokers, |n| {
            n.min(CHALLENGE_JOKERS_MAX as usize) as i64
        })
}

fn set_jokers(settings: &mut Settings, value: i64) {
    for kind in [ContestKind::Single, ContestKind::League] {
        let default = if kind == ContestKind::Single {
            settings.challenge_jokers
        } else {
            CHALLENGE_JOKERS_MAX
        };
        settings.contest_setups.edit(kind, |setup| {
            setup.jokers = (value != default).then_some(value as usize);
        });
    }
}

fn handicap(settings: &Settings) -> bool {
    settings
        .contest_setups
        .kinds
        .get(ContestKind::Single.code())
        .and_then(|setup| setup.handicap)
        .unwrap_or(settings.contest_handicap)
}

fn set_handicap(settings: &mut Settings, value: bool) {
    let own = (value != settings.contest_handicap).then_some(value);
    for kind in ContestKind::ALL {
        settings
            .contest_setups
            .edit(kind, |setup| setup.handicap = own);
    }
}

/// Rows whose value is one field of the settings. What is not listed here is
/// never marked as changed and never reset: most links, and the language, which would
/// leave a player with texts that they cannot read.
macro_rules! fields {
    ($($row:ident => $($field:ident).+),* $(,)?) => {
        impl Row {
            /// Whether the value differs from the one out of the box.
            pub fn changed(self, settings: &Settings, standard: &Settings) -> bool {
                match self {
                    $(Self::$row => settings.$($field).+ != standard.$($field).+,)*
                    Self::ChallengeModes | Self::PartyModes => {
                        let party = self == Self::PartyModes;
                        selected_modes(settings, party) != selected_modes(standard, party)
                    }
                    Self::ChallengeJokers => jokers(settings) != jokers(standard),
                    Self::Handicap => handicap(settings) != handicap(standard),
                    _ => false,
                }
            }

            /// The value out of the box.
            pub fn reset(self, settings: &mut Settings, standard: &Settings) {
                match self {
                    $(Self::$row => settings.$($field).+ = standard.$($field).+.clone(),)*
                    Self::ChallengeModes | Self::PartyModes => {
                        let party = self == Self::PartyModes;
                        save_modes(settings, party, &selected_modes(standard, party));
                    }
                    Self::ChallengeJokers => set_jokers(settings, jokers(standard)),
                    Self::Handicap => set_handicap(settings, handicap(standard)),
                    _ => {}
                }
            }
        }
    };
}

fields! {
    Canti => canti,
    AskToLeave => ask_to_leave,
    Fullscreen => fullscreen,
    GroupBy => group_by,
    SongSort => song_sort,
    Shuffle => shuffle,
    SearchLyrics => search_lyrics,
    BestList => best_list,
    SongCounter => song_counter,
    SongDifficulty => song_difficulty,
    PreviewVolume => preview_volume,
    PreviewFade => preview_fade_ms,
    PreviewVideo => preview_video,
    EveryVersion => every_version,
    SingScreen => singing.screen,
    StageView => stage_view,
    Streaks => show_streaks,
    NoteSheets => sheet_mode,
    NoteSize => note_size,
    TopList => top_list,
    LyricsSize => lyrics_large,
    Sounds => sound_volume,
    Applause => applause_volume,
    CollageVolume => collage_volume,
    Theme => theme,
    Motion => motion_mode,
    Background => background_mode,
    CollageCount => collage_count,
    CollageTenure => collage_tenure,
    PictureOffset => picture_offset_ms,
    MicGate => mic_gate_db,
    Camera => camera,
    CameraSize => camera_size,
    CameraMirror => camera_mirror,
    CameraAuto => camera_auto,
    Gamepad => gamepad,
    PadSigns => pad_signs,
    PadSwapped => pad_swapped,
    StickSensitivity => stick_sensitivity,
    ExtraDisplay => singing.extra_display,
    LinePraise => singing.line_praise,
    Effects => singing.effects,
    TimeDisplay => singing.time_remaining,
    OldTitles => singing.old_titles,
    SkipIntro => singing.intro_s,
    SkipBreaks => singing.break_s,
    SkipOutro => singing.outro_s,
    LyricEffect => singing.lyric_effect,
    GoldenSyllables => singing.golden_syllables,
    Tildes => singing.tildes,
    NoteNames => singing.note_names,
    PitchLetters => singing.pitch_letters,
    Difficulty => difficulty,
    LineBonus => singing.line_bonus,
    SingTogether => singing.sing_together,
    SongVolume => singing.song_volume,
    VocalLevel => singing.vocal_level,
    KaraokeVocals => singing.karaoke_vocals,
    Demucs => demucs,
    MatchLoudness => singing.match_loudness,
    Clicks => singing.clicks,
    EditorNotes => singing.editor_piano,
    Video => singing.video,
    VideoFit => singing.video_fit,
    FrameRate => singing.show_frame_rate,
    MicGain => singing.mic_gain_db,
    RecordVoices => singing.record_voices,
    DuelShare => duel_share,
    MusicOff => music_off_share,
    Pairings => drawn_pairs,
    AbortedDuel => aborted_counts,
    PointsBy => points_by_score,
    MedleyLead => medley_lead,
    MedleyPause => medley_pause,
    MedleyTagged => medley_tagged,
    HardwareDecoding => hardware_decoding,
    OutputFolder => output_folder,
    SessionLog => session_log,
}

impl Row {
    pub const ALL: [Self; 90] = [
        Self::Language,
        Self::Theme,
        Self::Canti,
        Self::MeetCanti,
        Self::AskToLeave,
        Self::Fullscreen,
        Self::ResetAll,
        Self::GroupBy,
        Self::SongSort,
        Self::Shuffle,
        Self::SearchLyrics,
        Self::BestList,
        Self::SongDifficulty,
        Self::SongCounter,
        Self::PreviewVolume,
        Self::PreviewFade,
        Self::PreviewVideo,
        Self::SongFolders,
        Self::ReadSongs,
        Self::EveryVersion,
        Self::SkippedSongs,
        Self::UltraStar,
        Self::SingScreen,
        Self::StageView,
        Self::Streaks,
        Self::ExtraDisplay,
        Self::LinePraise,
        Self::Effects,
        Self::TimeDisplay,
        Self::OldTitles,
        Self::TopList,
        Self::SkipIntro,
        Self::SkipBreaks,
        Self::SkipOutro,
        Self::NoteSheets,
        Self::NoteSize,
        Self::PitchLetters,
        Self::LyricsSize,
        Self::LyricEffect,
        Self::GoldenSyllables,
        Self::Tildes,
        Self::NoteNames,
        Self::Difficulty,
        Self::LineBonus,
        Self::SingTogether,
        Self::Sounds,
        Self::Applause,
        Self::CollageVolume,
        Self::SongVolume,
        Self::VocalLevel,
        Self::KaraokeVocals,
        Self::Demucs,
        Self::MatchLoudness,
        Self::Clicks,
        Self::EditorNotes,
        Self::Motion,
        Self::Background,
        Self::CollageCount,
        Self::CollageTenure,
        Self::PictureOffset,
        Self::Video,
        Self::VideoFit,
        Self::FrameRate,
        Self::Microphones,
        Self::MicGate,
        Self::MicGain,
        Self::RecordVoices,
        Self::Camera,
        Self::CameraSize,
        Self::CameraMirror,
        Self::CameraAuto,
        Self::Gamepad,
        Self::PadSigns,
        Self::PadSwapped,
        Self::StickSensitivity,
        Self::ChallengeModes,
        Self::PartyModes,
        Self::DuelShare,
        Self::MusicOff,
        Self::ChallengeJokers,
        Self::Handicap,
        Self::Pairings,
        Self::AbortedDuel,
        Self::PointsBy,
        Self::MedleyLead,
        Self::MedleyPause,
        Self::MedleyTagged,
        Self::HardwareDecoding,
        Self::OutputFolder,
        Self::SessionLog,
    ];

    pub fn category(self) -> Category {
        match self {
            Self::Language
            | Self::Theme
            | Self::Canti
            | Self::MeetCanti
            | Self::AskToLeave
            | Self::Fullscreen
            | Self::ResetAll => Category::General,
            Self::GroupBy
            | Self::SongSort
            | Self::Shuffle
            | Self::SearchLyrics
            | Self::BestList
            | Self::SongCounter
            | Self::SongDifficulty
            | Self::PreviewVolume
            | Self::PreviewFade
            | Self::PreviewVideo
            | Self::SongFolders
            | Self::ReadSongs
            | Self::EveryVersion
            | Self::SkippedSongs
            | Self::UltraStar => Category::Songs,
            Self::SingScreen
            | Self::StageView
            | Self::Streaks
            | Self::ExtraDisplay
            | Self::LinePraise
            | Self::Effects
            | Self::TimeDisplay
            | Self::OldTitles
            | Self::TopList
            | Self::SkipIntro
            | Self::SkipBreaks
            | Self::SkipOutro => Category::Singing,
            Self::NoteSheets
            | Self::NoteSize
            | Self::LyricsSize
            | Self::LyricEffect
            | Self::GoldenSyllables
            | Self::Tildes
            | Self::NoteNames
            | Self::PitchLetters => Category::Text,
            Self::Difficulty | Self::LineBonus | Self::SingTogether => Category::Scoring,
            Self::Sounds
            | Self::Applause
            | Self::CollageVolume
            | Self::SongVolume
            | Self::Demucs
            | Self::VocalLevel
            | Self::KaraokeVocals
            | Self::MatchLoudness
            | Self::Clicks
            | Self::EditorNotes => Category::Sound,
            Self::Motion
            | Self::Background
            | Self::CollageCount
            | Self::CollageTenure
            | Self::PictureOffset
            | Self::Video
            | Self::VideoFit
            | Self::FrameRate => Category::Picture,
            Self::Microphones | Self::MicGate | Self::MicGain | Self::RecordVoices => {
                Category::Microphones
            }
            Self::Camera | Self::CameraSize | Self::CameraMirror | Self::CameraAuto => {
                Category::Camera
            }
            Self::Gamepad | Self::PadSigns | Self::PadSwapped | Self::StickSensitivity => {
                Category::Gamepad
            }
            Self::ChallengeModes
            | Self::PartyModes
            | Self::DuelShare
            | Self::MusicOff
            | Self::ChallengeJokers
            | Self::Handicap
            | Self::Pairings
            | Self::AbortedDuel
            | Self::PointsBy
            | Self::MedleyLead
            | Self::MedleyPause
            | Self::MedleyTagged => Category::Party,
            Self::HardwareDecoding | Self::OutputFolder | Self::SessionLog => Category::Advanced,
        }
    }

    pub fn label(self) -> &'static str {
        tr(match self {
            Self::Language => "Language",
            Self::Canti => "Canti",
            Self::MeetCanti => "Meet Canti",
            Self::AskToLeave => "Ask before leaving",
            Self::Fullscreen => "Start in full screen",
            Self::ResetAll => "Reset all settings",
            Self::GroupBy => "Group songs by",
            Self::SongSort => "Order of the songs",
            Self::Shuffle => "Shuffle",
            Self::SearchLyrics => "Search the lyrics, too",
            Self::BestList => "Best results of a song",
            Self::SongCounter => "Song counter",
            Self::SongDifficulty => "Show difficulty",
            Self::PreviewVolume => "Preview volume",
            Self::PreviewFade => "Preview fade-in",
            Self::PreviewVideo => "Preview video",
            Self::SongFolders => "Song folders",
            Self::ReadSongs => "Read the songs again",
            Self::EveryVersion => "All versions of a song",
            Self::SkippedSongs => "Skipped songs",
            Self::UltraStar => "Results from UltraStar",
            Self::SingScreen => "Singing screen",
            Self::StageView => "View",
            Self::Streaks => "Streak",
            Self::NoteSheets => "Note sheets",
            Self::NoteSize => "Note size",
            Self::TopList => "Top 8 after the song",
            Self::LyricsSize => "Lyrics size",
            Self::Sounds => "Sound effects",
            Self::Applause => "Applause",
            Self::CollageVolume => "Collage volume",
            Self::Theme => "Theme",
            Self::Motion => "Motion",
            Self::Background => "Background",
            Self::CollageCount => "Collage count",
            Self::CollageTenure => "Collage song length",
            Self::PictureOffset => "Picture offset",
            Self::Microphones => "Assign and test microphones",
            Self::MicGate => "Noise gate",
            Self::Camera => "Camera",
            Self::CameraSize => "Resolution",
            Self::CameraMirror => "Mirror the picture",
            Self::CameraAuto => "Show without a video",
            Self::Gamepad => "Use gamepads",
            Self::PadSigns => "Button symbols",
            Self::PadSwapped => "Swap confirm and back",
            Self::StickSensitivity => "Stick sensitivity",
            Self::ExtraDisplay => "Extra display",
            Self::LinePraise => "Praise for lines",
            Self::Effects => "Effects",
            Self::TimeDisplay => "Time",
            Self::OldTitles => "Titles for scores",
            Self::SkipIntro => "Skip the intro",
            Self::SkipBreaks => "Skip long breaks",
            Self::SkipOutro => "Skip the ending",
            Self::LyricEffect => "Lyric effect",
            Self::GoldenSyllables => "Golden syllables",
            Self::Tildes => "Show tildes in the lyrics",
            Self::NoteNames => "Note names instead of words",
            Self::PitchLetters => "Note letters on the note sheet",
            Self::Difficulty => "Difficulty",
            Self::LineBonus => "Line bonus",
            Self::SingTogether => "Sing together",
            Self::SongVolume => "Song volume",
            Self::Demucs => "Vocal separation",
            Self::VocalLevel => "Original vocals",
            Self::KaraokeVocals => "Original vocals in Karaoke",
            Self::MatchLoudness => "Same loudness for all songs",
            Self::Clicks => "Clicks",
            Self::EditorNotes => "Notes in the editor",
            Self::Video => "Video",
            Self::VideoFit => "Picture format",
            Self::FrameRate => "Show frame rate",
            Self::MicGain => "Microphone gain",
            Self::RecordVoices => "Record the voices",
            Self::ChallengeModes => "Modes of a Challenge",
            Self::PartyModes => "Modes for Teams",
            Self::DuelShare => "Share of normal duels",
            Self::MusicOff => "Music Off: chance per line",
            Self::ChallengeJokers => "Jokers per round",
            Self::Handicap => "Handicap",
            Self::Pairings => "Pairings",
            Self::AbortedDuel => "Round left early",
            Self::PointsBy => "Who wins a round",
            Self::MedleyLead => "Time to the first note",
            Self::MedleyPause => "Pause after each song",
            Self::HardwareDecoding => "Hardware video decoding",
            Self::OutputFolder => "Folder for pictures and logs",
            Self::SessionLog => "Session log",
            Self::MedleyTagged => "Only songs with medley tags",
        })
    }

    /// One or two sentences about what the setting does.
    pub fn help(self) -> std::borrow::Cow<'static, str> {
        tr(match self {
            Self::Language => "Language of all texts in the game.",
            Self::Canti => "Where the dragon Canti appears.",
            Self::MeetCanti => "Look at Canti from all sides and try his moves.",
            Self::AskToLeave => "Ask again before a song is left or the game is quit. Contests always ask.",
            Self::Fullscreen => "The game opens in full screen the next time it starts.",
            Self::ResetAll => "Everything on these pages goes back to how it was at first. Language, players, microphones, song folders and favorites stay.",
            Self::GroupBy => "What the groups in the song selection stand for. A song with two genres is in both groups.",
            Self::SongSort => "Order of the songs inside a group.",
            Self::Shuffle => "Without a key press, the song selection goes on to a random song after this time or when the song has ended.",
            Self::SearchLyrics => "Typed text also finds songs by their lyrics. Title, artist, year, genre and language always count.",
            Self::BestList => "What stands beside a song: its record and your best, or the three or five best singers. Duets show the record of each part.",
            Self::SongDifficulty => "Show beside a song how hard it is, with one to five dots.",
            Self::SongCounter => "Show the place of the selected song and the number of songs in the group.",
            Self::PreviewVolume => "Volume of the song that plays in the song selection.",
            Self::PreviewFade => "How long the preview takes to reach its volume.",
            Self::PreviewVideo => "Show the video of the selected song behind the song selection.",
            Self::SongFolders => "Use songs from more than one folder, for example from another disk.",
            Self::ReadSongs if crate::pad::active() => "Take over new, changed and deleted songs without a restart of the game.",
            Self::ReadSongs => return crate::i18n::message(
                "Take over new, changed and deleted songs without a restart of the game. In the song selection, {key} does the same.",
                &[("key", crate::pad::key_name("Ctrl+R"))],
            ).into(),
            Self::EveryVersion => "If a folder has several charts of one song, list all of them. Otherwise one solo chart and one duet stand for the folder.",
            Self::SkippedSongs => "Which files in your song folders are not in the list, and why.",
            Self::UltraStar => "Take over the results of the file Ultrastar.db, or write all results into such a file.",
            Self::SingScreen => "Retro shows one line at a time, as in the CMD version of UltraStar Deluxe.",
            Self::StageView => "What is shown while you sing. The key V changes it during a song.",
            Self::Streaks => "Show how many notes in a row were hit, beside the notes and on the score cards.",
            Self::NoteSheets => "All singers share one sheet with notes, or everyone gets an own sheet.",
            Self::NoteSize => "Height of the notes and of the voices. It does not change what counts as a hit.",
            Self::TopList => "Show the best results of the song after the points. They can be opened with ↓ at any time.",
            Self::LyricsSize => "Larger lyrics can be read from farther away.",
            Self::Sounds => "Volume of the short sounds in menus, countdown and results.",
            Self::Applause => "Volume of the applause after every song of a medley. At 100% it is as loud as a song.",
            Self::CollageVolume => "Volume of the song that plays in the video collage behind the menus.",
            Self::Theme => "Colors, background and costume of the game.",
            Self::Motion => "How much moves on the screen. Reduced leaves out everything that is not needed.",
            Self::Background => "What moves behind the menus: an animation, or videos from your library.",
            Self::CollageCount => "Number of videos in the collage.",
            Self::CollageTenure => "How long one song of the collage stays in front.",
            Self::PictureOffset => "For televisions that show the picture later than they play the sound. The test is under Assign and test microphones.",
            Self::Microphones => "Choose who sings into which microphone, and see whether it is heard.",
            Self::MicGate => "Quieter sounds than this do not count as singing.",
            Self::Camera => "The camera that shows the singers behind the notes. The key W switches it on and off during a song. Nothing is recorded.",
            Self::CameraSize => "Size of the camera picture. The camera uses the nearest size that it has.",
            Self::CameraMirror => "Show the picture as in a mirror, with left and right swapped.",
            Self::CameraAuto => "Switch the camera on by itself in songs that have no video.",
            Self::Gamepad => "Play with a controller of an Xbox, a PlayStation or another maker.",
            Self::PadSigns => "Which symbols the hints show. Automatic takes those of the controller that was used last.",
            Self::PadSwapped => "The right button confirms and the lower one goes back, as on some consoles.",
            Self::StickSensitivity => "The higher the number, the less the stick has to be pushed.",
            Self::ExtraDisplay => "What a score card shows beside the points: a bar for the last lines, the sound of the microphone, or the points that are still possible.",
            Self::LinePraise => "Which lines get a word when they are over: the good ones, all of them, or none.",
            Self::Effects => "Sparks, rings and flying points while you sing.",
            Self::TimeDisplay => "What stands at the right end of the time bar: the length of the song, or the time that is left.",
            Self::OldTitles => "The results give every score a title, from Anti-talent to Ultrastar.",
            Self::SkipIntro => "The song begins this many seconds before the first note.",
            Self::SkipBreaks => "In a long break, the song jumps to this many seconds before the next note.",
            Self::SkipOutro => "The song fades out this many seconds after the last note, and the results follow.",
            Self::LyricEffect => "How a syllable shows that it is being sung: the color slides, it changes at once, the syllable zooms, or a ball jumps along.",
            Self::Tildes => "A tilde (~) stands behind a syllable for every further note on which its vowel is held.",
            Self::GoldenSyllables => "Mark the syllables whose notes count twice.",
            Self::PitchLetters => "C, C#, D and so on stand at the left edge of the note sheet, each at the height of its notes.",
            Self::NoteNames => "Sing do re mi: the lyrics name the notes. European ends with si, American with ti, Japanese with shi.",
            Self::Difficulty => "The level for everybody without a level of their own. The key D changes it during a song.",
            Self::LineBonus => "1000 of the 10,000 points are for well sung lines. Without them the notes alone count, and no score becomes a record.",
            Self::SingTogether => "All singers share the average of their points. No score becomes a record, and a challenge ignores it.",
            Self::Demucs => "Download HTDemucs, benchmark and listen to a sample.",
            Self::VocalLevel => "Adjust vocals with a backing track or the stereo filter.",
            Self::KaraokeVocals => "For Karaoke only. At 0% the original voice is left out as far as the song allows it.",
            Self::SongVolume => "Volume of the song while you sing. Page Up and Page Down change it during a song.",
            Self::MatchLoudness => "Bring quiet and loud recordings to a similar volume. It applies to the next song that is loaded.",
            Self::Clicks => "Clicks help with the rhythm. They come from the loudspeakers only; with loud ones the microphone may hear them.",
            Self::EditorNotes => "How notes sound in the song editor. A piano dies away, the even tone stays until the end of the note.",
            Self::Video => "Where videos play: full size, half size in the middle, only in the song selection, or not at all.",
            Self::VideoFit => "How a video of another shape fills the picture. The key A changes it for one song, and the game remembers that.",
            Self::FrameRate => "Show in the corner how many pictures per second are drawn.",
            Self::MicGain => "Make all microphones louder for the game. Too much of it lets it hear the room.",
            Self::RecordVoices => "Keep what everybody sings as a file, in the folder Dracanto of your music. The screen says so while it runs.",
            Self::ChallengeModes => "Which of the 39 modes can be drawn in a Challenge. Without any, all rounds are normal duels.",
            Self::PartyModes => "Which of the 39 modes can be drawn in Teams. Without any, all rounds are normal duels.",
            Self::DuelShare => "How many of the rounds with modes are normal duels in spite of it.",
            Self::MusicOff => "How likely the song is silent for a line in both modes with this name. The first line and the one after a silent line always sound.",
            Self::ChallengeJokers => "How often another song can be drawn in one round of a Challenge.",
            Self::Handicap => "A higher average over the last 10 songs reduces your score. Everyone needs at least 4 results.",
            Self::Pairings => "The fixed plan lets everybody sing against everybody. Drawn pairings are a surprise.",
            Self::AbortedDuel => "Sing a round again that was left before its end, or count the points up to then.",
            Self::PointsBy => "The rule of the mode decides who wins, or always the higher score.",
            Self::MedleyLead => "How many seconds a medley plays before the first note of every song.",
            Self::MedleyPause => "How long the points stay after every song of a medley, so that everybody sees who has won.",
            Self::HardwareDecoding => "The graphics chip decodes videos. Switch it off if videos flicker or stay black. It counts from the next video on.",
            Self::OutputFolder => "For screenshots (F12), recordings and the session log. To choose another folder, drop it on this window.",
            Self::SessionLog => "Write the songs, singers and points of this evening to a text file.",
            Self::MedleyTagged => "Use only songs whose file names the excerpt. Otherwise the game also finds excerpts by itself.",
        }).into()
    }

    /// Current value; empty for a row that opens something.
    pub fn value(self, settings: &Settings) -> String {
        let singing = &settings.singing;
        let text = match self {
            row if row.opens() => return String::new(),
            Self::DuelShare => return format!("{}%", settings.duel_share),
            Self::MusicOff => return format!("{}%", settings.music_off_share),
            Self::ChallengeJokers => return jokers(settings).to_string(),
            Self::Language => return settings.language.native_name().into(),
            Self::Sounds => return volume(settings.sound_volume),
            Self::Applause => return volume(settings.applause_volume),
            Self::CollageVolume => return volume(settings.collage_volume),
            Self::Theme => return title_case(&settings.theme),
            Self::CollageCount => return settings.collage_count.to_string(),
            Self::CollageTenure => return format!("{} s", settings.collage_tenure),
            Self::PictureOffset => return format!("{:+} ms", settings.picture_offset_ms),
            Self::MicGate => return format!("{} dB", settings.mic_gate_db),
            Self::MicGain => return format!("{:+} dB", singing.mic_gain_db),
            Self::SongVolume => return volume(singing.song_volume),
            Self::VocalLevel => return volume(singing.vocal_level),
            Self::KaraokeVocals => return volume(singing.karaoke_vocals),
            Self::Difficulty => return title_case(tr(&settings.difficulty)),
            Self::MedleyLead => return format!("{} s", settings.medley_lead),
            Self::MedleyPause if settings.medley_pause == 0 => "Off",
            Self::MedleyPause => return format!("{} s", settings.medley_pause),
            // The name of a device is never translated.
            Self::Camera if !settings.camera.is_empty() => return settings.camera.clone(),
            Self::Camera => "First camera",
            Self::CameraSize => {
                let (w, h) = settings.camera_size.pixels();
                return format!("{w} × {h}");
            }
            Self::StickSensitivity => return settings.stick_sensitivity.to_string(),
            Self::PadSigns => match settings.pad_signs {
                PadSigns::Automatic => "Automatic",
                // Names stay as they are.
                PadSigns::Xbox => return "Xbox".into(),
                PadSigns::PlayStation => return "PlayStation".into(),
            },
            Self::OutputFolder => match settings.output_folder.as_str() {
                // The portable game has a folder of its own for them.
                PICTURES if rsing_platform::portable::home().is_some() => {
                    return display_path(&rsing_platform::folders::output_dir(PICTURES))
                }
                PICTURES => "Pictures",
                DESKTOP => "Desktop",
                DOCUMENTS => "Documents",
                path => return display_path(path.as_ref()),
            },
            Self::PreviewVolume => return volume(settings.preview_volume),
            Self::PreviewFade => {
                return match settings.preview_fade_ms {
                    0 => tr("Off").into(),
                    ms => format!("{} s", ms as f64 / 1000.0),
                }
            }
            Self::Shuffle => match settings.shuffle {
                ShuffleTime::Off => "Off",
                ShuffleTime::Seconds(seconds) => return format!("{seconds} s"),
                ShuffleTime::SongEnd => "At the end of the song",
            },
            Self::BestList => match settings.best_list {
                BestList::Record => "Record and own best",
                BestList::Off => "Off",
                BestList::Top3 => "Top 3",
                BestList::Top5 => "Top 5",
            },
            Self::SearchLyrics => on_off(settings.search_lyrics),
            Self::SongCounter => on_off(settings.song_counter),
            Self::SongDifficulty => on_off(settings.song_difficulty),
            Self::PreviewVideo => on_off(settings.preview_video),
            Self::EveryVersion => on_off(settings.every_version),
            Self::MedleyTagged => on_off(settings.medley_tagged),
            Self::GroupBy => group_name(settings.group_by),
            Self::SongSort => sort_name(settings.song_sort),
            Self::Canti => match settings.canti {
                CantiPlace::Everywhere => "Everywhere",
                CantiPlace::NotSinging => "Not while singing",
                CantiPlace::Nowhere => "Off",
            },
            Self::SingScreen => match singing.screen {
                SingScreen::Normal => "Normal",
                SingScreen::Retro => "Retro",
            },
            Self::StageView => stage_view_name(settings.stage_view),
            Self::Motion => match settings.motion_mode {
                MotionMode::Reduced => "Reduced",
                MotionMode::Normal => "Normal",
                MotionMode::Vivid => "Vivid",
            },
            Self::NoteSheets => match settings.sheet_mode {
                SheetMode::Shared => "Shared",
                SheetMode::Own => "One per singer",
            },
            Self::NoteSize => match settings.note_size {
                NoteSize::Small => "Small",
                NoteSize::Normal => "Normal",
                NoteSize::Large => "Large",
            },
            Self::LyricsSize if settings.lyrics_large => "Large",
            Self::LyricsSize => "Normal",
            Self::Background if settings.background_mode == "collage" => "Video collage",
            Self::Background => "Animation",
            Self::AskToLeave => on_off(settings.ask_to_leave),
            Self::Fullscreen => on_off(fullscreen(settings)),
            Self::Gamepad => on_off(settings.gamepad),
            Self::PadSwapped => on_off(settings.pad_swapped),
            Self::Streaks => on_off(settings.show_streaks),
            Self::CameraMirror => on_off(settings.camera_mirror),
            Self::CameraAuto => on_off(settings.camera_auto),
            Self::ExtraDisplay => match singing.extra_display {
                ExtraDisplay::Off => "Off",
                ExtraDisplay::Rating => "Rating bar",
                ExtraDisplay::Microphone => "Microphone",
                ExtraDisplay::Reachable => "Possible points",
            },
            Self::LinePraise => match singing.line_praise {
                LinePraise::Good => "Good lines",
                LinePraise::All => "All lines",
                LinePraise::Off => "Off",
            },
            Self::Effects => on_off(singing.effects),
            Self::TimeDisplay if singing.time_remaining => "Time left",
            Self::TimeDisplay => "Length",
            Self::OldTitles => on_off(singing.old_titles),
            Self::SkipIntro => return trimmed(singing.intro_s),
            Self::SkipBreaks => return trimmed(singing.break_s),
            Self::SkipOutro => return trimmed(singing.outro_s),
            Self::LyricEffect => match singing.lyric_effect {
                LyricEffect::Slide => "Slide",
                LyricEffect::Simple => "Simple",
                LyricEffect::Zoom => "Zoom",
                LyricEffect::Ball => "Ball",
            },
            Self::GoldenSyllables => on_off(singing.golden_syllables),
            Self::Tildes => on_off(singing.tildes),
            Self::PitchLetters => on_off(singing.pitch_letters),
            Self::NoteNames => match singing.note_names {
                NoteNames::Off => "Off",
                NoteNames::European => "European",
                NoteNames::American => "American",
                NoteNames::Japanese => "Japanese",
            },
            Self::LineBonus => on_off(singing.line_bonus),
            Self::SingTogether => on_off(singing.sing_together),
            Self::MatchLoudness => on_off(singing.match_loudness),
            Self::Clicks => match singing.clicks {
                Clicks::Off => "Off",
                Clicks::Notes => "Start of notes",
                Clicks::Beat => "Beat",
                Clicks::Both => "Notes and beat",
            },
            Self::EditorNotes if singing.editor_piano => "Piano",
            Self::EditorNotes => "Even tone",
            Self::Video => match singing.video {
                VideoShow::Full => "Full size",
                VideoShow::Half => "Half size",
                VideoShow::Preview => "Song selection only",
                VideoShow::Off => "Off",
            },
            Self::VideoFit => fit_name(singing.video_fit),
            Self::FrameRate => on_off(singing.show_frame_rate),
            Self::RecordVoices => on_off(singing.record_voices),
            Self::TopList => on_off(settings.top_list),
            Self::HardwareDecoding => on_off(settings.hardware_decoding),
            Self::SessionLog => on_off(settings.session_log),
            Self::Handicap => on_off(handicap(settings)),
            Self::Pairings if settings.drawn_pairs => "Drawn",
            Self::Pairings => "Fixed plan",
            Self::AbortedDuel if settings.aborted_counts => "Counts",
            Self::AbortedDuel => "Sing again",
            Self::PointsBy if settings.points_by_score => "Higher score",
            Self::PointsBy => "Rule of the mode",
            // They open something and have returned above.
            Self::MeetCanti
            | Self::ResetAll
            | Self::Microphones
            | Self::ChallengeModes
            | Self::PartyModes
            | Self::SongFolders
            | Self::ReadSongs
            | Self::SkippedSongs
            | Self::Demucs
            | Self::UltraStar => "",
        };
        tr(text).into()
    }

    /// A row that opens something instead of having a value.
    pub fn opens(self) -> bool {
        matches!(
            self,
            Self::MeetCanti
                | Self::ResetAll
                | Self::Microphones
                | Self::ChallengeModes
                | Self::PartyModes
                | Self::SongFolders
                | Self::ReadSongs
                | Self::SkippedSongs
                | Self::Demucs
                | Self::UltraStar
        )
    }

    /// The value is a number, so an arrow that is held goes on. A choice of two
    /// would only flicker.
    pub fn counts(self) -> bool {
        matches!(
            self,
            Self::Sounds
                | Self::Applause
                | Self::CollageVolume
                | Self::CollageCount
                | Self::CollageTenure
                | Self::PictureOffset
                | Self::MicGate
                | Self::MedleyLead
                | Self::MedleyPause
                | Self::PreviewVolume
                | Self::PreviewFade
                | Self::SongVolume
                | Self::VocalLevel
                | Self::KaraokeVocals
                | Self::MicGain
                | Self::StickSensitivity
                | Self::DuelShare
                | Self::MusicOff
                | Self::ChallengeJokers
                | Self::SkipIntro
                | Self::SkipBreaks
                | Self::SkipOutro
        )
    }

    /// The next or previous value. `themes` are the names of all themes.
    pub fn change(self, settings: &mut Settings, delta: i32, themes: &[&str]) {
        let step = i64::from(delta);
        let louder = |value: &mut i64| *value = (*value + step * VOLUME_STEP).clamp(0, 100);
        let singing = &mut settings.singing;
        match self {
            Self::MeetCanti
            | Self::ResetAll
            | Self::Microphones
            | Self::ChallengeModes
            | Self::PartyModes
            | Self::SongFolders
            | Self::ReadSongs
            | Self::SkippedSongs
            | Self::Demucs
            | Self::UltraStar => {}
            Self::Shuffle => settings.shuffle = settings.shuffle.step(delta),
            Self::SearchLyrics => settings.search_lyrics ^= true,
            Self::BestList => settings.best_list = settings.best_list.cycle(delta),
            Self::SongCounter => settings.song_counter ^= true,
            Self::SongDifficulty => settings.song_difficulty ^= true,
            Self::PreviewVolume => louder(&mut settings.preview_volume),
            Self::PreviewFade => {
                let fade = settings.preview_fade_ms + step * PREVIEW_FADE_STEP_MS;
                settings.preview_fade_ms = fade.clamp(0, PREVIEW_FADE_MAX_MS);
            }
            Self::PreviewVideo => settings.preview_video ^= true,
            Self::EveryVersion => settings.every_version ^= true,
            Self::MedleyTagged => settings.medley_tagged ^= true,
            Self::Language => settings.language = settings.language.cycle(delta),
            // Saying goodbye has a question of its own; here he comes back.
            Self::Canti => settings.canti = CantiPlace::Everywhere,
            Self::AskToLeave => settings.ask_to_leave ^= true,
            Self::Fullscreen => settings.fullscreen = Some(!fullscreen(settings)),
            Self::Gamepad => settings.gamepad ^= true,
            Self::PadSigns => settings.pad_signs = settings.pad_signs.cycle(delta),
            Self::PadSwapped => settings.pad_swapped ^= true,
            Self::StickSensitivity => {
                settings.stick_sensitivity = (settings.stick_sensitivity + step)
                    .clamp(STICK_SENSITIVITY_MIN, STICK_SENSITIVITY_MAX);
            }
            Self::GroupBy => settings.group_by = settings.group_by.cycle(delta),
            Self::SongSort => settings.song_sort = settings.song_sort.cycle(delta),
            Self::SingScreen => singing.screen = singing.screen.step(delta.into()),
            Self::StageView => settings.stage_view = settings.stage_view.cycle(delta),
            Self::Streaks => settings.show_streaks ^= true,
            Self::NoteSheets => settings.sheet_mode = settings.sheet_mode.cycle(delta),
            Self::NoteSize => settings.note_size = settings.note_size.cycle(delta),
            Self::TopList => settings.top_list ^= true,
            Self::HardwareDecoding => settings.hardware_decoding ^= true,
            Self::SessionLog => settings.session_log ^= true,
            Self::OutputFolder => {
                let choices = [PICTURES, DESKTOP, DOCUMENTS];
                let at = choices.iter().position(|c| *c == settings.output_folder);
                // From a folder of one's own the way leads back to the first.
                let next = at.map_or(0, |at| (at as i64 + step).rem_euclid(3));
                settings.output_folder = choices[next as usize].into();
            }
            Self::LyricsSize => settings.lyrics_large ^= true,
            Self::Sounds => louder(&mut settings.sound_volume),
            Self::Applause => louder(&mut settings.applause_volume),
            Self::CollageVolume => louder(&mut settings.collage_volume),
            Self::Theme => {
                let at = themes.iter().position(|name| *name == settings.theme);
                let count = themes.len().max(1) as i64;
                let next = at.map_or(0, |at| (at as i64 + step).rem_euclid(count));
                if let Some(name) = themes.get(next as usize) {
                    settings.theme = (*name).into();
                }
            }
            Self::Motion => settings.motion_mode = settings.motion_mode.cycle(delta),
            Self::Background => {
                let collage = settings.background_mode == "collage";
                settings.background_mode = if collage { "animation" } else { "collage" }.into();
            }
            Self::CollageCount => {
                turn(&mut settings.collage_count, step, 1, COLLAGE_COUNT_MAX);
            }
            Self::CollageTenure => {
                let step = step * COLLAGE_TENURE_STEP;
                let value = &mut settings.collage_tenure;
                turn(value, step, COLLAGE_TENURE_MIN, COLLAGE_TENURE_MAX);
            }
            Self::PictureOffset => {
                let offset = settings.picture_offset_ms + step * PICTURE_OFFSET_STEP_MS;
                settings.picture_offset_ms =
                    offset.clamp(PICTURE_OFFSET_MIN_MS, PICTURE_OFFSET_MAX_MS);
            }
            Self::MicGate => {
                let gate = settings.mic_gate_db + step * MIC_GATE_STEP_DB;
                settings.mic_gate_db = gate.clamp(MIC_GATE_MIN_DB, MIC_GATE_MAX_DB);
            }
            Self::Camera => {
                let names = rsing_platform::camera::names();
                settings.camera = next_camera(&settings.camera, &names, delta);
            }
            Self::CameraSize => settings.camera_size = settings.camera_size.cycle(delta),
            Self::CameraMirror => settings.camera_mirror ^= true,
            Self::CameraAuto => settings.camera_auto ^= true,
            Self::DuelShare => turn(&mut settings.duel_share, step * DUEL_SHARE_STEP, 0, 100),
            Self::MusicOff => turn(
                &mut settings.music_off_share,
                step * MUSIC_OFF_STEP,
                MUSIC_OFF_STEP,
                100,
            ),
            Self::ChallengeJokers => {
                let mut value = jokers(settings);
                turn(&mut value, step, 0, CHALLENGE_JOKERS_MAX);
                set_jokers(settings, value);
            }
            Self::Handicap => set_handicap(settings, !handicap(settings)),
            Self::Pairings => settings.drawn_pairs ^= true,
            Self::AbortedDuel => settings.aborted_counts ^= true,
            Self::PointsBy => settings.points_by_score ^= true,
            Self::MedleyLead => {
                let value = &mut settings.medley_lead;
                turn(value, step, MEDLEY_LEAD_MIN, MEDLEY_LEAD_MAX);
            }
            Self::MedleyPause => turn(&mut settings.medley_pause, step, 0, MEDLEY_PAUSE_MAX),
            Self::ExtraDisplay => singing.extra_display = singing.extra_display.step(step),
            Self::LinePraise => singing.line_praise = singing.line_praise.step(step),
            Self::Effects => singing.effects ^= true,
            Self::TimeDisplay => singing.time_remaining ^= true,
            Self::OldTitles => singing.old_titles ^= true,
            Self::SkipIntro => trim(&mut singing.intro_s, step),
            Self::SkipBreaks => trim(&mut singing.break_s, step),
            Self::SkipOutro => trim(&mut singing.outro_s, step),
            Self::LyricEffect => singing.lyric_effect = singing.lyric_effect.step(step),
            Self::GoldenSyllables => singing.golden_syllables ^= true,
            Self::Tildes => singing.tildes ^= true,
            Self::PitchLetters => singing.pitch_letters ^= true,
            Self::NoteNames => singing.note_names = singing.note_names.step(step),
            Self::Difficulty => {
                use rsing_scoring::Difficulty;
                let level = Difficulty::parse(&settings.difficulty).unwrap_or(Difficulty::Easy);
                // Three levels: twice forward is one back.
                let steps = step.rem_euclid(3);
                let level = (0..steps).fold(level, |level, _| level.cycle());
                settings.difficulty = level.as_str().into();
            }
            Self::LineBonus => singing.line_bonus ^= true,
            Self::SingTogether => singing.sing_together ^= true,
            Self::VocalLevel => {
                singing.vocal_level = (singing.vocal_level + step * SONG_VOLUME_STEP).clamp(0, 100);
            }
            Self::KaraokeVocals => {
                let level = singing.karaoke_vocals + step * SONG_VOLUME_STEP;
                singing.karaoke_vocals = level.clamp(0, 100);
            }
            Self::SongVolume => {
                let volume = singing.song_volume + step * SONG_VOLUME_STEP;
                singing.song_volume = volume.clamp(0, 100);
            }
            Self::MatchLoudness => singing.match_loudness ^= true,
            Self::Clicks => singing.clicks = singing.clicks.step(step),
            Self::EditorNotes => singing.editor_piano ^= true,
            Self::Video => singing.video = singing.video.step(step),
            Self::VideoFit => singing.video_fit = singing.video_fit.step(step),
            Self::FrameRate => singing.show_frame_rate ^= true,
            Self::MicGain => {
                let gain = singing.mic_gain_db + step * MIC_GAIN_STEP_DB;
                singing.mic_gain_db = gain.clamp(0, MIC_GAIN_MAX_DB);
            }
            Self::RecordVoices => singing.record_voices ^= true,
        }
    }

    /// The numbers that begin again after the last one.
    fn turns(self) -> bool {
        matches!(
            self,
            Self::CollageCount
                | Self::CollageTenure
                | Self::DuelShare
                | Self::MusicOff
                | Self::ChallengeJokers
                | Self::MedleyLead
                | Self::MedleyPause
                | Self::SkipIntro
                | Self::SkipBreaks
                | Self::SkipOutro
        )
    }

    /// Take the value of this row, and only this one, from other settings.
    pub fn copy(self, settings: &mut Settings, from: &Settings) {
        match self {
            // It is no setting that "Reset" takes back, so it stands alone.
            Self::Language => settings.language = from.language,
            _ => self.reset(settings, from),
        }
    }

    /// The first value of the list, where that is not the one out of the box.
    fn to_first(self, settings: &mut Settings, themes: &[&str]) {
        match self {
            Self::Language => settings.language = rsing_library::Language::ALL[0],
            Self::Motion => settings.motion_mode = MotionMode::Reduced,
            Self::NoteSize => settings.note_size = NoteSize::Small,
            Self::CameraSize => settings.camera_size = rsing_library::CameraSize::Small,
            Self::Difficulty => {
                settings.difficulty = rsing_scoring::Difficulty::Easy.as_str().into();
            }
            Self::Theme => {
                if let Some(name) = themes.first() {
                    settings.theme = (*name).into();
                }
            }
            Self::CollageCount => settings.collage_count = 1,
            Self::CollageTenure => settings.collage_tenure = COLLAGE_TENURE_MIN,
            Self::DuelShare => settings.duel_share = 0,
            Self::MusicOff => settings.music_off_share = MUSIC_OFF_STEP,
            Self::ChallengeJokers => set_jokers(settings, 0),
            Self::MedleyLead => settings.medley_lead = MEDLEY_LEAD_MIN,
            Self::MedleyPause => settings.medley_pause = 0,
            Self::SkipIntro => settings.singing.intro_s = 0,
            Self::SkipBreaks => settings.singing.break_s = 0,
            Self::SkipOutro => settings.singing.outro_s = 0,
            _ => {}
        }
    }

    /// Settings with every value that the arrows reach, in the order of a list.
    /// Only the field of this row counts in them, see [`Self::copy`]. Canti has
    /// a question of his own instead.
    pub fn choices(self, settings: &Settings, themes: &[&str]) -> Vec<Settings> {
        if self.opens() || self == Self::Canti {
            return Vec::new();
        }
        let mut now = Settings::default();
        self.copy(&mut now, settings);
        let step = |from: &Settings, delta: i32| {
            let mut next = from.clone();
            self.change(&mut next, delta, themes);
            next
        };
        if self.counts() && !self.turns() {
            // Down to the lowest number and up to the highest.
            let walk = |delta: i32| {
                std::iter::successors(Some(now.clone()), move |last| {
                    Some(step(last, delta)).filter(|next| self.value(next) != self.value(last))
                })
                .skip(1)
            };
            let mut all: Vec<_> = walk(-1).collect();
            all.reverse();
            all.push(now.clone());
            all.extend(walk(1));
            return all;
        }
        let mut first = Settings::default();
        self.to_first(&mut first, themes);
        let mut names = vec![self.value(&first)];
        let mut all = vec![first];
        loop {
            let next = step(&all[all.len() - 1], 1);
            let name = self.value(&next);
            if names.contains(&name) {
                break;
            }
            names.push(name);
            all.push(next);
        }
        // A camera that is away or a folder of one's own is on no way there.
        if !names.contains(&self.value(&now)) {
            all.insert(0, now);
        } else if names.len() == 2 && names[0] == tr("Off") {
            all.swap(0, 1);
        }
        all
    }
}

/// The next one of `names`. The empty name for the first camera stands before
/// them, and so does one that is not connected now.
fn next_camera(chosen: &str, names: &[String], delta: i32) -> String {
    let mut ring = vec![""];
    ring.extend(names.iter().map(String::as_str));
    if !ring.contains(&chosen) {
        ring.insert(0, chosen);
    }
    let at = ring.iter().position(|name| *name == chosen).unwrap_or(0);
    ring[wrapped(at, delta, ring.len())].into()
}

/// One step on a ring of values: after the last one comes the first.
fn turn(value: &mut i64, step: i64, min: i64, max: i64) {
    *value = match *value + step {
        next if next > max => min,
        next if next < min => max,
        next => next,
    };
}

/// The next length of an intro, a break or an ending. "Off" comes before the shortest one.
fn trim(value: &mut i64, step: i64) {
    let off = TRIM_MIN_S - 1;
    *value = (*value).max(off);
    turn(value, step, off, TRIM_MAX_S);
    if *value == off {
        *value = 0;
    }
}

fn trimmed(seconds: i64) -> String {
    match seconds {
        0 => tr("Off").into(),
        seconds => format!("{seconds} s"),
    }
}

/// What the player chose, or else what the platform does.
fn fullscreen(settings: &Settings) -> bool {
    let chosen = settings.fullscreen;
    chosen.unwrap_or_else(rsing_platform::display::is_jetson)
}

fn on_off(on: bool) -> &'static str {
    if on {
        "On"
    } else {
        "Off"
    }
}

/// "Off", or the volume in percent.
pub fn volume(percent: i64) -> String {
    match percent {
        0 => tr("Off").into(),
        percent => format!("{percent}%"),
    }
}

/// Shared by the settings and the view button during a song.
pub(crate) fn stage_view_name(view: StageView) -> &'static str {
    match view {
        StageView::Full => "Everything",
        StageView::Focus => "Notes and lyrics",
        StageView::Lyrics => "Lyrics only",
    }
}

/// English name of a way to fill the picture, for [`tr`].
pub fn fit_name(fit: VideoFit) -> &'static str {
    match fit {
        VideoFit::Fill => "Fill",
        VideoFit::Stretch => "Stretch",
        VideoFit::Bars => "Bars",
    }
}

/// English name of an order, for [`tr`].
pub fn sort_name(sort: SongSort) -> &'static str {
    match sort {
        SongSort::Artist => "Artist",
        SongSort::Title => "Title",
        SongSort::Year => "Year",
        SongSort::Length => "Length",
        SongSort::Best => "Best",
        SongSort::Random => "Random",
    }
}

/// English name of a kind of groups, for [`tr`].
pub fn group_name(by: GroupBy) -> &'static str {
    match by {
        GroupBy::Folder => "Folder",
        GroupBy::Genre => "Genre",
        GroupBy::Decade => "Decade",
        GroupBy::Language => "Language",
        GroupBy::Edition => "Edition",
        GroupBy::Letter => "Letter",
        GroupBy::Artist => "Artist",
        GroupBy::Medley => "Medley",
    }
}

/// "warm_sand" -> "Warm Sand".
pub fn title_case(name: &str) -> String {
    let words = name.split('_').map(|word| {
        let mut rest = word.chars();
        let first = rest.next().map(|c| c.to_uppercase().to_string());
        first.unwrap_or_default() + rest.as_str()
    });
    words.collect::<Vec<_>>().join(" ")
}

/// Where the page is: a category, and a row in it once somebody went there.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SettingsPage {
    pub category: usize,
    pub row: usize,
    /// The rows have the focus, not the categories.
    pub inside: bool,
    /// The values of the row, while the player chooses one.
    pub list: Option<SettingList>,
    /// The title of the song that waits behind the settings.
    pub song: Option<String>,
}

impl SettingsPage {
    pub fn category(&self) -> Category {
        Category::ALL[self.category.min(Category::ALL.len() - 1)]
    }

    /// The row at this place of the shown category.
    pub fn row_at(&self, index: usize) -> Option<Row> {
        self.category().rows().nth(index)
    }

    /// The row that has the focus.
    pub fn focused(&self) -> Option<Row> {
        self.row_at(self.row).filter(|_| self.inside)
    }

    /// Go to a row, wherever it is.
    pub fn focus(&mut self, row: Row) {
        let category = row.category();
        self.category = category as usize;
        self.row = category.rows().position(|r| r == row).unwrap_or(0);
        self.inside = true;
        self.list = None;
    }

    /// Up and down, through the values, the rows or the categories.
    pub fn move_cursor(&mut self, steps: i32) {
        if let Some(list) = &mut self.list {
            list.scroll(steps);
        } else if self.inside {
            self.row = wrapped(self.row, steps, self.category().rows().count());
        } else {
            self.show(wrapped(self.category, steps, Category::ALL.len()));
        }
    }

    /// The next category from wherever the focus is.
    pub fn change_category(&mut self, steps: i32) {
        self.show(wrapped(self.category, steps, Category::ALL.len()));
    }

    pub fn show(&mut self, category: usize) {
        if category != self.category {
            self.category = category.min(Category::ALL.len() - 1);
            self.row = 0;
            self.list = None;
        }
    }

    /// Show all values of the chosen row.
    pub fn open_list(&mut self, settings: &Settings, themes: &[&str]) {
        let row = self.focused();
        self.list = row.and_then(|row| SettingList::new(row, settings, themes));
    }

    /// Back from the rows to the categories. `false` leaves the page.
    pub fn leave(&mut self) -> bool {
        std::mem::take(&mut self.inside)
    }
}

fn wrapped(at: usize, steps: i32, count: usize) -> usize {
    (at as i64 + i64::from(steps)).rem_euclid(count.max(1) as i64) as usize
}

struct Pen<'a> {
    gpu: &'a Gpu,
    text: &'a mut TextRenderer,
    list: &'a mut DrawList,
    s: f32,
}

impl Pen<'_> {
    fn label(&mut self, value: &str, x: f32, cy: f32, font: FontSpec, ink: Color, room: f32) {
        let y = cy - font.size * 0.55;
        label(self.text, self.gpu, self.list, value, x, y, font, ink, room);
    }

    fn icon(&mut self, icon: &str, cx: f32, cy: f32, size: f32, ink: Color) {
        let d = size * self.s;
        let rect = Rect::new(cx - d / 2.0, cy - d / 2.0, d, d);
        draw_icon(self.list, icon, rect, ink);
    }

    /// Return the gradient that tracks the row through its entry and focus motion.
    fn surface(&mut self, r: Rect, fill: f32) -> usize {
        let (s, radius) = (self.s, 13.0 * self.s);
        let mut surface = self.list.items.len();
        if fill < 1.0 {
            self.list
                .gradient(r.x, r.y, r.w, r.h, radius, SURFACE_SOFT, SURFACE, true);
            self.list
                .rrect_stroke(r.x, r.y, r.w, r.h, radius, s, PANEL_BORDER);
        }
        if fill > 0.0 {
            let end = ACCENT.lerp(ACCENT_HOT, 0.18).with_alpha(fill);
            let start = ACCENT.with_alpha(fill);
            self.list
                .glow_rrect(r.x, r.y, r.w, r.h, radius, ACCENT, 0.3 * fill);
            surface = self.list.items.len();
            self.list
                .gradient(r.x, r.y, r.w, r.h, radius, start, end, true);
        }
        surface
    }
}

/// Height of one line when `count` of them share the page, with the gap below.
fn line_height(count: usize, room: f32, s: f32) -> (f32, f32) {
    let pitch = room / count.max(1) as f32;
    // A long page saves at the gaps first, so that its texts keep clear of the edges.
    let gap = (pitch - 24.0 * s).clamp(4.0 * s, 8.0 * s);
    ((pitch - gap).min(50.0 * s), gap)
}

/// Room right of the page for Canti, as a share of the width.
const RIGHT: f32 = 0.84;

pub(crate) const ICON_SIZE: f32 = 26.;
const ROW_INSET: f32 = 22.;

/// Anchors in the draw list, before the dialog is composited over the settings.
#[derive(Default)]
pub struct CantiIcons {
    rows: [Option<usize>; 2],
    scale: f32,
    still: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CantiIcon {
    pub rect: Rect,
    pub yaw: f32,
    pub seconds: f32,
}

impl CantiIcons {
    /// Take the final positions after the rows have moved. Both use the same
    /// small space as the flag, with their blinks and turns slightly apart.
    pub fn frames(&self, list: &DrawList, time_ms: f64) -> [Option<CantiIcon>; 2] {
        std::array::from_fn(|i| {
            let [x, y, _, h] = list.items.get(self.rows[i]?)?.pos_size;
            let side = ICON_SIZE * self.scale;
            let cx = x + ROW_INSET * self.scale + side * 0.5;
            let floor = y + (h + side) * 0.5;
            let time = if self.still {
                0.
            } else {
                (time_ms * 0.001) as f32
            };
            let seconds = time + i as f32 * 0.95;
            Some(CantiIcon {
                rect: crate::mascot::standing(cx, floor, side / 0.7),
                yaw: -1.92 + 0.28 * (seconds * 2.2).sin(),
                seconds,
            })
        })
    }
}

/// Draw the page and publish its controls.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    page: &SettingsPage,
    settings: &Settings,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) -> CantiIcons {
    let s = viewport_scale(w, h);
    let mut icons = CantiIcons {
        scale: s,
        still: settings.motion_mode == MotionMode::Reduced,
        ..Default::default()
    };
    let left = w * 0.07;
    let mut pen = Pen { gpu, text, list, s };
    let heading = FontSpec::heading(50.0 * s);
    let small = FontSpec::body(14.0 * s);
    let (top, foot) = (148.0 * s, h - 136.0 * s);
    // Videos may be bright just where a line without a surface stands.
    let collage = settings.background_mode == "collage" && page.song.is_none();
    if collage {
        shade(pen.list, w, h, [top - 34.0 * s, foot], 50.0 * s);
    }
    let quiet = if collage { TEXT } else { TEXT_DIM };
    if let Some(song) = &page.song {
        let above = format!("{} · {song}", tr("Paused"));
        pen.label(&above, left, 43.0 * s, small, quiet, w * 0.5);
    }
    label(
        pen.text,
        gpu,
        pen.list,
        tr("Settings"),
        left,
        61.0 * s,
        heading,
        TEXT,
        w * 0.5,
    );
    let standard = Settings::default();

    // Categories, on one surface.
    let (row_h, gap) = line_height(Category::ALL.len(), foot - top, s);
    let side = Rect::new(left, top, w * 0.2, row_h);
    let edge = 10.0 * s;
    let height = foot - gap - top + 2.0 * edge;
    let board = Rect::new(side.x - edge, top - edge, side.w + 2.0 * edge, height);
    crate::starlight::panel(pen.list, board, s, ACCENT);
    for (i, category) in Category::ALL.into_iter().enumerate() {
        let start = pen.list.items.len();
        let r = Rect::new(side.x, top + i as f32 * (row_h + gap), side.w, row_h);
        let action = Action::SettingCategory(i);
        hits.push(HitRegion::new(r, action).rounded(13.0 * s));
        let shown = i == page.category;
        let focused = shown && !page.inside;
        if focused {
            crate::motion::mark_focus(action, r, 13.0 * s);
        }
        let fill = crate::motion::fill(action, focused);
        if shown || fill > 0.0 {
            pen.surface(r, fill);
        }
        if shown && fill < 1.0 {
            let bar = Rect::new(r.x + 5.0 * s, r.y + r.h * 0.25, 4.0 * s, r.h * 0.5);
            pen.list.rrect(
                bar.x,
                bar.y,
                bar.w,
                bar.h,
                2.0 * s,
                ACCENT.with_alpha(1.0 - fill),
            );
        }
        let ink = if fill > 0.75 { SCRIM } else { TEXT };
        let accent = if fill > 0.75 { SCRIM } else { ACCENT };
        pen.icon(category.icon(), r.x + 30.0 * s, r.centery(), 20.0, accent);
        let font = FontSpec::body(18.0 * s);
        let x = r.x + 52.0 * s;
        pen.label(
            category.label(),
            x,
            r.centery(),
            font,
            ink,
            r.right() - x - 10.0 * s,
        );
        crate::motion::mark_group(start, pen.list.items.len(), 0, r, action);
    }

    // Rows of the category.
    let x = side.right() + 26.0 * s;
    let row_w = w * RIGHT - x;
    let rows: Vec<Row> = page.category().rows().collect();
    let (row_h, gap) = line_height(rows.len(), foot - top, s);
    let size = (row_h * 0.78).min(20.0 * s);
    let mut any_changed = false;
    let mut open_row = None;
    for (i, &row) in rows.iter().enumerate() {
        let start = pen.list.items.len();
        let r = Rect::new(x, top + i as f32 * (row_h + gap), row_w, row_h);
        let action = Action::Menu(i);
        hits.push(HitRegion::new(r, action).rounded(13.0 * s));
        let focused = page.inside && i == page.row;
        if focused {
            crate::motion::mark_focus(action, r, 13.0 * s);
            open_row = page.list.as_ref().map(|list| (list, r));
        }
        let fill = crate::motion::fill(action, focused);
        let surface = pen.surface(r, fill);
        // Labels switch in one step, as in the main menu.
        let filled = fill > 0.75;
        let ink = if filled { SCRIM } else { TEXT };
        let accent = if filled { SCRIM } else { ACCENT };
        let changed = row.changed(settings, &standard);
        any_changed |= changed;
        let cy = r.centery();
        let mut text_x = r.x + ROW_INSET * s;
        if row == Row::Language {
            let flag = format!("flag_{}", crate::i18n::language().code());
            pen.icon(&flag, text_x + ICON_SIZE * 0.5 * s, cy, ICON_SIZE, ink);
            text_x += 40.0 * s;
        } else if matches!(row, Row::Canti | Row::MeetCanti)
            && settings.canti != CantiPlace::Nowhere
        {
            icons.rows[usize::from(row == Row::MeetCanti)] = Some(surface);
            text_x += 40.0 * s;
        }
        let font = FontSpec::body(size);
        if row.opens() {
            let room = r.right() - text_x - 60.0 * s;
            if row == Row::Demucs {
                let state = tr(on_off(settings.demucs));
                let measured = settings
                    .demucs_benchmark
                    .map(|b| format!("{state} · {:.2}×", b.speed));
                let state = measured.as_deref().unwrap_or(state);
                let state_width = pen.text.measure(state, font, None).0.min(room * 0.36);
                let x = text_x + room - state_width;
                let active = if settings.demucs && !filled {
                    ACCENT
                } else {
                    ink
                };
                pen.label(
                    row.label(),
                    text_x,
                    cy,
                    font,
                    ink,
                    room - state_width - 42. * s,
                );
                pen.list.circle(x - 19. * s, cy - 5. * s, 10. * s, active);
                pen.label(state, x, cy, font, active, state_width + 1.);
            } else {
                pen.label(row.label(), text_x, cy, font, ink, room);
            }
            pen.icon("arrow_right", r.right() - 24.0 * s, cy, 18.0, accent);
        } else {
            let arrows = [(r.right() - 88.0 * s, -1), (r.right() - 40.0 * s, 1)];
            for (ax, delta) in arrows {
                let area = Rect::new(ax, r.y, 32.0 * s, r.h);
                hits.push(HitRegion::new(area, Action::Setting(i, delta)));
                let icon = if delta < 0 {
                    "arrow_left"
                } else {
                    "arrow_right"
                };
                pen.icon(icon, area.centerx(), cy, 18.0, ink);
            }
            // The mark of a changed value takes it back.
            let mark = Rect::new(r.right() - 130.0 * s, r.y, 34.0 * s, r.h);
            if changed {
                hits.push(HitRegion::new(mark, Action::ResetSetting(i)));
                pen.icon("undo", mark.centerx(), cy, 17.0, accent);
            }
            let value = row.value(settings);
            let font = FontSpec::body(size * 0.95);
            let room = r.w * 0.34;
            let width = pen.text.measure(&value, font, None).0.min(room);
            let ink = match (filled, changed) {
                (true, _) => SCRIM,
                (_, true) => ACCENT,
                _ => TEXT_DIM,
            };
            let value_x = mark.x - 6.0 * s - width;
            pen.label(&value, value_x, cy, font, ink, room);
            let font = FontSpec::body(size);
            let ink = if filled { SCRIM } else { TEXT };
            let room = value_x - text_x - 14.0 * s;
            pen.label(row.label(), text_x, cy, font, ink, room);
        }
        crate::motion::mark_group(start, pen.list.items.len(), i, r, action);
    }

    // What the selected row does.
    if let Some(row) = page.focused() {
        let area = Rect::new(x, foot + 2.0 * s, row_w, 74.0 * s);
        let font = FontSpec::body(18.0 * s);
        // More about it is on its page of the help.
        let (right, y) = (area.right(), area.y);
        let more = crate::help::draw::opener(right, y, gpu, pen.text, pen.list, s, hits);
        let area = Rect::new(area.x, area.y, area.w - more - 16.0 * s, area.h);
        paragraph(pen.text, gpu, pen.list, &row.help(), area, font, TEXT);
    }
    if any_changed {
        let caption = tr("Reset this page");
        let font = FontSpec::body(16.0 * s);
        let width = pen.text.measure(caption, font, None).0.min(w * 0.25);
        let r = Rect::new(
            w * RIGHT - width - 58.0 * s,
            88.0 * s,
            width + 58.0 * s,
            38.0 * s,
        );
        let action = Action::ResetSettings;
        hits.push(HitRegion::new(r, action).rounded(13.0 * s));
        pen.surface(r, 0.0);
        pen.icon("undo", r.x + 24.0 * s, r.centery(), 16.0, ACCENT);
        pen.label(
            caption,
            r.x + 42.0 * s,
            r.centery(),
            font,
            TEXT,
            width + 1.0,
        );
    }
    if let Some((open, row)) = open_row {
        // Dark enough to set the list apart, and light enough to see the page.
        pen.list.rrect(0.0, 0.0, w, h, 0.0, SCRIM.with_alpha(0.35));
        crate::motion::mark_dialog(pen.list.items.len());
        let room = [top - 34.0 * s, h - 52.0 * s];
        crate::setting_list::draw(open, row, room, gpu, pen.text, pen.list, s, hits);
    }
    let hint = crate::pad::hint(if open_row.is_some() {
        "Up/Down = choose   Enter = select   Esc = back"
    } else if page.focused().is_some_and(Row::opens) {
        "Up/Down = choose   Enter = open   Esc = back"
    } else if page.inside {
        "Up/Down = choose   Left/Right = change   Enter = open   Del = reset   Esc = back"
    } else if any_changed {
        "Up/Down = choose   Enter = open   Del = reset   Esc = back"
    } else {
        "Up/Down = choose   Enter = open   Esc = back"
    });
    let hint = if open_row.is_none() && crate::pad::active() {
        use rsing_render::PadSign::{LeftTrigger, RightTrigger};
        format!(
            "{hint}   {}",
            crate::pad::bounds_hint(LeftTrigger, RightTrigger)
        )
        .into()
    } else {
        hint
    };
    let font = FontSpec::body(17.0 * s);
    pen.label(&hint, left, h - 33.0 * s, font, quiet, w * 0.76);
    icons
}

/// How much of the videos the shade swallows above and below the rows.
const SHADE: f32 = 0.9;

/// Cover the videos above and below `middle`, with a soft edge.
fn shade(list: &mut DrawList, w: f32, h: f32, middle: [f32; 2], soft: f32) {
    let (full, clear) = (BG.with_alpha(SHADE), BG.with_alpha(0.0));
    // Soft edges side by side would leave a bright line between two surfaces.
    const OVERLAP: f32 = 0.5;
    let [top, foot] = [middle[0].round(), middle[1].round()];
    list.rrect(0.0, 0.0, w, top + OVERLAP, 0.0, full);
    list.gradient(0.0, top, w, soft, 0.0, full, clear, false);
    list.gradient(0.0, foot - soft, w, soft, 0.0, clear, full, false);
    list.rrect(0.0, foot - OVERLAP, w, h - foot + OVERLAP, 0.0, full);
}

use rsing_render::Color;

#[cfg(test)]
mod tests {
    use super::*;

    const THEMES: [&str; 2] = ["starlight", "demo_theme"];

    #[test]
    fn both_canti_icons_follow_their_rows_and_respect_motion_and_visibility() {
        let Some(gpu) = rsing_render::create_gpu() else {
            return;
        };
        let mut text = TextRenderer::new();
        let mut page = SettingsPage::default();
        page.focus(Row::Canti);
        for (canti, mode) in [
            (CantiPlace::Everywhere, MotionMode::Normal),
            (CantiPlace::NotSinging, MotionMode::Reduced),
            (CantiPlace::Nowhere, MotionMode::Normal),
        ] {
            let settings = Settings {
                canti,
                motion_mode: mode,
                ..Default::default()
            };
            let mut list = DrawList::new();
            let mut hits = Vec::new();
            crate::motion::begin_frame();
            text.atlas.begin_frame(&gpu.device, &gpu.queue);
            let icons = draw(
                &page, &settings, &gpu, &mut text, &mut list, 1280., 720., &mut hits,
            );
            let start = icons.frames(&list, 0.);
            if canti == CantiPlace::Nowhere {
                assert_eq!(start, [None, None]);
                continue;
            }
            let next = icons.frames(&list, 650.);
            list.present_since(0, [7., -3.], 1.);
            let moved = icons.frames(&list, 0.);
            for (i, row) in [Row::Canti, Row::MeetCanti].into_iter().enumerate() {
                let at = page.category().rows().position(|r| r == row).unwrap();
                let area = hits
                    .iter()
                    .find(|h| h.action == Action::Menu(at))
                    .unwrap()
                    .rect;
                let icon = start[i].unwrap();
                assert_eq!(icon.rect.centerx(), area.x + ROW_INSET + ICON_SIZE * 0.5);
                assert!((icon.rect.h * 0.7 - ICON_SIZE).abs() < 0.01);
                assert_eq!(icon == next[i].unwrap(), mode == MotionMode::Reduced);
                assert_eq!(moved[i].unwrap().rect.x, icon.rect.x + 7.);
                assert_eq!(moved[i].unwrap().rect.y, icon.rect.y - 3.);
            }
        }
        crate::motion::begin_frame();
    }

    #[test]
    fn every_category_has_rows_and_every_row_has_its_place() {
        let mut seen = Vec::new();
        for (i, category) in Category::ALL.into_iter().enumerate() {
            assert_eq!(category as usize, i);
            assert!(category.rows().next().is_some(), "{category:?} is empty");
            seen.extend(category.rows());
        }
        assert_eq!(seen, Row::ALL, "rows of a category stand together");
        let unique: std::collections::HashSet<_> = seen.iter().collect();
        assert_eq!(unique.len(), Row::ALL.len());
    }

    #[test]
    fn every_value_can_be_changed_and_taken_back() {
        let standard = Settings::default();
        // Which cameras there are depends on the computer.
        let has_choice = |row: &Row| !row.opens() && *row != Row::Camera;
        for row in Row::ALL.into_iter().filter(has_choice) {
            for delta in [-1, 1] {
                // These stand at one end of their range out of the box.
                if matches!(
                    (row, delta),
                    (Row::SongVolume | Row::VocalLevel | Row::PreviewVolume, 1)
                        | (Row::MicGain | Row::KaraokeVocals, -1)
                ) {
                    continue;
                }
                let mut settings = Settings {
                    canti: CantiPlace::Nowhere,
                    ..Default::default()
                };
                let before = (row.value(&settings), settings.clone());
                row.change(&mut settings, delta, &THEMES);
                assert_ne!(row.value(&settings), before.0, "{row:?}");
                assert!(!row.label().is_empty() && !row.help().is_empty());
                if row == Row::Language {
                    assert!(!row.changed(&settings, &standard));
                    continue;
                }
                assert_eq!(row.changed(&settings, &standard), row != Row::Canti);
                row.reset(&mut settings, &standard);
                assert!(!row.changed(&settings, &standard), "{row:?}");
                settings.canti = CantiPlace::Nowhere;
                assert_eq!(settings, before.1, "{row:?} changes only its own field");
            }
        }
    }

    #[test]
    fn contest_settings_do_not_overwrite_legacy_values() {
        use crate::contest::Options;
        let mut settings = Settings {
            challenge_jokers: 3,
            contest_handicap: true,
            challenge_modes: vec!["blind".into()],
            ..Default::default()
        };
        Row::ChallengeJokers.change(&mut settings, 1, &THEMES);
        Row::Handicap.change(&mut settings, 1, &THEMES);
        Row::ChallengeModes.reset(&mut settings, &Settings::default());
        for kind in [ContestKind::Single, ContestKind::League] {
            let options = Options::for_kind(&settings, kind);
            assert_eq!(options.jokers, 4);
            assert!(!options.handicap);
            assert!(options.modes.is_empty());
        }
        assert_eq!(settings.challenge_jokers, 3);
        assert!(settings.contest_handicap);
        assert_eq!(settings.challenge_modes, ["blind"]);
    }

    #[test]
    fn the_song_setting_shows_only_a_keyboard_shortcut_that_can_be_used() {
        let shortcut = crate::pad::key_name("Ctrl+R");
        assert!(Row::ReadSongs.help().contains(&shortcut));
        crate::pad::set_look(Some(crate::pad::Look {
            style: rsing_render::PadStyle::Xbox,
            swapped: false,
        }));
        let help = Row::ReadSongs.help();
        crate::pad::set_look(None);
        assert!(!help.contains(&shortcut));
        assert!(!help.is_empty());
    }

    #[test]
    fn rows_that_open_something_have_no_value() {
        let standard = Settings::default();
        for row in Row::ALL {
            assert_eq!(row.value(&standard).is_empty(), row.opens(), "{row:?}");
            let mut settings = standard.clone();
            if row.opens() {
                row.change(&mut settings, 1, &THEMES);
                assert_eq!(settings, standard);
            }
        }
    }

    /// Two settings with the same name cannot be told apart.
    #[test]
    fn every_row_is_named_and_explained_in_every_language() {
        use crate::i18n::set_language;
        let texts = || Row::ALL.map(|row| (row.label().to_string(), row.help().to_string()));
        set_language(rsing_library::Language::English);
        let english = texts();
        for language in rsing_library::Language::ALL {
            set_language(language);
            let mut seen = std::collections::HashMap::new();
            for (row, (label, help)) in Row::ALL.into_iter().zip(texts()) {
                assert!(!label.is_empty() && !help.is_empty());
                if language != rsing_library::Language::English {
                    assert_ne!(help, english[row as usize].1, "{language:?} {row:?}");
                }
                let before = seen.insert(label.clone(), row);
                assert_eq!(before, None, "{language:?} {row:?}: {label}");
            }
            let names: std::collections::HashSet<_> = Category::ALL
                .map(|category| category.label().to_string())
                .into();
            assert_eq!(names.len(), Category::ALL.len(), "{language:?}");
        }
        set_language(rsing_library::Language::default());
    }

    #[test]
    fn numbers_stay_inside_their_bounds() {
        let mut settings = Settings::default();
        for row in Row::ALL {
            for delta in [1, -1] {
                for _ in 0..200 {
                    row.change(&mut settings, delta, &THEMES);
                }
                // The file would be read with the same values.
                assert!((0..=100).contains(&settings.applause_volume));
                assert!((0..=100).contains(&settings.duel_share));
                assert!((MUSIC_OFF_STEP..=100).contains(&settings.music_off_share));
                assert!((0..=CHALLENGE_JOKERS_MAX).contains(&jokers(&settings)));
                assert!((0..=100).contains(&settings.preview_volume));
                assert!((0..=PREVIEW_FADE_MAX_MS).contains(&settings.preview_fade_ms));
                assert!((1..=COLLAGE_COUNT_MAX).contains(&settings.collage_count));
                assert!((STICK_SENSITIVITY_MIN..=STICK_SENSITIVITY_MAX)
                    .contains(&settings.stick_sensitivity));
                assert!((MEDLEY_LEAD_MIN..=MEDLEY_LEAD_MAX).contains(&settings.medley_lead));
                assert!((0..=MEDLEY_PAUSE_MAX).contains(&settings.medley_pause));
                assert!((MIC_GATE_MIN_DB..=MIC_GATE_MAX_DB).contains(&settings.mic_gate_db));
                assert!((0..=100).contains(&settings.singing.song_volume));
                assert!((0..=MIC_GAIN_MAX_DB).contains(&settings.singing.mic_gain_db));
                let singing = &settings.singing;
                for length in [singing.intro_s, singing.break_s, singing.outro_s] {
                    assert!(length == 0 || (TRIM_MIN_S..=TRIM_MAX_S).contains(&length));
                }
            }
        }
    }

    #[test]
    fn a_list_has_every_value_once_and_sets_only_its_own_field() {
        let settings = Settings {
            applause_volume: 37,
            ..Default::default()
        };
        for row in Row::ALL.into_iter().filter(|row| *row != Row::Camera) {
            let choices = row.choices(&settings, &THEMES);
            let names: Vec<_> = choices.iter().map(|choice| row.value(choice)).collect();
            if row.opens() || row == Row::Canti {
                assert!(names.is_empty(), "{row:?}");
                continue;
            }
            assert!(names.len() > 1, "{row:?}");
            let unique: std::collections::HashSet<_> = names.iter().collect();
            assert_eq!(unique.len(), names.len(), "{row:?}: {names:?}");
            assert!(names.contains(&row.value(&settings)), "{row:?}");
            for choice in &choices {
                let mut chosen = settings.clone();
                row.copy(&mut chosen, choice);
                assert_eq!(row.value(&chosen), row.value(choice));
                row.copy(&mut chosen, &settings);
                assert_eq!(chosen, settings, "{row:?} changes only its own field");
            }
            // The arrows lead to nothing that the list does not have.
            for delta in [-1, 1] {
                let mut next = settings.clone();
                row.change(&mut next, delta, &THEMES);
                assert!(names.contains(&row.value(&next)), "{row:?}");
            }
        }
    }

    #[test]
    fn lists_have_an_order_that_does_not_depend_on_the_value() {
        let names = |row: Row, settings: &Settings| -> Vec<String> {
            let choices = row.choices(settings, &THEMES);
            choices.iter().map(|choice| row.value(choice)).collect()
        };
        let standard = Settings::default();
        for row in Row::ALL {
            let expected = names(row, &standard);
            for choice in row.choices(&standard, &THEMES) {
                assert_eq!(names(row, &choice), expected, "{row:?}");
            }
        }
        let is = |row, expected: &[&str]| assert_eq!(names(row, &standard), expected);
        is(Row::Streaks, &["On", "Off"]);
        is(Row::FrameRate, &["On", "Off"]);
        is(Row::Motion, &["Reduced", "Normal", "Vivid"]);
        is(Row::NoteSize, &["Small", "Normal", "Large"]);
        is(Row::Difficulty, &["Easy", "Medium", "Hard"]);
        is(Row::Theme, &["Starlight", "Demo Theme"]);
        assert_eq!(names(Row::Language, &standard).len(), 21);
        assert_eq!(names(Row::CollageCount, &standard)[0], "1");
        let volumes = names(Row::Applause, &standard);
        assert_eq!((volumes[0].as_str(), volumes.len()), ("Off", 21));
        // A folder of one's own stays in the list as long as it is chosen.
        let own = Settings {
            output_folder: "/demo/folder".into(),
            ..Default::default()
        };
        assert_eq!(names(Row::OutputFolder, &own).len(), 4);
    }

    #[test]
    fn everything_is_readable_over_any_video() {
        use crate::inks::contrast;
        use rsing_render::{active_palette, palette_for, set_active_palette, PANEL};
        let previous = active_palette();
        for theme in rsing_render::BUILTIN_THEME_NAMES {
            set_active_palette(palette_for(theme, "settings"));
            for video in [Color::BLACK, Color::rgb8(128, 128, 128), Color::WHITE] {
                let behind = video.lerp(BG, SHADE);
                assert!(contrast(TEXT, behind) >= 4.5, "{theme}: heading and hint");
            }
            for ground in [PANEL, PANEL.lerp(ACCENT, 0.08)] {
                assert!(contrast(TEXT, ground) >= 4.5, "{theme}: categories");
            }
        }
        set_active_palette(previous);
    }

    #[test]
    fn the_focus_goes_from_categories_to_rows_and_back() {
        let mut page = SettingsPage::default();
        assert_eq!(page.focused(), None);
        page.move_cursor(-1);
        assert_eq!(page.category(), *Category::ALL.last().unwrap());
        page.move_cursor(1);
        page.inside = true;
        assert_eq!(page.focused(), Some(Row::Language));
        page.move_cursor(1);
        assert_eq!(page.focused(), Some(Row::Theme));
        assert_eq!(Row::Theme.category(), Category::General);
        page.move_cursor(-1);
        page.move_cursor(-1);
        assert_eq!(page.focused().map(Row::category), Some(Category::General));
        page.change_category(1);
        assert_eq!(page.focused(), Some(Row::GroupBy));
        assert!(page.leave());
        assert!(!page.leave(), "the second time the page is left");
        for row in Row::ALL {
            page.focus(row);
            assert_eq!(page.focused(), Some(row));
        }
    }

    #[test]
    fn a_camera_that_is_away_is_kept_until_another_is_chosen() {
        let names = ["Desk".to_string(), "Stage".into()];
        assert_eq!(next_camera("", &names, 1), "Desk");
        assert_eq!(next_camera("Desk", &names, 1), "Stage");
        assert_eq!(next_camera("Stage", &names, 1), "");
        assert_eq!(next_camera("", &names, -1), "Stage");
        assert_eq!(next_camera("Gone", &names, 1), "");
        assert_eq!(next_camera("Gone", &names, -1), "Stage");
        assert_eq!(next_camera("", &[], 1), "");

        let standard = Settings::default();
        let mut settings = Settings {
            camera: "Desk".into(),
            ..Default::default()
        };
        assert_eq!(Row::Camera.value(&settings), "Desk");
        assert!(Row::Camera.changed(&settings, &standard));
        Row::Camera.reset(&mut settings, &standard);
        assert_eq!(settings, standard);
    }

    #[test]
    fn only_numbers_go_on_while_an_arrow_is_held() {
        for row in Row::ALL.into_iter().filter(|row| !row.opens()) {
            let value = row.value(&Settings::default());
            let number = value.contains(|ch: char| ch.is_ascii_digit());
            // These numbers are off out of the box.
            let off = [
                Row::SkipIntro,
                Row::SkipBreaks,
                Row::SkipOutro,
                Row::KaraokeVocals,
            ];
            let number = number || off.contains(&row);
            // A choice of three picture sizes, not a number.
            let number = number && row != Row::CameraSize;
            assert_eq!(row.counts(), number, "{row:?} {value}");
        }
    }

    #[test]
    fn an_own_folder_is_shown_and_can_be_left() {
        let own = std::env::temp_dir().join("pictures of the party");
        let mut settings = Settings {
            output_folder: own.display().to_string(),
            ..Default::default()
        };
        let shown = Row::OutputFolder.value(&settings);
        assert!(shown.contains("pictures of the party"));
        assert!(Row::OutputFolder.changed(&settings, &Settings::default()));
        Row::OutputFolder.change(&mut settings, 1, &THEMES);
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn theme_names_are_readable() {
        assert_eq!(title_case("warm_sand"), "Warm Sand");
        assert_eq!(title_case(""), "");
    }
}
