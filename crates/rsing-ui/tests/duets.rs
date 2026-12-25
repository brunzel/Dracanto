//! Rounds in which the singers have different voices: everybody is scored,
//! shown and measured on their own one.

use rsing_audio::SongClock;
use rsing_format::{beat_to_ms, parse_song, Part, Song};
use rsing_scoring::Difficulty;
use rsing_ui::motion::MotionPolicy;
use rsing_ui::performance::Review;
use rsing_ui::show::Show;
use rsing_ui::{playback_range, usual_part, GameplayEngine, ResultRow, Skip, SongVoice};
use std::sync::Arc;
use Part::{One, Two};

/// 62.5 ms per beat, the first beat at 20 s. The parts begin together. Then
/// part 2 goes on at 30 s, part 1 at 44 s and part 2 again at 60 s.
const DUET: &str = "#TITLE:Two\n#ARTIST:Synthetic\n#BPM:240\n#GAP:20000\n\
P1\n: 0 8 0 one \n* 8 8 4 two\n- 16\n: 384 16 7 three\n- 400\n\
P2\n: 0 16 9 uno\n- 16\n: 160 8 2 dos \n: 168 8 1 y\n- 176\n* 640 16 -3 tres\n- 656\nE\n";

struct Round {
    song: Song,
    voices: Vec<SongVoice>,
    engine: GameplayEngine,
    clock: Arc<SongClock>,
    show: Show,
}

impl Round {
    fn new(song: Song, parts: &[Part]) -> Self {
        let clock = Arc::new(SongClock::new());
        let voices = SongVoice::all(&song);
        let hard = Difficulty::Hard;
        let engine =
            GameplayEngine::with_voices(&song, &voices, parts, 44_100, 2_048, clock.clone(), hard);
        Self {
            song,
            voices,
            engine,
            clock,
            show: Show::default(),
        }
    }

    /// Everybody sings the beats of their own voice, as far as `sings(player, ms)`
    /// allows. Returns the finished lines as player and line.
    fn sing(&mut self, sings: impl Fn(usize, f64) -> bool) -> Vec<(usize, usize)> {
        self.sing_until(f64::INFINITY, sings)
    }

    fn sing_until(
        &mut self,
        until_ms: f64,
        sings: impl Fn(usize, f64) -> bool,
    ) -> Vec<(usize, usize)> {
        let meta = &self.song.metadata;
        let ms = |beat| beat_to_ms(beat, meta.bpm, meta.gap_ms as f64);
        let mut beats = Vec::new();
        for player in 0..self.engine.num_players {
            for note in self.voices[self.engine.voice_of()[player]].song.all_notes() {
                beats.extend((0..note.length as usize).map(|beat| {
                    let middle = ms(note.start_beat + beat as f64 + 0.5);
                    (middle, player, note.pitch as f64)
                }));
            }
        }
        beats.retain(|(middle, ..)| *middle < until_ms);
        beats.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut lines = Vec::new();
        for (middle, player, pitch) in beats {
            // A bit later, or rounding would leave the beat to the next one.
            let now = middle + 0.5 + self.engine.mic_delay_ms;
            self.clock.set_position_ms(now);
            let pitch = Some(pitch).filter(|_| sings(player, middle));
            self.engine.record_pitch(player, pitch);
            let finished = self.engine.update(&self.voices);
            lines.extend(finished.iter().map(|line| (line.player, line.line)));
            let policy = MotionPolicy::default();
            let (engine, show) = (&mut self.engine, &mut self.show);
            show.advance(10.0, now, engine, &self.voices, &finished, policy);
        }
        lines
    }

    fn scores(&self) -> Vec<i64> {
        let results = self.engine.results(&self.voices);
        results.iter().map(|result| result.score).collect()
    }

