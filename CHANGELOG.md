# Changelog

## Unreleased

**What is different without changing a setting**

- The applause after the songs of a medley is quieter. It has a volume of its own,
  40% at first, and does not follow the sound effects any more. 0% switches it off.
- The settings are sorted into categories. All old settings are still there. `Enter` or a
  click on a row shows all of its values in a list.
- `E` opens the settings in the middle of a song, and so does the pause. The song waits, and
  goes on with what you have changed.
- Freestyle lyrics are slanted.
- The first start makes a copy of the file `statistics.sqlite3` beside it. Dracanto 1.0
  and 1.1 can still use the file, and show the first four singers of a round.

**Sing with more people**

- Up to six singers. Each has a color and a shape of their own.
- On request, every singer has a note sheet of their own. The notes come in three sizes.
- Party: two or three teams of one to four people sing 2 to 32 rounds. Who has sung least
  in a team is next.
- 35 game modes for party and Challenge, such as Blind, First to 5000, Battle Lines and
  Pitch Perfect. You choose which of them are drawn, for party and Challenge separately: 15
  are selected for a party at first, and none for a Challenge.
- Challenge can use the game modes, a handicap, drawn pairs, another number of jokers, and
  the songs of one folder or playlist. Without them it is as before.

**Songs**

- Playlists, also from and for other games as `.upl` files. They are groups in the song
  selection, and a source for Challenge and party.
- `F4` groups the songs by folder, genre, decade, language, edition or first letter.
- `F8` opens a menu with everything that you can do with a song.
- The search finds title and artist in any order of the words, and lists those songs
  before the ones with a hit in their lyrics.
- Shuffle plays the songs one after another in the song selection.
- Several song folders. You choose them in the settings, without a restart.
- The settings list the songs that were skipped, and why. On request, every version of a
  song in a folder is in the list.
- A medley can have up to 90 songs, and on request only songs with medley tags.
- `Ctrl+M` in the song selection makes a song file out of a MIDI file.
- A check of a song names the mistakes in its file and rates it.

**Singing**

- A camera can take the place of the video. `W` switches it on and off. The pictures are
  not stored.
- On request, your voices are recorded, one file per singer. You can listen to them after
  the song.
- `N` hides notes, points, lyrics and time one after the other, `L` only the lyrics.
- `K` removes most of the voice of a song in stereo, `Page Up` and `Page Down` change its
  volume, and `A` changes how the video fills the screen.
- Lyrics have four effects, and can show the names of the notes instead of the words.
- Clicks on the notes or the beat, and an extra display with a rating bar, the microphone
  or the points that are still possible.
- Without the line bonus, or when everybody gets the average of the group, a result does
  not count for records.

**Results and statistics**

- After a song, a list can show its eight best results. After a medley, every song has a
  page.
- The song selection can show the three best results of a song.
- The statistics list the songs that nobody has sung, and those with a video. Changing the
  tab no longer moves the whole page.

**Gamepad, help and look**

- Gamepads of Xbox, PlayStation and others work on every screen except the song editor.
  The hints show the buttons.
- `F1` opens a help with pictures, in English and German. Its list of keys is in all
  languages. In the song editor, `F1` shows all commands with their keys, as `Tab` does.
- The theme Retro Blue, with a background of its own. Canti wears headphones there.
- `F12` saves a picture of the screen.
- The main menu shows the version of the game, and `→` reaches **Quit**.
- Options on the command line choose song folders, language, window and data folder.
  `--help` lists them.

## 1.1.1

**Medley**

- Songs fade into each other instead of changing abruptly.
- You choose how long the next song plays before its first note, from 3 to 15 seconds.
  They are counted down. Until now it was always 2 seconds.
- People applaud after every song. The medley page switches that off.

**Canti**

- The settings can send Canti away, only while singing or completely. He asks sadly
  before he goes, and he is glad to come back.

## 1.1.0

**Singing**

- Duets: two parts above each other, each with its own notes, lyrics and singers.
  The countdown shows who sings which part and lets you change it with `Tab`, `1`
  to `4` or the mouse. `Space` stops it.
- Results of a duet name the part of every singer. If you sing different parts, there
  is no winner, because the notes differ. Instead you see the average that you reached
  together.

**Song editor**

- `Ctrl+E` in the song selection opens a song in the new editor. It changes notes,
  lyrics, line breaks, BPM, GAP, preview and medley with the keys of the UltraStar
  Deluxe Challenge, Medley & Duet Mod.
- It edits duets with both parts on the screen. `Ctrl+Shift+D` makes a duet out of a song,
  or a normal song out of a duet. Records go along, and those of part 2 end with the duet.
