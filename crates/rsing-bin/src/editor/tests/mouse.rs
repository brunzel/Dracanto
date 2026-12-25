//! The mouse in the whole program: dragging, the buttons beside the numbers and
//! those at the bottom. No picture is needed for that, only its size.

use super::*;
use rsing_ui::editor::layout::{EditorLayout, Staff};
use rsing_ui::pointer::HitRegion;
use winit::event::MouseButton::{Left, Right};
use winit::window::CursorIcon;

const SIZE: (f32, f32) = (1280.0, 720.0);
const NONE: ModifiersState = ModifiersState::empty();
const SHIFT: ModifiersState = ModifiersState::SHIFT;
const CTRL: ModifiersState = ModifiersState::CONTROL;
const ALT: ModifiersState = ModifiersState::ALT;

/// The buttons beside the numbers, and the keys that they stand for.
pub(super) const STEPS: [(Edit, KeyCode); 6] = [
    (Edit::BpmDown, KeyCode::Minus),
    (Edit::BpmUp, KeyCode::Equal),
    (Edit::GapDown, KeyCode::Digit9),
    (Edit::GapUp, KeyCode::Digit0),
    (Edit::VideoGapDown, KeyCode::Digit7),
    (Edit::VideoGapUp, KeyCode::Digit8),
];

impl Home {
    /// As if the picture had just been drawn.
    fn drawn(&mut self) {
        self.app.update_editor();
        self.app.hit_screen = Some(self.app.game.state);
        self.session().size.set(Some(SIZE));
    }

    fn session_mut(&mut self) -> &mut Session {
        self.app.editor.as_deref_mut().unwrap()
    }

    fn song(&self) -> String {
        String::from_utf8(self.editor().bytes()).unwrap()
    }

    /// The button goes down on a part of a note. Returns where that is.
    fn take(&mut self, place: Place, grip: Grip) -> [f32; 2] {
        self.drawn();
        let point = drag::grip_point(self.editor(), SIZE, place, grip).unwrap();
        self.app.mouse_move(point);
        self.app.mouse_button(Left, true);
        point
    }

    /// Width of a beat and height of a semitone in the line at the cursor of a
    /// voice.
    fn steps(&self, voice: usize) -> [f32; 2] {
        let (editor, doc) = (self.editor(), self.editor().doc());
        let layout = EditorLayout::new(SIZE.0, SIZE.1, doc.is_duet());
        let line = &doc.voices[voice].lines[editor.cursor(voice).line];
        let fields = layout.voices().nth(voice).unwrap();
        let staff = Staff::new(line, fields.staff, layout.scale);
        [staff.beat(), staff.semitone()]
    }

    /// Take a note and move it, in beats and semitones. The button stays down.
    fn drag(&mut self, place: Place, grip: Grip, [beats, semitones]: [f32; 2]) -> [f32; 2] {
        let [x, y] = self.take(place, grip);
        let [beat, semitone] = self.steps(place.voice);
        let to = [x + beats * beat, y - semitones * semitone];
        self.app.mouse_move(to);
        self.app.update_editor();
        to
    }
}

#[test]
fn a_note_is_dragged_like_with_its_keys() {
    use KeyCode::*;
    let mut home = home(&[("one", CHART)]);
    home.open();
    for (grip, way, held, code) in [
        (Grip::Whole, [3.0, 1.4], SHIFT, ArrowRight),
        (Grip::Whole, [-3.0, 0.0], SHIFT, ArrowLeft),
        (Grip::Start, [-3.0, -1.0], CTRL, ArrowLeft),
        (Grip::Start, [3.0, 0.0], CTRL, ArrowRight),
        (Grip::End, [3.0, 0.0], ALT, ArrowRight),
        (Grip::End, [-3.0, 0.0], ALT, ArrowLeft),
        (Grip::Whole, [0.1, 3.0], CTRL, ArrowUp),
        (Grip::Start, [0.0, -3.0], CTRL, ArrowDown),
    ] {
        home.key(ArrowRight);
        let to = home.drag(at(0, 2), grip, way);
        // The drag selects its note, wherever the cursor was.
        assert_eq!(home.cursor(), (0, 2));
        assert!(home.editor().dragging());
        // What lies under the pointer now is not clicked.
        home.drawn();
        let other = Action::Editor(Target::Note(at(0, 0)));
        let under = Rect::new(to[0] - 9.0, to[1] - 9.0, 18.0, 18.0);
        home.app.hit_regions = vec![HitRegion::new(under, other)];
        home.app.mouse_button(Left, false);
        home.app.hit_regions.clear();
        assert_eq!(home.cursor(), (0, 2));
        assert!(!home.editor().dragging() && home.session().hold.is_none());

        let dragged = home.song();
        assert_ne!(dragged, CHART, "{grip:?} {way:?}");
        home.ctrl(KeyZ);
        assert_eq!(home.song(), CHART, "one step");
        for _ in 0..3 {
            home.press(held, code, None);
        }
        assert_eq!(home.song(), dragged, "{grip:?} {way:?}");
        for _ in 0..3 {
            home.ctrl(KeyZ);
        }
    }
}

