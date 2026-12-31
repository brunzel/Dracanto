//! Brackets for all numbers of people, with every rule on and off. People who come and go, and
//! files, are tested by whole evenings as well.

use std::collections::HashSet;

use rsing_library::playlists::SongFinder;
use rsing_library::saved_contests::{SavedContest, SavedPlan};
use rsing_library::stats::Person;
use rsing_library::{ContestKind, SongIndexEntry};

use super::*;
use crate::contest::core::tests::people;
use crate::contest::people::Refusal;
use crate::contest::{Game, Options};

use crate::contest::tests::POOL;

const NOTHING: BracketRules = BracketRules {
    third_place: false,
    best_of_three: false,
    consolation: false,
};

fn started(count: usize, options: Options, seed: u64) -> Option<Bracket> {
    Bracket::start(Start {
        kind: ContestKind::Tournament,
        people: people(count),
        teams: Vec::new(),
        at_once: 2,
        rounds: 0,
        options,
        medley_songs: 0,
        seed,
    })
}

fn bracket(count: usize, rules: BracketRules, seed: u64) -> Bracket {
    let options = Options {
        bracket: rules,
        jokers: 3,
        ..Options::default()
    };
    started(count, options, seed).unwrap()
}

/// Every selection of the three rules.
fn every_rule() -> impl Iterator<Item = BracketRules> {
    (0..8).map(|bits| BracketRules {
        third_place: bits & 1 > 0,
        best_of_three: bits & 2 > 0,
        consolation: bits & 4 > 0,
    })
}

/// Sing the open duel with these points, the upper one first.
fn sing(bracket: &mut Bracket, scores: [i64; 2]) {
    if !bracket.ready() {
        assert!(bracket.core.draw(&POOL, 0.4, None));
    }
    let (number, mode) = (bracket.completed, bracket.current().unwrap().mode);
    let verdict = Verdict::of_scores(mode, &scores);
    assert_eq!(bracket.record(number, verdict), Ok(number));
}

/// The two of the open duel.
fn open(bracket: &Bracket) -> [usize; 2] {
    let sides = bracket.current().unwrap().sides();
    sides.try_into().unwrap()
}

/// Sing until this stage comes. The better one wins, and whoever stands first is better.
fn sing_until(bracket: &mut Bracket, stage: Block) {
    while block(&bracket.duels[bracket.open_duel().unwrap()]) != stage {
        sing(bracket, better(open(bracket)));
    }
}

fn better([a, b]: [usize; 2]) -> [i64; 2] {
    [a, b].map(|side| 9_000 - 100 * side as i64)
}

/// The stages in the order in which they are sung, each of them once.
fn stages_sung(bracket: &Bracket) -> Vec<Block> {
    let rounds = bracket.rounds[..bracket.completed].iter();
    let mut stages: Vec<_> = rounds
        .map(|round| block(&bracket.duels[duel_of(round).unwrap()]))
        .collect();
    stages.dedup();
    stages
}

/// What always holds, whoever sings, pauses and leaves.
fn check(bracket: &Bracket) {
    let duels = &bracket.duels;
    // The order is always that of the rules, and nobody comes to a duel before it is due.
    for (at, duel) in duels.iter().enumerate() {
        let [a, b] = duel.sides;
        assert!(a.is_none() || a != b, "nobody sings against themselves");
        assert!(duel.winner.is_none() || duel.sides.contains(&duel.winner));
        // Both have left: that can only be the two who have lost their semifinals.
        assert!(!duel.deserted || (duel.stage == Stage::ThirdPlace && duel.winner.is_none()));
        if !duel.open() {
            assert!([0, 1]
                .iter()
                .all(|&seat| bracket.arrival(at, seat).is_some()));
        }
        // A place is in one duel of a stage at most.
        let others = duels.iter().enumerate().filter(|(o, _)| *o != at);
        let same = others.filter(|(_, other)| block(other) == block(duel));
        for side in duel.sides.into_iter().flatten() {
            assert!(same
                .clone()
                .all(|(_, other)| !other.sides.contains(&Some(side))));
        }
    }
    let rounds = bracket.rounds.iter().skip(bracket.completed);
    let planned: Vec<_> = rounds.map(|round| duel_of(round).unwrap()).collect();
    if bracket.finished() {
        assert!(planned.is_empty() && !duels.iter().any(Duel::open));
        assert!(bracket.winner().is_some());
        return;
    }
    // The open duels of the first stage that is not over, and no others.
    let next = duels.iter().position(Duel::open).unwrap();
    let mut due: Vec<_> = (0..duels.len())
        .filter(|&at| duels[at].open() && block(&duels[at]) == block(&duels[next]))
        .collect();
    let mut sorted = planned.clone();
    sorted.sort_unstable();
    due.sort_unstable();
    assert_eq!(sorted, due);
    for round in &bracket.rounds[bracket.completed..] {
        let duel = &duels[duel_of(round).unwrap()];
        assert_eq!(
            round.sides().into_iter().map(Some).collect::<Vec<_>>(),
            duel.sides
        );
        assert!(round.sides().into_iter().all(|side| bracket.active(side)));
    }
}

