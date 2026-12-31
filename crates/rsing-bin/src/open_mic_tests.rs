use super::*;
use rsing_phone::room::Hello;
use rsing_phone::Phones;
use std::net::{Ipv4Addr, Ipv6Addr};

/// The mode with a real page for phones, which only this computer can reach.
pub(crate) fn evening(songs: &[&str]) -> (App, Evening) {
    static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let count = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let folder = std::env::temp_dir().join(format!("rsing-open-{}-{count}", std::process::id()));
    let address = Ipv4Addr::LOCALHOST.into();
    // Any free port: many tests run at the same time.
    let phones = Phones::open(&folder, address, 0).unwrap();
    let mut app = crate::medley::tests::app();
    app.game.library = songs
        .iter()
        .enumerate()
        .map(|(index, title)| rsing_library::SongIndexEntry {
            title: title.to_string(),
            artist: "Artist".into(),
            audio: Some("song.mp3".into()),
            facts: rsing_library::SongFacts {
                key: format!("key{title}"),
                ..Default::default()
            },
            ..crate::medley::tests::entry(index)
        })
        .collect();
    app.phone_desk.set_phones(phones);
    app.open_open_mic();
    app.follow_open_mic(0.0);
    (app, Evening { folder })
}

pub(crate) struct Evening {
    folder: PathBuf,
}

