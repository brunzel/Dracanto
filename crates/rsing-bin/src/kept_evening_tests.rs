use super::*;
use crate::open_mic::tests::{evening, join, wish, Evening};
use crate::saved_states::SavedStates;
use rsing_ui::open_mic::Target;
use std::path::Path;

/// The game after a start with the files of `home`.
fn started(home: &Path, songs: &[&str]) -> (App, Evening) {
    let (mut app, evening) = evening(songs);
    // The helper has opened the page already, but this evening begins with the menu.
    app.open_mic = Default::default();
    app.game.state = AppState::MainMenu;
    app.follow_open_mic(0.0);
    app.saved_states = SavedStates::wait_in(home.to_path_buf());
    app.saved_states.own();
    app.find_evening();
    (app, evening)
}

fn card(app: &mut App) -> Option<String> {
    app.game.state = AppState::MainMenu;
    app.open_entry(Entry::Party);
    let page = app.card_page().unwrap();
    let at = page
        .cards
        .iter()
        .position(|card| card.entry == Entry::OpenMic);
    page.focus(at.unwrap());
    page.cards[at.unwrap()].saved.clone()
}

fn enter(app: &mut App) {
    app.key_down(KeyCode::Enter, None);
}

#[test]
fn back_from_open_mic_keeps_the_last_change_and_returns_to_party() {
    let home = tempfile::tempdir().unwrap();
    let (mut app, _evening) = started(home.path(), &["One"]);
    assert_eq!(card(&mut app), None);
    enter(&mut app);
    app.open_mic
        .page
        .record("One", &[("Ada".to_string(), 7_500)]);
    app.key_down(KeyCode::Escape, None);
    assert!(!app.open_mic.page.table);
    assert_eq!(app.game.state, AppState::OpenMic);
    app.key_down(KeyCode::Escape, None);
    assert!(app
        .saved_states
        .keeper
        .wait(std::time::Duration::from_secs(3)));
    app.follow_saved_page();
    assert_eq!(app.game.state, AppState::PartyMenu);
    app.key_down(KeyCode::Escape, None);
    assert_eq!(app.game.state, AppState::MainMenu);
    let Found::State(saved) = app.saved_states.keeper.load::<SavedEvening>(FILE) else {
        panic!("no evening saved");
    };
    assert_eq!(saved.played, 1);
    assert_eq!(saved.standings[0].name, "Ada");
}

#[test]
fn an_evening_without_file_ownership_can_resume_the_queue_and_standings() {
    let home = tempfile::tempdir().unwrap();
    let (mut app, _evening) = started(home.path(), &["One", "Two"]);
    app.saved_states = SavedStates::wait_in(home.path().to_owned());
    assert_eq!(card(&mut app), None);
    enter(&mut app);
    app.follow_open_mic(0.0);
    let guest = join(&app, "Ada");
    app.open_mic.page.record("One", &[("Ada".into(), 5_000)]);
    wish(&app, guest, "keyTwo");
    wish(&app, join(&app, "Bob"), "keyTwo");
    assert_eq!(app.phone_desk.room().unwrap().queue().len(), 1);
    app.key_down(KeyCode::Escape, None);
    app.key_down(KeyCode::Escape, None);
    assert_eq!(app.game.state, AppState::PartyMenu);
    app.follow_open_mic(0.0);
    assert_eq!(card(&mut app).as_deref(), Some("1 song sung"));
    enter(&mut app);
    app.follow_open_mic(0.0);
    app.follow_saved_page();
    assert_eq!(app.game.state, AppState::OpenMic);
    assert!(app.tools.toast.is_none());
    assert_eq!(app.open_mic.page.standings[0].name, "Ada");
    assert_eq!(app.open_mic.page.played, 1);
    let room = app.phone_desk.room().unwrap();
    assert_eq!(room.queue()[0].names(), ["Ada", "Bob"]);
    assert!(!home.path().join(FILE).exists());
}

/// Two songs were sung, one group waits, and Ada organizes.
fn sung(home: &Path) {
    let (mut app, _evening) = started(home, &["One", "Two"]);
    assert_eq!(card(&mut app), None);
    enter(&mut app);
    assert_eq!(app.game.state, AppState::OpenMic, "nothing is saved");
    let guests = [join(&app, "Ada"), join(&app, "Bob")];
    app.open_mic_target(Target::Organizer(0));
    app.open_mic_target(Target::Rounds(1));
    let points = [("Ada".to_string(), 5_000), ("Bob".to_string(), 7_000)];
    for song in ["One", "Two"] {
        app.open_mic.page.record(song, &points);
    }
    app.follow_open_mic(0.0);
    for guest in guests {
        wish(&app, guest, "keyTwo");
    }
    app.follow_open_mic(MOMENT_MS);
    // Leaving asks nothing, and the card leads straight back.
    app.key_down(KeyCode::Escape, None);
    assert_eq!(card(&mut app).as_deref(), Some("2 songs sung"));
    enter(&mut app);
    assert_eq!(app.game.state, AppState::OpenMic);
    assert_eq!(app.open_mic.page.played, 2);
    // The game breaks down here: nothing says goodbye.
    assert!(app
        .saved_states
        .keeper
        .wait(std::time::Duration::from_secs(5)));
}

