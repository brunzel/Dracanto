//! The tables of the contests: writing them, and keeping them in order.
//!
//! Nothing here uses `REPLACE`. It would delete the old row, and with it by the cascade
//! everything that belongs to it.
use super::store::{ensure_person, is_deleted, sql, Store, Written};
use super::*;
use rusqlite::{params, Connection, OptionalExtension};

/// The tables, see the file.
pub(super) const TABLES: &str = include_str!("contests.sql");

/// When a contest without an end was last played.
const LAST_PLAYED: &str =
    "coalesce((SELECT max(ended) FROM contest_rounds r WHERE r.contest=contests.id),started)";

/// What belongs to a file that is opened: contests that were cut off are paused, and what
/// Dracanto 1.4.2 has left after deleting results goes away. That version knows only
/// `performances` and `more_performances`, so the outcome of a deleted singer still stands
/// there. Medleys have no attempt and stay.
pub(super) fn open(tx: &Connection) -> rusqlite::Result<()> {
    tx.execute(
        &format!(
            "UPDATE contests SET status='paused',ended={LAST_PLAYED} WHERE status='in_progress'"
        ),
        [],
    )?;
    tx.execute(
        "DELETE FROM contest_singers WHERE EXISTS(
          SELECT 1 FROM contest_rounds r WHERE r.contest=contest_singers.contest
          AND r.number=contest_singers.number AND r.attempt IS NOT NULL
          AND NOT EXISTS(SELECT 1 FROM performances p WHERE p.attempt=r.attempt AND p.slot=contest_singers.slot)
          AND NOT EXISTS(SELECT 1 FROM more_performances p WHERE p.attempt=r.attempt AND p.slot=contest_singers.slot))",
        [],
    )?;
    tidy(tx)
}

/// Rounds without singers go, and closed contests without rounds. One that is still open
/// stays, because it goes on.
pub(super) fn tidy(tx: &Connection) -> rusqlite::Result<()> {
    tx.execute_batch(
        "DELETE FROM contest_rounds WHERE NOT EXISTS(
          SELECT 1 FROM contest_singers s
          WHERE s.contest=contest_rounds.contest AND s.number=contest_rounds.number);
         DELETE FROM contests WHERE status IN ('completed','aborted') AND NOT EXISTS(
          SELECT 1 FROM contest_rounds r WHERE r.contest=contests.id);",
    )
}

impl Store {
    /// A contest begins or goes on.
    pub fn contest(&mut self, contest: &ContestStart) -> Written {
        self.cache.get_mut().clear();
        let id = &contest.id;
        let valid = |place: &ContestPlace| {
            let team = place.team.is_none_or(|team| team < contest.teams.len());
            let ascending = place.holders.is_sorted_by(|a, b| a.since <= b.since);
            team && ascending && !place.holders.is_empty()
        };
        if contest.places.is_empty() || !contest.places.iter().all(valid) {
            return Err("Invalid contest".into());
        }
        let tx = sql(self.db.transaction())?;
        // Of each kind only one goes on.
        sql(tx.execute(
            &format!(
                "UPDATE contests SET status='aborted',ended={LAST_PLAYED}
                 WHERE kind=?1 AND id!=?2 AND status IN ('in_progress','paused')"
            ),
            [contest.kind.code(), id],
        ))?;
        sql(tidy(&tx))?;
        sql(tx.execute(
            "INSERT INTO contests(id,kind,started,planned,status) VALUES (?1,?2,?3,?4,'in_progress')
             ON CONFLICT(id) DO UPDATE SET status='in_progress',ended=NULL,planned=excluded.planned",
            params![id, contest.kind.code(), contest.started, contest.planned],
        ))?;
        // A crash can leave these tables ahead of the separately saved game. Only
        // discard contest data newer than that game. The attempts remain in History.
        if let Some(next) = contest.resume_at {
            sql(tx.execute(
                "DELETE FROM contest_rounds WHERE contest=?1 AND number>=?2",
                params![id, next],
            ))?;
            sql(tx.execute(
                "DELETE FROM contest_places WHERE contest=?1 AND place>=?2",
                params![id, contest.places.len()],
            ))?;
        }
        for (team, name) in contest.teams.iter().enumerate() {
            sql(tx.execute(
                "INSERT INTO contest_teams(contest,team,name) VALUES (?1,?2,?3)
                 ON CONFLICT(contest,team) DO UPDATE SET name=excluded.name,rank=NULL",
                params![id, team, name],
            ))?;
        }
        for (at, place) in contest.places.iter().enumerate() {
            add_place(&tx, id, at, place.team)?;
            write_holders(&tx, id, at, &place.holders)?;
        }
        sql(tx.commit())
    }

