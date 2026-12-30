use super::*;
use crate::contest_record::contest_round;
use rsing_library::SongIndexEntry;
use rsing_ui::contest::Songs;

fn library(count: usize) -> Vec<SongIndexEntry> {
    let song = |i: usize| SongIndexEntry {
        medley: Some(rsing_format::medley::Medley {
            start_beat: 0.0,
            end_beat: 48.0,
            automatic: false,
        }),
        title: format!("Synthetic song {i}"),
        artist: "Synthetic artist".into(),
        txt_path: format!("song{i}.txt").into(),
        folder: ".".into(),
        category: if i.is_multiple_of(2) { "Even" } else { "Odd" }.into(),
        metadata: Default::default(),
        lyrics: Default::default(),
        audio: None,
        video: None,
        cover: None,
        background: None,
        facts: Default::default(),
    };
    (0..count).map(song).collect()
}

fn app() -> App {
    let themes = rsing_render::ThemeCatalog::from_dir(std::path::Path::new("/nonexistent-themes"));
    let mut app = App::from_library(library(12), Default::default(), themes);
    app.game.state = AppState::MainMenu;
    app
}

fn press(app: &mut App, keys: &[KeyCode]) {
    for key in keys {
        app.key_down(*key, None);
    }
}

/// A party of two teams with one mode in every round.
fn party(app: &mut App, mode: Mode, sizes: &[i64]) {
    contest::save_modes(&mut app.settings, true, &[mode]);
    app.settings.party_teams = sizes.to_vec();
    app.settings.party_rounds = 2;
    app.contest = Contest::new(&app.settings);
    app.open_party();
    app.key_down(KeyCode::Enter, None);
    assert_eq!(app.contest.page, Page::Round);
    let party = app.contest.party().unwrap();
    assert!(party.rounds.iter().all(|round| round.mode == mode));
}

/// The song of the round as it runs, without sound.
fn session(app: &App) -> GameplaySession {
    let song = rsing_format::parse_song(
        "#TITLE:Synthetic\n#ARTIST:Test\n#BPM:120\n: 0 4 0 la\n- 4\n: 8 4 0 la\nE\n",
    );
    let clock = Arc::new(SongClock::new());
    let names = app.game.players.names.clone();
    let easy = rsing_scoring::Difficulty::Easy;
    GameplaySession {
        voices: rsing_ui::SongVoice::all(&song),
        engine: rsing_ui::GameplayEngine::new(
            &song,
            names.len(),
            44_100,
            2_048,
            clock.clone(),
            easy,
        ),
        song,
        audio: AudioPlayer::new(Some(clock)),
        video: None,
        mic: rsing_platform::mic::MicCapture::new(44_100, 2_048, names.len()),
        num_players: names.len(),
        names,
        recording: None,
        show: Default::default(),
        audio_duration_ms: None,
        audio_started: false,
        paused: false,
        playback: Default::default(),
    }
}

/// Draw a song, count it in and stand on the stage.
fn begin(app: &mut App) {
    press(app, &[KeyCode::KeyR, KeyCode::Enter]);
    assert_eq!(app.game.state, AppState::Countdown);
    app.game.tick_countdown(3_000.0);
    let mut session = session(app);
    app.appoint_referee(&session.engine, &session.voices[0].model, &mut session.show);
    app.screen = Screen::Gameplay(Box::new(session));
    app.game.state = AppState::Gameplay;
}

/// Judge these scores of the engine in the running song.
fn judge(app: &mut App, now_ms: f64, scores: &[i64]) -> (Vec<i64>, bool) {
    let Screen::Gameplay(session) = &mut app.screen else {
        panic!("nobody sings");
    };
    let mut points = scores.to_vec();
    let ended = app.contest.judge(session, now_ms, &mut points, true);
    (points, ended)
}

/// Everybody hits the first line of the song.
fn sing_first_line(session: &mut GameplaySession) {
    let clock = session.audio.clock().clone();
    let notes = session.voices[0].model.notes.clone();
    while clock.position_ms() < 1_000.0 {
        clock.advance_ms(session.engine.block_duration_ms());
        for player in 0..session.num_players {
            session.engine.record_pitch(player, Some(notes[0].pitch));
        }
        session.engine.update(&session.voices);
    }
}

#[test]
fn no_mode_leaves_something_for_the_next_one() {
    let names = || vec!["A".to_string(), "B".to_string()];
    for entry in [
        Entry::Normal,
        Entry::Medley,
        Entry::Challenge,
        Entry::Teams,
        Entry::OpenMic,
    ] {
        let mut app = app();
        party(&mut app, Mode::Duel, &[1, 1]);
        app.medley.enabled = true;
        app.contest.game = rsing_ui::challenge::Challenge::new(names(), 2, 0).map(Into::into);
        app.open_mic.page.running = true;
        app.panels.next_song = Some("song1.txt".into());
        assert!(app.in_contest());
        app.game.state = AppState::MainMenu;
        app.open_entry(entry);
        assert!(app.contest.game.is_none(), "{entry:?}");
        assert!(app.contest.party().is_none(), "{entry:?}");
        assert!(!app.in_contest(), "{entry:?}");
        assert_eq!(app.medley.enabled, entry == Entry::Medley);
        assert_eq!(app.open_mic.page.running, entry == Entry::OpenMic);
        assert!(app.panels.next_song.is_none(), "{entry:?}");
    }
}

