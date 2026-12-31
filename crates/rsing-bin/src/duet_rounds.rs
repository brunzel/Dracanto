//! Rounds in which the singers have different voices, from the song list to the
//! results.
use super::*;
use crate::tests::app_with;
use rsing_format::{parse_song, Part};
use rsing_library::stats::{fingerprint, Person};
use rsing_ui::results::NextStep;
use std::time::{Duration, Instant};
use Part::{One, Two};

/// 62.5 ms per beat. Together at 20-21 s, then part 2 alone at 30-31 s and at
/// 50-51 s, and part 1 alone at 40-41 s.
const DUET: &str = "#TITLE:Both\n#ARTIST:Synthetic\n#BPM:240\n#GAP:20000\n#AUDIO:a.wav\n\
P1\n: 0 16 0 la\n- 16\n: 320 16 0 lo\n- 336\nP2\n: 0 16 4 li\n- 16\n: 160 16 2 lu\n- 176\n: 480 16 5 le\n- 496\nE\n";

/// An application with statistics in memory that counts the duet in.
fn counting(name: &str, singers: &[&str]) -> App {
    counting_in(DUET, name, singers)
}

pub(super) fn counting_in(chart: &str, name: &str, singers: &[&str]) -> App {
    let path = std::env::temp_dir().join(format!("rsing-duet-{name}-{}.txt", std::process::id()));
    std::fs::write(&path, chart).unwrap();
    let mut app = app_with(&parse_song(chart));
    app.statistics.worker = Some(rsing_library::stats::worker::Worker::open(None));
    app.statistics.roster = singers.iter().map(|n| Person::guest((*n).into())).collect();
    app.game.library[0].txt_path = path;
    app.game.library[0].audio = None;
    app.game
        .confirm_players(singers.iter().map(|n| n.to_string()).collect());
    app.game.select_song(0);
    app
}

pub(super) fn silence(ms: usize) -> Arc<rsing_audio::DecodedAudio> {
    Arc::new(rsing_audio::DecodedAudio {
        samples: vec![0.0; ms],
        channels: 1,
        sample_rate: 1_000,
    })
}

pub(super) fn until(app: &mut App, done: impl Fn(&App) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !done(app) {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(2));
        app.poll_statistics();
    }
}

/// Let the countdown read the chart. It does not wait for other files.
pub(super) fn read_chart(app: &mut App) {
    let deadline = Instant::now() + Duration::from_secs(5);
    app.tick_start(10.0);
    while app.game.state == AppState::Countdown && app.song_files.chart().is_none() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(2));
        app.tick_start(0.1);
    }
}

/// Wait until everything that was sung is stored.
pub(super) fn save(app: &mut App) {
    until(app, |app| app.statistics.worker.as_ref().unwrap().saved());
}

pub(super) fn begin(app: &mut App) {
    // A song only starts with statistics that can be written.
    save(app);
    read_chart(app);
    app.game.countdown_ms = 1.0;
    app.tick_start(10.0);
    assert_eq!(app.game.state, AppState::Gameplay);
}

pub(super) fn start(app: &mut App) {
    begin(app);
    // A minute of silence instead of a file with sound.
    let session = singing(app);
    session.audio.load_decoded(silence(60_000));
    session.audio_started = true;
    session.playback.skippable = true;
    session.playback.restartable = true;
}

pub(super) fn singing(app: &mut App) -> &mut GameplaySession {
    match &mut app.screen {
        Screen::Gameplay(session) => session,
        Screen::None => panic!("no song"),
    }
}

/// Everybody sings their own voice up to this moment of the song, except for
/// those who are `silent`.
pub(super) fn sing(app: &mut App, until_ms: f64, silent: &[usize]) {
    use rsing_ui::sheet::active_pitch;
    let session = singing(app);
    let clock = session.audio.clock().clone();
    let block = session.engine.block_duration_ms();
    while clock.position_ms() < until_ms {
        clock.advance_ms(block);
        for player in 0..session.num_players {
            let heard = clock.position_ms() - session.engine.mic_delay_of(player);
            let notes = &session.voice(player).model.notes;
            // One block longer, or the phase of the blocks would matter.
            let pitch = active_pitch(heard, notes).or_else(|| active_pitch(heard - 50.0, notes));
            let pitch = pitch.filter(|_| !silent.contains(&player));
            session.engine.record_pitch(player, pitch);
        }
        let scores = session.engine.live_scores();
        session.present(block, &scores, false);
    }
}

