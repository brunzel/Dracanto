//! One contest of every kind in the middle, and what their files may lack.

use super::*;
use crate::stats::Person;
use serde_json::{json, Value};

fn song(key: &str, artist: &str, title: &str) -> SavedSong {
    SavedSong {
        key: key.into(),
        artist: artist.into(),
        title: title.into(),
    }
}

fn member(names: &[&str], presence: Presence) -> SavedMember {
    let holder = |(at, name): (usize, &&str)| Holder {
        since: at * 3,
        person: Person {
            id: (at == 0).then(|| format!("id of {name}")),
            name: name.to_string(),
        },
    };
    SavedMember {
        holders: names.iter().enumerate().map(holder).collect(),
        presence,
        sung: 2,
        head_start: 1,
    }
}

fn round(mode: &str, singers: &[usize], decides: Option<usize>) -> SavedRound {
    let seat = |(side, &singer): (usize, &usize)| SavedSeat {
        side,
        singer: Some(singer),
    };
    SavedRound {
        mode: mode.into(),
        seats: singers.iter().enumerate().map(seat).collect(),
        songs: SavedSongs {
            drawn: vec![song("v1:a", "Ä", "\"One\"")],
            surprises: vec![song("", "B", "Two")],
            offered: vec![song("v1:c", "C", "Three"), song("v1:a", "Ä", "\"One\"")],
        },
        jokers: 3,
        choice: SavedChoice {
            by: "decade".into(),
            shelf: "1980–1989".into(),
        },
        drawn_from: SavedChoice::default(),
        verdict: None,
        points: Vec::new(),
        attempt: 1,
        decides,
    }
}

fn judged(mut round: SavedRound) -> SavedRound {
    let seats = round.seats.len();
    round.verdict = Some(SavedVerdict {
        winners: (0..seats).map(|seat| seat == 0).collect(),
        ranks: (1..=seats).collect(),
        scores: (0..seats).map(|seat| 9_000 - seat as i64).collect(),
        marks: Some(vec![4; seats]),
        strengths: (0..seats).map(|seat| (seat == 0).then_some(4)).collect(),
        unchanged: false,
    });
    round.points = (0..seats).rev().collect();
    round
}

/// Two sides, the second round is open.
fn contest(plan: SavedPlan) -> SavedContest {
    let decides = match &plan {
        SavedPlan::TicTacToe(_) | SavedPlan::Tournament(_) => Some(1),
        _ => None,
    };
    SavedContest {
        id: "a1".into(),
        started: 1_800_000_000,
        saved_at: 1_800_000_900,
        people: vec![
            member(&["Tom", "Mia"], Presence::Here),
            member(&["Ada"], Presence::Paused),
            member(&["Ben"], Presence::Out),
            member(&["Kim"], Presence::Here),
        ],
        sides: vec![
            SavedSide {
                name: "Blue birds".into(),
                members: vec![0, 1],
                jokers: 4,
            },
            SavedSide {
                name: String::new(),
                members: vec![2, 3],
                jokers: 0,
            },
        ],
        rounds: vec![
            judged(round("pitch_perfect", &[1, 3], None)),
            round("medley_surprise", &[0, 2], decides),
            SavedRound {
                seats: Vec::new(),
                songs: SavedSongs::default(),
                ..round("duel", &[], None)
            },
        ],
        completed: 1,
        options: SavedOptions {
            modes: vec!["duel".into(), "pitch_perfect".into()],
            duel_share: 30,
            jokers: 5,
            handicap: true,
            drawn_pairs: true,
            aborted_counts: true,
            points_by_score: true,
            medley_tagged: true,
            choose_singers: true,
            difficulty: "hard".into(),
            source: SavedSource::Playlist("Mix".into()),
        },
        deck: SavedDeck {
            played: vec![song("v1:d", "D", "Four")],
            broken: vec![song("v1:e", "E", "Five")],
        },
        seed: u64::MAX,
        rng: 1 << 63,
        end: None,
        plan,
    }
}

fn table() -> SavedTable {
    SavedTable {
        at_once: 2,
        bag: vec!["duel".into(), "from_a_later_version".into()],
    }
}

fn board() -> SavedBoard {
    let field = |at: usize| SavedField {
        mode: "blind".into(),
        owner: [Some(1), None, Some(0)].get(at).copied().flatten(),
        plain: at == 1,
    };
    SavedBoard {
        size: 3,
        fields: (0..9).map(field).collect(),
        turn: 1,
        hidden_modes: true,
    }
}

fn bracket() -> SavedBracket {
    let duel = |stage, consolation, winner| SavedDuel {
        stage,
        consolation,
        sides: [Some(0), None],
        wins: [1, 0],
        winner,
        deserted: false,
    };
    SavedBracket {
        slots: vec![Some(0), None, Some(1), None],
        consolation_slots: vec![Some(1)],
        duels: vec![
            duel(Stage::Quarterfinal, false, Some(0)),
            duel(Stage::Semifinal, true, None),
            duel(Stage::Final, false, None),
        ],
        third_place: true,
        best_of_three: true,
        consolation: true,
        bag: vec!["blind".into(), "from_a_later_version".into()],
    }
}