#[test]
fn a_party_goes_from_the_menu_to_the_winners() {
    let mut app = app();
    crate::duet_rounds::press_menu(&mut app, Entry::Teams);
    assert_eq!(app.game.state, AppState::Party);
    press(&mut app, &[KeyCode::Escape]);
    assert_eq!(app.game.state, AppState::PartyMenu);
    party(&mut app, Mode::Duel, &[2, 1]);
    for round in 0..2 {
        begin(&mut app);
        assert_eq!(app.game.players.names.len(), 2, "one of each team");
        app.finish_song();
        assert_eq!(app.game.state, AppState::Party);
        assert_eq!(app.contest.page, Page::Table);
        assert_eq!(app.contest.party().unwrap().completed, round + 1);
        assert!(app.results_media.is_none());
        if round == 0 {
            press(&mut app, &[KeyCode::Escape]);
            assert_eq!(app.game.state, AppState::ConfirmPartyExit);
            press(&mut app, &[KeyCode::Escape, KeyCode::Enter]);
            assert_eq!(app.contest.page, Page::Round);
        }
    }
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(
        app.game.state,
        AppState::Party,
        "the winners stay for a moment"
    );
    app.contest.party_mut().unwrap().presentation_ms = FINALE_MS;
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(app.game.state, AppState::PartyMenu);
    assert!(!app.in_contest());
}

#[test]
fn leaving_the_countdown_leads_back_to_the_round() {
    let mut app = app();
    party(&mut app, Mode::Duel, &[1, 1]);
    press(&mut app, &[KeyCode::KeyR, KeyCode::Enter, KeyCode::Escape]);
    assert_eq!(
        (app.game.state, app.contest.page),
        (AppState::Party, Page::Round)
    );
    assert!(app.contest.party().unwrap().ready());
    app.refuse_song("unused");
    let party = app.contest.party().unwrap();
    assert!(!party.ready(), "a broken song is taken back");
    assert_eq!(party.sides[0].jokers, 1, "and costs nothing");
    assert_eq!(app.contest.notice, Some(BROKEN_SONG));
}

#[test]
fn the_mode_decides_what_is_visible_and_when_the_song_ends() {
    let mut app = app();
    party(&mut app, Mode::Lead1000, &[1, 1]);
    begin(&mut app);
    assert_eq!(
        judge(&mut app, 100.0, &[1_500, 600]),
        (vec![1_500, 600], false)
    );
    assert_eq!(
        judge(&mut app, 200.0, &[1_700, 600]),
        (vec![1_700, 600], true)
    );
    app.finish_song();
    let verdict = app.contest.last.clone().unwrap();
    assert_eq!(verdict.winners, [true, false]);
    assert!(!verdict.unchanged, "half a song gives no record");
    let round = contest_round(app.contest.game.as_ref().unwrap(), 0).unwrap();
    assert_eq!(round.mode, Mode::Lead1000.code());
    assert_eq!(round.singers[0].points, 1_700);
    assert!(!app.counts_as_record());
    let running = app.contest.game.take();
    assert!(app.counts_as_record(), "a song after the party");
    app.contest.game = running;

    party(&mut app, Mode::Blind, &[1, 1]);
    let hidden = app.hidden_parts();
    assert!(hidden.notes && !hidden.lyrics);
    begin(&mut app);
    press(&mut app, &[KeyCode::KeyN, KeyCode::KeyL]);
    assert_eq!(app.hidden_parts(), hidden, "nobody changes it");
    app.settings.stage_view = rsing_library::StageView::Lyrics;
    assert_eq!(app.stage_view(), rsing_library::StageView::Focus);
}

#[test]
fn a_challenge_with_normal_duels_is_recorded_as_ever() {
    let mut app = app();
    app.game.state = AppState::ChallengeSetup;
    app.challenge_setup.players.focus = app.challenge_setup.players.start_focus();
    press(&mut app, &[KeyCode::Enter]);
    let challenge = app.contest.challenge().unwrap();
    assert!(challenge
        .rounds
        .iter()
        .all(|round| round.mode == Mode::Duel));
    assert_eq!(challenge.current().unwrap().jokers, 5);
    begin(&mut app);
    judge(&mut app, 100.0, &[4_321, 1_234]);
    app.finish_song();
    assert_eq!(app.game.state, AppState::ChallengeTable);
    assert!(app.counts_as_record());
    let round = contest_round(app.contest.game.as_ref().unwrap(), 0).unwrap();
    assert_eq!((round.mode.as_str(), round.jokers), ("duel", Some(5)));
}

#[test]
fn a_round_that_is_left_is_sung_again_or_counts() {
    for counts in [false, true] {
        let mut app = app();
        app.settings.aborted_counts = counts;
        party(&mut app, Mode::Duel, &[1, 1]);
        begin(&mut app);
        // Before anybody has sung a line it never counts.
        app.abort_song();
        assert_eq!(app.contest.party().unwrap().completed, 0);
        press(&mut app, &[KeyCode::Enter]);
        app.game.tick_countdown(3_000.0);
        let mut session = session(&app);
        app.appoint_referee(&session.engine, &session.voices[0].model, &mut session.show);
        app.screen = Screen::Gameplay(Box::new(session));
        judge(&mut app, 100.0, &[900, 1_000]);
        app.contest.judged = vec![1, 1];
        app.abort_song();
        let party = app.contest.party().unwrap();
        assert_eq!(party.completed, usize::from(counts));
        assert_eq!(party.standings()[1].points, usize::from(counts));
        // Every new attempt has other chance.
        assert_eq!(party.rounds[0].attempt, if counts { 1 } else { 2 });
        assert_eq!(app.contest.page == Page::Table, counts);
        if counts {
            assert!(!app.counts_as_record());
        }
    }
}

