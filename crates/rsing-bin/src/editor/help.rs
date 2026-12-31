//! The help of the editor: its keys and clicks, and the file with the keys that
//! the player chose. What they do is decided in `rsing_ui::editor::help`.

use super::*;
use rsing_ui::editor::help::{self, HelpView, Keyboard, Outcome, Target};
use rsing_ui::editor::Help;
use rsing_ui::scroll_bar::Grab;

const MAC: bool = cfg!(target_os = "macos");

/// The help while it is open.
pub(crate) struct Open {
    pub(super) help: Help,
    clicks: Clicks<Target>,
}

impl Setup {
    /// Keep the player's keys. Returns why that did not work.
    pub(super) fn store_shortcuts(&self) -> Option<String> {
        let path = self.shortcuts.as_ref()?;
        let shortcuts = self.keymap.stored().into_iter().collect();
        let error = rsing_library::save_shortcuts(&shortcuts, path).err()?;
        eprintln!("[rsing] editor: {}: {error}", path.display());
        Some(error.to_string())
    }
}

impl App {
    /// Show it where it was left. The player may have changed the keyboard since
    /// the last time.
    pub(super) fn open_help(&mut self) {
        let pads = self.editor_pad_labels();
        let setup = &mut self.editor_setup;
        setup.labels.read_keyboard();
        let Some(session) = &mut self.editor else {
            return;
        };
        session.held = None;
        session.pressed = None;
        session.composing = false;
        let Some(editor) = session.editor() else {
            return;
        };
        session.help = Some(Box::new(Open {
            help: Help::new(setup.helped.unwrap_or(Edit::Help))
                .with_editor(editor)
                .with_buttons(pads),
            clicks: Clicks::default(),
        }));
    }

    /// Whether F1 belongs to the keys of the editor. Its questions, and a song
    /// that is not open yet, have the page of the game instead.
    pub(crate) fn editor_has_help(&self) -> bool {
        let session = self.editor.as_ref();
        self.game.state == AppState::Editor
            && session.is_some_and(|session| session.editor().is_some())
    }

    /// Whether the next press becomes a shortcut, whatever it means elsewhere.
    pub(crate) fn help_listens(&self) -> bool {
        let session = self.editor.as_ref();
        self.game.state == AppState::Editor
            && session.is_some_and(|session| {
                let open = session.help.as_ref();
                open.is_some_and(|open| open.help.listens())
            })
    }

    /// A key press while the help is open. `press` is empty for a key that the
    /// editor does not know or that belongs to the system.
    pub(super) fn help_key(&mut self, code: KeyCode, press: Option<Press>) {
        // The full screen of macOS would come first in the editor, also with
        // Ctrl held. F11 is refused with a better reason.
        let press = press.filter(|_| !(MAC && self.is_fullscreen_toggle(code)));
        let Some(press) = press else {
            // Ctrl and Shift are the beginning of a shortcut.
            if !keys::is_modifier(code) {
                self.help_unusable();
            }
            return;
        };
        let moved = self.help_press(press);
        if let Some(session) = &mut self.editor {
            // Only a step through the list goes on while the key is held.
            session.pressed = moved.then_some((code, press));
        }
    }

    /// The player pressed a key that no shortcut can have.
    pub(super) fn help_unusable(&mut self) {
        let now = self.pointer_epoch.elapsed();
        if let Some(open) = self.editor.as_mut().and_then(|s| s.help.as_mut()) {
            open.help.unusable(now);
        }
    }

    /// Returns whether the press went through the list.
    pub(super) fn help_press(&mut self, press: Press) -> bool {
        self.in_help(|help, now, keymap, keyboard| help.key(press, now, keymap, keyboard))
    }

    pub(crate) fn help_click(&mut self, target: Target) {
        self.in_help_open(|open, now, keymap, keyboard| {
            let double = open.clicks.click(target, now);
            open.help.click(target, double, now, keymap, keyboard)
        });
    }

    pub(crate) fn editor_commands(&self) -> Option<&Help> {
        Some(&self.editor.as_ref()?.help.as_ref()?.help)
    }

