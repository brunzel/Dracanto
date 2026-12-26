# Dracanto player guide

Everything you need to install Dracanto, add songs, set up microphones and
sing. For a short overview, see the [README](../README.md). To build the game
from source, see [DEVELOPMENT.md](DEVELOPMENT.md).

**Get started:** [Install](#install) · [First start](#first-start) ·
[Songs](#songs) · [Microphones](#microphones)

**Play:** [Players and profiles](#players-and-profiles) ·
[Choose a song](#choose-a-song) · [Sing](#sing) · [Scoring](#scoring) ·
[Results](#results) · [Challenge](#challenge) · [Medley](#medley) ·
[Statistics](#statistics)

**Make it yours:** [Edit a song](#edit-a-song) · [Settings](#settings) ·
[Themes](#themes) · [Languages](#languages) · [Canti](#canti)

**Look it up:** [Controls](#controls) ·
[Environment variables](#environment-variables) ·
[Where your data is stored](#where-your-data-is-stored) ·
[Troubleshooting](#troubleshooting)

## Install

Dracanto is portable: unpack the archive for your computer and start the game.
It needs no installer and no extra runtime.

| Your computer | The file name contains |
|---|---|
| Mac with Apple Silicon, macOS 11 or later | `macos-arm64` |
| Mac with Intel processor, macOS 11 or later | `macos-x64` |
| PC with Intel or AMD processor, 64-bit Windows 10 or later | `windows-x64` |
| Windows 11 on ARM, also in a virtual machine on a Mac | `windows-arm64` |
| Linux PC with Intel or AMD processor | `linux-x64` |
| Linux on 64-bit ARM | `linux-arm64` |

Dracanto comes without music. You bring your own [songs](#songs).

Beside each archive is a file with the ending `.sha256`. Compare its checksum if
you want to be sure that the download is complete and unchanged.

### macOS

1. Unpack the ZIP file and move `Dracanto.app` to your Applications folder.
2. Double-click the app. It is not notarized by Apple, so macOS stops it the
   first time.
3. Open **System Settings → Privacy & Security**, scroll down and choose
   **Open Anyway**. On macOS 14 and earlier you can also right-click the app
   and choose **Open**.
4. Allow microphone access when macOS asks for it. Without it the game cannot
   hear you.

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

**NVIDIA Jetson.** Packages for the Xavier NX (JetPack 5) and the Orin NX
(JetPack 7) can be [built with a script](DEVELOPMENT.md#release-packages). The two
are not interchangeable. The game starts in full screen. When a display is connected
over HDMI, sound goes there. This needs `pactl`:

```sh
sudo apt install pulseaudio-utils
```

To start the game over SSH on the display of the Jetson, use
`DISPLAY=:0 ./dracanto`. Your user must belong to the groups `audio`, `video`
and `render`.

## First start

1. **Add songs.** Put your song folders into the [song library](#song-library)
   and start the game.
2. **Check the microphones.** Open **Settings → Microphones** and speak into
   each microphone. The level of its player must move.
3. **Choose your language** under **Settings → Language**.
4. **Sing.** Choose **Sing** in the main menu, then the players, then a song.

The main menu leads to everything:

| Entry | What it does |
|---|---|
| **Sing** | one song with 1–4 players |
| **Challenge** | a tournament for 2–9 people |
| **Medley** | short excerpts of several songs in a row |
| **Stats** | records, history and players |
| **Settings** | microphones, language, look and sound |

You can use the keyboard, the mouse or both. `Esc` or a right-click goes back
on every screen. For full screen, press `Cmd+F` on macOS and `F11` on Windows
and Linux.

## Songs

### Song library

Dracanto reads songs in the UltraStar format, which many karaoke games share. The
[README](../README.md#where-to-get-songs) shows a legal way to get songs.

| System | Song library |
|---|---|
| macOS, started from the Finder | `Dracanto` in your Music folder (`~/Music/Dracanto`); the game creates it at the first start |
| Windows, Linux | `Songs` in the folder in which you start the game, otherwise `Songs` beside the program |

You can keep your songs anywhere else and tell the game where they are:

```sh
# macOS
RSING_SONGS=/path/to/songs open Dracanto.app

# Linux
./dracanto /path/to/songs
```

On Windows, drag your library folder onto `Dracanto.exe`.

If the game finds no songs, the song selection shows the folder in which it
looked. Songs that you add while the game runs appear after a restart.

### Folders

Every song has its own folder. The folders above it become the groups of the
song selection:

```text
Songs/
├── Pop/
│   └── Artist - Title/
│       ├── Artist - Title.txt     the chart: notes and lyrics (required)
│       ├── Artist - Title.mp3     the music (required)
│       ├── Artist - Title.mp4     a video (optional)
│       └── cover.jpg              a cover (optional)
└── Rock/
    └── …
```

- The first folder level is the group. Song folders that lie directly in the
  library belong to **Uncategorized**.
- The chart names its audio, video, cover and background files. Upper and
  lower case do not matter.
- Music can be MP3, OGG Vorbis, FLAC, WAV or M4A (AAC).
- One song per folder, and beside it the same song as a duet if you have a chart
  for it. If a folder has several charts of one kind, the game prefers the one
  that is named like the folder and otherwise takes the first that works.
- The game changes no song file by itself. Only the [song editor](#edit-a-song)
  writes, and only when you save.

The chart format is described in [SONG-FORMAT.md](SONG-FORMAT.md).

## Microphones

Connect your microphones before you start the game or later. Dracanto looks for
them in the player selection and on the microphone page, and assigns them to the
players on its own: every device gets one player first, and a second channel is
used only when there are more players than devices. Players without a microphone
of their own share the first one.

To check or change this, open **Settings → Microphones**:

1. Choose the player with `1`–`4`.
2. Choose the device with `↑` and `↓`.
3. Choose the channel with `←` and `→`. A wireless set with two microphones
   often sends one on each channel of a single device.
4. Sing a note. The page shows the level and the pitch. Green means that you
   are within 10 cents of a clean note, gold within 25.

The game remembers your choice, even while a device is unplugged.

### The three settings

`Tab` moves from the channel to three settings below it. They apply to all
players.

| Setting | Range | Change it when |
|---|---|---|
| **Noise gate** | −60 to −20 dB, normally −40 | The loudspeakers score points: raise it. A quiet voice is not heard: lower it. |
| **Mic delay** | 0 to 500 ms, normally 200 | Your voice appears too late on the notes, for example with a wireless microphone: raise it. |
| **Picture offset** | −300 to +300 ms, normally 0 | The picture does not fit the sound, for example on a TV. Watch the flashing disc and listen to the click: raise it if the disc flashes too late, lower it if it flashes too early. |

The picture offset moves notes, lyrics and video. It never changes the
scoring. After a song, the game may [suggest a better mic delay](#results).

### Muted or broken microphones

| Message | Meaning | What to do |
|---|---|---|
| **Microphone is muted** | The device sends complete silence. | Check the mute switch of the microphone, the input volume and the microphone permission in the system settings. |
| **Microphone not working** | The device could not be opened, or it stopped sending. | Plug it in again or choose another one. The game tries again by itself. |

Both messages disappear as soon as the microphone works. You see them in the
player selection, before and during the song, in the pause and in the results.
If a player's microphone was **not working** during a song, that result does not
count for records and statistics.

You can also check a microphone in the player selection: the microphone
symbol of each singer fills with their voice.

## Players and profiles

After **Sing** you choose who sings. Up to four players can sing at once, each
with their own color and difficulty.

- Set the number of players, then choose a profile for each of them.
- Press `D` to change the difficulty of the selected singer. When no singer is
  selected, it changes for everybody.
- A player without a profile sings as a guest. Guests can set song records,
  but they have no history of their own.

A **profile** is a name with a history. The profile page shows the players who
sang last first. Type to search, press `F3` to create a profile and `F4` to
play as a guest. Names have up to 24 characters.

**Delete profile** removes the name from the selection. The statistics of that
player are kept.

## Choose a song

<img src="screenshots/song-select.jpg" alt="Song selection with covers, groups and search" width="720">

- `←` and `→` browse through the covers. Hold the key to go faster.
- `↑` and `↓` change the group.
- **Just type** to search in titles, artists and lyrics of all groups. Accents
  and apostrophes do not matter. When a song was found by its lyrics, the line
  appears below the cover.
- `Tab` picks a random song. Every song comes once before one repeats.
- `F3` marks a favorite.
- `F6` changes the order: artist, title, year, length or best result.
- `Enter` starts the song.
- `Ctrl+E` (macOS also `Cmd+E`) opens the song in the [editor](#edit-a-song).

A preview plays when you stay on a song.

**Groups.** Your own folders come after these groups; empty groups are hidden.

| Group | Contents |
|---|---|
| **Favorites** | the songs that you marked |
| **New** | songs whose chart changed within the last 30 days, also in the editor |
| **Never sung** | songs that nobody has finished |
| **Most sung** | your 50 most sung songs |
| **Duets** | songs with two parts |
| **All songs** | the whole library |

**About the song.** Below the cover you see year, language, genre and length,
the record with its holder, and the best result of the first singer. A duet has
a sign with two people on its cover and shows the record of each part instead.
One to five marks show how hard the song is to sing. The game estimates this from the range, the leaps, the speed, long
notes and rap parts.

## Sing

<img src="screenshots/gameplay.jpg" alt="Two players singing with notes, stars and Canti" width="720">

After a countdown of three seconds the song starts. Sing the notes as they
reach the line. The color inside a note shows what you sang.

- **Arrows** show whether you need to sing higher or lower.
- **The meter** of each line fills while you sing. When it reaches the second
  mark, the full line bonus is safe.
- **Praise** follows a line, from *Almost* to *Flawless*.
- **Streaks** count the notes that you hit in a row, from five notes on.
- **Stars** light up with your points. A trophy means that you beat the
  record, a crown marks the leader.
- **Golden notes** count twice. Their words are underlined.
- **Rap parts** need your voice, but no pitch.

After a longer rest, a light runs toward the first word and dots count down to
your entry. In long breaks the notes make room for the video.

While you sing:

| Key | Effect |
|---|---|
| `P` or `Space` | pause |
| `S` | skip a long break, or go to the results after the last note |
| `V` | view: everything, notes and lyrics, or lyrics only (not in a Challenge) |
| `D` | change the difficulty for everybody |
| `Esc` | leave the song; the game asks first |

If you change the difficulty during a song, its result does not count as a
record.

**Pause.** You can adjust the mic delay and the size of the lyrics here, start
again or leave. The song continues three seconds earlier, so that you find your
way back. Points that you already have stay, and the repeated part does not
count twice.

If headphones or loudspeakers are unplugged, the song continues on the
system's current output.

### Duets

A duet has two parts. You find all of them in the group **Duets**; a sign with
two people marks them everywhere else. Players 1 and 3 begin with the first part, players 2 and
4 with the second one. You can change that while the countdown runs:

| Key | Effect |
|---|---|
| `Tab` | everybody changes to the other part |
| `1` to `4` | this player changes; a click on the name does the same |
| `Space` | stop the countdown, and let it go on |

Every change starts the three seconds again. All players may sing the same
part. **Sing again** keeps your choice, a new start from the song selection
does not.

- **Two parts** stand above each other, each with its own notes and lyrics. The
  marks at the left edge show who sings which one. In the view with lyrics only,
  the names of the players stand above their words.
- **While your part rests,** its field becomes darker and counts the seconds
  until you go on. Everything stays in its place.
- **If you all sing the same part,** the screen looks like in any other song. In
  a long rest, a small line shows what the other part sings.
- **The parts have the names** of the singers if the chart names both, otherwise
  they are *Part 1* and *Part 2*.
- **Each part has its own record** at each difficulty. The countdown shows the
  one that you can beat.
- **Different parts are no contest,** because their notes differ. There is no
  crown and no winner. Everybody gets points and stars, and the results show
  what you reached together: the average of all singers. If you all sing the same
  part, it is a contest as in any other song.

## Scoring

Every song gives up to **10,000 points**, no matter how long it is: 9,000 for
the notes and 1,000 for the line bonus.

- The points of a note depend on its length. Golden notes count twice.
- The octave does not matter. Sing where your voice feels at home.
- Notes marked as freestyle in the chart do not score.
- The line bonus starts at 40 % of a line and is complete at 90 %.

| Difficulty | A note counts when you are |
|---|---|
| **Easy** | within two semitones |
| **Medium** | within one semitone |
| **Hard** | on the semitone |

| Stars | Points |
|---|---|
| 1 | from the first point |
| 2 | 2,500 |
| 3 | 5,000 |
| 4 | 7,000 |
| 5 | 9,000 |

## Results

<img src="screenshots/results.jpg" alt="Results of four players" width="720">

The results appear step by step. Press `Space` or click to see everything at
once.

- **Points** come in three colors: notes, golden notes and line bonus.
- **The performance map** has one block for each line. The higher, the better.
  Gold means the full line bonus, a dot marks golden notes, a bracket your
  longest streak and a star your best line. In long songs a block stands for
  several lines.
- **The race** shows who was ahead at which time, if several players sang.
- **The shared average** takes the place of the race in a duet with different
  parts. It is only shown, not stored.
- **Mic delay.** If another delay fits your singing better, the game suggests
  it. Press `F7` to accept it.

`R` sings the song again, `Esc` returns to the song selection. After a medley you
return to the medley menu.

## Challenge

Challenge is a tournament for 2–9 people with two microphones. In every round
two people sing the same song against each other.

1. Choose the people and the number of rounds, from 1 to 99. By default
   everybody meets everybody twice.
2. The first singer of the round chooses a group of songs. This stays fixed
   for the round after the first draw.
3. Draw a song. If you do not like it, use a **joker** to draw another one.
   Every round has five jokers.
4. Sing. The first name uses the microphone of player 1, the second that of
   player 2.
5. The standings show the next pair.

Duets are never drawn: their two parts would not be a fair contest.

A win gives 2 points and a draw gives 1. With equal points, the difference of
the song scores decides. If that is equal too, the players share the rank.

Both singers always have the same difficulty. Change it with `D` during the
song.

A song that was sung does not return until all others had their turn. If you
leave a song early, the round keeps its pair, its song and its jokers. If a
song cannot be played, you draw again for free.

Finished rounds count in the statistics. A tournament that you leave cannot be
continued later.

## Medley

A medley strings together the best parts of several songs, for 1–4 players.

- **5, 10 or 20 random medleys**: the game picks the songs for you.
- **Free choice** lets you queue up to ten songs. `Enter` adds a song, a click
  on an entry of the queue removes it, and `F9` starts the medley.

An excerpt is about a minute long. The game uses the medley marks of the chart.
If it has none, the game looks for a part with repeated lyrics and without long
breaks. Songs without a suitable part do not appear, and neither do duets.

Each excerpt gives up to 10,000 points, and the result is their average. There
is a 3-2-1 only before the first excerpt. Medleys do not count for records
and statistics.

One song fades out behind its last note, and the next one fades in. Two settings on
the medley page change what happens in between:

- **Time to the first note**: 3–15 seconds, 8 at first. So long the next song plays before
  you sing. You see its title, then the seconds that are left, and at the end a ring around
  them. If a song begins with singing, it may be less.
- **Applause between songs**: On or Off. Its volume follows **Sound effects**.

## Statistics

**Stats** shows what was sung on this computer. Only songs that were sung to
the end count for records and rankings. The history also lists songs that were
stopped.

| Tab | Contents |
|---|---|
| **Overview** | totals, most sung song, busiest singer and best result |
| **Song records** | the best result of every song, in duets one for each part |
| **Most sung** | songs by number of plays |
| **Singing stars** | players by number of performances; open one for the details |
| **Challenge** | wins and finished tournaments |
| **History** | everything that was sung |

- Type to search. `Enter` on a column title sorts by it, and once more
  reverses the order.
- `F2` shows one player only. **Filters** narrows the list by group,
  difficulty, mode and more; **Reset filters** shows everything again.
- One song with four singers is one play and four performances.
- When two results are equal, the earlier one holds the record.
- As soon as a duet is among them, records and history name the part, 1 or 2.
  The page of a duet lists part 1 first, then part 2, each with its own ranks.

Your history belongs to the song, not to its place on the disk. You can move
and rename song folders without losing it.

If the game cannot save a result, it tells you: `F5` tries again, `F6`
continues without recording. If you quit while results are still unsaved, the
statistics open with a warning. `Q` then quits without saving them.

## Edit a song

The editor corrects the notes and the lyrics of a song. Choose the song in the
song selection and press `Ctrl+E`, on macOS also `Cmd+E`, or click **Ctrl+E edit** at
the bottom. This does not work in the lists of Medley and Challenge.

The editor works like the one of the *UltraStar Deluxe Challenge, Medley & Duet
Mod*, with the same keys.

**What you see**

- At the top: the song with BPM, GAP and VideoGap, and the numbers of the selected
  note. **Line break** is the beat at which its line appears. Below the numbers, a bar
  shows what you sing. The sign **Not saved** shows that there are unsaved changes.
- In the middle: the notes of the current line on a grid of beats and semitones.
  Golden notes have a star, freestyle notes are a slim outline, and rap notes are cut
  into blocks. A note without a length is a slim, high mark. Flags show where the
  preview begins, and where the medley begins and ends.
- Below: a bar with all lines of the song, in which the selected note is dark, and the
  syllables of the line. The lines under the syllables show the kind of note again.
- At the bottom: buttons that play the line, undo, save and show the help, each with its
  key, and then messages or more keys.

**Move around.** `←` and `→` go to the next note, `↑` and `↓` to the next line. Hold
a key to go on. You can also click a note, a syllable or a line of the bar, and the
wheel changes the line. A double click on a syllable lets you type.

**Drag notes.** Hold a note with the mouse and move it sideways, or up and down to change
its pitch. Take it at its left or right end to move only this end. The first direction
counts, and the note goes by whole beats and semitones.

- `Esc` or a right-click puts the note back as long as you hold it. Later, `Ctrl+Z` takes
  back the whole drag.
- The ends of a short note are easier to take when it is selected: click it first. Then
  you can also take them a little beside the note.
- At the left or right edge of the screen, the note goes on by itself. An end that has gone
  too far comes back in the same way at the other edge.

**Listen.** `P` plays the current line from its first note, with a click where each note
begins. Press it as often as you like: the line starts again at once. The space bar or a double click plays only the selected note. With
`Shift` you hear the notes as tones instead of the song, with `Ctrl+Shift` both. `Alt+P`
plays from this line to the end of the song, and `Alt+J` plays the medley.

A white line shows where the song is, and the cursor goes along:

- Marks such as `G` for golden go to the note that you hear, and the song goes on.
- The first `←` or `→` only stops. In the line where you started, the cursor goes back
  to its note. In another line it stays at the note that you heard last.
- `↑` and `↓` stop as well, and change the line at once.
- After a change of BPM or GAP, clicks and tones move at once.

The song starts at half volume. `Page Up` and `Page Down` change it; clicks and tones stay
as loud as they are. The **Picture offset** of the [settings](#settings) also applies here,
but only to the picture: every key means the note that you hear. While the song is still
loading, and if it cannot be played, you can edit and hear the tones.

**Fit the video to the song.** `V` plays the song from this line on and shows the video at
the top right, in place of the bar. `Shift+V` adds the clicks. Another `V` starts again from
the line where you pressed it first.

- `8` and `7` change the VideoGap by 10 ms while you watch, with `Shift` by 100 ms and with
  `Ctrl` by a whole second. If the lips move too late, press `8`; if they move too early,
  press `7`. The picture moves at once. If it has to go far, it stands still until you let go
  of the key.
- `N` closes the video, and the song goes on. Everything that plays something else or stops
  the song closes it as well.
- If the video is over before the song, the bar comes back. If the song has no video or its
  file does not work, a message says so, and you only hear the song.

**Sing the notes in.** The editor listens to the microphone of player 1 as long as the
song is open. The bar at the top right shows the pitch that you sing, with its number and
its name; the brighter boxes are the Cs. The small marks below the bar are the selected
note in every octave, so you see how far away you are. When you stop singing, the last
pitch stays, but its number turns pale.

- `N` gives the selected note the last pitch that you sang. The octave does not matter:
  the note takes the one nearest to its old pitch. While the song plays, it is the note
  that you hear.
- `Shift+N` plays the line and records your voice, `Alt+N` does this from here to the end
  of the song. A red sign at the bar shows that it records. Your voice appears as a track
  behind the notes, in the octave of the notes, and it has gaps where you were silent. It
  changes no notes. It stays until the next recording or until you close or reload the
  song.
- At the end of the line the song plays on for a moment, because your voice arrives later
  than the song. Every key ends the recording, even one that lets the song go on or does
  nothing else. Only `Shift`, `Ctrl` and `Alt` alone and the full-screen key do not.

Wear headphones for this. Otherwise the microphone hears the song from the loudspeakers,
and the bar and the track show the song instead of your voice. If you have none, first turn
the song down with `Page Down` and raise the noise gate. Some Bluetooth headphones sound worse
while their own microphone is in use; choose another microphone for player 1 then.

The microphone, the noise gate and the mic delay come from the
[microphone page](#microphones). If the track is always a bit too late, raise the mic
delay there. If the microphone is [muted or broken](#muted-or-broken-microphones), a
message stands in place of the bar. Everything else still works.

**Type lyrics.** `F4` lets you type the text of the selected note; `F4` or `Enter`
ends this. A space before or after a syllable separates words. Dots show the spaces
while you type.

**Duets.** A duet shows the notes and lyrics of both parts, part 1 at the top and part 2
at the bottom. The name of the part stands beside its lyrics, with the singer if the file
names one. The keys work in the bright part, and the other one is darker. Only what belongs to
the whole song, such as BPM and GAP, is changed for both parts, and so are the line breaks and
texts that `T`, `C` and `Shift+C` tidy up. `Shift+↑` and `Shift+↓` change the part, and so does
a click into the other one. The wheel turns the lines of the part below the pointer and makes
this part the bright one. Each part has its own selected note. Clicks and tones come from the
bright part only. If you play to the end of the song, the selection moves in both parts.

- `Ctrl+Shift+D` makes a duet out of a song. Both parts sing the same at first. Then
  change them, or delete lines in one of them. `Ctrl+Shift+↓` copies the current line to
  part 2, and `Ctrl+Alt+Shift+↓` moves it there. The same keys with `↑` go to part 1.
- `Ctrl+Shift+D` in a duet makes a normal song again. Only part 1 stays. `Ctrl+Z` brings
  part 2 back.
- After saving, a new duet has the sign **Duet** in the song selection and is in the group
  **Duets**. Challenge and Medley leave it out, so its medley marks are gone. Records from
  before belong to part 1.
- When you save a duet as a normal song, it keeps the records of part 1. Results of part 2
  stay in the history and in the personal statistics, but are no records any more.
- Dracanto uses one normal song and one duet from each folder. If the folder has another
  duet already, the editor tells you which one the song list will show after the next
  start. To keep both, move one of them into a folder of its own.

**Undo.** `Ctrl+Z` takes back the last changes, `Ctrl+Y` brings them back.

**Help.** `Tab` shows all commands with their keys. There you can also give a command
other keys, see [Your own keys](#your-own-keys). The usual ones are in
[Controls](#song-editor).

**Save.** `S` saves the song. The editor writes only the lines that you changed.

- The first save keeps the file from before as `Artist - Title.txt.bak`. This copy is
  never overwritten. To go back to it, delete the `.txt` file and remove `.bak` from
  the name of the copy.
- If the chart has mistakes, such as a note that lasts into the next one, it is saved
  all the same. The message says how many there are and where the first one is.
- If another program has changed the file in the meantime, the editor asks before it
  overwrites it.
- If the file or its folder is write-protected, the editor says so when you open the
  song.
- Records, results and the favorite mark move to the changed song. If another copy of
  the old song is in your library, the results stay with that copy. The one
  exception: when you save a duet as a normal song, then undo that and save again before you
  close the game, the duet gets its own results back.

**Leave.** `Esc` or a right-click asks whether you want to leave, and `Enter` says yes.
Changes that you have not saved are not lost: the editor offers them the next time you
open the song, and `Ctrl+Y` brings them back. This also works after a crash; at most
the last five seconds are missing. If the file has changed since, the message says so.
New unsaved changes of the same song replace older ones. If you save or take back the new
ones, the older ones are offered again, until you have brought them back once.

## Settings

`↑` and `↓` choose a row, `←` and `→` change it. Changes are saved at once.

| Setting | Choices |
|---|---|
| **Microphones** | opens the [microphone page](#microphones) |
| **Language** | 21 [languages](#languages) |
| **Lyrics size** | Normal or Large |
| **Sound effects** | volume of the menu sounds, 0–100 %; silent during songs, except for the applause of a [medley](#medley) |
| **Motion** | Reduced, Normal or Vivid; Reduced avoids large movements |
| **Theme** | colors of the game, see [Themes](#themes) |
| **Background** | Animation, or Video collage with videos of your songs |
| **Collage count** | 1–6 videos at the same time |
| **Collage volume** | 0–100 %; also the volume of the song behind the results |
| **Collage song length** | 5–60 seconds until the next song |
| **Canti** | Everywhere, Not while singing or Off; he asks before he goes, see [Canti](#canti) |
| **Meet Canti** | shows all animations of [Canti](#canti) |

## Themes

<img src="screenshots/themes.jpg" alt="The six built-in themes" width="720">

Dracanto has six themes: Starlight, Aurora, Afterglow, Warm Sand, Sage and
Midnight.

### Your own theme

A theme is a folder with the file `base.yaml`:

```text
Themes/
└── my_theme/
    ├── base.yaml          colors of all screens
    └── gameplay.yaml      other colors for one screen (optional)
```

```yaml
# Themes/my_theme/base.yaml
BG: "#101820"
SURFACE: "#1B2733"
TEXT: "#F5F1E8"
ACCENT: "#FF7A59"
GOLD: "#FFC857"
```

Put the `Themes` folder into the
[folder with your data](#where-your-data-is-stored). On Windows and Linux it may
also be beside the program. The game uses the first folder that it finds: `Themes`
where you start the game, beside the program, then in your data folder.

After a restart, the theme appears in the settings under the name of its
folder.

- Colors are written as `#RRGGBB` or `#RGB`.
- Colors that you leave out come from Warm Sand. If your folder has the name of
  a built-in theme, such as `aurora`, they come from that theme.
- Five colors follow another one if you leave them out: `PANEL` takes `SURFACE`,
  `PANEL_SOFT` takes `SURFACE_SOFT`, `BORDER` takes `PANEL_BORDER`, `SUCCESS`
  takes `ACCENT_2`, and `CANTI_GLOW` takes your `ACCENT`.
- A screen file is named `splash`, `main_menu`, `settings`, `player_select`,
  `song_select`, `gameplay`, `results`, `stats`, `editor` or `pitch_test`, with
  the ending `.yaml`.
- Lines with mistakes are skipped. The game names them in the terminal.

| Colors | Used for |
|---|---|
| `BG`, `SURFACE`, `SURFACE_SOFT` | background and areas |
| `PANEL`, `PANEL_SOFT`, `PANEL_BORDER`, `BORDER` | cards and their edges |
| `TEXT`, `TEXT_DIM`, `TEXT_MUTED` | text, from strong to quiet |
| `ACCENT`, `ACCENT_2`, `ACCENT_HOT` | selection and highlights |
| `SUCCESS`, `GOLD`, `DANGER`, `INFO` | messages, golden notes and stars |
| `SCRIM`, `ON_SCRIM` | dark layer over videos, and the text on it |
| `LYRICS_NEXT` | the next line of the lyrics |
| `CANTI_GLOW` | the light around Canti |

## Languages

English, Deutsch, Español, Français, Italiano, 简体中文, हिन्दी, বাংলা,
Português (Brasil), Bahasa Indonesia, Русский, 日本語, Naijá, मराठी,
Tiếng Việt, తెలుగు, Kiswahili, Hausa, Türkçe, Tagalog and தமிழ்.

The game starts in English. A new language applies at once. Song titles, lyrics
and player names stay as they are. If a translation sounds wrong,
[LOCALIZATION.md](LOCALIZATION.md) explains how to improve it.

## Canti

Canti is the plush dragon who hosts the show. He sings along with previews,
jumps for your streaks and bows after the song. If nothing happens for a while,
he takes a nap. Each built-in theme gives him his own accessory.

You would rather sing without him? Change **Settings → Canti**. He asks sadly whether
he really has to go, and you choose:

- **Stay!** keeps him.
- **Only while singing** hides him from the countdown to the end of the song.
- **Completely** hides him everywhere. Only **Meet Canti** still shows him.

Change the row again and he comes back at once.

**Settings → Meet Canti** shows all of his 18 animations. You can turn him, zoom
in and slow him down. With **Motion: Reduced** he keeps still.

## Controls

These keys work everywhere:

| Key | Effect |
|---|---|
| Arrow keys, `Tab`, `Shift+Tab` | move |
| `Enter` | choose |
| `Esc` or right-click | back |
| `Cmd+F` (macOS), `F11` (Windows, Linux) | full screen on or off |

With the mouse, click anything you see. The wheel scrolls lists and browses
songs. The pointer hides after three seconds.

### Players and profiles

| Key | Effect |
|---|---|
| `←` `→` on the number of players | change it, after `Enter` |
| `D` | difficulty of the selected singer, or of everybody |
| `F2` | choose a profile |
| typing (profile page) | search |
| `F3` / `F4` (profile page) | create a profile / play as a guest |
| `Page Up` `Page Down` (profile page) | previous / next page |

### Song selection

| Key | Effect |
|---|---|
| `←` `→` | browse |
| `↑` `↓` | change the group |
| `Page Up` `Page Down` | previous / next letter |
| `Home` `End` | first / last song |
| typing, `Backspace` | search |
| `Tab` | random song |
| `F3` | favorite on or off |
| `F6` | change the order |
| `Enter` | sing |
| `Ctrl+E`, on macOS also `Cmd+E` | open the [song editor](#edit-a-song) |
| `Esc` | clear the search, then back |

### Song editor

These are the usual keys. `Tab` shows them in the editor as they are printed on your
keyboard, and lets you [change](#your-own-keys) them.

The keys are places on a US keyboard. On other keyboards, use the key in the same
place; only undo and redo go by the letters `Z` and `Y`. On macOS, `Cmd` works like
`Ctrl`, except where the system needs it, such as in `Cmd+Q`. There, press `Ctrl`.
On a keyboard without `Delete`, use `Backspace`.

| Key | Effect |
|---|---|
| `Tab` | show the commands and their keys |
| `←` `→` / `↑` `↓` | previous, next note / line |
| `S` / `Shift+S` | save / save with `#RELATIVE` |
| `R` | load the song from the file again |
| `Ctrl+Z` / `Ctrl+Y` | undo / redo |
| `Esc` | leave |

| Listen | Effect |
|---|---|
| Space bar | play the note |
| `P` | play the line, with a click on every note |
| `Alt+P` | play from this line to the end of the song |
| the same with `Shift` / `Ctrl+Shift` | tones instead of the song / the song and tones |
| `V` / `Shift+V` | play from this line on with the video / with the video and clicks; again: back to where it started |
| `Alt+J` | play the medley |
| `Shift+N` / `Alt+N` | play the line / the rest of the song and record your voice |
| `Page Up` `Page Down` | volume of the song |
| `←` `→` | stop |

| Notes | Effect |
|---|---|
| `Ctrl+↑` `Ctrl+↓` | pitch of the note one higher or lower |
| `N` | give the note the pitch that you sang last |
| `Ctrl+Page Up` `Ctrl+Page Down` | pitch of the line, with `Shift` a whole octave |
| `Ctrl+Alt+Page Up` `Ctrl+Alt+Page Down`, `+` `−` of the number pad | pitch of all notes of the part, with `Shift` a whole octave |
| `Shift+←` `Shift+→` | move the note |
| `Ctrl+←` `Ctrl+→` | move the start of the note |
| `Alt+←` `Alt+→` | move the end of the note |
| <code>&#96;</code> (left of `1`) | make the note longer |
| `Ctrl+Alt+Shift+←` `Ctrl+Alt+Shift+→` | move all notes from here on |
| `G` / `F` | golden note / freestyle note, on or off |
| `Ctrl+/` | split the note |
| `Ctrl+Delete` / `Shift+Delete` | delete the note / the line |

| Lyrics and lines | Effect |
|---|---|
| `F4` | type the text |
| `.` | move the text from here on to the next notes of the line |
| `/` / `Shift+/` | start a new line here / join the line with the next one |
| `T` | recalculate all line breaks |
| `C` / `Shift+C` | start every line with a capital letter / remove unnecessary spaces |
| `Ctrl+C` | mark the line for pasting |
| `Ctrl+V` / `Ctrl+Alt+V` / `Ctrl+Shift+V` | paste its text / its notes / both |
| `Ctrl+Shift+4` `Ctrl+Shift+5` | paste 4 or 5 lines over the lines from here on |
| `Ctrl+Alt+Shift+4` `Ctrl+Alt+Shift+5` | the same, but over this line and new lines behind it |

| Song | Effect |
|---|---|
| `F5` | type the BPM; the notes keep their time |
| `=` `-` | BPM 0.05 up or down, with `Shift` 1, with `Ctrl` 0.01 |
| `Shift+M` / `Shift+D` | double / halve the BPM; the notes keep their time |
| `0` `9` | GAP 10 ms up or down, with `Shift` 1000 ms |
| `8` `7` | VideoGap 10 ms up or down, with `Shift` 100 ms, with `Ctrl` 1000 ms; also while the video runs |
| `K` / `Shift+K` | start of the preview: set or remove / go there |
| `A` / `Shift+A` | start / end of the medley: set or remove |
| `J` / `Shift+J` | go to the start / the end of the medley |

| Duet | Effect |
|---|---|
| `Ctrl+Shift+D` | make a duet, or a normal song out of a duet |
| `Shift+↑` / `Shift+↓` | go to part 1 / part 2 |
| `Ctrl+Shift+↑` / `Ctrl+Shift+↓` | copy the line to part 1 / part 2 |
| `Ctrl+Alt+Shift+↑` / `Ctrl+Alt+Shift+↓` | move the line to part 1 / part 2 |

Everything that the mouse does has a key as well:

| Mouse | Effect |
|---|---|
| click a note, a syllable or a line | go there |
| double click a note / a syllable | play the note / type the text |
| wheel | previous or next line; it never changes a value |
| drag a note, or one of its ends | like `Shift`, `Ctrl` or `Alt` with `←` `→`, and like `Ctrl+↑` `Ctrl+↓` |
| − and + beside BPM, GAP and VideoGap | like the keys, also with `Shift` and `Ctrl` |
| click the BPM | type it; until `Enter` or `Esc`, only the help button works |
| right-click | leave |

#### Your own keys

Press `Tab` in the editor and choose a command. Every change is saved at once.

| Key | Effect |
|---|---|
| `↑` `↓`, `Page Up` `Page Down`, `Home` `End` | choose a command |
| `F2` | press new keys for it, instead of the old ones; if it has several, choose with `←` `→` |
| `Shift+F2` | press more keys for it; the old ones stay |
| `Delete` | remove its keys; if it has several, choose with `←` `→` |
| `F9` / `Shift+F9` | give this command / all commands the usual keys again |
| `Tab`, `Esc`, `Enter` or `Backspace` | close the help, as does a key that you have given to it |

With the mouse, a click chooses a command and a double click waits for its new keys.
The wheel scrolls, and the keys at the bottom are buttons.

- **Keys that are taken:** the help names the other command. `Enter` takes the keys
  away from it, `Esc` leaves everything as it is.
- **Keys that cannot be changed:** `Tab` always opens the help, `Esc` always leaves,
  and `F11` is reserved for the full screen, on macOS `Cmd+F` as well. `Tab` and `Esc`
  can get more keys beside them. The command that opens the editor needs at least one
  key, and it cannot have one that the song selection uses.
- **Nothing happens when you press the new keys?** Your system uses them itself. The
  help says so after a few seconds. Choose others, or change the shortcut in the
  settings of your system. On Linux with GNOME, for example, `Ctrl+Alt+Shift` with an
  arrow often moves the window to another workspace. macOS keeps some combinations
  with `Ctrl` and an arrow; `Cmd` works there.
- **Signs in the help:** a dot stands before a command whose keys you have changed. Keys
  that are crossed out do something else on your keyboard. This can happen on
  layouts such as Dvorak, where the `Z` of undo is in the place of another shortcut.
- **On Linux** the game learns what is printed on a key when you press it. Until then
  the help names the key as on a US keyboard.

### Singing

| Key | Effect |
|---|---|
| `P` or `Space` | pause and continue |
| `S` | skip a break |
| `V` | change the view |
| `D` | change the difficulty |
| `Esc` | leave |
| `↑` `↓`, `←` `→` (pause) | choose a row, change it |
| `R` (pause) | start again; not in a Challenge or Medley |
| `Y` / `N` (questions) | yes / no |
| `Tab` ([countdown of a duet](#duets)) | everybody changes to the other part |
| `1` to `4` (countdown of a duet) | this player changes to the other part |
| `Space` (countdown of a duet) | stop the countdown, and let it go on |

### Results

| Key | Effect |
|---|---|
| `Space` | show everything at once |
| `←` `→`, `Enter` | choose a button |
| `R` | sing again; not after a medley |
| `F7` | accept the suggested mic delay |
| `Esc` | song selection, or the medley menu |

### Challenge and Medley

| Key | Effect |
|---|---|
| `←` `→` on the group (Challenge) | change the group |
| `R` or `J` (Challenge) | draw a song, or use a joker |
| `Esc` (Challenge) | standings |
| `Enter` (Medley, free choice) | add a song |
| `F9` (Medley, free choice) | start |

### Statistics

| Key | Effect |
|---|---|
| `←` `→` on the tabs | change the tab |
| `Enter` | open, or sort on a column title |
| typing | search |
| `F2` | one player only |
| `Page Up` `Page Down` | previous / next page |
| `F5` / `F6` | after a failed save: try again / continue without recording |
| `Q` | quit without saving, only after the warning about unsaved results |

### Microphone page

| Key | Effect |
|---|---|
| `1`–`4` | player |
| `↑` `↓` | device |
| `Tab` | channel, noise gate, mic delay, picture offset |
| `←` `→` | change the value |

## Environment variables

You do not need these for normal use. They change how the game starts.

| Variable | Effect |
|---|---|
| `RSING_SONGS` | Path of the song library. A path given on the command line comes first. |
| `RSING_THEMES` | Path of the folder with your own themes. The other folders are then not searched. |
| `RSING_FULLSCREEN` | `1` starts in full screen, `0` in a window. |
| `RSING_VIDEO_HWACCEL` | `none` decodes videos without the graphics card. `auto` is the default. You can also name the methods to try, separated by commas: `videotoolbox` on macOS; `d3d11va`, `dxva2`, `qsv`, `cuda`, `vulkan` on Windows; `cuda`, `vaapi`, `vdpau`, `drm`, `vulkan` on Linux. Methods that the bundled FFmpeg does not have are skipped. |
| `RSING_AUDIO_OUTPUT` | Linux: name of the PulseAudio or PipeWire output. `default` keeps the output of the system. |
| `RSING_MIC_FILTER` | Linux: `0` lists all input devices, also those that are usually not microphones. |
| `RSING_FRAME_STATS` | `1` prints frame times to the terminal every second. |

Example for Linux:

```sh
RSING_FULLSCREEN=1 RSING_SONGS=~/Karaoke ./dracanto
```

On macOS:

```sh
RSING_FULLSCREEN=1 RSING_SONGS=~/Karaoke /Applications/Dracanto.app/Contents/MacOS/Dracanto
```

In the Windows command prompt:

```bat
set RSING_FULLSCREEN=1
Dracanto.exe
```

## Where your data is stored

| System | Folder |
|---|---|
| macOS | `~/Library/Application Support/rsing/` |
| Windows | `%APPDATA%\rsing\` |
| Linux | `~/.config/rsing/` |

- `settings.json` holds the settings, favorites and microphone choices.
- `statistics.sqlite3` holds profiles, history and records.
- `statistics.before-….sqlite3` is a copy that a newer version of the game made
  before it changed this file. You can delete it when everything works.
- `editor-shortcuts.json` holds the keys that you changed in the song editor.
- `recovery` is a folder with unsaved work from the song editor, one text file
  for each song. Below its first line, such a file is a complete chart. If you
  delete it, this work is lost.

Close the game before you copy or move this folder. To back up everything, copy
the whole folder. All data stays on your computer.

## Troubleshooting

**The game shows no songs.** The song selection names the folder in which it
looked. Check that your songs are there and restart the game.

**One song is missing.** Its chart or music file has a problem, or the chart has
more than two voices. Start the game from a terminal to see the reason. On
macOS:

```sh
/Applications/Dracanto.app/Contents/MacOS/Dracanto
```

On Windows, in the folder of the game:

```bat
Dracanto.exe 2> log.txt
```

**The game does not hear me.** Look for the
[message about the microphone](#muted-or-broken-microphones). Then check:

- macOS: **System Settings → Privacy & Security → Microphone** must allow
  Dracanto, and **Sound → Input** must show a level.
- Windows: **Settings → Privacy & security → Microphone** must allow desktop
  apps.
- Linux: the input must not be muted in the sound settings.

If you started the game from a terminal on macOS, the terminal needs the
permission.

**My voice reaches the wrong player.** Two microphones on one device use its two
channels. Swap them under **Settings → Microphones**.

**The loudspeakers score points.** Raise the noise gate, or move the microphones
away from the loudspeakers.

**The notes come too early or too late.** If your voice appears late, change the
mic delay. If picture and music do not fit together, change the picture offset.
Turn on the game mode of your TV.

**There is no sound.** The game plays on the default output of the system. Choose
the right one there. On Linux you can also set `RSING_AUDIO_OUTPUT`.

**The video stutters or stays black.** Start the game with
`RSING_VIDEO_HWACCEL=none`. A song without a working video shows its background
picture or its cover.

**The game does not start and names a graphics driver.** It needs Metal,
Direct3D 12, Vulkan or OpenGL. Install the current driver of your graphics card.

**Everything is slow on Windows.** Start the game with `Dracanto.exe 2> log.txt`
and read the line `Dracanto graphics` in `log.txt`. If it says `Cpu`, Windows has
no graphics driver for the game.
Install the driver of your graphics card, or turn on 3D acceleration in your
virtual machine.

**The screen turns off during a song.** On macOS and Windows the game prevents
this. On Linux, turn off the energy saving of the display while you sing.

**Statistics are unavailable or cannot be saved.** Run Dracanto only once at a time. Then check that
the disk has free space and press `F5`.

**The game says that damaged settings were reset.** It keeps the old file as
`settings.json.bak` in the [data folder](#where-your-data-is-stored). Damaged
shortcuts of the song editor are kept there as `editor-shortcuts.json.bak`.

**I want to start fresh.** Close the game and rename the data folder. The game
creates another one.

---

*This text was written with AI. See [Made with AI](../README.md#made-with-ai).*
