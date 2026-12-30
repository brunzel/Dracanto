CREATE TABLE more_performances (
 attempt TEXT NOT NULL REFERENCES attempts(id), slot INTEGER NOT NULL CHECK(slot>=4),
 player TEXT REFERENCES players(id), name TEXT NOT NULL,
 initial TEXT NOT NULL CHECK(initial IN ('easy','medium','hard')),
 final TEXT NOT NULL CHECK(final IN ('easy','medium','hard')),
 changed INTEGER NOT NULL DEFAULT 0 CHECK(changed IN (0,1)),
 difficulty TEXT NOT NULL CHECK(difficulty IN ('easy','medium','hard','mixed')),
 score INTEGER CHECK(score BETWEEN 0 AND 10000), hit INTEGER, scored INTEGER, streak INTEGER,
 part INTEGER NOT NULL DEFAULT 0 CHECK(part BETWEEN 0 AND 2),
 PRIMARY KEY(attempt,slot), UNIQUE(attempt,player)
);
CREATE INDEX more_performance_player ON more_performances(player,attempt);
CREATE TABLE meta (created INTEGER NOT NULL);
INSERT INTO meta VALUES (unixepoch());
CREATE TABLE players (id TEXT PRIMARY KEY, name TEXT NOT NULL, created INTEGER NOT NULL);
CREATE TABLE deleted_profiles (player TEXT PRIMARY KEY REFERENCES players(id));
CREATE TABLE songs (id TEXT PRIMARY KEY, title TEXT NOT NULL, artist TEXT NOT NULL);
CREATE TABLE attempts (
 id TEXT PRIMARY KEY, song TEXT NOT NULL REFERENCES songs(id), title TEXT NOT NULL,
 artist TEXT NOT NULL, category TEXT NOT NULL, mode TEXT NOT NULL CHECK(mode IN ('sing','challenge')),
 started INTEGER NOT NULL, ended INTEGER, status TEXT NOT NULL CHECK(status IN ('in_progress','completed','aborted','failed','interrupted')),
 version INTEGER NOT NULL, start_payload TEXT NOT NULL, finish_payload TEXT
);
CREATE TABLE performances (
 attempt TEXT NOT NULL REFERENCES attempts(id), slot INTEGER NOT NULL CHECK(slot BETWEEN 0 AND 3),
 player TEXT REFERENCES players(id), name TEXT NOT NULL,
 initial TEXT NOT NULL CHECK(initial IN ('easy','medium','hard')),
 final TEXT NOT NULL CHECK(final IN ('easy','medium','hard')),
 changed INTEGER NOT NULL DEFAULT 0 CHECK(changed IN (0,1)),
 difficulty TEXT NOT NULL CHECK(difficulty IN ('easy','medium','hard','mixed')),
 score INTEGER CHECK(score BETWEEN 0 AND 10000), hit INTEGER, scored INTEGER, streak INTEGER,
 part INTEGER NOT NULL DEFAULT 0 CHECK(part BETWEEN 0 AND 2),
 PRIMARY KEY(attempt,slot), UNIQUE(attempt,player)
);
CREATE TABLE dissolved_duets (song TEXT PRIMARY KEY REFERENCES songs(id));
CREATE TABLE tournaments (
 id TEXT PRIMARY KEY, started INTEGER NOT NULL, ended INTEGER, planned INTEGER NOT NULL CHECK(planned BETWEEN 1 AND 99),
 status TEXT NOT NULL CHECK(status IN ('in_progress','completed','aborted','interrupted')),
 version INTEGER NOT NULL, payload TEXT NOT NULL
);
CREATE TABLE tournament_players (
 tournament TEXT NOT NULL REFERENCES tournaments(id), slot INTEGER NOT NULL CHECK(slot BETWEEN 0 AND 8),
 player TEXT REFERENCES players(id), name TEXT NOT NULL, rank INTEGER CHECK(rank BETWEEN 1 AND 9),
 PRIMARY KEY(tournament,slot), UNIQUE(tournament,player)
);
CREATE TABLE tournament_rounds (
 tournament TEXT NOT NULL REFERENCES tournaments(id), number INTEGER NOT NULL CHECK(number BETWEEN 0 AND 98),
 attempt TEXT NOT NULL UNIQUE REFERENCES attempts(id),
 first INTEGER NOT NULL, second INTEGER NOT NULL CHECK(first != second),
 category TEXT NOT NULL, jokers INTEGER NOT NULL CHECK(jokers BETWEEN 0 AND 5),
 PRIMARY KEY(tournament,number),
 FOREIGN KEY(tournament,first) REFERENCES tournament_players(tournament,slot),
 FOREIGN KEY(tournament,second) REFERENCES tournament_players(tournament,slot)
);
CREATE INDEX profile_name ON players(name,id);
CREATE INDEX attempt_song_time ON attempts(song,status,ended);
CREATE INDEX attempt_mode_time ON attempts(status,mode,ended);
CREATE INDEX performance_player ON performances(player,attempt);
CREATE INDEX performance_score ON performances(difficulty,score DESC);
CREATE INDEX roster_player ON tournament_players(player,tournament);
PRAGMA user_version=2;
