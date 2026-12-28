-- The tables of UltraStar Deluxe. It creates those for its online functions itself. The
-- types have to be in upper case for it.
--
-- This is version 1 of its database, with the two columns for voices that came later.
-- UltraStar up to 2026.4 finds a name only with a zero behind it. Later versions remove
-- the zeros once from a file of version 1, so this one is right for all of them.
CREATE TABLE us_statistics_info (ResetTime INTEGER);
CREATE TABLE us_scores (
 SongID INTEGER NOT NULL, Difficulty INTEGER NOT NULL,
 TrackCount INTEGER NOT NULL DEFAULT 1, TrackMask INTEGER NOT NULL DEFAULT 1,
 Player TEXT NOT NULL, Score INTEGER NOT NULL, Date INTEGER NULL
);
CREATE TABLE us_songs (
 ID INTEGER PRIMARY KEY, Artist TEXT NOT NULL, Title TEXT NOT NULL,
 TimesPlayed INTEGER NOT NULL, Rating INTEGER NULL,
 VideoRatioAspect INTEGER NULL, VideoWidth INTEGER NULL, VideoHeight INTEGER NULL,
 LyricPosition INTEGER NULL, LyricAlpha INTEGER NULL,
 LyricSingFillColor TEXT NULL, LyricActualFillColor TEXT NULL, LyricNextFillColor TEXT NULL,
 LyricSingOutlineColor TEXT NULL, LyricActualOutlineColor TEXT NULL,
 LyricNextOutlineColor TEXT NULL
);
PRAGMA user_version=1;
