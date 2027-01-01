//! What the statistics get of a song, and of the contest that it belongs to.
//!
//! Two questions are answered apart from each other. Whether the scores of a round count as
//! records depends on what was sung: a whole song with the usual points. What the contest gets
//! of the round depends on the rule of its mode, and it gets that in every case.

use super::stats::{part_number, Recording};
use super::*;
use rsing_library::saved_contests::SavedEnd;
use rsing_library::stats::{self as data, worker::Write, ContestPeople, Person, PlaceChange};
use rsing_library::stats::{ContestPlace, ContestRound, ContestSinger, ContestStart, RoundStage};
use rsing_library::stats::{ContestState, ContestStatus};
use rsing_library::ContestKind;
use rsing_ui::contest::{Game, Member, Outcome, Stake};

/// What the statistics know of the contest that is running.
#[derive(Default)]
pub(super) struct RecordedContest {
    /// Who took part when they heard of it last. None if they do not know the contest yet, or
    /// not that it goes on.
    told: Option<Told>,
    /// They know how it has ended.
    closed: bool,
}

struct Told {
    planned: Option<usize>,
    /// Who has which place now. Nobody has the place of somebody who has left.
    places: Vec<PlaceChange>,
}

impl Told {
    fn of(game: &Game) -> Self {
        let place = |(place, member): (usize, &Member)| PlaceChange {
            place,
            team: team_of(game, place),
            person: member.takes_part().then(|| member.person().clone()),
        };
        Self {
            planned: planned(game),
            places: game.core().people.iter().enumerate().map(place).collect(),
        }
    }
}

/// Rounds altogether. On a board and in a bracket nobody knows how many there will be.
fn planned(game: &Game) -> Option<usize> {
    let all = game.core().rounds.len();
    match game.kind() {
        ContestKind::Single | ContestKind::League | ContestKind::Teams => Some(all),
        ContestKind::TicTacToe | ContestKind::Tournament => None,
    }
}

fn has_teams(game: &Game) -> bool {
    game.kind().limits().teams.is_some()
}

/// The team that a place belongs to; none if everybody sings alone.
fn team_of(game: &Game, place: usize) -> Option<usize> {
    game.core().side_of(place).filter(|_| has_teams(game))
}

/// The final rank of every place and of every team. Nothing if nobody has won.
fn ranks(game: &Game) -> (Vec<usize>, Vec<usize>) {
    if game.leaders().is_empty() {
        return Default::default();
    }
    let sides = game.ranks();
    let places = 0..game.core().people.len();
    let rank = |place| sides.get(game.core().side_of(place)?).copied();
    let places = places.filter_map(rank).collect();
    let teams = has_teams(game).then_some(sides);
    (places, teams.unwrap_or_default())
}

/// Everybody who takes part or did so.
fn contest_start(game: &Game) -> ContestStart {
    let core = game.core();
    let place = |(place, member): (usize, &Member)| ContestPlace {
        team: team_of(game, place),
        holders: member.holders.clone(),
    };
    let teams = if has_teams(game) {
        core.sides.iter().map(|side| side.name.clone()).collect()
    } else {
        Vec::new()
    };
    ContestStart {
        id: core.id.clone(),
        kind: game.kind(),
        started: core.started,
        resume_at: Some(core.completed),
        planned: planned(game),
        teams,
        places: core.people.iter().enumerate().map(place).collect(),
    }
}

fn stage(game: &Game, stake: Stake) -> Option<RoundStage> {
    match stake {
        Stake::Points | Stake::AnyField => None,
        Stake::Field(at) => Some(RoundStage::Field(at)),
        Stake::Board => Some(RoundStage::Board),
        Stake::Group(at) => {
            let Game::Groups(groups) = game else {
                return None;
            };
            let group = groups.groups().get(at)?;
            Some(RoundStage::Group {
                phase: group.phase,
                number: group.number,
            })
        }
        Stake::Duel(at) => {
            let Game::Tournament(bracket) = game else {
                return None;
            };
            let duel = bracket.duels().get(at)?;
            Some(RoundStage::Duel {
                stage: duel.stage,
                consolation: duel.consolation,
            })
        }
    }
}

