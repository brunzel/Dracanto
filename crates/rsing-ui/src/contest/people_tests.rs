//! Who takes whose place, and what goes with it.

use super::*;
use crate::contest::core::tests::{dealt, game, people, sing, KINDS};
use crate::contest::{Options, Start};
use crate::rules::Mode;

use crate::contest::tests::POOL;

/// Draw and sing the open round. The first singer wins.
fn round(game: &mut Game) {
    if !game.core().ready() {
        assert!(!game.draw(&POOL, 0.3, None));
    }
    let singers = game.core().current().unwrap().seats.len();
    let scores: Vec<_> = (0..singers).map(|i| 9_000 - 1_000 * i as i64).collect();
    sing(game, &scores).unwrap();
}

fn guest(name: &str) -> Person {
    Person::guest(name.to_string())
}

/// The places that sing in the rounds to come, one after the other.
fn sides_to_come(game: &Game) -> Vec<Vec<usize>> {
    let core = game.core();
    let rounds = core.rounds[core.completed..].iter();
    rounds.map(Round::sides).collect()
}

#[test]
fn somebody_new_takes_over_everything_but_the_past() {
    let mut game = game(ContestKind::Single, 8, Options::default(), 1);
    round(&mut game);
    round(&mut game);
    let place = game.core().rounds[1].seats[0].side;
    game.core_mut().people[place].average = Some(9_000.0);
    let (rows, to_come) = (game.core().standings(), sides_to_come(&game));
    let points = Some(rows[place].points);
    let new = guest("New");
    let question = game.core().exchange(place, &new);
    assert_eq!(question, Ok(Exchange::TakesOver { points }));
    assert_eq!(game.replace(place, new.clone()), question);
    let core = game.core();
    assert_eq!((core.standings(), sides_to_come(&game)), (rows, to_come));
    let member = &core.people[place];
    assert_eq!(
        (member.name(), member.average),
        ("New", None),
        "others are not as good"
    );
    // The round before still belongs to whoever has sung it.
    let old = format!("P{place}");
    assert_eq!(core.singer_name(1, 0), old);
    let holders = [(0, &guest(&old)), (2, &new)];
    let since = member.holders.iter().map(|h| (h.since, &h.person));
    assert!(since.eq(holders));

    // Whoever takes over and is gone again before singing has never been there.
    game.replace(place, guest("Newer")).unwrap();
    assert_eq!(game.core().people[place].holders.len(), 2);
    game.replace(place, guest(&old)).unwrap();
    assert_eq!(game.core().people[place].holders.len(), 1);
}

#[test]
fn two_who_take_part_swap_their_places() {
    let mut game = game(ContestKind::Single, 8, Options::default(), 1);
    round(&mut game);
    game.core_mut().people[1].average = Some(9_000.0);
    game.pause(1).unwrap();
    let rows = game.core().standings();
    let person = game.core().people[1].person().clone();
    assert_eq!(
        game.core().exchange(4, &person),
        Ok(Exchange::Swaps { with: 1 })
    );
    // The name decides, however it is written.
    assert_eq!(
        game.replace(4, guest(" p1 ")),
        Ok(Exchange::Swaps { with: 1 })
    );
    let core = game.core();
    assert_eq!([core.name(1), core.name(4)], ["P4", "P1"]);
    assert_eq!(core.standings(), rows, "the points stay with the place");
    // Whether somebody is here goes with the person, and so does the average.
    assert_eq!(
        [1, 4].map(|p| core.people[p].presence),
        [Presence::Here, Presence::Paused]
    );
    assert_eq!(
        [1, 4].map(|p| core.people[p].average),
        [None, Some(9_000.0)]
    );
    let same = game.replace(4, guest("P1"));
    assert_eq!(same, Ok(Exchange::Same));
    assert_eq!(
        game.core().people[4].presence,
        Presence::Paused,
        "nothing has changed"
    );
}

#[test]
fn a_team_keeps_its_points_whoever_sings_for_it() {
    let mut game = game(ContestKind::League, 9, Options::default(), 1);
    round(&mut game);
    let takes_over = Exchange::TakesOver { points: None };
    assert_eq!(game.replace(0, guest("New")), Ok(takes_over));
    // Also two of different teams change places.
    assert_eq!(
        game.replace(0, guest("P1")),
        Ok(Exchange::Swaps { with: 1 })
    );
    assert_eq!([game.core().name(0), game.core().name(1)], ["P1", "New"]);
}

