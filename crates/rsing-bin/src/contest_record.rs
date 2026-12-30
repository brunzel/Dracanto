//! What the statistics get of a song, and of the contest that it belongs to.
//!
//! Two questions are answered apart from each other. Whether the scores of a round count as
//! records depends on what was sung: a whole song with the usual points. What the contest gets
//! of the round depends on the rule of its mode, and it gets that in every case.

use super::stats::{part_number, Recording};
use super::*;
use rsing_library::stats::{self as data, worker::Write, Holder, Person};
use rsing_library::stats::{ContestPlace, ContestRound, ContestSinger, ContestStart};
use rsing_library::stats::{ContestState, ContestStatus};
use rsing_library::ContestKind;
use rsing_ui::contest::Game;
use rsing_ui::rules::{Verdict, Versus};

/// The contest that is running, as the statistics know it.
pub(super) struct RecordedContest {
    /// Stays the same from its first round to its last one.
    pub id: String,
    pub started: i64,
    /// The statistics have heard of it.
    told: bool,
    /// The number of the next round that they get.
    next: usize,
    /// They know how it has ended.
    closed: bool,
}

impl RecordedContest {
    fn new() -> Self {
        Self {
            id: data::new_id(),
            started: data::now(),
            told: false,
            next: 0,
            closed: false,
        }
    }
}

/// The round that has just got its result.
struct Sung<'a> {
    /// Its place in the list of all rounds that were started.
    number: usize,
    verdict: &'a Verdict,
    /// Who has sung, by the place in the contest; one for each microphone.
    singers: Vec<usize>,
    /// What each of them got for the table.
    awards: Vec<usize>,
    category: String,
    jokers: Option<usize>,
}

// What the statistics have to know of a contest. Only these functions ask its kind.

/// Rounds altogether.
fn planned(game: &Game) -> Option<usize> {
    Some(match game {
        Game::Challenge(challenge) => challenge.rounds.len(),
        Game::Teams(party) => party.rounds.len(),
    })
}

/// How many teams there are; none if everybody sings alone.
fn team_count(game: &Game) -> usize {
    match game {
        Game::Challenge(_) => 0,
        Game::Teams(party) => party.teams.len(),
    }
}

/// The team that a place belongs to.
fn team_of(game: &Game, place: usize) -> Option<usize> {
    match game {
        Game::Challenge(_) => None,
        Game::Teams(party) => {
            let mut teams = party.teams.iter();
            teams.position(|team| team.members.contains(&place))
        }
    }
}

fn last_round(game: &Game) -> Option<Sung<'_>> {
    match game {
        Game::Challenge(challenge) => {
            let number = challenge.completed.checked_sub(1)?;
            let round = challenge.rounds.get(number)?;
            let verdict = round.verdict.as_ref()?;
            let duels = (0..2).map(|seat| duels(game, verdict, seat));
            Some(Sung {
                number,
                verdict,
                singers: round.players.to_vec(),
                awards: duels.map(|[won, drawn, _]| 2 * won + drawn).collect(),
                category: challenge.chosen_name(number).into(),
                jokers: Some(round.jokers),
            })
        }
        Game::Teams(party) => {
            let number = party.completed.checked_sub(1)?;
            let round = party.rounds.get(number)?;
            Some(Sung {
                number,
                verdict: round.verdict.as_ref()?,
                singers: round.singers.clone(),
                awards: round.points.clone(),
                category: String::new(),
                jokers: None,
            })
        }
    }
}

/// The final rank of every place and of every team.
fn ranks(game: &Game) -> (Vec<usize>, Vec<usize>) {
    match game {
        Game::Challenge(challenge) => {
            let places = 0..challenge.standings.len();
            (places.map(|i| challenge.rank(i)).collect(), Vec::new())
        }
        Game::Teams(party) => {
            let teams: Vec<_> = (0..party.teams.len()).map(|i| party.rank(i)).collect();
            let places = 0..party.names.len();
            let of = |place| teams[team_of(game, place).unwrap_or_default()];
            (places.map(of).collect(), teams)
        }
    }
}

/// How many of the others a singer has beaten, how many drew, and to how many it was lost.
fn duels(game: &Game, verdict: &Verdict, seat: usize) -> [usize; 3] {
    let by_score = game.options().points_by_score;
    let others = (0..verdict.scores.len()).filter(|other| *other != seat);
    let mut found = [0; 3];
    for other in others {
        // A single point decides.
        let at = match verdict.versus(seat, other, 0, by_score) {
            Versus::Beats => 0,
            Versus::Draw => 1,
            Versus::Loses | Versus::Neither => 2,
        };
        found[at] += 1;
    }
    found
}

