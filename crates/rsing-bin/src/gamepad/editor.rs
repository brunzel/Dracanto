//! Controllers use the editor commands directly. The song author's choice of
//! keyboard shortcuts cannot change what a controller does.
use super::{App, AppState, Button, KeyCode, ModifiersState};
use rsing_ui::editor::{help::Step, Command, Mode};
use rsing_ui::i18n::tr;
use rsing_ui::screen_keyboard::ScreenKeyboard;

impl App {
    pub(super) fn pad_editor_text(&self) -> Option<&str> {
        match self.game.state {
            AppState::Editor => self.editor.as_ref()?.for_controller()?.typing_text(),
            AppState::Converter => self.tools.converter.as_ref()?.ui.typing_text(),
            _ => None,
        }
    }

    pub(super) fn pad_editor_typing(&self) -> bool {
        self.game.state == AppState::Editor && self.pad_editor_text().is_some()
    }

    /// The action list always follows the mode of the open editor. In particular
    /// an unfinished BPM must be accepted or cancelled before editing notes.
    pub(super) fn editor_actions(&self) -> Vec<(String, Command)> {
        if self.game.state != AppState::Editor {
            return Vec::new();
        }
        let Some(editor) = self.editor.as_ref().and_then(|s| s.for_controller()) else {
            return Vec::new();
        };
        Command::ALL
            .iter()
            .copied()
            .filter(|&command| command != Command::Open && editor.offers(command))
            .map(|command| {
                let name = match (editor.mode(), command) {
                    (_, Command::Help) => tr("Commands and keys").into(),
                    (Mode::Text | Mode::Bpm(_), Command::Leave) => tr("Cancel").into(),
                    (Mode::Text, Command::EditText) | (Mode::Bpm(_), Command::EditBpm) => {
                        tr("Done").into()
                    }
                    _ => command.help(),
                };
                (name, command)
            })
            .collect()
    }

    pub(super) fn run_editor_action(&mut self, command: Command) {
        self.controller_edit(command, false);
        if matches!(command, Command::EditText | Command::EditBpm) && self.pad_editor_typing() {
            self.open_editor_keyboard();
        }
    }

    fn open_editor_keyboard(&mut self) {
        let editor = self.editor.as_ref().and_then(|s| s.for_controller());
        if editor.is_some_and(|editor| matches!(editor.mode(), Mode::Bpm(_))) {
            self.gamepad.keyboard = Some(ScreenKeyboard::numbers());
        } else {
            self.open_letters();
        }
    }

    /// Return false for the ordinary arrows, confirm and back on the other
    /// screens, including questions about saving a file.
    pub(super) fn pad_editor_button(&mut self, button: Button, repeat: bool) -> bool {
        if self.help.is_some() {
            return false;
        }
        match self.game.state {
            AppState::Converter => self.pad_converter_button(button, repeat),
            AppState::Editor if self.editor_has_help() => {
                if self.editor_commands().is_some() {
                    self.pad_commands(button, repeat);
                } else {
                    self.pad_edit(button, repeat);
                }
                true
            }
            _ => false,
        }
    }

    pub(super) fn converter_meaning(&self, button: Button) -> Option<super::Meaning> {
        use super::Meaning;
        use Button::*;
        let session = self.tools.converter.as_ref()?;
        Some(match button {
            LeftStick | RightStick => Meaning::Letters,
            South | Start if session.ui.writes() => Meaning::Letters,
            West => Meaning::Key(KeyCode::Backspace),
            LeftTrigger => Meaning::Key(KeyCode::PageUp),
            RightTrigger => Meaning::Key(KeyCode::PageDown),
            LeftShoulder => Meaning::Key(KeyCode::Home),
            RightShoulder => Meaning::Key(KeyCode::End),
            _ => return None,
        })
    }

    fn pad_converter_button(&mut self, button: Button, repeat: bool) -> bool {
        match self.converter_meaning(button) {
            Some(super::Meaning::Letters) if !repeat => self.open_letters(),
            Some(super::Meaning::Key(key))
                if !repeat || matches!(button, Button::LeftTrigger | Button::RightTrigger) =>
            {
                self.pad_key(key, None, ModifiersState::empty())
            }
            None => return false,
            _ => {}
        }
        true
    }

