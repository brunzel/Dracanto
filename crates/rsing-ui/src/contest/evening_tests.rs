//! Evenings of chance: people sing, pause, leave, come back, join and take over places, in
//! every kind of a contest. What must hold holds after every single step, and an evening that
//! is saved and loaded all the time ends like one that never stops.

use rsing_library::playlists::SongFinder;
use rsing_library::saved_contests::{Presence, SavedContest};
use rsing_library::stats::Person;
use rsing_library::{ContestKind, SongIndexEntry};

use super::{BoardRules, BracketRules, Core, Game, Options, Round, Standing, Start};
use crate::challenge::RoundFocus;
use crate::rng::Lcg;
use crate::rules::{Mode, Verdict};

const PLAYLIST: &str = "Favorites";

/// Songs of several genres and years, every one with a section for a medley.
fn library() -> Vec<SongIndexEntry> {
    let song = |i: usize| {
        let mut song = super::tests::song();
        song.artist = format!("Artist {}", i % 5);
        song.title = format!("Title {i}");
        song.metadata.genre = vec![["Pop", "Rock", "Jazz"][i % 3].to_string()];
        song.metadata.year = Some(1_970 + 7 * (i % 16) as i64);
        song.facts.key = format!("v1:{i}");
        song.medley = Some(rsing_format::medley::Medley {
            start_beat: 0.0,
            end_beat: 48.0,
            automatic: false,
        });
        song
    };
    (0..128).map(song).collect()
}

fn playlists() -> Vec<(String, Vec<usize>)> {
    vec![(PLAYLIST.to_string(), vec![1, 4, 9, 11])]
}

fn one<T: Copy>(rng: &mut Lcg, from: &[T]) -> Option<T> {
    (!from.is_empty()).then(|| from[rng.below(from.len())])
}

fn variants() -> impl Iterator<Item = (ContestKind, bool)> {
    ContestKind::ALL
        .into_iter()
        .map(|kind| (kind, false))
        .chain([(ContestKind::Tournament, true)])
}

/// A contest of any size and with any rules.
fn start(kind: ContestKind, groups: bool, rng: &mut Lcg, library: &[SongIndexEntry]) -> Game {
    let limits = kind.limits();
    let (people, teams) = match limits.teams {
        Some(teams) => {
            let count = teams.start() + rng.below(teams.end().min(&5) - teams.start() + 1);
            // Everybody goes into any team, but no team stays empty.
            let mut teams: Vec<_> = (0..count).map(|team| vec![team]).collect();
            let more = rng.below(5);
            for place in count..count + more {
                let open = (0..count).filter(|&t| teams[t].len() < *limits.members.end());
                let open: Vec<_> = open.collect();
                teams[open[rng.below(open.len())]].push(place);
            }
            (count + more, teams)
        }
        None => {
            let more = if groups {
                limits.people.clone().count()
            } else if kind == ContestKind::Tournament {
                14
            } else {
                7
            };
            (limits.people.start() + rng.below(more), Vec::new())
        }
    };
    let sides = if teams.is_empty() {
        people
    } else {
        teams.len()
    };
    let at_once = match kind {
        ContestKind::Teams => sides,
        ContestKind::TicTacToe | ContestKind::Tournament if !groups => 2,
        _ => 2 + rng.below(sides.min(6) - 1),
    };
    let modes = Mode::ALL.into_iter().filter(|_| rng.below(3) == 0);
    let options = Options {
        groups,
        modes: modes.collect(),
        duel_share: 30,
        choose_singers: rng.below(2) == 0,
        points_by_score: rng.below(3) == 0,
        drawn_pairs: rng.below(3) == 0,
        board: BoardRules {
            size: 3 + rng.below(3),
            hidden_modes: rng.below(2) == 0,
        },
        bracket: BracketRules {
            third_place: rng.below(2) == 0,
            best_of_three: rng.below(2) == 0,
            consolation: rng.below(3) > 0,
        },
        ..Options::default()
    };
    let person = |i| Person::guest(format!("P{i}"));
    let mut game = Game::start(Start {
        kind,
        people: (0..people).map(person).collect(),
        teams,
        at_once,
        // A board and a bracket do not ask for it.
        rounds: 4 + rng.below(12),
        options,
        medley_songs: library.len(),
        seed: rng.next_u64() >> 20,
    })
    .unwrap();
    game.core_mut().offer_choices(library, playlists());
    game
}