/// Share of the ink over the notes of both singers after a while.
fn ink(app: &mut App) -> [f32; 2] {
    let Screen::Gameplay(session) = &mut app.screen else {
        panic!("nobody sings");
    };
    let session = &mut **session;
    for frame in 0..60 {
        let now_ms = f64::from(frame) * 16.0;
        let (engine, voices) = (&mut session.engine, &session.voices);
        session.show.advance(16.0, now_ms, engine, voices, &[]);
    }
    [0, 1].map(|singer| session.show.ink(singer))
}

#[test]
fn ink_lands_only_on_the_notes_of_the_leader() {
    use rsing_library::SheetMode;
    let mut app = app();
    app.settings.sheet_mode = SheetMode::Shared;
    assert_eq!(app.sheet_mode(), SheetMode::Shared);
    party(&mut app, Mode::BlindInLead, &[1, 1]);
    begin(&mut app);
    assert_eq!(
        app.sheet_mode(),
        SheetMode::Own,
        "one of them needs clean notes"
    );
    judge(&mut app, 100.0, &[300, 0]);
    assert_eq!(ink(&mut app), [0.0, 0.0], "nobody has finished a line");
    let Screen::Gameplay(session) = &mut app.screen else {
        panic!("nobody sings");
    };
    sing_first_line(session);
    judge(&mut app, 1_000.0, &[300, 900]);
    assert_eq!(app.contest.judged, [1, 1]);
    assert_eq!(ink(&mut app), [0.0, 1.0]);
    // A normal round has none of it.
    party(&mut app, Mode::Duel, &[1, 1]);
    begin(&mut app);
    judge(&mut app, 1_000.0, &[300, 900]);
    assert_eq!(ink(&mut app), [0.0, 0.0]);
    assert_eq!(app.sheet_mode(), SheetMode::Shared);
}

/// The next excerpt begins with ink for whoever leads in the medley so far.
#[test]
fn the_lead_of_a_medley_goes_on_in_its_next_song() {
    let mut app = app();
    party(&mut app, Mode::MedleyBlindInLead, &[1, 1]);
    app.game.players.names = vec!["Ann".into(), "Ben".into()];
    app.medley.enabled = true;
    let row = |score| rsing_ui::ResultRow {
        score,
        ..Default::default()
    };
    for (scores, expected) in [
        (vec![], [0.0, 0.0]),
        (vec![row(7_000), row(5_000)], [1.0, 0.0]),
        (vec![row(5_000), row(5_000)], [0.0, 0.0]),
    ] {
        app.medley.totals = scores;
        let mut session = session(&app);
        app.appoint_referee(&session.engine, &session.voices[0].model, &mut session.show);
        assert_eq!([0, 1].map(|singer| session.show.ink(singer)), expected);
    }
}

#[test]
fn the_music_stops_for_whole_lines_and_only_in_its_mode() {
    let mut app = app();
    app.settings.music_off_share = 100;
    party(&mut app, Mode::MusicOff, &[1, 1]);
    begin(&mut app);
    let volumes = |app: &App| {
        let Screen::Gameplay(session) = &app.screen else {
            panic!("nobody sings");
        };
        let lines = &session.voices[0].model.lines;
        let middle = |line: &rsing_ui::song_model::LineSpan| (line.start_ms + line.end_ms) / 2.0;
        let volume = |line| app.contest.silence.volume(middle(line));
        lines.iter().map(volume).collect::<Vec<_>>()
    };
    assert_eq!(volumes(&app), [1.0, 0.0]);
    // The share goes into the volume, and the clock of the song runs on.
    let prefs = app.settings.singing.clone();
    let videos = song_video::Worker::new();
    let Screen::Gameplay(session) = &mut app.screen else {
        panic!("nobody sings");
    };
    session.trim(&prefs, &videos, 0.0);
    assert_eq!(session.audio.volume(), 0.0);
    session.trim(&prefs, &videos, 1.0);
    assert!(session.audio.volume() > 0.0);
    party(&mut app, Mode::Duel, &[1, 1]);
    begin(&mut app);
    assert_eq!(volumes(&app), [1.0, 1.0]);
}

#[test]
fn the_microphone_goes_through_the_whole_team() {
    let mut app = app();
    party(&mut app, Mode::TeamSinging, &[3, 1]);
    begin(&mut app);
    judge(&mut app, 100.0, &[0, 0]);
    let party = app.contest.party().unwrap();
    let Screen::Gameplay(session) = &app.screen else {
        panic!("nobody sings");
    };
    assert_eq!(session.names[0], party.name(party.member_at(0, 0).unwrap()));
    assert_eq!(app.contest.next_singers().len(), 2);
    app.finish_song();
    let people = app.contest.party().unwrap().people.iter();
    assert!(
        people.map(|member| member.sung).eq([0; 4]),
        "all of them, so it does not count"
    );
}

/// Name and points of everybody in the session log for these scores of the
/// engine.
fn logged(app: &mut App, scores: &[i64], uncounted: &[bool]) -> Vec<(String, i64)> {
    let Screen::Gameplay(mut session) = std::mem::replace(&mut app.screen, Screen::None) else {
        panic!("nobody sings");
    };
    session.engine.uncounted = uncounted.to_vec();
    app.results = session.result_rows();
    for (row, score) in app.results.iter_mut().zip(scores) {
        row.score = *score;
    }
    let singers = app.logged_singers(&session).into_iter();
    let singers = singers.map(|singer| (singer.name, singer.score)).collect();
    app.screen = Screen::Gameplay(session);
    singers
}

