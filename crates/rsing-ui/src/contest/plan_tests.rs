use super::*;
use std::collections::HashSet;

const KINDS: [ContestKind; 2] = [ContestKind::Single, ContestKind::League];

/// Every number of sides and singers that the Challenge allows.
fn lineups() -> Vec<Lineup> {
    let mut lineups = Vec::new();
    for kind in KINDS {
        let sides = match kind.limits().teams {
            Some(teams) => teams,
            None => kind.limits().people,
        };
        for sides in sides {
            for at_once in kind.limits().singers.filter(|&k| k <= sides) {
                lineups.push(Lineup {
                    kind,
                    members: vec![1; sides],
                    at_once,
                });
            }
        }
    }
    lineups
}

fn spread(counts: &[usize]) -> usize {
    counts.iter().max().unwrap() - counts.iter().min().unwrap()
}

fn songs(plan: &[Vec<usize>], sides: usize) -> Vec<usize> {
    let of = |side| plan.iter().filter(|round| round.contains(&side)).count();
    (0..sides).map(of).collect()
}

fn firsts(plan: &[Vec<usize>], sides: usize) -> Vec<usize> {
    let of = |side| plan.iter().filter(|round| round[0] == side).count();
    (0..sides).map(of).collect()
}

/// A fair plan for equal sides, from fewer attempts than the game makes.
fn quick(sides: usize, at_once: usize, count: usize, seed: u64) -> Vec<Vec<usize>> {
    let plan = Plan {
        to_come: &vec![Some(count * at_once / sides); sides],
        at_once,
        count,
        sung: &[],
        open: &[],
    };
    plan.best_of(1, &mut crate::rules::seeded(seed))
}

fn check(plan: &[Vec<usize>], sides: usize, at_once: usize, count: usize) {
    let case = format!("{sides} sides, {at_once} at once, {count} rounds");
    assert_eq!(plan.len(), count, "{case}");
    let mut played = vec![0; sides];
    for round in plan {
        assert_eq!(round.len(), at_once, "{case}");
        for &side in round {
            played[side] += 1;
        }
        assert!(
            spread(&played) <= 1,
            "{case}: after round {round:?}: {played:?}"
        );
        let different: HashSet<_> = round.iter().collect();
        assert_eq!(different.len(), at_once, "{case}: against itself");
    }
    assert!(spread(&songs(plan, sides)) <= 1, "{case}: songs");
    assert!(spread(&firsts(plan, sides)) <= 1, "{case}: first");
    let first = &plan[..sides.min(count)];
    assert!(
        spread(&firsts(first, sides)) <= 1,
        "{case}: a second choice before everybody's first {first:?}"
    );
}

#[test]
fn all_three_get_a_choice_before_the_fourth_song() {
    for kind in KINDS {
        for seed in 0..10 {
            let plan = rounds(kind, 3, 3, 4, false, seed);
            assert_eq!(firsts(&plan[..3], 3), [1, 1, 1], "{kind:?} {seed} {plan:?}");
            assert_eq!(plan[3][0], plan[0][0], "{kind:?} {seed} {plan:?}");
        }
    }
}

#[test]
fn choices_go_round_in_every_block_of_drawn_rounds() {
    for lineup in lineups() {
        let sides = lineup.members.len();
        let plan = quick(sides, lineup.at_once, sides * 3 + 1, 7);
        for round in plan.chunks(sides) {
            assert!(spread(&firsts(round, sides)) <= 1, "{lineup:?}: {round:?}");
        }
        assert!(
            plan.windows(2).all(|pair| pair[0][0] != pair[1][0]),
            "{lineup:?}: {plan:?}"
        );
    }
}

#[test]
fn a_new_plan_keeps_the_open_seats_and_remembers_who_chose() {
    let sung = [vec![2, 0, 1], vec![0, 1, 2]];
    let open = [1, 2, 0];
    let plan = Plan {
        to_come: &[Some(5); 3],
        at_once: 3,
        count: 5,
        sung: &sung,
        open: &open,
    };
    let rounds = plan.best_of(1, &mut crate::rules::seeded(10));
    assert_eq!(rounds[0], open);
    assert_eq!(
        rounds.iter().map(|r| r[0]).collect::<Vec<_>>(),
        [1, 2, 0, 1, 2]
    );
}