#[test]
fn every_stage_comes_when_the_rules_say() {
    use Stage::*;
    let main = |stage| (stage, false);
    let beside = |stage| (stage, true);
    for (places, third, consolation, expected) in [
        (4, false, 0, vec![main(Semifinal), main(Final)]),
        (
            4,
            true,
            0,
            vec![main(Semifinal), main(ThirdPlace), main(Final)],
        ),
        (
            8,
            true,
            2,
            vec![
                main(Quarterfinal),
                beside(Final),
                main(Semifinal),
                main(ThirdPlace),
                main(Final),
            ],
        ),
        (
            8,
            true,
            4,
            vec![
                main(Quarterfinal),
                beside(Semifinal),
                main(Semifinal),
                beside(Final),
                main(ThirdPlace),
                main(Final),
            ],
        ),
        (
            16,
            true,
            8,
            vec![
                main(RoundOf16),
                main(Quarterfinal),
                beside(Quarterfinal),
                main(Semifinal),
                beside(Semifinal),
                main(ThirdPlace),
                beside(Final),
                main(Final),
            ],
        ),
        (
            16,
            false,
            8,
            vec![
                main(RoundOf16),
                main(Quarterfinal),
                beside(Quarterfinal),
                main(Semifinal),
                beside(Semifinal),
                beside(Final),
                main(Final),
            ],
        ),
    ] {
        let mut course = course(places, third, consolation);
        let duels = places - 1 + usize::from(third) + consolation.saturating_sub(1);
        assert_eq!(course.len(), duels);
        course.dedup();
        assert_eq!(course, expected, "{places}, {third}, {consolation}");
    }
}

#[test]
fn two_byes_never_meet_and_are_spread_over_the_bracket() {
    let mut rng = crate::rules::seeded(3);
    for count in 2..=16 {
        for _ in 0..20 {
            let slots = draw((0..count).collect(), &mut rng);
            assert_eq!(slots.len(), count.next_power_of_two());
            let mut people: Vec<_> = slots.iter().copied().flatten().collect();
            people.sort_unstable();
            assert_eq!(people, (0..count).collect::<Vec<_>>());
            // Every part of the bracket has the same number of people, or one more.
            let mut size = 2;
            while size <= slots.len() {
                let parts = slots.chunks(size).map(|part| part.iter().flatten().count());
                let (most, least) = (parts.clone().max().unwrap(), parts.min().unwrap());
                assert!(least > 0 && most - least <= 1, "{count}: {slots:?}");
                size *= 2;
            }
        }
    }
    let first: HashSet<_> = (0..40)
        .map(|seed| bracket(5, NOTHING, seed).slots[0])
        .collect();
    assert_eq!(first.len(), 5, "chance decides who stands where");
}