fn parts(app: &mut App) -> Vec<Option<Part>> {
    let session = singing(app);
    let part = |player| session.engine.part(player);
    (0..session.num_players).map(part).collect()
}

const SOLO: &str = "#TITLE:Alone\n#ARTIST:Synthetic\n#BPM:240\n#GAP:20000\n#AUDIO:a.wav\n\
: 0 16 0 one\n- 16\n: 320 16 0 two\nE\n";

/// A song folder that goes away with its test.
struct SongFolder(PathBuf);

impl Drop for SongFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// An application in the main menu that has read its songs from a folder: a solo
/// song and a duet side by side, a category with nothing but a duet, and one
/// with another solo song. All of them have the tags of a medley.
fn app_of_a_folder(name: &str, singers: &[&str]) -> (SongFolder, App) {
    let root = std::env::temp_dir().join(format!("rsing-folder-{name}-{}", std::process::id()));
    for (folder, file, chart) in [
        ("Musicals/Stage", "duet.txt", DUET.replace("Both", "Stage")),
        ("Pop/Both", "duet.txt", DUET.into()),
        ("Pop/Both", "solo.txt", SOLO.into()),
        ("Rock/Loud", "solo.txt", SOLO.replace("Alone", "Loud")),
    ] {
        let folder = root.join(folder);
        std::fs::create_dir_all(&folder).unwrap();
        let tags = "#MEDLEYSTARTBEAT:0\n#MEDLEYENDBEAT:336\n#AUDIO";
        std::fs::write(folder.join(file), chart.replace("#AUDIO", tags)).unwrap();
        std::fs::write(folder.join("a.wav"), b"").unwrap();
    }
    let folder = SongFolder(root);
    let library = rsing_library::scan_library(&folder.0);
    assert_eq!(library.errors, Vec::<String>::new());
    let titles: Vec<_> = library.songs.iter().map(|song| &*song.title).collect();
    assert_eq!(titles, ["Stage", "Alone", "Both", "Loud"]);

    let themes = rsing_render::ThemeCatalog::from_dir(std::path::Path::new("/no-themes"));
    let mut app = App::from_library(library.songs, Default::default(), themes);
    app.statistics.worker = Some(rsing_library::stats::worker::Worker::open(None));
    app.statistics.roster = singers.iter().map(|n| Person::guest((*n).into())).collect();
    (folder, app)
}

/// Open a mode from the main menu with the arrow keys and Enter.
pub(super) fn press_menu(app: &mut App, mode: Entry) {
    app.game.state = AppState::MainMenu;
    let sings = matches!(mode, Entry::Normal | Entry::Medley);
    let page = if sings { Entry::Sing } else { Entry::Party };
    let selected = |app: &mut App| match app.card_page() {
        Some(page) => page.selected(),
        None => app.main_menu.selected(),
    };
    for (entry, key) in [(page, KeyCode::ArrowDown), (mode, KeyCode::ArrowRight)] {
        // Once around at most: an entry that is missing must not be looked for forever.
        for _ in Entry::ALL {
            if selected(app) != Some(entry) {
                app.key_down(key, None);
            }
        }
        assert_eq!(selected(app), Some(entry), "not in the menu");
        app.key_down(KeyCode::Enter, None);
    }
}

/// The group and the title that are selected in the song list.
fn selected(app: &App) -> (&str, &str) {
    let songs = &app.game.library;
    let song = app.song_select.selected(songs).unwrap();
    let group = app.song_select.group().unwrap().code();
    (group, &songs[song].title)
}