/// Also if the button comes up before the next picture.
#[test]
fn a_quick_drag_is_whole_and_no_click() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    let [x, y] = home.take(at(0, 2), Grip::Whole);
    // The same thing is under the pointer from the beginning to the end.
    let line = Action::Editor(Target::Line { voice: 0, line: 2 });
    let screen = Rect::new(0.0, 0.0, SIZE.0, SIZE.1);
    let everywhere = [HitRegion::new(screen, line)];
    home.app.hit_regions = everywhere.to_vec();
    home.app.mouse_button(Left, true);
    let beat = home.steps(0)[0];
    home.app.mouse_move([x + 2.0 * beat, y]);
    home.app.hit_screen = Some(AppState::Editor);
    home.app.hit_regions = everywhere.to_vec();
    home.app.mouse_button(Left, false);
    assert_eq!(home.cursor(), (0, 2));
    assert!(home.song().contains("* 10 6 4 light"));
}

#[test]
fn a_hand_that_shakes_only_clicks() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    for grip in [Grip::Whole, Grip::Start, Grip::End] {
        home.app
            .mouse_action(Action::Editor(Target::Note(at(0, 0))));
        let [x, y] = home.take(at(0, 2), grip);
        let note = Action::Editor(Target::Note(at(0, 2)));
        let bar = Rect::new(x - 20.0, y - 20.0, 40.0, 40.0);
        home.app.hit_regions = vec![HitRegion::new(bar, note)];
        home.app.pointer.press(Some(note));
        for way in [[2.0, 1.0], [-3.0, 0.0], [0.0, 3.9]] {
            home.app.mouse_move([x + way[0], y + way[1]]);
            home.app.update_editor();
            assert!(!home.editor().dragging());
        }
        assert_eq!(home.cursor(), (0, 0));
        home.app.mouse_button(Left, false);
        assert_eq!(home.cursor(), (0, 2), "{grip:?}");
        assert!(!home.editor().unsaved());
    }
}

#[test]
fn whatever_comes_in_between_puts_the_note_back() {
    type End = fn(&mut Home);
    let ends: [(&str, End); 7] = [
        ("Esc", |home| home.key(KeyCode::Escape)),
        ("the right button", |home| {
            home.app.mouse_button(Right, true);
            home.app.mouse_button(Right, false);
        }),
        ("another window", |home| home.app.release_editor_keys()),
        ("a question", |home| {
            home.app.ask_in_editor(Question::Leave);
            assert_eq!(home.app.game.state, AppState::ConfirmEditor);
            home.key(KeyCode::Escape);
        }),
        ("a new size", |home| home.app.window_resized()),
        ("another screen", |home| {
            // As when the program wants to quit and cannot yet.
            home.app.game.state = AppState::Results;
            home.app.update_editor();
            assert!(!home.editor().dragging() && home.song() == CHART);
            home.app.game.state = AppState::Editor;
        }),
        ("a lost release", |home| {
            home.app.mouse_move([3.0, 3.0]);
            home.app.mouse_button(Left, true);
        }),
    ];
    let mut home = home(&[("one", CHART)]);
    home.open();
    for (what, end) in ends {
        home.key(KeyCode::KeyG);
        home.ctrl(KeyCode::KeyZ);
        let [x, y] = home.drag(at(0, 1), Grip::Whole, [5.0, 0.0]);
        assert_ne!(home.song(), CHART);
        end(&mut home);
        assert_eq!(home.app.game.state, AppState::Editor, "{what}");
        assert_eq!(
            (home.song(), home.cursor()),
            (CHART.into(), (0, 1)),
            "{what}"
        );
        // The button is still down, but it holds nothing any more.
        home.app.mouse_move([x + 90.0, y + 90.0]);
        home.app.update_editor();
        home.app.mouse_button(Left, false);
        assert_eq!(home.song(), CHART, "{what}");
        assert!(!home.editor().unsaved() && !home.editor().dragging());
        // What was undone before is not lost.
        home.ctrl(KeyCode::KeyY);
        assert!(home.song().contains("* 0 4 0 Drag") || home.song().contains("* 4 4 2 on"));
        home.ctrl(KeyCode::KeyZ);
    }
}

