//! The help: all commands with their keys, and the place where the player
//! changes them. [`draw`] shows it.

mod draw;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::time::Duration;

use super::keymap::original;
use super::{Chord, Command, Group, Key, Keymap, Level, Press, Reach, Refusal, Shortcut};
use crate::i18n::{message, sentences, tr};
use crate::scroll_bar::{self, Grab};
use rsing_render::Rect;

pub use draw::{draw, HelpView};

/// Nothing has arrived for so long that the system may have kept the keys.
const SILENCE: Duration = Duration::from_secs(4);
/// Rows for one step of the wheel.
const WHEEL_ROWS: i32 = 2;

/// What can be clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Command(Command),
    /// One of the shortcuts of a command, by its number.
    Shortcut(Command, usize),
    Button(Step),
    /// The bar beside the list.
    Bar,
}

/// What the keys of the help do. They are buttons as well.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// New keys instead of the marked ones.
    Replace,
    /// New keys beside the old ones.
    Add,
    Remove,
    Reset,
    ResetAll,
    Close,
    /// Yes to the question that is open.
    Accept,
    Cancel,
}

/// What a key or a click has done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Nothing,
    /// The marked command is another one. A held key goes on.
    Moved,
    /// The keymap is another one and has to be stored.
    Changed,
    Closed,
}

/// The keyboard of the player.
#[derive(Clone, Copy)]
pub struct Keyboard<'a> {
    /// What a key writes without modifiers, as far as it is known.
    pub labels: &'a dyn Fn(Key) -> Option<char>,
    /// Command stands for Ctrl.
    pub mac: bool,
}

/// A line of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Title(Group),
    Command(Command),
}

/// All lines: the groups with their commands.
fn items() -> impl Iterator<Item = Item> {
    let mut last = None;
    Command::ALL.iter().flat_map(move |command| {
        let group = command.group();
        let title = (last.replace(group) != Some(group)).then_some(Item::Title(group));
        title.into_iter().chain([Item::Command(*command)])
    })
}

/// The number of a command among all lines.
fn line_of(command: Command) -> usize {
    let line = items().position(|item| item == Item::Command(command));
    line.expect("the list has all commands")
}

fn line_count() -> usize {
    Command::ALL.len() + Group::ALL.len()
}

/// What the player is doing.
#[derive(Clone, Debug, PartialEq)]
enum State {
    Looking,
    /// The next press becomes the shortcut.
    Waiting {
        additional: bool,
        since: Duration,
        /// Why the last press, at `since`, did not.
        refused: Option<&'static str>,
    },
    /// Others have these keys.
    Taken {
        press: Press,
        additional: bool,
        owners: Vec<Command>,
    },
    /// Whether all shortcuts shall be the original ones.
    ResettingAll,
}

/// What has just happened.
#[derive(Clone, Debug, PartialEq)]
enum News {
    Assigned {
        shortcut: Shortcut,
        losers: Vec<Command>,
    },
    Removed(Shortcut),
    NothingToRemove,
    Refused(Refusal),
    Reset {
        losers: Vec<Command>,
    },
    ResetAll,
    NotSaved(String),
}

/// The line below the list.
#[derive(Clone, Debug, PartialEq)]
struct Status {
    /// Without one it only explains.
    level: Option<Level>,
    text: String,
}

/// The open help.
#[derive(Debug)]
pub struct Help {
    pad_labels: Vec<(Command, String)>,
    selected: Command,
    /// The marked one of its shortcuts.
    shortcut: usize,
    /// The first line that is shown.
    top: usize,
    /// How many lines the last picture had room for.
    rows: Cell<usize>,
    state: State,
    /// Proposed keyboard shortcut when a controller picks a key and modifiers.
    pad_chord: Chord,
    /// An unfinished tempo may not be lost by starting a different command.
    typing_bpm: bool,
    news: Option<News>,
    /// Texts that were measured already.
    laid: RefCell<draw::Laid>,
}

impl Help {
    /// `selected` is marked and visible, with as much before it as behind it.
    pub fn new(selected: Command) -> Self {
        let mut help = Self {
            pad_labels: Vec::new(),
            selected,
            shortcut: 0,
            top: 0,
            rows: Cell::new(16),
            state: State::Looking,
            pad_chord: Chord::new(Key::A),
            typing_bpm: false,
            news: None,
            laid: RefCell::default(),
        };
        help.top = line_of(selected).saturating_sub(help.rows.get() / 2);
        help.reveal();
        help
    }

