//! UltraStar .txt song format (v1.1.0): data model, parser, validator, the
//! lossless document of the song editor, beat<->ms timing and the choice of
//! medley sections. [`midi`] makes charts from MIDI files, and [`quality`] says
//! how good a chart is. The golden fixtures in `fixtures/golden` lock the behavior
//! of parser, validator and timing.

pub mod cp1252;
pub mod doc;
pub mod model;
pub mod parser;
pub mod timing;
pub mod validator;

pub use model::{Line, Note, NoteType, Part, Song, SongMetadata, NO_PITCH};
pub use parser::{decode_song_bytes, parse_song, parse_song_bytes, read_song, read_song_file};
pub use timing::{beat_to_ms, ms_per_beat, ms_to_beat};
pub use validator::validate;

pub mod medley;
pub mod midi;
pub mod quality;

pub use doc::{ChartDoc, DocError, EditLine, EditNote, Layout, Problem, ProblemKind, Voice};