#[test]
fn the_session_log_has_the_points_of_the_round() {
    let mut app = app();
    party(&mut app, Mode::ScoreSwap, &[1, 1]);
    begin(&mut app);
    judge(&mut app, 0.0, &[0, 0]);
    let scores = [1_000, 500];
    let (points, _) = judge(&mut app, 60_000.0, &scores);
    assert_eq!(points, [500, 1_000], "they were swapped");
    let singers = logged(&mut app, &scores, &[false; 2]);
    assert_eq!(singers.iter().map(|s| s.1).collect::<Vec<_>>(), points);
    // Whoever is left out does not move the points of the others.
    let singers = logged(&mut app, &scores, &[true, false]);
    assert_eq!(singers.iter().map(|s| s.1).collect::<Vec<_>>(), [1_000]);
    // Without rules the score of the engine counts.
    app.contest = Contest::new(&app.settings);
    let singers = logged(&mut app, &scores, &[false; 2]);
    assert_eq!(singers.iter().map(|s| s.1).collect::<Vec<_>>(), scores);
}

#[test]
fn the_session_log_counts_hits_as_the_table_does() {
    let mut app = app();
    party(&mut app, Mode::PitchPerfect, &[1, 1]);
    begin(&mut app);
    // The first one has nothing but good lines, the other one sings none.
    let referee = app.contest.referee.as_mut().unwrap();
    referee.update(Progress {
        now_ms: 100.0,
        scores: &[700, 600],
        lines: &[(0, 1.0); 20],
    });
    let table = referee.verdict().scores;
    assert!(table[0] >= 1_000 && table[1] == 0, "{table:?}");
    let singers = logged(&mut app, &[700, 600], &[false; 2]);
    assert_eq!(singers.iter().map(|s| s.1).collect::<Vec<_>>(), table);
}

#[test]
fn the_session_log_names_the_whole_team() {
    let mut app = app();
    party(&mut app, Mode::TeamSinging, &[3, 1]);
    begin(&mut app);
    judge(&mut app, 100.0, &[700, 600]);
    let singers = logged(&mut app, &[700, 600], &[false; 2]);
    let party = app.contest.party().unwrap();
    let names = |team: usize| {
        let members = party.sides[team].members.iter();
        let names: Vec<_> = members.map(|&place| party.name(place)).collect();
        names.join(" & ")
    };
    assert_eq!(party.sides[0].members.len(), 3);
    assert_eq!(singers, [(names(0), 700), (names(1), 600)]);
}

#[test]
fn a_medley_belongs_to_its_round() {
    let mut app = app();
    party(&mut app, Mode::MedleySurprise, &[1, 1]);
    press(&mut app, &[KeyCode::KeyR, KeyCode::Enter]);
    assert_eq!(app.game.state, AppState::Countdown);
    assert!(app.medley.enabled);
    assert_eq!((app.medley.total, app.medley.remaining.len()), (5, 4));
    // A song that cannot be sung is drawn again.
    let song = app.game.session.song_index;
    app.leave_medley(song, true);
    assert_eq!(
        (app.game.state, app.contest.page),
        (AppState::Party, Page::Round)
    );
    assert_eq!(app.contest.notice, Some(BROKEN_MEDLEY));
    assert!(!app.medley.enabled && !app.contest.party().unwrap().ready());

    press(&mut app, &[KeyCode::KeyR, KeyCode::Enter]);
    assert_ne!(app.game.session.song_index, song);
    let session = session(&app);
    app.results = session.result_rows();
    app.results[0].score = 4_000;
    app.results[1].score = 5_000;
    app.finish_contest_medley();
    let party = app.contest.party().unwrap();
    assert_eq!((party.completed, party.standings()[1].points), (1, 1));
    assert_eq!(app.game.state, AppState::Party);
}

#[test]
fn the_options_are_kept_and_lead_back_where_they_came_from() {
    let mut app = app();
    app.game.state = AppState::ChallengeSetup;
    press(&mut app, &[KeyCode::KeyO]);
    assert_eq!(
        (app.game.state, app.contest.page),
        (AppState::Party, Page::Options)
    );
    press(&mut app, &[KeyCode::ArrowDown, KeyCode::ArrowRight]);
    assert_eq!(
        app.contest_options(false).source,
        Source::Folder("Even".into())
    );
    press(&mut app, &[KeyCode::ArrowDown, KeyCode::ArrowRight]);
    assert_eq!(app.settings.difficulty, "medium");
    press(&mut app, &[KeyCode::ArrowDown, KeyCode::Enter]);
    assert!(app.contest_options(false).handicap);
    press(&mut app, &[KeyCode::Escape]);
    assert_eq!(app.game.state, AppState::ChallengeSetup);

    // From the settings, the list of modes leads back to them.
    app.game.state = AppState::Settings;
    use rsing_ui::settings_page::Row;
    for (row, party, at_first) in [(Row::ChallengeModes, false, 0), (Row::PartyModes, true, 19)] {
        app.settings_page.focus(row);
        press(&mut app, &[KeyCode::Enter]);
        assert_eq!(
            (app.game.state, app.contest.page),
            (AppState::Party, Page::Modes)
        );
        let other = contest::selected_modes(&app.settings, !party);
        let count = |app: &App| contest::selected_modes(&app.settings, party).len();
        assert_eq!(count(&app), at_first);
        for (target, left) in [
            (ModeTarget::All, 39),
            (ModeTarget::Mode(0), 38),
            (ModeTarget::Standard, 19),
            (ModeTarget::None, 0),
            (ModeTarget::Mode(0), 1),
            (ModeTarget::Mode(0), 0),
        ] {
            app.party_click(Target::Mode(target));
            assert_eq!(count(&app), left, "{target:?}");
        }
        app.party_click(Target::Mode(ModeTarget::All));
        assert_eq!(contest::selected_modes(&app.settings, !party), other);
        press(&mut app, &[KeyCode::Escape]);
        assert_eq!(app.game.state, AppState::Settings);
    }
}