impl Drop for Evening {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

pub(crate) fn join(app: &App, name: &str) -> (usize, u64) {
    let room = app.phone_desk.room().unwrap();
    let hello = Hello {
        id: name,
        name,
        ..Hello::default()
    };
    room.enter(hello).unwrap()
}

pub(crate) fn wish(app: &App, (place, connection): (usize, u64), song: &str) {
    assert!(app.phone_desk.room().unwrap().wish(place, connection, song));
}

#[test]
fn a_group_is_checked_sings_and_leaves_its_points() {
    let (mut app, _evening) = evening(&["One", "Two"]);
    let (ada, bob) = (join(&app, "Ada"), join(&app, "Bob"));
    app.key_down(KeyCode::Enter, None);
    assert_eq!(app.game.state, AppState::OpenMic, "nobody waits");
    wish(&app, ada, "keyTwo");
    wish(&app, bob, "keyTwo");
    app.key_down(KeyCode::Enter, None);
    assert_eq!(app.checked_players(), Some(2));
    assert_eq!(app.game.players.names, ["Ada", "Bob"]);
    // Their phones are here, but nobody has turned a microphone on.
    for _ in 0..5 {
        app.follow_open_mic(CHECK_MS);
    }
    let problems: Vec<_> = app.checked().into_iter().map(|(_, check)| check).collect();
    assert_eq!(problems, [Err(UNDECIDED); 2]);
    assert_eq!(app.game.state, AppState::OpenMic);
    // Back to the queue, and again; the organizer may start anyway.
    app.key_down(KeyCode::Escape, None);
    assert_eq!(app.phone_desk.room().unwrap().queue().len(), 1);
    app.key_down(KeyCode::Enter, None);
    app.key_down(KeyCode::Enter, None);
    assert_eq!(app.game.state, AppState::Countdown);
    assert_eq!(app.game.selected_song().unwrap().title, "Two");
    assert!(!app.medley.enabled);
    app.game.state = AppState::Results;
    let row = |name: &str, score| rsing_ui::ResultRow {
        name: name.into(),
        score,
        ..Default::default()
    };
    app.results = vec![row("Ada", 5_000), row("Bob", 7_000)];
    app.record_open_round();
    assert_eq!(
        app.results_steps().len(),
        1,
        "the queue says what comes next"
    );
    app.leave_results(rsing_ui::results::NextStep::Songs);
    assert_eq!(app.game.state, AppState::OpenMic);
    let sung = |app: &App| app.phone_desk.room().unwrap().board().sung;
    assert_eq!(sung(&app).get("keyTwo"), Some(&1), "the phones tell it");
    let standings = &app.open_mic.page.standings;
    assert_eq!(
        (standings[0].name.as_str(), standings[0].best_song.as_str()),
        ("Bob", "Two")
    );
    assert!(app.open_mic.page.table);
    app.follow_open_mic(16.0);
    let board = app.phone_desk.room().unwrap().board();
    assert!(board.now.is_none() && board.queue.is_empty());
    app.open_mic_target(Target::StartOver);
    assert!(sung(&app).is_empty(), "a new evening");
}

#[test]
fn another_library_waits_for_the_group_on_the_stage() {
    let (mut app, _evening) = evening(&["One", "Two"]);
    for name in ["Ada", "Bob"] {
        wish(&app, join(&app, name), "keyTwo");
    }
    app.key_down(KeyCode::Enter, None);
    assert!(app.open_mic.check.is_some());
    let (sender, receiver) = std::sync::mpsc::channel();
    app.library_reading = Some(receiver);
    let mut songs = app.game.library.clone();
    songs.reverse();
    let read = rsing_library::Library {
        songs,
        ..Default::default()
    };
    sender.send(read.into()).unwrap();
    app.poll_library();
    assert_eq!(app.game.library[0].title, "One");
    // Back in the queue, nobody holds a place any more, and the wish is still there.
    app.key_down(KeyCode::Escape, None);
    app.poll_library();
    assert_eq!(app.game.library[0].title, "Two");
    app.key_down(KeyCode::Enter, None);
    app.key_down(KeyCode::Enter, None);
    assert_eq!(app.game.state, AppState::Countdown);
    assert_eq!(app.game.selected_song().unwrap().title, "Two");
}

#[test]
fn wishes_outlive_a_library_that_is_still_being_read() {
    let (mut app, _evening) = evening(&["One"]);
    for name in ["Ada", "Bob"] {
        wish(&app, join(&app, name), "keyOne");
    }
    let songs = std::mem::take(&mut app.game.library);
    let waiting = |app: &App| app.phone_desk.room().unwrap().queue().len();
    let (sender, receiver) = std::sync::mpsc::channel();
    app.library_reading = Some(receiver);
    app.open_open_mic();
    assert_eq!(waiting(&app), 1);
    let library = |songs| rsing_library::Library {
        songs,
        ..Default::default()
    };
    sender.send(library(songs).into()).unwrap();
    app.poll_library();
    assert_eq!((app.game.library.len(), waiting(&app)), (1, 1));
    // The songs are really gone.
    let (sender, receiver) = std::sync::mpsc::channel();
    app.library_reading = Some(receiver);
    sender.send(library(Vec::new()).into()).unwrap();
    app.poll_library();
    assert_eq!(waiting(&app), 0);
}

/// The phone sends silence: its microphone is on.
fn turn_on(app: &App, (place, connection): (usize, u64)) {
    let room = app.phone_desk.room().unwrap();
    assert!(room.hear(place, connection, &[(room.now_ms(), None, -80.0)]));
}

#[test]
fn also_with_every_microphone_ready_a_person_starts_the_song() {
    let (mut app, _evening) = evening(&["One"]);
    let (ada, bob) = (join(&app, "Ada"), join(&app, "Bob"));
    wish(&app, ada, "keyOne");
    wish(&app, bob, "keyOne");
    app.key_down(KeyCode::Enter, None);
    let ready = |app: &App| {
        let room = app.phone_desk.room().unwrap();
        let pong = room.answer(ada.0, ada.1, 0.0, None, None).unwrap();
        pong.board
            .unwrap()
            .check
            .map(|check| check.iter().map(|c| c.ready).collect::<Vec<_>>())
    };
    app.follow_open_mic(0.0);
    assert_eq!(ready(&app), Some(vec![false; 2]), "the phones see it too");
    turn_on(&app, ada);
    turn_on(&app, bob);
    app.follow_phones(0.0);
    let mut mic = microphones::SetupMic::sample([MicState::Works; MAX_PLAYERS], [0.5; MAX_PLAYERS]);
    mic.heard.fill(true);
    app.setup_mic = Some(mic);
    for _ in 0..20 {
        app.follow_open_mic(CHECK_MS);
    }
    assert_eq!(ready(&app), Some(vec![true; 2]));
    assert_eq!(app.game.state, AppState::OpenMic, "they warm up");
    app.key_down(KeyCode::Enter, None);
    assert_eq!(app.game.state, AppState::Countdown);
    app.follow_open_mic(16.0);
    assert_eq!(ready(&app), None);
    assert!(app.phone_desk.room().unwrap().sings());
}

/// The page is seen for a while.
fn wait(app: &mut App, seconds: usize) {
    (0..seconds * 10).for_each(|_| app.follow_open_mic(100.0));
}

/// Every microphone of the group arrives, but nobody has sung into it yet.
fn hear(app: &mut App) {
    let mut mic = microphones::SetupMic::sample([MicState::Works; MAX_PLAYERS], [0.5; MAX_PLAYERS]);
    mic.heard.fill(true);
    app.setup_mic = Some(mic);
}

/// What the phone of a singer says about the turn.
fn turn(app: &App, (place, connection): (usize, u64)) -> Option<rsing_phone::stage::Turn> {
    let room = app.phone_desk.room().unwrap();
    room.answer(place, connection, 0.0, None, None)
        .unwrap()
        .turn
}

/// Two guests with phones that are on wait for `song`, and the songs begin by themselves.
fn automatic(songs: &[&str]) -> (App, Evening, [(usize, u64); 2]) {
    let (mut app, evening) = evening(songs);
    let guests = [join(&app, "Ada"), join(&app, "Bob")];
    for guest in guests {
        wish(&app, guest, &format!("key{}", songs[0]));
        turn_on(&app, guest);
    }
    app.follow_phones(0.0);
    app.key_down(KeyCode::KeyA, None);
    assert!(app.open_mic.page.automatic.runs());
    (app, evening, guests)
}

/// The song was sung to its end.
fn sing(app: &mut App) {
    assert_eq!(app.game.state, AppState::Countdown);
    app.game.state = AppState::Results;
    app.results = vec![rsing_ui::ResultRow {
        name: "Ada".into(),
        score: 5_000,
        ..Default::default()
    }];
    app.open_results();
    app.record_open_round();
}

#[test]
fn the_songs_begin_by_themselves_and_the_phones_count_down_with_the_pages() {
    let (mut app, _evening, [ada, _]) = automatic(&["One", "Two"]);
    assert!(app.settings.open_mic_autostart, "also on another evening");
    wait(&mut app, 9);
    assert!(app.open_mic.check.is_none());
    let next = turn(&app, ada).unwrap();
    assert!(!next.now && next.begins_in.unwrap() <= 1.2, "{next:?}");
    assert_eq!(
        (next.mode.as_str(), &next.with[..]),
        ("Open Mic", &["Bob".to_string()][..])
    );
    wait(&mut app, 2);
    assert!(app.open_mic.check.is_some(), "after ten seconds");
    // They have time to warm up once everything works.
    wait(&mut app, 30);
    assert_eq!(app.game.state, AppState::OpenMic);
    assert_eq!(turn(&app, ada).unwrap().begins_in, None);
    hear(&mut app);
    wait(&mut app, 19);
    assert_eq!(app.game.state, AppState::OpenMic);
    let now = turn(&app, ada).unwrap();
    assert!(now.now && now.begins_in.unwrap() <= 1.2, "{now:?}");
    wait(&mut app, 2);
    sing(&mut app);
    // Another group knows when it comes, already while the results are open.
    let kim = join(&app, "Kim");
    wish(&app, kim, "keyTwo");
    wish(&app, join(&app, "Nele"), "keyTwo");
    wait(&mut app, 19);
    assert_eq!(app.game.state, AppState::Results);
    assert_eq!(turn(&app, ada), None, "she has sung");
    let begins = turn(&app, kim).unwrap().begins_in.unwrap();
    assert!((10.0..11.2).contains(&begins), "{begins}");
    wait(&mut app, 2);
    assert_eq!(app.game.state, AppState::OpenMic);
    assert!(app.open_mic.page.table);
    wait(&mut app, 11);
    assert_eq!(app.game.players.names, ["Kim", "Nele"]);
}

#[test]
fn microphone_settings_pause_auto_start_and_keep_the_queue_table_and_check() {
    use crate::gamepad::tests::{press as pad, KeysAgain};
    use rsing_platform::gamepad::Button;

    let _reset = KeysAgain;
    let (mut app, _evening, _) = automatic(&["One"]);
    for table in [false, true] {
        app.open_mic.page.table = table;
        pad(&mut app, Button::LeftShoulder);
        assert_eq!(app.game.state, AppState::PitchTest);
        wait(&mut app, 60);
        assert!(app.open_mic.check.is_none());
        assert_eq!(app.phone_desk.room().unwrap().queue().len(), 1);
        pad(&mut app, Button::East);
        assert_eq!(app.game.state, AppState::OpenMic);
        assert_eq!(app.open_mic.page.table, table);
    }
    app.open_mic.page.table = false;
    app.key_down(KeyCode::Enter, None);
    assert_eq!(app.checked_players(), Some(2));
    app.open_mic_target(Target::Microphones);
    wait(&mut app, 60);
    assert_eq!(app.game.state, AppState::PitchTest);
    app.key_down(KeyCode::Escape, None);
    assert_eq!(app.checked_players(), Some(2));
    assert_eq!(app.game.players.names, ["Ada", "Bob"]);
}

#[test]
fn nothing_begins_below_the_help_a_list_or_the_picture_and_never_after_the_last_round() {
    let (mut app, _evening, _) = automatic(&["One"]);
    wait(&mut app, 9);
    for key in [KeyCode::F1, phones::KEY, KeyCode::KeyM] {
        app.key_down(key, None);
        wait(&mut app, 60);
        assert!(app.open_mic.check.is_none(), "{key:?}");
        app.key_down(KeyCode::Escape, None);
        assert_eq!(app.game.state, AppState::OpenMic);
        // Nobody is surprised by a song in the same moment.
        wait(&mut app, 9);
        assert!(app.open_mic.check.is_none(), "{key:?}");
    }
    app.open_mic.page.rounds = Some(5);
    app.open_mic.page.played = 5;
    wait(&mut app, 60);
    assert!(app.open_mic.check.is_none());
    app.open_mic.page.rounds = None;
    wait(&mut app, 11);
    assert!(app.open_mic.check.is_some());
}

#[test]
fn a_microphone_on_the_table_is_ready_once_it_has_heard_a_voice() {
    use rsing_phone::room::Order;
    let (mut app, _evening) = evening(&["One"]);
    let (place, connection) = join(&app, "Ada");
    app.key_down(KeyCode::Space, None);
    let room = app.phone_desk.room().unwrap();
    let organize = |order| assert!(room.organize(place, connection, order));
    organize(Order::Add { name: "Kim".into() });
    let kim = room
        .everybody()
        .into_iter()
        .find(|singer| singer.name == "Kim");
    let (song, singers) = ("keyOne".into(), vec![kim.unwrap().id]);
    organize(Order::Assign { song, singers });
    app.key_down(KeyCode::Enter, None);
    hear(&mut app);
    assert!(app.checked()[0].1.is_ok(), "somebody starts and sees to it");
    app.key_down(KeyCode::KeyA, None);
    assert_eq!(app.checked()[0].1, Err(VOICELESS));
    wait(&mut app, 60);
    assert_eq!(app.game.state, AppState::OpenMic);
    app.setup_mic.as_mut().unwrap().give_voice(0);
    wait(&mut app, 21);
    assert_eq!(app.game.state, AppState::Countdown);
}

#[test]
fn esc_puts_the_group_back_and_waits_until_somebody_goes_on() {
    let (mut app, _evening, _) = automatic(&["One"]);
    let waiting = |app: &App| app.phone_desk.room().unwrap().queue().len();
    for (go_on, seconds) in [(KeyCode::KeyA, 11), (KeyCode::Enter, 0)] {
        wait(&mut app, 11);
        assert!(app.open_mic.check.is_some());
        app.key_down(KeyCode::Escape, None);
        wait(&mut app, 60);
        assert_eq!((waiting(&app), app.open_mic.check.is_none()), (1, true));
        assert!(app.settings.open_mic_autostart, "only for now");
        app.key_down(go_on, None);
        wait(&mut app, seconds);
        assert!(app.open_mic.check.is_some(), "{go_on:?}");
        assert!(app.open_mic.page.automatic.runs());
    }
    // Whoever comes back to the page begins with the saved choice.
    app.key_down(KeyCode::Escape, None);
    app.key_down(KeyCode::Escape, None);
    assert_eq!(app.game.state, AppState::PartyMenu);
    app.open_open_mic();
    wait(&mut app, 11);
    assert!(app.open_mic.check.is_some());
    // The same during the count before the song.
    hear(&mut app);
    wait(&mut app, 21);
    assert_eq!(app.game.state, AppState::Countdown);
    app.key_down(KeyCode::Escape, None);
    wait(&mut app, 60);
    assert_eq!((waiting(&app), app.open_mic.check.is_none()), (1, true));
}

fn standings_with_waiting_pair() -> (App, Evening) {
    let (mut app, evening) = evening(&["One"]);
    for name in ["Ada", "Ben"] {
        wish(&app, join(&app, name), "keyOne");
    }
    let scores = (0..20)
        .map(|p| (format!("Singer {p}"), p * 100))
        .collect::<Vec<_>>();
    app.open_mic.page.record("One", &scores);
    (app, evening)
}

#[test]
fn cancelling_the_mic_check_returns_to_the_same_page_of_the_standings() {
    use crate::gamepad::tests::{press as pad, KeysAgain};
    use rsing_platform::gamepad::Button;
    let _reset = KeysAgain;
    let (mut app, _evening) = standings_with_waiting_pair();
    app.key_down(KeyCode::ArrowDown, None);
    for back in 0..4 {
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.checked_players(), Some(2));
        match back {
            0 => app.key_down(KeyCode::Escape, None),
            1 => pad(&mut app, Button::East),
            2 => app.mouse_button(winit::event::MouseButton::Right, true),
            _ => app.open_mic_target(Target::Back),
        }
        assert!(app.open_mic.check.is_none());
        assert!(app.open_mic.page.table);
        assert_eq!(app.open_mic.page.table_page, 1);
        assert_eq!(app.phone_desk.room().unwrap().queue().len(), 1);
    }
    app.key_down(KeyCode::Escape, None);
    assert!(!app.open_mic.page.table);
    assert_eq!(app.game.state, AppState::OpenMic);
}