#[test]
fn every_offered_number_gives_everybody_the_same_number_of_songs() {
    for lineup in lineups() {
        let (sides, at_once) = (lineup.members.len(), lineup.at_once);
        let offered = lineup.songs();
        assert!(!offered.is_empty(), "{lineup:?}");
        assert!(offered.contains(&lineup.usual_songs()), "{lineup:?}");
        for each in offered {
            let count = lineup.rounds(each);
            assert!((1..=MAX_ROUNDS).contains(&count));
            assert_eq!(lineup.songs_of(count), each..=each);
            let plan = quick(sides, at_once, count, each as u64);
            check(&plan, sides, at_once, count);
            assert_eq!(songs(&plan, sides), vec![each; sides]);
        }
    }
}

#[test]
fn a_number_set_by_hand_is_shared_as_well_as_possible() {
    for lineup in lineups() {
        let (sides, at_once) = (lineup.members.len(), lineup.at_once);
        for count in [1, 2, 3, 5, 8, 13, 31, 50, 99] {
            let plan = quick(sides, at_once, count, count as u64);
            check(&plan, sides, at_once, count);
            let songs = songs(&plan, sides);
            let expected = *songs.iter().min().unwrap()..=*songs.iter().max().unwrap();
            assert_eq!(lineup.songs_of(count), expected, "{lineup:?}, {count}");
        }
    }
}

#[test]
fn the_plan_of_the_game_is_fair() {
    for (sides, at_once, each) in [
        (4, 2, 12),
        (4, 3, 6),
        (6, 3, 10),
        (7, 3, 6),
        (10, 2, 4),
        (24, 6, 4),
    ] {
        let count = sides * each / at_once;
        for seed in 0..2 {
            let kind = ContestKind::Single;
            let plan = rounds(kind, sides, at_once, count, true, seed);
            check(&plan, sides, at_once, count);
            assert_eq!(plan, rounds(kind, sides, at_once, count, true, seed));
            let met = Meetings::of(sides, &plan);
            let pairs = (0..sides).flat_map(|a| (a + 1..sides).map(move |b| (a, b)));
            let pairs: Vec<_> = pairs.map(|(a, b)| met.between(a, b)).collect();
            let case = format!("{sides}, {at_once}, seed {seed}");
            let most = if at_once == 2 { 1 } else { 3 };
            assert!(spread(&pairs) <= most, "{case}: {pairs:?}");
            let third = |rounds: &[Vec<usize>]| {
                let again = |side: &&usize| rounds.iter().all(|round| round.contains(side));
                rounds[0].iter().filter(again).count()
            };
            let thirds: usize = plan.windows(3).map(third).sum();
            // With more at once somebody can have to, so that the others do not wait longer.
            assert!(at_once > 2 || thirds == 0, "{case}: {thirds} times");
        }
    }
    let differ = |seed| rounds(ContestKind::Single, 10, 2, 20, false, seed);
    assert_ne!(differ(1), differ(2));
}