#[test]
fn medleys_are_locked_while_the_source_has_too_few_songs() {
    let mut app = app();
    for song in &mut app.game.library[4..] {
        song.medley = None;
    }
    let place = |mode| Mode::ALL.into_iter().position(|m| m == mode).unwrap();
    let medley = place(Mode::Medley);
    let click = |app: &mut App, target| app.party_click(Target::Mode(target));
    for party in [true, false] {
        app.open_contest_options(party);
        app.open_mode_list(false);
        assert_eq!(app.contest.medley_songs, 4);
        let on = |app: &App, mode| contest::selected_modes(&app.settings, party).contains(&mode);
        let before = on(&app, Mode::Medley);
        click(&mut app, ModeTarget::Mode(medley));
        press(&mut app, &[KeyCode::Space, KeyCode::Enter]);
        assert_eq!(on(&app, Mode::Medley), before, "it cannot be ticked");
        assert_eq!(app.contest.mode, ModeTarget::Mode(medley), "but asked");
        click(&mut app, ModeTarget::Mode(place(Mode::Blind)));
        assert_ne!(on(&app, Mode::Blind), party, "the others can");
        // What was selected before stays selected for a larger source.
        click(&mut app, ModeTarget::All);
        assert!(on(&app, Mode::Medley));
        let medley_of = |app: &mut App, songs: usize| {
            let part = app.game.library[0].medley;
            app.game.library[4].medley = part.filter(|_| songs > 4);
            app.open_mode_list(false);
            assert_eq!(app.contest.medley_songs, songs);
        };
        medley_of(&mut app, 5);
        assert!(on(&app, Mode::Medley));
        click(&mut app, ModeTarget::Mode(medley));
        assert!(!on(&app, Mode::Medley));
        medley_of(&mut app, 4);
    }
    // A song needs its tag if the players want that.
    app.settings.medley_tagged = true;
    app.game.library[0].medley.as_mut().unwrap().automatic = true;
    app.open_mode_list(true);
    assert_eq!(app.contest.medley_songs, 3);
}

#[test]
fn the_pages_show_the_source_without_looking_for_its_songs() {
    let mut app = app();
    let list = app.panels.lists.create("Mix").unwrap();
    app.panels.lists.add(list, &app.game.library[1]);
    app.contest.source = Source::Playlist {
        name: "Mix".into(),
        songs: Vec::new(),
    };
    app.open_party();
    let shown = |app: &App| app.shown_contest_options().source;
    assert_eq!(shown(&app).name(), "Mix");
    // Nothing is looked up while a page is open.
    app.panels.lists.delete(list);
    assert_eq!(shown(&app).name(), "Mix");
    assert_eq!(app.contest_options(true).source, Source::All);
    // A list that is gone is not offered by the next page.
    app.open_contest_options(true);
    assert_eq!(shown(&app), Source::All);
    assert_eq!(app.shown_contest_options().modes.len(), 19);
    // Neither is a folder that is not in the new library.
    app.contest.source = Source::Folder("Odd".into());
    let (sender, receiver) = std::sync::mpsc::channel();
    app.library_reading = Some(receiver);
    let songs = library(1);
    let read = rsing_library::Library {
        songs,
        ..Default::default()
    };
    sender.send(read.into()).unwrap();
    app.game.state = AppState::Profiles;
    app.poll_library();
    assert_eq!(shown(&app), Source::All);
}

#[test]
fn a_challenge_takes_its_rules_from_the_settings() {
    let mut app = app();
    app.settings.challenge_jokers = 2;
    contest::save_modes(&mut app.settings, false, &[Mode::Reach7000]);
    app.contest.source = Source::Folder("Odd".into());
    app.game.state = AppState::ChallengeSetup;
    app.challenge_setup.players.focus = app.challenge_setup.players.start_focus();
    press(&mut app, &[KeyCode::Enter]);
    let round = app.contest.challenge().unwrap().current().unwrap().clone();
    assert_eq!((round.mode, round.jokers), (Mode::Reach7000, 2));
    begin(&mut app);
    let song = app.game.session.song_index.unwrap();
    assert_eq!(song % 2, 1, "only from the chosen folder");
    judge(&mut app, 100.0, &[6_000, 5_000]);
    app.finish_song();
    let challenge = app.contest.challenge().unwrap();
    assert!(challenge.rounds[0].verdict.as_ref().unwrap().nobody_won());
    assert!(challenge.standings().iter().all(|row| row.points == 0));
}