/// The round that has just ended, as it stands in the table.
pub(super) fn contest_round(game: &Game, contest: &str) -> Option<ContestRound> {
    let sung = last_round(game)?;
    let verdict = sung.verdict;
    let singer = |(seat, (&place, &award)): (usize, (&usize, &usize))| {
        let [beaten, drawn, lost] = duels(game, verdict, seat);
        let points = verdict.scores[seat];
        ContestSinger {
            place,
            points,
            marks: verdict.marks.as_ref().map(|marks| marks[seat]),
            beaten,
            drawn,
            lost,
            award,
            difference: verdict.scores.iter().map(|other| points - other).sum(),
        }
    };
    let singers = sung.singers.iter().zip(&sung.awards).enumerate();
    Some(ContestRound {
        contest: contest.into(),
        number: sung.number,
        mode: verdict.mode.code().into(),
        category: sung.category,
        stage: None,
        jokers: sung.jokers,
        ended: data::now(),
        singers: singers.map(singer).collect(),
    })
}

impl App {
    /// A contest has begun.
    pub(super) fn record_contest_start(&mut self) {
        self.statistics.contest = Some(RecordedContest::new());
        self.tell_contest();
    }

    /// Tell the statistics who takes part, if they do not know it yet: the contest may have
    /// begun while nothing was recorded.
    fn tell_contest(&mut self) {
        if self.statistics.worker.is_none() || self.statistics.suspended {
            return;
        }
        let (Some(game), Some(contest)) = (&self.contest.game, &mut self.statistics.contest) else {
            return;
        };
        if std::mem::replace(&mut contest.told, true) {
            return;
        }
        let place = |(place, person): (usize, &Person)| ContestPlace {
            team: team_of(game, place),
            holders: vec![Holder {
                since: 0,
                person: person.clone(),
            }],
        };
        let start = ContestStart {
            id: contest.id.clone(),
            kind: game.kind(),
            started: contest.started,
            planned: planned(game),
            teams: vec![String::new(); team_count(game)],
            places: self.contest.people.iter().enumerate().map(place).collect(),
        };
        self.statistics.write(Write::Contest(Box::new(start)));
    }

    /// Somebody leaves the contest, or the program ends.
    pub(super) fn record_contest_end(&mut self) {
        self.record_contest_winner();
        self.close_contest(ContestStatus::Aborted);
        self.statistics.contest = None;
    }

    /// The winner is known as soon as the last round has its result.
    fn record_contest_winner(&mut self) {
        if self.contest.game.as_ref().is_some_and(Game::finished) {
            self.close_contest(ContestStatus::Completed);
        }
    }

    fn close_contest(&mut self, status: ContestStatus) {
        let (Some(game), Some(contest)) = (&self.contest.game, &mut self.statistics.contest) else {
            return;
        };
        if !contest.told || std::mem::replace(&mut contest.closed, true) {
            return;
        }
        let (ranks, team_ranks) = match status {
            ContestStatus::Completed => ranks(game),
            _ => Default::default(),
        };
        let state = ContestState {
            contest: contest.id.clone(),
            status,
            at: data::now(),
            ranks,
            team_ranks,
        };
        self.statistics.write(Write::ContestState(state));
    }

    /// A medley leaves no scores, only what the contest gets of it.
    pub(super) fn record_medley_round(&mut self) {
        self.tell_contest();
        let recorded = self.statistics.worker.is_some() && !self.statistics.suspended;
        if let Some(round) = self.sung_round().filter(|_| recorded) {
            self.statistics.write(Write::ContestRound(Box::new(round)));
        }
        self.record_contest_winner();
    }

    /// Who sings the round, one for each microphone.
    fn contest_singers(&self) -> Option<Vec<Person>> {
        let game = self.contest.game.as_ref().filter(|game| !game.finished())?;
        let singers = game.singers().iter();
        Some(singers.map(|&i| self.contest.people[i].clone()).collect())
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
        self.tell_contest();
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
        self.statistics.song_records.clear();
        let Some(recording) = &session.recording else {
            return;
        };
        let changed = recording.changed || recording.initial != session.engine.difficulties();
        let completed = status == "completed";
        if completed && !self.in_contest() && !changed {
            self.statistics.request_records(recording);
            self.request_top_list(&recording.id);
        }
        let usual = !completed || self.counts_as_record();
        let scores = session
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
        let contest = self.statistics.contest.as_mut().filter(|c| c.told)?;
        let round = contest_round(self.contest.game.as_ref()?, &contest.id)?;
        let new = round.number >= contest.next;
        contest.next = round.number + 1;
        new.then_some(round)
    }

    /// Whether the scores of the song that has just ended are those of a whole normal song.
    /// A mode that changes them gives no record.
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