#[test]
fn a_duet_is_scored_shown_and_stored_part_by_part() {
    let mut app = counting("round", &["Ann", "Ben", "Cem"]);
    start(&mut app);
    let sung = [Some(One), Some(Two), Some(One)];
    assert_eq!(parts(&mut app), sung);
    // The third one stops after the first line.
    sing(&mut app, 25_000.0, &[]);
    sing(&mut app, 45_000.0, &[2]);
    // Everybody waits for the last line of part 2, also with the Esc key.
    assert!(!singing(&mut app).engine.all_decided());
    app.key_down(KeyCode::Escape, None);
    assert_eq!(app.game.state, AppState::ConfirmExit);
    app.key_down(KeyCode::KeyN, None);
    assert_eq!(app.game.state, AppState::Gameplay);
    sing(&mut app, 53_000.0, &[]);
    assert!(singing(&mut app).engine.all_decided());
    app.key_down(KeyCode::Escape, None);
    assert!(singing(&mut app).reached_end());
    app.finish_song();
    assert_eq!(app.game.state, AppState::Results);

    let rows = &app.results;
    let scores: Vec<_> = rows.iter().map(|row| row.score).collect();
    assert_eq!(scores, [10_000, 10_000, 5_000]);
    let part: Vec<_> = rows.iter().map(|row| row.part).collect();
    assert_eq!(part, sung);
    assert_eq!(rsing_ui::result_winners(rows), [false; 3]);
    let strips = rsing_ui::performance::Review::new(rows).strips;
    let lines: Vec<_> = strips.iter().map(|strip| strip.blocks.len()).collect();
    assert_eq!(lines, [2, 3, 2]);

    // The statistics keep one song with the best result of each part.
    let key = fingerprint(&parse_song(DUET)).unwrap();
    let past = |app: &App| Some(app.statistics.songs.as_ref()?.get(&key)?.best.clone());
    until(&mut app, |app| past(app).is_some());
    let best = past(&app).unwrap().map(|levels| {
        let best = levels.into_iter().flatten().next();
        best.map(|best| (best.name, best.score, best.part))
    });
    let holder = |name: &str, part| Some((name.to_string(), 10_000, part));
    assert_eq!(best, [None, holder("Ann", 1), holder("Ben", 2)]);
}

#[test]
fn one_singer_alone_skips_the_solos_of_the_partner() {
    let mut app = counting("alone", &["Ann"]);
    app.game.session.chosen_parts = vec![One];
    start(&mut app);
    sing(&mut app, 22_000.0, &[]);
    app.key_down(KeyCode::KeyS, None);
    assert_eq!(singing(&mut app).audio.position_ms(), 36_000.0);
    sing(&mut app, 43_000.0, &[]);
    // Part 2 still has a line, but nobody sings it.
    app.key_down(KeyCode::KeyS, None);
    assert!(singing(&mut app).reached_end());
    app.finish_song();
    assert_eq!(app.results[0].score, 10_000);
}

#[test]
fn starting_again_keeps_the_parts_and_the_list_does_not() {
    let mut app = counting("again", &["Ann", "Ben"]);
    app.game.session.chosen_parts = vec![Two, Two];
    start(&mut app);
    let both = [Some(Two), Some(Two)];
    assert_eq!(parts(&mut app), both);

    app.key_down(KeyCode::KeyP, None);
    app.key_down(KeyCode::KeyR, None);
    assert_eq!(app.game.state, AppState::Countdown);
    let chart = app.song_files.chart().expect("the paused song is reused");
    assert!(chart.is_duet(), "the whole chart, not one voice");
    start(&mut app);
    assert_eq!(parts(&mut app), both);

    singing(&mut app).playback.outro_skipped = true;
    app.finish_song();
    app.leave_results(NextStep::Restart);
    assert_eq!(app.game.state, AppState::Countdown);
    start(&mut app);
    assert_eq!(parts(&mut app), both);

    singing(&mut app).playback.outro_skipped = true;
    app.finish_song();
    app.leave_results(NextStep::Songs);
    app.game.select_song(0);
    start(&mut app);
    assert_eq!(parts(&mut app), [Some(One), Some(Two)]);
}

/// Wait for the answer of the statistics about the records of the singers. The
/// worker answers in the order of the questions: once it has answered the next
/// one, a missing record is an answer too.
pub(super) fn records(app: &mut App) -> Vec<Option<i64>> {
    app.statistics.songs = None;
    app.statistics.request_songs(None);
    until(app, |app| app.statistics.songs.is_some());
    let score = |record: &Option<_>| {
        record
            .as_ref()
            .map(|r: &rsing_ui::show::SongRecord| r.score)
    };
    app.counting.records.iter().map(score).collect()
}

