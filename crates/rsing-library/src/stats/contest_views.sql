-- All contests in one shape: those of today, and the Challenges that Dracanto up to 1.4.2
-- has written into `tournaments`. An old Challenge is one of everybody against everybody.
-- These views belong to the connection, like those in `people.sql`.
CREATE TEMP VIEW known_contest_people AS
 SELECT f.contest,f.place,f.since,f.until,
 coalesce(f.player,n.id,'name '||lower(trim(f.name))) AS player,coalesce(n.name,f.name) AS name
 FROM contest_people f
 LEFT JOIN namesakes n ON f.player IS NULL AND n.known=lower(trim(f.name));
CREATE TEMP VIEW every_contest AS
 SELECT id,kind,started,ended,planned,status FROM contests
 UNION ALL SELECT id,'single',started,ended,planned,
  CASE status WHEN 'interrupted' THEN 'aborted' ELSE status END FROM tournaments;
-- Whoever has a place now or had it at the end. A place is shared if somebody else has the
-- same rank, and in a contest of teams if another team has it.
CREATE TEMP VIEW every_place AS
 SELECT p.contest,p.place,p.team,p.rank,h.player,h.name,
 CASE WHEN p.team IS NULL
  THEN EXISTS(SELECT 1 FROM contest_places o WHERE o.contest=p.contest AND o.rank=p.rank AND o.place!=p.place)
  ELSE EXISTS(SELECT 1 FROM contest_places o WHERE o.contest=p.contest AND o.rank=p.rank AND o.team!=p.team)
 END AS shared
 FROM contest_places p JOIN known_contest_people h ON h.contest=p.contest AND h.place=p.place
 AND h.since=(SELECT max(since) FROM contest_people l WHERE l.contest=p.contest AND l.place=p.place)
 UNION ALL SELECT p.tournament,p.slot,NULL,p.rank,p.player,p.name,
 EXISTS(SELECT 1 FROM tournament_players o WHERE o.tournament=p.tournament AND o.rank=p.rank AND o.slot!=p.slot)
 FROM known_tournament_players p;
-- What a round gave everybody who sang it. A medley has no scores, so its singers are those
-- who had the places. In an old Challenge the table followed from the scores or, by the
-- rule of a mode, from `contest_results`; a duel in which somebody had no working
-- microphone was left out of the wins.
CREATE TEMP VIEW every_turn AS
 SELECT s.contest,s.number,r.attempt,s.slot,s.place,p.player,p.name,p.score,p.difficulty,
 s.points,s.marks,s.beaten,s.drawn,s.lost,s.award,s.difference,1 AS counted,
 r.mode,r.category,r.stage,r.jokers,r.ended
 FROM contest_singers s JOIN contest_rounds r ON r.contest=s.contest AND r.number=s.number
 JOIN known_performances p ON p.attempt=r.attempt AND p.slot=s.slot
 UNION ALL
 SELECT s.contest,s.number,r.attempt,s.slot,s.place,p.player,p.name,p.score,p.difficulty,
 s.points,s.marks,s.beaten,s.drawn,s.lost,s.award,s.difference,1,
 r.mode,r.category,r.stage,r.jokers,r.ended
 FROM contest_singers s JOIN contest_rounds r ON r.contest=s.contest AND r.number=s.number
 JOIN known_more_performances p ON p.attempt=r.attempt AND p.slot=s.slot
 UNION ALL
 SELECT s.contest,s.number,NULL,s.slot,s.place,h.player,h.name,NULL,NULL,
 s.points,s.marks,s.beaten,s.drawn,s.lost,s.award,s.difference,1,
 r.mode,r.category,r.stage,r.jokers,r.ended
 FROM contest_rounds r JOIN contest_singers s ON r.contest=s.contest AND r.number=s.number
 JOIN known_contest_people h ON h.contest=s.contest AND h.place=s.place
 AND h.since=(SELECT max(since) FROM contest_people l
  WHERE l.contest=s.contest AND l.place=s.place AND l.since<=s.number)
 WHERE r.attempt IS NULL
 UNION ALL
 SELECT tournament,number,attempt,slot,place,player,name,score,difficulty,
 points,marks,won AND NOT rival,won AND rival,NOT won,2*(won AND NOT rival)+(won AND rival),
 score-opponent,counted,mode,category,NULL,NULL,ended FROM (
  SELECT r.tournament,r.number,r.attempt,p.slot,tp.slot AS place,tp.player,tp.name,p.score,
  p.difficulty,op.score AS opponent,coalesce(own.points,p.score) AS points,own.marks,
  coalesce(own.won,p.score>=op.score) AS won,coalesce(rival.won,op.score>=p.score) AS rival,
  p.hit IS NOT NULL OR own.won IS NOT NULL AS counted,coalesce(own.mode,'duel') AS mode,
  r.category,a.ended
  FROM tournament_rounds r JOIN attempts a ON a.id=r.attempt
  JOIN performances p ON p.attempt=r.attempt
  JOIN performances op ON op.attempt=r.attempt AND op.slot!=p.slot
  JOIN known_tournament_players tp ON tp.tournament=r.tournament
   AND tp.slot=CASE p.slot WHEN 0 THEN r.first ELSE r.second END
  LEFT JOIN contest_results own ON own.attempt=p.attempt AND own.slot=p.slot
  LEFT JOIN contest_results rival ON rival.attempt=op.attempt AND rival.slot=op.slot);
