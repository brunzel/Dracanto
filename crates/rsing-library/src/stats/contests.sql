-- The contests since the five kinds. Dracanto 1.4.2 never looks at these tables, so they
-- need no other version number and no copy of the file. It deletes attempts, though: the
-- rounds go along by themselves, and what else it leaves is put in order on opening.
-- No table lists the kinds and states that it accepts, because SQLite cannot change a
-- condition in place.
CREATE TABLE IF NOT EXISTS contests (
 id TEXT PRIMARY KEY, kind TEXT NOT NULL, started INTEGER NOT NULL,
 -- When it ended or was last played. NULL while it runs.
 ended INTEGER,
 -- NULL if only the contest itself can tell how many rounds there will be.
 planned INTEGER, status TEXT NOT NULL
);
-- Of each kind only one contest can go on.
CREATE UNIQUE INDEX IF NOT EXISTS contest_open ON contests(kind) WHERE status IN ('in_progress','paused');
CREATE TABLE IF NOT EXISTS contest_teams (
 contest TEXT NOT NULL REFERENCES contests(id) ON DELETE CASCADE, team INTEGER NOT NULL,
 name TEXT NOT NULL, rank INTEGER, PRIMARY KEY(contest,team)
);
-- The rows of the table. `team` is NULL if everybody sings alone.
CREATE TABLE IF NOT EXISTS contest_places (
 contest TEXT NOT NULL REFERENCES contests(id) ON DELETE CASCADE, place INTEGER NOT NULL,
 team INTEGER, rank INTEGER, PRIMARY KEY(contest,place),
 FOREIGN KEY(contest,team) REFERENCES contest_teams(contest,team) ON DELETE CASCADE
);
-- Who has a place from the round `since` on, up to but not with the round `until`.
CREATE TABLE IF NOT EXISTS contest_people (
 contest TEXT NOT NULL, place INTEGER NOT NULL, since INTEGER NOT NULL, until INTEGER,
 player TEXT REFERENCES players(id), name TEXT NOT NULL, PRIMARY KEY(contest,place,since),
 FOREIGN KEY(contest,place) REFERENCES contest_places(contest,place) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS contest_person ON contest_people(player,contest);
CREATE TABLE IF NOT EXISTS contest_rounds (
 contest TEXT NOT NULL REFERENCES contests(id) ON DELETE CASCADE, number INTEGER NOT NULL,
 -- NULL for a medley, which leaves no scores.
 attempt TEXT UNIQUE REFERENCES attempts(id) ON DELETE CASCADE,
 mode TEXT NOT NULL, category TEXT NOT NULL, stage TEXT, jokers INTEGER,
 ended INTEGER NOT NULL, PRIMARY KEY(contest,number)
);
-- What the round gave for the table. `slot` is the microphone, as in the scores.
CREATE TABLE IF NOT EXISTS contest_singers (
 contest TEXT NOT NULL, number INTEGER NOT NULL, slot INTEGER NOT NULL, place INTEGER NOT NULL,
 points INTEGER NOT NULL, marks INTEGER, beaten INTEGER NOT NULL, drawn INTEGER NOT NULL,
 lost INTEGER NOT NULL, award INTEGER NOT NULL, difference INTEGER NOT NULL,
 PRIMARY KEY(contest,number,slot),
 FOREIGN KEY(contest,number) REFERENCES contest_rounds(contest,number) ON DELETE CASCADE,
 FOREIGN KEY(contest,place) REFERENCES contest_places(contest,place) ON DELETE CASCADE
);