    pub fn with_buttons(mut self, labels: Vec<(Command, String)>) -> Self {
        self.pad_labels = labels;
        self
    }

    pub fn selected(&self) -> Command {
        self.selected
    }

    /// The next press becomes a shortcut, whatever it means elsewhere.
    pub fn listens(&self) -> bool {
        matches!(self.state, State::Waiting { .. })
    }

    pub fn question(&self) -> bool {
        matches!(self.state, State::ResettingAll | State::Taken { .. })
    }

    pub fn with_editor(mut self, editor: &super::Editor) -> Self {
        self.typing_bpm = matches!(editor.mode(), super::Mode::Bpm(_));
        self
    }

    /// Both the controller hint and the confirm button use this decision.
    pub fn to_run(&self) -> Option<Command> {
        let command = self.selected();
        let available = !matches!(command, Command::Open | Command::Help)
            && (!self.typing_bpm || matches!(command, Command::EditBpm | Command::Leave));
        available.then_some(command)
    }

    /// Select a physical key, including punctuation, without requiring the
    /// controller to generate text or borrowing the computer keyboard.
    pub fn choose_chord(&mut self, change: impl FnOnce(&mut Chord)) -> Chord {
        if let State::Waiting { refused, .. } = &mut self.state {
            *refused = None;
            change(&mut self.pad_chord);
        }
        self.pad_chord
    }

    /// The storage failed. The keys work until the program ends.
    pub fn not_saved(&mut self, reason: String) {
        self.news = Some(News::NotSaved(reason));
    }

    /// A key that no shortcut can have: it has no name, or the system keeps it.
    pub fn unusable(&mut self, now: Duration) {
        self.refuse("This key cannot be assigned.", now);
    }

    fn refuse(&mut self, reason: &'static str, now: Duration) {
        if let State::Waiting { since, refused, .. } = &mut self.state {
            (*since, *refused) = (now, Some(reason));
        }
    }

    pub fn key(
        &mut self,
        press: Press,
        now: Duration,
        keymap: &mut Keymap,
        keyboard: Keyboard,
    ) -> Outcome {
        let chord = press.chord;
        if chord.key.has_sign() {
            // The press may have told what is on its key.
            *self.laid.get_mut() = Default::default();
        }
        if press.repeat {
            return match self.state {
                State::Looking => self.walk(press, keymap),
                _ => Outcome::Nothing,
            };
        }
        match self.state {
            State::Looking => {}
            _ if chord.key == Key::Escape => return self.cancel(),
            State::Waiting { additional, .. } => {
                return self.assign(press, additional, now, keymap);
            }
            _ if chord.key == Key::Enter => return self.accept(keymap),
            _ => return Outcome::Nothing,
        }
        let plain = !chord.ctrl && !chord.alt;
        let step = match chord.key {
            Key::Tab | Key::Escape | Key::Enter | Key::Backspace => Step::Close,
            Key::F2 if plain && chord.shift => Step::Add,
            Key::F2 if plain => Step::Replace,
            Key::Delete if plain && !chord.shift => Step::Remove,
            Key::F9 if plain && chord.shift => Step::ResetAll,
            Key::F9 if plain => Step::Reset,
            _ => match self.walk(press, keymap) {
                // A key that the player chose for the help closes it as well,
                // unless it has another meaning here.
                Outcome::Nothing if keymap.command(press) == Some(Command::Help) => Step::Close,
                outcome => return outcome,
            },
        };
        self.step(step, now, keymap, keyboard)
    }

    /// `double`: the second click on the same thing in a short time.
    pub fn click(
        &mut self,
        target: Target,
        double: bool,
        now: Duration,
        keymap: &mut Keymap,
        keyboard: Keyboard,
    ) -> Outcome {
        let (command, shortcut) = match target {
            Target::Button(step) => return self.step(step, now, keymap, keyboard),
            // The mouse takes it with `grab`.
            Target::Bar => return Outcome::Nothing,
            Target::Command(command) => (command, 0),
            Target::Shortcut(command, shortcut) => (command, shortcut),
        };
        // The list stays where it is, so that the second click finds the same
        // line.
        self.mark(command);
        self.shortcut = shortcut;
        if double {
            return self.step(Step::Replace, now, keymap, keyboard);
        }
        Outcome::Moved
    }