#[test]
fn up_to_nine_people_keep_the_plan_of_every_pair() {
    for sides in 2..=9 {
        let both = sides * (sides - 1);
        let plan = rounds(ContestKind::Single, sides, 2, both, false, 3);
        assert!(
            plan.windows(2).all(|pair| pair[0][0] != pair[1][0]),
            "{sides}: {plan:?}"
        );
        let pairs: HashSet<_> = plan.iter().collect();
        assert_eq!(pairs.len(), both, "every pair in both orders");
        assert_eq!(songs(&plan, sides), vec![2 * (sides - 1); sides]);
        assert_eq!(firsts(&plan, sides), vec![sides - 1; sides]);
        for half in plan.chunks(both / 2) {
            let pairs = half.iter().map(|round| {
                let mut pair = round.clone();
                pair.sort_unstable();
                pair
            });
            assert_eq!(pairs.collect::<HashSet<_>>().len(), both / 2);
        }
        // With any other number somebody else plans where the old one would be unfair.
        for count in 1..=MAX_ROUNDS {
            let plan = rounds_quick(sides, count);
            check(&plan, sides, 2, count);
            for complete in plan.chunks_exact(both) {
                let pairs: HashSet<_> = complete.iter().collect();
                assert_eq!(
                    pairs.len(),
                    both,
                    "{sides}, {count}: both orders in every full season"
                );
            }
            if [5, 7, 9].contains(&sides) {
                for pair in plan.windows(2) {
                    assert!(pair[0].iter().all(|side| !pair[1].contains(side)));
                }
            }
            assert!(spread(&songs(&plan, sides)) <= 1, "{sides}, {count}");
        }
    }
    // The option asks for drawn pairs, and in the League there is no old plan.
    let drawn = rounds(ContestKind::Single, 5, 2, 20, true, 3);
    assert_ne!(drawn, rounds(ContestKind::Single, 5, 2, 20, false, 3));
    assert_ne!(
        rounds(ContestKind::League, 5, 2, 20, false, 3),
        rounds(ContestKind::Single, 5, 2, 20, false, 3)
    );
}

/// The old plan where it is fair, or else a quick new one.
fn rounds_quick(sides: usize, count: usize) -> Vec<Vec<usize>> {
    let old = circle(sides, count, 3);
    old.unwrap_or_else(|| quick(sides, 2, count, 3))
}

#[test]
fn the_setup_begins_with_a_usual_evening() {
    let single = |people: usize, at_once| Lineup {
        kind: ContestKind::Single,
        members: vec![1; people],
        at_once,
    };
    for (people, at_once, songs, rounds) in [
        (2, 2, 2, 2),
        (5, 2, 8, 20),
        (9, 2, 16, 72),
        (10, 2, 4, 20),
        (4, 3, 3, 4),
        (7, 5, 5, 7),
        (24, 6, 4, 16),
        (23, 6, 6, 23),
    ] {
        let lineup = single(people, at_once);
        let case = format!("{people}, {at_once}");
        assert_eq!(lineup.usual_songs(), songs, "{case}");
        assert_eq!(lineup.rounds(songs), rounds, "{case}");
    }
    let league = |members: &[usize], at_once| Lineup {
        kind: ContestKind::League,
        members: members.to_vec(),
        at_once,
    };
    // Twelve people in three teams: 16 songs for each team are four for everybody.
    let lineup = league(&[4, 4, 4], 2);
    assert_eq!(lineup.usual_songs(), 16);
    assert_eq!(lineup.songs_each(lineup.rounds(16)), 4..=4);
    // Nobody is left without a song, and a small team sings more often for each member.
    let uneven = league(&[5, 2], 2);
    assert_eq!(uneven.songs().first(), Some(&5));
    assert_eq!(uneven.usual_songs(), 14);
    assert_eq!(uneven.songs_each(14), 2..=7);
    let uneven = league(&[4, 5], 2);
    assert_eq!(uneven.songs_each(11), 2..=3);
}

#[test]
fn a_league_of_any_size_has_numbers_to_choose_from() {
    for teams in 2..=8_usize {
        for largest in 1..=24 - (teams - 1) {
            for at_once in 2..=teams.min(6) {
                let mut members = vec![1; teams];
                members[0] = largest;
                let lineup = Lineup {
                    kind: ContestKind::League,
                    members,
                    at_once,
                };
                let songs = lineup.songs();
                assert!(songs.iter().all(|&songs| songs >= largest));
                assert!(songs.contains(&lineup.usual_songs()), "{lineup:?}");
            }
        }
    }
}

