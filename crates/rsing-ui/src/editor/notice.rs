//! What the status line says. The text is made when it is drawn, so it is in
//! the language of the player.

use rsing_format::{Problem, ProblemKind};
use rsing_platform::mic::MicState;

use crate::i18n::{message, numbered, sentences, tr};
use crate::mic_test::{mic_notice, MUTED_HELP};

/// How the status line shows a notice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// Something was done.
    Done,
    /// Something could not be done, or needs attention.
    Warning,
    /// The file could not be written or read.
    Error,
}

/// What a save has made of the file. Records and lists go by it, so it is said
/// whatever else there is to say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Became {
    /// It was a solo song before.
    Duet,
    /// It was a duet before.
    Solo,
}

/// The result of a command, or the reason why it did nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    Saved,
    /// Saved, and the medley tags are not in the file.
    SavedWithoutMedley,
    /// Saved, and the file was a solo song before.
    SavedAsDuet,
    /// Saved, and the file was a duet before. Its medley tags, which mean
    /// something again, may not be in the file.
    SavedAsSolo {
        without_medley: bool,
    },
    /// Saved, but the chart has mistakes: the first one, how many there are,
    /// whether the voice has to be named, whether the medley tags are not in the
    /// file, and whether the file was of the other kind before.
    SavedWithMistakes {
        first: Problem,
        count: usize,
        duet: bool,
        without_medley: bool,
        became: Option<Became>,
    },
    Reloaded,
    Volume(u8),
    NoteDeleted,
    LineDeleted,
    BreaksSet,
    Capitalized,
    SpacesCleaned,
    LineMarked,
    TextPasted,
    LinePasted,
    NotesPasted,
    LinesPasted(usize),
    BpmDoubled,
    BpmHalved,
    DuetMade,
    DuetDissolved,
    LineCopied {
        voice: usize,
    },
    LineMoved {
        voice: usize,
    },
    MedleyLength(f64),
    /// Edits that an earlier session could not save. The key brings them back.
    Recovery {
        key: String,
    },
    /// They were brought back.
    Recovered,
    /// A text from outside this module, already translated.
    Other {
        text: String,
        level: Level,
    },

    NothingToUndo,
    NothingToRedo,
    /// The first note of a line already starts one.
    AlreadyFirst,
    NoNextLine,
    NoNextNote,
    OnlyNote,
    OnlyLine,
    NothingMarked,
    TooFewNotes,
    TooFewLines,
    MedleyInDuet,
    MedleyWithRelative,
    RelativeInDuet,
    NoMedleyStart,
    NoMedleyEnd,
    MedleyReversed,
    NoPreview,
    OnlyInDuet,
    NotInDuet,
    /// The command starts from the other voice; this is the right one.
    WrongVoice(usize),
    PartlyCovered,
    /// A beat that no chart could hold.
    TooFar,
    BadBpm,
    SongLoading,
    SongMissing,
    BehindSong,
    /// The song plays without it.
    NoVideo,
    /// Its file is missing or damaged.
    VideoFailed,
    NothingSung,
    /// The microphone delivers nothing, and this is how it does.
    NoVoice(MicState),
}

impl Notice {
    pub fn level(&self) -> Level {
        use Notice::*;
        match self {
            Saved
            | SavedAsSolo {
                without_medley: false,
            }
            | Reloaded
            | Volume(_)
            | NoteDeleted
            | LineDeleted
            | BreaksSet
            | Capitalized
            | SpacesCleaned
            | LineMarked
            | TextPasted
            | LinePasted
            | NotesPasted
            | LinesPasted(_)
            | BpmDoubled
            | BpmHalved
            | DuetMade
            | DuetDissolved
            | LineCopied { .. }
            | LineMoved { .. }
            | MedleyLength(_)
            | Recovered => Level::Done,
            Other { level, .. } => *level,
            _ => Level::Warning,
        }
    }