#[test]
fn the_standings_and_the_microphone_check_do_not_control_hidden_guests_or_wishes() {
    let (mut app, _evening) = standings_with_waiting_pair();
    for key in [
        KeyCode::ArrowDown,
        KeyCode::Space,
        KeyCode::Delete,
        KeyCode::F2,
    ] {
        app.key_down(key, None);
    }
    assert_eq!(app.game.state, AppState::OpenMic);
    assert_eq!(app.open_mic.page.table_page, 1);
    assert_eq!(app.open_mic.page.guest, 0);
    assert!(!app.phone_guests()[0].organizer);
    assert_eq!(app.phone_desk.room().unwrap().queue().len(), 1);
    app.key_down(KeyCode::Escape, None);
    assert_eq!(app.game.state, AppState::OpenMic);
    assert!(!app.open_mic.page.table);
    app.open_mic_target(Target::StartOver);
    assert_eq!(app.open_mic.page.played, 1);
    app.key_down(KeyCode::Enter, None);
    for key in [KeyCode::Tab, KeyCode::ArrowDown, KeyCode::F2] {
        app.key_down(key, None);
    }
    assert_eq!(app.checked_players(), Some(2));
    assert!(!app.open_mic.page.table);
    assert_eq!(app.open_mic.page.guest, 0);
    app.key_down(KeyCode::Escape, None);
    app.key_down(KeyCode::Escape, None);
    assert_eq!(app.game.state, AppState::PartyMenu);
}