#[test]
fn microphones_limit_the_singers_but_never_below_two() {
    let of = |sides, found| SingerLimit::of(ContestKind::Single, sides, found);
    let limit = |most, missing| SingerLimit { most, missing };
    assert_eq!(of(9, None), limit(6, 0), "they are still looked for");
    assert_eq!(of(9, Some(6)), limit(6, 0));
    assert_eq!(of(9, Some(4)), limit(4, 1));
    assert_eq!(of(4, Some(4)), limit(4, 0), "nobody else is there");
    for (found, missing) in [(2, 1), (1, 2), (0, 3)] {
        assert_eq!(of(9, Some(found)), limit(2, missing));
        assert_eq!(of(2, Some(found)), limit(2, 0));
    }
}

/// People leave and join: other numbers for everybody, and rounds that were sung.
#[test]
fn rounds_to_come_are_planned_for_uneven_numbers() {
    let mut rng = crate::rules::seeded(5);
    for case in 0..300 {
        let sides = 2 + rng.below(12);
        let at_once = 2 + rng.below(sides.min(6) - 1);
        let mut to_come: Vec<_> = (0..sides).map(|_| Some(rng.below(9))).collect();
        // Somebody has left, as long as enough stay.
        if sides > at_once {
            to_come[rng.below(sides)] = None;
        }
        let sung = quick(sides, at_once, rng.below(12), case);
        let there = |side: &usize| to_come[*side].is_some();
        let last = sung.last().cloned().unwrap_or_default();
        let open: Vec<_> = last.into_iter().filter(there).collect();
        let count = Plan::rounds(&to_come, at_once, &open);
        let plan = Plan {
            to_come: &to_come,
            at_once,
            count,
            sung: &sung,
            open: &open,
        };
        let planned = plan.best_of(3, &mut rng);
        assert_eq!(planned.len(), count, "{case}");
        let songs = songs(&planned, sides);
        for (side, to_come) in to_come.iter().enumerate() {
            match to_come {
                None => assert_eq!(songs[side], 0, "{case}: {side} has left"),
                Some(wanted) => assert!(songs[side] >= *wanted, "{case}: {side}"),
            }
        }
        if let (Some(first), false) = (planned.first(), open.is_empty()) {
            assert_eq!(first[..open.len()], open, "{case}: the open round");
        }
        for round in &planned {
            assert_eq!(round.iter().collect::<HashSet<_>>().len(), at_once);
        }
    }
}

#[test]
fn medleys_do_not_use_up_a_turn_to_choose_a_song() {
    use crate::challenge::Challenge;
    use crate::contest::core::tests::{dealt, people};
    use crate::contest::{Options, Start};
    use crate::rules::{Mode, Verdict};
    let check = |game: &Challenge| {
        let turns = game
            .rounds
            .iter()
            .filter(|round| round.mode.medley().is_none());
        let turns: Vec<_> = turns.map(|round| round.seats[0].side).collect();
        assert_eq!(turns.len(), 8);
        for pass in turns.chunks_exact(4) {
            assert_eq!(pass.iter().collect::<HashSet<_>>().len(), 4, "{turns:?}");
        }
    };
    for kind in KINDS {
        for seed in 0..4 {
            let teams = kind.limits().teams.map_or(Vec::new(), |_| dealt(4, 4));
            let mut game = Challenge::start(Start {
                kind,
                people: people(4),
                teams,
                at_once: 4,
                rounds: 16,
                options: Options {
                    modes: vec![Mode::Blind, Mode::MedleySurprise],
                    ..Default::default()
                },
                medley_songs: 50,
                seed,
            })
            .unwrap();
            check(&game);
            for number in 0..3 {
                assert!(game.draw_song(&crate::contest::tests::POOL, 0.0));
                let mode = game.current().unwrap().mode;
                game.record(number, Verdict::of_scores(mode, &[9, 8, 7, 6]))
                    .unwrap();
            }
            let open = game.current().unwrap().sides();
            game.set_at_once(5);
            assert_eq!(game.current().unwrap().sides(), open);
            check(&game);
        }
    }
}