#[test]
fn an_evening_goes_on_after_the_game_has_broken_down() {
    let home = tempfile::tempdir().unwrap();
    sung(home.path());
    // Meanwhile the songs have other places in the library.
    let (mut app, _evening) = started(home.path(), &["Two", "One"]);
    assert_eq!(card(&mut app).as_deref(), Some("2 songs sung"));
    enter(&mut app);
    assert_eq!(app.game.state, AppState::SavedGame);
    let page = app.saved_page.as_ref().unwrap();
    assert_eq!(page.games[0].people, ["Ada", "Bob"]);
    let rows = [["1. Bob", "7000"], ["2. Ada", "5000"], ["Queue", "1 wish"]];
    assert_eq!(page.games[0].rows, rows);
    assert_eq!(page.games[0].lost, ["1 wish", "The standings of 2 guests"]);
    enter(&mut app);
    assert_eq!(app.game.state, AppState::OpenMic);
    let page = &app.open_mic.page;
    assert_eq!((page.played, page.rounds), (2, Some(5)));
    assert_eq!(page.standings[0].name, "Bob");
    let room = app.phone_desk.room().unwrap();
    assert_eq!(room.queue()[0].names(), ["Ada", "Bob"]);
    let shown = |app: &App| app.open_mic_party();
    assert!(shown(&app).guests.iter().all(|guest| !guest.here));
    // Her phone comes back and is hers.
    join(&app, "Ada");
    let guests = shown(&app).guests;
    assert_eq!(guests.len(), 2);
    assert!(guests[0].here && guests[0].organizer);
    enter(&mut app);
    assert_eq!(app.game.players.names, ["Ada", "Bob"]);
}

/// The folder belongs to the game that has the statistics, and they open a moment later.
#[test]
fn the_card_knows_the_evening_as_soon_as_the_statistics_are_open() {
    let home = tempfile::tempdir().unwrap();
    sung(home.path());
    let (mut app, _evening) = evening(&["One", "Two"]);
    app.open_mic = Default::default();
    app.saved_states = SavedStates::wait_in(home.path().to_path_buf());
    app.find_evening();
    assert_eq!(card(&mut app), None);
    let statistics = home.path().join("statistics.sqlite3");
    app.statistics.worker = Some(rsing_library::stats::worker::Worker::open(Some(statistics)));
    let started = std::time::Instant::now();
    while !app.statistics.worker.as_ref().unwrap().ready {
        assert!(started.elapsed() < std::time::Duration::from_secs(10));
        app.poll_statistics();
        std::thread::yield_now();
    }
    let page = app.card_page().unwrap();
    let open_mic = page.cards.iter().find(|card| card.entry == Entry::OpenMic);
    assert_eq!(open_mic.unwrap().saved.as_deref(), Some("2 songs sung"));
}

#[test]
fn an_evening_that_began_before_the_statistics_were_open_is_kept() {
    let home = tempfile::tempdir().unwrap();
    let (mut app, _evening) = evening(&["One"]);
    app.saved_states = SavedStates::wait_in(home.path().to_path_buf());
    app.open_mic.page.record("One", &[("Ada".into(), 5_000)]);
    app.follow_open_mic(MOMENT_MS);
    app.saved_states.own();
    app.find_evening();
    app.follow_open_mic(MOMENT_MS);
    let found = app.saved_states.keeper.load::<SavedEvening>(FILE);
    assert!(matches!(found, Found::State(evening) if evening.played == 1));
}

#[test]
fn a_new_evening_asks_once_and_says_what_goes() {
    let home = tempfile::tempdir().unwrap();
    sung(home.path());
    let (mut app, _evening) = started(home.path(), &["One", "Two"]);
    card(&mut app);
    enter(&mut app);
    app.key_down(KeyCode::ArrowRight, None);
    enter(&mut app);
    // Enter once more is the way back, and so is Esc.
    enter(&mut app);
    assert_eq!(app.game.state, AppState::SavedGame);
    enter(&mut app);
    app.key_down(KeyCode::Escape, None);
    assert_eq!(app.game.state, AppState::SavedGame);
    enter(&mut app);
    app.key_down(KeyCode::ArrowRight, None);
    enter(&mut app);
    assert_eq!(app.game.state, AppState::OpenMic);
    assert_eq!(app.open_mic.page.played, 0);
    assert!(app.phone_desk.room().unwrap().queue().is_empty());
    assert_eq!(card(&mut app), None);
    let found = app.saved_states.keeper.load::<SavedEvening>(FILE);
    assert_eq!(found, Found::Nothing);
}