/// Everybody stays until the end: then it is known exactly who sings in which duel.
#[test]
fn every_bracket_has_one_winner_and_everybody_sings() {
    let mut rng = crate::rules::seeded(9);
    for people in 3..=16 {
        for rules in every_rule() {
            for seed in 0..12 {
                let mut game = bracket(people, rules, seed);
                let case = format!("{people} people, {rules:?}, seed {seed}");
                let mut drawn_after = None;
                check(&game);
                while !game.finished() {
                    let upcoming = game.next_duel();
                    // Some duels have no winner.
                    let scores = [0, 1].map(|_| 5_000 + rng.below(6) as i64);
                    sing(&mut game, scores);
                    check(&game);
                    if scores[0] != scores[1] && upcoming.is_some() && !game.finished() {
                        let last = duel_of(&game.rounds[game.completed - 1]);
                        let again = game.open_duel() == last;
                        assert!(again || game.open_duel() == upcoming, "{case}");
                    }
                    if !game.consolation_slots.is_empty() && drawn_after.is_none() {
                        let last = duel_of(&game.rounds[game.completed - 1]).unwrap();
                        drawn_after = Some(game.duels[last].stage);
                    }
                }
                let duels = &game.duels;
                let lost = |stage, consolation| -> Vec<usize> {
                    let duels = duels.iter().filter(|d| block(d) == (stage, consolation));
                    duels.filter_map(loser).collect()
                };
                let first_lost: Vec<_> = (0..people)
                    .filter(|&side| {
                        let mut own = duels.iter().filter(|d| d.sides.contains(&Some(side)));
                        // The first one with two singers.
                        let first = own.find(|d| loser(d).is_some()).unwrap();
                        let early = matches!(first.stage, Stage::RoundOf16 | Stage::Quarterfinal);
                        early && first.winner != Some(side)
                    })
                    .collect();

                // Exactly one winner, who has never lost a duel, and ranks without holes.
                let ranks = game.ranks();
                let winner = game.winner().unwrap();
                assert_eq!(ranks.iter().filter(|rank| **rank == 1).count(), 1, "{case}");
                assert_eq!(ranks[winner], 1);
                assert!(duels.iter().filter_map(loser).all(|side| side != winner));
                for rank in &ranks {
                    let before = ranks.iter().filter(|other| *other < rank).count();
                    assert_eq!(before + 1, *rank, "{case}");
                }
                assert_eq!(ranks.iter().filter(|rank| **rank == 2).count(), 1);
                assert_eq!(ranks[lost(Stage::Final, false)[0]], 2);

                // With the match for third place nobody shares the third rank.
                let third = rules.third_place && people >= 4;
                assert_eq!(!lost(Stage::ThirdPlace, false).is_empty(), third, "{case}");
                let on_three = ranks.iter().filter(|rank| **rank == 3).count();
                assert_eq!(on_three, if third || people == 3 { 1 } else { 2 }, "{case}");
                if third {
                    let mut both = lost(Stage::Semifinal, false);
                    both.sort_unstable();
                    let duel = duels.iter().find(|d| d.stage == Stage::ThirdPlace).unwrap();
                    let mut sides: Vec<_> = duel.sides.into_iter().flatten().collect();
                    sides.sort_unstable();
                    assert_eq!(sides, both);
                }

                // The consolation round is for all who have lost at once, and for nobody else.
                let mut drawn: Vec<_> = game.consolation_slots.iter().flatten().copied().collect();
                drawn.sort_unstable();
                let consolation = rules.consolation && people >= 6;
                let expected = if consolation { first_lost } else { Vec::new() };
                assert_eq!(drawn, expected, "{case}");
                assert_eq!(game.consolation_winner().is_some(), consolation);
                assert!((2..=8).contains(&drawn.len()) || !consolation);
                if consolation {
                    let whole = people == 16;
                    let stage = if whole {
                        Stage::RoundOf16
                    } else {
                        Stage::Quarterfinal
                    };
                    assert_eq!(drawn_after, Some(stage), "{case}");
                    let mut losers: Vec<_> = duels
                        .iter()
                        .filter(|duel| duel.consolation)
                        .filter_map(loser)
                        .collect();
                    losers.extend(game.consolation_winner());
                    losers.sort_unstable();
                    assert_eq!(losers, drawn, "all of them but one lose there once");
                }

                // Every duel is sung until somebody has won it, and in its order.
                for (at, duel) in duels.iter().enumerate() {
                    let rounds = game.rounds.iter().filter(|r| duel_of(r) == Some(at));
                    let won = rounds
                        .clone()
                        .filter(|r| only_winner(&r.outcomes).is_some());
                    let known = duel.sides.iter().flatten().count() == 2;
                    let songs = duel.wins[0] + duel.wins[1];
                    assert_eq!((won.count(), known), (songs, songs > 0), "{case}");
                    let needed = game.songs_to_win(at);
                    if known {
                        assert_eq!(*duel.wins.iter().max().unwrap(), needed);
                        assert!(*duel.wins.iter().min().unwrap() < needed);
                    }
                }
                let order: Vec<_> = game.rounds.iter().map(|r| duel_of(r).unwrap()).collect();
                assert!(order.is_sorted(), "{case}");
                assert_eq!(rules.best_of_three, game.songs_to_win(duels.len() - 1) == 2);
                assert!(game.people.iter().all(|member| member.sung > 0));
                assert!(game.standings().iter().all(|row| row.played > 0));
            }
        }
    }
}

