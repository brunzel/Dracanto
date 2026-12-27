//! Everything the editor can do. One table feeds keyboard, mouse, help and
//! shortcut file, so nothing can work in one of them and be unknown in another.

use super::{Chord, Keymap, Press, Shortcut};
use crate::i18n::message;

/// Sections of the help, in the order of the original.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Group {
    General,
    Saving,
    Moving,
    Playing,
    NoteTypes,
    Pitch,
    Singing,
    Position,
    Lyrics,
    Preview,
    Medley,
    Duet,
    Gap,
    Bpm,
    Copying,
}

impl Group {
    pub const ALL: [Group; 15] = [
        Group::General,
        Group::Saving,
        Group::Moving,
        Group::Playing,
        Group::NoteTypes,
        Group::Pitch,
        Group::Singing,
        Group::Position,
        Group::Lyrics,
        Group::Preview,
        Group::Medley,
        Group::Duet,
        Group::Gap,
        Group::Bpm,
        Group::Copying,
    ];

    /// Heading in the help; a key for [`tr`](crate::i18n::tr).
    pub fn title(self) -> &'static str {
        match self {
            Group::General => "General",
            Group::Saving => "Saving",
            Group::Moving => "Moving around",
            Group::Playing => "Listening",
            Group::NoteTypes => "Kinds of notes",
            Group::Pitch => "Pitch",
            Group::Singing => "Singing the notes",
            Group::Position => "Position and length",
            Group::Lyrics => "Lyrics and lines",
            Group::Preview => "Preview",
            Group::Medley => "Medley",
            Group::Duet => "Duet",
            Group::Gap => "GAP and VideoGap",
            Group::Bpm => "BPM",
            Group::Copying => "Copying lines",
        }
    }
}

/// A row of the table: what the help says and which keys it has at first.
struct Row {
    id: &'static str,
    group: Group,
    help: &'static str,
    /// Stands for `{n}` in the help text, so that many commands share one text.
    n: &'static str,
    keys: &'static [&'static str],
}

macro_rules! commands {
    ($($name:ident $id:literal $group:ident $help:literal $n:literal [$($key:literal)*];)*) => {
        /// What a key, a click or a line of the help stands for.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Command { $($name),* }

        impl Command {
            /// In the order of the help.
            pub const ALL: &'static [Command] = &[$(Command::$name),*];
        }

        const TABLE: &[Row] = &[$(Row {
            id: $id,
            group: Group::$group,
            help: $help,
            n: $n,
            keys: &[$($key),*],
        }),*];
    };
}