/// Something that could happen now. Most of it is singing, so that an evening ends.
fn act(game: &mut Game, rng: &mut Lcg, library: &[SongIndexEntry]) {
    let core = game.core();
    let everybody = 0..core.people.len();
    let place = rng.below(core.people.len());
    let sides = core.current().map(Round::sides).unwrap_or_default();
    let payer = one(rng, &sides);
    let name = format!("New {}", rng.below(30));
    match rng.below(40) {
        0 => {
            let _ = game.pause(place);
        }
        1 => {
            // Somebody has to stay, or the evening is over at once.
            if everybody.filter(|&p| core.people[p].takes_part()).count() > 3 {
                let _ = game.leave(place);
            }
        }
        2..=4 => {
            let _ = game.come_back(place);
        }
        5 => {
            let _ = game.replace(place, Person::guest(name));
        }
        6 => {
            let other = core.name(rng.below(core.people.len())).to_string();
            let _ = game.replace(place, Person::guest(other));
        }
        7 => {
            let team = Some(rng.below(core.sides.len()));
            let _ = game.join(Person::guest(name), team);
        }
        8 => {
            if let Game::Challenge(challenge) = game {
                challenge.set_at_once(2 + rng.below(5));
            }
        }
        9 | 10 => {
            if let Game::Challenge(challenge) = game {
                let field = one(rng, &[RoundFocus::Kind, RoundFocus::Value]).unwrap();
                challenge.change_choice(field, 1);
            }
        }
        11 => game.core_mut().begin_again(),
        12 => game.discard(core.current().and_then(Round::song)),
        13 => {
            let _ = game.core_mut().choose_again();
        }
        14 | 15 => {
            let beside = core.neighbors(library);
            if let Some(song) = beside.after.or(beside.before) {
                game.core_mut().take_neighbor(library, song, payer);
            }
        }
        16..=22 => sing(game, rng, library),
        _ if chooses_field(game) => choose_field(game, rng),
        _ if core.chooser().is_some() => choose(game, rng),
        _ => {
            let pool = game.pool(library);
            game.draw(&pool, rng.uniform(0.0, 1.0), payer);
        }
    }
}

fn chooses_field(game: &Game) -> bool {
    matches!(game, Game::TicTacToe(board) if board.chooses())
}

fn choose_field(game: &mut Game, rng: &mut Lcg) {
    let Game::TicTacToe(board) = game else {
        panic!("only a board has fields");
    };
    let fields = 0..board.fields().len();
    let free: Vec<_> = fields
        .filter(|&at| board.fields()[at].owner.is_none())
        .collect();
    assert!(board.choose_field(one(rng, &free).unwrap()));
}

fn choose(game: &mut Game, rng: &mut Lcg) {
    let core = game.core();
    let seat = core.chooser().unwrap();
    let candidates = core.candidates(core.current().unwrap().seats[seat].side);
    let possible = candidates.iter().filter(|candidate| candidate.may_sing());
    let possible: Vec<_> = possible.map(|candidate| candidate.place).collect();
    if let Some(place) = one(rng, &possible) {
        assert!(game.core_mut().choose(place));
    } else {
        assert!(!core.waits_for().is_empty(), "nobody can be chosen");
    }
}

/// Sing the open round if everything is ready for it.
fn sing(game: &mut Game, rng: &mut Lcg, library: &[SongIndexEntry]) {
    let Some(call) = game.call(library) else {
        return;
    };
    let steps = if rng.below(3) == 0 { 40 } else { 2_000 };
    let scores = call.names.iter().map(|_| rng.below(steps) as i64 * 5);
    let verdict = Verdict::of_scores(call.mode, &scores.collect::<Vec<_>>());
    assert_eq!(game.record(call.round, verdict), Ok(call.round));
}

/// What was reached until now, and who sang it. Nothing but a result changes it.
fn past(core: &Core) -> (Vec<Standing>, Vec<Vec<String>>) {
    let singers = |number: usize| {
        let seats = 0..core.rounds[number].seats.len();
        let names = seats.map(|seat| core.singer_name(number, seat).to_string());
        names.collect()
    };
    (core.standings(), (0..core.completed).map(singers).collect())
}

fn to_come(core: &Core, side: usize) -> usize {
    let rounds = core.rounds[core.completed..].iter();
    rounds.filter(|round| round.seat_of(side).is_some()).count()
}