#[test]
fn space_stops_it_only_where_it_has_no_other_meaning() {
    let (mut app, _evening, _) = automatic(&["One"]);
    let organizer = |app: &App| app.phone_guests()[0].organizer;
    app.key_down(KeyCode::Space, None);
    assert!(organizer(&app) && app.open_mic.page.automatic.runs());
    wait(&mut app, 11);
    app.key_down(KeyCode::Space, None);
    assert!(organizer(&app) && !app.open_mic.page.automatic.runs());
    assert!(!app.settings.open_mic_autostart);
    app.open_mic_target(Target::Automatic);
    assert!(
        app.open_mic.page.automatic.runs(),
        "the button does the same"
    );
}

#[test]
fn whoever_comes_later_sings_behind_the_next_group() {
    use rsing_phone::room::Order;
    let (mut app, _evening) = evening(&["One", "Two"]);
    let guests = ["Ada", "Bob", "Kim", "Nele"].map(|name| join(&app, name));
    for (guest, song) in guests.iter().zip(["keyOne", "keyOne", "keyTwo", "keyTwo"]) {
        wish(&app, *guest, song);
    }
    app.key_down(KeyCode::KeyL, None);
    assert!(app.open_mic.check.is_none(), "nobody is on the stage");
    app.key_down(KeyCode::Enter, None);
    assert_eq!(app.game.players.names, ["Ada", "Bob"]);
    app.key_down(KeyCode::KeyL, None);
    assert_eq!(app.game.players.names, ["Kim", "Nele"]);
    let room = app.phone_desk.room().unwrap();
    assert_eq!(room.queue()[0].names(), ["Ada", "Bob"]);
    // The organizer has a button for it as well.
    room.toggle_organizer(&app.phone_guests()[0].id);
    let organize = |app: &App, order| {
        let room = app.phone_desk.room().unwrap();
        assert!(room.organize(guests[0].0, guests[0].1, order));
    };
    app.follow_open_mic(CHECK_MS);
    organize(&app, Order::Later);
    app.follow_open_mic(16.0);
    assert_eq!(app.game.players.names, ["Ada", "Bob"]);
    organize(&app, Order::Automatic { on: true });
    app.follow_open_mic(16.0);
    assert!(app.open_mic.page.automatic.runs() && app.settings.open_mic_autostart);
    let room = app.phone_desk.room().unwrap();
    let next = room.queue()[0].id;
    room.dissolve_group(next);
    app.key_down(KeyCode::KeyL, None);
    assert_eq!(app.open_mic.page.notice, Some(ALONE));
    assert_eq!(app.game.players.names, ["Ada", "Bob"], "they stay");
}

#[test]
fn a_key_keeps_the_results_open() {
    let (mut app, _evening, _) = automatic(&["One"]);
    wait(&mut app, 11);
    hear(&mut app);
    wait(&mut app, 21);
    sing(&mut app);
    wait(&mut app, 5);
    app.results_key(KeyCode::ArrowRight);
    wait(&mut app, 60);
    assert_eq!(app.game.state, AppState::Results);
    // They may close after all.
    app.key_down(KeyCode::KeyA, None);
    assert!(app.open_mic.page.automatic.runs());
    wait(&mut app, 21);
    assert_eq!(app.game.state, AppState::OpenMic);
}

#[test]
fn a_guest_stays_when_the_profile_is_deleted() {
    let (mut app, _evening) = evening(&["One"]);
    let alex = Person::named("Alexander".into());
    app.offer_profiles(vec![alex.clone()]);
    join(&app, "Papa");
    app.key_down(KeyCode::F2, None);
    app.statistics.profiles = vec![alex.clone()];
    app.statistics.profile_loading = false;
    app.choose_profile(0);
    assert!(app.phone_guests()[0].profile.is_some());
    app.forget_open_profiles(&[alex.id.unwrap()]);
    let guests = app.phone_guests();
    assert_eq!(
        (guests[0].name.as_str(), &guests[0].profile),
        ("Papa", &None)
    );
}

#[test]
fn the_phones_leave_lyrics_out_of_the_search_when_the_game_does() {
    let (mut app, _evening) = evening(&["One"]);
    app.game.library[0].metadata.genre = vec!["Swing".into()];
    app.game.library[0].lyrics = rsing_library::search::SearchText::new("an amber lamp".into());
    for enabled in [true, false, true] {
        app.settings.search_lyrics = enabled;
        app.offer_songs();
        let songs = app.phone_desk.room().unwrap().songs();
        assert_eq!(songs.search("amber").count, usize::from(enabled));
        assert_eq!(songs.search("swing amber").count, usize::from(enabled));
        assert_eq!(songs.search("swing").count, 1);
    }
}

