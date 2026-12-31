# Data and start options

## Where it is

Dracanto keeps its data in one folder:

| System | Folder |
|---|---|
| macOS | `~/Library/Application Support/rsing/` |
| Windows | `%APPDATA%\rsing\` |
| Linux | `~/.config/rsing/` |

Everything stays on your computer. The game sends nothing to the internet. It downloads one file, and
only if you confirm it: the model for the [vocal separation](settings.md#vocal-separation).

When you use [phones](open-mic.md), the game opens a page in your own network: whoever has scanned the
picture sees the list of songs and the names and wishes of the guests there, and can listen to songs and
read their lyrics.

| File | Content |
|---|---|
| `settings.json` | settings, favorites, the choice of microphones and their delays |
| `playlists.json` | your [playlists](playlists.md) |
| `statistics.sqlite3` | profiles, history and records |
| `contests` | saved games for Challenge, League, Teams, Tic Tac Toe and tournaments. Each has its own file. [How to continue](party.md#continue-later) |
| `statistics.before-….sqlite3` | a copy from before a newer version of the game changed the statistics; you can delete it when everything works |
| `statistics.before-delete.sqlite3` | a copy from before you [deleted results](statistics.md#deleting-results) |
| `song-files.json` | which songs your files held when the game read them the last time; with it, your results stay with a song that you change in another program |
| `editor-shortcuts.json` | keys that you changed in the song editor |
| `phones` | key and certificate for the page of the [phones](open-mic.md), and which phones are microphones; also the [last evening](open-mic.md#go-on-another-day) of Open Mic (`evening.json`); if you delete the folder while the game is closed, printed pictures are no longer valid |
| `models` | the model for the [vocal separation](settings.md#vocal-separation), 84 MB, if you have downloaded it |
| `backing-cache` | songs without their voice, made by the vocal separation, up to 2 GiB; close the game before you delete the folder; the game makes them again |
| `Themes` | a folder for your own [themes](themes.md); you create it yourself |
| `settings.json.bak` | a settings file that could not be read; the game then began with the usual settings |
| `recovery` | a folder with unsaved work from the song editor; below its first line, each file is a complete song file; if you delete the folder, this work is lost |

[Pictures of the screen](camera-and-recording.md#pictures-of-the-screen), the session log and
[recorded voices](camera-and-recording.md#record-the-voices) are not in this folder. Normally, they are in
folders called `Dracanto` inside your pictures and your music.

<!-- id: Portable -->
## Take the game along

Dracanto can keep everything beside the program, for example on a USB stick:

1. Unpack the game into a folder in which you may write, not into `Program Files`.
2. Make an empty text file with the name `portable.txt` beside the program. On a Mac, put it beside
   `Dracanto.app`.
3. Start the game.

Everything from the table above is now in the folder `Data` beside the program. Unless you choose
another [folder for pictures and logs](settings.md#folder-for-pictures-and-logs), pictures, recordings
and the session log go there as well. The main folder of your songs is `Songs` beside the program.

If you have played on this computer before, the game asks at the first start whether it shall copy
your settings, profiles and results. The original stays where it is. Songs are not copied. Then the game starts again.

[Song folders](settings.md#song-folders) on the same drive are found again when the drive gets
another letter or name on the next computer.

If the game cannot write in its folder, it says so and does not start. Then move the folder of the
game to another place, or delete `portable.txt`. The option `--data` comes before `portable.txt`.

**Mac:** macOS may run an app from the internet at a hidden place until you have moved it. If the game
does not notice `portable.txt`, move `Dracanto.app` to another folder in the Finder and back.

## Make a backup

Close the game and copy the whole folder from [above](#where-it-is), or the folder `Data` of a
[portable game](#take-the-game-along). This does not save your songs, pictures and
recordings. To move to another computer, put the copy in the
same place there.

## Start options

You do not need these for normal use. They change how the game starts. Write them behind the
name of the program:

| Option | Effect |
|---|---|
| a folder, or `--songs FOLDER` | main folder of the songs; the first one counts, more folders are searched as well |
| `--fullscreen`, `--windowed` | start in full screen or in a window |
| `--language CODE` | language for this start, for example `de` |
| `--data FOLDER` | another place for settings, statistics, profiles and themes |
| `--help`, `--version` | show the options or the version |

```sh
./dracanto --fullscreen --language de ~/Karaoke
```

Folders from the setting [Song folders](settings.md#song-folders) are searched as well.

## Environment variables

They come before the settings, and an option comes before them.

| Variable | Effect |
|---|---|
| `RSING_SONGS` | main folder of the songs |
| `RSING_THEMES` | folder with your own themes; the other places are then not searched |
| `RSING_RECORDINGS` | folder for recorded voices |
| `RSING_FULLSCREEN` | `1` starts in full screen, `0` in a window |
| `RSING_VIDEO_HWACCEL` | `none` decodes videos without the graphics card, `auto` is normal |
| `RSING_AUDIO_OUTPUT` | Linux: name of the output; `default` keeps the one of the system |
| `RSING_MIC_FILTER` | Linux: `0` lists all input devices, also those that are usually not microphones |
| `RSING_FRAME_STATS` | `1` prints frame times to the terminal every second |

`RSING_VIDEO_HWACCEL` can also name the methods to try, separated by commas:

| System | Methods |
|---|---|
| macOS | `videotoolbox` |
| Windows | `d3d11va`, `dxva2`, `qsv`, `cuda`, `vulkan` |
| Linux | `cuda`, `vaapi`, `vdpau`, `drm`, `vulkan` |
| NVIDIA Jetson | `jetson` |

The packages from the download page know `d3d11va` and `dxva2` on Windows, and `cuda` (NVIDIA) and
`vulkan` on Linux. On a Jetson, every package for ARM knows `jetson`. The other methods need a game
that you have built yourself.

Example for Linux:

```sh
RSING_FULLSCREEN=1 RSING_SONGS=~/Karaoke ./dracanto
```

Example for Windows, in the command prompt:

```bat
set RSING_FULLSCREEN=1
Dracanto.exe
```

---

*This page was written with AI. See [Made with AI](about.md#made-with-ai).*
