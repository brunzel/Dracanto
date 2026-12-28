# Statistics

**Stats** in the main menu shows what was sung on this computer. Only songs that were
sung to the end count for records and rankings. The history also lists songs that were
stopped.

![The overview of the statistics](pictures/statistics.jpg)

| Tab | Contents |
|---|---|
| **Overview** | totals, the most sung song, the busiest singer and the best result |
| **Song records** | the best result of every song, in duets one for each part |
| **Most sung** | songs by number of plays |
| **Singing stars** | players by number of performances; open one for the details |
| **Challenge** | wins and finished tournaments |
| **History** | everything that was sung |

**Most sung** has four pages: **Songs**, **Artists**, **Never sung** and **With video**. **Singing stars**
has two: **Most songs** and **Best average**. The buttons for them are above the list on the right.

## Find something

- Type to search.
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

UltraStar Deluxe keeps its results in the file `Ultrastar.db`. Drop this file on the window in the main menu or
in the settings, or choose **Settings → Songs → Results from UltraStar → Import results**. The file is only read.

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

When the import is finished, **Show the results** opens them. You find them again in the statistics: **Song
records** has a page **All** with the best result of every song from both games, and a page **UltraStar** with
everything that was imported. How often somebody sang, the average and the history count only what was sung here.

You can import the same file again, for example after another evening with UltraStar. Nothing appears twice.
**Remove imported results** takes all of them out again.

**Export results** writes everything into a new file `Ultrastar.db`: what was sung here, and what came from
UltraStar. Only results that count here are in it. If the folder has such a file already, the new one gets a
number, and the old one stays as it is. To use it, quit UltraStar, keep a copy of its own file, and put the new one
in its place with the name `Ultrastar.db`. If you have not imported your results from UltraStar before, they are
not in the new file.

## When a result cannot be saved

The game says so. `F5` tries again, `F6` goes on without recording. If you quit while
results are still unsaved, the statistics open with a warning. `Q` then quits without
saving them.

---

*This page was written with AI. See [Made with AI](about.md#made-with-ai).*