#[test]
fn the_pointer_marks_and_chooses_what_is_on_the_page() {
    use rsing_ui::pointer::{Action, HitRegion};
    use rsing_ui::saved_page::Choice;
    let home = tempfile::tempdir().unwrap();
    sung(home.path());
    let (mut app, _evening) = started(home.path(), &["One", "Two"]);
    let over = |app: &mut App, choice, click: bool| {
        let place = rsing_render::Rect::new(0.0, 0.0, 100.0, 40.0);
        app.hit_screen = Some(app.game.state);
        app.hit_regions = vec![HitRegion::new(place, Action::Saved(choice))];
        app.mouse_move([20.0, 20.0]);
        for down in [true, false] {
            if click {
                app.mouse_button(winit::event::MouseButton::Left, down);
            }
        }
    };
    card(&mut app);
    enter(&mut app);
    over(&mut app, Choice::New(0), false);
    assert_eq!(app.saved_page.as_ref().unwrap().focus(), Choice::New(0));
    over(&mut app, Choice::Back, true);
    assert_eq!(app.game.state, AppState::PartyMenu);
    enter(&mut app);
    over(&mut app, Choice::Continue(0), true);
    assert_eq!(app.game.state, AppState::OpenMic);
}

#[test]
fn the_page_leads_back_to_the_card_and_waits_for_the_songs() {
    let home = tempfile::tempdir().unwrap();
    sung(home.path());
    let (mut app, _evening) = started(home.path(), &["One", "Two"]);
    let songs = std::mem::take(&mut app.game.library);
    let (sender, receiver) = std::sync::mpsc::channel();
    app.library_reading = Some(receiver);
    card(&mut app);
    enter(&mut app);
    app.key_down(KeyCode::Escape, None);
    assert_eq!(app.game.state, AppState::PartyMenu);
    let selected = app.card_page().unwrap().selected();
    assert_eq!(selected, Some(Entry::OpenMic));
    enter(&mut app);
    enter(&mut app);
    app.follow_saved_page();
    assert_eq!(app.game.state, AppState::SavedGame, "no wish may get lost");
    let library = rsing_library::Library {
        songs,
        ..Default::default()
    };
    sender.send(library.into()).unwrap();
    app.poll_library();
    app.follow_saved_page();
    assert_eq!(app.game.state, AppState::OpenMic);
    assert_eq!(app.phone_desk.room().unwrap().queue().len(), 1);
}

#[test]
fn the_guests_wait_in_the_file_while_there_is_no_network() {
    let home = tempfile::tempdir().unwrap();
    sung(home.path());
    let (mut app, _evening) = started(home.path(), &["One", "Two"]);
    app.phone_desk = Default::default();
    card(&mut app);
    enter(&mut app);
    enter(&mut app);
    assert_eq!(app.game.state, AppState::OpenMic);
    app.open_mic_target(Target::Rounds(1));
    app.finish_before_exit();
    let Found::State(saved) = app.saved_states.keeper.load::<SavedEvening>(FILE) else {
        panic!("the end of the game writes it");
    };
    assert_eq!(saved.rounds, Some(10));
    assert_eq!((saved.party.guests.len(), saved.party.wishes.len()), (2, 1));
}

#[test]
fn an_evening_of_a_later_version_is_kept_beside_the_new_one() {
    let home = tempfile::tempdir().unwrap();
    let path = home.path().join(FILE);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, r#"{"version": 99}"#).unwrap();
    let (mut app, _evening) = started(home.path(), &["One"]);
    assert_eq!(card(&mut app).as_deref(), Some("Saved by a newer Dracanto"));
    enter(&mut app);
    assert!(!app.saved_page.as_ref().unwrap().games[0].usable);
    // The only choice is a new one, and nothing has to be asked.
    enter(&mut app);
    assert_eq!(app.game.state, AppState::OpenMic);
    app.open_mic.page.record("One", &[("Ada".into(), 1)]);
    app.finish_before_exit();
    assert!(path.with_extension("newer.json").exists());
    let found = app.saved_states.keeper.load::<SavedEvening>(FILE);
    assert!(matches!(found, Found::State(_)));
}
