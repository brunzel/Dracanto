# Statistics

**Statistics** in the main menu shows what was sung on this computer. Only songs that were
sung to the end count for records and rankings. The history also lists songs that were
stopped.

![The overview of the statistics](pictures/statistics.jpg)

The bar on the left leads to every page:

| Page | Contents |
|---|---|
| **Overview** | totals, charts, the most sung songs, the busiest singers and the best results |
| **Song records** | the best result of every song, in duets one for each part |
| **Results from UltraStar** | everything that was [imported](#results-from-ultrastar); only there after an import |
| **Most sung** | songs by number of plays |
| **Artists** | artists by number of plays |
| **Never sung** | songs that nobody has sung to the end |
| **Most active singers** | players by number of performances; open one for the details |
| **Best average** | players by their average, for each difficulty |
| **Contests** | wins, paused and finished contests and their standings |
| **History** | everything that was sung |

## Contests

![Contest history with the filters for kind and status](pictures/contests.jpg)

**Contests** lists the singers. Select a name to see that singer’s contests, or choose **Contest history**
for the whole list. Open a contest to see its standings. You can filter both lists by mode and status.
Click a filter to cycle through it, or press `Enter`, choose with `←` and `→`, then press `Enter` again.

- The five modes are Everybody against everybody, League, Teams, Tic Tac Toe and Tournament.
- The standings for League, Teams and Tic Tac Toe keep the team names you used in that contest.
- Earlier Challenges appear under Everybody against everybody and keep their original results.
- A paused contest can be continued from **Party**. A contest ended early gives nobody a win.
- When someone takes over a place, the place keeps its points. Each song stays with the person who sang it.

## The charts

- **Results per day, month or year** shows when you sang. The time that is covered decides which of the three it
  is. Results from UltraStar are paler.
- **Distribution of points** shows how many results lie in each thousand of points.
- Bars beside a number compare the rows of a list.
- The page of a player begins with a line: the points in the last songs, up to 40.

Select a chart in the overview to open the page about it.

## Find something

- Type to search.
- Scroll long lists with the wheel of the mouse or with the bar at the right edge. `Page Up` and `Page Down` jump
  by ten rows.
- `↑` and `↓` in the bar on the left change the page, `→` leads into it, `←` back.
- `Enter` on a column title sorts by it, once more reverses the order.
- `Enter` on an artist shows the songs of this artist.
- `F2` shows one player only.
- **Filters** narrows the list by group, difficulty, mode and more. **Reset filters**
  shows everything again.

## How it counts

- A new result counts toward song statistics from **100 points** per singer.
  Previous results and imports stay as they are.
- If four people sing and one scores only 99 points, that counts as one play and three
  performances. If everyone scores below 100, the song does not count as a play either.
- Party standings and contest results still use the rules of the mode you are playing.
- When two results are equal, the earlier one holds the record.
- In a [duet](duets.md), each part has its own records.
- The history belongs to the song, not to its place on the disk. You can move and rename
  song folders without losing it.

These results are no records:

- a song in which somebody changed the difficulty
- a [medley](medley.md)
- the result of a player whose microphone was not working
- a song without the [line bonus](settings.md#line-bonus), or with
  [Sing together](settings.md#sing-together)
- a contest round that ended early, used a handicap or was played outside the
  [twelve modes with song records](modes.md#song-records)

## Results from UltraStar

UltraStar Deluxe keeps its results in the file `Ultrastar.db`. Drop this file on the window in the
statistics, the main menu with its pages or the settings, or choose **Import / Export** at the end of the bar on the left and then
**Import results**. **Settings → Song selection → Results from UltraStar** opens the same dialog. The file is only read.

You find it here, unless UltraStar was only unpacked. Then it is beside the program:

| System | Folder |
|---|---|
| Windows | `%APPDATA%\ultrastardx` |
| macOS | `~/Library/Application Support/UltraStar Deluxe`, in old versions `UltraStarDeluxe` with a number |
| Linux | `~/.ultrastardx` |

Before anything is saved, you see what fits:

- UltraStar knows singers only by name. Choose for each name one of your profiles or a new profile, or
  keep the name. A name counts in the statistics just like a profile. A profile with the same name is suggested.
- Songs are found by artist and title. If several of your songs have the same names, you choose the right one.
- Results without a song are kept and wait until the song is in your folders.
- If the file has rows that are no usable result, for example without points, you see how many. They are left out.

The results then count like all others: beside the song, in the lists of best results, and as the record that you
have to beat. UltraStar has slightly other rules for points. A duet counts for the part that was sung.

When the import is finished, **Show the results** opens them. They have their own page in the
statistics. Records, averages, charts and the numbers that say how often a song was played and how often somebody
sang cover both games. Results of one song with the same time belong to one round. **History** contains only what was
sung here. The page of a player or a song also lists the results from UltraStar.

You can import the same file again, for example after another evening with UltraStar. Nothing appears twice, and your
answers from the last time are chosen already.
**Remove imported results** takes all of them out again.

**Import / Export → Export results** writes everything into a new file `Ultrastar.db`: what was sung here, and what
came from UltraStar. Only results that count here are in it. If the folder has such a file already, the new one gets
a number, and the old one stays as it is. At the end you see the name of the new file and its folder. To use it, quit UltraStar, keep a copy of its own file, and put the new one
in its place with the name `Ultrastar.db`. If you have not imported your results from UltraStar before, they are
not in the new file. It also has no ratings of songs, and how often a song was played is what the results say.

<!-- id: DeleteResults -->
## Deleting results

Choose a row and press `Delete`, or open **Delete results** in the bar on the left. With the mouse, click your
way to the round, and there on the singer. You see what can be deleted from this row, and how many results that is:

- only this result
- all of this day
- all of this song; a duet and its version for one singer are two songs
- all of this singer
- all results

Then the game asks once more.

- Whoever sang along keeps their result and what they won or lost in a contest. A round without results goes away,
  and a contest goes with its last round. Its final standings stay until then.
- In Challenges that were sung with version 1.4.2 or older, a duel only counts while both results are there.
- Profiles stay. How to delete them is described under [Profiles](players.md#profiles).
- Results from UltraStar go, too. A new import of the same file brings them back.

Before the first deletion after each start, the game copies all statistics into the file
`statistics.before-delete.sqlite3`. It takes the place of the last copy. If the copy cannot be written, nothing is
deleted. To get everything back, quit the game, delete the file `statistics.sqlite3` in its
[data folder](data.md#where-it-is) and, if they are there, the two files that end with `-wal` and `-shm`. Then
give the copy the name `statistics.sqlite3`. What was sung since the copy is missing then.

## When a result cannot be saved

The game says so. `F5` tries again, `F6` goes on without recording. If you quit while
results are still unsaved, the statistics open with a warning. `Q` then quits without
saving them.

---

*This page was written with AI. See [Made with AI](about.md#made-with-ai).*