#[test]
fn an_organizer_cannot_start_under_help_and_can_hold_the_results() {
    use rsing_phone::room::Order;
    let (mut app, _evening, [guest, _]) = automatic(&["One"]);
    let order = |app: &App, order| {
        assert!(app
            .phone_desk
            .room()
            .unwrap()
            .organize(guest.0, guest.1, order))
    };
    app.key_down(KeyCode::Space, None);
    app.key_down(KeyCode::F1, None);
    order(&app, Order::Start);
    app.follow_open_mic(16.0);
    assert!(app.open_mic.check.is_none());
    app.key_down(KeyCode::Escape, None);
    wait(&mut app, 11);
    assert!(app.open_mic.check.is_some());
    app.key_down(KeyCode::F1, None);
    order(&app, Order::Start);
    app.follow_open_mic(16.0);
    assert_eq!(app.game.state, AppState::OpenMic);
    app.key_down(KeyCode::Escape, None);
    hear(&mut app);
    wait(&mut app, 21);
    app.open_mic.page.rounds = Some(1);
    sing(&mut app);
    assert!(app.open_mic.page.finished());
    wait(&mut app, 1);
    order(&app, Order::Automatic { on: false });
    wait(&mut app, 25);
    assert_eq!(app.game.state, AppState::Results);
    assert!(!app.open_mic.page.automatic.runs());
    order(&app, Order::Automatic { on: true });
    wait(&mut app, 1);
    assert!(app.open_mic.page.automatic.runs());
    app.key_down(KeyCode::F1, None);
    app.key_down(KeyCode::Escape, None);
    wait(&mut app, 25);
    assert_eq!(app.game.state, AppState::Results);
    app.key_down(KeyCode::KeyA, None);
    wait(&mut app, 21);
    assert_eq!(app.game.state, AppState::OpenMic);
    wait(&mut app, 11);
    assert!(app.open_mic.check.is_none());
}

#[test]
fn phones_browse_like_the_song_list_and_playlists_stay_as_they_are() {
    let (mut app, _evening) = evening(&["One", "Two", "Three", "Duet"]);
    let folders = ["Rock", "Pop", "Rock", "Pop"];
    for (song, folder) in app.game.library.iter_mut().zip(folders) {
        song.category = folder.into();
        song.metadata.genre = vec!["Any".into()];
    }
    app.game.library[3].facts.duet = true;
    app.settings.favourites.insert("keyTwo".into());
    let list = app.panels.lists.create("Party").unwrap();
    for song in [2, 3, 0] {
        assert!(app.panels.lists.add(list, &app.game.library[song]));
    }
    let before = app.panels.lists.clone();
    let shelves = app.shelves();
    let songs = |by: &str, kind: &str, label: &str| {
        let shelf =
            |s: &&Shelf| (s.by.as_str(), s.kind.as_str(), s.label.as_str()) == (by, kind, label);
        let mut found = shelves.all.iter().filter(shelf);
        let songs = found.next().map(|shelf| shelf.songs.join(" "));
        assert!(found.next().is_none(), "{by} {kind} {label} is there twice");
        songs.unwrap_or_default()
    };
    assert_eq!(songs("folder", "", "Rock"), "keyOne keyThree");
    assert_eq!(
        songs("folder", "", "Pop"),
        "keyTwo",
        "phones offer no duets"
    );
    assert_eq!(songs("genre", "", "Any"), "keyOne keyTwo keyThree");
    assert_eq!(songs("artist", "", "Artist"), "keyOne keyTwo keyThree");
    assert_eq!(songs("decade", "", ""), "keyOne keyTwo keyThree");
    assert_eq!(songs("", "favourites", ""), "keyTwo");
    assert_eq!(songs("", "playlist", "Party"), "keyThree keyOne");
    assert_eq!(
        (shelves.by.as_str(), shelves.sort.as_str()),
        ("folder", "artist")
    );
    assert_eq!(app.panels.lists, before);
}

#[test]
fn another_microphone_on_the_page_leaves_the_phones_alone() {
    let (mut app, _evening) = evening(&["One"]);
    app.open_mic.page.running = false;
    app.game.state = AppState::MainMenu;
    app.game.players.names = vec!["Ada".into(), "Bob".into()];
    app.follow_phones(0.0);
    let (ada, bob) = (join(&app, "Ada"), join(&app, "Bob"));
    turn_on(&app, ada);
    turn_on(&app, bob);
    app.start_pitch_test();
    app.follow_phones(0.0);
    let input = |name: &str| (name.to_string(), 0);
    let (first, second) = (app.inputs()[&0].clone(), app.inputs()[&1].clone());
    assert!(first.0.starts_with("Ada") && second.0.starts_with("Bob"));
    let person = |app: &App, (place, connection): (usize, u64)| {
        let room = app.phone_desk.room().unwrap();
        let pong = room.answer(place, connection, 0.0, None, None).unwrap();
        (pong.person.unwrap(), pong.singer)
    };
    // Step over a wired microphone, and over the phone of somebody else.
    let room = app.phone_desk.room().unwrap();
    room.offer_microphones(vec![input("USB")]);
    app.keep_input(0, input("USB"));
    assert_eq!(
        (&app.inputs()[&0], &app.inputs()[&1]),
        (&input("USB"), &second)
    );
    assert_eq!(person(&app, ada), ("Ada".into(), None), "still in the list");
    app.keep_input(0, second.clone());
    assert_eq!(app.inputs()[&0], second);
    assert_eq!(person(&app, bob), ("Bob".into(), Some("Ada".into())));
    app.keep_input(0, first.clone());
    app.keep_input(1, second.clone());
    assert_eq!((&app.inputs()[&0], &app.inputs()[&1]), (&first, &second));
    assert_eq!(person(&app, bob), ("Bob".into(), Some("Bob".into())));
    assert_eq!(
        app.settings.channel_map,
        rsing_platform::mic::Assignments::from([(0, input("USB"))]),
        "only the wired choice belongs to the seat"
    );
    // A place without a player can have a phone as well.
    app.keep_input(4, second.clone());
    assert_eq!(app.inputs()[&4], second);
}