/// Between two clicks, a drag means that the second one is no double click.
#[test]
fn a_drag_between_two_clicks_plays_nothing() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.wait("audio", |app| app.editor.as_ref().unwrap().song.is_none());
    let note = Action::Editor(Target::Note(at(0, 1)));
    home.drawn();
    // Looking for the place takes longer than a double click may.
    let [x, y] = drag::grip_point(home.editor(), SIZE, at(0, 1), Grip::Whole).unwrap();
    for dragged in [true, false] {
        let started = Instant::now();
        home.app.mouse_action(note);
        if dragged {
            home.app.mouse_move([x, y]);
            home.app.hit_screen = Some(AppState::Editor);
            home.app.mouse_button(Left, true);
            home.app.mouse_move([x + 9.0, y]);
            assert!(home.editor().dragging());
            home.app.mouse_button(Left, false);
        }
        home.app.mouse_action(note);
        // A computer that is busy with something else proves nothing.
        if started.elapsed() < DOUBLE_CLICK {
            assert_eq!(home.editor().playing().is_none(), dragged);
        }
        home.session_mut().clicks.forget();
    }
}

#[test]
fn the_end_of_the_program_puts_the_note_back() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.drag(at(0, 1), Grip::Whole, [4.0, 0.0]);
    assert_ne!(home.song(), CHART);
    home.app.finish_editor();
    assert_eq!(home.song(), CHART);
    assert!(!home.editor().dragging() && !home.editor().unsaved());
    assert_eq!((home.copy_count(), home.read("one")), (0, CHART.into()));
}

#[test]
fn a_drag_may_leave_the_window() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    let [_, y] = home.drag(at(0, 2), Grip::Whole, [2.0, 0.0]);
    let inside = home.song();
    home.app.pointer_left();
    home.app.update_editor();
    assert!(home.editor().dragging());
    assert_eq!(home.song(), inside);
    home.app.mouse_move([SIZE.0 + 300.0, y]);
    home.app.update_editor();
    let outside = home.song();
    assert_ne!(outside, inside);
    // Released out there, without another picture before.
    home.app.pointer_left();
    home.app.mouse_button(Left, false);
    assert!(!home.editor().dragging());
    assert_eq!(home.song(), outside);
    home.ctrl(KeyCode::KeyZ);
    assert_eq!(home.song(), CHART);
}

/// The chart that is on its way would throw the drag away.
#[test]
fn nothing_is_dragged_while_the_file_is_read_again() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    let [x, y] = home.take(at(0, 1), Grip::Whole);
    assert!(home.session().hold.is_some() && home.session().grip.is_none());
    home.session_mut().reloading = true;
    home.app.mouse_move([x + 90.0, y]);
    home.app.update_editor();
    assert!(!home.editor().dragging() && home.session().hold.is_none());
    home.app.mouse_button(Left, false);
    // Nor does the note offer itself.
    home.app.mouse_move([x, y]);
    home.app.hit_screen = Some(AppState::Editor);
    assert_eq!(home.app.note_cursor(), None);
    home.app.mouse_button(Left, true);
    assert!(home.session().hold.is_none());
    home.app.mouse_button(Left, false);
    assert_eq!(home.song(), CHART);
}

/// On a display with small pixels, a hand slips over more of them.
#[test]
fn the_scale_of_the_display_reaches_the_drag() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    for (scale_factor, drags) in [(1.0, true), (2.0, false)] {
        let [x, y] = home.take(at(0, 2), Grip::Whole);
        home.app.take_note(scale_factor);
        home.app.mouse_move([x + 6.0, y]);
        assert_eq!(home.editor().dragging(), drags, "{scale_factor}");
        home.app.mouse_button(Left, false);
    }
}

