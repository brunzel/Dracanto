# Statistics

**Stats** in the main menu shows what was sung on this computer. Only songs that were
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
| **Singing stars** | players by number of performances; open one for the details |
| **Best average** | players by their average, for each difficulty |
| **Challenge** | wins and finished tournaments |
| **History** | everything that was sung |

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
- `Up` and `Down` in the bar on the left change the page, `Right` leads into it, `Left` back.
- `Enter` on a column title sorts by it, once more reverses the order.
- `Enter` on an artist shows the songs of this artist.
- `F2` shows one player only.
- **Filters** narrows the list by group, difficulty, mode and more. **Reset filters**
  shows everything again.

## How it counts

- One song with four singers is one play and four performances.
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
- a round of a Challenge or a [party](party.md) that was changed by its [mode](modes.md) or the handicap, or
  that was left early

## Results from UltraStar

UltraStar Deluxe keeps its results in the file `Ultrastar.db`. Drop this file on the window in the
statistics, the main menu or the settings, or choose **Import / Export** at the end of the bar on the left and then
**Import results**. **Settings → Songs → Results from UltraStar** opens the same dialog. The file is only read.

You find it here, unless UltraStar was only unpacked. Then it is beside the program:

| System | Folder |
|---|---|
| Windows | `%APPDATA%\ultrastardx` |
| macOS | `~/Library/Application Support/UltraStar Deluxe`, in old versions `UltraStarDeluxe` with a number |
| Linux | `~/.ultrastardx` |

Before anything is saved, you see what fits:

- UltraStar knows singers only by name. Choose for each name one of your profiles, a new profile, or **Guest**.
  A profile with the same name is suggested.
- Songs are found by artist and title. If several of your songs have the same names, you choose the right one.
- Results without a song are kept and wait until the song is in your folders.

The results then count like all others: beside the song, in the lists of best results, and as the record that you
have to beat. UltraStar has slightly other rules for points. A duet counts for the part that was sung.

When the import is finished, **Show the results** opens them. They have their own page in the
statistics. Records, charts and the numbers that say how often a song was played and how often somebody sang cover
both games. Results of one song with the same time belong to one round. Whoever stayed a guest in the import is not
listed under **Singing stars**. **Best average** and **History** contain only what was sung here. The page of a
player or a song also lists the results from UltraStar.

You can import the same file again, for example after another evening with UltraStar. Nothing appears twice.
**Remove imported results** takes all of them out again.

**Import / Export → Export results** writes everything into a new file `Ultrastar.db`: what was sung here, and what
came from UltraStar. Only results that count here are in it. If the folder has such a file already, the new one gets
a number, and the old one stays as it is. At the end you see the name of the new file and its folder. To use it, quit UltraStar, keep a copy of its own file, and put the new one
in its place with the name `Ultrastar.db`. If you have not imported your results from UltraStar before, they are
not in the new file.

## When a result cannot be saved

The game says so. `F5` tries again, `F6` goes on without recording. If you quit while
results are still unsaved, the statistics open with a warning. `Q` then quits without
saving them.

---

*This page was written with AI. See [Made with AI](about.md#made-with-ai).*