    fn pad_edit(&mut self, button: Button, repeat: bool) {
        use Button::*;
        if self
            .editor
            .as_ref()
            .and_then(|s| s.for_controller())
            .is_none()
        {
            // Esc can still interrupt a drag or leave a slow file.
            if button == East && !repeat {
                self.pad_key(KeyCode::Escape, None, ModifiersState::empty());
            }
            return;
        }
        if matches!(button, LeftStick | RightStick) {
            if !repeat {
                if !self.pad_editor_typing() {
                    self.controller_edit(Command::EditText, false);
                }
                self.open_editor_keyboard();
            }
        } else if let Some(command) = self.edit_command(button) {
            self.controller_edit(command, repeat);
        }
    }

    fn edit_command(&self, button: Button) -> Option<Command> {
        use Button::*;
        let session = self.editor.as_ref()?;
        let editor = session.for_controller()?;
        Some(match button {
            Up => Command::PreviousLine,
            Down => Command::NextLine,
            Left => Command::PreviousNote,
            Right => Command::NextNote,
            South if editor.mode() == &Mode::Text => Command::EditText,
            South if matches!(editor.mode(), Mode::Bpm(_)) => Command::EditBpm,
            South => Command::PlayNoteSong,
            East => Command::Leave,
            West => Command::PlayLineSong,
            North => Command::Help,
            Start => Command::Save,
            LeftShoulder => Command::Undo,
            RightShoulder => Command::Redo,
            LeftTrigger if session.video_visible() => Command::VideoGapDown,
            RightTrigger if session.video_visible() => Command::VideoGapUp,
            LeftTrigger => Command::NoteDown,
            RightTrigger => Command::NoteUp,
            LeftStick | RightStick | View => return None,
        })
    }

    /// The editor has a separate, editable key table. Use the same command
    /// mapping as pad_edit, including the triggers when video is visible.
    pub(crate) fn editor_pad_labels(&self) -> Vec<(Command, String)> {
        use rsing_render::PadSign;
        use Button::*;
        let looks = self.guide_looks();
        let mut labels = Vec::new();
        for button in Button::ALL {
            let Some(command) = self.edit_command(button) else {
                continue;
            };
            let arrow = match button {
                Left => "←",
                Right => "→",
                Up => "↑",
                Down => "↓",
                _ => "",
            };
            let label = if arrow.is_empty() {
                super::guide::buttons(&looks, &[super::guide::sign(button)])
            } else {
                format!("{} {arrow}", looks[0].sign(PadSign::Cross))
            };
            labels.push((command, label));
        }
        let typing = if self
            .editor
            .as_ref()
            .and_then(|s| s.for_controller())
            .is_some_and(|editor| matches!(editor.mode(), Mode::Bpm(_)))
        {
            Command::EditBpm
        } else {
            Command::EditText
        };
        if !labels.iter().any(|(own, _)| *own == typing) {
            labels.push((
                typing,
                super::guide::buttons(&looks, &[PadSign::LeftStick, PadSign::RightStick]),
            ));
        }
        let menu = super::guide::buttons(&looks, &[PadSign::View]);
        for (_, command) in self.editor_actions() {
            if !labels.iter().any(|(own, _)| *own == command) {
                labels.push((command, menu.clone()));
            }
        }
        labels
    }

    fn pad_commands(&mut self, button: Button, repeat: bool) {
        use Button::*;
        if self.help_listens() {
            if !repeat || matches!(button, Up | Down | Left | Right) {
                self.pad_shortcut(button);
            }
            return;
        }
        if repeat
            && !matches!(
                button,
                Up | Down | Left | Right | LeftTrigger | RightTrigger
            )
        {
            return;
        }
        let Some(help) = self.editor_commands() else {
            return;
        };
        if help.question() {
            match button {
                South => self.controller_help_step(Step::Accept),
                East | View => self.controller_help_step(Step::Cancel),
                _ => {}
            }
            return;
        }
        let step = match button {
            South => {
                let command = help.to_run();
                self.controller_help_step(Step::Close);
                if let Some(command) = command {
                    self.run_editor_action(command);
                }
                return;
            }
            East | View => Step::Close,
            West => Step::Remove,
            North => Step::Reset,
            Start => Step::ResetAll,
            LeftShoulder => Step::Replace,
            RightShoulder => Step::Add,
            _ => {
                let key = match button {
                    Up => KeyCode::ArrowUp,
                    Down => KeyCode::ArrowDown,
                    Left => KeyCode::ArrowLeft,
                    Right => KeyCode::ArrowRight,
                    LeftTrigger => KeyCode::PageUp,
                    RightTrigger => KeyCode::PageDown,
                    _ => return,
                };
                self.pad_key(key, None, ModifiersState::empty());
                return;
            }
        };
        self.controller_help_step(step);
    }
}
