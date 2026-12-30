//! The song editor, after the editor of UltraStar CMD r9.22.
//!
//! There is no window, sound or file in here: keys, mouse and help turn into
//! [`Command`]s, [`Editor`] runs them, and the live part of the program carries
//! out the [`Effect`]s that come back. [`draw`] shows the result.

mod command;
mod drag;
pub mod draw;
mod edit;
pub mod help;
mod history;
mod keymap;
pub mod layout;
mod notice;
mod play;
mod record;
mod state;

pub use command::{Command, Group};
pub use drag::{Grip, Handle, Hold};
pub use draw::{EditorView, VideoPlace};
pub use edit::{Cursor, Place};
pub use help::Help;
pub use keymap::{Cap, Chord, Key, Keymap, Press, Reach, Refusal, Shortcut, Unreadable};
pub use layout::Target;
pub use notice::{mistake, Became, Level, Notice};
pub use play::{PlayPlan, Playing, Range, SongState};
pub use state::{Editor, Effect, Marks, Mode};

#[cfg(test)]
mod tests;