// The ids are in the shortcut files of the players: never change one.
commands! {
    Help "help" General "Open or close this help" "" ["Tab" "F1"];
    Leave "leave" General "Leave the editor" "" ["Escape"];
    Undo "undo" General "Undo" "" ["Ctrl+'Z'"];
    Redo "redo" General "Redo" "" ["Ctrl+'Y'"];
    Open "open" General "Open the editor from the song list" "" ["Ctrl+E"];

    Save "save" Saving "Save the song" "" ["S"];
    SaveRelative "save-relative" Saving "Save the song with #RELATIVE" "" ["Shift+S"];
    Reload "reload" Saving "Load the song from the file again" "" ["R"];

    PreviousLine "previous-line" Moving "Previous line" "" ["Up"];
    NextLine "next-line" Moving "Next line" "" ["Down"];
    PreviousNote "previous-note" Moving "Previous note" "" ["Left"];
    NextNote "next-note" Moving "Next note" "" ["Right"];

    PlayNoteSong "play-note-song" Playing "Note: song" "" ["Space"];
    PlayNoteTones "play-note-tones" Playing "Note: tone" "" ["Shift+Space"];
    PlayNoteBoth "play-note-both" Playing "Note: song and tone" "" ["Ctrl+Shift+Space"];
    PlayLineSong "play-line-song" Playing "Line: song and clicks" "" ["P"];
    PlayLineTones "play-line-tones" Playing "Line: tones and clicks" "" ["Shift+P"];
    PlayLineBoth "play-line-both" Playing "Line: song, tones and clicks" "" ["Ctrl+Shift+P"];
    PlayRestSong "play-rest-song" Playing "From this line to the end: song and clicks" "" ["Alt+P"];
    PlayRestTones "play-rest-tones" Playing "From this line to the end: tones and clicks" "" ["Alt+Shift+P"];
    PlayRestBoth "play-rest-both" Playing "From this line to the end: song, tones and clicks" "" ["Ctrl+Alt+Shift+P"];
    PlayVideo "play-video" Playing "From this line to the end: song and video" "" ["V"];
    PlayVideoClicks "play-video-clicks" Playing "From this line to the end: song, video and clicks" "" ["Shift+V"];
    VolumeUp "volume-up" Playing "Song volume {n} %" "+5" ["PageUp"];
    VolumeDown "volume-down" Playing "Song volume {n} %" "−5" ["PageDown"];

    Golden "golden" NoteTypes "Golden note on or off" "" ["G"];
    Freestyle "freestyle" NoteTypes "Freestyle note on or off" "" ["F"];

    NoteUp "note-up" Pitch "Pitch of the note {n}" "+1" ["Ctrl+Up"];
    NoteDown "note-down" Pitch "Pitch of the note {n}" "−1" ["Ctrl+Down"];
    LineUp "line-up" Pitch "Pitch of the line {n}" "+1" ["Ctrl+PageUp"];
    LineDown "line-down" Pitch "Pitch of the line {n}" "−1" ["Ctrl+PageDown"];
    LineOctaveUp "line-octave-up" Pitch "Pitch of the line {n}" "+12" ["Ctrl+Shift+PageUp"];
    LineOctaveDown "line-octave-down" Pitch "Pitch of the line {n}" "−12" ["Ctrl+Shift+PageDown"];
    VoiceUp "voice-up" Pitch "Pitch of the whole part {n}" "+1" ["Ctrl+Alt+PageUp" "NumpadAdd"];
    VoiceDown "voice-down" Pitch "Pitch of the whole part {n}" "−1" ["Ctrl+Alt+PageDown" "NumpadSubtract"];
    VoiceOctaveUp "voice-octave-up" Pitch "Pitch of the whole part {n}" "+12" ["Ctrl+Alt+Shift+PageUp" "Shift+NumpadAdd"];
    VoiceOctaveDown "voice-octave-down" Pitch "Pitch of the whole part {n}" "−12" ["Ctrl+Alt+Shift+PageDown" "Shift+NumpadSubtract"];

    SingNote "sing-note" Singing "Give the note the pitch you sang last" "" ["N"];
    SingLine "sing-line" Singing "Record your voice for this line" "" ["Shift+N"];
    SingRest "sing-rest" Singing "Record your voice from this line to the end" "" ["Alt+N"];

    DeleteLine "delete-line" Position "Delete the line" "" ["Shift+Delete"];
    DeleteNote "delete-note" Position "Delete the note" "" ["Ctrl+Delete"];
    SplitNote "split-note" Position "Split the note" "" ["Ctrl+Slash"];
    NoteLeft "note-left" Position "Move the note to the left" "" ["Shift+Left"];
    NoteRight "note-right" Position "Move the note to the right" "" ["Shift+Right"];
    StartLeft "start-left" Position "Move the start of the note to the left" "" ["Ctrl+Left"];
    StartRight "start-right" Position "Move the start of the note to the right" "" ["Ctrl+Right"];
    EndLeft "end-left" Position "Move the end of the note to the left" "" ["Alt+Left"];
    EndRight "end-right" Position "Move the end of the note to the right" "" ["Alt+Right"];
    Lengthen "lengthen" Position "Make the note longer, even while listening" "" ["Backquote"];
    RestLeft "rest-left" Position "Move all notes from here on to the left" "" ["Ctrl+Alt+Shift+Left"];
    RestRight "rest-right" Position "Move all notes from here on to the right" "" ["Ctrl+Alt+Shift+Right"];

    EditText "edit-text" Lyrics "Type the text of the notes" "" ["F4"];
    ShiftText "shift-text" Lyrics "Move the text from here on to the next notes of the line" "" ["Period"];
    FixBreaks "fix-breaks" Lyrics "Recalculate all line breaks" "" ["T"];
    Capitalize "capitalize" Lyrics "Start every line with a capital letter" "" ["C"];
    CleanSpaces "clean-spaces" Lyrics "Remove unnecessary spaces in all lines" "" ["Shift+C"];
    SplitLine "split-line" Lyrics "Start a new line at this note" "" ["Slash"];
    JoinLine "join-line" Lyrics "Join the line with the next one" "" ["Shift+Slash"];

    Preview "preview" Preview "Set or remove the start of the preview" "" ["K"];
    GoToPreview "go-to-preview" Preview "Go to the start of the preview" "" ["Shift+K"];

    MedleyStart "medley-start" Medley "Set or remove the start of the medley" "" ["A"];
    MedleyEnd "medley-end" Medley "Set or remove the end of the medley" "" ["Shift+A"];
    GoToMedleyStart "go-to-medley-start" Medley "Go to the start of the medley" "" ["J"];
    GoToMedleyEnd "go-to-medley-end" Medley "Go to the end of the medley" "" ["Shift+J"];
    PlayMedley "play-medley" Medley "Play the medley" "" ["Alt+J"];

    ToggleDuet "toggle-duet" Duet "Add or remove the second part" "" ["Ctrl+Shift+D"];
    GoToVoice1 "go-to-voice-1" Duet "Go to part {n}" "1" ["Shift+Up"];
    GoToVoice2 "go-to-voice-2" Duet "Go to part {n}" "2" ["Shift+Down"];
    CopyToVoice2 "copy-to-voice-2" Duet "Copy the line to part {n}" "2" ["Ctrl+Shift+Down"];
    CopyToVoice1 "copy-to-voice-1" Duet "Copy the line to part {n}" "1" ["Ctrl+Shift+Up"];
    MoveToVoice2 "move-to-voice-2" Duet "Move the line to part {n}" "2" ["Ctrl+Alt+Shift+Down"];
    MoveToVoice1 "move-to-voice-1" Duet "Move the line to part {n}" "1" ["Ctrl+Alt+Shift+Up"];

    GapUp "gap-up" Gap "GAP {n}" "+10 ms" ["0"];
    GapDown "gap-down" Gap "GAP {n}" "−10 ms" ["9"];
    GapUpMore "gap-up-more" Gap "GAP {n}" "+1000 ms" ["Shift+0"];
    GapDownMore "gap-down-more" Gap "GAP {n}" "−1000 ms" ["Shift+9"];
    VideoGapUp "video-gap-up" Gap "VideoGap {n}" "+10 ms" ["8"];
    VideoGapDown "video-gap-down" Gap "VideoGap {n}" "−10 ms" ["7"];
    VideoGapUpMore "video-gap-up-more" Gap "VideoGap {n}" "+100 ms" ["Shift+8"];
    VideoGapDownMore "video-gap-down-more" Gap "VideoGap {n}" "−100 ms" ["Shift+7"];
    VideoGapUpMost "video-gap-up-most" Gap "VideoGap {n}" "+1000 ms" ["Ctrl+8"];
    VideoGapDownMost "video-gap-down-most" Gap "VideoGap {n}" "−1000 ms" ["Ctrl+7"];

    BpmUp "bpm-up" Bpm "BPM {n}" "+0.05" ["Equal"];
    BpmDown "bpm-down" Bpm "BPM {n}" "−0.05" ["Minus"];
    BpmUpMore "bpm-up-more" Bpm "BPM {n}" "+1" ["Shift+Equal"];
    BpmDownMore "bpm-down-more" Bpm "BPM {n}" "−1" ["Shift+Minus"];
    BpmUpLess "bpm-up-less" Bpm "BPM {n}" "+0.01" ["Ctrl+Equal"];
    BpmDownLess "bpm-down-less" Bpm "BPM {n}" "−0.01" ["Ctrl+Minus"];
    EditBpm "edit-bpm" Bpm "Type the BPM, the notes keep their time" "" ["F5"];
    DoubleBpm "double-bpm" Bpm "Double the BPM, the notes keep their time" "" ["Shift+M"];
    HalveBpm "halve-bpm" Bpm "Halve the BPM, the notes keep their time" "" ["Shift+D"];

    CopyLine "copy-line" Copying "Mark the line for pasting" "" ["Ctrl+C"];
    PasteText "paste-text" Copying "Paste only the text of the marked line" "" ["Ctrl+V"];
    PasteLine "paste-line" Copying "Paste text and notes of the marked line" "" ["Ctrl+Shift+V"];
    PasteNotes "paste-notes" Copying "Paste only the notes of the marked line" "" ["Ctrl+Alt+V"];
    PasteOver4 "paste-over-4" Copying "Paste {n} lines from the marked one on: they replace this line and the next ones" "4" ["Ctrl+Shift+4"];
    PasteOver5 "paste-over-5" Copying "Paste {n} lines from the marked one on: they replace this line and the next ones" "5" ["Ctrl+Shift+5"];
    PasteInsert4 "paste-insert-4" Copying "Paste {n} lines from the marked one on: the first replaces this line, the others follow as new ones" "4" ["Ctrl+Alt+Shift+4"];
    PasteInsert5 "paste-insert-5" Copying "Paste {n} lines from the marked one on: the first replaces this line, the others follow as new ones" "5" ["Ctrl+Alt+Shift+5"];
}