    pub fn text(&self) -> String {
        use Notice::*;
        let plain = match self {
            SavedWithMistakes {
                first,
                count,
                duet,
                without_medley,
                became,
            } => {
                let first = mistake(first, *duet);
                let args = [("n", count.to_string()), ("first", first)];
                let text = if *became == Some(Became::Duet) {
                    "Saved. As a duet the song no longer appears in Challenge, party and Medley. \
                     Mistakes in the notes: {n}. {first}"
                } else if *without_medley {
                    "Saved without the medley. Mistakes in the notes: {n}. {first}"
                } else {
                    "Saved. Mistakes in the notes: {n}. {first}"
                };
                let text = message(text, &args);
                return match became {
                    Some(Became::Solo) => dissolved(&text),
                    _ => text,
                };
            }
            SavedAsSolo {
                without_medley: true,
            } => return dissolved(&SavedWithoutMedley.text()),
            Volume(percent) => return numbered("Song volume: {n} %", usize::from(*percent)),
            LinesPasted(n) => return numbered("Lines pasted: {n}", *n),
            LineCopied { voice } => return numbered("Line copied to part {n}", voice + 1),
            LineMoved { voice } => return numbered("Line moved to part {n}", voice + 1),
            MedleyLength(seconds) => {
                let seconds = format!("{seconds:.2}");
                return message("Length of the medley: {seconds} s", &[("seconds", seconds)]);
            }
            Recovery { key } => {
                let text = "There are unsaved changes from last time. {key} brings them back.";
                return message(text, &[("key", key.clone())]);
            }
            Other { text, .. } => return text.clone(),
            WrongVoice(voice) => {
                return numbered("This works only from part {n}.", voice + 1);
            }
            Saved => "File saved",
            SavedWithoutMedley => {
                "File saved, but without the medley: it does not work with #RELATIVE."
            }
            SavedAsDuet => {
                "File saved. As a duet the song no longer appears in Challenge, party and Medley."
            }
            SavedAsSolo { .. } => "File saved. The song is no longer a duet.",
            Reloaded => "Song loaded again",
            Recovered => "These are the unsaved changes from last time.",
            NoteDeleted => "Note deleted",
            LineDeleted => "Line deleted",
            BreaksSet => "Line breaks recalculated",
            Capitalized => "Capital letters set at the start of the lines",
            SpacesCleaned => "Unnecessary spaces removed",
            LineMarked => "Line marked",
            TextPasted => "Text pasted",
            LinePasted => "Line pasted",
            NotesPasted => "Notes pasted",
            BpmDoubled => "BPM and note lengths doubled",
            BpmHalved => "BPM and note lengths halved",
            DuetMade => "The song is a duet now. Both parts sing the same.",
            DuetDissolved => "The song is no longer a duet. Part 1 is left.",
            NothingToUndo => "There is nothing to undo.",
            NothingToRedo => "There is nothing to redo.",
            AlreadyFirst => "The line already starts at this note.",
            NoNextLine => "There is no line after this one.",
            NoNextNote => "The line has no note after this one.",
            OnlyNote => "The only note cannot be deleted.",
            OnlyLine => "The only line cannot be deleted.",
            NothingMarked => "Mark a line first.",
            TooFewNotes => "The marked line has more notes than this one.",
            TooFewLines => "There are not enough lines from here on or from the marked line on.",
            MedleyInDuet => "A duet cannot have a medley.",
            MedleyWithRelative => "A song with #RELATIVE cannot have a medley.",
            RelativeInDuet => "A duet cannot be saved with #RELATIVE.",
            NoMedleyStart => "The medley has no start yet.",
            NoMedleyEnd => "The medley has no end yet.",
            MedleyReversed => "The medley ends before it starts.",
            NoPreview => "The start of the preview is not set yet.",
            OnlyInDuet => "This works only in a duet.",
            NotInDuet => "This does not work in a duet.",
            PartlyCovered => "The line only partly overlaps a line of the other part.",
            TooFar => "The notes cannot be moved that far.",
            BadBpm => "This BPM value does not work.",
            SongLoading => "The song is still loading.",
            SongMissing => "The song cannot be played.",
            BehindSong => "The song is over before this note.",
            NoVideo => "The song has no video.",
            VideoFailed => "The video cannot be played.",
            NothingSung => "Nothing was sung yet.",
            // The bar names the microphone; here is room for what helps.
            NoVoice(MicState::Muted) => MUTED_HELP,
            NoVoice(mic) => mic_notice(*mic).unwrap_or("Nothing was sung yet."),
        };
        tr(plain).to_string()
    }
}

/// What else there is to say about a save, and that the second part is gone.
fn dissolved(text: &str) -> String {
    sentences(text, &Notice::DuetDissolved.text())
}

/// A mistake and where it is, counted from 1.
pub fn mistake(problem: &Problem, duet: bool) -> String {
    let what = match problem.kind {
        ProblemKind::NoLines => "There are no notes.",
        ProblemKind::EmptyLine => "The line has no notes.",
        ProblemKind::LineStart => "The line starts before the line before it ends.",
        ProblemKind::NoteStart => "The note starts too early.",
        ProblemKind::NegativeLength => "The length is negative.",
        ProblemKind::ZeroLength => "The note has no length.",
        ProblemKind::NoteEnd => "The note lasts into the next one.",
        ProblemKind::MedleyStart => "No note starts where the medley starts.",
        ProblemKind::MedleyEnd => "No note ends where the medley ends.",
    };
    let source = match (duet, problem.note) {
        (false, None) => "Line {line}: {problem}",
        (false, Some(_)) => "Line {line}, note {note}: {problem}",
        (true, None) => "Part {part}, line {line}: {problem}",
        (true, Some(_)) => "Part {part}, line {line}, note {note}: {problem}",
    };
    let args = [
        ("part", (problem.voice + 1).to_string()),
        ("line", (problem.line + 1).to_string()),
        ("note", problem.note.map_or(0, |note| note + 1).to_string()),
        ("problem", tr(what).to_string()),
    ];
    message(source, &args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mistake_is_named_with_its_place() {
        let first = Problem {
            kind: ProblemKind::NoteEnd,
            voice: 1,
            line: 2,
            note: Some(0),
        };
        let mut notice = Notice::SavedWithMistakes {
            first,
            count: 4,
            duet: false,
            without_medley: false,
            became: None,
        };
        assert_eq!(
            notice.text(),
            "Saved. Mistakes in the notes: 4. Line 3, note 1: The note lasts into the next one."
        );
        if let Notice::SavedWithMistakes { duet, .. } = &mut notice {
            *duet = true;
        }
        assert!(notice.text().contains("Part 2, line 3, note 1: "));
        assert_eq!(notice.level(), Level::Warning);
    }

    #[test]
    fn numbers_are_filled_in() {
        assert_eq!(Notice::Volume(55).text(), "Song volume: 55 %");
        assert_eq!(
            Notice::MedleyLength(12.345).text(),
            "Length of the medley: 12.35 s"
        );
        assert_eq!(Notice::WrongVoice(0).text(), "This works only from part 1.");
        assert_eq!(Notice::LineDeleted.level(), Level::Done);
    }
}