#[test]
fn every_singer_sees_the_record_of_the_own_part() {
    let mut app = counting("holder", &["Ann", "Ben"]);
    app.game.session.chosen_parts = vec![Two, Two];
    start(&mut app);
    sing(&mut app, 53_000.0, &[1]);
    singing(&mut app).playback.outro_skipped = true;
    app.finish_song();
    app.leave_results(NextStep::Songs);
    // A question that overtakes the round would find no record.
    save(&mut app);

    app.tick_start(1.0);
    app.game.select_song(0);
    choosing(&mut app);
    // The key, the records of both, and whether they are one and the same.
    for (key, expected, common) in [
        (None, [None, Some(10_000)], false),
        (Some(KeyCode::Tab), [Some(10_000), None], false),
        (Some(KeyCode::Digit2), [Some(10_000); 2], true),
        (Some(KeyCode::Tab), [None; 2], true),
    ] {
        if let Some(key) = key {
            app.key_down(key, None);
            assert!(app.counting.records.is_empty(), "no old record remains");
            app.tick_start(1.0);
        }
        assert_eq!(records(&mut app), expected, "{key:?}");
        assert_eq!(app.counting.common_record, common, "{key:?}");
        let shown = [0, 1].map(|player| app.counting.own_record(player));
        assert_eq!(shown, if common { [None; 2] } else { expected });
    }

    // They go on with the song, to the card of each singer.
    app.key_down(KeyCode::Digit1, None);
    app.tick_start(1.0);
    assert_eq!(records(&mut app), [Some(10_000), None]);
    begin(&mut app);
    let show = &singing(&mut app).show;
    let shown = [0, 1].map(|player| show.record(player).map(|record| record.score));
    assert_eq!(shown, [Some(10_000), None]);
}

/// A record is beaten only by somebody who sings the same part.
#[test]
fn new_records_are_those_of_the_same_part() {
    let mut app = counting("new-records", &["Ann", "Ben"]);
    // The parts, who stops after the first line, and who has a new record.
    let rounds: [([Part; 2], &[usize], [bool; 2]); 3] = [
        ([One, Two], &[1], [false, false]),
        // As good as the record of part 1, but the one of part 2 was lower.
        ([One, Two], &[], [false, true]),
        ([Two, One], &[1], [false, false]),
    ];
    for (chosen, silent, expected) in rounds {
        app.game.session.chosen_parts = chosen.into();
        start(&mut app);
        sing(&mut app, 25_000.0, &[]);
        sing(&mut app, 53_000.0, silent);
        singing(&mut app).playback.outro_skipped = true;
        app.finish_song();
        until(&mut app, |app| app.statistics.song_records.len() == 2);
        let records = &app.statistics.song_records;
        let new = rsing_ui::new_records(&app.results, records);
        assert_eq!(new, expected, "{chosen:?} against {records:?}");
        app.leave_results(NextStep::Songs);
        app.tick_start(1.0);
        app.game.select_song(0);
    }
}

#[test]
fn the_results_name_the_parts_like_the_stage() {
    for (names, expected) in [
        ("", ["Part 1", "Part 2"]),
        ("#P1:Lead\n#P2:Echo\n", ["Lead", "Echo"]),
        // One name alone would not say who sings the other part.
        ("#P1:Lead\n", ["Part 1", "Part 2"]),
    ] {
        let chart = DUET.replace("#BPM", &format!("{names}#BPM"));
        let mut app = counting_in(&chart, "names", &["Ann", "Ben"]);
        start(&mut app);
        singing(&mut app).playback.outro_skipped = true;
        app.finish_song();
        let shown: Vec<_> = app.results.iter().map(|row| &*row.part_name).collect();
        assert_eq!(shown, expected);
    }
}

#[test]
fn a_round_lasts_from_the_first_to_the_last_note_of_both_parts() {
    // Part 1 has only 40-41 s, part 2 begins at 20 s and ends at 51 s. The
    // tags would cut off both ends of part 2.
    let chart = "#TITLE:Late\n#ARTIST:Synthetic\n#BPM:240\n#GAP:20000\n#AUDIO:a.wav\n\
#START:38\n#END:45000\nP1\n: 320 16 0 lo\n- 336\n\
P2\n: 0 16 4 li\n- 16\n: 480 16 5 le\n- 496\nE\n";
    for part in Part::ALL {
        let mut app = counting_in(chart, "range", &["Ann"]);
        app.game.session.chosen_parts = vec![part];
        // The file ends together with the last note.
        app.game.library[0].audio = Some("a.wav".into());
        let path = app.selected_audio_path().unwrap();
        app.song_audio.provide(path, silence(51_000));
        let delay_ms = app.slowest_mic_ms();
        read_chart(&mut app);
        let (prefs, audio_ms) = (&app.settings.singing, app.song_audio.duration_ms());
        let counted = app.song_files.range(&[part], prefs, delay_ms, audio_ms);
        let counted = counted.map(|range| (range.start_ms, range.end_ms));
        assert_eq!(counted, Some((17_000.0, Some(51_000.0))), "{part:?}");

        begin(&mut app);
        let session = singing(&mut app);
        let range = (session.playback.start_ms, session.playback.end_ms);
        assert_eq!(range, (17_000.0, None), "{part:?}");
        // Silence follows until the microphones have delivered that note.
        assert!(session.audio.duration_ms() >= 51_000.0 + delay_ms);
    }
}

