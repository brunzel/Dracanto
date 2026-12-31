# Plan: the big party

What the branch `big-party` builds, what was decided and why, and in which order the work is
done. Written on 30 December 2026, before the first line of code, and then attacked by three critics: one
computed the rules, one checked the technique, one played an evening with twelve guests. Players find the result in the
[help](help/en/getting-started.md), the structure of the code is in [ARCHITECTURE.md](ARCHITECTURE.md).

## What it is for

The main menu has seven entries, and two more party modes are wanted. Whoever sings with friends
wants to stop an evening and go on another day, with more people, more singers at the same time and
somebody else at the place of a friend who had to leave. Whoever only wants to sing wants no points.

## Names

| English | German | What | Line below it (German) |
|---|---|---|---|
| Sing | Singen | first level: Normal, Medley, Karaoke | |
| Party | Party | first level: the five modes | |
| Challenge | Challenge | one page with two modes | Duelle nach Plan, jeder für sich oder in Teams |
| Everybody against everybody | Jeder gegen jeden | Challenge of single people, as it always was | Jeder singt für sich und sammelt eigene Punkte |
| League | Liga | Challenge of teams | 2 bis 8 Teams. Aus jedem Team, das dran ist, singt einer, die Punkte bekommt das Team |
| Teams | Teams | the mode that was called Party | 2 oder 3 Teams. In jeder Runde singt jedes Team mit |
| Open Mic, Tic Tac Toe | the same | *Open Mic* is a name and is never translated | |
| Tournament | Turnier | knockout or groups. No text calls the Challenge a tournament any more | |
| People | Leute | the page of everybody who takes part | |
| Replace | Auswechseln | another name takes over a place | |
| Consolation round | Trostrunde | a second small bracket of the tournament | |

In the knockout tournament a song is a *duel* (Duell), a stage is Round of 16, Quarterfinal, Semifinal, Final (Achtelfinale,
Viertelfinale, Halbfinale, Finale), never "round". "Swap" (tauschen) is said only when two people who take part change places.

## Rules

### Menu

1. The main menu has **Sing, Party, Statistics, Settings** and Quit. *Sing* and *Party* open a page with cards.
2. A card has a title, one line that says what the mode is, how many people and microphones it needs,
   and, if there is a saved one, "Continue" with its state in the words of the mode: "Round 7 of 16", "4 of 9 fields taken",
   "Semifinal", "12 songs sung". If both kinds of the Challenge are saved, the card names the newer one and says that there is another.
3. The game remembers the last card of each page over a restart. Singing normally costs one `Enter` more.
4. `Esc` always goes back one level: from the songs of Karaoke, the players, the setups and Open Mic to
   their page, from there to the main menu.

### Small gaps

5. `docs/COMPARISON.md` goes, with its two links.
6. **Read the songs again** without a restart: a row in the song menu, `Ctrl+R` in the song selection and a row in
   the settings. The songs of now stay until the new ones are there, the selected song stays selected, a
   medley list keeps its songs. The game says how many songs there are and how many are new.
7. **Search**: every word may hit the title, artist, year, decade, genre, language, edition, tags or lyrics, in
   any order. `queen 1984`, `deutsch 80er rock`, `pop 1990-1999`, `weihnachten englisch`. The order of the hits:
   the text as typed in a name, all words in the names, all words in names and facts, the text as typed in the lyrics, all words
   somewhere. A language is found by its English, German and own name. Whoever finds a song by a fact sees
   that fact marked. The setting that leaves out the lyrics leaves out only them. The phones search the same way.
8. **Group by artist** (`F4`), also on the phones. `Shift+↑` `Shift+↓` go to the next first letter.
9. **Neighbor songs**: beside the drawn song of a round stand small covers of the songs before and after it, by artist
   and title, from the songs that this round can draw, without those that were already sung. An arrow, the title and the price
   "1 joker" show that they can be taken. They are buttons of their own: arrow keys only move the focus, only
   `Enter` or a click takes the song and pays. Without a joker they are dimmed. Medley rounds have none. If several teams or
   people have jokers (Teams, Tic Tac Toe, Tournament), the game asks who pays. A skipped song
   stays out of that selection, including after a filter change. A sung song stays out of the
   entire contest, even after the last remaining song has been drawn.

