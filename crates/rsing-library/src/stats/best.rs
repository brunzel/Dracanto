//! Lists of the best results of one song: the top eight after a round.
//!
//! Every query here reads the singers of a round through [`SINGERS`]. Results from
//! UltraStar stand between them and say so.

use super::{ultrastar::IMPORTED, Result, Store};
use rusqlite::params;

/// Rows of the list after a song.
pub const TOP_ROWS: usize = 8;

/// One row per singer of a round, from the tables of the first four and of the
/// others. It can stand behind `FROM` and `JOIN`.
const SINGERS: &str = "(SELECT attempt,slot,player,name,difficulty,score,hit,part FROM performances
    UNION ALL SELECT attempt,slot,player,name,difficulty,score,hit,part FROM more_performances)";

/// Best results of a song in one part and at one difficulty.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TopList {
    /// 0 in a solo song, 1 or 2 in a duet.
    pub part: u8,
    pub difficulty: String,
    /// The best [`TOP_ROWS`] results. If nobody of the round is among them, the
    /// best one of the round follows with its place.
    pub rows: Vec<TopRow>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TopRow {
    /// Equal scores share a place.
    pub place: u32,
    pub name: String,
    /// Sung without a profile.
    pub guest: bool,
    pub score: i64,
    /// Seconds since 1970, or 0 if nobody knows.
    pub date: i64,
    pub part: u8,
    /// Sung in the round that was asked for.
    pub new: bool,
}

impl Store {
    /// The lists in which the singers of `attempt` stand: one per part and
    /// difficulty of the round. Rounds that count nowhere have none: those with a
    /// changed difficulty, without a microphone, or not sung to the end.
    pub fn top_lists(&self, attempt: &str) -> Result<Vec<TopList>> {
        self.limited(|| self.read_top_lists(attempt).map_err(|e| e.to_string()))
    }

    fn read_top_lists(&self, attempt: &str) -> rusqlite::Result<Vec<TopList>> {
        let mut wanted = self.db.prepare(&format!(
            "SELECT DISTINCT p.part,p.difficulty FROM attempts a JOIN {SINGERS} p ON p.attempt=a.id
             WHERE a.id=?1 AND a.status='completed' AND p.hit IS NOT NULL
             AND p.difficulty!='mixed' ORDER BY p.slot"
        ))?;
        let wanted = wanted
            .query_map([attempt], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<Vec<(u8, String)>>>()?;
        let mut list = self.db.prepare(&format!(
            "WITH results AS (
               SELECT a.id AS id,p.name AS name,p.player AS player,p.score AS score,
               a.ended AS ended,p.part AS part,p.slot AS slot,0 AS imported
               FROM attempts a JOIN {SINGERS} p ON p.attempt=a.id
               JOIN attempts now ON now.id=?1
               WHERE a.song=now.song AND a.version=now.version AND a.status='completed'
               AND p.hit IS NOT NULL AND p.part=?2 AND p.difficulty=?3
               UNION ALL
               SELECT '',name,player,score,ended,part,slot,1 FROM ({IMPORTED})
               WHERE song=(SELECT song FROM attempts WHERE id=?1)
               AND part=?2 AND difficulty=?3),
             ranked AS (
               SELECT *,RANK() OVER(ORDER BY score DESC) AS place,
               ROW_NUMBER() OVER(ORDER BY score DESC,imported,ended,id,slot) AS row
               FROM results)
             SELECT place,name,player IS NULL,score,ended,part,id=?1 FROM ranked
             WHERE row<=?4 OR (id=?1 AND row=(SELECT min(row) FROM ranked WHERE id=?1))
             ORDER BY row"
        ))?;
        let mut lists = Vec::new();
        for (part, difficulty) in wanted {
            let args = params![attempt, part, difficulty, TOP_ROWS as i64];
            let rows = list.query_map(args, top_row)?;
            lists.push(TopList {
                part,
                rows: rows.collect::<rusqlite::Result<_>>()?,
                difficulty,
            });
        }
        Ok(lists)
    }
}

fn top_row(row: &rusqlite::Row) -> rusqlite::Result<TopRow> {
    Ok(TopRow {
        place: row.get(0)?,
        name: row.get(1)?,
        guest: row.get(2)?,
        score: row.get(3)?,
        date: row.get(4)?,
        part: row.get(5)?,
        new: row.get(6)?,
    })
}