/// What always holds.
fn check(game: &Game) {
    let core = game.core();
    let kind = game.kind();
    let limits = kind.limits();
    let takes_part = |place: &usize| core.people[*place].takes_part();
    let people: Vec<_> = (0..core.people.len()).filter(takes_part).collect();
    assert!(people.len() <= *limits.people.end());
    let mut names: Vec<_> = people.iter().map(|&place| core.name(place)).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), people.len(), "everybody has another name");
    for side in &core.sides {
        assert!(
            side.members
                .iter()
                .filter(|place| takes_part(place))
                .count()
                <= *limits.members.end()
        );
    }
    assert!(core.completed <= core.rounds.len() && core.rounds.len() <= super::MAX_ROUNDS);
    assert_eq!(game.finished(), core.current().is_none());
    let active = core.active_sides();
    assert_eq!(
        game.finished(),
        active.len() < 2 || core.completed == core.rounds.len()
    );
    let Some(round) = core.current() else {
        return;
    };

    for (number, round) in core.rounds.iter().enumerate().skip(core.completed) {
        let seats = match game {
            Game::Challenge(challenge) => challenge.at_once().min(active.len()),
            Game::Teams(_) => active.len(),
            Game::TicTacToe(_) | Game::Tournament(_) => 2,
            Game::Groups(groups) => {
                assert!((2..=groups.at_once()).contains(&round.seats.len()));
                round.seats.len()
            }
        };
        let mut sides = round.sides();
        assert_eq!(sides.len(), seats, "in round {number}");
        sides.sort_unstable();
        sides.dedup();
        assert_eq!(sides.len(), seats, "nobody sings against themselves");
        assert!(sides.iter().all(|&side| core.active(side)));
        for seat in &round.seats {
            let member = |place: usize| core.sides[seat.side].members.contains(&place);
            assert!(seat.singer.is_none_or(member));
        }
    }

    // The open round can be sung, or it is clear for whom it waits.
    let waits = core.waits_for();
    assert!(waits
        .iter()
        .all(|&p| core.people[p].presence == Presence::Paused));
    let teams = limits.teams.is_some();
    for seat in &round.seats {
        let present = core.present(seat.side);
        if present.is_empty() {
            let away = |&place: &usize| !takes_part(&place) || waits.contains(&place);
            assert!(core.sides[seat.side].members.iter().all(away));
            continue;
        }
        // In Team Singing nobody chooses: all of them sing.
        let mut candidates = core.candidates(seat.side).into_iter();
        let somebody = candidates.any(|candidate| candidate.may_sing());
        assert!(somebody || round.mode == Mode::TeamSinging);
        match seat.singer {
            Some(singer) => assert!(present.contains(&singer) || !teams, "is here"),
            None => assert!(core.options.choose_singers && teams),
        }
    }
    // Another round comes first if there is one that can be sung.
    if !waits.is_empty() {
        let can_sing = |round: &Round| {
            let mut sides = round.sides().into_iter();
            sides.all(|side| !core.present(side).is_empty())
        };
        assert!(!core.rounds[core.completed..].iter().any(can_sing));
    }
    let round_songs = round.songs.all();
    let mut different = round_songs.clone();
    different.sort_unstable();
    different.dedup();
    assert_eq!(
        different.len(),
        round_songs.len(),
        "every song of a medley is another one"
    );
}

/// Everybody comes back, and the rest of the contest is sung.
fn finish(game: &mut Game, rng: &mut Lcg, library: &[SongIndexEntry]) {
    for place in 0..game.core().people.len() {
        let paused = game.core().people[place].presence == Presence::Paused;
        if paused && !game.finished() {
            game.come_back(place).unwrap();
        }
    }
    for _ in 0..2_000 {
        if game.finished() {
            return;
        }
        assert!(game.core().waits_for().is_empty());
        if chooses_field(game) {
            choose_field(game, rng);
        } else if !game.core().ready() {
            if game.core().shelf().is_some() && game.pool(library).is_empty() {
                game.core_mut().set_choice([0, 0]);
            }
            let pool = game.pool(library);
            assert!(!game.draw(&pool, rng.uniform(0.0, 1.0), None), "no song");
        } else if game.core().chooser().is_some() {
            choose(game, rng);
        } else {
            sing(game, rng, library);
        }
    }
    panic!("the contest never ends");
}

/// The contest as it comes out of its file.
fn stored(game: &Game, library: &[SongIndexEntry]) -> SavedContest {
    let json = serde_json::to_string(&game.to_saved(library, 7)).unwrap();
    let saved: SavedContest = serde_json::from_str(&json).unwrap();
    rsing_library::saved_states::Keep::check(&saved).unwrap();
    saved
}