/// The songs of the largest bracket, one by one.
#[test]
fn sixteen_people_sing_in_the_order_of_the_rules() {
    use Stage::*;
    let rules = BracketRules {
        third_place: true,
        best_of_three: true,
        consolation: true,
    };
    let mut game = bracket(16, rules, 1);
    while !game.finished() {
        let scores = better(open(&game));
        sing(&mut game, scores);
    }
    let stages = [
        (RoundOf16, false),
        (Quarterfinal, false),
        (Quarterfinal, true),
        (Semifinal, false),
        (Semifinal, true),
        (ThirdPlace, false),
        (Final, true),
        (Final, false),
    ];
    assert_eq!(stages_sung(&game), stages);
    assert_eq!(game.completed, 15 + 1 + 7 + 1);
    // The best one always wins here.
    assert_eq!(game.winner(), Some(0));
    assert_eq!(game.ranks()[0], 1);
}

#[test]
fn a_duel_without_a_winner_is_sung_again_as_a_normal_duel() {
    let options = Options {
        modes: vec![Mode::AtLeast7500],
        jokers: 3,
        ..Options::default()
    };
    let mut game = started(4, options, 1).unwrap();
    assert_eq!(game.current().unwrap().mode, Mode::AtLeast7500);
    let both = open(&game);
    let mut songs = HashSet::new();
    assert!(game.core.draw(&POOL, 0.4, None));
    assert!(game.core.draw(&POOL, 0.4, Some(both[0])), "for a joker");
    for (scores, mode) in [
        ([7_000, 6_000], Mode::AtLeast7500),
        ([4_000, 4_000], Mode::Duel),
        ([4_000, 4_000], Mode::Duel),
        // A single point is enough here.
        ([4_000, 4_001], Mode::Duel),
    ] {
        assert_eq!((open(&game), game.current().unwrap().mode), (both, mode));
        sing(&mut game, scores);
        let song = game.rounds[game.completed - 1].song();
        assert!(songs.insert(song), "always another song, for nothing");
        let jokers = both.map(|side| game.sides[side].jokers);
        assert_eq!(jokers, [2, 3]);
    }
    assert_eq!(game.duels[0].winner, Some(both[1]));
    assert_ne!(open(&game), both);
    assert_eq!(game.current().unwrap().mode, Mode::AtLeast7500);
}

#[test]
fn the_final_can_need_two_songs() {
    let rules = BracketRules {
        best_of_three: true,
        ..NOTHING
    };
    let mut game = bracket(4, rules, 1);
    sing_until(&mut game, (Stage::Final, false));
    let both = open(&game);
    for scores in [[9, 8], [7, 7], [6, 9]] {
        sing(&mut game, scores);
        assert_eq!((open(&game), game.winner()), (both, None));
    }
    assert_eq!(game.duels.last().unwrap().wins, [1, 1]);
    sing(&mut game, [1, 2]);
    assert_eq!((game.finished(), game.winner()), (true, Some(both[1])));

    // Whoever leaves in the middle loses at once.
    let mut game = bracket(4, rules, 1);
    sing_until(&mut game, (Stage::Final, false));
    let both = open(&game);
    sing(&mut game, [9, 8]);
    let mut game = Game::from(game);
    game.leave(both[0]).unwrap();
    assert!(game.finished());
    assert_eq!(game.ranks()[both[1]], 1);
}