impl Command {
    fn row(self) -> &'static Row {
        &TABLE[self as usize]
    }

    /// The name in the shortcut file.
    pub fn id(self) -> &'static str {
        self.row().id
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|command| command.id() == id)
    }

    pub fn group(self) -> Group {
        self.row().group
    }

    /// What the help says, in the language of the player.
    pub fn help(self) -> String {
        let row = self.row();
        message(row.help, &[("n", row.n.to_string())])
    }

    /// The key of the help text in the catalogs. Commands that differ only in
    /// their amount share it.
    pub fn help_key(self) -> &'static str {
        self.row().help
    }

    /// The keys of the original, as in the shortcut file.
    pub(super) fn default_keys(self) -> &'static [&'static str] {
        self.row().keys
    }

    /// The same command with other modifiers on its key in the original, as with
    /// `Shift` for a larger step. `None` if there is none.
    pub fn with_modifiers(self, shift: bool, ctrl: bool, alt: bool) -> Option<Self> {
        let key = self.default_keys().first()?.parse::<Shortcut>().ok()?;
        let chord = Chord {
            shift,
            ctrl,
            alt,
            ..key.chord
        };
        Keymap::default().command(Press::new(chord))
    }

    /// Whether a held key runs the command again. In the original all of them
    /// do. A take that restarts all the time is never heard, a switch would end
    /// anywhere, and files and questions need one press each.
    pub fn repeats(self) -> bool {
        use Command::*;
        !matches!(
            self,
            Help | Leave
                | Open
                | Save
                | SaveRelative
                | Reload
                | Golden
                | Freestyle
                | EditText
                | EditBpm
                | Preview
                | MedleyStart
                | MedleyEnd
                | ToggleDuet
        ) && !self.plays()
    }

    /// Starts to play.
    pub fn plays(self) -> bool {
        use Command::*;
        matches!(
            self,
            PlayNoteSong
                | PlayNoteTones
                | PlayNoteBoth
                | PlayLineSong
                | PlayLineTones
                | PlayLineBoth
                | PlayRestSong
                | PlayRestTones
                | PlayRestBoth
                | PlayVideo
                | PlayVideoClicks
                | PlayMedley
                | SingLine
                | SingRest
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn the_table_has_a_row_for_every_command() {
        assert_eq!(TABLE.len(), Command::ALL.len());
        let ids: HashSet<_> = Command::ALL.iter().map(|command| command.id()).collect();
        assert_eq!(ids.len(), Command::ALL.len(), "an id twice");
        for (at, command) in Command::ALL.iter().enumerate() {
            assert_eq!(*command as usize, at);
            assert_eq!(Command::from_id(command.id()), Some(*command));
            assert!(!command.default_keys().is_empty(), "{command:?} has no key");
            assert_eq!(
                command.help_key().contains("{n}"),
                !command.row().n.is_empty(),
                "{command:?}"
            );
        }
        assert_eq!(Command::from_id("Save"), None);
    }

    #[test]
    fn the_help_says_something_different_about_every_command() {
        let texts: HashSet<_> = Command::ALL.iter().map(|command| command.help()).collect();
        assert_eq!(texts.len(), Command::ALL.len());
        assert_eq!(Command::LineOctaveDown.help(), "Pitch of the line −12");
    }

    #[test]
    fn the_help_goes_through_the_groups_once() {
        let mut groups: Vec<Group> = Command::ALL.iter().map(|command| command.group()).collect();
        groups.dedup();
        assert_eq!(groups, Group::ALL);
        let titles: HashSet<_> = Group::ALL.iter().map(|group| group.title()).collect();
        assert_eq!(titles.len(), Group::ALL.len());
    }

    #[test]
    fn modifiers_choose_the_size_of_a_step_and_nothing_else() {
        use Command::*;
        let steps = [
            (BpmUp, [Some(BpmUpMore), Some(BpmUpLess)]),
            (BpmDown, [Some(BpmDownMore), Some(BpmDownLess)]),
            (GapUp, [Some(GapUpMore), None]),
            (GapDown, [Some(GapDownMore), None]),
            (VideoGapUp, [Some(VideoGapUpMore), Some(VideoGapUpMost)]),
            (
                VideoGapDown,
                [Some(VideoGapDownMore), Some(VideoGapDownMost)],
            ),
        ];
        for (step, [shift, ctrl]) in steps {
            assert_eq!(step.with_modifiers(false, false, false), Some(step));
            assert_eq!(step.with_modifiers(true, false, false), shift);
            assert_eq!(step.with_modifiers(false, true, false), ctrl);
            for (shift, ctrl) in [(false, false), (true, false), (false, true), (true, true)] {
                assert_eq!(step.with_modifiers(shift, ctrl, true), None);
            }
            assert_eq!(step.with_modifiers(true, true, false), None);
        }
    }

    #[test]
    fn a_held_key_moves_and_deletes_but_does_not_play_or_switch() {
        use Command::*;
        for command in [NextNote, NoteLeft, GapUp, VolumeDown, DeleteNote, Undo] {
            assert!(command.repeats(), "{command:?}");
        }
        for command in [PlayNoteSong, PlayMedley, SingLine, Golden, EditText, Save] {
            assert!(!command.repeats(), "{command:?}");
        }
    }
}
