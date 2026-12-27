<div align="center">

**English** · [Deutsch](README.de.md)

# Dracanto

Karaoke for songs in the UltraStar format, for one to six singers (four in version 1.1.1),
on macOS, Windows and Linux.

With Dracanto, the developer of the CMD version of [UltraStar Deluxe](https://usdx.eu)
(Challenge, Medley & Duet Mod) puts that version on a new technical level. Dracanto is a
new program, written in Rust: the graphics card draws the screen and, where it can, decodes
the videos. It takes over rules and functions of the mod, not its code. The developer also
developed [Vocaluxe](https://vocaluxe.org). Both earlier projects had other contributors too.

![Version](https://img.shields.io/badge/version-1.1.1-FF82BD)
![Platforms](https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-AD94FF)
![Languages](https://img.shields.io/badge/languages-21-71E9CF)
![License](https://img.shields.io/badge/license-MIT-FFC857)

[Download](#download) · [Features](#features) · [Songs](#songs) · [Controls](#controls) · [Community](#community) · [Player guide](docs/GUIDE.md) · [Build it yourself](#build-it-yourself) · [Made with AI](#made-with-ai)

https://github.com/user-attachments/assets/0a627fd4-d880-4357-bcfe-998c5b7427e5

**New in 1.1: the song editor and duets**

https://github.com/user-attachments/assets/c0775145-8170-427b-8e15-d77523ffc0d4

<sub>GitHub plays the videos without sound at first: switch the sound on in the player. Both
are also here in 1920×1080: [the game](promo/Dracanto.mp4), [song editor and
duets](promo/Dracanto-editor.mp4). Program, texts, pictures, music and videos were
[made with AI](#made-with-ai).</sub>

</div>

## Features

Entries with **(next)** are not in version 1.1.1. They are in the source code and come with
the next version.

**Singing**

- 1 to 4 singers at once, 5 and 6 **(next)**. Everybody has a difficulty of their own: *Easy*
  accepts notes that are up to two semitones off, *Medium* one, *Hard* none. The octave does
  not matter. Every song gives up to 10,000 points.
- Arrows show whether to sing higher or lower. A meter shows how much of the bonus for the
  line you have. A trophy appears when you beat the stored record at your difficulty.
- Duets: two parts with their own notes and lyrics, one above the other. You choose who sings
  which part during the countdown.
- One note sheet for all, or one for each singer **(next)**. `V` shows
  only the lyrics during the song. `N` hides notes, points, lyrics and time one after the other **(next)**.
- A camera picture in place of the video, and a recording of every voice as a WAV file. Both
  are off until you switch them on **(next)**.
- The results show the points for notes, golden notes and line bonus, how well each line was
  sung, and with several singers, who was ahead at which time.

**Song selection**

- The search looks in titles, artists and lyrics. There are groups for favorites, duets, the
  50 most sung songs, songs that nobody has finished, and songs whose text file changed in the
  last 30 days.
- After them come the folders of your library. Instead of folders, the groups can stand for
  genre, decade, language, edition or first letter **(next)**.
- Playlists, with import and export of `.upl` files **(next)**.

**Playing together**

- Challenge: a tournament for 2 to 9 people with two microphones. Normally everybody meets
  everybody twice. The songs are drawn, and jokers draw another one. A win gives 2 points, a
  draw 1. The rules follow the mod for UltraStar Deluxe; the order of the pairs is different.
- Party: two or three teams of one to four singers, 2 to 32 rounds **(next)**.
- 35 modes for party and Challenge, for example without visible notes, first to 5,000 points,
  or a rating bar that must not fall too low. You choose which of them can come **(next)**.
- Medley: parts of several songs in a row. It uses the part that the song file marks, otherwise
  20 to 75 seconds that the game chooses. Up to 90 songs **(next)**, 20 in version 1.1.1.

**Tools and settings**

- Song editor: change notes, lyrics and timing while the song plays. Sing a note and press
  `N`: the selected note gets the pitch that you sang, in its own octave. A song can become a
  duet. The first save keeps a copy of the original file.
- A MIDI file can become a song file, and a check names the mistakes in a song file **(next)**.
- Statistics on your computer: records for every song, a history for players with a profile,
  and the wins in Challenge.
- Six color themes, a seventh **(next)**, or your own in a YAML file. 21 languages, translated
  with AI.
- Settings in twelve categories, control with a gamepad on every screen except the song editor,
  and a help with pictures under `F1`, in English and German **(next)**.

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/song-select.jpg" alt="Song selection with search and preview"><br><sub><b>Choose</b>: covers, groups, difficulty and a preview</sub></td>
    <td width="50%"><img src="docs/screenshots/gameplay.jpg" alt="Two singers with notes, streaks and Canti"><br><sub><b>Sing</b>: notes, voices, stars and streaks</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/results.jpg" alt="Results of four players"><br><sub><b>Compare</b>: points, stars and the course of the round</sub></td>
    <td width="50%"><img src="docs/screenshots/themes.jpg" alt="The six built-in themes"><br><sub><b>Six themes</b>: Starlight, Aurora, Afterglow, Midnight, Warm Sand and Sage</sub></td>
  </tr>
</table>

<sub>The songs, artists and singers in the pictures and videos are invented and
[made with AI](#made-with-ai).</sub>

## Download

Get the file for your computer from the
[releases](https://github.com/brunzel/Dracanto/releases). There is nothing to
install: unpack it and start the game.

| Your computer | File |
|---|---|
| Mac with Apple Silicon, macOS 11 or later | `Dracanto-1.1.1-macos-arm64.zip` |
| Mac with Intel processor, macOS 11 or later | `Dracanto-1.1.1-macos-x64.zip` |
| PC with Intel or AMD processor, Windows 10 or later | `Dracanto-1.1.1-windows-x64.zip` |
| Windows 11 on ARM | `Dracanto-1.1.1-windows-arm64.zip` |
| Linux PC with Intel or AMD processor | `Dracanto-1.1.1-linux-x64.tar.gz` |
| Linux on 64-bit ARM | `Dracanto-1.1.1-linux-arm64.tar.gz` |

Linux needs glibc 2.31 or later, for example Ubuntu 20.04.

The programs are not signed by a registered developer. macOS and Windows may block the first
start:

- **macOS:** open Dracanto once and close the message. Then open **System Settings → Privacy &
  Security** and choose **Open Anyway**. Allow microphone access when macOS asks.
- **Windows:** choose **More info → Run anyway**.

The [guide](docs/GUIDE.md#install) has all steps and
[help for problems](docs/GUIDE.md#troubleshooting).

## Songs

Dracanto plays songs in the
[UltraStar format](docs/SONG-FORMAT.md): a text file with the notes, and an
audio file. Video, cover and background are optional. Put the song folders here:

| System | Folder |
|---|---|
| macOS | `Music/Dracanto` in your home folder |
| Windows, Linux | `Songs` beside the program |

```text
Songs/
├── Pop/
│   └── Artist - Title/
│       ├── Artist - Title.txt     notes and lyrics
│       ├── Artist - Title.mp3     audio
│       ├── Artist - Title.mp4     video (optional)
│       └── cover.jpg              cover (optional)
└── Rock/
    └── …
```

Only the [song editor](docs/GUIDE.md#edit-a-song) changes song files, and only when you save.
You can use other folders too, see [Song library](docs/GUIDE.md#song-library).

### Where to get songs

Dracanto comes without music. Two sources:

1. **Songs whose authors allow it.** The Performous project offers
   [songs](https://performous.org/songs) with music and notes under Creative
   Commons and similar licenses. Most of them are for non-commercial use only.
2. **Notes you write yourself,** for music that you made or may use. You can begin a
   new song with the editor of [UltraStar Deluxe](https://usdx.eu), for example.

If the notes are wrong somewhere, or your recording starts earlier or later than
they do, correct them in the [song editor](docs/GUIDE.md#edit-a-song) of Dracanto:
`Ctrl+E` opens the selected song, and `9` and `0` move the start (GAP).

The community also collects note files in the UltraStar Song Database,
[usdb.animux.de](https://usdb.animux.de). You need a free account, and the music is
not included. The files contain the lyrics of the songs, and the site states no
license for them. Whether you may use them depends on the law of your country, so
please check that first.

Music and lyrics belong to their authors. Singing in public may need permission
too, in Germany for example from GEMA. Please share no protected files in this
project.

### Microphones

You can plug in microphones before or after the start. Dracanto assigns them by itself. The
level and pitch of each one are under **Settings → Microphones**, from the next version on under
**Settings → Microphones → Assign and test microphones**.

## Controls

| Where | Keys |
|---|---|
| Menus | `↑` `↓` choose · `Enter` select · `Esc` back |
| Song selection | `←` `→` browse · `↑` `↓` group · type to search · `Tab` random · `Enter` sing · `Ctrl+E` edit the song |
| Singing | `P` or `Space` pause · `S` skip a break · `D` difficulty for everybody · `Esc` leave |
| Everywhere | `F1` help (next version, not in the song editor) · `F11`, on a Mac `Cmd+F`: full screen |

The mouse works on every screen. More keys are in the
[guide](docs/GUIDE.md#controls) and in the [list of keys](docs/help/en/keys.md).

## Canti

<p align="center"><img src="docs/screenshots/canti.jpg" alt="Canti holding his microphone, singing, jumping for joy and breathing fire" width="900"></p>

Canti is an animated 3D dragon with 18 animations. He appears in the menus and, with one or
two singers, beside the notes. He sings along to the previews, counts you in, jumps after ten
hits in a row and bows on the results. After 45 seconds without input he falls asleep in most
menus. Each built-in theme gives him another accessory.

You can switch him off in the settings. All animations are under **Settings → Meet Canti**, from
the next version on under **Settings → General → Meet Canti**.

## Community

Questions and ideas: on Discord, in the
[UltraStar / Vocaluxe / Performous Community](https://discord.gg/M9FuYY3gCr).
Report bugs under [issues](https://github.com/brunzel/Dracanto/issues).

## Build it yourself

On a Mac you need [Rust](https://rustup.rs) 1.89 or later, [Homebrew](https://brew.sh) and
Apple's command line tools (`xcode-select --install`):

```sh
brew install ffmpeg pkg-config
git clone https://github.com/brunzel/Dracanto.git
cd Dracanto
cargo run --release -p rsing-bin -- /path/to/songs
```

[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) covers Windows and Linux, the tests
and the scripts that build the packages.

| Document | Contents |
|---|---|
| [Player guide](docs/GUIDE.md) | installing, first steps, and links to all pages of the help |
| [Development](docs/DEVELOPMENT.md) | building, testing, packages |
| [Architecture](docs/ARCHITECTURE.md) | crates, rules and design decisions |
| [Song format](docs/SONG-FORMAT.md) | the UltraStar format and what Dracanto reads |
| [Localization](docs/LOCALIZATION.md) | correcting texts and adding languages |
| [Canti](docs/CANTI.md) | the 3D model and its animations |
| [Comparison](docs/COMPARISON.md) | Dracanto and other karaoke games |
| [Working rules](AGENTS.md) | for contributors and coding agents |
| [Changelog](CHANGELOG.md) | what is in each version |

## Made with AI

Dracanto was made with artificial intelligence. AI tools generated:

- the program code and the tests,
- the texts: this page, the documents and the 21 languages of the game. Sections 1 to 7 of the
  [song format](docs/SONG-FORMAT.md) are adapted from the UltraStar format project,
- the pictures: Canti's 3D model, the icons and the look of the game,
- the promo videos with their songs: music, lyrics, singing voices, covers. The artists
  and the singers whose scores you see are invented.

The author gave the instructions, made the decisions and tried the results. AI
makes mistakes, in translations too: a native speaker revised parts of the German text,
nobody has done so for the other translations. If you find a mistake, please
[tell us](https://github.com/brunzel/Dracanto/issues).

The game itself contains no AI. It measures the pitch of your voice on your computer with the
YIN algorithm and sends no data. The fonts, the applause, FFmpeg and
the libraries are the work of [other people](THIRD-PARTY-NOTICES.md).

## License

Dracanto is published under the [MIT License](LICENSE). Fonts, FFmpeg and other
work of others keep their own licenses; the license of the applause is not known. See
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