/// A key makes a new picture, and the note under the pointer is still marked in
/// it. But as long as it is not there, a press takes nothing.
#[test]
fn the_mark_at_the_end_of_a_note_does_not_flicker() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.drawn();
    let point = drag::grip_point(home.editor(), SIZE, at(0, 0), Grip::End).unwrap();
    home.app.mouse_move(point);
    let mark = Some((at(0, 0), Grip::End));
    home.drawn();
    assert_eq!(home.session().grip, mark);
    type Event = fn(&mut Home);
    let events: [Event; 3] = [
        |home| home.key(KeyCode::KeyG),
        |home| {
            home.app
                .mouse_action(Action::Editor(Target::Note(at(0, 0))))
        },
        |home| home.app.mouse_action(Action::EditorCommand(Edit::Undo)),
    ];
    for event in events {
        event(&mut home);
        assert_eq!(home.app.hit_screen, None);
        home.app.update_editor();
        assert_eq!(home.session().grip, mark);
        assert_eq!(home.app.note_cursor(), Some(CursorIcon::EwResize));
        home.app.mouse_button(Left, true);
        assert!(home.session().hold.is_none());
        home.app.mouse_button(Left, false);
        home.drawn();
    }
    // After a change of the size nobody knows where the notes will be.
    home.app.window_resized();
    home.app.update_editor();
    assert_eq!(home.session().grip, None);
}

#[test]
fn the_keyboard_and_the_wheel_wait_for_the_mouse() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.drag(at(0, 1), Grip::End, [2.0, 0.0]);
    let dragged = home.song();
    home.press(NONE, KeyCode::KeyG, Some('g'));
    home.press(NONE, KeyCode::KeyS, Some('s'));
    home.press(NONE, KeyCode::ArrowDown, None);
    home.app.editor_wheel(1);
    assert_eq!((home.song(), home.cursor()), (dragged.clone(), (0, 1)));
    assert!(home.session().saves.is_empty());
    // Nor does a key that stays down begin afterwards.
    home.app.keyboard(KeyCode::ArrowRight, None);
    home.app.mouse_button(Left, false);
    let later = home.app.pointer_epoch.elapsed() + Duration::from_secs(1);
    home.app.repeat_editor_key(later);
    home.app.key_up(KeyCode::ArrowRight);
    assert_eq!((home.song(), home.cursor()), (dragged, (0, 1)));
    home.ctrl(KeyCode::KeyZ);
    // Before the note moves, a key wins, and the button holds nothing more.
    let [x, y] = home.take(at(0, 1), Grip::Whole);
    home.key(KeyCode::ArrowDown);
    home.app.mouse_move([x + 90.0, y]);
    home.app.update_editor();
    assert_eq!((home.song(), home.cursor()), (CHART.into(), (1, 0)));
    home.app.mouse_button(Left, false);
    // The wheel turns the line away as well.
    let [x, y] = home.take(at(1, 1), Grip::Whole);
    home.app.editor_wheel(-1);
    home.app.mouse_move([x + 90.0, y]);
    home.app.update_editor();
    assert_eq!((home.song(), home.cursor().0), (CHART.into(), 0));
}