#[test]
fn a_challenge_draws_another_song_instead_of_a_duet() {
    let mut app = counting("challenge", &["Ann", "Ben"]);
    app.contest.game =
        rsing_ui::challenge::Challenge::new(vec!["Ann".into(), "Ben".into()], 1, 0).map(Into::into);
    app.contest.challenge_mut().unwrap().draw_song(&[0], 0.0);
    read_chart(&mut app);
    assert_ne!(app.game.state, AppState::Countdown);
    assert!(matches!(app.screen, Screen::None));
    assert!(app.contest.notice.is_some());
}

#[test]
fn the_start_signal_is_kept_away_from_the_notes_of_both_parts() {
    let mut app = counting("signal", &["Ann"]);
    app.game.session.chosen_parts = vec![One];
    start(&mut app);
    let session = singing(&mut app);
    for (ms, free) in [(19_000.0, true), (19_800.0, false), (29_800.0, false)] {
        session.audio.seek(ms);
        assert_eq!(session.starts_without_notes(), free, "{ms}");
    }
}

#[test]
fn canti_has_a_solo_only_while_all_sung_voices_rest() {
    let mut app = counting("mood", &["Ann", "Ben"]);
    // Part 1 rests from 21 s to 40 s, part 2 until 30 s and again from 31 s.
    let left = |app: &mut App, ms: f64| {
        let session = singing(app);
        session.audio.seek(ms);
        session.mood().rest_left.map(f32::round)
    };
    start(&mut app);
    assert_eq!(left(&mut app, 24_000.0), Some(6.0));
    assert_eq!(left(&mut app, 30_600.0), None);
    assert_eq!(left(&mut app, 33_000.0), Some(7.0));
    app.game.session.chosen_parts = vec![One, One];
    app.abort_song();
    app.game.sing_again();
    start(&mut app);
    assert_eq!(left(&mut app, 30_600.0), Some(9.0));
}

type Items = Vec<rsing_render::draw::Instance>;

/// What the stage shows at one moment of a round.
fn picture(
    (gpu, text): (&Gpu, &mut TextRenderer),
    song: &rsing_format::Song,
    parts: &[Part],
    now_ms: f64,
) -> Items {
    let names = ["Ann", "Ben", "Cem", "Dan"].map(String::from);
    let mut round = sing_scenes::Simulation::with_parts(song.clone(), parts);
    round.run_to(now_ms, |_, _, note| note.map(|note| note.pitch));
    let mut list = DrawList::new();
    round.draw(text, gpu, &mut list, &names, (1280.0, 720.0), |_| {});
    list.items
}

/// Everybody on one part have the stage of a solo song. The names of the parts
/// come on top of it, and what the partner sings in the long rests.
#[test]
fn one_part_for_everybody_is_drawn_like_a_solo_song() {
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("skipped: no GPU");
        return;
    };
    let mut text = TextRenderer::new();
    let song = parse_song(DUET);
    for now in [0.0, 20_600.0, 30_700.0, 40_800.0, 52_000.0] {
        for (part, players) in [(One, 1), (Two, 1), (One, 2), (Two, 2), (Two, 4)] {
            let parts = vec![part; players];
            let drawn = picture((&gpu, &mut text), &song, &parts, now);
            let solo = picture((&gpu, &mut text), &song.voice(part), &parts, now);
            let mut rest = drawn.iter().map(|item| format!("{item:?}"));
            for item in &solo {
                let item = format!("{item:?}");
                assert!(rest.any(|own| own == item), "{parts:?} at {now}: {item}");
            }
            // "Part 1" has five letters, and so has every card.
            let more = drawn.len() - solo.len();
            let aside = matches!((part, now), (One, 30_700.0) | (Two, 40_800.0));
            assert_eq!(more > 5 * players, aside, "{parts:?} at {now}: {more}");
        }
    }
}