#[test]
fn with_three_people_whoever_loses_the_semifinal_is_third() {
    let mut game = bracket(3, BracketRules::default(), 1);
    assert!(!game.options.bracket.third_place);
    assert_eq!(game.slots().iter().flatten().count(), 3);
    let loser = open(&game)[1];
    sing(&mut game, [9, 8]);
    sing(&mut game, [9, 8]);
    assert!(game.finished());
    assert_eq!(game.ranks()[loser], 3);
}

#[test]
fn below_six_people_there_is_no_consolation_round() {
    let all = BracketRules {
        third_place: true,
        best_of_three: true,
        consolation: true,
    };
    for (count, possible) in [(5, false), (6, true)] {
        let game = bracket(count, all, 1);
        assert_eq!(game.options.bracket.consolation, possible);
    }
}

#[test]
fn whoever_leaves_loses_every_duel_to_come_without_a_song() {
    // The opponent is known, and goes on at once.
    let mut game = Game::from(bracket(8, NOTHING, 1));
    let of = |game: &Game| match game {
        Game::Tournament(bracket) => (bracket.duels.clone(), bracket.open_duel()),
        _ => panic!("a tournament"),
    };
    let [a, b] = of(&game).0[0].sides.map(Option::unwrap);
    game.leave(a).unwrap();
    let (duels, next) = of(&game);
    assert_eq!(
        (duels[0].winner, duels[0].wins, next),
        (Some(b), [0, 0], Some(1))
    );

    // The other half of the next duel is not known yet: whoever comes there goes on later.
    game.leave(b).unwrap();
    assert!(of(&game).0[4].open());
    let Game::Tournament(bracket) = &mut game else {
        panic!("a tournament");
    };
    let upper = open(bracket)[0];
    sing(bracket, [9, 8]);
    let (duels, _) = of(&game);
    assert_eq!((duels[4].winner, duels[4].wins), (Some(upper), [0, 0]));
    assert_eq!(duels[6].sides[0], Some(upper), "already in the final");
}

/// Nobody is left of a duel. Whoever comes from the other half goes on without a song.
#[test]
fn a_duel_that_both_have_left_is_like_a_bye() {
    let mut game = Game::from(bracket(4, BracketRules::default(), 1));
    let duels = |game: &Game| match game {
        Game::Tournament(bracket) => bracket.duels.clone(),
        _ => panic!("a tournament"),
    };
    let [a, b] = duels(&game)[0].sides.map(Option::unwrap);
    game.leave(a).unwrap();
    game.leave(b).unwrap();
    assert_eq!(
        duels(&game)[0].winner,
        Some(b),
        "the last one who was there"
    );
    let Game::Tournament(bracket) = &mut game else {
        panic!("a tournament");
    };
    let [c, d] = open(bracket);
    sing(bracket, [9, 8]);
    assert!(bracket.finished());
    assert_eq!((bracket.winner(), bracket.completed), (Some(c), 1));
    let ranks = [c, b, d, a].map(|side| bracket.ranks()[side]);
    assert_eq!(ranks, [1, 2, 3, 4]);
}

#[test]
fn a_match_for_third_place_can_be_deserted() {
    let mut game = bracket(4, BracketRules::default(), 1);
    let [first, _] = open(&game);
    sing(&mut game, [9, 8]);
    let [c, d] = open(&game);
    let mut game = Game::from(game);
    let lost = (0..4).find(|side| ![first, c, d].contains(side)).unwrap();
    game.leave(lost).unwrap();
    game.leave(c).unwrap();
    let Game::Tournament(bracket) = &mut game else {
        panic!("a tournament");
    };
    assert!(bracket.duels[2].deserted);
    assert_eq!(open(bracket), [first, d], "the final comes at once");
    sing(bracket, [9, 8]);
    let ranks = [first, d, lost, c].map(|side| bracket.ranks()[side]);
    assert_eq!(ranks, [1, 2, 3, 3]);
}

