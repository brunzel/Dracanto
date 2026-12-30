//! What the statistics know of one contest and of one singer in all of them. Old Challenges
//! and the contests of today have one shape here, see `contest_views.sql`.
use super::store::Store;
use super::*;
use crate::ContestKind;
use rusqlite::{params, OptionalExtension, Row};

/// A contest with its table and its rounds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContestPast {
    pub id: String,
    pub kind: ContestKind,
    pub status: ContestStatus,
    pub started: i64,
    /// When it ended or was last played. None while it runs.
    pub ended: Option<i64>,
    pub planned: Option<usize>,
    /// Empty if everybody sang alone.
    pub teams: Vec<TeamPast>,
    /// The rows of the table, in the order of the contest and not of the points.
    pub places: Vec<PlacePast>,
    pub rounds: Vec<RoundPast>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TeamPast {
    /// Empty if the team is called by its number.
    pub name: String,
    /// None as long as nobody has won.
    pub rank: Option<usize>,
    /// The sums over its places.
    pub points: usize,
    pub difference: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlacePast {
    pub team: Option<usize>,
    pub rank: Option<usize>,
    /// Who had the place, one after the other. The last one has it now or had it at the end.
    pub holders: Vec<HeldPlace>,
    pub played: usize,
    pub beaten: usize,
    pub drawn: usize,
    pub lost: usize,
    pub points: usize,
    pub difference: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeldPlace {
    /// As in [`Subject::singer`].
    pub singer: String,
    pub name: String,
    /// The number of the first round with this person, and of the first one without.
    pub since: usize,
    pub until: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoundPast {
    pub number: usize,
    /// None for a medley.
    pub song: Option<SongPlayed>,
    /// Code of the mode.
    pub mode: String,
    pub category: String,
    /// None in a contest with a table.
    pub stage: Option<RoundStage>,
    /// Jokers that were left. Old Challenges do not know them.
    pub jokers: Option<usize>,
    pub ended: i64,
    /// Without those whose results were deleted.
    pub singers: Vec<SingerPast>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SongPlayed {
    /// The round in the history, for [`Query::attempt`].
    pub attempt: String,
    pub key: String,
    pub title: String,
    pub artist: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SingerPast {
    /// The microphone.
    pub slot: usize,
    /// The row of the table that the points went to.
    pub place: usize,
    /// Who sang, as in [`Subject::singer`].
    pub singer: String,
    pub name: String,
    /// What was sung. A medley has no scores.
    pub score: Option<i64>,
    /// The points by the rule of the mode, and what it counts.
    pub points: i64,
    pub marks: Option<u32>,
    pub beaten: usize,
    pub drawn: usize,
    pub lost: usize,
    pub award: usize,
    pub difference: i64,
}

/// How a singer has done in one kind of contest. Only contests with a song of theirs count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KindPast {
    pub kind: ContestKind,
    pub contests: usize,
    /// Those that were played to the end.
    pub finished: usize,
    /// How often each place was reached at the end, from the first on. Whoever has given
    /// their place to somebody else has reached none.
    pub places: Vec<usize>,
    /// First places that somebody else has as well.
    pub shared: usize,
    pub beaten: usize,
    pub drawn: usize,
    pub lost: usize,
}

impl KindPast {
    pub fn wins(&self) -> usize {
        self.places.first().copied().unwrap_or(0)
    }
}

fn status(code: String) -> ContestStatus {
    ContestStatus::from_code(&code).unwrap_or(ContestStatus::Aborted)
}

impl Store {
    /// Everything about one contest. None if there is none, or if a later version has
    /// written a kind that this one does not know.
    pub fn contest_past(&self, id: &str) -> Result<Option<ContestPast>> {
        self.limited(|| self.read_contest(id).map_err(|e| e.to_string()))
    }

    fn read_contest(&self, id: &str) -> rusqlite::Result<Option<ContestPast>> {
        let contest = self
            .db
            .query_row(
                "SELECT kind,status,started,ended,planned FROM every_contest WHERE id=?1",
                [id],
                |r| {
                    let kind = ContestKind::from_code(&r.get::<_, String>(0)?);
                    let contest = |kind| -> rusqlite::Result<ContestPast> {
                        Ok(ContestPast {
                            id: id.into(),
                            kind,
                            status: status(r.get(1)?),
                            started: r.get(2)?,
                            ended: r.get(3)?,
                            planned: r.get(4)?,
                            teams: Vec::new(),
                            places: Vec::new(),
                            rounds: Vec::new(),
                        })
                    };
                    kind.map(contest).transpose()
                },
            )
            .optional()?;
        let Some(mut contest) = contest.flatten() else {
            return Ok(None);
        };
        contest.teams = self.rows(
            "SELECT name,rank FROM contest_teams WHERE contest=?1 ORDER BY team",
            id,
            |r| {
                Ok(TeamPast {
                    name: r.get(0)?,
                    rank: r.get(1)?,
                    ..Default::default()
                })
            },
        )?;
        contest.places = self.rows(
            "SELECT team,rank FROM (SELECT place,team,rank FROM contest_places WHERE contest=?1
              UNION ALL SELECT slot,NULL,rank FROM tournament_players WHERE tournament=?1)
             ORDER BY place",
            id,
            |r| {
                Ok(PlacePast {
                    team: r.get(0)?,
                    rank: r.get(1)?,
                    ..Default::default()
                })
            },
        )?;
        let holders = self.rows(
            "SELECT place,player,name,since,until FROM known_contest_people WHERE contest=?1
             UNION ALL SELECT slot,player,name,0,NULL FROM known_tournament_players WHERE tournament=?1
             ORDER BY place,since",
            id,
            |r| {
                let held = HeldPlace {
                    singer: r.get(1)?,
                    name: r.get(2)?,
                    since: r.get(3)?,
                    until: r.get(4)?,
                };
                Ok((r.get::<_, usize>(0)?, held))
            },
        )?;
        for (place, held) in holders {
            if let Some(place) = contest.places.get_mut(place) {
                place.holders.push(held);
            }
        }
        contest.rounds = self.rounds(id)?;
        for singer in contest.rounds.iter().flat_map(|round| &round.singers) {
            let Some(place) = contest.places.get_mut(singer.place) else {
                continue;
            };
            place.played += 1;
            place.beaten += singer.beaten;
            place.drawn += singer.drawn;
            place.lost += singer.lost;
            place.points += singer.award;
            place.difference += singer.difference;
            let team = place.team.and_then(|team| contest.teams.get_mut(team));
            if let Some(team) = team {
                team.points += singer.award;
                team.difference += singer.difference;
            }
        }
        Ok(Some(contest))
    }

    fn rounds(&self, contest: &str) -> rusqlite::Result<Vec<RoundPast>> {
        let turns = self.rows(
            "SELECT t.number,t.mode,t.category,t.stage,t.jokers,t.ended,a.id,a.song,a.title,a.artist,
              t.slot,t.place,t.player,t.name,t.score,t.points,t.marks,t.beaten,t.drawn,t.lost,t.award,t.difference
             FROM every_turn t LEFT JOIN attempts a ON a.id=t.attempt
             WHERE t.contest=?1 ORDER BY t.number,t.slot",
            contest,
            |r| {
                let attempt: Option<String> = r.get(6)?;
                let stage: Option<String> = r.get(3)?;
                let song = |attempt| -> rusqlite::Result<SongPlayed> {
                    Ok(SongPlayed {
                        attempt,
                        key: r.get(7)?,
                        title: r.get(8)?,
                        artist: r.get(9)?,
                    })
                };
                let round = RoundPast {
                    number: r.get(0)?,
                    song: attempt.map(song).transpose()?,
                    mode: r.get(1)?,
                    category: r.get(2)?,
                    stage: stage.as_deref().and_then(RoundStage::from_code),
                    jokers: r.get(4)?,
                    ended: r.get(5)?,
                    singers: Vec::new(),
                };
                let singer = SingerPast {
                    slot: r.get(10)?,
                    place: r.get(11)?,
                    singer: r.get(12)?,
                    name: r.get(13)?,
                    score: r.get(14)?,
                    points: r.get(15)?,
                    marks: r.get(16)?,
                    beaten: r.get(17)?,
                    drawn: r.get(18)?,
                    lost: r.get(19)?,
                    award: r.get(20)?,
                    difference: r.get(21)?,
                };
                Ok((round, singer))
            },
        )?;
        let mut rounds: Vec<RoundPast> = Vec::new();
        for (round, singer) in turns {
            if rounds.last().is_none_or(|last| last.number != round.number) {
                rounds.push(round);
            }
            rounds.last_mut().unwrap().singers.push(singer);
        }
        Ok(rounds)
    }

    /// How a singer has done in each kind of contest that they took part in.
    pub fn kinds_of(&self, singer: &str) -> Result<Vec<KindPast>> {
        self.limited(|| self.read_kinds(singer).map_err(|e| e.to_string()))
    }

    fn read_kinds(&self, singer: &str) -> rusqlite::Result<Vec<KindPast>> {
        let contests = self.rows(
            "SELECT c.kind,c.status,t.beaten,t.drawn,t.lost,min(p.rank),max(p.shared)
             FROM (SELECT contest,sum(counted*beaten) AS beaten,sum(counted*drawn) AS drawn,
               sum(counted*lost) AS lost FROM every_turn WHERE player=?1 GROUP BY contest) t
             JOIN every_contest c ON c.id=t.contest
             LEFT JOIN every_place p ON p.contest=t.contest AND p.player=?1
             GROUP BY t.contest",
            singer,
            |r| {
                let kind = ContestKind::from_code(&r.get::<_, String>(0)?);
                let finished = status(r.get(1)?) == ContestStatus::Completed;
                let duels: [usize; 3] = [r.get(2)?, r.get(3)?, r.get(4)?];
                let rank: Option<usize> = r.get(5)?;
                let shared = r.get::<_, Option<bool>>(6)?.unwrap_or(false);
                Ok((kind, rank.filter(|_| finished), shared, finished, duels))
            },
        )?;
        let past = |kind| {
            let mut past = KindPast {
                kind,
                contests: 0,
                finished: 0,
                places: Vec::new(),
                shared: 0,
                beaten: 0,
                drawn: 0,
                lost: 0,
            };
            let own = contests.iter().filter(|(of, ..)| *of == Some(kind));
            for &(_, rank, shared, finished, [beaten, drawn, lost]) in own {
                past.contests += 1;
                past.finished += usize::from(finished);
                if let Some(at) = rank.and_then(|rank| rank.checked_sub(1)) {
                    let known = past.places.len();
                    past.places.resize(known.max(at + 1), 0);
                    past.places[at] += 1;
                    past.shared += usize::from(at == 0 && shared);
                }
                past.beaten += beaten;
                past.drawn += drawn;
                past.lost += lost;
            }
            past
        };
        let all = ContestKind::ALL.into_iter().map(past);
        Ok(all.filter(|past| past.contests > 0).collect())
    }

    fn rows<T>(
        &self,
        sql: &str,
        of: &str,
        read: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
    ) -> rusqlite::Result<Vec<T>> {
        let mut statement = self.db.prepare(sql)?;
        let rows = statement.query_map(params![of], read)?;
        rows.collect()
    }
}