/// Each voice has its own cache for the lyrics, also if both have as many
/// lines, and its own notes. What the upper one sings changes nothing below.
#[test]
fn two_voices_do_not_mix() {
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("skipped: no GPU");
        return;
    };
    let mut text = TextRenderer::new();
    let chart = DUET.replace(": 480 16 5 le\n- 496\n", "");
    let other = chart.replace(": 0 16 0 la", ": 0 12 7 something else");
    let lower = |text: &mut TextRenderer, chart: &str| {
        let song = parse_song(chart);
        assert_eq!(song.p1_lines.len(), song.p2_lines.len());
        let layout = rsing_ui::stage_layout::StageLayout::with_voices(2, 2, false, 1280.0, 720.0);
        let storey = layout.storey(1);
        let items = picture((&gpu, text), &song, &[One, Two], 20_600.0);
        let below = |item: &&rsing_render::draw::Instance| {
            let [_, y, _, h] = item.pos_size;
            y >= storey.panel.y && y + h <= storey.lyrics.bottom()
        };
        let items: Vec<_> = items.iter().filter(below).collect();
        format!("{items:?}")
    };
    let first = lower(&mut text, &chart);
    assert!(first.len() > 1_000);
    assert!(first == lower(&mut text, &other));
    assert!(first != lower(&mut text, &chart.replace(" li", " else")));
}

/// Keep the countdown busy until its chart is known and its stage stands.
pub(super) fn choosing(app: &mut App) {
    read_chart(app);
    app.tick_start(1.0);
    assert_eq!(app.game.state, AppState::Countdown);
}

#[test]
fn the_parts_change_in_the_count_in_and_the_count_begins_again() {
    let mut app = counting("choice", &["Ann", "Ben", "Cem"]);
    choosing(&mut app);
    assert_eq!(app.game.session.parts(), [One, Two, One]);
    type Press = fn(&mut App);
    let presses: [(Press, [Part; 3]); 6] = [
        (|app| app.key_down(KeyCode::Tab, None), [Two, One, Two]),
        (|app| app.key_down(KeyCode::Digit2, None), [Two, Two, Two]),
        (|app| app.key_down(KeyCode::Numpad3, None), [Two, Two, One]),
        (|app| app.mouse_action(Action::Part(0)), [One, Two, One]),
        (|app| app.mouse_action(Action::Part(0)), [Two, Two, One]),
        (|app| app.key_down(KeyCode::Tab, None), [One, One, Two]),
    ];
    for (press, expected) in presses {
        app.tick_start(1_200.0);
        assert!(app.game.countdown_ms < 2_000.0);
        press(&mut app);
        assert_eq!(app.game.session.parts(), expected);
        assert_eq!(app.game.countdown_ms, 3_000.0, "{expected:?}");
    }
    // There is no fourth singer.
    app.tick_start(500.0);
    app.key_down(KeyCode::Digit4, None);
    assert_eq!(app.game.session.parts(), [One, One, Two]);
    assert_eq!(app.game.countdown_ms, 2_500.0);
    start(&mut app);
    assert_eq!(parts(&mut app), [Some(One), Some(One), Some(Two)]);
}

#[test]
fn six_singers_have_a_key_each() {
    let six = ["Ann", "Ben", "Cem", "Dan", "Eva", "Fay"];
    let mut app = counting("six", &six);
    choosing(&mut app);
    assert_eq!(app.game.session.parts(), [One, Two, One, Two, One, Two]);
    app.key_down(KeyCode::Digit6, None);
    app.key_down(KeyCode::Numpad5, None);
    assert_eq!(app.game.session.parts(), [One, Two, One, Two, Two, One]);
    start(&mut app);
    let sung = parts(&mut app);
    assert_eq!(
        sung,
        [One, Two, One, Two, Two, One].map(Some),
        "the round has all six"
    );
}