fn every_kind() -> [SavedContest; 5] {
    [
        SavedPlan::Single(table()),
        SavedPlan::League(table()),
        SavedPlan::Teams,
        SavedPlan::TicTacToe(board()),
        SavedPlan::Tournament(bracket()),
    ]
    .map(contest)
}

fn read(file: Value) -> Result<SavedContest, String> {
    let contest: SavedContest = serde_json::from_value(file).map_err(|e| e.to_string())?;
    contest.check().map(|()| contest)
}

#[test]
fn group_draws_share_the_tournament_slot_and_keep_tiebreaks() {
    let groups = SavedGroups {
        at_once: 4,
        bag: vec!["blind".into()],
        groups: vec![SavedGroup {
            phase: 1,
            number: 1,
            sides: vec![0, 1, 2, 3],
            quota: 1,
            qualified: Vec::new(),
            tiebreak: vec![0, 1],
            finale: true,
            done: false,
        }],
    };
    let mut game = contest(SavedPlan::Groups(groups));
    game.sides = (0..4)
        .map(|side| SavedSide {
            name: String::new(),
            members: vec![side],
            jokers: 2,
        })
        .collect();
    let mut first = judged(round("duel", &[0, 1, 2, 3], Some(0)));
    first.points = vec![3, 3, 1, 0];
    game.rounds = vec![first, round("duel", &[0, 1], Some(0))];
    assert_eq!(game.kind(), ContestKind::Tournament);
    assert_eq!(
        file_of(game.kind()),
        file_of(contest(SavedPlan::Tournament(bracket())).kind())
    );
    assert_eq!(
        game.summary().state,
        SummaryState::Groups {
            phase: 1,
            number: 1,
            finale: true,
            tiebreak: true,
        }
    );
    let file = json!(&game);
    assert_eq!(read(file.clone()).unwrap(), game);
    for path in [
        "/rounds/1/decides",
        "/plan/groups/0/sides/0",
        "/plan/groups/0/tiebreak/0",
    ] {
        let mut bad = file.clone();
        *bad.pointer_mut(path).unwrap() = json!(9);
        assert!(read(bad).is_err());
    }
}

#[test]
fn every_kind_comes_back_as_it_was() {
    let folder = tempfile::tempdir().unwrap();
    let new = || crate::saved_states::Keeper::new(folder.path().to_path_buf());
    let keeper = new();
    for (contest, kind) in every_kind().into_iter().zip(ContestKind::ALL) {
        assert_eq!(contest.kind(), kind);
        contest.check().unwrap();
        keeper.save(&file_of(kind), &contest);
        assert!(keeper.wait(std::time::Duration::from_secs(10)));
        assert_eq!(new().load(&file_of(kind)), Found::State(contest.clone()));
        // The name of the kind is that of the statistics.
        let file = serde_json::to_value(&contest).unwrap();
        assert_eq!(file["plan"]["kind"], kind.code());
        let path = folder.path().join("contests").join(kind.code());
        assert!(path.with_extension("json").exists());
    }
}

#[test]
fn a_card_says_how_far_a_contest_has_got() {
    use SummaryState::*;
    let [mut single, league, teams, board, mut cup] = every_kind();
    for (contest, state) in [
        (&single, Round { round: 2, of: 3 }),
        (&league, Round { round: 2, of: 3 }),
        (&teams, Round { round: 2, of: 3 }),
        (&board, Fields { taken: 2, of: 9 }),
        (
            &cup,
            Stage {
                stage: super::Stage::Semifinal,
                consolation: true,
            },
        ),
    ] {
        let summary = contest.summary();
        assert_eq!(summary.kind, Some(contest.kind()));
        assert_eq!(summary.state, state);
        assert_eq!(summary.people, ["Mia", "Ada", "Kim"], "Ben has left");
        assert_eq!(summary.saved_at, contest.saved_at);
    }
    // Between two rounds the next duel without a winner counts.
    cup.completed = 3;
    let SavedPlan::Tournament(bracket) = &mut cup.plan else {
        unreachable!()
    };
    bracket.duels[1].winner = Some(1);
    let last = Stage {
        stage: super::Stage::Final,
        consolation: false,
    };
    assert_eq!(cup.summary().state, last);
    // Nobody is left who could sing it.
    let SavedPlan::Tournament(bracket) = &mut cup.plan else {
        unreachable!()
    };
    bracket.duels[1].winner = None;
    assert_ne!(cup.summary().state, last);
    let SavedPlan::Tournament(bracket) = &mut cup.plan else {
        unreachable!()
    };
    bracket.duels[1].deserted = true;
    assert_eq!(cup.summary().state, last);
    cup.end = Some(SavedEnd::Complete);
    assert_eq!(cup.summary().state, Finished);
    single.end = Some(SavedEnd::Early);
    assert_eq!(single.summary().state, Finished);

    let of = |found| Summary::of(ContestKind::League, &found);
    assert_eq!(of(Found::Nothing), None);
    assert_eq!(of(Found::State(league.clone())), Some(league.summary()));
    for (found, state) in [
        (Found::Newer, Newer),
        (Found::Broken(String::new()), Broken),
    ] {
        let summary = of(found).unwrap();
        assert_eq!(summary.state, state);
        assert_eq!(summary.kind, Some(ContestKind::League));
        assert!(summary.people.is_empty());
    }
}