#[test]
fn another_duel_of_the_same_stage_comes_before_one_that_waits() {
    let mut game = Game::from(bracket(8, BracketRules::default(), 1));
    let bracket = |game: &Game| match game {
        Game::Tournament(bracket) => (bracket.open_duel(), bracket.waits_for()),
        _ => panic!("a tournament"),
    };
    let sing_open = |game: &mut Game| {
        let Game::Tournament(bracket) = game else {
            panic!("a tournament");
        };
        sing(bracket, [9, 8]);
    };
    // A song is drawn, and then somebody has to go for a while.
    assert!(!game.draw(&POOL, 0.4, None));
    let song = game.core().current().unwrap().song();
    let away = game.singers()[1];
    game.pause(away).unwrap();
    assert_eq!(bracket(&game), (Some(1), vec![]));
    for next in [2, 3] {
        sing_open(&mut game);
        assert_eq!(bracket(&game), (Some(next), vec![]));
        assert!(game.core().rounds.iter().any(|round| round.song() == song));
    }
    sing_open(&mut game);
    // Nothing is left of this stage, and the semifinals have to wait with everybody.
    assert_eq!(bracket(&game), (Some(0), vec![away]));
    assert_eq!(game.call(&[]), None);
    game.come_back(away).unwrap();
    assert_eq!(game.call(&[]).unwrap().songs, [song.unwrap()]);
}

#[test]
fn nobody_joins_a_bracket_and_whoever_has_left_stays_away() {
    let mut game = Game::from(bracket(5, BracketRules::default(), 1));
    let new = Person::guest("New".into());
    assert_eq!(game.join(new.clone(), None), Err(Refusal::Drawn));
    game.leave(2).unwrap();
    assert_eq!(game.come_back(2), Err(Refusal::Drawn));
    let old = game.core().people[2].person().clone();
    assert_eq!(game.join(old, None), Err(Refusal::Drawn));
    assert_eq!(game.replace(2, new.clone()), Err(Refusal::Gone));
    // Somebody new can still take over a place, and two can swap.
    game.replace(3, new).unwrap();
    assert_eq!(game.core().name(3), "New");
    game.replace(4, Person::guest("New".into())).unwrap();
    assert_eq!([3, 4].map(|place| game.core().name(place)), ["P4", "New"]);
}

/// Whoever comes to the quarterfinals without a song and loses there has lost the first duel.
#[test]
fn the_consolation_round_waits_for_everybody_who_can_still_join_it() {
    let rules = BracketRules {
        consolation: true,
        ..NOTHING
    };
    let mut game = Game::from(bracket(16, rules, 1));
    let bracket = |game: &mut Game, act: &dyn Fn(&mut Bracket)| match game {
        Game::Tournament(bracket) => act(bracket),
        _ => panic!("a tournament"),
    };
    let [gone, lucky] = game.singers()[..] else {
        panic!("two singers");
    };
    game.leave(gone).unwrap();
    bracket(&mut game, &|bracket| {
        sing_until(bracket, (Stage::Quarterfinal, false));
        assert!(bracket.consolation_slots.is_empty(), "one can still join");
        while bracket.consolation_slots.is_empty() {
            let [a, b] = open(bracket);
            let scores = [a, b].map(|side| 5_000 - 1_000 * i64::from(side == lucky) + side as i64);
            sing(bracket, scores);
        }
        let last = bracket
            .duels
            .iter()
            .rfind(|duel| duel.stage == Stage::Quarterfinal && !duel.consolation);
        assert!(last.unwrap().winner.is_some());
        assert!(bracket.consolation_slots.contains(&Some(lucky)));
        assert!(!bracket.consolation_slots.contains(&Some(gone)));
    });
}