9a. **Sing together** in the song menu counts what its name says, as Ctrl+Return in the CMD does: all singers of exactly this song share the average of their points, and nothing becomes a record.
    The setting with the same name stays as it was saved. The entry says so in its line, and the players page and the results show that this song is sung together (decided by the author on 31 December 2026).

### Karaoke without scoring

10. No player page, notes, points, results, records, statistics or microphones. `F7` keeps what it does: it plays without lyrics.
11. Large lyrics in the middle, the current and the next line. A duet shows both parts, each with its name.
12. The original vocals have a level of their own, at first 0 %. `U` `I` `K` change it, and the level of
    normal singing stays untouched. What a song allows decides: its own backing track, AI if installed, or the filter.
13. Before each song its title, artist and cover stand on the screen for 5 seconds, in a playlist also the place, such as "3 of 12".
    `Enter` skips that, `Space` holds it. The song starts afterwards.
14. In a playlist the next song follows by itself. In all other groups and in search results the game returns to the song
    selection, with the cursor on the next song. `N` goes to the next song of the shown list in every group. Songs that cannot be
    played are skipped with a notice.
15. `P` `Space`, `S`, `W`, `A`, `E`, `R` in the pause, `Page Up` and `Page Down` stay. `V`, `D` and `L` do nothing.

### Continue later

16. Every party mode can be continued: Everybody against everybody, League, Teams, Tic Tac Toe, Tournament and Open Mic. There is
    one saved state for each of them.
17. The state is written after the start, every draw, joker, choice, result and change of people. After a crash
    the game goes on with it. A round that was interrupted begins again with the same songs, singers and jokers. Closing the window, Command-Q
    and a crash never count a round, also if the option lets aborted rounds count; if all notes were already over, the round counts.
    That option holds only for somebody who leaves the song in the dialog, and never in Tic Tac Toe and the Tournament.
18. It holds people, teams, points, rounds, modes, jokers, counters, songs that were sung or could not be
    played, options, difficulty and the source of the songs. A song is known by the key of its chart and by its names, never by its
    place in the library. If the drawn song is gone, the draw is free.
19. Whoever leaves is asked "Leave the Challenge?" with **Continue later** (first), **End now** and **Back**. `Esc` and `N` mean Back, `Y` means Continue later,
    and no letter ends a contest. *End now* shows the last page with the state so far, "Final standings after 10 of 16 rounds"; the board and the bracket
    stand there without a winner. The statistics keep the rounds and count it as a win for nobody. Closing the window asks nothing and saves.
20. A card with a saved state opens a small page: **Continue** with people, date and state, **New** and Back, the focus on Continue. The page of the
    Challenge shows both modes, each with its own Continue. The old state stays until a new one of the same kind really starts;
    the game says so before.
21. Continue first opens the page **Players** with the question "Who is here today?". The focus is on *Go on*, so one `Enter` is enough.
22. Continue waits until the songs are read.

### Players

23. Open **Players** from the round page, the standings or after Continue. Show *Pause* or *Resume* according to each player's status,
    plus *Replace* and *Leave*. Show *Add player* below the roster where allowed. `Enter` on a name on the round page opens the same choices for that person.
24. **Replace**: another profile or guest takes over the place with points, jokers, counters and the rounds to come. The results of
    songs that were sung stay with whoever sang them, later ones count for the new name. The final place belongs to whoever holds the place
    at the end. The game says before what happens: "Mia takes over the place of Tom with 14 points". If the new person already takes part, the two
    swap their places, also between teams, and the game says that Tom stays.
25. **Pause**: who is not in the room keeps place, points and jokers and is not drawn. In Everybody against everybody their rounds move behind the
    others, in the League rounds of a team in which everybody pauses, in the Tournament another open duel of the same stage goes first. In a team somebody else sings.
    If only rounds with people who pause are left, the game says for whom it waits.
26. **Out**: the points stay in the table, the name is dimmed, the rounds to come are planned anew. In the Tournament the place stays in the
    bracket and loses every duel to come without a song; the opponent goes on, also if known only later. If both have left, their place counts like a bye. Whoever is out
    is not drawn into the consolation round.