/// A round that has its result, as it stands in the table.
pub(super) fn contest_round(game: &Game, number: usize) -> Option<ContestRound> {
    let core = game.core();
    let round = core.rounds.get(number)?;
    let verdict = round.verdict.as_ref()?;
    let singers = round.singers().into_iter().zip(&round.outcomes);
    let singer = |(seat, (place, outcome)): (usize, (usize, &Outcome))| ContestSinger {
        place,
        points: verdict.scores[seat],
        marks: verdict.marks.as_ref().map(|marks| marks[seat]),
        beaten: outcome.beaten,
        drawn: outcome.drawn,
        lost: outcome.lost,
        award: outcome.points,
        difference: outcome.difference,
    };
    Some(ContestRound {
        contest: core.id.clone(),
        number,
        mode: verdict.mode.code().into(),
        category: core.chosen_name(number).into(),
        stage: stage(game, round.stake).map(RoundStage::code),
        jokers: core.is_challenge().then_some(round.jokers),
        ended: data::now(),
        singers: singers.enumerate().map(singer).collect(),
    })
}

impl App {
    /// A contest has begun, or it goes on after a pause.
    pub(super) fn record_contest_start(&mut self) {
        self.statistics.contest = Some(RecordedContest::default());
        self.tell_contest();
        self.keep_contest();
    }

    /// Tell the statistics who takes part, if they do not know it yet. The contest may have
    /// begun while nothing was recorded, and people come and go between the rounds. So this is
    /// asked before every round, and before the end.
    pub(super) fn tell_contest(&mut self) {
        let suspended = self.statistics.worker.is_none() || self.statistics.suspended;
        let (Some(game), Some(contest)) = (&self.contest.game, &mut self.statistics.contest) else {
            return;
        };
        let (core, now) = (game.core(), Told::of(game));
        let mut writes = Vec::new();
        // All holders are told at the start, but not that somebody has left since then.
        let left = |change: &&PlaceChange| change.person.is_none();
        let changed: Vec<_> = match &contest.told {
            Some(told) => {
                let new = |change: &&PlaceChange| !told.places.contains(change);
                now.places.iter().filter(new).cloned().collect()
            }
            None if suspended => return,
            None => {
                writes.push(Write::Contest(Box::new(contest_start(game))));
                now.places.iter().filter(left).cloned().collect()
            }
        };
        let told = contest.told.as_ref();
        if !changed.is_empty() || told.is_some_and(|told| told.planned != now.planned) {
            writes.push(Write::ContestPeople(ContestPeople {
                contest: core.id.clone(),
                since: core.completed,
                planned: now.planned,
                places: changed,
            }));
        }
        contest.told = Some(now);
        for write in writes {
            self.statistics.write(write);
        }
    }

    /// Somebody leaves the contest, or the program ends.
    pub(super) fn record_contest_end(&mut self) {
        self.record_contest_winner();
        let finished = self.contest.game.as_ref().is_some_and(Game::finished);
        let can_resume = self.saved_states.keeper.owns_files();
        self.close_contest(if finished || !can_resume {
            ContestStatus::Aborted
        } else {
            ContestStatus::Paused
        });
        self.statistics.contest = None;
    }

    /// The winner is known as soon as the last round has its result. A contest that somebody has
    /// ended before that has none.
    pub(super) fn record_contest_winner(&mut self) {
        let end = self.contest.game.as_ref().and_then(|game| game.core().end);
        if end == Some(SavedEnd::Complete) {
            self.close_contest(ContestStatus::Completed);
        }
    }

    fn close_contest(&mut self, status: ContestStatus) {
        let known = |contest: &&mut RecordedContest| contest.told.is_some() && !contest.closed;
        let Some(contest) = self.statistics.contest.as_mut().filter(known) else {
            return;
        };
        contest.closed = true;
        self.tell_contest();
        let Some(game) = &self.contest.game else {
            return;
        };
        let (ranks, team_ranks) = match status {
            ContestStatus::Completed => ranks(game),
            _ => Default::default(),
        };
        let state = ContestState {
            contest: game.core().id.clone(),
            status,
            at: data::now(),
            ranks,
            team_ranks,
        };
        self.statistics.write(Write::ContestState(state));
    }