    /// Places change hands, or new ones come.
    pub fn contest_people(&mut self, change: &ContestPeople) -> Written {
        self.cache.get_mut().clear();
        let id = &change.contest;
        let tx = sql(self.db.transaction())?;
        let known = sql(tx.execute(
            "UPDATE contests SET planned=?2 WHERE id=?1",
            params![id, change.planned],
        ))?;
        if known == 0 {
            return Err("Unknown contest".into());
        }
        for PlaceChange {
            place,
            team,
            person,
        } in &change.places
        {
            add_place(&tx, id, *place, *team)?;
            let person = person.as_ref().map(|person| holder(&tx, person));
            let person = person.transpose()?;
            let last: Option<(usize, Person)> = sql(tx
                .query_row(
                    "SELECT since,player,name FROM contest_people
                     WHERE contest=?1 AND place=?2 ORDER BY since DESC LIMIT 1",
                    params![id, place],
                    |r| {
                        let person = Person {
                            id: r.get(1)?,
                            name: r.get(2)?,
                        };
                        Ok((r.get(0)?, person))
                    },
                )
                .optional())?;
            // Whoever comes back has the old place, as if they had never left.
            let back = |last: &(usize, Person)| Some(&last.1) == person.as_ref();
            if let Some((since, _)) = last.filter(back) {
                sql(tx.execute(
                    "UPDATE contest_people SET until=NULL WHERE contest=?1 AND place=?2 AND since=?3",
                    params![id, place, since],
                ))?;
                continue;
            }
            sql(tx.execute(
                "UPDATE contest_people SET until=?3 WHERE contest=?1 AND place=?2 AND until IS NULL",
                params![id, place, change.since],
            ))?;
            if let Some(person) = &person {
                // Somebody who had the place and never sang from it leaves no trace.
                sql(tx.execute(
                    "DELETE FROM contest_people WHERE contest=?1 AND place=?2 AND since>=?3",
                    params![id, place, change.since],
                ))?;
                hold(&tx, id, *place, (change.since, None), person)?;
            }
        }
        sql(tx.commit())
    }

    /// A round without scores.
    pub fn contest_round(&mut self, round: &ContestRound) -> Written {
        self.cache.get_mut().clear();
        let tx = sql(self.db.transaction())?;
        add_round(&tx, round, None)?;
        sql(tx.commit())
    }

    pub fn contest_state(&mut self, state: &ContestState) -> Written {
        self.cache.get_mut().clear();
        let id = &state.contest;
        let ended = (state.status != ContestStatus::InProgress).then_some(state.at);
        let tx = sql(self.db.transaction())?;
        let known = sql(tx.execute(
            "UPDATE contests SET status=?2,ended=?3 WHERE id=?1",
            params![id, state.status.code(), ended],
        ))?;
        // One without a round is gone as soon as it is over.
        if known == 0 {
            return Ok(());
        }
        for (table, row, ranks) in [
            ("contest_places", "place", &state.ranks),
            ("contest_teams", "team", &state.team_ranks),
        ] {
            let mut write = sql(tx.prepare(&format!(
                "UPDATE {table} SET rank=?3 WHERE contest=?1 AND {row}=?2"
            )))?;
            let rows: usize = sql(tx.query_row(
                &format!("SELECT count(*) FROM {table} WHERE contest=?1"),
                [id],
                |r| r.get(0),
            ))?;
            if !ranks.is_empty() && ranks.len() != rows {
                return Err("Incomplete final standings".into());
            }
            for (at, rank) in ranks.iter().enumerate() {
                sql(write.execute(params![id, at, rank]))?;
            }
        }
        sql(tidy(&tx))?;
        sql(tx.commit())
    }

