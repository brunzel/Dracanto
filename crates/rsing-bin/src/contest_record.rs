//! What the statistics get of a song, and of the contest that it belongs to.
//!
//! Two questions are answered apart from each other. Whether the scores of a round count as
//! records depends on what was sung: a whole song with the usual points. What the contest gets
//! of the round depends on the rule of its mode, and it gets that in every case.

use super::stats::{part_number, Recording};
use super::*;
use rsing_library::stats::{self as data, worker::Write, ModeResult, Person, RoundResult};
use rsing_ui::challenge::Round;

/// A medley leaves no scores, so its round is not in the statistics.
fn recorded(round: &Round) -> bool {
    round.mode.medley().is_none()
}

impl App {
    /// The Challenge has begun. Teams leave only their rounds.
    pub(super) fn record_contest_start(&mut self) {
        let Some(challenge) = self.contest.challenge() else {
            return;
        };
        let rounds = challenge.rounds.iter().filter(|r| recorded(r)).count();
        if self.statistics.worker.is_none() || self.statistics.suspended || rounds == 0 {
            return;
        }
        let tournament = data::Tournament {
            id: data::new_id(),
            started: data::now(),
            rounds,
            players: self.contest.people.clone(),
        };
        self.statistics.write(Write::Tournament(tournament.clone()));
        self.statistics.tournament = Some(tournament);
    }

    /// Somebody leaves the contest, or the program ends.
    pub(super) fn record_contest_end(&mut self) {
        if let Some(tournament) = self.statistics.tournament.take() {
            self.statistics
                .write(Write::Leave(tournament.id, data::now()));
        }
    }

    /// A round without a record has ended. If it was the last one, the winner is known now.
    pub(super) fn record_medley_round(&mut self) {
        let challenge = self.contest.challenge().filter(|c| c.finished());
        let (Some(challenge), Some(tournament)) = (challenge, &self.statistics.tournament) else {
            return;
        };
        let ranks = (0..challenge.standings.len()).map(|i| challenge.rank(i));
        let write = Write::Ranks(tournament.id.clone(), ranks.collect());
        self.statistics.write(write);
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
        let challenge = self.contest.challenge().is_some();
        // A Challenge that began without the statistics goes on without them.
        if self.statistics.suspended || (challenge && self.statistics.tournament.is_none()) {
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
            mode: if challenge { "challenge" } else { "sing" }.into(),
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
            round: self.tournament_round().filter(|_| completed),
            by_mode: self.result_by_mode().filter(|_| completed),
            contest: None,
        };
        self.statistics.write(Write::Finish(Box::new(finish)));
    }

    /// Whether the scores of the song that has just ended are those of a whole normal song.
    /// A mode that changes them gives no record.
    pub(super) fn counts_as_record(&self) -> bool {
        let last = self.contest.last.as_ref().filter(|_| self.in_contest());
        last.is_none_or(|verdict| verdict.unchanged)
    }

    /// Who has won the round that has just ended by the rule of its mode. A normal duel of
    /// the Challenge says it with its scores.
    pub(super) fn result_by_mode(&self) -> Option<ModeResult> {
        let game = self.contest.game.as_ref()?;
        let verdict = self.contest.last.as_ref()?;
        let teams = game.kind() == rsing_library::ContestKind::Teams;
        if verdict.mode == rsing_ui::rules::Mode::Duel && verdict.unchanged && !teams {
            return None;
        }
        // The same winners as in the table.
        let won = if game.options().points_by_score {
            let best = verdict.scores.iter().max();
            let scores = verdict.scores.iter();
            scores.map(|score| Some(score) == best).collect()
        } else {
            verdict.winners.clone()
        };
        Some(ModeResult {
            contest: if teams { "party" } else { "challenge" }.into(),
            mode: verdict.mode.code().into(),
            points: verdict.scores.clone(),
            won,
            marks: verdict.marks.clone(),
        })
    }

    /// The round of a Challenge that has just ended, with the final ranks after the last one.
    fn tournament_round(&self) -> Option<RoundResult> {
        let tournament = self.statistics.tournament.as_ref()?;
        let challenge = self.contest.challenge()?;
        let at = challenge.completed.checked_sub(1)?;
        let round = challenge.rounds.get(at)?;
        let ranks = || (0..challenge.standings.len()).map(|i| challenge.rank(i));
        let last = !challenge.rounds[challenge.completed..].iter().any(recorded);
        Some(RoundResult {
            tournament: tournament.id.clone(),
            // The rounds before it that have a record.
            number: challenge.rounds[..at]
                .iter()
                .filter(|r| recorded(r))
                .count(),
            players: round.players,
            category: challenge.chosen_name(at).to_string(),
            jokers: challenge.options.jokers.saturating_sub(round.jokers),
            ranks: last.then(|| ranks().collect()),
        })
    }
}

fn level_names(levels: &[rsing_scoring::Difficulty]) -> Vec<String> {
    levels.iter().map(|level| level.as_str().into()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_ui::challenge::Challenge;
    use rsing_ui::contest::{Game, Options};
    use rsing_ui::party::Party;
    use rsing_ui::rules::{Mode, Verdict};

    #[test]
    fn a_record_and_the_part_of_the_contest_are_two_questions() {
        let names = || vec!["Ann".to_string(), "Ben".into()];
        let options = |mode| Options {
            modes: vec![mode],
            ..Default::default()
        };
        let challenge = |mode| -> Game {
            let challenge = Challenge::with_options(names(), 1, 0, options(mode), 9);
            challenge.unwrap().into()
        };
        let teams = |mode| -> Game {
            let teams = vec![vec![0], vec![1]];
            let party = Party::new(names(), teams, 2, 0, options(mode), 9);
            party.unwrap().into()
        };
        let mut app = App::from_library(
            Vec::new(),
            Default::default(),
            rsing_render::ThemeCatalog::from_dir(std::path::Path::new("/nonexistent")),
        );
        assert!(app.counts_as_record());
        assert_eq!(app.result_by_mode(), None);
        for (game, unchanged, by_mode) in [
            (challenge(Mode::Duel), true, None),
            // Cut short, a normal duel needs its result as well.
            (challenge(Mode::Duel), false, Some("challenge")),
            (challenge(Mode::Blind), true, Some("challenge")),
            (challenge(Mode::FirstTo5000), false, Some("challenge")),
            (teams(Mode::Duel), true, Some("party")),
            (teams(Mode::FirstTo5000), false, Some("party")),
        ] {
            let mode = game.mode().unwrap();
            let people = names().into_iter().map(Person::named).collect();
            app.contest.begin(game, people);
            app.contest.last = Some(Verdict {
                unchanged,
                ..Verdict::of_scores(mode, &[5_100, 4_000])
            });
            assert_eq!(app.counts_as_record(), unchanged, "{mode:?}");
            let part = app.result_by_mode();
            assert_eq!(part.as_ref().map(|p| p.contest.as_str()), by_mode);
            if let Some(part) = part {
                assert_eq!((part.mode.as_str(), part.won[0]), (mode.code(), true));
            }
            app.contest.end();
        }
    }
}
