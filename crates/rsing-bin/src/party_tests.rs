use super::*;
use crate::contest_record::contest_round;
use rsing_library::SongIndexEntry;
use rsing_ui::contest::Songs;

pub(crate) fn library(count: usize) -> Vec<SongIndexEntry> {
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
    // Simulate the legacy setup, before a saved lineup takes precedence.
    app.settings.contest_setups = Default::default();
    contest::save_modes(&mut app.settings, true, &[mode]);
    app.settings.party_player_names.clear();
    app.settings.party_player_ids.clear();
    app.settings.party_teams = sizes.to_vec();
    app.settings.party_rounds = 2;
    app.contest = Contest::new(&app.settings);
    app.open_party();
    app.key_down(KeyCode::Enter, None);
    assert_eq!(app.contest.page, Page::Round);
    let party = app.contest.party().unwrap();
    assert!(party.rounds.iter().all(|round| round.mode == mode));
}

#[test]
fn the_player_page_offers_pause_or_resume_according_to_presence() {
    use rsing_ui::people::Target::{Here, Pause};
    let mut app = app();
    party(&mut app, Mode::Duel, &[2, 2]);
    for (available, stale) in [(Pause, Here), (Here, Pause)] {
        app.open_people(Some(0));
        let page = &app.intermission.page;
        assert_eq!(page.focus, available);
        assert!(page
            .controls(app.contest.game.as_ref().unwrap())
            .iter()
            .all(|(button, _)| *button != stale));
        app.intermission_press(stale);
        assert_eq!(app.intermission.page.focus, available);
        app.intermission_key(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::Party);
        assert_eq!(app.contest.page, Page::Round);
        assert_eq!(
            app.contest.game.as_ref().unwrap().core().people[0].here(),
            available == Here
        );
    }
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

#[test]
fn a_voice_in_one_excerpt_is_enough_and_a_waived_phone_is_decided() {
    let mut app = app();
    app.game.players.names = vec!["A".into(), "B".into()];
    let mut song = session(&app);
    app.medley.enabled = true;
    app.medley.remaining.push_back(1);
    app.medley.end_ms = Some(0.0);
    song.engine.samples[0].push(rsing_scoring::PitchSample {
        time_ms: 0.0,
        pitch: Some(5.0),
    });
    assert!(app.unheard(&song).is_none());
    app.medley.remaining.clear();
    song.engine.samples[0].clear();
    assert_eq!(app.unheard(&song).as_deref(), Some("B"));
    app.intermission.waived = vec![false, true];
    assert!(app.unheard(&song).is_none());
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
        assert_eq!(app.game.state, AppState::Results);
        assert_eq!(app.contest.party().unwrap().completed, round + 1);
        assert!(app.results_media.is_some());
        app.show_for(6000.);
        press(&mut app, &[KeyCode::KeyR]);
        assert_eq!(app.game.state, AppState::Results);
        press(&mut app, &[KeyCode::Enter]);
        assert_eq!(app.game.state, AppState::Party);
        assert_eq!(app.contest.page, Page::Table);
        assert_eq!(app.contest.party().unwrap().completed, round + 1);
        assert!(app.results_media.is_none());
        if round == 0 {
            press(&mut app, &[KeyCode::ArrowRight, KeyCode::Enter]);
            assert_eq!(app.game.state, AppState::ConfirmPartyExit);
            press(&mut app, &[KeyCode::Escape]);
            assert_eq!(
                app.contest.controls.focus,
                rsing_ui::contest_screen::Focus::Leave
            );
            press(&mut app, &[KeyCode::ArrowLeft, KeyCode::Enter]);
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
    assert_eq!(app.game.state, AppState::Results);
    app.show_for(6000.);
    press(&mut app, &[KeyCode::Escape]);
    assert_eq!(app.game.state, AppState::ChallengeTable);
    assert!(app.counts_as_record());
    let round = contest_round(app.contest.game.as_ref().unwrap(), 0).unwrap();
    assert_eq!((round.mode.as_str(), round.jokers), ("duel", Some(5)));
}

#[test]
fn closing_the_window_ignores_the_option_to_count_aborted_rounds() {
    let mut app = app();
    app.settings.aborted_counts = true;
    party(&mut app, Mode::Duel, &[1, 1]);
    begin(&mut app);
    judge(&mut app, 100., &[900, 1000]);
    app.contest.judged = vec![1, 1];
    let round = app.contest.party().unwrap().current().unwrap().clone();
    app.request_statistics_quit();
    let game = app.contest.party().unwrap();
    assert_eq!(game.completed, 0);
    let after = game.current().unwrap();
    assert_eq!(
        (after.song(), after.jokers, after.singers()),
        (round.song(), round.jokers, round.singers())
    );
}

#[test]
fn closing_on_silence_repeats_the_round_even_during_the_outro() {
    for already_asked in [false, true] {
        let mut app = app();
        app.settings.aborted_counts = true;
        party(&mut app, Mode::Duel, &[1, 1]);
        begin(&mut app);
        let Screen::Gameplay(session) = &mut app.screen else {
            unreachable!()
        };
        session.audio_started = true;
        session.playback.skippable = true;
        session.audio.clock().advance_ms(5000.);
        session.engine.process_block(&[Vec::new(), Vec::new()]);
        assert!(session.engine.all_decided());
        let song = app.game.session.song_index;
        if already_asked {
            app.finish_song();
            assert_eq!(app.game.state, AppState::ContestBreak);
        }
        app.request_statistics_quit();
        let game = app.contest.party().unwrap();
        assert_eq!(game.completed, 0);
        assert_eq!(game.current().unwrap().song(), song);
        assert_eq!(app.game.state, AppState::Party);
    }
}

#[test]
fn the_singers_decide_before_a_silent_round_is_counted() {
    use rsing_ui::people::Target;
    for choice in [Target::Repeat, Target::CountRound] {
        let mut app = app();
        party(&mut app, Mode::Duel, &[1, 1]);
        begin(&mut app);
        let Screen::Gameplay(session) = &mut app.screen else {
            unreachable!()
        };
        session.audio_started = true;
        session.engine.record_pitch(0, Some(0.));
        let song = app.game.session.song_index;
        app.finish_song();
        assert_eq!(app.game.state, AppState::ContestBreak);
        assert_eq!(app.contest.party().unwrap().completed, 0);
        app.mouse_action(rsing_ui::pointer::Action::Intermission(choice));
        let party = app.contest.party().unwrap();
        assert_eq!(party.completed, usize::from(choice == Target::CountRound));
        assert_eq!(party.rounds[0].song(), song);
    }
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
        assert_eq!(app.game.state == AppState::Results, counts);
        if counts {
            assert!(!app.counts_as_record());
            app.show_for(6000.);
            press(&mut app, &[KeyCode::Enter]);
            assert_eq!(app.contest.page, Page::Table);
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
    assert_eq!(app.game.state, AppState::Results);
    assert!(app.medley.enabled);
    assert!(app.results_screen.pages.top.is_empty());
    app.show_for(6000.);
    app.mouse_action(rsing_ui::pointer::Action::NextStep(
        rsing_ui::results::NextStep::Songs,
    ));
    assert!(!app.medley.enabled);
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
    assert_eq!(app.contest_options(false).difficulty, "medium");
    assert_eq!(
        app.settings.difficulty, "easy",
        "normal singing has its own level"
    );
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
    assert!(matches!(shown(&app), Source::Playlist {songs,..} if songs.is_empty()));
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
fn team_names_are_editable_by_keyboard_and_pad_and_saved_by_mode() {
    use crate::gamepad::tests::{press as pad, KeysAgain};
    use rsing_platform::gamepad::Button;
    let _reset = KeysAgain;
    let mut app = app();
    let modes = [
        ContestKind::League,
        ContestKind::Teams,
        ContestKind::TicTacToe,
    ];
    for kind in modes {
        app.open_contest_setup(kind);
        let pen = Target::Setup(Control::TeamName(0));
        app.party_click(pen);
        for letter in format!("  {}  ", kind.code()).chars() {
            let key = match letter {
                'm' => KeyCode::KeyM,
                't' => KeyCode::KeyT,
                _ => KeyCode::KeyX,
            };
            app.key_down(key, Some(letter));
        }
        press(&mut app, &[KeyCode::Enter]);
        assert!(!app.panel_open());
        app.party_click(pen);
        app.key_down(KeyCode::Backspace, None);
        press(&mut app, &[KeyCode::Escape]);
        assert_eq!(app.contest.setup.team_name(0), kind.code());
        app.contest.setup.set_focus(Control::TeamName(1));
        pad(&mut app, Button::South);
        assert!(app.gamepad.letters().is_some());
        pad(&mut app, Button::South);
        pad(&mut app, Button::Start);
        assert!(!app.panel_open());
        assert_eq!(app.contest.setup.team_names[1].chars().count(), 1);
    }
    for kind in modes {
        app.open_contest_setup(kind);
        assert_eq!(app.contest.setup.team_name(0), kind.code());
        app.party_click(Target::Setup(Control::TeamName(1)));
        press(&mut app, &[KeyCode::Backspace, KeyCode::Enter]);
        assert!(app.settings.contest_setups.kinds[kind.code()].team_names[1].is_empty());
        app.party_click(Target::Setup(Control::Start));
        let core = app.contest.game.as_ref().unwrap().core();
        assert_eq!(core.team_name(0), kind.code());
        assert_eq!(core.team_name(1), "Team 2");
        app.contest.game = None;
    }
}

#[test]
fn league_team_names_are_reachable_on_the_d_pad_with_unnamed_players() {
    use crate::gamepad::tests::{press as pad, KeysAgain};
    use rsing_platform::gamepad::Button;

    let _reset = KeysAgain;
    for size in [1, 2] {
        let mut app = app();
        app.settings.contest_setups.names = vec![String::new(); size * 2];
        app.settings.contest_setups.teams = vec![size; 2];
        app.open_contest_setup(ContestKind::League);
        assert_eq!(app.contest.setup.focus(), Control::Start);
        pad(&mut app, Button::Up);
        assert_eq!(app.contest.setup.focus(), Control::Player(1));
        pad(&mut app, Button::Left);
        pad(&mut app, Button::Up);
        assert_eq!(app.contest.setup.focus(), Control::TeamName(0));
        pad(&mut app, Button::Right);
        assert_eq!(app.contest.setup.focus(), Control::Size(0));
        pad(&mut app, Button::Right);
        assert_eq!(app.contest.setup.focus(), Control::TeamName(1));
        assert_eq!(app.contest.setup.sizes, [size, size]);
        assert!(app.contest.setup.players.names.iter().all(String::is_empty));
    }
}

#[test]
fn teams_can_fill_every_slot_and_keep_thirty_profiles() {
    let mut app = app();
    app.open_party();
    for team in 0..2 {
        app.party_click(Target::Change(Control::Size(team), 30));
    }
    assert_eq!(app.contest.setup.sizes, [10, 10]);
    app.party_click(Target::Setup(Control::AddTeam));
    app.party_click(Target::Setup(Control::AddTeam)); // A second click must not remove it.
    assert_eq!(app.contest.setup.focus(), Control::Size(2));
    assert_eq!(app.contest.setup.sizes, [10; 3]);
    let players = &mut app.contest.setup.players;
    for i in 0..30 {
        players.names[i] = format!("Singer {i}");
        players.profile_ids[i] = Some(format!("id_{i}"));
    }
    app.save_setup_profiles();
    app.open_party();
    let players = &app.contest.setup.players;
    assert_eq!(players.num_players, 30);
    assert_eq!(players.profile_ids[29].as_deref(), Some("id_29"));
    app.party_click(Target::Setup(Control::Start));
    let core = app.contest.game.as_ref().unwrap().core();
    assert_eq!(core.people.len(), 30);
    assert_eq!(core.sides[2].members.len(), 10);
    assert_eq!(core.name(29), "Singer 29");
}

#[test]
fn both_challenges_limit_saved_and_live_singers_to_inputs_and_sides() {
    for kind in [ContestKind::Single, ContestKind::League] {
        let mut app = app();
        let single = kind == ContestKind::Single;
        let saved = &mut app.settings.contest_setups;
        saved.names = (0..8).map(|p| format!("Singer {p}")).collect();
        saved.teams = vec![1; 8];
        saved.edit(kind, |prefs| prefs.singers = Some(6));
        app.contest.microphones = Some(4);
        app.open_contest_setup(kind);
        let at_once = |app: &App| {
            if single {
                app.challenge_setup.singers
            } else {
                app.contest.setup.singers
            }
        };
        let change = |app: &mut App, delta| {
            if single {
                app.change_single(1, delta);
            } else {
                app.party_click(Target::Change(Control::Singers, delta));
            }
        };
        assert_eq!(at_once(&app), 4);
        app.contest.microphones = Some(3);
        app.limit_setup_singers();
        assert_eq!(at_once(&app), 3);
        app.contest.microphones = Some(1);
        app.limit_setup_singers();
        assert_eq!(at_once(&app), 2);
        app.contest.microphones = Some(8);
        change(&mut app, 8);
        assert_eq!(at_once(&app), 6);
        if single {
            app.change_single(0, -5);
            app.change_single(3, 1);
        } else {
            app.party_click(Target::Change(Control::Teams, -5));
            app.party_click(Target::Change(Control::Rounds, 1));
        }
        assert_eq!(at_once(&app), 3);
        let rounds = |app: &App| {
            if single {
                app.challenge_setup.rounds
            } else {
                app.contest.setup.rounds
            }
        };
        let manual = rounds(&app);
        change(&mut app, 1);
        assert_eq!(at_once(&app), 3);
        assert_eq!(rounds(&app), manual);
        app.contest.microphones = Some(0);
        if single {
            app.challenge_setup.players.focus = app.challenge_setup.players.start_focus();
        } else {
            app.contest.setup.set_focus(Control::Start);
        }
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.contest.game.as_ref().unwrap().singers().len(), 2);
    }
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
    assert_eq!(app.settings.contest_setups.teams[1], before + 1);
    assert_eq!(app.settings.party_teams[1], before as i64);
    app.party_click(Target::Change(Control::Rounds, 1));
    assert_eq!(app.settings.contest_setups.kinds["teams"].rounds, Some(11));
    assert_eq!(app.settings.party_rounds, 10);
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
        (Mode::AtMost3000, false),
        (Mode::PitchPerfect, false),
        (Mode::MusicOff, false),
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
fn a_lead_round_without_an_early_stop_still_counts_only_for_the_contest() {
    let mut app = app();
    party(&mut app, Mode::Lead1000, &[1, 1]);
    begin(&mut app);
    judge(&mut app, 100.0, &[1_500, 1_000]);
    app.finish_song();
    assert!(!app.counts_as_record());
    assert_eq!(app.contest.party().unwrap().completed, 1);
    assert_eq!(app.game.state, AppState::Results);
    assert!(app.results_screen.pages.top.is_empty());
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
        assert_eq!(app.results_screen.round.as_ref().unwrap().winners, won);
    }
}

#[test]
fn the_cards_follow_the_rule_even_when_the_highest_score_loses() {
    let mut app = app();
    party(&mut app, Mode::AtMost3000, &[1, 1]);
    begin(&mut app);
    app.results = session(&app).result_rows();
    app.record_verdict(Verdict::of_scores(Mode::AtMost3000, &[7000, 2900]));
    let result = app.results_screen.round.as_ref().unwrap();
    assert_eq!(result.winners, [false, true]);
    assert!(result
        .headline
        .contains(&app.contest.party().unwrap().team_name(1)));
    assert_eq!(result.parts(1, &app.results[1]).notes, 2900);
    assert_eq!(app.results_steps(), [rsing_ui::results::NextStep::Songs]);
}

#[test]
fn a_group_match_closes_to_the_group_draw_without_replaying() {
    let mut app = navigation_round(ContestKind::Tournament, true);
    app.start_contest_round();
    app.results = session(&app).result_rows();
    let scores = [5200, 6000, 7400, 5100];
    app.record_verdict(Verdict::of_scores(Mode::Duel, &scores[..app.results.len()]));
    assert_eq!(app.game.state, AppState::Results);
    let result = app.results_screen.round.as_ref().unwrap();
    assert_eq!(result.winners.iter().filter(|&&w| w).count(), 1);
    app.show_for(6000.);
    app.key_down(KeyCode::Escape, None);
    assert_eq!(
        (app.game.state, app.contest.page),
        (AppState::Party, Page::Table)
    );
    let game = app.contest.game.as_ref().unwrap();
    assert_eq!(
        rsing_ui::contest_screen::table_label(game),
        "Group tournament"
    );
    assert_eq!(game.core().completed, 1);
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
fn challenge_medleys_cannot_be_exchanged_by_any_input() {
    use crate::gamepad::tests::{press as pad, KeysAgain};
    use rsing_platform::gamepad::Button;
    use rsing_ui::contest_screen::Focus;
    let _reset = KeysAgain;
    for mode in [Mode::Medley, Mode::MedleySurprise] {
        let mut app = app();
        challenge(&mut app, mode);
        for _ in 0..5 {
            if !app.contest.challenge().unwrap().ready() {
                press(&mut app, &[KeyCode::Enter]);
            }
        }
        let game = app.contest.game.as_ref().unwrap();
        assert!(game.core().ready());
        let drawn = game.core().current().unwrap().songs.drawn.clone();
        assert!(game.core().song_picker().is_none());
        assert!(!app
            .contest
            .controls
            .targets(game, false, None)
            .iter()
            .any(|(f, _)| matches!(f, Focus::Joker | Focus::Neighbor(_))));
        press(&mut app, &[KeyCode::KeyR, KeyCode::KeyJ]);
        pad(&mut app, Button::West);
        app.contest_press(Focus::Joker);
        assert_eq!(
            app.contest
                .challenge()
                .unwrap()
                .current()
                .unwrap()
                .songs
                .drawn,
            drawn
        );
        assert!(app.contest.notice.is_none());
        assert!(app.contest.controls.payment.is_none());
    }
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
        assert_eq!(app.game.state, AppState::Results);
        assert_eq!(app.contest.challenge().unwrap().completed, 1);
    }
    app.show_for(6000.);
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(app.game.state, AppState::ChallengeTable);
    assert_eq!(app.contest.challenge().unwrap().completed, 1);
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
pub(crate) const SCENES: [&str; 50] = [
    "party-phone-invitation",
    "party-phone-card",
    "party-league",
    "party-league-small",
    "party-league-three",
    "party-league-mixed",
    "party-league-full",
    "party-league-choose",
    "party-league-mics",
    "party-single-large",
    "party-single-six",
    "party-pay",
    "party-single-table",
    "party-setup",
    "party-setup-three",
    "party-setup-full",
    "party-setup-board",
    "party-setup-bracket",
    "party-league-options",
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
    "party-ttt",
    "party-ttt-round",
    "party-ttt-hidden",
    "party-ttt-won",
    "party-ttt-options",
    "party-bracket",
    "party-bracket-round",
    "party-bracket-second",
    "party-bracket-final",
    "party-bracket-options",
    "party-groups-setup",
    "party-groups-large-setup",
    "party-groups-large",
    "party-groups-wide-setup",
    "party-groups-wide",
    "party-groups-options",
    "party-groups",
    "party-groups-round",
    "party-groups-tie",
    "party-groups-final",
    "party-groups-won",
];

/// Synthetic input with a short pause. No microphone is opened for a picture.
pub(crate) fn mic_signals(count: usize) -> Vec<rsing_ui::contest_screen::MicSignal> {
    (0..count)
        .map(|seat| {
            let mut trace = rsing_ui::mic_test::Trace::default();
            for i in 0..=125 {
                let ms = i as f64 * 40.0;
                let phase = i as f64 * 0.12 + seat as f64;
                let voiced = !(46..55).contains(&(i + 2 * seat));
                trace.push(
                    ms,
                    voiced.then_some(3.0 * phase.sin() + (phase * 2.5).cos()),
                );
            }
            rsing_ui::contest_screen::MicSignal {
                level: 0.28 + ((seat * 3) % 5) as f32 * 0.14,
                note: trace.pitch(5000.0).map(rsing_pitch::pitch_to_note),
                sung: trace.lines(5000.0),
            }
        })
        .collect()
}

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
    if name == "party-setup-full" {
        let mut settings = rsing_library::Settings::default();
        settings.contest_setups.names = (1..=30).map(|i| format!("Singer {i}")).collect();
        settings.contest_setups.teams = vec![10; 3];
        let mut contest = Contest::new(&settings);
        contest.setup.set_focus(Control::Size(2));
        return draw(
            &contest,
            &Options::default(),
            None,
            &[],
            false,
            gpu,
            text,
            list,
            w,
            h,
            hits,
        );
    }
    if matches!(
        name,
        "party-setup-board" | "party-setup-bracket" | "party-league-options"
    ) {
        let kind = match name {
            "party-setup-board" => ContestKind::TicTacToe,
            "party-setup-bracket" => ContestKind::Tournament,
            _ => ContestKind::League,
        };
        let names = [
            "Alex", "Sam", "Kim", "Robin", "Charlie", "Jules", "Taylor", "Morgan", "Britt", "Lee",
            "Noah", "Eli", "Mia", "Max", "Luca", "Kai",
        ];
        let count = match kind {
            ContestKind::TicTacToe => 8,
            ContestKind::Tournament => 13,
            _ => 16,
        };
        let mut settings = rsing_library::Settings::default();
        settings.contest_setups.names = names[..count].iter().map(|s| s.to_string()).collect();
        settings.contest_setups.teams = if kind == ContestKind::League {
            vec![1, 3, 2, 3, 1, 1, 3, 2]
        } else {
            vec![4, 4]
        };
        let mut contest = Contest::new(&settings);
        contest.setup = Setup::from_settings(kind, &settings);
        if kind == ContestKind::League {
            contest.page = Page::Options;
            contest.option = OptionRow::Singers;
        }
        let mut options = Options::for_kind(&settings, kind);
        options.board.size = 4;
        return draw(
            &contest, &options, None, entries, false, gpu, text, list, w, h, hits,
        );
    }
    if name.starts_with("party-phone-") {
        use rsing_ui::party_screen::{Invitation, PhoneGuests};
        let dark =
            rsing_phone::server::picture("https://example.invalid/synthetic-dracanto-phone-setup")
                .unwrap();
        let guests = PhoneGuests {
            names: ["Alex", "Robin", "Kim", "Toni", "Jules", "Lev"]
                .map(str::to_owned)
                .to_vec(),
            page: 0,
        };
        if name == "party-phone-card" {
            let card = crate::phones::Card::Picture {
                dark: &dark,
                guests,
            };
            return crate::phones::draw(&card, gpu, text, list, w, h, hits);
        }
        let roster = ["Alex", "", "Kim", "", "", ""].map(str::to_owned);
        let invite = Invitation {
            guests,
            roster: &roster,
            picture: Some(&dark),
            back: false,
        };
        let scale = rsing_ui::viewport_scale(w, h);
        let mut canvas = rsing_ui::stats::Canvas {
            gpu,
            text,
            list,
            hits,
            scale,
            left: (w - 1280.0 * scale) / 2.0,
        };
        return invite.draw(&mut canvas);
    }
    // Give past rounds their own songs so the showcase entries stay available.
    let featured: Vec<_> = (0..entries.len()).collect();
    let past: Vec<_> = (entries.len()..entries.len() + 100).collect();
    let mut songs = entries.to_vec();
    songs.extend(library(past.len()));
    let entries = &songs[..];
    if name.starts_with("party-league") || name.starts_with("party-single") || name == "party-pay" {
        use rsing_ui::contest_screen::Controls;
        let mut settings = rsing_library::Settings::default();
        settings.contest_setups.names = (1..=24).map(|i| format!("Singer {i}")).collect();
        settings.contest_setups.teams = vec![3; 8];
        let sizes = match name {
            "party-league-small" => vec![1; 3],
            "party-league-three" => vec![3, 3, 2],
            "party-league-mixed" => vec![2, 1, 7, 3, 5, 6],
            "party-league-full" => vec![23, 1],
            _ => Vec::new(),
        };
        if !sizes.is_empty() {
            settings.contest_setups.names.truncate(sizes.iter().sum());
            for (slot, text) in settings
                .contest_setups
                .names
                .iter_mut()
                .zip(["Alex", "Sam", "Kim"])
            {
                *slot = text.into();
            }
            settings.contest_setups.teams = sizes;
            let mut contest = Contest::new(&settings);
            contest.for_party = true;
            contest.setup = Setup::from_settings(ContestKind::League, &settings);
            if name == "party-league-small" {
                contest.setup.rounds = 6;
            } else if name == "party-league-three" {
                for (i, name) in [
                    "Alex", "Sam", "Kim", "Robin", "Charlie", "Jules", "Taylor", "Morgan",
                ]
                .into_iter()
                .enumerate()
                {
                    contest.setup.players.names[i] = name.into();
                }
                contest.setup.set_focus(Control::Size(0));
            } else {
                contest.setup.team_names[0] = "Northern Lights".into();
                contest.setup.team_names[1] = "The Tiny Singing Dragons".into();
                contest.setup.set_focus(Control::TeamName(1));
            }
            contest.microphones = Some(2);
            return draw(
                &contest,
                &Options::default(),
                None,
                entries,
                false,
                gpu,
                text,
                list,
                w,
                h,
                hits,
            );
        }
        if name == "party-single-large" {
            let mut setup = App::saved_challenge_setup(&settings);
            setup.singers = 6;
            setup.reset_rounds();
            let scale = rsing_ui::viewport_scale(w, h);
            let mut canvas = rsing_ui::stats::Canvas {
                gpu,
                text,
                list,
                hits,
                scale,
                left: (w - 1280.0 * scale) / 2.0,
            };
            return rsing_ui::challenge_screen::setup_page(&setup, Some(6), &[], None, &mut canvas);
        }
        let mut contest = Contest::new(&settings);
        let kind = if name.starts_with("party-single") {
            ContestKind::Single
        } else if name == "party-pay" {
            ContestKind::Teams
        } else {
            ContestKind::League
        };
        contest.setup = Setup::from_settings(kind, &settings);
        contest.setup.singers = 6;
        contest.setup.reset_rounds();
        let count = contest.setup.players.num_players;
        let options = Options {
            choose_singers: name == "party-league-choose",
            ..Default::default()
        };
        let mut game = contest::Game::start(Start {
            kind,
            people: settings
                .contest_setups
                .names
                .iter()
                .take(count)
                .cloned()
                .map(Person::guest)
                .collect(),
            teams: contest.setup.teams(),
            at_once: if kind == ContestKind::Teams { 2 } else { 6 },
            rounds: 20,
            options: options.clone(),
            medley_songs: 0,
            seed: 42,
        })
        .unwrap();
        game.core_mut().offer_choices(entries, Vec::new());
        if name == "party-single-table" {
            for i in 0..5 {
                assert!(!game.draw(&past, 0.5, None));
                game.record(
                    i,
                    Verdict::of_scores(Mode::Duel, &[6300, 6900, 6950, 5290, 8900, 7500]),
                )
                .unwrap();
            }
        }
        assert!(!game.draw(&featured, 0.9, None));
        contest.page = match name {
            "party-league" => Page::Setup,
            "party-single-table" => Page::Table,
            _ => Page::Round,
        };
        contest.microphones = Some(if name == "party-league-mics" { 3 } else { 6 });
        contest.mic_signals = mic_signals(6);
        contest.mic_labels = (0..6)
            .map(|i| {
                if i < contest.microphones.unwrap() {
                    (format!("USB {}", i + 1), true)
                } else {
                    (rsing_ui::i18n::tr("No microphone").into(), false)
                }
            })
            .collect();
        contest.controls = Controls {
            payment: (name == "party-pay").then_some(None),
            neighbors: game.core().neighbors(&entries[..featured.len()]),
            ..Default::default()
        };
        contest.game = Some(game);
        return draw(
            &contest, &options, None, entries, false, gpu, text, list, w, h, hits,
        );
    }
    if name.starts_with("party-ttt")
        || name.starts_with("party-bracket")
        || name.starts_with("party-groups")
    {
        let mut contest = crate::board_screen::scene(name);
        if name.ends_with("-round") {
            let game = contest.game.as_mut().unwrap();
            assert!(!game.draw(&featured, 0.9, None));
            *game.presentation_ms() = 900.0;
            contest.controls.neighbors = game.core().neighbors(&entries[..featured.len()]);
            let count = game.singers().len();
            contest.mic_signals = mic_signals(count);
            contest.mic_labels = (1..=count).map(|i| (format!("USB {i}"), true)).collect();
        }
        contest.option = if name.starts_with("party-ttt") {
            OptionRow::BoardSize
        } else if name.starts_with("party-groups") {
            OptionRow::Modes
        } else {
            OptionRow::Consolation
        };
        let options = contest.game.as_ref().unwrap().options();
        return draw(
            &contest, options, None, entries, false, gpu, text, list, w, h, hits,
        );
    }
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
    let roster = names.map(String::from).to_vec();
    let mut party = Party::new(roster, teams, 20, 3, options.clone(), 9).unwrap();
    let done = match name {
        "party-final" => 20,
        "party-table" => 7,
        _ => 4,
    };
    for round in 0..done {
        while !party.ready() {
            assert!(party.draw_song(&past, 0.5, None));
        }
        let mode = party.current().unwrap().mode;
        let scores = [7_310, 6_880, 8_040].map(|score| (score * (round as i64 + 3)) % 9_000);
        let teams = party.sides.len();
        let verdict = Verdict::of_scores(mode, &scores[..teams]);
        party.record(round, verdict).unwrap();
    }
    if name == "party-round" || name == "party-round-medley" {
        assert!(party.draw_song(&featured, 0.2, None));
    }
    party.presentation_ms = 400.0;
    contest.mic_signals = mic_signals(party.sides.len());
    contest.mic_labels = (1..=party.sides.len())
        .map(|i| (format!("USB {i}"), true))
        .collect();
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
        None,
        entries,
        name.ends_with("-collage"),
        gpu,
        text,
        list,
        w,
        h,
        hits,
    );
}

#[test]
fn board_pages_keep_the_same_song_when_the_singers_look_back() {
    use rsing_ui::board_screen::Target as Board;
    use rsing_ui::contest::{Game, Stake};
    for entry in [Entry::TicTacToe, Entry::Tournament] {
        let mut app = app();
        crate::duet_rounds::press_menu(&mut app, entry);
        assert_eq!(app.contest.page, Page::Setup);
        press(&mut app, &[KeyCode::Enter]);
        assert_eq!(app.contest.page, Page::Table);
        let game = app.contest.game.as_ref().unwrap();
        match game {
            Game::TicTacToe(board) => {
                assert!(board.chooses());
                assert_eq!(board.sides[0].jokers, 5);
                press(&mut app, &[KeyCode::ArrowRight, KeyCode::Enter]);
                let game = app.contest.game.as_ref().unwrap();
                assert_eq!(game.core().current().unwrap().stake, Stake::Field(1));
            }
            Game::Tournament(bracket) => {
                assert!(bracket.options.modes.is_empty());
                assert_eq!(bracket.sides[0].jokers, 3);
                app.party_click(Target::Board(Board::Continue));
            }
            _ => panic!("wrong game"),
        }
        let current = |app: &App| {
            let game = app.contest.game.as_ref().unwrap();
            let round = game.core().current().unwrap();
            assert!(round.ready());
            (
                round.stake,
                round.song(),
                game.singers(),
                game.core().sides.clone(),
            )
        };
        assert_eq!(app.contest.page, Page::Round);
        let drawn = current(&app);
        app.party_click(Target::Action(rsing_ui::contest_screen::Focus::Table));
        assert_eq!(app.contest.page, Page::Table);
        app.party_click(Target::Board(Board::Field(0)));
        assert_eq!(app.contest.page, Page::Table);
        app.party_click(Target::Board(Board::People));
        assert_eq!(app.game.state, AppState::ContestBreak);
        press(&mut app, &[KeyCode::Enter]);
        let game = app.contest.game.as_ref().unwrap();
        assert_eq!(app.contest.board_focus.target(game), Board::People);
        press(&mut app, &[KeyCode::Escape]);
        assert_eq!(app.contest.page, Page::Round);
        assert_eq!(current(&app), drawn);
        app.party_click(Target::Action(rsing_ui::contest_screen::Focus::Table));
        press(&mut app, &[KeyCode::Escape]);
        assert_eq!(app.contest.page, Page::Round);
        assert_eq!(current(&app), drawn);
        press(&mut app, &[KeyCode::Escape]);
        assert!(!app.contest.board_focus.from_round);
        app.party_click(Target::Board(Board::Leave));
        assert_eq!(app.game.state, AppState::ConfirmPartyExit);
        press(&mut app, &[KeyCode::Escape]);
        let game = app.contest.game.as_ref().unwrap();
        assert_eq!(app.contest.board_focus.target(game), Board::Leave);
        assert_eq!(current(&app), drawn);
    }
}

/// Open a ready round, including round one of a 16-player tournament.
fn navigation_round(kind: ContestKind, groups: bool) -> App {
    let mut app = app();
    let count = match kind {
        ContestKind::Tournament => 16,
        ContestKind::Teams => 30,
        _ => 6,
    };
    let teams = kind.limits().teams.map_or(0, |teams| *teams.end().min(&3));
    let mut game = contest::Game::start(Start {
        kind,
        people: (0..count)
            .map(|p| Person::guest(format!("Singer {p}")))
            .collect(),
        teams: (0..teams)
            .map(|t| (t..count).step_by(teams).collect())
            .collect(),
        at_once: if groups { 4 } else { 2 },
        rounds: 4,
        medley_songs: 0,
        options: Options {
            groups,
            jokers: kind.jokers().map_or(0, |(_, usual)| usual),
            ..Default::default()
        },
        seed: 3,
    })
    .unwrap();
    if let contest::Game::TicTacToe(board) = &mut game {
        assert!(board.choose_field(4));
    }
    game.draw(&[1, 2, 3], 0.0, None);
    assert!(game.core().ready());
    app.contest.begin(game);
    app.show_contest(Page::Round);
    app
}

pub(crate) fn board_result(rows: &mut [rsing_ui::ResultRow]) -> rsing_ui::results::RoundResult {
    let mut app = navigation_round(ContestKind::TicTacToe, false);
    let game = app.contest.game.as_mut().unwrap();
    let scores = rows.iter().map(|row| row.score).collect::<Vec<_>>();
    game.record(0, Verdict::of_scores(Mode::Duel, &scores))
        .unwrap();
    rsing_ui::results::RoundResult::new(game, 0, rows).unwrap()
}

#[test]
fn round_shortcuts_keep_the_selected_song_and_focus_for_every_contest() {
    use crate::gamepad::tests::{press as pad, KeysAgain};
    use rsing_platform::gamepad::Button;
    use rsing_ui::contest_screen::Focus;

    let _reset = KeysAgain;
    for (kind, groups) in ContestKind::ALL
        .into_iter()
        .map(|kind| (kind, false))
        .chain([(ContestKind::Tournament, true)])
    {
        let mut app = navigation_round(kind, groups);
        app.set_round_focus(Focus::People);
        let snapshot = |app: &App| {
            let round = app.contest.game.as_ref().unwrap().core().current().unwrap();
            (
                app.game.state,
                app.contest.page,
                app.contest.controls.focus,
                round.stake,
                round.song(),
                round.singers(),
                round.jokers,
            )
        };
        let before = snapshot(&app);
        for controller in [false, true] {
            if controller {
                pad(&mut app, Button::LeftTrigger);
            } else {
                app.key_down(KeyCode::KeyM, Some('m'));
            }
            assert_eq!(app.game.state, AppState::PitchTest, "{kind:?}");
            app.key_down(KeyCode::Escape, None);
            assert_eq!(snapshot(&app), before);
            if controller {
                pad(&mut app, Button::RightTrigger);
            } else {
                app.key_down(KeyCode::KeyT, Some('t'));
            }
            if before.0 == AppState::ChallengeRound {
                assert_eq!(app.game.state, AppState::ChallengeTable);
            } else {
                assert_eq!(app.game.state, AppState::Party);
                assert_eq!(app.contest.page, Page::Table);
            }
            assert!(app.contest.controls.from_round);
            if controller {
                pad(&mut app, Button::East);
            } else {
                app.key_down(KeyCode::Enter, None);
            }
            assert_eq!(snapshot(&app), before);
        }
    }
}

#[test]
fn round_shortcuts_stay_out_of_joker_and_singer_dialogs() {
    let mut app = navigation_round(ContestKind::Teams, false);
    let shortcuts = |app: &mut App| {
        press(app, &[KeyCode::KeyM, KeyCode::KeyT]);
        assert_eq!(app.game.state, AppState::Party);
        assert_eq!(app.contest.page, Page::Round);
    };
    app.contest.controls.payment = Some(None);
    shortcuts(&mut app);
    assert_eq!(app.contest.controls.payment, Some(None));
    app.contest.controls.payment = None;
    let core = app.contest.game.as_mut().unwrap().core_mut();
    core.options.choose_singers = true;
    assert!(core.choose_again());
    assert!(core.chooser().is_some());
    shortcuts(&mut app);
}

#[test]
fn repeated_back_saves_the_round_and_reaches_the_main_menu_without_a_loop() {
    use crate::gamepad::tests::{press as pad, KeysAgain};
    use rsing_library::saved_states::Keeper;
    use rsing_platform::gamepad::Button;
    use rsing_ui::contest_screen::Focus;
    let _reset = KeysAgain;
    for (kind, groups) in ContestKind::ALL
        .into_iter()
        .map(|kind| (kind, false))
        .chain([(ContestKind::Tournament, true)])
    {
        for input in 0..3 {
            let back = |app: &mut App| match input {
                0 => app.key_down(KeyCode::Escape, None),
                1 => pad(app, Button::East),
                _ => app.mouse_button(winit::event::MouseButton::Right, true),
            };
            let home = tempfile::tempdir().unwrap();
            let mut app = navigation_round(kind, groups);
            app.saved_states.keeper = Keeper::new(home.path().to_owned());
            let round = app.game.state;
            let snapshot = |app: &App| {
                let core = app.contest.game.as_ref().unwrap().core();
                let current = core.current().unwrap();
                (
                    core.id.clone(),
                    current.stake,
                    current.song(),
                    current.singers(),
                    current.jokers,
                )
            };
            let before = snapshot(&app);
            app.party_click(Target::Action(Focus::Table));
            back(&mut app);
            assert_eq!(app.game.state, round);
            assert_eq!(snapshot(&app), before);
            back(&mut app);
            if matches!(kind, ContestKind::TicTacToe | ContestKind::Tournament) {
                assert_eq!(app.game.state, AppState::Party);
                assert_eq!(app.contest.page, Page::Table);
                assert!(!app.contest.board_focus.from_round);
                back(&mut app);
            }
            assert!(app
                .saved_states
                .keeper
                .wait(std::time::Duration::from_secs(3)));
            app.follow_saved_page();
            assert_eq!(
                app.game.state,
                AppState::PartyMenu,
                "{kind:?} groups={groups}"
            );
            back(&mut app);
            assert_eq!(app.game.state, AppState::MainMenu);
            // Reopen from disk through a fresh keeper, not from its write queue.
            app.saved_states.keeper = Keeper::new(home.path().to_owned());
            app.continue_contest(kind);
            assert_eq!(app.game.state, AppState::ContestBreak, "{kind:?}");
            assert_eq!(snapshot(&app), before);
        }
    }
}

#[test]
fn back_from_setup_and_regular_standings_never_opens_another_round() {
    for kind in ContestKind::ALL {
        let mut app = app();
        app.open_contest_setup(kind);
        let setup = app.game.state;
        app.open_contest_options(kind != ContestKind::Single);
        app.open_mode_list(false);
        press(&mut app, &[KeyCode::Escape]);
        assert_eq!(app.contest.page, Page::Options);
        press(&mut app, &[KeyCode::Escape]);
        assert_eq!(app.game.state, setup);
        press(&mut app, &[KeyCode::Escape, KeyCode::Escape]);
        assert_eq!(app.game.state, AppState::MainMenu);
        let mut app = navigation_round(kind, false);
        app.show_contest(Page::Table);
        press(&mut app, &[KeyCode::Escape]);
        assert_eq!(app.game.state, AppState::PartyMenu);
    }
}

#[test]
fn a_failed_or_unowned_save_keeps_the_contest_open_until_retry() {
    use crate::saved_states::SavedStates;
    use rsing_library::saved_states::Progress;
    use std::time::{Duration, Instant};
    let home = tempfile::tempdir().unwrap();
    let mut app = navigation_round(ContestKind::Single, false);
    app.saved_states = SavedStates::wait_in(home.path().to_owned());
    let back = |app: &mut App| app.key_down(KeyCode::Escape, None);
    back(&mut app);
    assert_eq!(app.game.state, AppState::ChallengeRound);
    let id = app.contest.game.as_ref().unwrap().core().id.clone();
    app.saved_states.own();
    let file = rsing_library::saved_contests::file_of(ContestKind::Single);
    let obstacle = home.path().join(&file);
    std::fs::create_dir_all(&obstacle).unwrap();
    back(&mut app);
    let started = Instant::now();
    while app.saved_states.keeper.progress(&file) == Progress::Writing {
        assert!(started.elapsed() < Duration::from_secs(3));
        std::thread::yield_now();
    }
    app.follow_saved_page();
    assert_eq!(app.saved_states.keeper.progress(&file), Progress::Refused);
    assert_eq!(app.game.state, AppState::ChallengeRound);
    assert_eq!(app.contest.game.as_ref().unwrap().core().id, id);
    std::fs::remove_dir(&obstacle).unwrap();
    assert!(app.saved_states.keeper.wait(Duration::from_secs(3)));
    back(&mut app);
    assert_eq!(app.game.state, AppState::PartyMenu);
    assert!(obstacle.is_file());
}

#[test]
fn a_singer_card_returns_to_its_opener_in_every_contest() {
    use crate::gamepad::tests::{press as pad, KeysAgain};
    use rsing_platform::gamepad::Button;
    use rsing_ui::contest_screen::Focus;
    use rsing_ui::people::{Target as People, View};
    let _reset = KeysAgain;
    let contests = ContestKind::ALL
        .into_iter()
        .map(|kind| (kind, false))
        .chain([(ContestKind::Tournament, true)]);
    for (kind, groups) in contests {
        let mut app = navigation_round(kind, groups);
        let state = app.game.state;
        let snapshot = |app: &App| {
            let core = app.contest.game.as_ref().unwrap().core();
            let round = core.current().unwrap();
            (
                round.stake,
                round.song(),
                round.singers(),
                round.jokers,
                core.revision(),
            )
        };
        let original = snapshot(&app);
        let singer = original.2[1];
        for back in 0..4 {
            app.mouse_action(Action::Party(Target::Action(Focus::Person(singer))));
            assert_eq!(app.game.state, AppState::ContestBreak, "{kind:?}");
            let page = &app.intermission.page;
            assert!(matches!(page.view, View::Person(p) if p == singer));
            assert_eq!(
                page.back_label(app.contest.game.as_ref().unwrap()),
                "Back to round"
            );
            match back {
                0 => app.mouse_button(winit::event::MouseButton::Right, true),
                1 => pad(&mut app, Button::East),
                2 => app.key_down(KeyCode::Escape, None),
                _ => app.mouse_action(Action::Intermission(People::Back)),
            }
            assert_eq!(app.game.state, state);
            assert_eq!(app.contest.controls.focus, Focus::Person(singer));
            assert_eq!(snapshot(&app), original);
            if state == AppState::Party {
                assert_eq!(app.contest.page, Page::Round);
            }
        }
        app.party_click(Target::Action(Focus::People));
        app.intermission_press(People::Name(singer));
        pad(&mut app, Button::East);
        assert!(matches!(app.intermission.page.view, View::People));
        assert_eq!(app.intermission.page.focus, People::Name(singer));
        pad(&mut app, Button::East);
        assert_eq!(app.game.state, state);
        assert_eq!(app.contest.controls.focus, Focus::People);
        assert_eq!(snapshot(&app), original);
    }
}

#[test]
fn the_players_button_returns_to_the_same_table_and_its_pause_control_works() {
    use crate::gamepad::tests::{press as pad, KeysAgain};
    use rsing_platform::gamepad::Button;
    use rsing_ui::board_screen::Target as Board;
    use rsing_ui::contest_screen::Focus;
    use rsing_ui::people::Target as People;
    let _reset = KeysAgain;
    for (kind, groups, destination) in [
        (ContestKind::Single, false, "Standings"),
        (ContestKind::League, false, "Standings"),
        (ContestKind::Teams, false, "Standings"),
        (ContestKind::TicTacToe, false, "Game board"),
        (ContestKind::Tournament, false, "Tournament bracket"),
        (ContestKind::Tournament, true, "Group tournament"),
    ] {
        let mut app = navigation_round(kind, groups);
        let round = app.game.state;
        app.party_click(Target::Action(Focus::Table));
        let table = app.game.state;
        let board = matches!(kind, ContestKind::TicTacToe | ContestKind::Tournament);
        app.party_click(if board {
            Target::Board(Board::People)
        } else {
            Target::Action(Focus::People)
        });
        assert_eq!(app.game.state, AppState::ContestBreak);
        assert_eq!(
            app.intermission
                .page
                .back_label(app.contest.game.as_ref().unwrap()),
            destination
        );
        app.intermission_press(People::Name(0));
        let page = &app.intermission.page;
        assert_eq!(
            page.back_label(app.contest.game.as_ref().unwrap()),
            "Players"
        );
        app.intermission_press(People::Back);
        app.intermission_press(People::Go);
        assert_eq!(app.game.state, table);
        if table == AppState::Party {
            assert_eq!(app.contest.page, Page::Table);
        }
        assert!(app.contest.controls.from_round);
        if board {
            let game = app.contest.game.as_ref().unwrap();
            assert_eq!(app.contest.board_focus.target(game), Board::People);
            pad(
                &mut app,
                if kind == ContestKind::TicTacToe {
                    Button::Down
                } else {
                    Button::Right
                },
            );
        } else {
            assert_eq!(app.contest.controls.focus, Focus::People);
            pad(&mut app, Button::Right);
            pad(&mut app, Button::Right);
        }
        pad(&mut app, Button::South);
        assert!(matches!(
            app.game.state,
            AppState::ConfirmPartyExit | AppState::ConfirmChallengeExit
        ));
        pad(&mut app, Button::East);
        assert_eq!(app.game.state, table);
        if board {
            let game = app.contest.game.as_ref().unwrap();
            assert_eq!(app.contest.board_focus.target(game), Board::Leave);
        } else {
            assert_eq!(app.contest.controls.focus, Focus::Leave);
        }
        pad(&mut app, Button::East);
        assert_eq!(app.game.state, round);
        if round == AppState::Party {
            assert_eq!(app.contest.page, Page::Round);
        }
    }
}

#[test]
fn a_player_on_the_second_page_keeps_their_page_and_focus() {
    use rsing_ui::contest_screen::Focus;
    use rsing_ui::people::{Target as People, View};
    let mut app = navigation_round(ContestKind::Teams, false);
    app.party_click(Target::Action(Focus::People));
    app.intermission_press(People::More(1));
    app.intermission_press(People::Name(29));
    assert!(matches!(app.intermission.page.view, View::Person(29)));
    app.key_down(KeyCode::Escape, None);
    let page = &app.intermission.page;
    assert!(matches!(page.view, View::People));
    assert_eq!(page.page, 1);
    assert_eq!(page.focus, People::Name(29));
    app.key_down(KeyCode::Enter, None);
    assert!(matches!(app.intermission.page.view, View::Person(29)));
}

#[test]
fn backing_out_of_an_exchange_or_a_team_join_retraces_each_step() {
    use rsing_ui::contest_screen::Focus;
    use rsing_ui::people::{Target as People, View};
    let mut app = navigation_round(ContestKind::League, false);
    let singer = app.contest.game.as_ref().unwrap().singers()[0];
    app.party_click(Target::Action(Focus::Person(singer)));
    app.intermission_press(People::Replace);
    app.intermission_press(People::Profiles);
    assert_eq!(app.game.state, AppState::Profiles);
    app.key_down(KeyCode::Escape, None);
    assert_eq!(app.game.state, AppState::ContestBreak);
    assert!(matches!(app.intermission.page.view, View::Name));
    assert_eq!(app.intermission.page.focus, People::Profiles);
    app.key_down(KeyCode::KeyX, Some('x'));
    app.key_down(KeyCode::Enter, None);
    assert!(matches!(app.intermission.page.view, View::Exchange(_)));
    app.key_down(KeyCode::Escape, None);
    assert!(matches!(app.intermission.page.view, View::Name));
    assert_eq!(app.intermission.page.typed, "x");
    app.key_down(KeyCode::Escape, None);
    assert!(matches!(app.intermission.page.view, View::Person(i) if i == singer));
    assert_eq!(app.intermission.page.focus, People::Replace);
    app.key_down(KeyCode::Escape, None);
    assert_eq!(app.game.state, AppState::ChallengeRound);
    app.party_click(Target::Action(Focus::People));
    app.intermission_press(People::Join);
    app.intermission_press(People::Team(1));
    assert!(matches!(app.intermission.page.view, View::Name));
    app.intermission_press(People::Back);
    assert!(matches!(app.intermission.page.view, View::Teams));
    assert_eq!(app.intermission.page.focus, People::Team(1));
    app.intermission_press(People::Back);
    assert!(matches!(app.intermission.page.view, View::People));
    assert_eq!(app.intermission.page.focus, People::Join);
    assert_eq!(app.contest.game.as_ref().unwrap().core().people.len(), 6);
}

#[test]
fn board_options_hold_only_for_their_game() {
    let mut app = app();
    app.settings.contest_setups.names = (0..5).map(|i| format!("P{i}")).collect();
    app.open_contest_setup(ContestKind::TicTacToe);
    app.party_click(Target::Setup(Control::Options));
    for option in [
        OptionRow::HiddenModes,
        OptionRow::BoardSize,
        OptionRow::Jokers,
        OptionRow::Singers,
    ] {
        app.party_click(Target::ChangeOption(option, 1));
    }
    let board = app.shown_contest_options();
    assert!(board.board.hidden_modes && board.choose_singers);
    assert_eq!((board.board.size, board.jokers), (4, 6));
    app.open_contest_setup(ContestKind::Tournament);
    app.party_click(Target::Setup(Control::Options));
    for option in [
        OptionRow::ThirdPlace,
        OptionRow::BestOfThree,
        OptionRow::Consolation,
    ] {
        app.party_click(Target::ChangeOption(option, 1));
    }
    let bracket = app.shown_contest_options();
    assert!(!bracket.bracket.third_place && bracket.bracket.best_of_three);
    assert!(!bracket.bracket.consolation, "only five people");
    assert_eq!(bracket.jokers, 3);
    app.party_click(Target::Option(OptionRow::Back));
    app.party_click(Target::Change(Control::Teams, 1));
    app.party_click(Target::Setup(Control::Options));
    app.party_click(Target::ChangeOption(OptionRow::Consolation, 1));
    assert!(app.shown_contest_options().bracket.consolation);
    app.open_contest_setup(ContestKind::TicTacToe);
    assert_eq!(app.shown_contest_options(), board);
}

#[test]
fn large_tournaments_preserve_all_names_and_open_the_last_singer_from_the_second_page() {
    use rsing_ui::board_screen::Target as Board;
    use rsing_ui::people::{Target as People, View};
    let mut app = app();
    let kind = ContestKind::Tournament;
    app.settings.contest_setups.names = (1..=32).map(|i| format!("Singer {i}")).collect();
    app.open_contest_setup(kind);
    assert!(app.contest.setup.groups && app.contest_options(true).groups);
    app.party_click(Target::Setup(Control::TournamentKind));
    assert!(app.contest.setup.groups);
    assert_eq!(app.contest.setup.players.num_players, 32);
    app.party_click(Target::Setup(Control::Start));
    assert_eq!(app.contest.page, Page::Table);
    let game = app.contest.game.as_ref().unwrap();
    assert_eq!(game.core().name(31), "Singer 32");
    app.party_click(Target::Board(Board::People));
    app.intermission_press(People::More(1));
    app.intermission_press(People::Name(31));
    assert!(matches!(app.intermission.page.view, View::Person(31)));
}

#[test]
fn reducing_the_roster_to_sixteen_unlocks_the_knockout_draw() {
    let mut app = app();
    let kind = ContestKind::Tournament;
    app.settings.contest_setups.names = (1..=17).map(|i| format!("Singer {i}")).collect();
    app.open_contest_setup(kind);
    app.party_click(Target::Setup(Control::TournamentKind));
    press(&mut app, &[KeyCode::Enter]);
    assert!(app.contest.setup.groups);
    app.party_click(Target::Change(Control::Teams, -1));
    app.party_click(Target::Setup(Control::TournamentKind));
    assert_eq!(app.contest.setup.players.num_players, 16);
    assert!(!app.contest.setup.groups);
    app.party_click(Target::Setup(Control::Start));
    assert!(matches!(
        app.contest.game,
        Some(rsing_ui::contest::Game::Tournament(_))
    ));
}

#[test]
fn group_tournament_remembers_the_draw_settings_and_accepts_all_six_joker_keys() {
    use rsing_ui::board_screen::Target as Board;
    use rsing_ui::contest::Game;
    use KeyCode::*;
    let mut app = app();
    let kind = ContestKind::Tournament;
    app.settings.contest_setups.names = (1..=16).map(|p| format!("Singer {p}")).collect();
    app.contest.microphones = Some(4);
    app.open_contest_setup(kind);
    assert!(!app.contest.setup.groups);
    app.party_click(Target::Setup(Control::TournamentKind));
    app.party_click(Target::Change(Control::Singers, 6));
    assert_eq!(app.contest.setup.singers, 4);
    app.contest.microphones = Some(6);
    app.party_click(Target::Change(Control::Singers, 2));
    app.open_contest_setup(kind);
    assert!(app.contest.setup.groups);
    assert_eq!(app.contest.setup.singers, 6);
    let options = app.contest_options(true);
    assert!(options.groups);
    assert!(!party_screen::option_rows(kind, true)
        .iter()
        .any(|(row, _)| matches!(
            row,
            OptionRow::Consolation | OptionRow::ThirdPlace | OptionRow::BestOfThree
        )));
    app.party_click(Target::Setup(Control::Start));
    let Some(Game::Groups(g)) = &app.contest.game else {
        panic!("expected groups")
    };
    assert_eq!(
        g.groups().iter().map(|g| g.sides.len()).collect::<Vec<_>>(),
        [6, 5, 5]
    );
    app.party_click(Target::Board(Board::Continue));
    assert_eq!(app.contest.page, Page::Round);
    let keys = [Digit1, Numpad2, Digit3, Numpad4, Digit5, Numpad6];
    for key in keys {
        app.key_down(key, None);
    }
    let core = app.contest.game.as_ref().unwrap().core();
    let round = core.current().unwrap();
    assert_eq!(round.seats.len(), 6);
    for seat in &round.seats {
        assert_eq!(core.jokers(Some(seat.side)), options.jokers - 1);
    }
}

#[test]
fn board_scenes_reach_the_deciding_field_and_both_brackets() {
    use rsing_ui::board_screen::Target as Board;
    use rsing_ui::contest::Game;
    for name in SCENES {
        if !name.starts_with("party-ttt")
            && !name.starts_with("party-bracket")
            && !name.starts_with("party-groups")
        {
            continue;
        }
        let contest = crate::board_screen::scene(name);
        let game = contest.game.as_ref().unwrap();
        assert_eq!(
            game.finished(),
            matches!(
                name,
                "party-ttt-won" | "party-bracket-final" | "party-groups-won"
            ),
            "{name}"
        );
        match game {
            Game::Groups(g) => {
                let two = name.starts_with("party-groups-large");
                assert_eq!(g.at_once(), if two { 2 } else { 6 });
                if two || name.starts_with("party-groups-wide") {
                    assert_eq!(g.people.len(), 32);
                    assert_eq!(g.groups().len(), if two { 16 } else { 6 });
                }
                assert_eq!(g.winner().is_some(), name == "party-groups-won");
                assert_eq!(
                    g.groups()[0].tiebreak.len(),
                    if name == "party-groups-tie" { 2 } else { 0 }
                );
            }
            Game::TicTacToe(board) if game.finished() => assert_eq!(board.line(), [0, 4, 8]),
            Game::Tournament(bracket) if name == "party-bracket-second" => {
                assert!(bracket.duels()[bracket.open_duel().unwrap()].consolation);
                assert!(contest.board_focus.accepts(game, Board::OtherBracket));
            }
            Game::Tournament(bracket) if game.finished() => {
                assert!(bracket.winner().is_some() && bracket.consolation_winner().is_some());
            }
            _ => {}
        }
    }
}

#[test]
fn challenge_setup_for_twenty_four_people_limits_singers_then_replans() {
    let mut app = app();
    app.settings.contest_setups.names = (1..=24).map(|i| format!("Guest {i}")).collect();
    app.open_contest_setup(ContestKind::Single);
    assert_eq!(app.challenge_setup.players.num_players, 24);
    app.contest.microphones = Some(4);
    app.change_single(1, 4);
    assert_eq!(app.challenge_setup.singers, 4);
    app.contest.microphones = None;
    app.change_single(1, 2);
    assert_eq!(app.challenge_setup.singers, 6);
    assert_eq!(app.challenge_setup.rounds, 16);
    app.change_single(2, 1);
    assert_eq!(app.challenge_setup.rounds, 20);
    app.challenge_setup.players.focus = app.challenge_setup.players.start_focus();
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(app.game.state, AppState::ChallengeRound);
    let controls = app
        .contest
        .controls
        .targets(app.contest.game.as_ref().unwrap(), false, Some(3));
    assert!(controls
        .iter()
        .any(|(target, _)| *target == rsing_ui::contest_screen::Focus::Fewer(3)));
    press(&mut app, &[KeyCode::Enter, KeyCode::Enter]);
    let singing = app.contest.game.as_ref().unwrap();
    assert_eq!(singing.singers().len(), 6);
    let first = singing.core().current().unwrap().song();
    app.contest.microphones = Some(3);
    app.party_click(Target::Action(rsing_ui::contest_screen::Focus::Fewer(3)));
    let singing = app.contest.game.as_ref().unwrap();
    assert_eq!(singing.singers().len(), 3);
    assert_eq!(singing.core().current().unwrap().song(), first);
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(app.game.session.num_players, 3);
}

#[test]
fn a_paused_team_can_return_before_it_chooses_a_singer() {
    use rsing_ui::contest_screen::Focus;
    let mut app = app();
    app.open_contest_setup(ContestKind::League);
    app.party_click(Target::Setup(Control::Options));
    app.party_click(Target::ChangeOption(OptionRow::Singers, 1));
    press(&mut app, &[KeyCode::Escape]);
    app.party_click(Target::Setup(Control::Start));
    press(&mut app, &[KeyCode::Enter, KeyCode::Enter]);
    let game = app.contest.game.as_mut().unwrap();
    game.pause(0).unwrap();
    game.pause(1).unwrap();
    assert!(game.core().chooser().is_none());
    let controls = app.contest.controls.targets(game, false, Some(2));
    assert!(controls.iter().any(|(target, _)| *target == Focus::People));
    game.come_back(0).unwrap();
    assert!(game.core().chooser().is_some());
}

#[test]
fn league_singers_choose_in_turn_and_another_song_keeps_their_choices() {
    let mut app = app();
    app.open_contest_setup(ContestKind::League);
    app.party_click(Target::Setup(Control::Options));
    app.party_click(Target::ChangeOption(OptionRow::Singers, 1));
    press(&mut app, &[KeyCode::Escape]);
    app.party_click(Target::Setup(Control::Start));
    press(&mut app, &[KeyCode::Enter, KeyCode::Enter]);
    let chooser = |app: &App| app.contest.game.as_ref().unwrap().core().chooser();
    let back = |app: &App| rsing_ui::contest_screen::round_back(app.contest.game.as_ref().unwrap());
    assert_eq!(chooser(&app), Some(0));
    assert_eq!(back(&app), "Save and return to Party");
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(chooser(&app), Some(1));
    assert_eq!(back(&app), "Choose who sings");
    press(&mut app, &[KeyCode::Escape]);
    assert_eq!(chooser(&app), Some(0));
    press(&mut app, &[KeyCode::Enter, KeyCode::Enter]);
    assert_eq!(chooser(&app), None);
    assert_eq!(back(&app), "Save and return to Party");
    let chosen = app.contest.game.as_ref().unwrap().singers();
    press(&mut app, &[KeyCode::KeyR]);
    assert_eq!(app.contest.game.as_ref().unwrap().singers(), chosen);
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(app.game.state, AppState::Countdown);
}

#[test]
fn neighbor_buttons_ask_which_team_pays_and_charge_exactly_once() {
    use rsing_ui::contest_screen::Focus;
    let mut app = app();
    party(&mut app, Mode::Duel, &[2, 2]);
    press(&mut app, &[KeyCode::Enter]);
    let index = app
        .contest
        .controls
        .neighbors()
        .into_iter()
        .flatten()
        .next()
        .unwrap();
    let jokers = |app: &App| {
        app.contest
            .party()
            .unwrap()
            .sides
            .iter()
            .map(|side| side.jokers)
            .collect::<Vec<_>>()
    };
    let first = app
        .contest
        .party()
        .unwrap()
        .current()
        .unwrap()
        .song()
        .unwrap();
    let mut expected = jokers(&app);
    app.set_round_focus(Focus::Neighbor(index));
    press(
        &mut app,
        &[KeyCode::Enter, KeyCode::ArrowDown, KeyCode::Escape],
    );
    assert_eq!(app.contest.controls.focus, Focus::Neighbor(index));
    app.party_click(Target::Action(Focus::Joker));
    press(&mut app, &[KeyCode::ArrowDown, KeyCode::Escape]);
    assert_eq!(app.contest.controls.focus, Focus::Joker);
    assert_eq!(expected, jokers(&app));
    app.party_click(Target::Action(Focus::Neighbor(index)));
    assert_eq!(app.contest.controls.payment, Some(Some(index)));
    app.party_click(Target::Action(Focus::Pay(1)));
    expected[1] -= 1;
    assert_eq!(expected, jokers(&app));
    assert_eq!(
        app.contest.party().unwrap().current().unwrap().song(),
        Some(index)
    );
    app.party_click(Target::Action(Focus::Pay(1)));
    assert_eq!(expected, jokers(&app));
    assert!(!app.contest.controls.neighbors().contains(&Some(first)));
    app.party_click(Target::Action(Focus::Neighbor(first)));
    app.party_click(Target::Action(Focus::Pay(0)));
    assert_eq!(expected, jokers(&app));
    let next = app
        .contest
        .controls
        .neighbors()
        .into_iter()
        .flatten()
        .next()
        .unwrap();
    app.party_click(Target::Action(Focus::Neighbor(next)));
    app.party_click(Target::Action(Focus::Pay(0)));
    expected[0] -= 1;
    assert_eq!(expected, jokers(&app));
    let pool = app.contest.game.as_ref().unwrap().pool(&app.game.library);
    assert!([first, index, next].iter().all(|song| !pool.contains(song)));
}

#[test]
fn the_only_song_never_asks_a_team_to_pay() {
    use rsing_ui::contest_screen::Focus;
    let mut app = app();
    app.game.library.truncate(1);
    party(&mut app, Mode::Duel, &[2, 2]);
    let budgets = |app: &App| {
        app.contest
            .party()
            .unwrap()
            .sides
            .iter()
            .map(|side| side.jokers)
            .collect::<Vec<_>>()
    };
    let before = budgets(&app);
    assert!(before.iter().all(|&n| n > 0));
    press(&mut app, &[KeyCode::Enter, KeyCode::KeyJ]);
    let controls = &app.contest.controls;
    assert!(controls.payment.is_none());
    assert_eq!(app.contest.notice, Some(NO_OTHER_SONG));
    let game = app.contest.game.as_ref().unwrap();
    assert!(controls
        .targets(game, false, None)
        .iter()
        .all(|(f, _)| !matches!(f, Focus::Joker | Focus::Neighbor(_))));
    assert_eq!(budgets(&app), before);
}

#[test]
fn typed_names_and_phones_fill_empty_places_across_contest_kinds() {
    use crate::open_mic::tests::{evening, join};
    let (mut app, _evening) = evening(&[]);
    app.open_contest_setup(ContestKind::Teams);
    app.contest.setup.set_focus(Control::Player(0));
    app.key_down(KeyCode::KeyX, Some('X'));
    assert_eq!(app.game.state, AppState::Profiles);
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(app.game.state, AppState::Party);
    assert_eq!(app.contest.setup.focus(), Control::Player(1));
    app.party_click(Target::Setup(Control::Phones));
    for name in ["X", "Kim", "Sam", "Lee"] {
        join(&app, name);
    }
    assert!(app.phone_desk.invitation().is_some());
    app.party_click(Target::TakePhones);
    assert_eq!(app.contest.setup.focus(), Control::Start);
    let names = ["X", "Kim", "Sam", "Lee"];
    assert_eq!(app.contest.setup.players.result(), names);
    app.open_contest_setup(ContestKind::League);
    assert_eq!(app.contest.setup.sizes, [2, 2]);
    assert_eq!(app.contest.setup.players.result(), names);
    app.party_click(Target::Setup(Control::ChallengeKind));
    assert_eq!(app.challenge_setup.players.result(), names);
    app.challenge_setup.players.names[0] = "Lee".into();
    assert!(!app.resolve_roster());
}

#[test]
fn microphone_settings_return_to_every_setup_with_the_same_focus_and_names() {
    use crate::gamepad::tests::{press as pad, KeysAgain};
    use rsing_platform::gamepad::Button;

    let _reset = KeysAgain;
    for (kind, groups) in ContestKind::ALL
        .into_iter()
        .map(|kind| (kind, false))
        .chain([(ContestKind::Tournament, true)])
    {
        let mut app = app();
        app.open_contest_setup(kind);
        let state = app.game.state;
        let target = if kind == ContestKind::Single {
            let players = &mut app.challenge_setup.players;
            players.focus = players.start_focus();
            pad(&mut app, Button::Right);
            pad(&mut app, Button::Right);
            Target::Single(9, 0)
        } else {
            if kind == ContestKind::Tournament {
                app.contest.setup.groups = groups;
            }
            app.contest.setup.set_focus(Control::Start);
            pad(&mut app, Button::Left);
            Target::Setup(Control::Microphones)
        };
        app.setup_players().names[0] = "Ada".into();
        let names = app.setup_players().names.clone();
        let check = |app: &App| {
            assert_eq!(app.game.state, state, "{kind:?}");
            assert_eq!(app.contest.page, Page::Setup);
            if kind == ContestKind::Single {
                let players = &app.challenge_setup.players;
                assert_eq!(players.focus, players.num_players + 9);
            } else {
                assert_eq!(app.contest.setup.focus(), Control::Microphones);
            }
        };
        check(&app);
        app.key_down(KeyCode::KeyM, Some('m'));
        assert_eq!(app.game.state, AppState::PitchTest);
        app.key_down(KeyCode::Escape, None);
        check(&app);
        pad(&mut app, Button::South);
        assert_eq!(app.game.state, AppState::PitchTest, "{kind:?}");
        pad(&mut app, Button::East);
        check(&app);
        app.party_click(target);
        assert_eq!(app.game.state, AppState::PitchTest);
        app.key_down(KeyCode::Escape, None);
        check(&app);
        assert_eq!(app.setup_players().names, names);
        assert!(app.pitch_test.is_none());
        assert!(app.intermission.mic_origin.is_none());

        if kind == ContestKind::Single {
            app.challenge_setup.players.focus = 0;
        } else {
            app.contest.setup.set_focus(Control::Player(0));
        }
        pad(&mut app, Button::LeftTrigger);
        assert_eq!(app.game.state, AppState::PitchTest);
        pad(&mut app, Button::East);
        app.key_down(KeyCode::KeyM, Some('m'));
        assert_eq!(app.game.state, AppState::Profiles);
        assert_eq!(app.statistics.profile_search, "m");
    }
}

#[test]
fn phone_invitations_show_live_guests_and_keep_focus_across_all_contest_setups() {
    use crate::gamepad::tests::{press as pad, KeysAgain};
    use crate::open_mic::tests::{evening, join};
    use rsing_platform::gamepad::Button;

    let _reset = KeysAgain;
    let (mut app, _evening) = evening(&[]);
    let away = join(&app, "Gone");
    for name in ["Ada", "Britt", "Cleo", "Dee", "Ellis"] {
        join(&app, name);
    }
    app.phone_desk.room().unwrap().leave(away.0, away.1);
    for kind in ContestKind::ALL {
        app.settings.contest_setups.names = vec![String::new(); 7];
        app.settings.contest_setups.names[0] = "Ada".into();
        app.open_contest_setup(kind);
        press(&mut app, &[KeyCode::F10]);
        let invitation = app.phone_desk.invitation().unwrap();
        assert_eq!(
            invitation.guests.names,
            ["Ada", "Britt", "Cleo", "Dee", "Ellis"]
        );
        assert_eq!(invitation.arrivals().count(), 4);
        pad(&mut app, Button::RightTrigger);
        assert_eq!(app.phone_desk.invitation().unwrap().guests.page, 1);
        pad(&mut app, Button::Left);
        pad(&mut app, Button::South);
        assert!(app.phone_desk.invitation().is_none());
        assert!(app.setup_players().names[1].is_empty());
        pad(&mut app, Button::North);
        assert!(app.phone_desk.invitation().is_some());
        pad(&mut app, Button::South);
        assert!(app.phone_desk.invitation().is_none());
        assert_eq!(
            app.setup_players().names[..5],
            ["Ada", "Britt", "Cleo", "Dee", "Ellis"]
        );
        assert_eq!(app.setup_players().focus, 5);
        if kind != ContestKind::Single {
            assert_eq!(app.contest.setup.focus(), Control::Player(5));
        }
        pad(&mut app, Button::North);
        assert!(!app.phone_desk.invitation().unwrap().can_add());
        pad(&mut app, Button::East);
        assert!(app.phone_desk.invitation().is_none());
    }
}

#[test]
fn the_board_waits_for_a_medley_draw_when_returning_from_its_table() {
    for kind in [ContestKind::TicTacToe, ContestKind::Tournament] {
        let mut app = app();
        app.settings
            .contest_setups
            .kinds
            .entry(kind.code().into())
            .or_default()
            .modes = Some(vec![Mode::Medley.code().into()]);
        app.open_contest_setup(kind);
        press(&mut app, &[KeyCode::Enter, KeyCode::Enter]);
        assert_eq!(app.contest.page, Page::Round);
        let songs = |app: &App| {
            let game = app.contest.game.as_ref().unwrap();
            let round = game.core().current().unwrap();
            assert_eq!(round.mode, Mode::Medley);
            assert!(!round.ready());
            round.songs.drawn.clone()
        };
        let drawn = songs(&app);
        assert_eq!(drawn.len(), 1);
        press(&mut app, &[KeyCode::Escape, KeyCode::Enter]);
        assert_eq!(app.contest.page, Page::Round);
        assert_eq!(songs(&app), drawn);
    }
}

#[test]
fn a_planned_evening_announces_the_singers_and_keeps_their_places() {
    use crate::gamepad::tests::{press as pad, KeysAgain};
    use rsing_platform::gamepad::Button;
    use rsing_ui::contest_screen::Focus;
    use rsing_ui::people::Target as People;

    let _reset = KeysAgain;
    for kind in [ContestKind::Single, ContestKind::League, ContestKind::Teams] {
        let mut app = app();
        let teams = if kind == ContestKind::Single {
            Vec::new()
        } else {
            vec![vec![0, 1], vec![2, 3], vec![4, 5]]
        };
        let singers = if kind == ContestKind::Single { 6 } else { 3 };
        app.statistics.roster = (0..6)
            .map(|p| Person::guest(format!("Guest {p}")))
            .collect();
        assert!(app.start_contest(kind, teams, singers, 3, Options::default()));
        app.show_contest(Page::Round);
        for round in 0..3 {
            let press_start = |app: &mut App| match round {
                0 => app.key_down(KeyCode::Enter, None),
                1 => app.mouse_action(Action::Party(Target::Action(Focus::Start))),
                _ => pad(app, Button::South),
            };
            if round > 0 {
                press_start(&mut app);
            }
            if kind != ContestKind::Teams {
                assert_eq!(app.contest.controls.focus, Focus::Kind);
                press_start(&mut app);
                assert!(app.contest.controls.filter_confirmed);
                assert_eq!(app.contest.controls.focus, Focus::Start);
                assert!(app
                    .contest
                    .game
                    .as_ref()
                    .unwrap()
                    .core()
                    .current()
                    .unwrap()
                    .song()
                    .is_none());
            }
            press_start(&mut app);
            let stage = app.contest_stage();
            let called = stage.now.unwrap();
            assert!(!called.song.is_empty());
            assert_eq!(called.names.len(), singers);
            assert_eq!(stage.next.is_some(), round < 2);
            if round == 1 {
                app.mouse_action(Action::Party(Target::Action(Focus::People)));
                app.mouse_action(Action::Intermission(People::Name(0)));
                app.mouse_action(Action::Intermission(People::Replace));
                app.selected_person(Person::guest("New guest".into()));
                app.mouse_action(Action::Intermission(People::Accept));
                app.mouse_action(Action::Intermission(People::Go));
                assert_eq!(
                    app.contest.game.as_ref().unwrap().core().name(0),
                    "New guest"
                );
                assert_eq!(app.contest_stage().now.unwrap().song, called.song);
            }
            let names = app.contest_stage().now.unwrap().names;
            press_start(&mut app);
            assert_eq!(app.game.state, AppState::Countdown, "{kind:?}, {round}");
            assert_eq!(app.game.players.names, names);
            if round == 2 {
                pad(&mut app, Button::East);
                press_start(&mut app);
                assert_eq!(app.game.state, AppState::Countdown);
                assert_eq!(app.game.players.names, names);
            }
            let scores = [8000, 7000, 6000, 5000, 4000, 3000];
            app.results = session(&app).result_rows();
            app.record_verdict(Verdict::of_scores(Mode::Duel, &scores[..singers]));
            assert_eq!(app.game.state, AppState::Results);
            assert!(app.results_screen.round.as_ref().unwrap().winners[0]);
            app.show_for(6000.);
            match round {
                0 => press(&mut app, &[KeyCode::Enter]),
                1 => app.mouse_action(Action::NextStep(rsing_ui::results::NextStep::Songs)),
                _ => pad(&mut app, Button::South),
            }
            assert_eq!(
                app.contest.game.as_ref().unwrap().core().completed,
                round + 1
            );
        }
        assert!(app.contest.game.as_ref().unwrap().finished());
        assert!(app.contest_stage().now.is_none());
        assert!(app.contest_stage().next.is_none());
    }
}

#[test]
fn board_evenings_from_the_menu_to_the_winners() {
    use crate::gamepad::tests::{press as pad, KeysAgain};
    use rsing_platform::gamepad::Button;
    use rsing_ui::board_screen::Target as Board;
    use rsing_ui::contest::Game;
    use rsing_ui::contest_screen::Focus;

    enum Input {
        Keys,
        Mouse,
        Pad,
    }

    let _reset = KeysAgain;
    for input in [Input::Keys, Input::Mouse, Input::Pad] {
        let accept = |app: &mut App, target| match input {
            Input::Keys => press(app, &[KeyCode::Enter]),
            Input::Mouse => app.mouse_action(Action::Party(target)),
            Input::Pad => pad(app, Button::South),
        };
        // One draw, then three fields. In the tournament one draw, 15 matches,
        // seven consolation matches, third place and a second song in the final.
        for (entry, people, rounds) in [(Entry::TicTacToe, 4, 4), (Entry::Tournament, 16, 25)] {
            let mut app = app();
            app.game.library = library(32);
            let setup = &mut app.settings.contest_setups;
            setup.names = (0..people).map(|p| format!("Player {p}")).collect();
            let options = setup
                .kinds
                .entry(ContestKind::Tournament.code().into())
                .or_default();
            options.best_of_three = true;
            options.consolation = true;
            crate::duet_rounds::press_menu(&mut app, entry);
            accept(&mut app, Target::Setup(Control::Start));
            let mut songs = Vec::new();
            for number in 0..rounds {
                assert_eq!(app.contest.page, Page::Table);
                let game = app.contest.game.as_ref().unwrap();
                assert!(!game.finished());
                let target = app.contest.board_focus.target(game);
                accept(&mut app, Target::Board(target));
                assert_eq!(app.contest.page, Page::Round);
                let song = app
                    .contest
                    .game
                    .as_ref()
                    .unwrap()
                    .core()
                    .current()
                    .unwrap()
                    .song()
                    .unwrap();
                assert!(!songs.contains(&song));
                songs.push(song);
                accept(&mut app, Target::Action(Focus::Start));
                assert_eq!(app.game.state, AppState::Countdown);
                assert_eq!(app.game.players.names.len(), 2);
                if number == 0 {
                    match input {
                        Input::Keys => press(&mut app, &[KeyCode::Escape]),
                        Input::Mouse => app.mouse_action(Action::Command(Command::Back)),
                        Input::Pad => pad(&mut app, Button::East),
                    }
                    assert_eq!(app.contest.page, Page::Round);
                    accept(&mut app, Target::Action(Focus::Start));
                    assert_eq!(app.game.state, AppState::Countdown);
                    assert_eq!(app.game.session.song_index, Some(song));
                }
                let score = if number == 0 { 5000 } else { 5001 };
                app.results = session(&app).result_rows();
                app.record_verdict(Verdict::of_scores(Mode::Duel, &[score, 5000]));
                assert_eq!(app.game.state, AppState::Results);
                let result = app.results_screen.round.as_ref().unwrap();
                assert_eq!(result.winners, [number != 0, false]);
                if number == 0 {
                    assert_eq!(result.headline, tr("Draw"));
                } else if entry == Entry::TicTacToe {
                    assert!(result
                        .headline
                        .contains(&app.contest.game.as_ref().unwrap().core().team_name(0)));
                }
                app.show_for(6000.);
                match input {
                    Input::Keys => press(&mut app, &[KeyCode::Enter]),
                    Input::Mouse => {
                        app.mouse_action(Action::NextStep(rsing_ui::results::NextStep::Songs))
                    }
                    Input::Pad => pad(&mut app, Button::South),
                }
                assert_eq!(app.contest.page, Page::Table);
            }
            assert!(app.shows_contest_winner());
            let game = app.contest.game.as_ref().unwrap();
            let jokers = match game {
                Game::TicTacToe(board) => {
                    assert_eq!(board.line(), [0, 1, 2]);
                    5
                }
                Game::Tournament(bracket) => {
                    assert!(bracket.winner().is_some() && bracket.consolation_winner().is_some());
                    3
                }
                _ => panic!("wrong game"),
            };
            assert!(game.core().sides.iter().all(|side| side.jokers == jokers));
            *app.contest.game.as_mut().unwrap().presentation_ms() = FINALE_MS;
            accept(&mut app, Target::Board(Board::Continue));
            assert_eq!(app.game.state, AppState::PartyMenu);
            assert!(!app.in_contest());
        }
    }
}

#[test]
fn challenge_confirms_the_filter_before_drawing_and_locks_it_through_jokers() {
    use crate::gamepad::tests::{press as pad, KeysAgain};
    use rsing_platform::gamepad::Button;
    use rsing_ui::challenge::RoundFocus;
    use rsing_ui::contest_screen::Focus;

    let _reset = KeysAgain;
    for kind in [ContestKind::Single, ContestKind::League] {
        let mut app = app();
        app.open_contest_setup(kind);
        if kind == ContestKind::Single {
            app.challenge_setup.players.focus = app.challenge_setup.players.start_focus();
            app.key_down(KeyCode::Enter, None);
        } else {
            app.party_click(Target::Setup(Control::Start));
        }
        let current = |app: &App| {
            let round = app.contest.challenge().unwrap().current().unwrap();
            (round.choice, round.song(), round.jokers)
        };
        assert_eq!(app.contest.controls.focus, Focus::Kind);
        let before = current(&app);
        pad(&mut app, Button::South);
        assert!(app.contest.controls.filter_confirmed);
        press(&mut app, &[KeyCode::KeyT, KeyCode::Escape]);
        assert!(app.contest.controls.filter_confirmed);
        app.party_click(Target::Action(Focus::Table));
        app.key_down(KeyCode::Enter, None);
        assert!(app.contest.controls.filter_confirmed);
        assert_eq!(current(&app), before);
        assert_eq!(app.contest.controls.focus, Focus::Start);
        // Until a song has actually been drawn, the filter can be corrected.
        pad(&mut app, Button::Up);
        assert!(!app.contest.controls.filter_confirmed);
        pad(&mut app, Button::Right);
        pad(&mut app, Button::Down);
        assert_eq!(app.contest.controls.focus, Focus::Shelf);
        pad(&mut app, Button::Right);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(current(&app), ([1, 1], None, before.2));
        app.key_down(KeyCode::Enter, None);
        let (choice, song, jokers) = current(&app);
        assert!(song.is_some());
        assert_eq!(jokers, before.2);
        app.mouse_action(Action::ChallengeChoice(RoundFocus::Kind, -1));
        app.key_down(KeyCode::KeyJ, None);
        let (after, next, remaining) = current(&app);
        assert_eq!(after, choice);
        assert_ne!(next, song);
        assert_eq!(remaining, jokers - 1);
        assert_eq!(
            app.game.library[song.unwrap()].category,
            app.game.library[next.unwrap()].category
        );
    }
}

#[test]
fn standings_go_back_to_the_same_round_and_only_leave_explicitly() {
    use crate::gamepad::tests::{press as pad, KeysAgain};
    use rsing_platform::gamepad::Button;
    use rsing_ui::contest_screen::Focus;
    let _reset = KeysAgain;
    for kind in [ContestKind::Single, ContestKind::League, ContestKind::Teams] {
        let mut app = app();
        app.open_contest_setup(kind);
        if kind == ContestKind::Single {
            app.challenge_setup.players.focus = app.challenge_setup.players.start_focus();
            app.key_down(KeyCode::Enter, None);
        } else {
            app.party_click(Target::Setup(Control::Start));
        }
        app.draw_contest_song(None);
        let state = app.game.state;
        let snapshot = |app: &App| {
            let game = app.contest.game.as_ref().unwrap();
            let round = game.core().current().unwrap();
            (
                game.core().completed,
                round.singers(),
                round.song(),
                round.jokers,
            )
        };
        let entered = snapshot(&app);
        for back in 0..4 {
            app.set_round_focus(Focus::Table);
            app.party_click(Target::Action(Focus::Table));
            assert!(app.contest.controls.from_round);
            match back {
                0 => app.mouse_button(winit::event::MouseButton::Right, true),
                1 => pad(&mut app, Button::East),
                2 => app.key_down(KeyCode::Escape, None),
                _ => app.party_click(Target::Action(Focus::Start)),
            }
            assert_eq!(app.game.state, state);
            if state == AppState::Party {
                assert_eq!(app.contest.page, Page::Round);
            }
            assert_eq!(app.contest.controls.focus, Focus::Start);
            assert_eq!(snapshot(&app), entered);
        }
        app.party_click(Target::Action(Focus::Table));
        pad(&mut app, Button::Right);
        pad(&mut app, Button::South);
        assert!(matches!(
            app.game.state,
            AppState::ConfirmPartyExit | AppState::ConfirmChallengeExit
        ));
    }
}

#[test]
fn singer_selection_cannot_consume_jokers_or_open_the_payment_dialog() {
    use crate::gamepad::tests::{press as pad, KeysAgain};
    use rsing_platform::gamepad::Button;
    let _reset = KeysAgain;
    for kind in [
        ContestKind::League,
        ContestKind::Teams,
        ContestKind::TicTacToe,
    ] {
        let mut app = navigation_round(kind, false);
        let core = app.contest.game.as_mut().unwrap().core_mut();
        core.options.choose_singers = true;
        assert!(core.choose_again());
        assert!(core.chooser().is_some());
        let snapshot = |app: &App| {
            let core = app.contest.game.as_ref().unwrap().core();
            let round = core.current().unwrap();
            let jokers: Vec<_> = round
                .seats
                .iter()
                .map(|seat| core.jokers(Some(seat.side)))
                .collect();
            (
                round.song(),
                core.chooser(),
                jokers,
                app.contest.controls.payment,
            )
        };
        let before = snapshot(&app);
        assert!(before.2[0] > 0);
        for key in [
            KeyCode::Digit1,
            KeyCode::Numpad2,
            KeyCode::KeyR,
            KeyCode::KeyJ,
        ] {
            app.key_down(key, None);
            assert_eq!(snapshot(&app), before, "{kind:?} {key:?}");
        }
        pad(&mut app, Button::West);
        assert_eq!(snapshot(&app), before);
        pad(&mut app, Button::South);
        assert!(app
            .contest
            .game
            .as_ref()
            .unwrap()
            .core()
            .chooser()
            .is_none());
    }
}

#[test]
fn party_navigation_arrows_reach_all_round_actions_before_and_after_the_draw() {
    use rsing_ui::contest_screen::Focus;

    fn reachable(app: &mut App) {
        let game = app.contest.game.as_ref().unwrap();
        let targets = app
            .contest
            .controls
            .targets(game, false, app.contest.microphones);
        let mut visited = vec![app.contest.controls.selected(game, &targets)];
        let mut current = 0;
        while current < visited.len() {
            let focus = visited[current];
            current += 1;
            for key in [
                KeyCode::ArrowUp,
                KeyCode::ArrowDown,
                KeyCode::ArrowLeft,
                KeyCode::ArrowRight,
            ] {
                if matches!(focus, Focus::Kind | Focus::Shelf)
                    && matches!(key, KeyCode::ArrowLeft | KeyCode::ArrowRight)
                {
                    continue; // These change the filter, not the focus.
                }
                app.set_round_focus(focus);
                app.round_key(key);
                let next = app.contest.controls.focus;
                if !visited.contains(&next) {
                    visited.push(next);
                }
            }
        }
        for (target, _) in targets {
            assert!(
                visited.contains(&target),
                "cannot reach {target:?} from {visited:?}"
            );
        }
    }

    for kind in [ContestKind::Single, ContestKind::League] {
        let mut app = app();
        app.open_contest_setup(kind);
        if kind == ContestKind::Single {
            app.challenge_setup.players.focus = app.challenge_setup.players.start_focus();
            app.key_down(KeyCode::Enter, None);
        } else {
            app.party_click(Target::Setup(Control::Start));
        }
        assert_eq!(app.contest.controls.focus, Focus::Kind);
        reachable(&mut app);
        app.set_round_focus(Focus::Kind);
        app.round_key(KeyCode::ArrowRight);
        reachable(&mut app);
    }
    for (kind, groups) in ContestKind::ALL
        .into_iter()
        .map(|kind| (kind, false))
        .chain([(ContestKind::Tournament, true)])
    {
        let mut app = navigation_round(kind, groups);
        app.update_neighbors();
        reachable(&mut app);
    }
}

#[test]
fn party_navigation_back_to_the_previous_team_restores_its_chosen_singer() {
    use crate::gamepad::tests::{press as pad, KeysAgain};
    use rsing_platform::gamepad::Button;
    use rsing_ui::contest_screen::Focus;

    let _reset = KeysAgain;
    let mut app = app();
    app.open_contest_setup(ContestKind::League);
    app.party_click(Target::Setup(Control::Options));
    app.party_click(Target::ChangeOption(OptionRow::Singers, 1));
    press(&mut app, &[KeyCode::Escape]);
    app.party_click(Target::Setup(Control::Start));
    press(&mut app, &[KeyCode::Enter, KeyCode::Enter]);
    pad(&mut app, Button::Down);
    let chosen = app.contest.controls.focus;
    assert!(matches!(chosen, Focus::Choose(_)));
    pad(&mut app, Button::South);
    assert_eq!(app.contest.game.as_ref().unwrap().core().chooser(), Some(1));
    pad(&mut app, Button::East);
    assert_eq!(app.contest.game.as_ref().unwrap().core().chooser(), Some(0));
    assert_eq!(app.contest.controls.focus, chosen);
}

#[test]
fn party_navigation_focus_stays_with_the_player_on_the_second_page() {
    use rsing_ui::people::{Target as People, View};
    let mut app = navigation_round(ContestKind::Teams, false);
    app.open_people(None);
    app.intermission.page.focus = People::More(1);
    app.key_down(KeyCode::Enter, None);
    assert_eq!(app.intermission.page.focus, People::Name(24));
    for action in [People::Pause, People::Here] {
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.intermission.page.focus, action);
        app.key_down(KeyCode::Enter, None);
        let page = &app.intermission.page;
        assert!(matches!(page.view, View::People));
        assert_eq!(page.page, 1);
        assert_eq!(page.focus, People::Name(24));
    }
    press(
        &mut app,
        &[KeyCode::Enter, KeyCode::ArrowDown, KeyCode::Enter],
    );
    app.key_down(KeyCode::KeyX, Some('X'));
    press(&mut app, &[KeyCode::Enter, KeyCode::Enter]);
    assert_eq!(app.intermission.page.focus, People::Name(24));
    assert_eq!(app.contest.game.as_ref().unwrap().core().name(24), "X");
}

#[test]
fn party_navigation_skips_unavailable_singers_but_a_click_cannot_select_someone_else() {
    use rsing_ui::contest_screen::Focus;
    let mut app = navigation_round(ContestKind::Teams, false);
    let game = app.contest.game.as_mut().unwrap();
    let core = game.core_mut();
    core.options.choose_singers = true;
    assert!(core.choose_again());
    let seat = core.chooser().unwrap();
    let side = core.current().unwrap().seats[seat].side;
    let team = &core.sides[side].members;
    let (first, away, next) = (team[0], team[1], team[2]);
    game.pause(away).unwrap();
    for key in [KeyCode::ArrowDown, KeyCode::Tab] {
        app.set_round_focus(Focus::Choose(first));
        app.key_down(key, None);
        assert_eq!(app.contest.controls.focus, Focus::Choose(next));
    }
    app.party_wheel(-1);
    assert_eq!(app.contest.controls.focus, Focus::Choose(first));
    app.party_click(Target::Action(Focus::Choose(away)));
    app.set_round_focus(Focus::Choose(away));
    app.key_down(KeyCode::Enter, None);
    assert_eq!(
        app.contest.game.as_ref().unwrap().core().chooser(),
        Some(seat)
    );
    app.key_down(KeyCode::ArrowDown, None);
    assert_eq!(app.contest.controls.focus, Focus::Choose(next));
}