#[test]
fn a_copy_for_a_crash_waits_until_the_note_is_let_go() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.drag(at(0, 1), Grip::Whole, [4.0, 0.0]);
    for _ in 0..20 {
        home.app.update_editor();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(home.copy_count(), 0);
    home.app.mouse_button(Left, false);
    let deadline = Instant::now() + Duration::from_secs(10);
    while home.copy_count() == 0 {
        assert!(Instant::now() < deadline);
        home.app.update_editor();
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_drag_goes_on_at_the_edge_without_any_movement() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    let [_, y] = home.take(at(0, 2), Grip::Whole);
    home.app.mouse_move([SIZE.0 - 1.0, y]);
    home.app.update_editor();
    let start = |home: &Home| home.editor().doc().voices[0].lines[0].notes[2].start;
    let first = start(&home);
    let deadline = Instant::now() + Duration::from_secs(10);
    while start(&home) < first + 3 {
        assert!(Instant::now() < deadline);
        home.app.update_editor();
        std::thread::sleep(Duration::from_millis(5));
    }
    home.app.mouse_button(Left, false);
    let last = start(&home);
    std::thread::sleep(Duration::from_millis(150));
    home.app.update_editor();
    assert_eq!(start(&home), last);
}

#[test]
fn the_pointer_shows_what_it_would_do() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.drawn();
    let over = |home: &mut Home, grip| {
        home.drawn();
        let point = drag::grip_point(home.editor(), SIZE, at(0, 2), grip).unwrap();
        home.app.mouse_move(point);
        home.app.note_cursor()
    };
    assert_eq!(over(&mut home, Grip::Whole), Some(CursorIcon::Grab));
    assert_eq!(over(&mut home, Grip::Start), Some(CursorIcon::EwResize));
    assert_eq!(over(&mut home, Grip::End), Some(CursorIcon::EwResize));
    home.app.mouse_move([3.0, 3.0]);
    assert_eq!(home.app.note_cursor(), None);
    home.take(at(0, 2), Grip::Whole);
    assert_eq!(home.app.note_cursor(), Some(CursorIcon::Grabbing));
    home.app.mouse_button(Left, false);
    home.drag(at(0, 2), Grip::Whole, [2.0, 0.0]);
    assert_eq!(home.app.note_cursor(), Some(CursorIcon::EwResize));
    home.app.mouse_button(Left, false);
    home.drag(at(0, 2), Grip::End, [0.0, 2.0]);
    assert_eq!(home.app.note_cursor(), Some(CursorIcon::NsResize));
    home.app.mouse_button(Left, false);
    // Nothing behind the help or a question can be taken.
    home.app.mouse_action(Action::EditorCommand(Edit::Help));
    assert_eq!(over(&mut home, Grip::Whole), None);
    home.app.mouse_button(Left, true);
    assert!(home.session().hold.is_none());
    home.key(KeyCode::Escape);
    home.app.ask_in_editor(Question::Leave);
    assert_eq!(over(&mut home, Grip::Whole), None);
}

/// Also with all modifiers that make no sense there.
#[test]
fn the_buttons_beside_the_numbers_do_what_their_keys_do() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    let mut changed = 0;
    for (command, code) in STEPS {
        for held in [
            NONE,
            SHIFT,
            CTRL,
            ALT,
            SHIFT | CTRL,
            SHIFT | ALT,
            CTRL | ALT,
        ] {
            home.app.modifiers = held;
            home.app.mouse_action(Action::EditorStep(command));
            home.app.modifiers = NONE;
            let clicked = home.song();
            home.ctrl(KeyCode::KeyZ);
            assert_eq!(home.song(), CHART);
            home.press(held, code, None);
            assert_eq!(clicked, home.song(), "{command:?} {held:?}");
            changed += usize::from(clicked != CHART);
            home.ctrl(KeyCode::KeyZ);
        }
    }
    // Three sizes for BPM and VideoGap, two for the GAP, up and down.
    assert_eq!(changed, 16);
}

#[test]
fn a_click_on_the_bpm_lets_the_player_type_it() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    let bpm = Action::EditorCommand(Edit::EditBpm);
    home.app.mouse_action(bpm);
    assert!(matches!(home.editor().mode(), Mode::Bpm(_)));
    // Who clicks twice as on a file does not close it again.
    home.app.mouse_action(bpm);
    assert!(matches!(home.editor().mode(), Mode::Bpm(_)));
}

/// The buttons at the bottom and beside the numbers, with their keys.
fn buttons() -> impl Iterator<Item = (Action, Edit, ModifiersState, KeyCode)> {
    let bottom = [
        (Edit::PlayLineSong, NONE, KeyCode::KeyP),
        (Edit::Undo, CTRL, KeyCode::KeyZ),
        (Edit::Save, CTRL, KeyCode::KeyS),
        (Edit::Help, NONE, KeyCode::Tab),
    ];
    assert_eq!(draw::BUTTONS.map(|b| b.0), bottom.map(|b| b.0));
    let bottom = bottom.map(|(edit, held, code)| (Action::EditorCommand(edit), edit, held, code));
    let steps = STEPS.map(|(edit, code)| (Action::EditorStep(edit), edit, NONE, code));
    bottom.into_iter().chain(steps)
}

/// What a key writes. Ctrl writes nothing.
fn written(held: ModifiersState, code: KeyCode) -> Option<char> {
    let sign = match code {
        _ if held == CTRL => return None,
        KeyCode::KeyP => 'p',
        KeyCode::Minus => '-',
        KeyCode::Equal => '=',
        KeyCode::Digit0 => '0',
        KeyCode::Digit7 => '7',
        KeyCode::Digit8 => '8',
        KeyCode::Digit9 => '9',
        _ => return None,
    };
    Some(sign)
}