    /// The wheel moves the list and marks nothing.
    pub fn scroll(&mut self, steps: i32) {
        let by = (steps * WHEEL_ROWS).unsigned_abs() as usize;
        self.top = if steps < 0 {
            self.top.saturating_sub(by)
        } else {
            (self.top + by).min(self.last_top())
        };
    }

    /// Where the thumb begins and how long it is, as shares of its track. A list
    /// that is seen as a whole has none.
    fn thumb(&self) -> Option<[f32; 2]> {
        let last = self.last_top();
        let seen = self.rows.get() as f32 / line_count() as f32;
        let way = self.top.min(last) as f32 / last.max(1) as f32;
        (last > 0).then(|| scroll_bar::thumb(way, seen))
    }

    /// The mouse takes the thumb, or the track beside it.
    pub fn grab(&mut self, track: Rect, y: f32) -> Option<Grab> {
        let (grab, beside) = Grab::new(track, self.thumb()?, y);
        if beside {
            self.drag(grab, y);
        }
        Some(grab)
    }

    /// The mouse has moved with the thumb. As the wheel, it marks nothing.
    pub fn drag(&mut self, grab: Grab, y: f32) {
        if let Some([_, length]) = self.thumb() {
            self.top = (grab.way(y, length) * self.last_top() as f32).round() as usize;
        }
    }

    fn step(
        &mut self,
        step: Step,
        now: Duration,
        keymap: &mut Keymap,
        keyboard: Keyboard,
    ) -> Outcome {
        self.news = None;
        match step {
            Step::Replace | Step::Add => {
                self.reveal();
                self.pad_chord = keymap
                    .chords(self.selected)
                    .get(self.shortcut)
                    .and_then(|shortcut| shortcut.press(keyboard.labels))
                    .map_or_else(|| Chord::new(Key::A), |press| press.chord);
                self.state = State::Waiting {
                    additional: step == Step::Add,
                    since: now,
                    refused: None,
                };
                Outcome::Nothing
            }
            Step::Remove => {
                self.reveal();
                self.remove(keymap)
            }
            Step::Reset => {
                self.reveal();
                let before = keymap.clone();
                let losers = keymap.reset(self.selected, keyboard.labels);
                self.news = Some(News::Reset { losers });
                self.changed(&before, keymap)
            }
            Step::ResetAll if Command::ALL.iter().any(|c| keymap.changed(*c)) => {
                self.state = State::ResettingAll;
                Outcome::Nothing
            }
            Step::ResetAll => {
                self.news = Some(News::ResetAll);
                Outcome::Nothing
            }
            Step::Close => Outcome::Closed,
            Step::Accept => self.accept(keymap),
            Step::Cancel => self.cancel(),
        }
    }

    fn cancel(&mut self) -> Outcome {
        self.state = State::Looking;
        Outcome::Nothing
    }

    fn accept(&mut self, keymap: &mut Keymap) -> Outcome {
        match std::mem::replace(&mut self.state, State::Looking) {
            State::Taken {
                press, additional, ..
            } => self.give(press, additional, keymap),
            State::ResettingAll => {
                let before = keymap.clone();
                keymap.reset_all();
                self.news = Some(News::ResetAll);
                self.changed(&before, keymap)
            }
            state => {
                self.state = state;
                Outcome::Nothing
            }
        }
    }

    /// The player has pressed the new keys.
    fn assign(
        &mut self,
        press: Press,
        additional: bool,
        now: Duration,
        keymap: &mut Keymap,
    ) -> Outcome {
        match keymap.taken_by(self.selected, press) {
            Err(refusal) => {
                self.refuse(refusal.text(), now);
                Outcome::Nothing
            }
            Ok(owners) if owners.is_empty() => {
                self.state = State::Looking;
                self.give(press, additional, keymap)
            }
            Ok(owners) => {
                self.state = State::Taken {
                    press,
                    additional,
                    owners,
                };
                Outcome::Nothing
            }
        }
    }

    fn give(&mut self, press: Press, additional: bool, keymap: &mut Keymap) -> Outcome {
        let before = keymap.clone();
        let marked = before.chords(self.selected).get(self.shortcut);
        let instead = marked.copied().filter(|_| !additional);
        self.news = Some(match keymap.assign(self.selected, press, instead) {
            Ok(losers) => {
                let shortcut = *keymap.meant(self.selected, press).expect("it has got it");
                let mut own = keymap.chords(self.selected).iter();
                self.shortcut = own.position(|own| *own == shortcut).unwrap_or(0);
                News::Assigned { shortcut, losers }
            }
            Err(refusal) => News::Refused(refusal),
        });
        self.changed(&before, keymap)
    }

