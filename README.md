<div align="center">

**English** · [Deutsch](README.de.md)

# Dracanto

Karaoke for songs in the UltraStar format, for one to six singers, on macOS, Windows and Linux.

With Dracanto, the developer of the CMD version of [UltraStar Deluxe](https://usdx.eu)
(Challenge, Medley & Duet Mod) puts that version on a new technical level: as a new
program, written in Rust.

![Version](https://img.shields.io/badge/version-1.5.2-FF82BD)
![Platforms](https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-AD94FF)
![Languages](https://img.shields.io/badge/languages-21-71E9CF)
![License](https://img.shields.io/badge/license-MIT-FFC857)

[Download](#download) · [Features](#features) · [Songs](#songs) · [Microphones](#microphones) · [Controls](#controls) · [Community](#community) · [Player guide](docs/GUIDE.md) · [Build it yourself](#build-it-yourself) · [Made with AI](#made-with-ai)

**The game**

https://github.com/user-attachments/assets/0a627fd4-d880-4357-bcfe-998c5b7427e5

**The song editor and duets**

https://github.com/user-attachments/assets/c0775145-8170-427b-8e15-d77523ffc0d4

<sub>Switch the sound on in the player. In 1920×1080: [the game](promo/Dracanto.mp4),
[song editor and duets](promo/Dracanto-editor.mp4). [Made with AI](#made-with-ai).</sub>

</div>

## Features

**New in 1.5.2** · [Party results](docs/help/en/scoring.md#party-results) show who won each round
and how the scores were calculated. The Top 8 appears only for eligible results.
Full help is now available in Spanish and French. [All changes](CHANGELOG.md#152)

- 1 to 6 singers, difficulty per person
- Duets
- Challenge for 2 to 24 people or a league of 2 to 8 teams, with up to 6 singers at once
- Tic Tac Toe, knockout tournaments for 3 to 16 people and group tournaments for 3 to 32
- Save each contest, change singers and continue another day
- 2 or 3 teams of up to 10 players each
- Open Mic: guests choose songs on their phones
- Phones as microphones, no app needed
- Loudspeaker sound removed from the microphones, their delay measured while you sing
- 39 game modes
- Medley: up to 90 songs
- Karaoke: large lyrics, without points and microphones
- Playlists
- Original vocals quieter or off, optionally with AI that runs only locally, no cloud (HTDemucs)
- Song editor
- Statistics with charts and records
- Results from UltraStar Deluxe: import and export
- Portable, for example on a USB stick
- Gamepad
- 7 themes, 21 languages

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/song-select.jpg" alt="Song selection with search and preview"><br><sub><b>Song selection</b></sub></td>
    <td width="50%"><img src="docs/screenshots/gameplay.jpg" alt="Two singers with notes, streaks and Canti"><br><sub><b>Singing</b></sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/results.jpg" alt="Results of four players"><br><sub><b>Results</b></sub></td>
    <td width="50%"><img src="docs/screenshots/themes.jpg" alt="The seven built-in themes"><br><sub><b>Seven themes</b></sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/help/en/pictures/party-league.jpg" alt="The three teams of a league with their singers"><br><sub><b>League</b></sub></td>
    <td width="50%"><img src="docs/help/en/pictures/party-groups.jpg" alt="The groups and qualifiers in a tournament"><br><sub><b>Group tournament</b></sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/help/en/pictures/party-table.jpg" alt="The standings of the teams beside the plan of all rounds"><br><sub><b>Teams</b></sub></td>
    <td width="50%"><img src="docs/help/en/pictures/six-singers.jpg" alt="Six singers on one note sheet"><br><sub><b>Six singers</b></sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/help/en/pictures/open-mic.jpg" alt="Open Mic: the QR code for the phones, the queue and the guests"><br><sub><b>Open Mic</b></sub></td>
    <td width="50%"><img src="docs/help/en/pictures/statistics.jpg" alt="The overview of the statistics with charts"><br><sub><b>Statistics</b></sub></td>
  </tr>
</table>

<sub>The songs, artists and singers in the pictures and videos are invented and
[made with AI](#made-with-ai).</sub>

**Optional backing tracks.** Under **Settings → Sound → Vocal separation** you can download
HTDemucs and test a local song. This AI separates the singing from the music, so that you can turn the
original vocals down in songs without a backing track. It runs only on your computer, never in a cloud, and is
off by default. No model is included.
See [Sound settings](docs/help/en/settings.md#vocal-separation).

## Download

Get the file for your computer from the
[releases](https://github.com/brunzel/Dracanto/releases). There is nothing to
install: unpack it and start the game.

| Your computer | File |
|---|---|
| Mac with Apple Silicon, macOS 11 or later | `Dracanto-1.5.2-macos-arm64.zip` |
| Mac with Intel processor, macOS 11 or later | `Dracanto-1.5.2-macos-x64.zip` |
| PC with Intel or AMD processor, Windows 10 or later | `Dracanto-1.5.2-windows-x64.zip` |
| Windows 11 on ARM | `Dracanto-1.5.2-windows-arm64.zip` |
| Linux PC with Intel or AMD processor | `Dracanto-1.5.2-linux-x64.tar.gz` |
| Linux on 64-bit ARM | `Dracanto-1.5.2-linux-arm64.tar.gz` |
| NVIDIA Jetson Xavier NX, JetPack 5 | `Dracanto-1.5.2-linux-jetson-r35.tar.gz` |
| NVIDIA Jetson Orin NX, JetPack 7 | `Dracanto-1.5.2-linux-jetson-r39.tar.gz` |

Linux needs glibc 2.31 or later, for example Ubuntu 20.04.

The programs are not signed by a registered developer. macOS and Windows may block the first
start:

- **macOS:** open Dracanto once and close the message. Then open **System Settings → Privacy &
  Security** and choose **Open Anyway**. Allow microphone access when macOS asks.
- **Windows:** choose **More info → Run anyway**.

The [guide](docs/GUIDE.md#install) has all steps and
[help for problems](docs/GUIDE.md#troubleshooting).

**Take it along:** put an empty file `portable.txt` beside the program. Settings, results and songs
then stay in its folder. [More about this](docs/help/en/data.md#take-the-game-along)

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

Other folders work too, see [Song library](docs/GUIDE.md#song-library).

### Where to get songs

Dracanto comes without music.

- **Free songs:** [Performous](https://performous.org/songs) offers songs under Creative Commons
  and similar licenses, most of them for non-commercial use only.
- **Your own songs:** Dracanto turns a MIDI file into a song file (`Ctrl+M` in the song
  selection). Without one, you can begin with [Karedi](https://github.com/Nianna/Karedi), for
  example, a free editor for new songs.
- **Note files of the community:** [usdb.animux.de](https://usdb.animux.de), with a free account
  and without music. The site states no license for the lyrics: check first whether you may use
  them.

If notes and recording do not match, correct them in the
[song editor](docs/GUIDE.md#edit-a-song) (`Cmd+E` on macOS, `Ctrl+E` elsewhere).

Music and lyrics belong to their authors. Singing in public may need permission too, in Germany
for example from GEMA. Please share no protected files here.

### Results from UltraStar Deluxe

Dracanto reads the file `Ultrastar.db`: drop it on the window of the statistics, or choose
**Statistics → Import / Export**. It can also write such a file.
[More about this](docs/help/en/statistics.md#results-from-ultrastar)

## Microphones

Dracanto assigns microphones by itself, also when you plug them in after the start. To check or
change this, to measure their delay or to hide devices that nobody sings into: **Settings →
Microphones → Assign and test microphones**.

While you sing, Dracanto uses the playing song to estimate each microphone's delay and reduce
sound from the loudspeakers before detecting pitch. If the song is hard to hear, the saved
delay remains available.

### Phones as microphones

1. Press `F10` and scan the QR code. Phone and computer must be in the same Wi-Fi.
2. The browser warns once, because the computer signs its page itself. Go on anyway.
3. Enter your name and turn the microphone on.

Your voice stays on the phone. It sends pitch, loudness, timestamps and the measured delay to the computer.

For an evening with guests there is **Open Mic** under **Party**: they choose songs on their phones,
and whoever wants the same song sings together. [More about this](docs/help/en/open-mic.md)

## Controls

| Where | Keys |
|---|---|
| Menus | `↑` `↓` choose · `Enter` select · `Esc` back |
| Song selection | `←` `→` browse · `↑` `↓` group · type to search · `Tab` random · `Enter` sing · `Cmd+R` (Mac) or `Ctrl+R` rescan · `Cmd+E` (Mac) or `Ctrl+E` edit the song |
| Singing | `P` or `Space` pause · `S` skip a break · `D` difficulty for everybody · `Esc` leave |
| Everywhere | `F1` help · `F10` phones · `F11`, on a Mac `Cmd+F`: full screen · `Page Up` `Page Down` volume of the music |

Press `F1` for the keys and controller buttons on the current screen.
On a [gamepad](docs/help/en/gamepad.md), **View** or **Share/Create** opens the actions and help.
See the [full list of keys](docs/help/en/keys.md).
The full help is available in [English](docs/help/en/getting-started.md),
[Deutsch](docs/help/de/getting-started.md), [Español](docs/help/es/getting-started.md)
and [Français](docs/help/fr/getting-started.md).

## Canti

<p align="center"><img src="docs/screenshots/canti.jpg" alt="Canti holding his microphone, singing, jumping for joy and breathing fire" width="900"></p>

Canti is a 3D dragon with 18 animations. He sings along to the previews, counts you in and jumps
after ten hits in a row. To switch him off or see all animations: **Settings → General**.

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
| [Phones](docs/PHONES.md) | phones as microphones: how it works and what was checked |
| [Working rules](AGENTS.md) | for contributors and coding agents |
| [Changelog](CHANGELOG.md) | what is in each version |

## Made with AI

AI generated the program code, tests, texts, translations, pictures, Canti's 3D model and the promo
videos with their music and voices. The author gave the instructions, made the decisions and
tried the results. Of the translations, only the German one was revised in parts by a native
speaker. [Please report mistakes](https://github.com/brunzel/Dracanto/issues).

AI in the game itself has one purpose: it separates the singing from the music of a song, so that you can
turn the original vocals down or off and sing yourself. It is optional and runs only on your computer,
never in a cloud. It is off until you switch on
[vocal separation](docs/help/en/settings.md#vocal-separation); then the game downloads the AI model
HTDemucs. Your songs and voices are not sent anywhere.

The fonts, the applause, the piano notes in the song editor, FFmpeg and the libraries are the work of
[other people](THIRD-PARTY-NOTICES.md).

## License

Dracanto is published under the [MIT License](LICENSE). Work of others keeps its
[own licenses](THIRD-PARTY-NOTICES.md); the license of the applause is not known.
