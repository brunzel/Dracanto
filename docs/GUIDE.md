# Dracanto player guide

Press `F1` on any screen or choose **Help for this screen** from the controller's
**Actions and help** menu. The table of keyboard shortcuts and controller buttons comes
first, followed by instructions for the current screen. Scroll immediately with the arrows
or D-pad. Press Left to browse the page list and Right to return to the text.
In the song editor, `F1` opens
the command list where you can also change the keys. The links below open the articles.

For a short overview, see the [README](../README.md). To build the game from source, see
[DEVELOPMENT.md](DEVELOPMENT.md).

[Install](#install) · [First start](#first-start) · [Song library](#song-library) ·
[All pages](#all-pages) · [Edit a song](#edit-a-song) · [Controls](#controls) ·
[Languages](#languages) · [Troubleshooting](#troubleshooting)

## Install

Unpack the archive for your computer and start the game. It needs no installer and no extra
runtime. Your settings and results are in your user folder; to keep them beside the program
instead, see [Take the game along](help/en/data.md#take-the-game-along).

| Your computer | The file name contains |
|---|---|
| Mac with Apple Silicon, macOS 11 or later | `macos-arm64` |
| Mac with Intel processor, macOS 11 or later | `macos-x64` |
| PC with Intel or AMD processor, 64-bit Windows 10 or later | `windows-x64` |
| Windows 11 on ARM, also in a virtual machine on a Mac | `windows-arm64` |
| Linux PC with Intel or AMD processor | `linux-x64` |
| Linux on 64-bit ARM | `linux-arm64` |
| NVIDIA Jetson Xavier NX (JetPack 5) or Orin NX (JetPack 7) | `linux-jetson-r35` or `linux-jetson-r39` |

Dracanto comes without music. You bring your own [songs](#song-library).

On the page of the release, GitHub shows the SHA-256 checksum of each file. Compare it if
you want to be sure that the download is complete and unchanged.

### Updating

Close Dracanto before replacing it. The new version reads your existing settings, profiles
and results from the [data folder](help/en/data.md). If you keep your songs beside the game,
keep the `Songs` folder. For a portable game, keep `portable.txt` and the whole `Data` folder
there too. The `contests` folder inside it holds the games you can continue later.

### macOS

1. Unpack the ZIP file and move `Dracanto.app` to your Applications folder.
2. Double-click the app. It is not notarized by Apple, so macOS stops it the
   first time.
3. Open **System Settings → Privacy & Security**, scroll down and choose
   **Open Anyway**. On macOS 14 and earlier you can also right-click the app
   and choose **Open**.
4. Allow microphone access when macOS asks for it. Without it the game cannot
   hear you. It asks for the camera only when you switch one on.

### Windows

1. Extract the **whole** ZIP file into a folder of its own that you may write
   to, for example in your user folder. Keep `Dracanto.exe` and the DLL files
   together.
2. Run `Dracanto.exe`.
3. The program is not signed. If Windows SmartScreen appears, choose
   **More info → Run anyway**.

The game names the graphics card and reports songs that it could not read. To
see these messages, start it in a command prompt with `Dracanto.exe 2> log.txt`
and open `log.txt`.

Use the package that matches your processor, and do not mix files of the two
packages.

### Linux

Unpack the archive, change into its folder and start the game there:

```sh
tar -xzf Dracanto-*-linux-x64.tar.gz
cd Dracanto-*-linux-x64
./dracanto
```

You need a desktop session (X11 or Wayland) and a working graphics driver. The
packages are built on Ubuntu 20.04, so your distribution should be at least
that recent.

**NVIDIA Jetson.** There are two packages of their own: `linux-jetson-r35` for the
Xavier NX (JetPack 5) and `linux-jetson-r39` for the Orin NX (JetPack 7). They are not
interchangeable. The video chip decodes the videos if NVIDIA's GStreamer packages are
installed, which JetPack normally brings along. The game needs a running desktop session
and starts in full screen. When a display is connected over HDMI, sound goes there. This
needs `pactl`:

```sh
sudo apt install pulseaudio-utils
```

To start the game over SSH on the display of the Jetson, use
`DISPLAY=:0 ./dracanto`. Your user must belong to the groups `audio`, `video`
and `render`.

## First start

1. **Add songs.** Put your song folders into the [song library](#song-library) and start
   the game.
2. **Check the microphones.** Open **Settings → Microphones → Assign and test
   microphones** and sing into each of them. The level of its player must move.
3. **Choose your language** under **Settings → General → Language**.
4. **Sing.** Choose **Sing** in the main menu, then **Normal**, the players and a song.

[First steps](help/en/getting-started.md) shows the main menu and how to find your way.

## Song library

Dracanto reads songs in the UltraStar format, which many karaoke games share. The
[README](../README.md#where-to-get-songs) shows where to get some.

| System | Song library |
|---|---|
| macOS, started from the Finder | `Dracanto` in your Music folder (`~/Music/Dracanto`); the game creates it at the first start |
| Windows, Linux | `Songs` in the folder in which you start the game, otherwise `Songs` beside the program |
| [Portable game](help/en/data.md#take-the-game-along), every system | `Songs` beside the program; the game creates it |

Your songs can also stay where they are. Add up to 32 more folders under **Settings →
Song selection → Song folders**, or name them when you start the game:

```sh
# macOS
open Dracanto.app --args --songs /path/to/songs

# Linux
./dracanto /path/to/songs
```

On Windows, drag your folder onto `Dracanto.exe`. How a song folder has to look, and
why a song may be missing, is in [Songs](help/en/songs.md). The format of the charts is
described in [SONG-FORMAT.md](SONG-FORMAT.md).

## All pages

**Sing**

| Page | What it explains |
|---|---|
| [Players](help/en/players.md) | one to six singers, profiles and guests |
| [Song selection](help/en/song-selection.md) | search, groups, order and favorites |
| [Playlists](help/en/playlists.md) | your own lists, also from other games |
| [Singing](help/en/singing.md) | what the screen shows, keys and pause |
| [Duets](help/en/duets.md) | songs with two parts |
| [Scoring and results](help/en/scoring.md) | points, difficulty, stars and mic delay |

**Play together**

| Page | What it explains |
|---|---|
| [Challenge](help/en/challenge.md) | 2 to 24 people, or a league of 2 to 8 teams |
| [Players](help/en/party.md#players) | change singers and resume a contest |
| [Tic Tac Toe](help/en/party.md#tic-tac-toe) | two teams sing for a line |
| [Tournament](help/en/party.md#tournament) | knockout duels for 3 to 16 people or [groups of up to six](help/en/party.md#group-tournament) for 3 to 32 |
| [Teams](help/en/party.md) | two or three teams of one to ten people |
| [Open Mic](help/en/open-mic.md) | guests choose songs on their phones and sing with them |
| [All modes](help/en/modes.md) | the rules of all 39 modes |
| [Medley](help/en/medley.md) | short parts of several songs in a row |
| [Karaoke](help/en/karaoke.md) | large lyrics, without points and microphones |
| [Statistics](help/en/statistics.md) | records, history and players |

**Set up**

| Page | What it explains |
|---|---|
| [Songs](help/en/songs.md) | song library, folders and files |
| [Microphones](help/en/microphones.md) | assign, test and adjust them |
| [Gamepad](help/en/gamepad.md) | Xbox, PlayStation and other controllers |
| [Camera and recordings](help/en/camera-and-recording.md) | yourselves in place of the video, and your voices as files |
| [Settings](help/en/settings.md) | every setting |
| [Themes and Canti](help/en/themes.md) | colors, your own theme, and the dragon |

**Look it up**

| Page | What it explains |
|---|---|
| [Keys at a glance](help/en/keys.md) | all keys of all screens |
| [Song editor](help/en/editor.md) | correct notes and lyrics |
| [Data and start options](help/en/data.md) | where your data is, backup, options for the start |
| [Troubleshooting](help/en/troubleshooting.md) | what to do when something does not work |
| [About Dracanto](help/en/about.md) | how it was made, and the work of others |

You can also read these pages in [German](help/de/getting-started.md),
[Spanish](help/es/getting-started.md) and [French](help/fr/getting-started.md).

## Edit a song

Choose a song in the song selection and press `Cmd+E` on macOS or `Ctrl+E` on Windows and Linux. The editor
corrects notes, lyrics, line breaks, BPM, GAP, preview and medley, and makes duets. The
page [Song editor](help/en/editor.md) explains it, with all its keys and how to change
them.

- The game changes no song file by itself. Only the editor writes into one, and only when
  you save.
- The first save keeps the file from before as `Artist - Title.txt.bak`.

## Controls

These are the most common controls. [Keys at a glance](help/en/keys.md) lists shortcuts by screen.

| Key | Effect |
|---|---|
| Arrow keys, `Tab`, `Shift+Tab` | move |
| `Enter` | choose |
| `Esc` or right-click | back |
| `F1` | help for this screen; in the song editor its commands and keys |
| `F10` | the picture for phones as microphones |
| `F12` or `Print Screen` | save a picture of the screen |
| `Cmd+F` (macOS), `F11` (Windows, Linux) | full screen on or off |

With the mouse, click anything you see. The wheel scrolls lists and browses songs. The
pointer hides after three seconds. On a [gamepad](help/en/gamepad.md), **View** or **Share/Create**
opens the actions for the current screen, including the [editor](help/en/editor.md#with-a-controller).
Press Y or Triangle for the phone QR code in the main menu, Sing, Party and contest setup.
In contests, LT/L2 opens microphone settings during setup and song selection. RT/R2 opens
the standings or board from the round.
On the round page, sing a note to check the pitch trace and input level beside each singer.
While singing, Menu/Options pauses or resumes the song. LB/L1 changes the view where available.
RB/R1 toggles the original vocals. LT/L2 and RT/R2 adjust their level even while paused.

Pausing stops the score and fades out the sound. When you resume, video and sound play
together during the countdown. The lyrics and notes stay where you paused. Singing and
scoring continue from that exact position when the number disappears.

The keys that you need most often:

| Where | Key | Effect |
|---|---|---|
| Everywhere with music | `Page Up` `Page Down` | volume |
| Song selection | typing | search |
| | `Tab` | random song |
| | `F3` / `F4` / `F6` | favorite / other groups / other order |
| | `F5` / `Shift+F5` | song into the playlist or out / choose the playlist |
| | `F7` | playback without singing |
| | `F8` | menu of the song |
| | `Cmd+R` (macOS), `Ctrl+R` (Windows, Linux) | read the songs again |
| | `F2` / `F9` | medley of 5 random songs / with this song |
| Singing | `P` or `Space` | pause |
| | `S` | skip a long break |
| | `V` | view: everything, notes and lyrics, or lyrics only |
| | `N` / `L` | hide more and more / hide the lyrics; outside contests |
| | `W` | camera on or off |
| | `K` | toggle the backing or reduce the stereo center |
| | `U` / `I` | less / more original singing (5 percentage points) |
| | `E` | settings; the song waits |
| | `Esc` | leave |

The buttons at the top show the selected view and the original vocal level. In both
Normal and Retro, `V` switches from full score displays to compact names and scores,
then to lyrics only. Contests skip the last view.

**Original vocals.** Open **Settings → Sound → Vocal separation** to enable the model
or choose **Benchmark** to measure performance and compare two samples. Only an explicit
test updates the saved speed and loading time. **Sound** shows the last speed beside the switch.

Use the pause menu arrows or press `U` and `I` to adjust the vocal level in five-point
steps. This works with a backing track and with the stereo center filter. `K` temporarily
switches the level. The singing screen shows the source and percentage for five seconds
when reduction starts or changes. The pause menu always shows the setting.

## Languages

Dracanto speaks 21 languages: English, Deutsch, Español, Français, Italiano, 简体中文,
हिन्दी, বাংলা, Português (Brasil), Bahasa Indonesia, Русский, 日本語, Naijá, मराठी,
Tiếng Việt, తెలుగు, Kiswahili, Hausa, Türkçe, Tagalog and தமிழ்.

A new language applies at once. Song titles, lyrics and player names stay as they are.
Full help is available in [English](help/en/getting-started.md), [German](help/de/getting-started.md),
[Spanish](help/es/getting-started.md) and [French](help/fr/getting-started.md).
The keyboard overview supports all 21 languages. If a translation sounds wrong, [LOCALIZATION.md](LOCALIZATION.md)
explains how to improve it.

## Troubleshooting

The page [Troubleshooting](help/en/troubleshooting.md) helps when songs are missing, a
microphone is silent, the timing is wrong or a result cannot be saved. When the game does
not start, or the reason is outside of it, look here.

**The game does not start and names a graphics driver.** It needs Metal, Direct3D 12,
Vulkan or OpenGL. Install the current driver of your graphics card.

**Everything is slow on Windows.** Start the game with `Dracanto.exe 2> log.txt` and read
the line `Dracanto graphics` in `log.txt`. If it says `Cpu`, Windows has no graphics driver
for the game. Install the driver of your graphics card, or turn on 3D acceleration in your
virtual machine.

**There is no sound.** The game plays on the default output of the system. Choose the right
one there. On Linux you can also set `RSING_AUDIO_OUTPUT`.

**The video stays black.** Switch off **Settings → Advanced → Hardware video decoding**. A
song without a working video shows its background picture or its cover.

**The picture is late on a TV.** Turn on the game mode of the TV first. If that is not
enough, change the [picture offset](help/en/settings.md#picture-offset).

**The screen turns off during a song.** On macOS and Windows the game prevents this. On
Linux, turn off the energy saving of the display while you sing.

**Statistics are unavailable.** Run Dracanto only once at a time. Then check that the disk
has free space and press `F5`.

---

*This text was written with AI. See [Made with AI](../README.md#made-with-ai).*