    fn remove(&mut self, keymap: &mut Keymap) -> Outcome {
        let before = keymap.clone();
        let shortcuts = before.chords(self.selected);
        self.news = Some(match shortcuts.get(self.shortcut) {
            None => News::NothingToRemove,
            Some(shortcut) => match keymap.remove(self.selected, *shortcut) {
                Ok(()) => News::Removed(*shortcut),
                Err(refusal) => News::Refused(refusal),
            },
        });
        self.changed(&before, keymap)
    }

    fn changed(&mut self, before: &Keymap, keymap: &Keymap) -> Outcome {
        *self.laid.get_mut() = Default::default();
        let own = keymap.chords(self.selected).len();
        self.shortcut = self.shortcut.min(own.saturating_sub(1));
        if before == keymap {
            Outcome::Nothing
        } else {
            Outcome::Changed
        }
    }

    // Moving

    fn mark(&mut self, command: Command) {
        self.state = State::Looking;
        self.news = None;
        self.selected = command;
        self.shortcut = 0;
    }

    fn walk(&mut self, press: Press, keymap: &Keymap) -> Outcome {
        let at = self.selected as usize;
        let last = Command::ALL.len() - 1;
        let page = self.rows.get().saturating_sub(1).max(1);
        let to = match press.chord.key {
            Key::Up => at.saturating_sub(1),
            Key::Down => (at + 1).min(last),
            Key::Home => 0,
            Key::End => last,
            Key::PageUp => {
                let near = self.command_near(line_of(self.selected).saturating_sub(page));
                near.min(at.saturating_sub(1))
            }
            Key::PageDown => self.command_near(line_of(self.selected) + page),
            // Which of its shortcuts F2 replaces and Delete removes.
            Key::Left | Key::Right => {
                let last = keymap.chords(self.selected).len().saturating_sub(1);
                self.news = None;
                self.shortcut = match press.chord.key {
                    Key::Left => self.shortcut.saturating_sub(1),
                    _ => (self.shortcut + 1).min(last),
                };
                return Outcome::Moved;
            }
            _ => return Outcome::Nothing,
        };
        self.mark(Command::ALL[to]);
        self.reveal();
        Outcome::Moved
    }

    /// The command in this line, or the one below a title.
    fn command_near(&self, line: usize) -> usize {
        let commands = items().skip(line).find_map(|item| match item {
            Item::Command(command) => Some(command as usize),
            Item::Title(_) => None,
        });
        commands.unwrap_or(Command::ALL.len() - 1)
    }

    fn last_top(&self) -> usize {
        line_count().saturating_sub(self.rows.get())
    }

    /// Scroll as little as possible, so that the marked command is visible, and
    /// with the first one of a group its title.
    fn reveal(&mut self) {
        let line = line_of(self.selected);
        let titled = line > 0 && items().nth(line - 1) == Some(Item::Title(self.selected.group()));
        let first = line - usize::from(titled);
        let lowest = (line + 1).saturating_sub(self.rows.get().max(2));
        self.top = self.top.max(lowest).min(first).min(self.last_top());
    }

    // What is said

    /// The message or the explanation below the list.
    pub fn message(&self, now: Duration, keymap: &Keymap, keyboard: Keyboard) -> Option<String> {
        self.status(now, keymap, keyboard).map(|status| status.text)
    }