#[test]
fn physical_channels_stay_on_their_seats_across_rounds_and_restarts() {
    use rsing_platform::mic::Assignments;
    let (mut app, _evening) = evening(&["One"]);
    app.open_mic.page.running = false;
    let radio = |ch| ("Radio".to_string(), ch);
    let camera = ("Camera".to_string(), 0);
    let people = ["Ada", "Bob", "Cleo", "Dan"].map(String::from);
    let room = app.phone_desk.room().unwrap();
    room.set_people(people.to_vec());
    room.offer_microphones(vec![radio(0), radio(1), camera.clone()]);
    // Reproduce a 1.5.0 register with two personal overrides for the same
    // receiver channel and a duplicate camera entry in the local settings.
    for who in ["Ada", "Bob"] {
        turn_on(&app, join(&app, who));
        assert!(room.give(who, &radio(1)));
    }
    let register = room.register();
    app.settings.channel_map = Assignments::from([
        (0, radio(0)),
        (1, camera.clone()),
        (2, camera.clone()),
        (3, Default::default()),
        (4, Default::default()),
        (5, Default::default()),
    ]);
    app.game.players.names = ["Cleo", "Bob", "Dan"].map(String::from).to_vec();
    app.game.state = AppState::Countdown;
    app.keep_input(1, radio(1));
    let expected = app.settings.channel_map.clone();
    assert_eq!(expected[&1], radio(1));
    assert_eq!(expected[&2], camera);
    for order in [[1, 0, 2], [2, 1, 3], [0, 1, 3], [3, 0, 2]] {
        let singers = order.map(|i| people[i].clone());
        assert_eq!(app.inputs_for(&singers), expected);
        app.game.players.names = singers.to_vec();
        assert_eq!(app.song_inputs(), expected);
    }
    // Open Mic still uses its guests' choices. They must not leak into a
    // contest even after restoring the old phone register.
    let (mut restarted, _other) = evening(&["Two"]);
    restarted.settings.channel_map = expected.clone();
    let room = restarted.phone_desk.room().unwrap();
    room.restore(register);
    room.set_people(people.to_vec());
    room.offer_microphones(vec![radio(0), radio(1), camera]);
    assert_eq!(restarted.inputs_for(&people)[&0], radio(1));
    restarted.open_mic.page.running = false;
    assert_eq!(restarted.inputs_for(&people), expected);
    turn_on(&restarted, join(&restarted, "Dan"));
    let phone = restarted.inputs_for(&people)[&3].clone();
    assert!(phone.0.starts_with("Dan"));
    let next = ["Dan", "Ada", "Bob"].map(String::from);
    assert_eq!(restarted.inputs_for(&next)[&0], phone);
    assert_eq!(restarted.inputs_for(&next)[&1], radio(1));
    assert_eq!(restarted.settings.channel_map, expected);
}

#[test]
fn works_only_with_proof() {
    assert_eq!(check_of(MicState::Works, true), Ok(()));
    assert_eq!(check_of(MicState::Works, false), Err(SILENT));
    assert!(check_of(MicState::Failed, true).is_err());
    assert!(check_of(MicState::Muted, true).is_err());
}

#[test]
fn the_evening_goes_on_at_another_address() {
    let (mut app, _evening) = evening(&["One"]);
    wish(&app, join(&app, "Ada"), "keyOne");
    let guests = |app: &App| app.phone_desk.room().unwrap().everybody().len();
    let host = |app: &App| app.phone_desk.phones().unwrap().host();
    let first = host(&app);
    let port = first.port();
    app.phone_desk.move_to(Ipv6Addr::LOCALHOST.into(), port);
    assert_ne!(host(&app), first);
    assert_eq!(guests(&app), 1);
    // Back in the first network, the printed picture is right again.
    app.phone_desk.move_to(Ipv4Addr::LOCALHOST.into(), port);
    assert_eq!(host(&app), first);
    assert_eq!(guests(&app), 1);
}

#[test]
fn a_wish_for_a_medley_becomes_a_medley_of_five() {
    let (mut app, _evening) = evening(&["1", "2", "3", "4", "5"]);
    let (ada, bob) = (join(&app, "Ada"), join(&app, "Bob"));
    let medley = "key3+key1+key2+key5+key4";
    wish(&app, ada, medley);
    wish(&app, bob, medley);
    assert_eq!(app.wish_label(medley), "Medley: 3, 1, 2, 5, 4");
    app.key_down(KeyCode::Enter, None);
    app.key_down(KeyCode::Enter, None);
    assert!(app.medley.enabled);
    assert_eq!(app.game.selected_song().unwrap().title, "3");
    app.leave_medley(None, true);
    assert_eq!(app.game.state, AppState::OpenMic);
    assert!(!app.medley.enabled);
}

#[test]
fn nobody_wishes_outside_of_the_mode_and_a_lost_song_is_reported() {
    let (mut app, _evening) = evening(&["One"]);
    let (ada, bob) = (join(&app, "Ada"), join(&app, "Bob"));
    wish(&app, ada, "keyOne");
    wish(&app, bob, "keyOne");
    app.open_mic.songs.clear();
    app.key_down(KeyCode::Enter, None);
    assert_eq!(app.open_mic.page.notice, Some(GONE));
    app.key_down(KeyCode::Escape, None);
    assert_eq!(app.game.state, AppState::PartyMenu);
    app.follow_open_mic(16.0);
    wish(&app, ada, "keyOne");
    assert!(app.phone_desk.room().unwrap().board().open.is_empty());
    // The song menu and all the rest are as before.
    assert_eq!(app.song_selection_state(), AppState::SongSelect);
}

#[test]
fn the_organizer_is_named_at_the_computer_and_starts_from_the_phone() {
    use rsing_phone::room::Order;
    let (mut app, _evening) = evening(&["One"]);
    let (place, connection) = join(&app, "Ada");
    let order = |app: &App, order| {
        app.phone_desk
            .room()
            .unwrap()
            .organize(place, connection, order);
    };
    let assign = || Order::Assign {
        song: "keyOne".into(),
        singers: vec!["Ada".into()],
    };
    order(&app, assign());
    assert!(app.phone_desk.room().unwrap().queue().is_empty());
    app.key_down(KeyCode::Space, None);
    order(&app, assign());
    order(&app, Order::Start);
    app.follow_open_mic(16.0);
    assert_eq!(
        app.checked_players(),
        Some(1),
        "alone, as the organizer wants it"
    );
    // Her microphone is silent, and she starts nevertheless, but not by a double tap.
    order(&app, Order::Start);
    app.follow_open_mic(CHECK_MS);
    assert_eq!(app.game.state, AppState::OpenMic);
    order(&app, Order::Start);
    app.follow_open_mic(16.0);
    assert_eq!(app.game.state, AppState::Countdown);
    app.follow_open_mic(16.0);
    let room = app.phone_desk.room().unwrap();
    assert!(room.sings(), "her phone says that she is on the stage");
    app.return_to_open_mic();
    app.follow_open_mic(16.0);
    order(&app, assign());
    app.key_down(KeyCode::Enter, None);
    // A finished evening goes on only at the computer.
    app.key_down(KeyCode::Escape, None);
    app.open_mic.page.rounds = Some(5);
    app.open_mic.page.played = 5;
    order(&app, Order::Start);
    app.follow_open_mic(16.0);
    assert_eq!(app.checked_players(), None);
    app.key_down(KeyCode::Enter, None);
    assert_eq!(app.open_mic.page.rounds, None);
}

