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