/// Whole evenings with every rule, on which people leave, pause and take over places.
#[test]
fn chance_never_breaks_a_bracket() {
    let mut rng = crate::rules::seeded(77);
    let library: Vec<SongIndexEntry> = (0..POOL.len())
        .map(|i| {
            let mut song = crate::contest::tests::song();
            song.title = format!("Title {i}");
            song.facts.key = format!("v1:{i}");
            song
        })
        .collect();
    let finder = SongFinder::new(&library);
    let load = |game: &Game| {
        let saved = serde_json::to_string(&game.to_saved(&library, 1)).unwrap();
        let saved: SavedContest = serde_json::from_str(&saved).unwrap();
        let loaded = Game::from_saved(saved.clone(), &library, &finder, Vec::new()).unwrap();
        assert_eq!(loaded.to_saved(&library, 1), saved);
        loaded
    };
    let mut deserted = 0;
    for people in 3..=16 {
        for rules in every_rule() {
            for seed in 0..4 {
                let mut game = Game::from(bracket(people, rules, seed));
                let case = format!("{people} people, {rules:?}, seed {seed}");
                for step in 0..400 {
                    let place = rng.below(people);
                    // On some evenings a few people leave, and on others most of them.
                    let many = seed % 2 == 1 && step > people / 2;
                    match rng.below(10) {
                        0 if many || rng.below(4) == 0 => {
                            let _ = game.leave(place);
                        }
                        5..=7 if many => {
                            let _ = game.leave(place);
                        }
                        1 => {
                            let _ = game.pause(place);
                        }
                        2 | 3 => {
                            let missing = game.core().waits_for().first().copied();
                            let _ = game.come_back(missing.unwrap_or(place));
                        }
                        4 => {
                            let name = format!("P{}", rng.below(2 * people));
                            let _ = game.replace(place, Person::guest(name));
                        }
                        _ => {}
                    }
                    game = load(&game);
                    let Game::Tournament(bracket) = &mut game else {
                        panic!("a tournament");
                    };
                    check(bracket);
                    if bracket.finished() {
                        break;
                    }
                    if bracket.waits_for().is_empty() {
                        sing(bracket, [0, 1].map(|_| rng.below(9) as i64 * 1_000));
                        check(bracket);
                    }
                }
                let Game::Tournament(bracket) = &game else {
                    panic!("a tournament");
                };
                assert!(bracket.finished(), "it never ends: {case}");
                let ranks = bracket.ranks();
                assert_eq!(ranks.iter().filter(|rank| **rank == 1).count(), 1, "{case}");
                deserted += bracket.duels.iter().filter(|duel| duel.deserted).count();
                assert!(!stages_sung(bracket).is_empty() || people < 5, "{case}");
            }
        }
    }
    assert!(deserted > 0, "it never happens");
}

#[test]
fn numbers_that_no_bracket_has_are_refused() {
    let start = |people, jokers| {
        let options = Options {
            jokers,
            ..Options::default()
        };
        started(people, options, 1).is_some()
    };
    assert!(start(3, 0) && start(16, 5));
    assert!(!start(2, 3) && !start(17, 3) && !start(8, 6));
}

#[test]
fn a_file_whose_duels_do_not_fit_together_is_not_opened() {
    let rules = BracketRules {
        consolation: true,
        ..NOTHING
    };
    let mut game = bracket(6, rules, 1);
    sing(&mut game, [9, 8]);
    let saved = Game::from(game).to_saved(&[], 1);
    let opens = |change: &dyn Fn(&mut rsing_library::saved_contests::SavedBracket)| {
        let mut saved = saved.clone();
        let SavedPlan::Tournament(bracket) = &mut saved.plan else {
            panic!("a tournament");
        };
        change(bracket);
        Game::from_saved(saved, &[], &SongFinder::new(&[]), Vec::new()).is_some()
    };
    assert!(opens(&|_| {}));
    let mut broken = saved.clone();
    broken.rounds[broken.completed].seats.pop();
    assert!(Game::from_saved(broken, &[], &SongFinder::new(&[]), Vec::new()).is_none());
    assert!(!opens(&|bracket| {
        bracket.duels.pop();
    }));
    assert!(!opens(&|bracket| bracket.duels.swap(0, 5)));
    assert!(!opens(&|bracket| bracket.slots.truncate(7)));
    assert!(!opens(&|bracket| bracket.slots.clear()));
    assert!(!opens(&|bracket| bracket.slots.fill(Some(0))));
    assert!(!opens(&|bracket| bracket.third_place = true));
    assert!(!opens(
        &|bracket| bracket.consolation_slots = vec![Some(0), Some(1)]
    ));
}