#[test]
fn a_guest_sings_for_the_profile_that_was_chosen_at_the_computer() {
    let (mut app, _evening) = evening(&["One"]);
    let alex = Person::named("Alexander".into());
    app.offer_profiles(vec![alex.clone()]);
    let (papa, bob) = (join(&app, "Papa"), join(&app, "Bob"));
    app.key_down(KeyCode::ArrowDown, None);
    app.key_down(KeyCode::ArrowUp, None);
    app.key_down(KeyCode::F2, None);
    assert_eq!(app.game.state, AppState::Profiles);
    assert_eq!(app.statistics.profile_label, "Papa");
    app.key_down(KeyCode::Escape, None);
    assert_eq!(app.game.state, AppState::OpenMic);
    app.key_down(KeyCode::F2, None);
    app.statistics.profiles = vec![alex.clone()];
    app.statistics.profile_loading = false;
    app.choose_profile(0);
    assert_eq!(app.game.state, AppState::OpenMic);
    let shown = app.open_mic_party().guests;
    let shown: Vec<_> = shown.iter().map(|guest| guest.profile.as_deref()).collect();
    assert_eq!(shown, [Some("Alexander"), None]);
    wish(&app, papa, "keyOne");
    wish(&app, bob, "keyOne");
    app.key_down(KeyCode::Enter, None);
    app.key_down(KeyCode::Enter, None);
    // On the stage they keep their names. Only the statistics know better.
    assert_eq!(app.game.players.names, ["Papa", "Bob"]);
    assert_eq!(app.statistics.roster, [alex, Person::guest("Bob".into())]);
    // Without a profile again.
    app.return_to_open_mic();
    app.follow_open_mic(16.0);
    app.open_mic_target(Target::Profile(0));
    app.choose_profile(51);
    assert_eq!(app.open_mic_party().guests[0].profile, None);
}

/// What the picture of the help shows: a short queue, and a code that leads to the page of
/// the project, because people will scan it.
fn short_queue(party: &mut page::Party) {
    let entry = |song: &str, names: &str, minutes: u64| Entry {
        song: song.into(),
        names: names.into(),
        waits_ms: 60_000 * minutes,
    };
    party.queue = vec![
        entry("Velvet Sunset · The Paper Tailors", "Alex & Charlotte", 14),
        entry(
            "Medley: Dragonlight, Pixel Parade, Paper Planets, Winter Signal, Zero Gravity",
            "Kim & Robin",
            11,
        ),
        entry("Dragonlight · Canti & the Embers", "Sam & Nele & Alex", 8),
        entry("Little Lanterns · Velvet Teapots", "Charlotte & Sam", 5),
    ];
    party.open = vec![
        entry("Pixel Parade · Canti & the Embers", "Nele", 6),
        entry("Paper Planets · Orbit Avenue", "Kim", 2),
    ];
    for guest in &mut party.guests {
        guest.here = true;
        guest.profile = None;
    }
    party.connected = party.guests.len();
}

/// The page for the exported pictures.
pub(crate) fn scene(name: &str, canvas: &mut rsing_ui::stats::Canvas<'_>) {
    let picture = rsing_phone::server::picture("https://github.com/brunzel/Dracanto").unwrap();
    let mut mode = page::OpenMic::default();
    let mut party = page::Party::default();
    let singers = ["Alex", "Sam", "Kim", "Robin", "Nele", "Charlotte"];
    if name != "open-mic-empty" {
        let songs = ["Dragonlight", "Velvet Sunset", "Pixel Parade"];
        for (round, song) in songs.into_iter().enumerate() {
            let points = |at: usize| 9_150 - 730 * ((at + round) % 6) as i64;
            let sung = (0..4).map(|at| (singers[(at + round) % 6].to_string(), points(at)));
            mode.record(song, &sung.collect::<Vec<_>>());
        }
        mode.table = false;
        let entry = |song: &str, names: &str| Entry {
            song: song.into(),
            names: names.into(),
            waits_ms: 60_000 * names.len() as u64 * 4,
        };
        party.connected = 5;
        party.queue = vec![
            entry("Velvet Sunset · Canti & the Embers", "Alex & Charlotte"),
            entry(
                "Medley: Dragonlight, Pixel Parade, Midnight Sky, Fire, Rain",
                "Kim & Robin",
            ),
            entry(
                "Dragonlight · Canti & the Embers",
                singers.join(" & ").as_str(),
            ),
        ];
        party.open = vec![
            entry("Pixel Parade · Canti & the Embers", "Nele"),
            entry("Midnight Sky · Canti & the Embers", "Sam"),
        ];
        let guest = |(at, name): (usize, &&str)| Guest {
            name: name.to_string(),
            here: at != 3,
            organizer: at == 1,
            profile: match at {
                1 => Some("Samantha".into()),
                5 => Some("Lotte".into()),
                _ => None,
            },
        };
        party.guests = singers.iter().enumerate().map(guest).collect();
    }
    match name {
        "open-mic-evening" => short_queue(&mut party),
        "open-mic-full" => {
            let entry = |at: usize| Entry {
                song: format!("{} · Canti & the Embers", singers[at % 6]),
                names: format!("{} & {}", singers[at % 6], singers[(at + 1) % 6]),
                waits_ms: 60_000 * (70 - at as u64),
            };
            party.queue = (0..8).map(entry).collect();
            party.open = (8..14).map(entry).collect();
            // Whoever looks for others is alone.
            for wish in &mut party.open {
                wish.names.truncate(wish.names.find(" & ").unwrap());
            }
        }
        "open-mic-table" | "open-mic-table-auto" => {
            mode.table = true;
            mode.rounds = Some(10);
        }
        "open-mic-final" => {
            mode.table = true;
            mode.rounds = Some(3);
        }
        "open-mic-check" | "open-mic-check-auto" | "open-mic-ready" | "open-mic-ready-auto" => {
            let automatic = name.ends_with("auto");
            let silent = if automatic { VOICELESS } else { SILENT };
            let problems = [None, Some(UNDECIDED), Some(silent), None, None, None];
            let microphones = [
                "iPhone (Alex)",
                "",
                "USB Microphone",
                "SM-S921B (Robin)",
                "",
                "",
            ];
            let sung = |at: usize| {
                let wave = |x: f32| 0.5 + 0.35 * (x * 9.0 + at as f32).sin();
                let point = |step: usize| (step as f32 / 60.0, wave(step as f32 / 60.0));
                vec![(4..28).map(point).collect(), (34..60).map(point).collect()]
            };
            let checked = |at: usize| page::Checked {
                sung: sung(at),
                note: problems[at].is_none().then(|| "F#4".into()),
                name: singers[at].into(),
                microphone: microphones[at].into(),
                level: 0.8 - at as f32 * 0.13,
                problem: problems[at],
            };
            party.check = Some(page::Check {
                song: "Dragonlight · Canti & the Embers".into(),
                singers: (0..6)
                    .map(checked)
                    .filter(|singer| name.contains("check") || singer.problem.is_none())
                    .take(if name.contains("ready") { 2 } else { 6 })
                    .collect(),
                waited_ms: if automatic { 0.0 } else { page::PATIENCE_MS },
            });
        }
        _ => {}
    }
    if name.ends_with("auto") {
        let ready = name == "open-mic-ready-auto";
        let step = if ready { Step::Start } else { Step::Call };
        mode.automatic = page::Automatic::new(true);
        let seen = (name != "open-mic-check-auto").then_some(step);
        // A few seconds are over.
        (0..12).for_each(|_| assert_eq!(mode.automatic.follow(seen, 250.0), None));
    }
    let scene = page::Scene {
        mode: &mode,
        picture: (name != "open-mic-empty").then_some(picture.as_slice()),
        party: &party,
    };
    page::draw(&scene, canvas);
}

