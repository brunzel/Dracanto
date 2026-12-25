//! A note in the hand of the mouse. A drag is said in commands, as if their key
//! were pressed once for every beat or semitone, so it can do nothing that the
//! keys cannot do.

use std::time::Duration;

use super::layout::{EditorLayout, Staff};
use super::{Command, Cursor, Editor, Place};
use crate::pointer::{Axis, Drag};

/// At the edge of the screen a drag goes on in the time of a held key.
const REPEAT: Duration = Duration::from_millis(125);

/// What the pointer takes of a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Grip {
    Whole,
    Start,
    End,
}

impl Grip {
    /// What a step to the left and one to the right do, or one down and one up.
    /// The pitch belongs to the whole note, wherever it is taken.
    pub fn commands(self, axis: Axis) -> [Command; 2] {
        use Command::*;
        match (axis, self) {
            (Axis::Vertical, _) => [NoteDown, NoteUp],
            (Axis::Horizontal, Grip::Whole) => [NoteLeft, NoteRight],
            (Axis::Horizontal, Grip::Start) => [StartLeft, StartRight],
            (Axis::Horizontal, Grip::End) => [EndLeft, EndRight],
        }
    }
}

/// What the pointer can take at some place of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handle {
    pub place: Place,
    pub grip: Grip,
    /// The picture of the line in which it was found.
    staff: Staff,
}

impl Handle {
    /// `size` is that of the whole screen, as for [`draw`](super::draw::draw).
    pub fn at(editor: &Editor, size: (f32, f32), point: [f32; 2]) -> Option<Self> {
        let doc = editor.doc();
        let layout = EditorLayout::new(size.0, size.1, doc.is_duet());
        let mut voices = layout.voices().enumerate();
        voices.find_map(|(voice, fields)| {
            let cursor = editor.cursor(voice);
            let line = &doc.voices[voice].lines[cursor.line];
            let staff = Staff::new(line, fields.staff, layout.scale);
            let (note, grip) = staff.grip(line, cursor.note, point)?;
            let cursor = Cursor { note, ..cursor };
            let place = Place { voice, cursor };
            Some(Self { place, grip, staff })
        })
    }
}

/// A note that the mouse holds, from the press to the release.
#[derive(Clone, Copy, Debug)]
pub struct Hold {
    handle: Handle,
    drag: Drag,
    /// Beats that came while the pointer waited at the edge of the screen. The
    /// note and the picture have gone on by them.
    beyond: i64,
    next: Option<Duration>,
}

impl Hold {
    /// The button went down on a note.
    pub fn new(handle: Handle, point: [f32; 2], scale_factor: f64) -> Self {
        Self {
            handle,
            drag: Drag::new(point, scale_factor),
            beyond: 0,
            next: None,
        }
    }

    pub fn place(&self) -> Place {
        self.handle.place
    }

    /// The part of the note that follows the pointer.
    pub fn grip(&self) -> Grip {
        match self.drag.axis() {
            Some(Axis::Vertical) => Grip::Whole,
            _ => self.handle.grip,
        }
    }

    /// `None` while it is still a click.
    pub fn axis(&self) -> Option<Axis> {
        self.drag.axis()
    }

    /// The pointer moved. Returns whether the click has become a drag now.
    pub fn move_to(&mut self, point: [f32; 2]) -> bool {
        self.drag.move_to(point)
    }

    /// The command that the drag stands for, and how often its key would have to
    /// be pressed. Ask again in every frame: at the edge of the screen, where the
    /// pointer cannot go on, the note does.
    pub fn wanted(&mut self, now: Duration) -> Option<(Command, u64)> {
        let axis = self.drag.axis()?;
        let ([x, y], staff) = (self.drag.way(), self.handle.staff);
        let steps = match axis {
            Axis::Horizontal => {
                self.go_on(now);
                (x / staff.beat()).round() as i64 + self.beyond
            }
            Axis::Vertical => (-y / staff.semitone()).round() as i64,
        };
        let [less, more] = self.handle.grip.commands(axis);
        let command = if steps < 0 { less } else { more };
        Some((command, steps.unsigned_abs()))
    }

    fn go_on(&mut self, now: Duration) {
        let by = self.handle.staff.beyond(self.drag.at()[0]);
        // An end that is pulled towards the other one goes on only to where the
        // picture came from. Further there is nothing for it.
        let goes = match self.grip() {
            Grip::Whole => true,
            Grip::Start => by < 0 || self.beyond < 0,
            Grip::End => by > 0 || self.beyond > 0,
        };
        if by == 0 || !goes {
            self.next = None;
            return;
        }
        if now >= *self.next.get_or_insert(now + REPEAT) {
            self.beyond += by;
            self.next = Some(now + REPEAT);
        }
    }

    /// The picture of the line while the note is dragged. The other notes keep
    /// their places, or the pointer would lose the one that it holds. Only when
    /// that one leaves the field, everything moves along with it. What went by
    /// at the edge of the screen stays away until the pointer brings it back.
    pub fn staff(&self, editor: &Editor) -> Option<Staff> {
        self.drag.axis()?;
        let Place { voice, cursor } = self.handle.place;
        let line = editor.doc().voices.get(voice)?.lines.get(cursor.line)?;
        let note = line.notes.get(cursor.note)?;
        let picture = self.handle.staff.moved(self.beyond);
        Some(picture.showing(note, self.grip()))
    }
}
