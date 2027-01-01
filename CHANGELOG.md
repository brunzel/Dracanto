# Changelog

## 1.5.2

- Teams, Challenge, Tic Tac Toe and tournaments now show the results of each round before the standings, board or bracket. You can see who won, how everyone sang and how the rules changed the scores. Medleys show the results after the last excerpt.
- The Top 8 appears only when a result qualifies for song records. Twelve contest modes allow records. The others, including **At most 3000**, **Pitch Perfect** and **Music Off**, still count toward the contest. Existing records stay unchanged. See [Song records](docs/help/en/modes.md#song-records).
- The full in-game help is now available in Spanish and French, including screenshots and the keyboard and controller shortcuts for each screen. Search works with or without accents.
- Scrolling a drop-down list no longer jumps to the item under the mouse pointer. Each language shows its flag, and Canti appears beside both of his settings. With reduced motion, he stands still.

## 1.5.1

- Microphones connected to the computer stay on P1 to P6 when singers change places between rounds. This fixes a bug where an old phone registration could move a USB or wireless microphone to another singer.
- Phone microphones still follow their singers. Open Mic keeps each guest’s choice of microphone.
- The game asks before you take a channel reserved for another place, even when a phone is in use there. If older settings assign the same channel twice, only the first place receives sound. Open **Microphones** and choose a different channel for one of the two places.

## 1.5.0

### Singing and song selection

- Choose Normal, Medley or Karaoke under **Sing**. Karaoke plays a queue with large lyrics and needs no microphones. You can add songs while someone sings.
- Search by title, artist, year, genre, language or lyrics, including on phones. Group songs by artist. The song menu can share the average score for a single song.
- Press `Cmd+R` on macOS or `Ctrl+R` on Windows and Linux to rescan the library. Shortcuts shown in the `F8` song menu also work while it is open.
- Pausing fades the sound out. On resume, sound and video replay up to three seconds together as the sound fades in. Lyrics, notes and scoring pick up exactly where you paused.
- Normal and Retro show the current view and original vocal level. `V` changes the view in both layouts. Retro keeps the picture clear behind the notes after a pause.

### Party

- Challenge supports 2 to 24 people or a league of 2 to 8 teams, with up to 6 simultaneous singers. Improved schedules balance the pairings for 5, 7 and 9 people.
- Players or teams take turns choosing songs in Challenge. Confirm the filter before drawing. It stays locked for that round. Challenge medleys use no jokers.
- Play Tic Tac Toe or run a knockout tournament for up to 16 players. Group tournaments support up to 32 players and show how many songs extra microphones save in the first stage.
- Teams and Tic Tac Toe allow up to 10 players per team. Give each team a name, invite players by QR code and see who has joined. Teams can choose singers after the draw.
- A joker can also buy the song next to the draw. Skipped songs stay out of that draw. Songs already sung stay out of the rest of the contest.
- Change the lineup during a contest, repeat a round if a voice was missing or save the game for another day. Back closes one screen at a time. Returning from the standings keeps the current song and its preview.
- Open Mic remembers the evening and can start the next group automatically.

### Controls, profiles and statistics

- `F1` opens the current screen’s keyboard and gamepad controls above the instructions. Scroll immediately with the arrows or D-pad. **View** or **Share/Create** opens the actions for the current screen.
- During a song, **Menu/Options** pauses, **LB/L1** changes the view and **RB/R1** toggles the original vocals. The triggers adjust the vocal level.
- Check microphone assignments during party setup and before a song. Singer cards show the note, pitch curve and volume. Reassigning an occupied channel requires confirmation and leaves the previous player without an assignment.
- Search for a profile, use the typed name for a new profile or sing as a guest. Deleting a profile asks for confirmation by name and keeps its past results.
- Statistics show all five contest types. New individual song results count from 100 points. Contest scores, imports and previous results are unchanged.
- Choose the theme under **General**. Retro Blue keeps the stars and removes lines behind headings.

## 1.4.2

- Song selection: a click on the results beside a song, or **Ranking** in the song menu, shows everybody who sang it
- Statistics: delete results (`Delete`): only one, all of a day, a song or a singer, or all of them. The game asks first and keeps a copy
- While singing: a tilde in the lyrics for every further note on which a syllable is held, as in the file. **Settings → Notes and lyrics** turns this off
- While singing: the names of the tones (C, C#, D …) at the left edge of the note sheet, if you want (**Settings → Notes and lyrics**)
- Medley: songs that are short altogether, for example only a chorus, are taken in full
- Medley: **Sing shuffled** (`Shift+F9`) mixes the order of your list and keeps the songs of an artist apart
- Song selection: groups by medley (`F4`) show which songs have marks, an automatic part or none
- Song selection: **Top 5** beside a song, and the difficulty can be hidden (**Settings → Songs**)
- Challenge and party: the medley modes are locked while fewer than 5 suitable songs are there, and the list says so
- Song editor: every note has its name (C, C#, D …), and the bar with all lines shows the start of the preview and both ends of the medley clearly
- Linux: the graphics card decodes videos, on NVIDIA through its own driver and on other cards through Vulkan. The packages could only use the processor until now. AV1 videos play for the first time if the card can decode them
- NVIDIA Jetson: the video chip decodes videos, through NVIDIA's GStreamer packages. There are packages for the Xavier NX (JetPack 5) and the Orin NX (JetPack 7) with every release from now on
- NVIDIA Jetson: sound also reaches the television if the system is not in English or if HDMI is already chosen as its output, and a sound server that does not answer no longer keeps the game from starting
- Videos that the processor decodes use several cores and need about half the time
- The game no longer mistakes a video for one from the graphics card that the processor has decoded with a single core
- The window gets every frame only when it is finished. For a player with an AMD graphics chip on Windows, this ended small stutters
- Canti bobs calmly beside the song list, also with songs whose `#BPM` is a multiple of the real tempo

## 1.4.1

- Pitch detection hears much better beside loudspeakers, above all with phones and loud music. Fewer wrong octaves, also with headphones
- Music from the loudspeakers hardly earns points any more when nobody sings
- The delay of a microphone is found while you sing in most rooms, not only in some

## 1.4.0

- Original vocals quieter or off (`U` `I` `K`): with a backing track of the song, a stereo filter or optional AI (HTDemucs) that separates the singing from the music. It runs only on your computer (graphics card or processor), never in a cloud. Its model is a download of 84 MB
- Four new modes for party and Challenge, 39 in all: **Blind in Lead**, where moving ink covers the notes of whoever leads, and **Music Off**, where the song is silent for a line now and then. Both also as a medley
- Challenge: choose the song by genre, decade, year, language, edition or playlist, not only by folder. A joker draws again, also from somewhere else
- New pitch detection: fewer wrong octaves, and better with loud music or a second voice
- The sound of the loudspeakers is filtered out of microphones and phones, and their delay is measured while you sing
- Open Mic: a fair queue. Whoever has not sung for longest sings next, and nobody twice in a row while others are ready
- Skip automatically: long intros, long breaks and the ending, each with its own number of seconds (**Settings → Singing**). Normally all three are off
- Medley: the points stay for 3 seconds after each song, so that everybody sees who has won. The time can be changed or switched off
- Medley: the music goes on after the last note, and one song fades over into the next
- Song selection: the difficulty of a song is estimated anew. It fits better what singers really reach, and a single high or long note no longer decides
- Large song folders load in about half the time and need less than a quarter of the memory
- With a picture offset, the sung notes no longer come too late or in jumps, and its test fits the game
- No more light that swings with the beat or by itself
- A single star on a note that was hit in full instead of a flash. Golden notes: turning stars, sparks and a small explosion
- Retro: the bar at the bottom shows the sung parts, how well each line went and the length of the song, as on the normal screen
- Song selection: the line below the covers names all genres of a song, not only the first
- No notes in the count-in if a long intro follows. They stood there and vanished when the song started
- Party: **Shuffle teams** always deals other teams, also when nobody has a name
- After the last note the crown is always on the card of the one who has won
- Help: `↑` `↓` choose a page, `→` goes into it and `←` back to the list
- The bar at the right edge of the help and of the commands in the editor can be dragged with the mouse
- `#AUDIO` comes before `#MP3` if a song has both

## 1.3.0

- Phones as microphones, without an app (`F10`)
- Party mode **Open Mic**: guests choose songs on their phones, with a queue and standings
- Easy and Medium forgive singing a little too early or too late
- Consonants and short breaths cost no points, low voices are recognized down to 62 Hz
- Every microphone has its own delay, measured on the microphone page
- Hide microphones that nobody sings into
- Statistics with charts
- Import and export of results from UltraStar (`Ultrastar.db`)
- Results stay with a song that another program has changed
- Portable with a file `portable.txt` beside the program
- After a pause, a number counts down before the song goes on
- `Page Up` and `Page Down` change the volume wherever music plays. Letters of the song list: `Shift+←` `Shift+→`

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