#[test]
fn rounds_wait_for_somebody_who_pauses() {
    let mut game = game(ContestKind::Single, 10, Options::default(), 4);
    round(&mut game);
    let open = game.core().current().unwrap().sides();
    assert!(!game.draw(&POOL, 0.0, None));
    let song = game.core().current().unwrap().song();
    assert!(!game.draw(&POOL, 0.5, None), "a joker is spent");
    let kept = game.core().current().unwrap().song();
    assert_ne!(song, kept);
    let mut planned = sides_to_come(&game);
    game.pause(open[0]).unwrap();

    // Nothing is planned anew: another round comes first.
    let now = sides_to_come(&game);
    assert!(!now[0].contains(&open[0]));
    let mut sorted = now.clone();
    sorted.sort();
    planned.sort();
    assert_eq!(sorted, planned);
    assert!(game.core().waits_for().is_empty());
    // The round that waits keeps its song, so nobody else gets it.
    assert!(game.draw(&[kept.unwrap()], 0.0, None), "no alternative");
    assert!(!game.core().ready());
    for i in 0..20 {
        game.discard(None);
        let _ = game.draw(&POOL, i as f64 / 20.0, None);
        assert_ne!(game.core().current().unwrap().song(), kept);
        if game.core().deck.broken.len() > 6 {
            break;
        }
    }
    while game.core().waits_for().is_empty() {
        round(&mut game);
    }
    // All that is left is about somebody who is not here.
    assert_eq!(game.core().waits_for(), [open[0]]);
    assert_eq!(game.call(&[]), None);
    game.come_back(open[0]).unwrap();
    let round = game.core().rounds[game.core().completed..].iter();
    let mut round = round.filter(|round| round.song() == kept);
    let round = round.next().unwrap();
    assert_eq!(
        (round.sides(), round.jokers),
        (open, Options::default().jokers - 1)
    );
}

#[test]
fn a_team_sings_without_a_member_who_pauses() {
    for choose_singers in [false, true] {
        let options = Options {
            choose_singers,
            ..Options::default()
        };
        let mut game = game(ContestKind::Teams, 8, options, 4);
        // Team 1 has the places 0 and 3.
        game.pause(0).unwrap();
        for _ in 0..3 {
            assert!(!game.draw(&POOL, 0.3, None));
            let core = game.core_mut();
            assert_eq!(
                core.current().unwrap().seats[0].singer,
                Some(3),
                "nobody else is here"
            );
            while core.chooser().is_some() {
                assert!((0..6).any(|place| core.choose(place)));
            }
            round(&mut game);
        }
        game.pause(3).unwrap();
        assert_eq!(game.core().waits_for(), [0, 3]);
        assert_eq!(game.call(&[]), None);
        game.come_back(0).unwrap();
        assert!(game.core().waits_for().is_empty());
        game.come_back(3).unwrap();
        while !game.finished() {
            let core = game.core_mut();
            while core.chooser().is_some() {
                assert!((0..6).any(|place| core.choose(place)));
            }
            if core.ready() {
                round(&mut game);
            } else {
                assert!(!game.draw(&POOL, 0.3, None));
            }
        }
        // Whoever was away sang the rest, up to the same number.
        assert_eq!([0, 3].map(|p| game.core().people[p].sung), [4, 4]);
    }
}