27. **Join**: not in the Tournament. Everybody has a number of songs still to come. A new person gets the rounded average of the others, at
    least 1. Whoever comes back under the same name gets the old place with its points. The rounds to come are as many as needed for
    all these numbers, at most 99 altogether, and in every round those sing who have most to come. In a team the rounds of the team stay and are shared anew.
    Added rounds get modes from the same bag. The open round keeps its mode, song and jokers. If fewer people or teams are left than sing in a round,
    fewer sing at once. A team without people is out. With one person or team left the contest ends.
28. Two people of one contest cannot have the same name, because phones are given to names.
29. There is one list of people for all contests: a setup begins with the people of the last contest, and teams stay together where both modes have teams.
    Typing on a place searches the profiles; `Enter` takes the hit, or the typed name as a guest, and goes to the next empty place. Names of connected phones
    stand first with the sign of a phone, and *Take over the phones* puts all of them on empty places.
30. If a profile is deleted, the person stays in all running and saved contests as a guest with the same name.

### Challenge

31. 2 to 24 people alone, or 2 to 8 teams with 24 people altogether.
32. 2 to 6 singers in each round, not more than there are people or teams, and not more than microphones and
    phones are there. If the number is limited, the setup says why and what helps ("One microphone is missing for 3 singers. F10: connect phones"). Two are always possible, as
    today. While the search for microphones runs, nothing is limited.
33. The number of singers can be changed later on the page People. If a planned round needs more than there are, the round page says so and offers the
    microphones or "Go on with 2 singers"; the rounds to come are planned anew as in rule 27. Teams, Tic Tac Toe and Tournament only warn.
34. **Songs for each person** decides the number of rounds. Only numbers are offered with which everybody sings equally often. In the League the teams sing
    equally often, not the people: the row is **Songs for each team**, not smaller than the largest team, and below it stands what that means for the people, such as "5 or 6".
    The number of rounds can still be changed by hand from 1 to 99; then the page says how often everybody sings.
    Up to 9 people with two singers begin as before: everybody meets everybody twice. Else it begins with 4 songs for each person, in the League with the number nearest to 4 × people / teams.
35. The plan: first whoever has sung least, then whoever has met those of this round least, then whoever would not sing for the third time in a row, then
    chance; the best of 200 plans counts. So the numbers never differ by more than one, after every single round. Two single singers and up to 9
    people have a fixed plan, in which everybody meets everybody once in each half and the first place, which chooses the song, is shared evenly. With 3, 4, 6 and 8 people that is
    the old circle plan. With 5, 7 and 9 people the circle plan would let the numbers differ by two in between, and with 5 people somebody would sing twice in a row, so they get plans of
    their own without both (decided by the author on 31 December 2026). If a number of rounds set by hand would leave somebody more than one song behind, the drawn plan is taken. Members of one team never sing against each other.
36. The first side chooses the song and holds the round's jokers (0 to 5). Only regular rounds
    count towards this rotation. In both kinds of Challenge, medley rounds have no jokers.
    In the League that is the team.
37. Every pair of the round is compared: 2 points for a pair that is won, 1 for a draw. If both fulfill the rule of the mode, what decides the mode is
    compared: points, or hits, marks and the bar. If only one fulfills it, that one wins. If neither does, both have lost and get nothing.
    In Secret 5000, Reach 7000 and Battle Lines all who made it draw. Win by 500 is judged by pairs. If the option says that the score decides, only the scores are compared.
38. **A draw is a difference below 50 points**, 49 but not 50, wherever points are compared, in both modes of the Challenge and nowhere else.
39. The round is won by whoever has the most points of the round, or shared: 5000 / 4960 / 4920 gives 3, 2 and 1. The crown after the last note, the message
    and the statistics follow these points. If several share it, nobody wears the crown. One function gives the points, and everything reads it.
40. The table: points, then the sum of all differences, then a shared place.
41. All modes work and are readable with 2 to 6 singers. The list of modes dims what a contest cannot offer and says why: Team Singing without a team of
    two, Joker Bonus with fewer than 4 jokers, medleys without enough songs, Regulator in Tic Tac Toe and the Tournament. Regulator helps whoever stands alone last among the singers of the round.
    If none of the selected modes can be played, the setup says so.

### Choice of the singer

42. League, Teams and Tic Tac Toe have the option **Singers: Random** or **Choose**. Random is as today: whoever
    has sung least, chance between equals.