    fn rows(&self) -> Vec<ResultRow> {
        let results = self.engine.results(&self.voices);
        let row = |(player, result)| ResultRow {
            part: self.engine.part(player),
            ..ResultRow::new(
                format!("Singer {player}"),
                &self.voices[self.engine.voice_of()[player]].song,
                result,
            )
        };
        results.iter().enumerate().map(row).collect()
    }
}

fn duet(parts: &[Part]) -> Round {
    Round::new(parse_song(DUET), parts)
}

#[test]
fn both_parts_sung_perfectly_earn_ten_thousand_points_each() {
    for parts in [[One, Two], [Two, One]] {
        let mut round = duet(&parts);
        let mut lines = round.sing(|_, _| true);
        assert_eq!(round.scores(), [10_000, 10_000], "{parts:?}");
        assert_eq!(round.engine.live_scores(), [10_000, 10_000]);
        assert!(round.engine.all_decided());
        // Two lines in part 1, three in part 2, each reported once.
        lines.sort();
        let counts = parts.map(|part| if part == One { 2 } else { 3 });
        let expected: Vec<_> = (0..2)
            .flat_map(|player| (0..counts[player]).map(move |line| (player, line)))
            .collect();
        assert_eq!(lines, expected);
        let hits: Vec<_> = round.engine.note_hits().iter().map(Vec::len).collect();
        assert_eq!(hits, parts.map(|part| if part == One { 3 } else { 4 }));
        assert!(round
            .engine
            .note_hits()
            .iter()
            .flatten()
            .all(|h| *h == Some(true)));
        assert_eq!([0, 1].map(|p| round.engine.part(p)), parts.map(Some));
    }
}

#[test]
fn four_singers_share_the_parts_and_miss_only_their_own_notes() {
    let parts: Vec<_> = (0..4).map(usual_part).collect();
    assert_eq!(parts, [One, Two, One, Two]);
    let mut round = duet(&parts);
    assert_eq!(round.engine.voice_of(), [0, 1, 0, 1]);
    // The third one is silent in the second line of part 1, the fourth one in
    // the last line of part 2.
    round.sing(|player, ms| match player {
        2 => ms < 40_000.0,
        3 => ms < 50_000.0,
        _ => true,
    });
    let scores = round.scores();
    assert_eq!(scores[..2], [10_000, 10_000]);
    // 8 + 2 * 8 of 40 weighted beats and one of two lines; 32 of 64 beats and
    // two of three lines.
    assert_eq!(scores[2], 9_000 * 24 / 40 + 500);
    assert_eq!(scores[3], 4_500 + 667);
    let hits = round.engine.note_hits();
    assert_eq!(hits[2], [Some(true), Some(true), Some(false)]);
    assert_eq!(hits[3], [Some(true), Some(true), Some(true), Some(false)]);
    // The time bar does not mix the lines of the two parts.
    assert_eq!(round.show.line_result(0, 1), Some(0.5));
    assert_eq!(round.show.line_result(1, 1), Some(1.0));
    assert_eq!(round.show.line_result(1, 2), Some(0.5));
    assert_eq!(round.show.line_result(0, 2), None);
}

#[test]
fn everybody_is_shown_on_the_notes_of_their_own_voice() {
    // Per singer the note that is hit, the line of the meter and the sparks.
    let at = |ms: f64| {
        let mut round = duet(&[One, Two]);
        round.sing_until(ms, |_, _| true);
        let sparks = |player| {
            let mut sparks = round.show.sparks.sparks().iter();
            sparks.any(|spark| spark.player == player)
        };
        [0, 1].map(|player| {
            let singer = &round.show.singers[player];
            (singer.voice.note, singer.meter.line, sparks(player))
        })
    };
    // Together, with a golden note in part 1 only.
    let together = [(Some(1), Some(0), true), (Some(0), Some(0), false)];
    assert_eq!(at(21_000.0), together);
    // Then each part alone. The partner has no note there.
    let second = at(31_000.0);
    assert_eq!(second.map(|(note, ..)| note), [None, Some(2)]);
    assert_eq!(second.map(|(_, line, _)| line), [Some(0), Some(1)]);
    let first = at(45_000.0);
    assert_eq!(first.map(|(note, ..)| note), [Some(2), None]);
    assert_eq!(first.map(|(_, line, _)| line), [Some(1), Some(1)]);
}