#[test]
fn space_stops_the_count_until_it_is_pressed_again() {
    let mut app = counting("space", &["Ann", "Ben"]);
    choosing(&mut app);
    app.tick_start(1_000.0);
    let left = app.game.countdown_ms;
    app.key_down(KeyCode::Space, None);
    for _ in 0..50 {
        app.tick_start(100.0);
    }
    assert_eq!(app.game.state, AppState::Countdown);
    assert_eq!(app.game.countdown_ms, left);
    // A choice does not end the pause, but the whole count follows it.
    app.key_down(KeyCode::Digit1, None);
    app.tick_start(100.0);
    assert_eq!(app.game.countdown_ms, 3_000.0);
    app.key_down(KeyCode::Space, None);
    app.tick_start(100.0);
    assert_eq!(app.game.countdown_ms, 2_900.0);
    // At the last moment the names of the singers have faded already.
    app.game.countdown_ms = 40.0;
    app.key_down(KeyCode::Space, None);
    assert_eq!(app.game.countdown_ms, rsing_ui::count_in::HANDOVER_MS);
    app.key_down(KeyCode::Space, None);
    // The next song is counted without a stop.
    app.key_down(KeyCode::Space, None);
    app.key_down(KeyCode::Escape, None);
    app.tick_start(1.0);
    app.game.select_song(0);
    choosing(&mut app);
    let left = app.game.countdown_ms;
    app.tick_start(100.0);
    assert!(app.game.countdown_ms < left);
}

#[test]
fn the_count_in_of_a_solo_song_knows_none_of_these_keys() {
    let solo = "#TITLE:One\n#ARTIST:Synthetic\n#BPM:240\n#AUDIO:a.wav\n: 0 16 0 la\n- 16\nE\n";
    let mut app = counting_in(solo, "solo-keys", &["Ann", "Ben"]);
    choosing(&mut app);
    app.tick_start(1_000.0);
    let left = app.game.countdown_ms;
    for key in [KeyCode::Tab, KeyCode::Digit1, KeyCode::Space] {
        app.key_down(key, None);
    }
    app.mouse_action(Action::Part(0));
    assert_eq!(app.game.countdown_ms, left);
    assert!(app.game.session.chosen_parts.is_empty());
    app.tick_start(100.0);
    assert_eq!(app.game.countdown_ms, left - 100.0);
}

#[test]
fn a_duet_is_chosen_sung_and_sung_again() {
    let (_folder, mut app) = app_of_a_folder("sing", &["Ann", "Ben"]);
    press_menu(&mut app, Entry::Normal);
    assert_eq!(app.game.state, AppState::PlayerSelect);
    app.game.confirm_players(vec!["Ann".into(), "Ben".into()]);
    app.update_song_select(16.0);
    assert_eq!(selected(&app), ("/all", "Alone"));
    app.key_down(KeyCode::ArrowUp, None);
    assert_eq!(selected(&app), ("/duets", "Both"));
    assert_eq!(app.song_select.visible_indices(), [2, 0]);
    // The words of the second part are found, too.
    app.key_down(KeyCode::ArrowDown, None);
    for letter in "lu".chars() {
        app.key_down(KeyCode::KeyA, Some(letter));
    }
    assert_eq!(app.song_select.visible_indices(), [2, 0]);
    app.key_down(KeyCode::Enter, None);
    assert_eq!(app.game.state, AppState::Countdown);

    let key = app.game.library[2].facts.key.clone();
    let parts_sung = [Some(One), Some(Two)];
    let path = app.selected_audio_path().unwrap();
    app.song_audio.provide(path, silence(60_000));
    start(&mut app);
    assert_eq!(parts(&mut app), parts_sung);
    // Ben stops after the first of three lines.
    sing(&mut app, 25_000.0, &[]);
    sing(&mut app, 53_000.0, &[1]);
    let scores = |app: &mut App| {
        app.key_down(KeyCode::Escape, None);
        app.finish_song();
        assert_eq!(app.game.state, AppState::Results);
        app.results.iter().map(|row| row.score).collect::<Vec<_>>()
    };
    let first = scores(&mut app);
    assert!(first[0] == 10_000 && first[1] < 5_000, "{first:?}");

    app.leave_results(NextStep::Restart);
    start(&mut app);
    assert_eq!(parts(&mut app), parts_sung);
    sing(&mut app, 53_000.0, &[]);
    assert_eq!(scores(&mut app), [10_000; 2]);
    app.leave_results(NextStep::Songs);
    save(&mut app);

    // The list is where it was and knows the record of each part.
    app.statistics.songs = None;
    app.update_song_select(16.0);
    until(&mut app, |app| app.statistics.songs.is_some());
    assert_eq!(selected(&app).1, "Both");
    let past = app.statistics.songs.as_ref().unwrap().get(&key).unwrap();
    let best = |part: usize| past.best[part].iter().flatten().next();
    let best = [0, 1, 2].map(|part| best(part).map(|best| (&*best.name, best.score)));
    let expected = [None, Some(("Ann", 10_000)), Some(("Ben", 10_000))];
    assert_eq!((past.plays, best), (2, expected));
}