#[test]
fn whoever_leaves_keeps_the_points_and_the_others_keep_their_number_of_songs() {
    // Seven people in twos: 14 rounds, four songs for everybody.
    let start = Start {
        kind: ContestKind::Single,
        people: people(7),
        teams: vec![],
        at_once: 2,
        rounds: 14,
        options: Options::default(),
        medley_songs: 0,
        seed: 2,
    };
    let mut game = Game::start(start).unwrap();
    for _ in 0..5 {
        round(&mut game);
    }
    let gone = game.core().rounds[4].seats[0].side;
    let rows = game.core().standings();
    game.leave(gone).unwrap();
    let core = game.core();
    assert_eq!(core.standings(), rows);
    assert!(sides_to_come(&game)
        .iter()
        .all(|sides| !sides.contains(&gone)));
    let planned = |side: usize| {
        let to_come = sides_to_come(&game);
        rows[side].played + to_come.iter().filter(|s| s.contains(&side)).count()
    };
    let songs: Vec<_> = (0..7).filter(|&s| s != gone).map(planned).collect();
    assert!(songs.iter().all(|&n| n == 4 || n == 5), "{songs:?}");
    // One more than planned only if the rounds would not be full otherwise.
    assert!(songs.iter().filter(|&&n| n == 5).count() <= 1, "{songs:?}");

    assert_eq!(game.replace(gone, guest("New")), Err(Refusal::Gone));
    assert_eq!(game.pause(gone), Err(Refusal::Gone));
    // Whoever comes back after all has the points again, under the old name.
    let name = game.core().name(gone).to_uppercase();
    assert_eq!(game.join(guest(&name), None), Ok(gone));
    assert_eq!(game.core().standings(), rows);
    assert!(sides_to_come(&game)
        .iter()
        .any(|sides| sides.contains(&gone)));
}

#[test]
fn the_last_one_who_stays_has_nobody_to_sing_against() {
    for kind in KINDS {
        let mut game = game(kind, 6, Options::default(), 1);
        round(&mut game);
        // Of three teams with two people each only the last one stays.
        let leaving = if kind == ContestKind::Single {
            0..5
        } else {
            0..4
        };
        let order = match kind {
            ContestKind::Single => leaving.collect::<Vec<_>>(),
            _ => vec![0, 3, 1, 4],
        };
        for place in order {
            assert!(!game.finished());
            game.leave(place).unwrap();
        }
        assert!(game.finished(), "{kind:?}");
        let core = game.core();
        assert_eq!((core.completed, core.rounds.len()), (1, 1));
        assert_eq!(game.join(guest("New"), Some(0)), Err(Refusal::Over));
        assert_eq!(game.come_back(0), Err(Refusal::Over));
    }
}

#[test]
fn whoever_joins_sings_as_often_as_the_others_from_now_on() {
    let start = Start {
        kind: ContestKind::Single,
        people: people(6),
        teams: vec![],
        at_once: 3,
        rounds: 12,
        options: Options::default(),
        medley_songs: 0,
        seed: 2,
    };
    let mut game = Game::start(start).unwrap();
    for _ in 0..6 {
        round(&mut game);
    }
    let open = game.core().current().unwrap().sides();
    assert!(!game.draw(&POOL, 0.5, None));
    let song = game.core().current().unwrap().song();
    let place = game.join(guest("New"), None).unwrap();
    let core = game.core();
    assert_eq!((place, core.name(6)), (6, "New"));
    assert_eq!(core.standings()[6], Default::default());
    assert_eq!(core.people[6].holders[0].since, 6);
    let now = core.current().unwrap();
    assert_eq!(
        (now.sides(), now.song()),
        (open, song),
        "the open round stays as it is"
    );
    let to_come = sides_to_come(&game);
    let songs = |side: usize| to_come.iter().filter(|s| s.contains(&side)).count();
    assert!((3..=4).contains(&songs(6)), "{to_come:?}");

    assert_eq!(game.join(guest("p2"), None), Err(Refusal::Name(2)));
    for i in 7..24 {
        assert_eq!(game.join(guest(&format!("P{i}")), None), Ok(i));
    }
    assert_eq!(game.join(guest("P24"), None), Err(Refusal::Full(24)));
}