#[test]
fn the_setup_keeps_its_teams_and_opens_profiles() {
    let mut app = app();
    app.open_party();
    app.contest.setup.set_focus(Control::Size(1));
    let before = app.contest.setup.sizes[1];
    press(
        &mut app,
        &[KeyCode::Enter, KeyCode::ArrowRight, KeyCode::Enter],
    );
    assert_eq!(app.contest.setup.sizes[1], before + 1);
    assert_eq!(app.settings.party_teams[1], before as i64 + 1);
    app.party_click(Target::Change(Control::Rounds, 1));
    assert_eq!(app.settings.party_rounds, 11);
    app.party_click(Target::Setup(Control::Player(1)));
    assert_eq!(app.game.state, AppState::Profiles);
    press(&mut app, &[KeyCode::F4]);
    assert_eq!(app.game.state, AppState::Party);
    assert_eq!(app.contest.setup.focus(), Control::Player(2));
    press(&mut app, &[KeyCode::F2]);
    let target = rsing_ui::ProfileTarget::Setup(rsing_library::ContestKind::Teams, 2);
    assert_eq!(app.statistics.profile_target, Some(target));
}

#[test]
fn averages_reach_only_the_contest_that_asked() {
    let mut app = app();
    app.settings.contest_handicap = true;
    party(&mut app, Mode::Duel, &[1, 1]);
    let id = app.contest.averages_request;
    app.accept_averages(id.wrapping_sub(1), vec![Some(1.0), Some(2.0)]);
    app.accept_averages(id, vec![Some(1.0)]);
    let party = |app: &App| {
        let people = app.contest.party().unwrap().people.iter();
        people.map(|member| member.average).collect::<Vec<_>>()
    };
    assert_eq!(party(&app), [None, None]);
    app.accept_averages(id, vec![Some(8_000.0), Some(4_500.0)]);
    assert_eq!(party(&app), [Some(8_000.0), Some(4_500.0)]);
    let entrants = app.contest.party().unwrap().entrants();
    assert!((entrants[0].handicap - 0.8).abs() < 1e-9 && entrants[1].handicap == 1.0);
}

/// The scores on the pause screen.
fn paused_scores(app: &mut App) -> Vec<Option<i64>> {
    press(app, &[KeyCode::KeyP]);
    let (scene, _) = app.update_pause(16.0).expect("the pause screen");
    scene.singers.into_iter().map(|(_, score)| score).collect()
}

#[test]
fn the_pause_screen_knows_no_more_than_the_cards() {
    let mut app = app();
    party(&mut app, Mode::Unscored, &[1, 1]);
    begin(&mut app);
    judge(&mut app, 100.0, &[4_000, 2_000]);
    assert_eq!(paused_scores(&mut app), [None, None]);

    // The bar begins in the middle, so half of the points count.
    party(&mut app, Mode::LinePoints, &[1, 1]);
    begin(&mut app);
    let (points, _) = judge(&mut app, 100.0, &[4_000, 2_000]);
    assert_eq!(points, [2_000, 1_000]);
    assert_eq!(
        paused_scores(&mut app),
        points.into_iter().map(Some).collect::<Vec<_>>()
    );
}

#[test]
fn a_contest_promises_only_records_that_it_can_keep() {
    let mut app = app();
    for (mode, ranked) in [
        (Mode::Blind, true),
        (Mode::Regulator, false),
        (Mode::TeamSinging, false),
        (Mode::Lead500, false),
    ] {
        party(&mut app, mode, &[2, 2]);
        assert_eq!(app.round_is_ranked(2), ranked, "{mode:?}");
    }
    app.settings.contest_handicap = true;
    party(&mut app, Mode::Duel, &[1, 1]);
    assert!(app.round_is_ranked(2), "the averages are not known");
    let party = app.contest.party_mut().unwrap();
    party.people[0].average = Some(8_000.0);
    party.people[1].average = Some(4_500.0);
    assert!(!app.round_is_ranked(2));
}

#[test]
fn a_song_that_no_rule_has_stopped_counts_as_before() {
    let mut app = app();
    party(&mut app, Mode::Lead1000, &[1, 1]);
    begin(&mut app);
    judge(&mut app, 100.0, &[1_500, 1_000]);
    app.finish_song();
    assert!(app.counts_as_record());
}

#[test]
fn the_statistics_have_the_winner_of_the_table() {
    for (by_score, won) in [(false, [false, false]), (true, [true, false])] {
        let mut app = app();
        app.settings.points_by_score = by_score;
        contest::save_modes(&mut app.settings, false, &[Mode::AtLeast5000]);
        app.game.state = AppState::ChallengeSetup;
        app.challenge_setup.players.focus = app.challenge_setup.players.start_focus();
        press(&mut app, &[KeyCode::Enter]);
        begin(&mut app);
        let Screen::Gameplay(session) = &app.screen else {
            panic!("nobody sings");
        };
        app.results = session.result_rows();
        app.results[0].score = 4_000;
        app.results[1].score = 3_000;
        app.finish_contest_round();
        let challenge = app.contest.challenge().unwrap();
        let standings = challenge.standings();
        let singers = challenge.rounds[0].singers().into_iter();
        assert!(singers.map(|place| standings[place].wins == 1).eq(won));
        let round = contest_round(app.contest.game.as_ref().unwrap(), 0).unwrap();
        assert_eq!([0, 1].map(|side| round.singers[side].beaten == 1), won);
    }
}