#[test]
fn a_challenge_never_draws_a_duet() {
    let (_folder, mut app) = app_of_a_folder("draw", &["Ann", "Ben"]);
    // The songs arrive while the names of the singers are typed.
    let songs = std::mem::take(&mut app.game.library);
    let (sender, receiver) = std::sync::mpsc::channel();
    app.library_reading = Some(receiver);
    press_menu(&mut app, Entry::Challenge);
    let library = rsing_library::Library {
        songs,
        ..Default::default()
    };
    sender.send(library.into()).unwrap();
    app.poll_library();
    assert_eq!(app.song_select.categories, ["Pop", "Rock"]);

    let names = vec!["Ann".into(), "Ben".into()];
    let everywhere = vec![("List".to_string(), vec![0, 1, 2, 3])];
    let choices = rsing_ui::contest::choices(&app.game.library, everywhere);
    app.game.state = AppState::ChallengeRound;
    let round = |app: &App| app.contest.challenge().unwrap().current().cloned().unwrap();
    // All songs, then one folder after the other, and a playlist with duets.
    let lists = choices.len() - 1;
    for (choice, expected) in [
        ([0, 0], [1, 3]),
        ([1, 0], [1, 1]),
        ([1, 1], [3, 3]),
        ([lists, 0], [1, 3]),
    ] {
        use rsing_ui::contest_screen::Focus;
        // A broken song stays out for the whole contest. Check each source afresh.
        let mut game = rsing_ui::challenge::Challenge::new(names.clone(), 1, 0).unwrap();
        game.choices.clone_from(&choices);
        app.contest.begin(game.into());
        for (field, place) in [(Focus::Kind, 0), (Focus::Shelf, 1)] {
            for _ in 0..=lists {
                if round(&app).choice[place] == choice[place] {
                    break;
                }
                app.set_round_focus(field);
                app.key_down(KeyCode::ArrowRight, None);
            }
            assert_eq!(round(&app).choice[place], choice[place]);
        }
        let mut singles: std::collections::HashSet<_> = expected.into_iter().collect();
        while !singles.is_empty() {
            app.key_down(KeyCode::KeyR, None);
            let song = round(&app).song().expect("there is a song to draw");
            assert!(singles.remove(&song), "{choice:?}: {song}");
            app.discard_contest_song();
        }
        app.key_down(KeyCode::KeyR, None);
        assert!(
            round(&app).song().is_none(),
            "only duets or broken songs remain"
        );
    }
}

#[test]
fn a_medley_never_plays_a_duet() {
    let (_folder, mut app) = app_of_a_folder("medley", &["Ann"]);
    let playable = |app: &App| {
        let songs = app.game.library.iter();
        songs.map(|song| song.medley.is_some()).collect::<Vec<_>>()
    };
    assert_eq!(playable(&app), [false, true, false, true]);
    press_menu(&mut app, Entry::Medley);
    app.game.confirm_players(vec!["Ann".into()]);
    for cursor in [1, 2, 3] {
        app.game.state = AppState::Medley;
        app.medley.cursor = cursor;
        app.medley_key(KeyCode::Enter);
        let first = app.game.session.song_index.unwrap();
        let mut songs = std::iter::once(first).chain(app.medley.remaining.iter().copied());
        assert!(songs.all(|song| [1, 3].contains(&song)));
    }
    // The queue is filled from a list without duets, also by a search.
    app.game.state = AppState::Medley;
    app.medley.cursor = 0;
    app.medley_key(KeyCode::Enter);
    assert_eq!(app.game.state, AppState::SongSelect);
    app.update_song_select(16.0);
    assert_eq!(app.song_select.categories, ["Pop", "Rock"]);
    for (search, shown) in [("", 2), ("synthetic", 2), ("both", 0)] {
        app.song_select.set_filter(search.into(), &app.game.library);
        assert_eq!(app.song_select.visible_indices().len(), shown, "{search}");
    }
}