/// A number that is not finished is in no chart. No button may drop it and do
/// something to the chart instead.
#[test]
fn no_button_drops_a_number_that_is_being_typed() {
    for (button, edit, held, code) in buttons() {
        let mut home = home(&[("one", CHART)]);
        home.open();
        home.key(KeyCode::KeyG);
        let golden = home.song();
        home.key(KeyCode::F5);
        home.press(NONE, KeyCode::Digit9, Some('9'));
        let typed = Mode::Bpm("3009".into());
        assert_eq!(*home.editor().mode(), typed);
        let state = |home: &Home| {
            let session = home.session();
            let sounds = home.editor().playing().is_some();
            (session.help.is_some(), session.saves.len(), sounds)
        };
        home.app.mouse_action(button);
        assert_eq!(*home.editor().mode(), typed, "{edit:?}");
        assert_eq!(home.song(), golden, "{edit:?}");
        let clicked = state(&home);
        assert_eq!(clicked, (edit == Edit::Help, 0, false), "{edit:?}");
        if edit == Edit::Help {
            home.key(KeyCode::Escape);
        }
        // The key does as little. A digit goes on with the number.
        home.press(held, code, written(held, code));
        assert_eq!(state(&home), clicked, "{edit:?}");
        assert_eq!(home.song(), golden, "{edit:?}");
        assert!(matches!(home.editor().mode(), Mode::Bpm(_)), "{edit:?}");
    }
}

/// The mouse rests over the notes while the player types. The slightest turn of
/// the wheel dropped the number, and the next digits changed GAP and VideoGap.
#[test]
fn neither_the_wheel_nor_a_note_drops_a_number_that_is_being_typed() {
    let mut home = home(&[("one", DUET)]);
    home.open();
    home.key(KeyCode::F5);
    home.press(NONE, KeyCode::Digit9, Some('9'));
    let note = |voice, note| Place {
        voice,
        cursor: Cursor { line: 0, note },
    };
    for voice in [0, 1] {
        home.app.mouse_move([400.0, 300.0]);
        for lines in [-1, 1] {
            wheel_over(&mut home, voice, lines);
        }
        let place = note(voice, 1);
        let line = Target::Line { voice, line: voice };
        for target in [Target::Note(place), Target::Syllable(place), line] {
            home.app.mouse_action(Action::Editor(target));
            home.app.mouse_action(Action::Editor(target));
        }
        home.drag(place, Grip::Whole, [-3.0, 0.0]);
        assert!(home.session().hold.is_none() && home.app.note_cursor().is_none());
        home.app.mouse_button(Left, false);
    }
    home.press(NONE, KeyCode::Digit5, Some('5'));
    assert_eq!(*home.editor().mode(), Mode::Bpm("30095".into()));
    assert_eq!(
        (home.song(), home.editor().place()),
        (DUET.into(), note(0, 0))
    );
    home.key(KeyCode::Escape);
    wheel_over(&mut home, 1, 1);
    assert_eq!((home.song(), home.editor().voice()), (DUET.into(), 1));
    home.app
        .mouse_action(Action::Editor(Target::Note(note(0, 1))));
    assert_eq!(home.editor().place(), note(0, 1));
}

/// The syllable is in the chart with every letter, so nothing gets lost.
#[test]
fn a_button_works_while_a_syllable_is_typed() {
    for (button, edit, held, code) in buttons() {
        let mut home = home(&[("one", CHART)]);
        home.open();
        home.wait("audio", |app| app.editor.as_ref().unwrap().song.is_none());
        home.key(KeyCode::F4);
        home.press(NONE, KeyCode::KeyO, Some('o'));
        let typed = home.song();
        assert!(typed.contains(": 0 4 0 Drago\n"));
        home.app.mouse_action(button);
        match edit {
            Edit::Undo => assert_eq!(home.song(), CHART),
            Edit::Help => assert!(home.session().help.is_some()),
            Edit::PlayLineSong => assert!(home.editor().playing().is_some()),
            Edit::Save => assert_eq!(home.session().saves.len(), 1),
            _ => assert!(home.song().contains(": 0 4 0 Drago\n") && home.song() != typed),
        }
        if edit != Edit::Undo {
            assert!(home.song().contains(": 0 4 0 Drago\n"), "{edit:?}");
        }
        // What has a key while typing goes the same way as with it.
        if held == CTRL {
            let clicked = (home.song(), home.editor().mode().clone());
            home.wait("save", |app| app.editor.as_ref().unwrap().saves.is_empty());
            let saved = home.read("one");
            let mut home = self::home(&[("one", CHART)]);
            home.open();
            home.key(KeyCode::F4);
            home.press(NONE, KeyCode::KeyO, Some('o'));
            home.press(held, code, None);
            assert_eq!((home.song(), home.editor().mode().clone()), clicked);
            home.wait("save", |app| app.editor.as_ref().unwrap().saves.is_empty());
            assert_eq!(home.read("one"), saved, "{edit:?}");
        }
    }
}