#[test]
fn everybody_on_one_part_is_a_normal_contest_and_two_parts_are_none() {
    // The second singer misses the first line.
    let late = |player: usize, ms: f64| player == 0 || ms > 25_000.0;
    for (parts, contest) in [
        (vec![Two, Two], true),
        (vec![One, One, One], true),
        (vec![One, Two], false),
        // Not even if two of three sing the same.
        (vec![Two, Two, One], false),
    ] {
        let mut round = duet(&parts);
        round.sing(late);
        // Give the crown the time to settle.
        let policy = MotionPolicy::default();
        let (engine, show) = (&mut round.engine, &mut round.show);
        show.advance(100.0, 70_000.0, engine, &round.voices, &[], policy);
        assert_eq!(round.engine.one_voice(), contest);
        let crown = round.show.crown.map(|crown| crown.player);
        assert_eq!(crown, contest.then_some(0), "{parts:?}");
        let rows = round.rows();
        assert_eq!(rsing_ui::is_contest(&rows), contest);
        let winners = rsing_ui::result_winners(&rows);
        assert_eq!(winners.contains(&true), contest, "{parts:?}");
        assert_eq!(Review::new(&rows).race.is_some(), contest);
    }
}

#[test]
fn the_results_show_the_course_of_the_own_voice() {
    let mut round = duet(&[One, Two]);
    round.sing(|_, _| true);
    let strips = Review::new(&round.rows()).strips;
    assert_eq!(
        strips.iter().map(|s| s.blocks.len()).collect::<Vec<_>>(),
        [2, 3]
    );
    let best = |player: usize| strips[player].best.as_ref().unwrap().1.clone();
    assert_eq!((best(0), best(1)), ("one two".into(), "tres".into()));
}

#[test]
fn a_part_without_scored_notes_waits_for_nobody() {
    let song = parse_song("#BPM:240\nP1\n: 0 16 0 a\n- 16\nP2\nF 0 4 0 b\n- 4\nE\n");
    let mut round = Round::new(song, &[One, Two]);
    round.sing(|_, _| true);
    assert_eq!(round.scores(), [10_000, 0]);
    assert!(round.engine.all_decided());
    assert!(Review::new(&round.rows()).strips[1].blocks.is_empty());
}

#[test]
fn skipping_waits_for_all_voices_that_somebody_sings() {
    let at = |parts: &[Part], ms: f64| {
        let round = duet(parts);
        round.clock.set_position_ms(ms);
        let mut engine = round.engine;
        engine.process_block(&vec![Vec::new(); parts.len()]);
        engine.skip(&round.voices, ms)
    };
    let to = |ms| Some(Skip::To(ms));
    // Before the song it makes no difference.
    for parts in [&[One, Two][..], &[One], &[Two]] {
        assert_eq!(at(parts, 0.0), to(16_000.0));
    }
    // Together they wait for the next note of either part, and never skip
    // while one of them sings.
    assert_eq!(at(&[One, Two], 22_000.0), to(26_000.0));
    assert_eq!(at(&[One, Two], 30_500.0), None);
    assert_eq!(at(&[One, Two], 32_000.0), to(40_000.0));
    assert_eq!(at(&[Two, One, Two], 46_000.0), to(56_000.0));
    assert_eq!(at(&[One, Two], 62_000.0), Some(Skip::Finish));
    // Alone, the partner's solo is a break like any other ...
    assert_eq!(at(&[One], 22_000.0), to(40_000.0));
    assert_eq!(at(&[One, One], 30_500.0), to(40_000.0));
    assert_eq!(at(&[Two], 32_000.0), to(56_000.0));
    // ... and after their own last note the results are there.
    assert_eq!(at(&[One], 46_000.0), Some(Skip::Finish));
    assert_eq!(at(&[Two], 46_000.0), to(56_000.0));
}

