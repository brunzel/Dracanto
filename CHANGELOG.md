# Changelog

## Unreleased

- Phones as microphones, without an app (`F10`)
- Party mode **Open Mic**: guests choose songs on their phones, up to six sing together, with a queue,
  an organizer, medleys of five songs and standings after every round
- On the phone: browse by folders, groups and playlists, search in the lyrics, and preview a song with
  video, notes and lyrics, also in full screen
- The page on the phone has the theme of the game and shows the connection
- Warm up before every song: the game and the phones show the pitch as a line, somebody starts the song
- Every microphone and every phone model has its own delay, measured on the microphone page (`Enter`)
- Pitches count by the time at which they were sung
- Easy and Medium forgive a voice that is a little early or late (100 and 50 ms), not only one that is a
  little off; consonants and short breaths cost no points on any level
- No sound of a microphone is lost any more when the computer is busy, and very low voices are heard
- The song pauses when a phone is lost, and phones that were microphones stay in the list
- The delay of every singer can be changed in the pause; the row **Mic delay** in the settings is gone
- `Page Up` and `Page Down` change the volume wherever music plays. New keys for what they did before:
  `Shift+←` `Shift+→` for the letters of the song list, `↑` `↓` for the pages of the results, `Tab` for the
  categories of the settings
- After a pause, a number counts from 3 before the song goes on
- Hide microphones that nobody sings into, such as those of remote desktops, on the microphone page (`Delete`)
- The sung notes on the screen only grow: nothing is drawn before the microphone has told it, so no bar
  jumps back
- The theme Retro Blue has no line behind the texts at the lower edge any more
- On the phone: covers in the queue, own songs and songs that somebody has chosen stand out, and how often a
  song was sung this evening
- Statistics with a bar for all pages and charts: when you sang, how the points spread, the progress of a player
- Lists in the statistics scroll with the wheel of the mouse and a bar that can be dragged
- Results from UltraStar: import and export of `Ultrastar.db`, from the statistics, the settings or by dropping
  the file on the window; they count for records, averages, plays and performances
- Results, favorites and playlists stay with a song that another program has changed
- A file `portable.txt` beside the program keeps all data there
- The top 3 beside a song shows every singer only once; the setting **Top 3 singers** is gone
- Singers without a profile count in the statistics like all others; the same name is the same person
- Phones keep their name, their songs and the role of the organizer when the computer gets another address
- Writing in gold can be read in the light themes, and connected phones are never orange
- Open Mic: choose the profile of a guest at the computer (`F2`) or on the phone of the organizer

## 1.2.1

- Medley of 5 random songs of the group or the search (`F2`)
- Medley with the selected song (`F9`)
- Singing screen **Retro**, as in the CMD version
- A flash for every full note, an explosion of stars for a line of them, twinkling golden notes

## 1.2.0

Feature sync with the CMD version of UltraStar Deluxe.

**Playing together**

- Up to six singers, note sheet shared or per person
- Party: two or three teams
- 35 game modes for party and Challenge
- Challenge: handicap, drawn pairs, songs of one folder or playlist

**Songs**

- Playlists (`F5`), with `.upl` import and export
- Groups by folder, genre, decade, language, edition or first letter (`F4`)
- Playback without singing (`F7`)
- Song menu (`F8`)
- Several song folders
- Medley: up to 90 songs
- MIDI import (`Ctrl+M`), check of song files

**Singing**

- Settings in the middle of a song (`E`)
- Camera in place of the video (`W`)
- Voice recording
- Hide notes, points and lyrics (`N`, `L`)
- Lower the voice in the song (`K`)
- Rating bar on the score card

**Other changes**

- Settings in categories, with many new ones
- Gamepads
- Help with pictures (`F1`)
- Eight best results after a song
- Theme Retro Blue
- Piano sound in the song editor
- Applause quieter, with a volume of its own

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