43. With Choose the song is drawn first. Then the page shows one list, for the team whose turn it is: "Team 2 chooses". The cursor is on whoever has sung
    least, `Enter` takes the person and goes on to the next team, `Esc` goes back to the team before, and after the last team the focus is on *Sing now!*. Another team begins in each round.
    A team with only one possible singer is skipped. Another song keeps the choice.
44. Beside every name stands how often the person has sung and how often it will be: "2 of 4", or "2 of 3–4" while that is open. With T rounds of the team without Team Singing and m members, everybody
    sings T / m times rounded down, and the remainder is the number of people who sing once more. Locked is whoever has sung the higher number, and whoever has sung the lower one while all places for
    one more are taken. Every team has its own number. In Tic Tac Toe the number of rounds is open: the list shows "2×", and whoever has sung more often than another one of the
    team who is there is locked.
45. In rounds of Team Singing everybody sings; they do not count for the number, with Random neither. The microphone goes on after 7 lines, or earlier in a
    big team: lines of the song divided by the members, at least 2, at most 7, for each team on its own.

### Tic Tac Toe

46. Two teams with 1 to 10 people each. Boards of 3×3 (three in a row), 4×4 (four) and 5×5 (four). If a team has more people than half of the fields, the setup says that
    perhaps not everybody gets a turn and that a larger board helps.
47. Every field shows its mode from the start. The option *Hidden modes* shows it only after the choice.
48. The teams take turns in choosing a field; chance decides who begins. Both teams sing, and whoever wins the round gets the field, no matter who chose it. If the round has not
    exactly one winner, the field stays free, the turn goes on, and from then on this field is a normal duel and shows it. After an interrupted song the same team keeps the field and the turn.
49. A line wins at once and is shown. On a full board without a line the team with more fields wins; with
    equal numbers a normal duel decides, again until one wins.
50. The higher score wins a normal duel here, without the 50 points.
51. Every team has jokers for another song: 5 at first, 0 to 9.
52. Team and microphone stand side by side on the round page.

### Tournament

The setup also offers a group tournament for 3 to 32 people and 2 to 6 microphones. After
each stage draw fresh groups of similar sizes. One singer advances from a group of two
or three and two advance from a group of four to six. Break a tie at the cutoff with a
normal song for just those tied. The final is one group with a single winner.

The following bracket rules apply to the knockout tournament.

53. 3 to 16 people, drawn at random into a bracket of 4, 8 or 16 with byes, spread so that two byes never meet. The bracket is a page of its own, the way of
    the winners is highlighted.
54. Two singers. If a duel has not exactly one winner, it is sung again with a new song that costs nothing, always as a normal duel, without the 50 points. No song comes twice as long as there are others.
55. Jokers for each person for the whole tournament: 3 at first, 0 to 5.
56. The match for third place is on at first, from 4 people on. With 3 people whoever loses the semifinal is third. **Best of three in the final** and the **consolation round** are options, off at first.
57. Consolation round, from 6 people on: everybody who loses their first duel before the semifinals sings in it. It is drawn with byes when the last stage before the semifinals is over, with 16 people already after the first.
    The order is: first stage of the consolation, semifinals, second stage, match for third place, third stage, final. Its winner is named at the end. Below 6 people it cannot be switched on, and the page says why.
58. No modes are selected at first, so all duels are normal ones.

### Open Mic

59. **Automatic start**, off at first. When all microphones of the group are ready, the song starts after 20 seconds. A microphone of the computer counts as ready only after a voice
    was heard in it since the group was called. The results close after 20 seconds unless somebody presses a key there, and the next group is called 10 seconds later. All three pages and the phones of the singers count down.
60. `A`, the button *Stop* or the organizer stops it, and the same goes on with it. On the page of the microphones `Space` does the same; elsewhere it keeps its meaning. `Esc` puts the
    group back and stops the automatic until somebody presses `A` or `Enter`. *Later* puts the group behind the next one. After 90 seconds without all microphones the page says who is missing. Nothing starts while a dialog, the
    help or a panel is open, or after the last round.
61. The evening is kept over a restart: guests, wishes, queue, standings, rounds, organizers. Leaving asks nothing. Entering again while the game runs goes straight back.
    After a restart the card offers **Continue** and **New evening**, which asks once and names what goes. *Start over* on the last page keeps the wishes and is called *New standings*.