#[test]
fn an_evening_of_chance_ends_as_it_should() {
    let library = library();
    for seed in 0..40 {
        for (kind, groups) in variants() {
            let mut rng = crate::rules::seeded(seed);
            let mut game = start(kind, groups, &mut rng, &library);
            check(&game);
            for _ in 0..60 {
                let core = game.core();
                let (before, completed) = (past(core), core.completed);
                let numbers: Vec<_> = (0..core.sides.len()).map(|s| to_come(core, s)).collect();
                let (saved, revision) = (game.to_saved(&library, 0), core.revision());
                act(&mut game, &mut rng, &library);
                check(&game);
                let core = game.core();
                let same = game.to_saved(&library, 0) == saved;
                assert!(same || core.revision() > revision, "{kind:?}, seed {seed}");
                if core.completed == completed {
                    let (mut rows, singers) = past(core);
                    // Somebody new has a new row, and the others are untouched.
                    assert!(rows
                        .split_off(before.0.len())
                        .iter()
                        .all(|row| row.played == 0));
                    assert_eq!((rows, singers), before, "{kind:?}, seed {seed}");
                    if !game.finished() && kind != ContestKind::Tournament {
                        // Nobody loses a song. Whoever has fewer of them than others can get
                        // some more, so that the rounds are full. Only in a bracket somebody
                        // can go on without one.
                        let most = numbers.iter().max().copied().unwrap_or(0);
                        for (side, songs) in numbers.into_iter().enumerate() {
                            let now = to_come(core, side);
                            let kept = (songs..=most + 1).contains(&now);
                            let case =
                                format!("{kind:?}, seed {seed}: {songs} and {now} of {most}");
                            assert!(kept || !core.active(side), "{case}");
                        }
                    }
                }
            }
            finish(&mut game, &mut rng, &library);
            check(&game);
            assert!(game.ranks().contains(&1), "{kind:?}, seed {seed}");
        }
    }
}

#[test]
fn a_contest_that_is_loaded_after_every_step_ends_like_one_that_never_stops() {
    let library = library();
    let finder = SongFinder::new(&library);
    for seed in 0..12 {
        for (kind, groups) in variants() {
            let mut chance = [0; 2].map(|_| crate::rules::seeded(1_000 + seed));
            let [mut on, mut off] = [0, 1].map(|i| start(kind, groups, &mut chance[i], &library));
            off.core_mut().id = on.core().id.clone();
            off.core_mut().started = on.core().started;
            for step in 0..50 {
                act(&mut on, &mut chance[0], &library);
                act(&mut off, &mut chance[1], &library);
                let saved = stored(&off, &library);
                assert_eq!(saved, stored(&on, &library), "{kind:?} {seed}, step {step}");
                off = Game::from_saved(saved.clone(), &library, &finder, playlists()).unwrap();
                assert_eq!(
                    stored(&off, &library),
                    saved,
                    "{kind:?} {seed}, step {step}"
                );
                check(&off);
                let answers = |game: &Game| {
                    let core = game.core();
                    let shares: Vec<_> =
                        (0..core.sides.len()).map(|s| core.candidates(s)).collect();
                    (
                        (core.standings(), core.ranks(), core.order(), shares),
                        (
                            core.ready(),
                            core.can_start(),
                            core.chooser(),
                            core.waits_for(),
                        ),
                        (
                            game.mode(),
                            game.entrants(),
                            game.round_seed(),
                            game.pool(&library),
                        ),
                        (
                            game.finished(),
                            game.ranks(),
                            game.next_singers(),
                            game.progress(),
                        ),
                        core.neighbors(&library),
                    )
                };
                assert_eq!(answers(&off), answers(&on), "{kind:?} {seed}, step {step}");
            }
        }
    }
}

/// Nobody comes or goes: then everybody sings the same number of songs, whoever chooses.
#[test]
fn everybody_of_a_team_sings_the_same_number_of_songs() {
    let library = library();
    for seed in 0..30 {
        for kind in [ContestKind::League, ContestKind::Teams] {
            let mut rng = crate::rules::seeded(300 + seed);
            let mut game = start(kind, false, &mut rng, &library);
            let core = game.core();
            let goals: Vec<_> = (0..core.sides.len())
                .flat_map(|side| core.candidates(side))
                .collect();
            finish(&mut game, &mut rng, &library);
            let core = game.core();
            for candidate in goals {
                let sung = core.people[candidate.place].sung;
                let goal = candidate.goal.unwrap();
                assert!(goal.contains(&sung), "{kind:?} {seed}: {sung} of {goal:?}");
                assert!(goal.end() - goal.start() <= 1);
            }
        }
    }
}
