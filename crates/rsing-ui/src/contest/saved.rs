//! A contest as it lies in its file, and back again. Songs, sources and shelves are found by
//! their names, because places in the library change from one day to the next.

use std::collections::HashSet;

use rsing_library::playlists::SongFinder;
use rsing_library::saved_contests::{
    SavedBoard, SavedBracket, SavedChoice, SavedContest, SavedDeck, SavedField, SavedGroups,
    SavedMember, SavedOptions, SavedPlan, SavedRound, SavedSeat, SavedSide, SavedSong, SavedSongs,
    SavedSource, SavedTable, SavedVerdict,
};
use rsing_library::{ContestKind, SongIndexEntry};

use super::{
    Board, BoardRules, Bracket, BracketRules, Choice, ChooseBy, Core, Deck, Field, Game, Groups,
    Member, Options, Round, Seat, Side, Songs, Source, Stake,
};
use crate::challenge::Challenge;
use crate::party::Party;
use crate::rng::Lcg;
use crate::rules::{Mode, Verdict};

/// The songs of these places, by what they are known by.
fn named(songs: &[usize], library: &[SongIndexEntry]) -> Vec<SavedSong> {
    let songs = songs.iter().filter_map(|&song| library.get(song));
    songs.map(SavedSong::new).collect()
}

/// The same for a set, always in the same order.
fn named_set(songs: &HashSet<usize>, library: &[SongIndexEntry]) -> Vec<SavedSong> {
    let mut songs: Vec<_> = songs.iter().copied().collect();
    songs.sort_unstable();
    named(&songs, library)
}

fn codes(modes: &[Mode]) -> Vec<String> {
    modes.iter().map(|mode| mode.code().to_string()).collect()
}

/// The modes that this version knows.
fn known_modes(codes: &[String]) -> Vec<Mode> {
    codes
        .iter()
        .filter_map(|code| Mode::from_code(code))
        .collect()
}

fn save_choice([kind, shelf]: [usize; 2], choices: &[Choice]) -> SavedChoice {
    let kind = choices.get(kind).filter(|kind| kind.by != ChooseBy::All);
    let saved = kind.and_then(|kind| {
        Some(SavedChoice {
            by: kind.by.code().to_string(),
            shelf: kind.shelves.get(shelf)?.name.clone(),
        })
    });
    saved.unwrap_or_default()
}

/// The places of a choice. All songs if there is no such shelf any more.
fn find_choice(saved: &SavedChoice, choices: &[Choice]) -> [usize; 2] {
    let kind = choices.iter().position(|kind| kind.by.code() == saved.by);
    let found = kind.and_then(|kind| {
        let mut shelves = choices[kind].shelves.iter();
        let shelf = shelves.position(|shelf| shelf.name == saved.shelf)?;
        Some([kind, shelf])
    });
    found.unwrap_or_default()
}

impl Core {
    fn to_saved(&self, plan: SavedPlan, library: &[SongIndexEntry], now: i64) -> SavedContest {
        let member = |member: &Member| SavedMember {
            holders: member.holders.clone(),
            presence: member.presence,
            sung: member.sung,
            head_start: member.head_start,
        };
        let side = |side: &Side| SavedSide {
            name: side.name.clone(),
            members: side.members.clone(),
            jokers: side.jokers,
        };
        let options = &self.options;
        SavedContest {
            id: self.id.clone(),
            started: self.started,
            saved_at: now,
            people: self.people.iter().map(member).collect(),
            sides: self.sides.iter().map(side).collect(),
            rounds: self
                .rounds
                .iter()
                .map(|r| self.save_round(r, library))
                .collect(),
            completed: self.completed,
            options: SavedOptions {
                modes: codes(&options.modes),
                duel_share: options.duel_share,
                jokers: options.jokers,
                handicap: options.handicap,
                drawn_pairs: options.drawn_pairs,
                aborted_counts: options.aborted_counts,
                points_by_score: options.points_by_score,
                medley_tagged: options.medley_tagged,
                choose_singers: options.choose_singers,
                difficulty: options.difficulty.clone(),
                source: match &options.source {
                    Source::All => SavedSource::All,
                    Source::Folder(name) => SavedSource::Folder(name.clone()),
                    Source::Playlist { name, .. } => SavedSource::Playlist(name.clone()),
                },
            },
            deck: SavedDeck {
                played: named_set(&self.deck.played, library),
                broken: named_set(&self.deck.broken, library),
            },
            seed: self.seed,
            rng: self.rng.0,
            end: self.end,
            plan,
        }
    }