#[test]
fn the_buttons_at_the_bottom_undo_save_and_help() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    let click = |home: &mut Home, command| home.app.mouse_action(Action::EditorCommand(command));
    home.key(KeyCode::KeyG);
    click(&mut home, Edit::Undo);
    assert_eq!(home.song(), CHART);
    home.key(KeyCode::KeyG);
    click(&mut home, Edit::Save);
    home.wait("save", |app| app.editor.as_ref().unwrap().saves.is_empty());
    assert!(home.read("one").contains("* 0 4 0 Drag"));
    click(&mut home, Edit::Help);
    assert!(home.session().help.is_some());
}

/// Two voices with a line each, and a second line in the lower one.
const DUET: &str = "#TITLE:Two\n#ARTIST:Synthetic\n#BPM:300\n#GAP:0\n#AUDIO:a.wav\n\
    P1\n: 0 4 0 La\n: 8 4 2  li\nP2\n: 0 8 4 Hey\n: 12 4 6  you\n- 20\n: 30 4 5 Ho\nE\n";

/// A note of the other voice needs no click before: the drag goes into that
/// voice, and nothing changes in the first one.
#[test]
fn a_note_of_the_other_voice_is_dragged_as_well() {
    let mut home = home(&[("one", DUET)]);
    home.open();
    let note = |voice, note| Place {
        voice,
        cursor: Cursor { line: 0, note },
    };
    assert_eq!(home.editor().place(), note(0, 0));
    for (place, grip, way, before, after) in [
        (note(1, 1), Grip::Whole, [2.0, 0.0], ": 12 4 6", ": 14 4 6"),
        (note(0, 1), Grip::End, [3.0, 0.0], ": 8 4 2", ": 8 7 2"),
        (note(1, 0), Grip::Whole, [0.0, -2.0], ": 0 8 4", ": 0 8 2"),
    ] {
        home.drag(place, grip, way);
        assert!(home.editor().dragging());
        home.app.mouse_button(Left, false);
        assert_eq!(home.editor().place(), place);
        assert_eq!(home.song(), DUET.replace(before, after));
        home.ctrl(KeyCode::KeyZ);
        assert_eq!(home.song(), DUET, "one step");
    }
}

/// Turn the wheel down by some lines over the free part of a voice.
fn wheel_over(home: &mut Home, voice: usize, lines: i32) {
    home.app.hit_screen = Some(AppState::Editor);
    let screen = Rect::new(0.0, 0.0, SIZE.0, SIZE.1);
    let voice = Action::EditorCommand([Edit::GoToVoice1, Edit::GoToVoice2][voice]);
    home.app.hit_regions = vec![HitRegion::new(screen, voice)];
    let turn = winit::event::MouseScrollDelta::LineDelta(0.0, -lines as f32);
    home.app.mouse_wheel(turn);
}

/// The voice below the pointer gets the wheel, but not through the open help
/// and not while a note is held.
#[test]
fn the_wheel_leaves_the_voice_below_the_help_and_during_a_drag() {
    let mut home = home(&[("one", DUET)]);
    home.open();
    let wheel = |home: &mut Home| {
        wheel_over(home, 1, 1);
        home.editor().place()
    };
    let start = Place::default();
    let end = home.take(start, Grip::End);
    home.app.mouse_move([end[0] + 40.0, end[1]]);
    assert!(home.editor().dragging());
    assert_eq!(wheel(&mut home), start);
    assert!(home.editor().dragging());
    home.app.mouse_button(Left, false);

    home.key(KeyCode::Tab);
    assert!(home.session().help.is_some());
    home.app.mouse_move([400.0, 300.0]);
    assert_eq!(wheel(&mut home), start);
    home.key(KeyCode::Tab);
    assert!(home.session().help.is_none());
    home.app.mouse_move([410.0, 300.0]);
    assert_eq!(wheel(&mut home).voice, 1);
}