    /// Paused contests without a saved state cannot go on any more.
    pub fn keep_contests(&mut self, saved: &[String]) -> Written {
        self.cache.get_mut().clear();
        let saved = serde_json::to_string(saved).map_err(|e| e.to_string())?;
        let tx = sql(self.db.transaction())?;
        sql(tx.execute(
            "UPDATE contests SET status='aborted' WHERE status='paused'
             AND id NOT IN (SELECT value FROM json_each(?1))",
            [saved],
        ))?;
        sql(tidy(&tx))?;
        sql(tx.commit())
    }
}

/// A person as a contest names them: with a deleted profile somebody goes on as a guest of
/// the same name.
fn holder(tx: &Connection, person: &Person) -> std::result::Result<Person, super::WriteError> {
    let deleted = match &person.id {
        Some(id) => is_deleted(tx, id)?,
        None => false,
    };
    if deleted {
        return Ok(Person::guest(person.name.clone()));
    }
    ensure_person(tx, person)?;
    Ok(person.clone())
}

fn add_place(tx: &Connection, contest: &str, place: usize, team: Option<usize>) -> Written {
    sql(tx.execute(
        "INSERT INTO contest_places(contest,place,team) VALUES (?1,?2,?3)
         ON CONFLICT(contest,place) DO UPDATE SET team=excluded.team,rank=NULL",
        params![contest, place, team],
    ))?;
    Ok(())
}

/// Everybody who has had a place, as the contest knows it. What the file has beyond that
/// comes from an evening whose end was not saved.
fn write_holders(tx: &Connection, contest: &str, place: usize, holders: &[Holder]) -> Written {
    let known: Vec<usize> = holders.iter().map(|holder| holder.since).collect();
    let known = serde_json::to_string(&known).map_err(|e| e.to_string())?;
    let forgotten = sql(tx.execute(
        "DELETE FROM contest_people WHERE contest=?1 AND place=?2
         AND since NOT IN (SELECT value FROM json_each(?3))",
        params![contest, place, known],
    ))?;
    if forgotten > 0 {
        sql(tx.execute(
            "UPDATE contest_people SET until=NULL WHERE contest=?1 AND place=?2",
            params![contest, place],
        ))?;
    }
    for (at, one) in holders.iter().enumerate() {
        let until = holders.get(at + 1).map(|next| next.since);
        let person = holder(tx, &one.person)?;
        hold(tx, contest, place, (one.since, until), &person)?;
    }
    Ok(())
}

/// Give a place to somebody. An end that is known already stays.
fn hold(
    tx: &Connection,
    contest: &str,
    place: usize,
    (since, until): (usize, Option<usize>),
    person: &Person,
) -> Written {
    sql(tx.execute(
        "INSERT INTO contest_people(contest,place,since,until,player,name) VALUES (?1,?2,?3,?4,?5,?6)
         ON CONFLICT(contest,place,since) DO UPDATE
         SET until=coalesce(excluded.until,until),player=excluded.player,name=excluded.name",
        params![contest, place, since, until, person.id, person.name],
    ))?;
    Ok(())
}

/// Write how a round ended. One with this number that is there already was sung before the
/// contest went back to an older state: it leaves the contest, and its scores stay.
pub(super) fn add_round(tx: &Connection, round: &ContestRound, attempt: Option<&str>) -> Written {
    if round.singers.is_empty() {
        return Err("A round without singers".into());
    }
    sql(tx.execute(
        "DELETE FROM contest_rounds WHERE contest=?1 AND number=?2",
        params![round.contest, round.number],
    ))?;
    sql(tx.execute(
        "INSERT INTO contest_rounds(contest,number,attempt,mode,category,stage,jokers,ended)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
        params![
            round.contest,
            round.number,
            attempt,
            round.mode,
            round.category,
            round.stage,
            round.jokers,
            round.ended
        ],
    ))?;
    for (slot, singer) in round.singers.iter().enumerate() {
        sql(tx.execute(
            "INSERT INTO contest_singers(contest,number,slot,place,points,marks,beaten,drawn,lost,award,difference)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
            params![
                round.contest,
                round.number,
                slot,
                singer.place,
                singer.points,
                singer.marks,
                singer.beaten,
                singer.drawn,
                singer.lost,
                singer.award,
                singer.difference
            ],
        ))?;
    }
    Ok(())
}
