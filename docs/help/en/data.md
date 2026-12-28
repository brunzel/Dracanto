# Data and start options

## Where it is

Dracanto keeps its data in one folder:

| System | Folder |
|---|---|
| macOS | `~/Library/Application Support/rsing/` |
| Windows | `%APPDATA%\rsing\` |
| Linux | `~/.config/rsing/` |

Everything stays on your computer. The game sends nothing to the internet. Only when you use
[phones](open-mic.md), it opens a page in your own network: whoever has scanned the picture sees the
list of songs and the names and wishes of the guests there, and can
listen to songs and read their lyrics.

| File | Content |
|---|---|
| `settings.json` | settings, favorites and the choice of microphones |
| `playlists.json` | your [playlists](playlists.md) |
| `statistics.sqlite3` | profiles, history and records |
| `statistics.before-….sqlite3` | a copy from before a newer version of the game changed the statistics; you can delete it when everything works |
| `editor-shortcuts.json` | keys that you changed in the song editor |
| `phones` | key and certificate for the page of the [phones](open-mic.md), and which phones are microphones; if you delete the folder while the game is closed, printed pictures are no longer valid |
| `Themes` | a folder for your own [themes](themes.md); you create it yourself |
| `settings.json.bak` | a settings file that could not be read; the game then began with the usual settings |
| `recovery` | a folder with unsaved work from the song editor; below its first line, each file is a complete song file; if you delete the folder, this work is lost |

[Pictures of the screen](camera-and-recording.md#pictures-of-the-screen), the session log and
[recorded voices](camera-and-recording.md#record-the-voices) are not in this folder. Normally, they are in
folders called `Dracanto` inside your pictures and your music.

## Make a backup

Close the game and copy the whole folder. This does not save your songs, pictures and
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
