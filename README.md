<div align="center">

**English** · [Deutsch](README.de.md)

# Dracanto

### Canti brings the fire. You bring the voice.

A karaoke game for your UltraStar songs, for one to four singers. Your host is
**Canti**, a plush dragon who sings along, cheers your streaks, bows after every
song and now and then sets a stage ornament on fire.

From the developer of [Vocaluxe](https://vocaluxe.org) and of the Challenge mod for
[UltraStar Deluxe](https://usdx.eu).

![Version](https://img.shields.io/badge/version-1.1.1-FF82BD)
![Platforms](https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-AD94FF)
![Languages](https://img.shields.io/badge/languages-21-71E9CF)
![License](https://img.shields.io/badge/license-MIT-FFC857)

[Download](#download) · [Features](#features) · [Songs](#songs) · [Controls](#controls) · [Community](#community) · [Player guide](docs/GUIDE.md) · [Build it yourself](#build-it-yourself) · [Made with AI](#made-with-ai)

https://github.com/user-attachments/assets/0a627fd4-d880-4357-bcfe-998c5b7427e5

**New in 1.1: the song editor and duets**

https://github.com/user-attachments/assets/c0775145-8170-427b-8e15-d77523ffc0d4

<sub>GitHub plays the videos without sound at first: switch the sound on in the player. Both
are also here in full quality: [the game](promo/Dracanto.mp4), [song editor and
duets](promo/Dracanto-editor.mp4). Program, texts, pictures, music and videos were
[made with AI](#made-with-ai).</sub>

</div>

## Features

- **Sing together.** 1 to 4 players at once, and everyone picks their own difficulty:
  *Easy* accepts notes that are up to two semitones off, *Hard* only the right one. The
  octave does not matter. Every song gives up to 10,000 points, long or short.
- **Help while you sing.** Arrows tell you to sing higher or lower. A meter shows how
  close you are to the full bonus for the line. A trophy appears when you beat the
  record of the song.
- **Duets.** Two parts, each with its own notes and lyrics, one above the other. You
  choose who sings which one while the countdown runs.
- **Light that follows the song.** The stage gets brighter in the chorus and when you
  sing well. The game takes repeated lyrics as the chorus, and the medley part if the
  song file marks one. This is only for the eye and gives no extra points.
- **Results.** Your points for notes, golden notes and line bonus, how well you sang
  each line, and with several singers, who was ahead at which time.
- **Find your song.** Just type to search in titles, artists and lyrics. There are
  groups for favorites, new songs, duets, the 50 most sung and those that nobody has
  sung yet. `Tab` picks a random song.
- **Challenge.** A tournament for 2 to 9 people who share two microphones. In every
  round two of them sing the same song against each other, then the next pair takes
  over. Nobody is drawn by chance: by default everybody meets everybody twice. The
  songs are drawn, from a group that one of the two chooses, and five jokers per round
  let you draw again. A win gives 2 points, a draw 1. The rules come from the
  Challenge mod for UltraStar Deluxe.
- **Medley.** Parts of about a minute from several songs in a row. The game draws 5, 10
  or 20, or you choose up to ten yourself.
- **Song editor.** Correct notes, lyrics and timing while the song plays. Sing a note,
  and the editor takes over your pitch. You can also make a duet out of a song. The
  first save keeps a copy of the original file.
- **Statistics.** Records for every song, a history for every player and the wins in
  Challenge. All of it stays on your computer.
- **Settings for your taste.** Six color themes, or your own in a small text file. 21
  languages, from Deutsch and Español to 日本語, हिन्दी and Kiswahili. If the animations
  are too much for you, reduce them; if Canti is, send him away.

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/song-select.jpg" alt="Song selection with search and preview"><br><sub><b>Choose</b>: covers, categories, difficulty and a preview</sub></td>
    <td width="50%"><img src="docs/screenshots/gameplay.jpg" alt="Two singers with notes, streaks and Canti"><br><sub><b>Sing</b>: notes, voices, stars and streaks</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/results.jpg" alt="Results of four players"><br><sub><b>Compare</b>: points, stars and the course of the round</sub></td>
    <td width="50%"><img src="docs/screenshots/themes.jpg" alt="The six built-in themes"><br><sub><b>Six themes</b>: Starlight, Aurora, Afterglow, Midnight, Warm Sand and Sage</sub></td>
  </tr>
</table>

<sub>The pictures and the videos show songs, artists and singers that were invented and
[made with AI](#made-with-ai). Dracanto comes without music.</sub>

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

The programs are not signed by a registered developer, so the system asks
before the first start:

- **macOS:** open **System Settings → Privacy & Security** and choose **Open
  Anyway**. Allow microphone access when macOS asks.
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

The game only reads your files. One thing changes them: the
[song editor](docs/GUIDE.md#edit-a-song), when you save. You can also name another
folder when you start the game, see [Song library](docs/GUIDE.md#song-library).

### Where to get songs

Dracanto comes without music. These two ways are safe:

1. **Songs whose authors allow it.** The Performous project offers
   [songs](https://performous.org/songs) with music and notes under Creative
   Commons and similar licenses. Most of them are for non-commercial use only.
2. **Notes you write yourself,** for music that you own or made. You can begin a
   new song with the editor of [UltraStar Deluxe](https://usdx.eu), for example.
   Take the audio from your own CD or from a download that you bought without copy
   protection.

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

Plug in your microphones before you start. Dracanto assigns them on its own;
**Settings → Microphones** shows whether each one hears you.

## Controls

| Where | Keys |
|---|---|
| Menus | `↑` `↓` choose · `Enter` select · `Esc` back |
| Song selection | `←` `→` browse · `↑` `↓` category · type to search · `Tab` random · `Enter` sing · `Ctrl+E` edit the song |
| Singing | `P` or `Space` pause · `S` skip a break · `D` difficulty · `Esc` leave |
| Everywhere | `F11`, on a Mac `Cmd+F`: full screen |

The mouse works on every screen. The guide lists
[all keys](docs/GUIDE.md#controls).

## Canti

<p align="center"><img src="docs/screenshots/canti.jpg" alt="Canti holding his microphone, singing, jumping for joy and breathing fire" width="900"></p>

Canti sings along to the previews, counts you in, jumps for your streaks and
takes a bow at the end. Leave him alone for a while and he sits down for a nap.
Every built-in theme gives him an accessory of its own. See all 18 animations
under **Settings → Meet Canti**. If you prefer to sing without him, the settings can
send him away, but he will ask you first.

## Community

Talk to other singers, ask questions and tell us your ideas on Discord, in the
[UltraStar / Vocaluxe / Performous Community](https://discord.gg/M9FuYY3gCr).
Report bugs under [issues](https://github.com/brunzel/Dracanto/issues).

## Build it yourself

You need [Rust](https://rustup.rs) 1.89 or later and the FFmpeg development
libraries. On a Mac with [Homebrew](https://brew.sh):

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
| [Player guide](docs/GUIDE.md) | every mode, setting and key |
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
- the texts: this page, the documents and the 21 languages of the game,
- the pictures: Canti's 3D model, the icons and the look of the game,
- the promo videos with their songs: music, lyrics, singing voices, covers, artists
  and the singers whose scores you see. None of them are real.

The author gave the instructions, made the decisions and tried the results. AI
makes mistakes, in translations too. If you find one, please
[tell us](https://github.com/brunzel/Dracanto/issues).

The game itself contains no AI: it measures your voice with ordinary mathematics,
on your computer, and sends nothing anywhere. The fonts, the applause, FFmpeg and
the libraries are the work of [other people](THIRD-PARTY-NOTICES.md).

## License

Dracanto is published under the [MIT License](LICENSE). Fonts, FFmpeg and other
work of others keep their own licenses, see
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