    fn save_round(&self, round: &Round, library: &[SongIndexEntry]) -> SavedRound {
        let seat = |seat: &Seat| SavedSeat {
            side: seat.side,
            singer: seat.singer,
        };
        let verdict = |verdict: &Verdict| SavedVerdict {
            winners: verdict.winners.clone(),
            ranks: verdict.ranks.clone(),
            scores: verdict.scores.clone(),
            marks: verdict.marks.clone(),
            strengths: verdict.strengths.clone(),
            unchanged: verdict.unchanged,
        };
        SavedRound {
            mode: match round.stake {
                Stake::AnyField => String::new(),
                _ => round.mode.code().to_string(),
            },
            seats: round.seats.iter().map(seat).collect(),
            songs: SavedSongs {
                drawn: named(&round.songs.drawn, library),
                surprises: named(&round.songs.surprises, library),
                offered: named_set(&round.songs.offered, library),
            },
            jokers: round.jokers,
            choice: save_choice(round.choice, &self.choices),
            drawn_from: save_choice(round.drawn_from, &self.choices),
            verdict: round.verdict.as_ref().map(verdict),
            points: round
                .outcomes
                .iter()
                .map(|outcome| outcome.points)
                .collect(),
            attempt: round.attempt,
            decides: match round.stake {
                Stake::Field(at) | Stake::Duel(at) | Stake::Group(at) => Some(at),
                Stake::Points | Stake::AnyField | Stake::Board => None,
            },
        }
    }

    fn from_saved(
        saved: SavedContest,
        library: &[SongIndexEntry],
        finder: &SongFinder<'_>,
        playlists: Vec<(String, Vec<usize>)>,
    ) -> Self {
        let kind = saved.kind();
        let mut options = find_options(saved.options, library, &playlists);
        options.groups = matches!(saved.plan, SavedPlan::Groups(_));
        let tagged = options.medley_tagged;
        let medley_songs = options.source.medley_pool(library, None, tagged).len();
        let places = |songs: &[SavedSong]| -> Vec<usize> {
            songs.iter().filter_map(|song| finder.find(song)).collect()
        };
        let member = |member: SavedMember| Member {
            holders: member.holders,
            presence: member.presence,
            sung: member.sung,
            head_start: member.head_start,
            average: None,
        };
        let side = |side: SavedSide| Side {
            name: side.name,
            members: side.members,
            jokers: side.jokers,
        };
        let mut core = Self {
            kind,
            id: saved.id,
            started: saved.started,
            people: saved.people.into_iter().map(member).collect(),
            sides: saved.sides.into_iter().map(side).collect(),
            rounds: Vec::new(),
            completed: saved.completed,
            options,
            choices: Vec::new(),
            end: saved.end,
            presentation_ms: 0.0,
            medley_songs,
            deck: Deck {
                played: places(&saved.deck.played).into_iter().collect(),
                broken: places(&saved.deck.broken).into_iter().collect(),
            },
            seed: saved.seed,
            rng: Lcg(saved.rng),
            revision: 0,
        };
        core.offer_choices(library, playlists);
        let rounds = saved.rounds.into_iter();
        core.rounds = rounds
            .map(|round| core.find_round(round, &places))
            .collect();
        // Older versions reset the deck on exhaustion. The completed rounds
        // still identify every song sung, including hidden medley tracks.
        let sung = core
            .rounds
            .iter()
            .take(core.completed)
            .flat_map(|r| r.songs.all());
        core.deck.play(sung);
        for round in core.rounds.iter_mut().skip(core.completed) {
            round.songs.drawn.retain(|i| !core.deck.played.contains(i));
            round
                .songs
                .surprises
                .retain(|i| !core.deck.played.contains(i));
        }
        // A medley is complete with fewer songs if there are no others.
        let source = &core.options.source;
        let pool = source.medley_pool(library, None, tagged);
        for number in core.completed..core.rounds.len() {
            let round = &core.rounds[number];
            if round.mode.medley().is_some() && !round.songs.drawn.is_empty() {
                let beside = core.songs_beside(number);
                let available =
                    |i: &usize| !beside.contains(i) && round.songs.available(&core.deck, i);
                core.rounds[number].songs.has_others = pool.iter().any(available);
            }
        }
        core
    }