/// An evening without a window, for simulated phones and for the page in a browser of
/// this computer: run with `--ignored`. `RSING_TEST_SONGS` is the library,
/// `RSING_EVENING_SECONDS` how long the page stays open, `RSING_EVENING_ROUNDS` how many
/// rounds end it earlier, and `RSING_EVENING_THEME` the look. Only the songs are audible.
#[test]
#[ignore = "manual; needs an audio device, RSING_TEST_SONGS and phones"]
fn an_evening_with_phones() {
    use std::time::{Duration, Instant};
    let library = std::env::var_os("RSING_TEST_SONGS").expect("RSING_TEST_SONGS");
    let seconds = std::env::var("RSING_EVENING_SECONDS").unwrap_or_default();
    let seconds = seconds.parse().unwrap_or(60);
    let (mut app, evening) = evening(&[]);
    app.game.library = rsing_library::scan_library(std::path::Path::new(&library)).songs;
    app.settings.collage_volume = 0;
    app.settings.sound_volume = 0;
    app.settings.applause_volume = 0;
    if let Ok(theme) = std::env::var("RSING_EVENING_THEME") {
        app.settings.theme = theme;
    }
    let list = app.panels.lists.create("Party").unwrap();
    for song in app.game.library.iter().rev().take(3) {
        app.panels.lists.add(list, song);
    }
    app.offer_songs();
    let shared = Arc::clone(app.phone_desk.phones().unwrap().shared());
    let local = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 18_500)).unwrap();
    let served = Arc::clone(&shared);
    std::thread::spawn(move || rsing_phone::server::serve(local, None, served));
    println!("{}", shared.address);
    println!("http://localhost:18500/phone#{}", shared.key);
    // The phones are assigned like the devices of this computer, once these are known.
    rsing_platform::mic::refresh_input_devices();
    let started = Instant::now();
    let mut told = String::new();
    let mut since = Instant::now();
    let rounds = std::env::var("RSING_EVENING_ROUNDS").unwrap_or_default();
    let rounds = rounds.parse().unwrap_or(usize::MAX);
    while started.elapsed() < Duration::from_secs(seconds) && app.open_mic.page.played < rounds {
        app.draw();
        let checks = app.checked_players().is_some();
        // Cleo has the queue in hand, chosen at the computer.
        if let Some(room) = app.phone_desk.room() {
            let cleo = |singer: &&rsing_phone::wishes::Singer| singer.name == "Cleo";
            let everybody = room.everybody();
            if let Some(cleo) = everybody.iter().find(cleo).filter(|cleo| !cleo.organizer) {
                room.toggle_organizer(&cleo.id);
            }
        }
        let page = &app.open_mic.page;
        let paused = match app.user_paused() {
            true => " paused",
            false => "",
        };
        let state = app.game.state;
        let now = format!("{state:?}{paused} check {checks} played {}", page.played);
        if now != told {
            println!("{:6.1} s  {now}", started.elapsed().as_secs_f64());
            told = now;
            since = Instant::now();
        }
        if since.elapsed() > Duration::from_secs(2) {
            let waits = app
                .phone_desk
                .room()
                .is_some_and(|room| !room.queue().is_empty());
            let next = match app.game.state {
                AppState::OpenMic => waits && !checks,
                AppState::Results => true,
                _ => false,
            };
            if checks {
                println!("          {:?} with {:?}", app.checked(), app.inputs());
                since = Instant::now();
            }
            // The guests had a few seconds to warm up; the organizer may be faster.
            let warm = |(_, age_ms): &(Group, f64)| *age_ms > 6_000.0;
            let warm = app.open_mic.check.as_ref().is_some_and(warm);
            let ready = warm && app.checked().iter().all(|(_, check)| check.is_ok());
            if next || ready {
                app.key_down(KeyCode::Enter, None);
                since = Instant::now();
            }
        }
        // Somebody goes on after a phone was lost, whether it is back or not.
        if app.user_paused() && since.elapsed() > Duration::from_secs(4) {
            let mics = app.phone_desk.phones().map(|_| app.inputs());
            println!("          goes on with {mics:?}");
            app.key_down(KeyCode::KeyP, None);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    for standing in &app.open_mic.page.standings {
        println!("{standing:?}");
    }
    drop(evening);
}