#[test]
fn whoever_joins_a_team_does_not_have_to_catch_up() {
    let mut game = game(ContestKind::Teams, 32, Options::default(), 4);
    for _ in 0..8 {
        round(&mut game);
    }
    assert_eq!(
        game.join(guest("New"), None),
        Err(Refusal::Gone),
        "for which team?"
    );
    assert_eq!(game.join(guest("New"), Some(7)), Err(Refusal::Gone));
    assert_eq!(game.join(guest("New"), Some(1)), Ok(6));
    assert_eq!(game.core().side_of(6), Some(1));
    for _ in 0..6 {
        round(&mut game);
    }
    // Both had sung four times. Six more songs of the team are two for each of the three.
    let sung = |place: usize| game.core().people[place].sung;
    assert_eq!([1, 4, 6].map(sung), [6, 6, 2]);
    let shown = game.core().candidates(1);
    let goals: Vec<_> = shown.iter().map(|c| c.goal.clone().unwrap()).collect();
    assert_eq!(
        goals,
        [12..=12, 12..=12, 8..=8],
        "18 more songs, six for each"
    );
    for i in 7..14 {
        assert_eq!(game.join(guest(&format!("New {i}")), Some(1)), Ok(i));
    }
    assert_eq!(game.join(guest("Newest"), Some(1)), Err(Refusal::Full(10)));
}

#[test]
fn names_that_take_part_come_only_once() {
    let mut game = game(ContestKind::Single, 9, Options::default(), 1);
    game.leave(2).unwrap();
    game.replace(3, guest("P2")).unwrap();
    // The place that P2 has left waits as long as the name is taken.
    assert_eq!(game.come_back(2), Err(Refusal::Name(3)));
    game.replace(3, guest("P3")).unwrap();
    assert_eq!(game.come_back(2), Ok(()));
}

#[test]
fn a_mode_that_the_people_of_now_cannot_sing_gives_way() {
    let options = Options {
        modes: vec![Mode::TeamSinging, Mode::Blind],
        duel_share: 0,
        ..Options::default()
    };
    for kind in [ContestKind::League, ContestKind::Teams] {
        let start = Start {
            kind,
            people: people(4),
            teams: dealt(4, 2),
            at_once: 2,
            rounds: 8,
            options: options.clone(),
            medley_songs: 0,
            seed: 1,
        };
        let mut game = Game::start(start).unwrap();
        let modes = |game: &Game| {
            let core = game.core();
            core.rounds.iter().map(|r| r.mode).collect::<Vec<_>>()
        };
        let before = modes(&game);
        game.leave(2).unwrap();
        assert_eq!(modes(&game), before, "one team still has two people");
        // Now both have one person left. Only the round that is open already stays.
        game.leave(3).unwrap();
        let after = modes(&game);
        assert!(before.contains(&Mode::TeamSinging) && after[0] == before[0]);
        assert!(
            after[1..].iter().all(|mode| *mode == Mode::Blind),
            "{kind:?}"
        );
    }
}

#[test]
fn whoever_loses_the_profile_stays_as_a_guest() {
    let named = |i| Person::named(format!("P{i}"));
    let persons: Vec<_> = (0..6).map(named).collect();
    let mut game = Game::start(Start {
        kind: ContestKind::Single,
        people: persons.clone(),
        teams: Vec::new(),
        at_once: 3,
        rounds: 9,
        options: Options::default(),
        medley_songs: 0,
        seed: 1,
    })
    .unwrap();
    round(&mut game);
    game.replace(2, guest("New")).unwrap();
    // Also where somebody has only sung before.
    let deleted = [1, 2].map(|i| persons[i].id.clone().unwrap());
    let revision = game.core().revision();
    game.core_mut().make_guests(&deleted);
    let holders = [1, 2, 3].map(|place| &game.core().people[place].holders[0].person);
    assert_eq!(holders, [&guest("P1"), &guest("P2"), &persons[3]]);
    let after = game.core().revision();
    assert!(after > revision);
    game.core_mut().make_guests(&deleted);
    assert_eq!(game.core().revision(), after, "nothing is new");
}

#[test]
fn the_team_welcomes_back_somebody_due_without_changing_a_drawn_song() {
    for drawn in [false, true] {
        let mut game = game(ContestKind::Teams, 8, Options::default(), 4);
        game.pause(0).unwrap();
        for _ in 0..3 {
            round(&mut game);
        }
        let singer = |game: &Game| game.core().current().unwrap().seats[0].singer;
        assert_eq!(singer(&game), Some(3));
        if drawn {
            assert!(!game.draw(&POOL, 0.1, None));
        }
        game.come_back(0).unwrap();
        assert_eq!(singer(&game), Some(if drawn { 3 } else { 0 }));
        assert_eq!(game.next_singers()[0], 0);
    }
}