    fn find_round(&self, saved: SavedRound, places: &dyn Fn(&[SavedSong]) -> Vec<usize>) -> Round {
        let seat = |seat: SavedSeat| Seat {
            side: seat.side,
            singer: seat.singer,
        };
        let mode = Mode::from_code(&saved.mode).unwrap_or_default();
        let seats = saved.seats.into_iter().map(seat).collect();
        let mut round = Round::new(mode, seats, saved.jokers);
        round.stake = match (self.kind, saved.decides) {
            (ContestKind::TicTacToe, Some(at)) => Stake::Field(at),
            (ContestKind::TicTacToe, None) if saved.mode.is_empty() => Stake::AnyField,
            (ContestKind::TicTacToe, None) => Stake::Board,
            (ContestKind::Tournament, Some(at)) if self.options.groups => Stake::Group(at),
            (ContestKind::Tournament, Some(at)) => Stake::Duel(at),
            _ => Stake::Points,
        };
        round.choice = find_choice(&saved.choice, &self.choices);
        round.drawn_from = find_choice(&saved.drawn_from, &self.choices);
        round.attempt = saved.attempt;
        round.songs = Songs {
            drawn: places(&saved.songs.drawn),
            surprises: places(&saved.songs.surprises),
            offered: places(&saved.songs.offered).into_iter().collect(),
            has_others: false,
        };
        // Older versions allowed browsing another shelf without redrawing.
        if round.song().is_some() && self.is_challenge() {
            round.choice = round.drawn_from;
        }
        round.songs.offered.extend(&round.songs.drawn);
        let verdict = saved.verdict.map(|verdict| Verdict {
            mode,
            winners: verdict.winners,
            ranks: verdict.ranks,
            scores: verdict.scores,
            marks: verdict.marks,
            strengths: verdict.strengths,
            unchanged: verdict.unchanged,
        });
        if let Some(verdict) = &verdict {
            round.outcomes = self.outcomes(verdict);
            // What stood in the table stays, also if a later version counts in another way.
            for (outcome, points) in round.outcomes.iter_mut().zip(saved.points) {
                outcome.points = points;
            }
        }
        round.verdict = verdict;
        round
    }
}

/// The options with the source as it is today. All songs if it is gone.
fn find_options(
    saved: SavedOptions,
    library: &[SongIndexEntry],
    playlists: &[(String, Vec<usize>)],
) -> Options {
    let source = match saved.source {
        SavedSource::All => None,
        SavedSource::Folder(name) => Some(Source::Folder(name)),
        SavedSource::Playlist(name) => {
            let list = playlists.iter().find(|(other, _)| *other == name);
            list.map(|(_, songs)| Source::Playlist {
                name,
                songs: songs.clone(),
            })
        }
    };
    let source = source.filter(|source| !source.pool(library, None).is_empty());
    Options {
        modes: known_modes(&saved.modes),
        duel_share: saved.duel_share,
        jokers: saved.jokers,
        handicap: saved.handicap,
        drawn_pairs: saved.drawn_pairs,
        aborted_counts: saved.aborted_counts,
        points_by_score: saved.points_by_score,
        medley_tagged: saved.medley_tagged,
        choose_singers: saved.choose_singers,
        difficulty: saved.difficulty,
        source: source.unwrap_or_default(),
        ..Options::default()
    }
}