#[test]
fn a_contest_shows_nothing_that_follows_other_points() {
    let mut app = app();
    for (mode, known) in [(Mode::Duel, true), (Mode::LinePoints, false)] {
        party(&mut app, mode, &[1, 1]);
        begin(&mut app);
        let Screen::Gameplay(session) = &mut app.screen else {
            panic!("nobody sings");
        };
        let attainable = app.contest.attainable(&session.engine);
        assert_eq!(attainable, vec![10_000; if known { 2 } else { 0 }]);
        // Nobody sings, but the rules have given the second one points.
        for now_ms in [0.0, 60_000.0] {
            session.audio.clock().set_position_ms(now_ms);
            for player in 0..2 {
                session.engine.record_pitch(player, None);
            }
            session.present(16.0, &[0, 3_000], false);
        }
        let crown = session.show.crown.expect("everybody has finished a line");
        assert_eq!(crown.player, 1);
    }
}

/// A Challenge with one mode in every round.
fn challenge(app: &mut App, mode: Mode) {
    contest::save_modes(&mut app.settings, false, &[mode]);
    app.contest.game = None;
    app.game.state = AppState::ChallengeSetup;
    app.challenge_setup.players.focus = app.challenge_setup.players.start_focus();
    press(app, &[KeyCode::Enter]);
    assert_eq!(app.round_mode(), Some(mode));
}

#[test]
fn the_crown_after_the_last_note_goes_to_whoever_wins_the_round() {
    // Less than 50 points are a draw, but only in the Challenge.
    for (teams, scores, winner) in [
        (false, [5_000, 4_960], None),
        (false, [5_000, 4_950], Some(0)),
        (true, [5_000, 4_960], Some(0)),
    ] {
        let mut app = app();
        if teams {
            party(&mut app, Mode::Blind, &[1, 1]);
        } else {
            challenge(&mut app, Mode::Blind);
        }
        begin(&mut app);
        for now_ms in [0.0, 60_000.0] {
            let Screen::Gameplay(session) = &mut app.screen else {
                panic!("nobody sings");
            };
            session.audio.clock().set_position_ms(now_ms);
            for player in 0..2 {
                session.engine.record_pitch(player, None);
            }
            judge(&mut app, now_ms, &scores);
            let Screen::Gameplay(session) = &mut app.screen else {
                panic!("nobody sings");
            };
            session.present(16.0, &scores, false);
        }
        let Screen::Gameplay(session) = &app.screen else {
            panic!("nobody sings");
        };
        assert_eq!(session.show.crown.map(|crown| crown.player), winner);
        app.results = session.result_rows();
        for (row, score) in app.results.iter_mut().zip(scores) {
            row.score = score;
        }
        app.finish_contest_round();
        // The table says the same.
        let round = &app.contest.game.as_ref().unwrap().core().rounds[0];
        let alone = round.winners() == [true, false];
        assert_eq!(alone, winner.is_some());
    }
}

#[test]
fn a_result_counts_once() {
    let mut app = app();
    challenge(&mut app, Mode::Duel);
    begin(&mut app);
    app.results = session(&app).result_rows();
    for _ in 0..2 {
        app.finish_contest_round();
        assert_eq!(app.game.state, AppState::ChallengeTable);
        assert_eq!(app.contest.challenge().unwrap().completed, 1);
    }
}

/// Nobody knows how that can happen, so a debug build stops.
#[test]
#[cfg_attr(debug_assertions, should_panic(expected = "round 0: Singers"))]
fn a_result_that_is_lost_leaves_the_round_open() {
    let mut app = app();
    challenge(&mut app, Mode::Duel);
    begin(&mut app);
    let song = app.game.session.song_index;
    app.contest.challenge_mut().unwrap().rounds[0].seats[1].singer = None;
    app.finish_song();
    assert_eq!(app.game.state, AppState::ChallengeRound);
    assert_eq!(app.contest.notice, Some(NO_RESULT));
    let challenge = app.contest.challenge().unwrap();
    assert_eq!((challenge.completed, challenge.rounds[0].song()), (0, song));
}

#[test]
fn whoever_is_out_can_reach_no_more_points() {
    let mut app = app();
    party(&mut app, Mode::Behind1000, &[1, 1, 1]);
    begin(&mut app);
    let (_, ended) = judge(&mut app, 100.0, &[3_000, 2_500, 1_500]);
    assert!(!ended, "two are still in");
    judge(&mut app, 200.0, &[3_000, 2_500, 2_600]);
    let Screen::Gameplay(session) = &app.screen else {
        panic!("nobody sings");
    };
    let attainable = app.contest.attainable(&session.engine);
    assert_eq!(attainable, [10_000, 10_000, 1_500]);
}