### Microphones and whose turn it is

62. The round page shows the input level, pitch curve and current note with octave for each microphone
    and identifies its singer. It shows the assignment and says who has none, or "Phone is still off" if somebody has a connected phone with its microphone off. The button is then *Start anyway*. The page
    of the microphones can be opened from there.
63. The round page shows below the singers who comes afterwards, the table shows the next singers in large letters. Random singers are drawn one round ahead. The phones of whoever sings now and next say so, in all contests.
64. If the game could not hear a singer in a part of the song, it asks before anything counts: **Repeat the round** (same songs, no joker) or **Let it count**. In a medley a mark in any excerpt is enough. Closing the window means
    Repeat. Whoever went on without a phone in the pause has decided already.

### Statistics

65. The new contests go into tables of their own beside the old ones. The number of the file stays 2, so that Dracanto 1.4.2 can still
    open it. Old Challenges stay where they are and appear as Everybody against everybody.
66. Outcomes are stored as the table shows them, not computed again. The draw below 50 points holds for new rounds only.
67. The page Challenge becomes **Contests** and shows all five kinds, also paused ones, with a filter by kind.
68. The scores of a round are saved in every case, also if its contest part is refused.

## How it is built

### Contests (`rsing-ui`)

- `contest/core.rs`: `Core` with people (`Member`), `Side`s (a single person or a team), `Round`s with any number of
  sides and singers, options, choices, deck, chance, the id for the statistics and a `revision` that every change raises. What the Challenge and
  the party had twice moves there: draw, discard, jokers, medley songs, entrants, the guard against a second result.
- `Challenge` (single and league), `Party` (Teams), `Board` (Tic Tac Toe) and `Bracket` or `Groups` (Tournament) hold a `Core`
  and only their own plan, points and end. `Game` is the enum of the four. The app holds one `contest.game` instead
  of `challenge` and `contest.party`.
- Every kind says itself whether it is over. Only the Challenge and Teams compare completed rounds with a planned number.
- `Core::record` returns the number of the round or an error. Only with a number does the table open and the statistics get a contest part, and always with that number. After an error the round page opens with a notice; a debug build stops.
- Shared pages: setup, options, round, table, people. Pages of one mode: board and bracket. All of them
  use `stats::Canvas` and live below `AppState::Party`.
- `Verdict::versus(a, b, margin)` compares two singers with their strengths. `Mode::decided_by_points` says where the margin holds. `Round.attempt` changes the chance of a repeated round.
- The settings get `contest_setups`: for each kind its options, sizes of the teams, songs or rounds, and one shared list of people. It is filled once from the old keys, which stay as they are for 1.4.2.
  The limits stand once in `ContestKind`. The profile page gets a target (`Sing`, `Setup`, `Place`, `Guest`, `Filter`) instead of asking for the state of the app.

### Interfaces, fixed in step 0

- `rsing_library::ContestKind { Single, League, Teams, TicTacToe, Tournament }` with `code()`, `from_code()` and limits. Open Mic is no contest of the statistics.
- `rsing_library::saved_contests::{SavedContest, SavedSong, Summary}` (serde). `Core::to_saved(&library)` and `Core::from_saved(SavedContest, &SongFinder)` live in `rsing-ui`.
- `Summary { kind, people, state, saved_at }` is read once at the start and after every save. The cards know only this. Open Mic gives the same type.
- `Write::Contest`, `Write::ContestPeople { contest, since, planned, places: Vec<(place, team, Option<Person>)> }`, `Write::ContestRound` (medley), `Write::ContestState`, `Finish.contest`.
- The number of a round is its place in the list of started rounds. It only grows: rounds that were sung are never removed or numbered anew. Every song that was sung to its end has its own number, only an interrupted round keeps its number.
- A new library is taken over whenever nothing alive holds a place in it: no `contest.game`, no Karaoke queue, no group on the stage of Open Mic, no medley, no song that starts or is sung, no editor. `library_may_change` asks for these things
  instead of a list of states, and never drops a contest.

### Saved states (`rsing-library`)