    /// A medley leaves no scores, only what the contest gets of it.
    pub(super) fn record_medley_round(&mut self) {
        let recorded = self.statistics.worker.is_some() && !self.statistics.suspended;
        if let Some(round) = self.sung_round().filter(|_| recorded) {
            self.statistics.write(Write::ContestRound(Box::new(round)));
        }
        self.record_contest_winner();
    }

    /// Who sings the round, one for each microphone.
    fn contest_singers(&self) -> Option<Vec<Person>> {
        let game = self.contest.game.as_ref().filter(|game| !game.finished())?;
        let person = |place: usize| game.core().people[place].person().clone();
        Some(game.singers().into_iter().map(person).collect())
    }

    pub(super) fn record_start(
        &mut self,
        song: &rsing_format::Song,
        category: &str,
        engine: &rsing_ui::GameplayEngine,
    ) -> Option<Recording> {
        if self.statistics.suspended {
            return None;
        }
        self.statistics.worker.as_ref()?;
        let players = self.contest_singers();
        let players = players.unwrap_or_else(|| self.statistics.roster.clone());
        let id = data::new_id();
        let difficulties = engine.difficulties();
        let part = |player| part_number(engine.part(player));
        self.statistics.write(Write::Start(Box::new(data::Start {
            id: id.clone(),
            song: song.clone(),
            category: category.into(),
            players,
            difficulties: level_names(difficulties),
            parts: (0..engine.num_players).map(part).collect(),
            mode: attempt_mode(self.contest.game.as_ref().map(Game::kind)).into(),
            started: data::now(),
        })));
        Some(Recording {
            id,
            // Other rules than the usual ones: no record and no ranking.
            changed: !engine.ranked(),
            initial: difficulties.to_vec(),
        })
    }

    pub(super) fn record_finish(&mut self, session: &GameplaySession, status: &str) {
        let Some(recording) = &session.recording else {
            return;
        };
        let changed = recording.changed || recording.initial != session.engine.difficulties();
        let completed = status == "completed";
        let usual = !completed || self.counts_as_record();
        let scores: Vec<_> = session
            .engine
            .results(&session.voices)
            .iter()
            .zip(&session.engine.uncounted)
            .map(|(r, &uncounted)| data::Score {
                counted: !uncounted && usual,
                score: r.score,
                hit: r.hit_count,
                scored: r.scored_count,
                streak: r.longest_streak,
            })
            .collect();
        // Ask only about an attempt that contributes to the song leaderboard.
        // The contest standings have their own rules and always get the verdict.
        if completed
            && !changed
            && scores
                .iter()
                .any(|s| s.counted && s.score >= data::MIN_SONG_SCORE)
        {
            self.request_top_list(&recording.id);
        }
        let finish = data::Finish {
            id: recording.id.clone(),
            ended: data::now(),
            status: status.into(),
            difficulties: level_names(session.engine.difficulties()),
            changed,
            scores,
            contest: if completed { self.sung_round() } else { None },
        };
        self.statistics.write(Write::Finish(Box::new(finish)));
        self.record_contest_winner();
    }

    /// What the contest gets of the round that has just ended, once for each round.
    fn sung_round(&mut self) -> Option<ContestRound> {
        let number = self.contest.recorded.take()?;
        let known = |contest: &RecordedContest| contest.told.is_some();
        self.statistics.contest.as_ref().filter(|c| known(c))?;
        contest_round(self.contest.game.as_ref()?, number)
    }

    /// Whether the completed round allows individual song records.
    pub(super) fn counts_as_record(&self) -> bool {
        let last = self.contest.last.as_ref().filter(|_| self.in_contest());
        last.is_none_or(|verdict| verdict.unchanged)
    }
}

/// All kinds but Teams are a Challenge for the list of the songs that were sung: older
/// versions know no other names. The contest itself knows its kind.
fn attempt_mode(kind: Option<ContestKind>) -> &'static str {
    match kind {
        None | Some(ContestKind::Teams) => "sing",
        Some(_) => "challenge",
    }
}

fn level_names(levels: &[rsing_scoring::Difficulty]) -> Vec<String> {
    levels.iter().map(|level| level.as_str().into()).collect()
}

#[cfg(test)]
#[path = "contest_record_tests.rs"]
mod tests;