#[test]
fn the_range_of_a_song_belongs_to_both_parts() {
    let song = |tags: &str| parse_song(&DUET.replace("#GAP:20000", tags));
    let end = |tags: &str| playback_range(&song(tags), 200.0).1;
    // Part 1 ends at 45 s, part 2 at 61 s. An end between them is wrong.
    assert_eq!(end("#GAP:20000\n#END:50000"), None);
    assert_eq!(end("#GAP:20000\n#END:61000"), Some(61_500.0));
    assert_eq!(end("#GAP:20000\n#END:70000"), Some(70_000.0));
    // It does not matter which part begins.
    let late = "P1\n: 160 8 0 a\n- 168\nP2\n: 0 8 0 b\n- 8\nE\n";
    let song = parse_song(&format!("#BPM:240\n#GAP:20000\n#START:25\n{late}"));
    assert_eq!(playback_range(&song, 200.0).0, 17_000.0);
    assert_eq!(rsing_ui::gameplay::last_note_ms(&song), 30_500.0);
    // Nor who sings.
    for parts in [[One], [Two]] {
        assert_eq!(duet(&parts).engine.song_end_ms, 61_000.0);
    }
}

#[test]
fn the_parts_mean_nothing_in_a_solo_song() {
    let chart = "#BPM:240\n#GAP:500\n: 0 8 0 a\n* 8 8 4 b\n- 16\n: 40 16 7 c\nE\n";
    let half = |player: usize, ms: f64| player == 0 || ms < 2_000.0;
    let mut round = Round::new(parse_song(chart), &[Two, One]);
    round.sing(half);
    assert_eq!(round.engine.voice_of(), [0, 0]);
    assert_eq!([0, 1].map(|p| round.engine.part(p)), [None, None]);
    assert!(round.engine.one_voice());

    let mut plain = Round::new(parse_song(chart), &[One, One]);
    plain.engine = GameplayEngine::new(
        &plain.song,
        2,
        44_100,
        2_048,
        plain.clock.clone(),
        Difficulty::Hard,
    );
    plain.sing(half);
    let all = |round: &Round| format!("{:?}", round.engine.results(&round.voices));
    assert_eq!(all(&round), all(&plain));
    assert_eq!(round.engine.note_hits(), plain.engine.note_hits());
}

/// Both parts of every real duet, sung perfectly in one round. Prints counts
/// only.
#[test]
#[ignore = "needs RSING_TEST_SONGS=<library>"]
fn real_parts_reach_ten_thousand_points() {
    fn charts(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                charts(&path, found);
            } else if path.extension().is_some_and(|e| e == "txt") {
                found.push(path);
            }
        }
    }
    let root = std::env::var_os("RSING_TEST_SONGS").expect("RSING_TEST_SONGS");
    let mut paths = Vec::new();
    charts(root.as_ref(), &mut paths);
    let (mut parts, mut perfect, mut cut) = (0, 0, 0);
    for song in paths.iter().filter_map(|p| rsing_format::read_song(p).ok()) {
        if !song.is_duet() || !rsing_format::validate(&song).is_empty() {
            continue;
        }
        let end = playback_range(&song, 200.0).1.unwrap_or(f64::INFINITY);
        let mut round = Round::new(song, &[One, Two]);
        cut += usize::from(end < round.engine.song_end_ms + 200.0);
        round.sing(|_, _| true);
        parts += 2;
        perfect += round.scores().iter().filter(|s| **s == 10_000).count();
    }
    println!("{perfect} of {parts} parts reach 10,000; {cut} songs end too early");
    assert!(parts > 0);
    assert_eq!((perfect, cut), (parts, 0));
}
