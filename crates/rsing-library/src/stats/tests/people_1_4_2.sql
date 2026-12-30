-- Who sang a result. The statistics know a singer by the profile or, without one, by the
-- name, and treat both alike. A name without a profile means the profile of the same name,
-- if there is exactly one; a deleted profile counts only without another.
-- These views belong to the connection. The file knows nothing of them.
CREATE TEMP VIEW namesakes AS
 SELECT known,id,(SELECT name FROM players WHERE players.id=one.id) AS name FROM (
  SELECT known,CASE WHEN sum(there)=1 THEN max(CASE WHEN there THEN id END)
   WHEN count(*)=1 THEN max(id) END AS id FROM (
   SELECT lower(trim(name)) AS known,id,
   id NOT IN (SELECT player FROM deleted_profiles) AS there FROM players)
  GROUP BY known) one WHERE id IS NOT NULL;
CREATE TEMP VIEW known_performances AS
 SELECT f.attempt,f.slot,coalesce(f.player,n.id,'name '||lower(trim(f.name))) AS player,
 coalesce(n.name,f.name) AS name,f.initial,f.final,f.changed,f.difficulty,f.score,f.hit,
 f.scored,f.streak,f.part FROM performances f
 LEFT JOIN namesakes n ON f.player IS NULL AND n.known=lower(trim(f.name));
CREATE TEMP VIEW known_more_performances AS
 SELECT f.attempt,f.slot,coalesce(f.player,n.id,'name '||lower(trim(f.name))) AS player,
 coalesce(n.name,f.name) AS name,f.initial,f.final,f.changed,f.difficulty,f.score,f.hit,
 f.scored,f.streak,f.part FROM more_performances f
 LEFT JOIN namesakes n ON f.player IS NULL AND n.known=lower(trim(f.name));
CREATE TEMP VIEW known_tournament_players AS
 SELECT f.tournament,f.slot,coalesce(f.player,n.id,'name '||lower(trim(f.name))) AS player,
 coalesce(n.name,f.name) AS name,f.rank FROM tournament_players f
 LEFT JOIN namesakes n ON f.player IS NULL AND n.known=lower(trim(f.name));
-- A name of UltraStar may belong to a profile with another name.
CREATE TEMP VIEW known_imports AS
 SELECT f.rowid AS line,f.artist,f.title,f.track,f.difficulty,
 coalesce((SELECT name FROM players WHERE id=f.player),n.name,f.name) AS name,f.score,f.song,
 f.part,coalesce(f.player,n.id,'name '||lower(trim(f.name))) AS player,f.ended
 FROM imported_scores f
 LEFT JOIN namesakes n ON f.player IS NULL AND n.known=lower(trim(f.name));