    fn status(&self, now: Duration, keymap: &Keymap, keyboard: Keyboard) -> Option<Status> {
        let warning = Some(Level::Warning);
        let status = |level, text: String| Some(Status { level, text });
        let name = |shortcut: &Shortcut| shortcut.shown(keyboard.labels, keyboard.mac);
        match &self.state {
            State::Looking => {}
            State::Waiting {
                additional,
                since,
                refused,
            } => {
                let (level, text) = if !crate::pad::active()
                    && now.saturating_sub(*since) >= SILENCE
                {
                    // Also after a refused key: the next ones may not arrive.
                    let text = "Nothing arrived? The system may use these keys itself. Try others.";
                    (None, text)
                } else if let Some(reason) = refused {
                    (warning, *reason)
                } else if *additional {
                    (None, "The other shortcuts stay.")
                } else {
                    (None, "The new shortcut replaces the old one.")
                };
                return status(level, tr(text).to_string());
            }
            State::Taken { press, owners, .. } => {
                let key = keymap.meant(owners[0], *press).map(name);
                let key = key.unwrap_or_default();
                let args = [("key", key), ("command", names(owners))];
                let text = message("{key} already has a command: {command}", &args);
                return status(warning, text);
            }
            State::ResettingAll => {
                let text = "Reset all keyboard shortcuts?";
                return status(warning, tr(text).to_string());
            }
        }
        if let Some(news) = &self.news {
            let taken_from = |text: &str, losers: &[Command]| match losers {
                [] => text.to_string(),
                losers => {
                    let args = [("command", names(losers))];
                    sentences(text, &message("Taken from: {command}", &args))
                }
            };
            let (level, text) = match news {
                News::Assigned { shortcut, losers } => {
                    let text = message("New shortcut: {key}.", &[("key", name(shortcut))]);
                    (Level::Done, taken_from(&text, losers))
                }
                News::Removed(shortcut) => {
                    let args = [("key", name(shortcut))];
                    (Level::Done, message("Shortcut removed: {key}", &args))
                }
                News::NothingToRemove => {
                    let text = tr("The command has no shortcut.");
                    (Level::Warning, text.to_string())
                }
                News::Refused(refusal) => (Level::Warning, tr(refusal.text()).to_string()),
                News::Reset { losers } => {
                    let text = tr("The command has its original shortcut.");
                    (Level::Done, taken_from(text, losers))
                }
                News::ResetAll => {
                    let text = tr("All commands have their original shortcuts.");
                    (Level::Done, text.to_string())
                }
                News::NotSaved(reason) => {
                    let args = [("reason", reason.clone())];
                    let text = "The shortcuts could not be saved. {reason}";
                    (Level::Error, message(text, &args))
                }
            };
            return status(Some(level), text);
        }
        // Nothing has happened, so there is room for what is special about the
        // marked command.
        let own = keymap.chords(self.selected);
        let marked = own.get(self.shortcut);
        let reach = |own: &Shortcut| keymap.reach(self.selected, *own, keyboard.labels);
        match marked.map(|own| (own, reach(own))) {
            Some((_, Reach::Taken(other))) => {
                let args = [("command", other.help())];
                let text = "On your keyboard these keys do something else: {command}";
                return status(warning, message(text, &args));
            }
            Some((own, Reach::NoKey)) => {
                let text = "Your keyboard has no key for {key}.";
                return status(warning, message(text, &[("key", name(own))]));
            }
            _ => {}
        }
        if !keymap.changed(self.selected) {
            return None;
        }
        let usual = original().chords(self.selected).iter().map(name);
        let usual: Vec<String> = usual.collect();
        let args = [("key", usual.join(" / "))];
        status(None, message("Original shortcut: {key}", &args))
    }

    /// The buttons that make sense now, with their keys.
    fn buttons(&self) -> &'static [(Step, &'static str, &'static str)] {
        match self.state {
            State::Looking => &[
                (Step::Replace, "F2", "Change"),
                (Step::Add, "Shift+F2", "Add"),
                (Step::Remove, "Delete", "Remove"),
                (Step::Reset, "F9", "Reset"),
                (Step::ResetAll, "Shift+F9", "Reset all"),
                (Step::Close, "Escape", "Close"),
            ],
            State::Waiting { .. } => &[(Step::Cancel, "Escape", "Cancel")],
            State::Taken { .. } => &[
                (Step::Accept, "Enter", "Take over"),
                (Step::Cancel, "Escape", "Cancel"),
            ],
            State::ResettingAll => &[
                (Step::Accept, "Enter", "Reset all"),
                (Step::Cancel, "Escape", "Cancel"),
            ],
        }
    }
}

fn names(commands: &[Command]) -> String {
    let names: Vec<String> = commands.iter().map(|command| command.help()).collect();
    names.join(", ")
}

/// Whether some key is named after a US keyboard, because nothing has told yet
/// what is printed on it.
fn guessed(keymap: &Keymap, keyboard: Keyboard) -> bool {
    let shortcuts = Command::ALL.iter().flat_map(|c| keymap.chords(*c));
    let mut keys = shortcuts
        .filter(|own| !own.printed)
        .map(|own| own.chord.key);
    keys.any(|key| key.has_sign() && (keyboard.labels)(key).is_none())
}