- It plays a note, a line, the rest of the song or the medley: the song, the notes as
  tones, or both, with a click on every note. The cursor goes along, and what you mark
  or change meanwhile is heard at once.
- `V` shows the video while the song plays, and the picture follows at once when you
  change the VideoGap.
- The mouse can drag notes and their ends, and buttons change BPM, GAP and VideoGap. All
  of it does the same as the keys.
- `Tab` in the editor shows all commands with the keys of your keyboard. You can give
  every command other keys.
- You can sing notes in: a bar shows your pitch, `N` gives it to the note, and
  `Shift+N` and `Alt+N` record your voice as a track behind the notes. Headphones are
  recommended.
- Saving is safe: the first save keeps the old file as `.txt.bak`, unsaved work
  survives a crash, and results and favorites move to the changed song.

**Songs**

- Duets are in the song list, with a sign on their cover and in a group of their
  own. The search finds the words of both parts. Challenge and Medley leave
  duets out.
- A folder can hold a song and its duet. Both appear in the list.
- A duet chart with notes in only one part is a solo song now and appears in the
  library.
- Charts with more than two voices are skipped, with a message in the terminal.
  Until now, the notes of a third voice could end up in the song.
- A folder whose first chart has no music file shows the next chart that works.
- A damaged chart with an endless rap note or a pitch far outside any voice no longer
  fills the memory while you sing it.

**Look**

- The arrows in the lines of keys look the same on every computer.
- On Windows, bold Russian and Greek texts and some Vietnamese letters use the fonts of
  Dracanto now, no longer one of the system.

**Corrections**

- M4A and MP4 files play in time with their notes. They were 21 to 48 ms late,
  because the delay of the encoder was played too. Nothing changes for MP3, Ogg,
  FLAC and WAV.
- On Windows and Linux, a key that is still down when the window comes back to the
  front, such as the `Tab` of `Alt+Tab`, does nothing in the game any more.
- On a Mac, the settings are also saved when their folder is on a network drive that
  cannot confirm what it has written.

**Statistics**

- Duets have one record for each part and difficulty. Song selection, records and
  history say which part it was.
- The statistics can store the parts of a duet. The first start makes a copy of
  the file `statistics.sqlite3` beside it. Dracanto 1.0 can still use the file.

## 1.0.0

The first release.

**Singing**

- 1 to 4 singers at once, each with their own difficulty: *Easy* accepts notes that
  are up to two semitones off, *Hard* only the right one. The octave does not matter.
  Every song gives up to 10,000 points, long or short.
- Arrows tell you to sing higher or lower, and a meter shows how close you are to the
  full bonus for the line. A trophy appears when you beat the record of the song.
- The stage gets brighter in the chorus and when you sing well. The game takes repeated
  lyrics as the chorus, and the medley part if the song file marks one. This is only
  for the eye and gives no extra points.
- Results with your points for notes, golden notes and line bonus, how well you sang
  each line, and with several singers, who was ahead at which time.
- A notice when a microphone is muted, before, during and after a song.
- A page that explains and checks each microphone and its delay.

**Songs**

- UltraStar songs with audio, video, covers and backgrounds. Song files are
  never changed.
- Search in titles, artists and lyrics, sorting, and groups for favorites, new songs,
  the 50 most sung and those that nobody has sung yet.

**More ways to play**

- Challenge, a tournament for 2 to 9 people who share two microphones. In every round
  two of them sing the same song against each other, then the next pair takes over. By
  default everybody meets everybody twice. The songs are drawn, from a group that one
  of the two chooses, and five jokers per round let you draw again. A win gives 2
  points, a draw 1. The rules come from the Challenge mod for UltraStar Deluxe.
- Medley, parts of about a minute from several songs in a row. The game draws 5, 10 or
  20, or you choose up to ten yourself.
- Records for every song, a history for every player and the wins in Challenge, stored
  on your computer only.

**Look**

- Canti, a 3D plush dragon with 17 animations.
- Six color themes, or your own in a small text file. The settings can reduce the
  animations.
- 21 languages.

**Platforms**

- macOS on Apple Silicon and Intel, Windows on x64 and ARM64, Linux on x64 and
  ARM64. The scripts can also build packages for NVIDIA Jetson.

**Known limits**

- The packages are not signed by a registered developer. macOS and Windows ask
  before the first start.
- Duet charts are skipped.
- On Linux the display may turn off during a song when the system is set to do
  so.

---

*This text was written with AI. See [Made with AI](README.md#made-with-ai).*