impl Game {
    /// Everything that the contest needs to go on another day. `now` is in seconds since 1970.
    pub fn to_saved(&self, library: &[SongIndexEntry], now: i64) -> SavedContest {
        let plan = match self {
            Self::Challenge(challenge) => {
                let table = SavedTable {
                    at_once: challenge.at_once(),
                    bag: codes(challenge.bag()),
                };
                match challenge.kind() {
                    ContestKind::League => SavedPlan::League(table),
                    _ => SavedPlan::Single(table),
                }
            }
            Self::Teams(_) => SavedPlan::Teams,
            Self::Groups(groups) => SavedPlan::Groups(SavedGroups {
                at_once: groups.at_once(),
                groups: groups.groups().to_vec(),
                bag: codes(groups.bag()),
            }),
            Self::TicTacToe(board) => {
                let rules = board.options.board;
                let field = |field: &Field| SavedField {
                    mode: field.mode.code().to_string(),
                    owner: field.owner,
                    plain: field.plain,
                };
                SavedPlan::TicTacToe(SavedBoard {
                    size: rules.size,
                    fields: board.fields().iter().map(field).collect(),
                    turn: board.turn(),
                    hidden_modes: rules.hidden_modes,
                })
            }
            Self::Tournament(bracket) => {
                let rules = bracket.options.bracket;
                SavedPlan::Tournament(SavedBracket {
                    slots: bracket.slots().to_vec(),
                    consolation_slots: bracket.consolation_slots().to_vec(),
                    duels: bracket.duels().to_vec(),
                    third_place: rules.third_place,
                    best_of_three: rules.best_of_three,
                    consolation: rules.consolation,
                    bag: codes(bracket.bag()),
                })
            }
        };
        self.core().to_saved(plan, library, now)
    }

    /// The contest of a file, with the songs of now. A drawn song that is gone can be drawn
    /// again for nothing, and a source that is gone gives way to all songs. The averages for
    /// the handicap are not known yet. None if its board or bracket makes no sense.
    pub fn from_saved(
        saved: SavedContest,
        library: &[SongIndexEntry],
        finder: &SongFinder<'_>,
        playlists: Vec<(String, Vec<usize>)>,
    ) -> Option<Self> {
        if matches!(saved.plan, SavedPlan::Groups(_)) {
            use rsing_library::saved_states::Keep;
            saved.check().ok()?;
        }
        let plan = saved.plan.clone();
        let mut core = Core::from_saved(saved, library, finder, playlists);
        Some(match plan {
            SavedPlan::Single(table) | SavedPlan::League(table) => {
                Challenge::with_core(core, table.at_once, known_modes(&table.bag)).into()
            }
            SavedPlan::Teams => Party::with_core(core).into(),
            SavedPlan::Groups(plan) => {
                let bag = known_modes(&plan.bag);
                Groups::with_core(core, plan.at_once, plan.groups, bag)?.into()
            }
            SavedPlan::TicTacToe(board) => {
                core.options.board = BoardRules {
                    size: board.size,
                    hidden_modes: board.hidden_modes,
                };
                let field = |field: SavedField| Field {
                    mode: Mode::from_code(&field.mode).unwrap_or_default(),
                    owner: field.owner,
                    plain: field.plain,
                };
                let fields = board.fields.into_iter().map(field).collect();
                Board::with_core(core, fields, board.turn)?.into()
            }
            SavedPlan::Tournament(bracket) => {
                core.options.bracket = BracketRules {
                    third_place: bracket.third_place,
                    best_of_three: bracket.best_of_three,
                    consolation: bracket.consolation,
                };
                let slots = [bracket.slots, bracket.consolation_slots];
                let bag = known_modes(&bracket.bag);
                Bracket::with_core(core, slots, bracket.duels, bag)?.into()
            }
        })
    }
}

#[cfg(test)]
#[path = "saved_tests.rs"]
mod tests;
