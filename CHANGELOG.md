# Changelog

## Unreleased

**Medley**

- Songs fade into each other instead of changing abruptly.
- You choose how long the next song plays before its first note, from 3 to 15 seconds.
  A ring counts them down. Until now it was always 2 seconds.
- People applaud after every song. The medley page switches that off.

**Canti**

- The settings can send Canti away, only while singing or completely. He asks sadly
  before he goes, and he is glad to come back.

## 1.1.0

**Singing**

- Duets: two parts above each other, each with its own notes, lyrics and singers.
  The countdown shows who sings which part and lets you change it with `Tab`, `1`
  to `4` or the mouse. `Space` stops it.
- Results of a duet name the part of every singer. Different parts have no winner
  and no race. Instead you see the average that you reached together.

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

- 1 to 4 singers with live pitch detection, golden notes, streaks and up to
  10,000 points each. Every singer has their own difficulty.
- Notes that follow the melody, an answer to every line, stars and records to
  chase, and a stage that reacts to the chorus and to the singers.
- Results with points, stars, a map of all lines and the course of the round.
- A notice when a microphone is muted, before, during and after a song.
- A page that explains and checks each microphone and its delay.

**Songs**

- UltraStar songs with audio, video, covers and backgrounds. Song files are
  never changed.
- Favorites, never sung, most sung, sorting, and search in titles, artists and
  lyrics.

**More ways to play**

- Challenge, a tournament for 2 to 9 people on two microphones.
- Medley, a row of short excerpts, drawn at random or chosen by you.
- Statistics and profiles, stored on your computer only.

**Look**

- Canti, a 3D plush dragon with 17 animations.
- Six themes, themes of your own, and three levels of motion.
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