    pub(crate) fn controller_help_step(&mut self, step: help::Step) {
        self.help_click(Target::Button(step));
    }

    /// The same conflict checks and persistence as for a shortcut typed on a
    /// keyboard. Only an explicit confirmation submits the proposed chord.
    pub(crate) fn pad_shortcut(&mut self, button: rsing_platform::gamepad::Button) {
        use rsing_platform::gamepad::Button::*;
        self.in_help(|help, now, keymap, keyboard| {
            if matches!(button, East | View) {
                return help.click(
                    Target::Button(help::Step::Cancel),
                    false,
                    now,
                    keymap,
                    keyboard,
                );
            }
            let chord = help.choose_chord(|chord| match button {
                Left | Right | Up | Down => {
                    let by = match button {
                        Left => -1,
                        Right => 1,
                        Up => -10,
                        _ => 10,
                    };
                    let at = (chord.key as i32 + by).rem_euclid(Key::ALL.len() as i32);
                    chord.key = Key::ALL[at as usize];
                }
                West => chord.shift = !chord.shift,
                North => chord.ctrl = !chord.ctrl,
                RightShoulder => chord.alt = !chord.alt,
                _ => {}
            });
            if button != South {
                return Outcome::Nothing;
            }
            let press = Press {
                label: (keyboard.labels)(chord.key),
                ..Press::new(chord)
            };
            help.key(press, now, keymap, keyboard)
        });
    }

    /// Returns whether the wheel belongs to the help.
    pub(super) fn help_wheel(&mut self, steps: i32) -> bool {
        let open = self.editor.as_mut().and_then(|s| s.help.as_mut());
        let Some(open) = open else { return false };
        open.help.scroll(steps);
        open.clicks.forget();
        true
    }

    /// The mouse takes the bar beside the commands.
    pub(crate) fn grab_commands(&mut self, track: rsing_render::Rect, y: f32) -> Option<Grab> {
        let open = self.editor.as_mut()?.help.as_mut()?;
        open.clicks.forget();
        open.help.grab(track, y)
    }

    pub(crate) fn drag_commands(&mut self, grab: Grab, y: f32) {
        if let Some(open) = self.editor.as_mut().and_then(|s| s.help.as_mut()) {
            open.help.drag(grab, y);
        }
    }

    fn in_help(
        &mut self,
        act: impl FnOnce(&mut Help, Duration, &mut Keymap, Keyboard) -> Outcome,
    ) -> bool {
        self.in_help_open(|open, now, keymap, keyboard| act(&mut open.help, now, keymap, keyboard))
    }

    fn in_help_open(
        &mut self,
        act: impl FnOnce(&mut Open, Duration, &mut Keymap, Keyboard) -> Outcome,
    ) -> bool {
        let now = self.pointer_epoch.elapsed();
        let Some(session) = &mut self.editor else {
            return false;
        };
        let Some(open) = &mut session.help else {
            return false;
        };
        let setup = &mut self.editor_setup;
        let labels = |key| setup.labels.of(key);
        let keyboard = Keyboard {
            labels: &labels,
            mac: keys::has_command(),
        };
        let outcome = act(open, now, &mut setup.keymap, keyboard);
        match outcome {
            Outcome::Nothing | Outcome::Moved => {}
            Outcome::Changed => {
                if let Some(reason) = setup.store_shortcuts() {
                    open.help.not_saved(reason);
                }
            }
            Outcome::Closed => {
                setup.helped = Some(open.help.selected());
                session.help = None;
            }
        }
        outcome == Outcome::Moved
    }
}

/// The help over the editor.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    open: &Open,
    setup: &Setup,
    now: Duration,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let labels = |key| setup.labels.of(key);
    let view = HelpView {
        help: &open.help,
        keymap: &setup.keymap,
        keyboard: Keyboard {
            labels: &labels,
            mac: keys::has_command(),
        },
        now,
    };
    help::draw(&view, gpu, text, list, w, h, hits);
}
