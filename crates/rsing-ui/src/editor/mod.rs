//! The logic of the song editor, after the editor of UltraStar CMD r9.22.
//! There is no window, sound or file in here: keys, mouse and help turn into
//! [`Command`]s, [`Editor`] runs them, and the live part of the program carries
//! out the [`Effect`]s that come back.

mod command;
mod edit;
mod history;
mod keymap;
mod notice;
mod play;
mod record;
mod state;

pub use command::{Command, Group};
pub use edit::{Cursor, Place};
pub use keymap::{Chord, Key, Keymap, Press, Refusal, Shortcut, Unreadable};
pub use notice::{Level, Notice};
pub use play::{PlayPlan, Playing, Range, SongState};
pub use state::{Editor, Effect, Mode};

#[cfg(test)]
mod tests;
