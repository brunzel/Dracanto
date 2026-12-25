//! Notes that the mouse drags, and the shape of the pointer over them. What a
//! drag does is decided in `rsing_ui::editor`.

use super::*;
use rsing_ui::editor::{Grip, Handle, Hold};
use rsing_ui::pointer::Axis;
use winit::window::CursorIcon;

impl App {
    /// What the pointer can take where it is now, also right after a key: the
    /// next picture shows it.
    fn note_under_pointer(&self) -> Option<Handle> {
        if self.game.state != AppState::Editor {
            return None;
        }
        let now = self.pointer_epoch.elapsed();
        let point = self
            .pointer
            .position
            .filter(|_| self.pointer.visible(now))?;
        let session = self.editor.as_deref()?;
        if session.busy() || session.help.is_some() {
            return None;
        }
        let editor = session.editor().filter(|editor| editor.offers_notes())?;
        Handle::at(editor, session.size.get()?, point)
    }

    /// The left button went down. If that is on a note, the note may follow the
    /// pointer. `scale_factor` is that of the display.
    pub(crate) fn take_note(&mut self, scale_factor: f64) {
        self.let_note_go(false);
        // As for clicks, only what was drawn last counts.
        let drawn = self.hit_screen == Some(AppState::Editor);
        let handle = self.note_under_pointer().filter(|_| drawn);
        let point = self.pointer.position;
        if let (Some(session), Some(handle), Some(point)) = (&mut self.editor, handle, point) {
            session.held = None;
            session.hold = Some(Hold::new(handle, point, scale_factor));
        }
    }

    /// The pointer moved. The note follows in the next frame: a mouse reports
    /// more often than anybody can see.
    pub(crate) fn pull_note(&mut self, point: [f32; 2]) {
        let Some(session) = &mut self.editor else {
            return;
        };
        let begins = |hold: &mut Hold| hold.move_to(point).then_some(hold.place());
        let Some(place) = session.hold.as_mut().and_then(begins) else {
            return;
        };
        if session.busy() {
            session.hold = None;
            return;
        }
        session.clicks.forget();
        session.still = None;
        // Its release is no click any more.
        self.pointer.press(None);
        self.hit_screen = None;
        self.run_editor_command(|editor, _| {
            let effects = editor.select(place);
            editor.begin_drag();
            effects
        });
    }

    /// Bring the note to the pointer.
    pub(super) fn move_note(&mut self, now: Duration) {
        let hold = self.editor.as_mut().and_then(|s| s.hold.as_mut());
        let Some((command, times)) = hold.and_then(|hold| hold.wanted(now)) else {
            return;
        };
        self.run_editor_command(|editor, _| editor.drag(command, times));
    }

    /// The left button came up.
    pub(crate) fn drop_note(&mut self) {
        self.move_note(self.pointer_epoch.elapsed());
        if self.let_note_go(true) {
            // The next picture has other places for the notes.
            self.hit_screen = None;
        }
    }

    /// Nothing follows the pointer any more. A note that was dragged stays where
    /// it is, or it goes back. Returns whether there was one.
    pub(crate) fn let_note_go(&mut self, stays: bool) -> bool {
        self.editor
            .as_mut()
            .is_some_and(|session| session.let_note_go(stays))
    }

    /// The window has a new size, and every note another place.
    pub(crate) fn forget_note_places(&mut self) {
        self.let_note_go(false);
        if let Some(session) = &self.editor {
            session.size.set(None);
        }
    }

    /// The pointer says what a drag would do.
    pub(crate) fn note_cursor(&self) -> Option<CursorIcon> {
        let hold = self.editor.as_ref().and_then(|session| session.hold);
        if let Some(axis) = hold.and_then(|hold| hold.axis()) {
            return Some(match axis {
                Axis::Horizontal => CursorIcon::EwResize,
                Axis::Vertical => CursorIcon::NsResize,
            });
        }
        let grip = hold.map(|hold| hold.grip());
        let grip = grip.or_else(|| Some(self.note_under_pointer()?.grip))?;
        Some(match grip {
            Grip::Start | Grip::End => CursorIcon::EwResize,
            Grip::Whole if hold.is_some() => CursorIcon::Grabbing,
            Grip::Whole => CursorIcon::Grab,
        })
    }

    /// What the picture shows of it.
    pub(super) fn grip(&self) -> Option<(Place, Grip)> {
        let hold = self.editor.as_ref().and_then(|session| session.hold);
        if let Some(hold) = hold {
            return Some((hold.place(), hold.grip()));
        }
        let handle = self.note_under_pointer()?;
        Some((handle.place, handle.grip))
    }
}

impl Session {
    pub(super) fn let_note_go(&mut self, stays: bool) -> bool {
        self.hold = None;
        let Some(editor) = self.editor_mut().filter(|editor| editor.dragging()) else {
            return false;
        };
        if stays {
            editor.end_drag();
        } else {
            editor.cancel_drag();
        }
        true
    }
}

#[cfg(test)]
impl Session {
    /// The mouse on a note, for a picture. It has dragged it `way`, in parts of
    /// the screen.
    pub fn show_grip(&mut self, place: Place, grip: Grip, way: Option<[f32; 2]>, size: (f32, f32)) {
        let point = |editor: &Editor| grip_point(editor, size, place, grip);
        self.grip = self
            .editor()
            .filter(|editor| place != Place::default() && point(editor).is_some())
            .map(|_| (place, grip));
        let Some([x, y]) = way else { return };
        let editor = self.editor_mut().unwrap();
        let from = point(editor).unwrap();
        let handle = Handle::at(editor, size, from).unwrap();
        let mut hold = Hold::new(handle, from, 1.0);
        hold.move_to([from[0] + x * size.0, from[1] + y * size.1]);
        let (command, times) = hold.wanted(Duration::ZERO).expect("far enough");
        editor.select(place);
        editor.begin_drag();
        editor.drag(command, times);
        self.grip = Some((place, hold.grip()));
        self.hold = Some(hold);
    }
}

/// A point where the pointer takes this part of a note: the middle of the
/// longest row of such points.
#[cfg(test)]
pub(super) fn grip_point(
    editor: &Editor,
    size: (f32, f32),
    place: Place,
    grip: Grip,
) -> Option<[f32; 2]> {
    let layout =
        rsing_ui::editor::layout::EditorLayout::new(size.0, size.1, editor.doc().is_duet());
    let staff = layout.voices().nth(place.voice)?.staff;
    // Larger steps in larger pictures: the search must not hold up the film.
    let step = (size.0 as i32 / 960).max(1);
    let mut best: Option<(i32, [f32; 2])> = None;
    for y in (staff.y as i32..staff.bottom() as i32).step_by(3 * step as usize) {
        let mut row = 0;
        for x in (0..size.0 as i32).step_by(step as usize) {
            let point = [x as f32, y as f32];
            let handle = Handle::at(editor, size, point);
            row = match handle {
                Some(handle) if (handle.place, handle.grip) == (place, grip) => row + 1,
                _ => 0,
            };
            if best.is_none_or(|(long, _)| row > long) && row > 0 {
                best = Some((row, [(x - row * step / 2) as f32, point[1]]));
            }
        }
    }
    best.map(|(_, point)| point)
}