- One file `contests/<kind>.json` in the folder of the settings, with a version. Written to a new file and renamed.
- One thread owns all these files. Save and delete are both jobs for it, and for each file only the last job counts. The end of the program waits up to 2 seconds for it.
- The state is written after `record` and before the table opens; `Write::Finish` goes into its queue in the same frame.
- A finished contest stays saved as finished. Its file goes when somebody closes the final standings and the statistics have confirmed the end. After a crash the card says "Final standings" and opens them.
- At the start the game tells the statistics the ids of all saved states. Paused contests without one become `aborted`.
- Whoever does not own the statistics file (a second running game) neither reads nor writes saved states.
- A file of a newer version or one that cannot be read stays until a new contest of its kind starts; then it is renamed once to `<kind>.newer.json` or `<kind>.broken.json`. Names of modes, options and sources that are unknown are left out one by one.
- Open Mic keeps `phones/evening.json` by the same rules.

### Statistics (`rsing-library`)

- Tables `contests`, `contest_teams`, `contest_places`, `contest_people` (who held a place from which round on),
  `contest_rounds`, `contest_singers`. `ON DELETE CASCADE` from the attempts keeps the deletion of 1.4.2 working.
- `finish` writes the contest part inside a savepoint. If it fails, only that is rolled back, and the reason goes to the log.
- Continue sends `Write::Contest` again. The store writes with `ON CONFLICT DO UPDATE` or `DO NOTHING`, never with `REPLACE`, because `REPLACE` deletes the old row and the cascade deletes all rounds. Another open contest of this kind becomes `aborted` in the same transaction.
  If a round with this number is there already, it is deleted from `contest_rounds` first; its attempt stays in the history.
- On every opening, in the transaction that turns `in_progress` into `paused`, the store removes what 1.4.2 has left: singers of rounds with an attempt whose slot is neither in `performances` nor in `more_performances`, then rounds without singers, then closed contests without rounds. Medleys (no attempt) are not touched.
- `attempts.mode` stays `challenge` for all kinds but Teams, which stays `sing`. `contest_results`, `tournaments`, `tournament_players` and `tournament_rounds` are only read from now on.
- Every finished round of a contest delivers a contest part, a normal duel, too. Whether the scores count as records is a separate answer and stays as it is.
- `MAX_SELECTIONS` goes: the game sends the ids of all setups and all saved states.

## Order of the work

Each lane is a worktree of its own. New texts of a lane go into one list per lane, and into the 21 catalogs in one commit after each step.

| Step | Lanes |
|---|---|
| 0 | One hand, no new behavior but the menu: the pages of Sing and Party with `enum Entry`, `open_entry`, `leave_modes`; `contest.game` with the Challenge and the party of today inside; the types of *Interfaces*; the rule for taking over the library |
| 1 | A: contest models and saved states, no page. B: read again, search, groups. C: Karaoke. D: statistics. E: Open Mic |
| 2 | The shared pages: setup, options, round, table, people, continue, leave, microphones, league. Beside it H: pages of the statistics |
| 3 | F: Tic Tac Toe. G: Tournament |
| 4 | Help in both languages, READMEs, documents, pictures, wording in 21 languages |
| 5 | Review of everything, all tests on the Mac, an app for the Mac |

Tests on Windows, Linux and the Jetsons and all packages follow when the author is content with what he sees.

## Checks

- Models without a window: plans for all valid numbers of people, singers, teams and songs (fair, no team against itself, no crash), points and
  draws at 49 and 50, quotas in uneven teams, boards, brackets for 3 to 16 people with and without consolation, random evenings with people who pause, leave and join.
- Every kind: save after every step, load, go on, and end with the same result as without the interruption. End the program after every single write and start again.
- Every mode with 2 to 6 singers: it is really drawn, and `record` accepts the verdict of the referee.
- Statistics: six singers in one round, two holders of one place, pause and continue, contest row missing, number twice, deleted profile, deletion, the statements of 1.4.2 against a new file.
- The app without a window: whole evenings of each mode with keys, mouse and gamepad, also with interruption and exchange.
- Pictures of every new page in English, German and one long language, 1280×720 to 2560×1440.

## Not in this plan

Key change, practice with loops, joining in the middle of a song, position of the lyrics, songs with more than two voices, duets in
contests, Team Survival, partner swap, items, guess the song, voting and cheering by phone, a grid of covers, pictures in
profiles, a screen reader, WebP covers, choice of the audio output, Flathub.

---

*This text was written with AI. See [Made with AI](../README.md#made-with-ai).*