#[test]
fn names_that_are_unknown_are_left_out_one_by_one() {
    let known = contest(SavedPlan::Single(table()));
    let file = serde_json::to_value(&known).unwrap();
    for (field, value) in [
        ("/options/source", json!({"radio": "FM4"})),
        ("/options/source", json!("everywhere")),
        ("/people/1/presence", json!("asleep")),
    ] {
        let mut changed = file.clone();
        *changed.pointer_mut(field).unwrap() = value;
        let mut expected = known.clone();
        match field {
            "/options/source" => expected.options.source = SavedSource::All,
            _ => expected.people[1].presence = Presence::Here,
        }
        assert_eq!(read(changed), Ok(expected), "{field}");
    }
    // Fields that this version has never heard of do no harm.
    let mut more = file.clone();
    more["weather"] = json!("sunny");
    more["options"]["lights"] = json!([1, 2]);
    more["plan"]["laps"] = json!(4);
    assert_eq!(read(more), Ok(known.clone()));
    // A mode is only a code here: who makes the contest looks it up.
    let mut modes = file.clone();
    modes["options"]["modes"][0] = json!("from_a_later_version");
    let modes = read(modes).unwrap().options.modes;
    assert_eq!(modes, ["from_a_later_version", "pitch_perfect"]);
}

#[test]
fn what_a_file_does_not_say_has_the_standard_value() {
    let mut file = serde_json::to_value(contest(SavedPlan::Teams)).unwrap();
    file["sides"][0].as_object_mut().unwrap().remove("name");
    file["options"] = json!({});
    file["deck"] = json!({});
    file["rounds"] = json!([{ "mode": "duel", "seats": [] }]);
    file["completed"] = json!(0);
    let contest = read(file).unwrap();
    let options = SavedOptions::default();
    assert!(contest.sides.iter().all(|side| side.name.is_empty()));
    assert_eq!(contest.options, options);
    assert_eq!(options.jokers, 5);
    assert_eq!(contest.deck, SavedDeck::default());
    assert_eq!(contest.rounds[0].choice, SavedChoice::default());
}

#[test]
fn a_file_that_points_beside_its_lists_is_broken() {
    let wrong: [(usize, &str, Value); 18] = [
        (0, "/people/3/holders", json!([])),
        (0, "/sides/1/members/0", json!(4)),
        (0, "/completed", json!(4)),
        (0, "/completed", json!(2)),
        (0, "/completed", json!(0)),
        (0, "/rounds/1/seats/0/side", json!(2)),
        (0, "/rounds/1/seats/0/singer", json!(9)),
        (0, "/rounds/0/points", json!([1])),
        (0, "/rounds/0/verdict/scores", json!([1, 2, 3])),
        (0, "/rounds/0/verdict/marks", json!([])),
        (0, "/rounds/1/decides", json!(0)),
        (3, "/rounds/1/decides", json!(9)),
        (3, "/plan/size", json!(4)),
        (3, "/plan/turn", json!(2)),
        (3, "/plan/fields/0/owner", json!(2)),
        (4, "/rounds/1/decides", json!(3)),
        (4, "/plan/slots/1", json!(2)),
        (4, "/plan/duels/0/winner", json!(2)),
    ];
    for (kind, field, value) in wrong {
        let contest = &every_kind()[kind];
        let mut file = serde_json::to_value(contest).unwrap();
        *file.pointer_mut(field).expect(field) = value;
        assert!(read(file).is_err(), "{field}");
    }
    let mut unknown = serde_json::to_value(contest(SavedPlan::Teams)).unwrap();
    unknown["plan"]["kind"] = json!("relay");
    assert!(read(unknown).is_err());
}

#[test]
fn a_saved_song_is_found_again_like_one_of_a_playlist() {
    let mut entry = crate::scanner::SongIndexEntry {
        medley: None,
        title: "Two".into(),
        lyrics: Default::default(),
        artist: "B".into(),
        txt_path: "b.txt".into(),
        folder: ".".into(),
        metadata: Default::default(),
        category: "Test".into(),
        audio: None,
        video: None,
        cover: None,
        background: None,
        facts: Default::default(),
    };
    entry.facts.key = "v1:new".into();
    let library = [entry];
    let finder = crate::playlists::SongFinder::new(&library);
    assert_eq!(finder.find(&song("v1:new", "", "")), Some(0));
    assert_eq!(finder.find(&song("v1:old", "b", "TWO")), Some(0));
    assert_eq!(finder.find(&song("v1:old", "B", "Three")), None);
}