#[test]
fn a_medley_of_a_contest_respects_the_medley_tags() {
    let mut app = app();
    for song in &mut app.game.library[6..] {
        song.medley.as_mut().unwrap().automatic = true;
    }
    app.settings.medley_tagged = true;
    let check = |app: &mut App, mode: Mode| {
        // The choice of the start holds for the whole contest.
        app.settings.medley_tagged = false;
        press(app, &vec![KeyCode::KeyR; Songs::wanted(mode)]);
        press(app, &[KeyCode::Enter]);
        app.settings.medley_tagged = true;
        let first = app.game.session.song_index.unwrap();
        let songs = app.medley.remaining.iter().copied().chain([first]);
        let songs: Vec<_> = songs.collect();
        assert_eq!(songs.len(), 5);
        assert!(songs.iter().all(|song| *song < 6), "{songs:?}");
        app.leave_medley(None, false);
    };
    let challenge = |app: &mut App| {
        let modes = contest::selected_modes(&app.settings, true);
        contest::save_modes(&mut app.settings, false, &modes);
        app.game.state = AppState::ChallengeSetup;
        app.challenge_setup.players.focus = app.challenge_setup.players.start_focus();
        press(app, &[KeyCode::Enter]);
        app.contest.challenge().unwrap().rounds[0].mode
    };
    // The players draw all songs of the first one and only one of the other.
    for mode in [Mode::Medley, Mode::MedleySurprise] {
        app.contest.game = None;
        party(&mut app, mode, &[1, 1]);
        check(&mut app, mode);
        assert_eq!(challenge(&mut app), mode);
        check(&mut app, mode);
    }

    // Four songs are too few for a medley.
    for song in &mut app.game.library[4..] {
        song.medley.as_mut().unwrap().automatic = true;
    }
    assert_eq!(challenge(&mut app), Mode::Duel);
    app.contest.game = None;
    app.contest = Contest::new(&app.settings);
    app.open_party();
    press(&mut app, &[KeyCode::Enter]);
    let party = app.contest.party().unwrap();
    assert_eq!(party.rounds[0].mode, Mode::Duel);
}

#[test]
fn a_full_bar_rings_once() {
    use rsing_audio::Sound;
    for (mode, expected) in [
        (Mode::PitchPerfect, vec![Sound::Star(4)]),
        (Mode::LineBonus, vec![]),
    ] {
        let mut app = app();
        party(&mut app, mode, &[1, 1]);
        begin(&mut app);
        let Screen::Gameplay(session) = &mut app.screen else {
            panic!("nobody sings");
        };
        // Both singers fill the bar with the same line.
        let line = [(0, 1.0), (1, 1.0)];
        let referee = app.contest.referee.as_mut().unwrap();
        for _ in 0..3 {
            referee.update(Progress {
                lines: &line,
                ..Default::default()
            });
        }
        sing_first_line(session);
        app.observe_sounds();
        app.sounds.take_played();
        judge(&mut app, 3_000.0, &[0, 0]);
        app.observe_sounds();
        assert_eq!(app.sounds.take_played(), expected, "{mode:?}");
        judge(&mut app, 3_100.0, &[0, 0]);
        app.observe_sounds();
        assert_eq!(app.sounds.take_played(), [], "only once");
    }
}

/// Pictures for looking at the pages, see the scenes of the main tests.
pub(crate) const SCENES: [&str; 12] = [
    "party-setup",
    "party-setup-three",
    "party-options",
    "party-modes",
    "party-modes-collage",
    "party-modes-none-collage",
    "party-modes-locked",
    "party-round-empty",
    "party-round",
    "party-round-medley",
    "party-table",
    "party-final",
];

#[allow(clippy::too_many_arguments)]
pub(crate) fn scene(
    name: &str,
    entries: &[SongIndexEntry],
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let names = [
        "Alex", "Sam", "Kim", "Robin", "Charlie", "Jules", "Taylor", "Morgan",
    ];
    let three = name != "party-setup";
    let settings = rsing_library::Settings {
        party_player_names: names.map(String::from).to_vec(),
        party_teams: if three { vec![3, 2, 3] } else { vec![4, 4] },
        party_rounds: 20,
        contest_handicap: name == "party-options",
        ..Default::default()
    };
    let mut contest = Contest::new(&settings);
    let options = Options {
        modes: if name == "party-round-medley" {
            vec![Mode::MedleyBlindSurprise]
        } else if name == "party-modes-none-collage" {
            Vec::new()
        } else {
            Mode::standard_selection()
        },
        ..Options::from_settings(&settings, true)
    };
    let teams = contest.setup.teams();
    let all: Vec<_> = (0..entries.len()).collect();
    let roster = names.map(String::from).to_vec();
    let mut party = Party::new(roster, teams, 20, 3, options.clone(), 9).unwrap();
    let done = match name {
        "party-final" => 20,
        "party-table" => 7,
        _ => 4,
    };
    for round in 0..done {
        while !party.ready() && party.draw_song(&all, 0.5, None) {}
        // A small library has too few songs for a medley.
        let mode = party.current().unwrap().mode;
        let missing = Songs::wanted(mode).saturating_sub(party.rounds[round].songs.drawn.len());
        party.rounds[round].songs.drawn.extend(vec![0; missing]);
        let scores = [7_310, 6_880, 8_040].map(|score| (score * (round as i64 + 3)) % 9_000);
        let teams = party.sides.len();
        let verdict = Verdict::of_scores(mode, &scores[..teams]);
        party.record(round, verdict).unwrap();
    }
    if name == "party-round" || name == "party-round-medley" {
        party.draw_song(&all, 0.2, None);
    }
    party.presentation_ms = 400.0;
    contest.game = Some(party.into());
    if name == "party-modes-locked" {
        contest.medley_songs = 4;
        let medley = Mode::ALL.iter().position(|mode| *mode == Mode::Medley);
        contest.mode = ModeTarget::Mode(medley.unwrap());
    }
    contest.page = match name {
        "party-options" => Page::Options,
        _ if name.starts_with("party-modes") => Page::Modes,
        "party-table" | "party-final" => Page::Table,
        _ if name.starts_with("party-round") => Page::Round,
        _ => Page::Setup,
    };
    draw(
        &contest,
        &options,
        "medium",
        entries,
        false,
        name.ends_with("-collage"),
        gpu,
        text,
        list,
        w,
        h,
        hits,
    );
}
