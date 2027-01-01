# Architecture

How Dracanto is built, which rules always hold, and why things are the way they are. Players
find their documentation in [GUIDE.md](GUIDE.md) and in the [help](help/en/getting-started.md),
instructions for building and testing are in [DEVELOPMENT.md](DEVELOPMENT.md). Dracanto began as a rewrite of a Python prototype.

## Crates

The game is a Cargo workspace. Each crate owns one topic, and reusable behavior lives in the
narrowest crate that can own it. State and arithmetic can be tested without a window; the GPU,
media files and devices stay at the edges.

```mermaid
graph TD
    bin[rsing-bin<br/>uses every crate but rsing-phone-web] --> ui[rsing-ui]
    bin --> video[rsing-video]
    bin --> stems[rsing-stems]
    stems --> audio
    ui --> scoring[rsing-scoring]
    ui --> library[rsing-library]
    ui --> pitch[rsing-pitch]
    ui --> audio[rsing-audio]
    ui --> render[rsing-render]
    ui --> platform[rsing-platform]
    video --> audio
    video --> render
    video --> platform
    library --> format[rsing-format]
    library --> platform
    scoring --> format
    ui --> format
    bin --> phone[rsing-phone]
    phone --> scoring
    phone --> library
    phone --> audio
    phone --> format
    phone --> platform
    web[rsing-phone-web<br/>in the browser of the phone] --> pitch
```

| Crate | Owns |
|---|---|
| `rsing-format` | UltraStar model, parser, validation, lossless document for editing, beat and time conversion, medley excerpts, reader for MIDI files, value of a chart |
| `rsing-library` | Song scan, search, song facts, settings, playlists, statistics database, saved contests, files of the song editor |
| `rsing-audio` | Decoding (Symphonia), output (cpal), `SongClock`, loudness, effects, removal of the voice and clicks, sound of the song editor, WAV files, visualizer |
| `rsing-video` | Decoding (FFmpeg), hardware acceleration, frame window, video shader, pictures of the camera as frames |
| `rsing-pitch` | Pitch detection, echo suppression and delay estimation in pure Rust |
| `rsing-stems` | Optional separation of the vocals with HTDemucs: download and check of the model, worker, cache |
| `rsing-scoring` | Matching of voice and notes, points, estimate and measurement of the microphone delay |
| `rsing-render` | 2D renderer on wgpu, text, icons, signs of gamepads, images, themes, 3D scene of the mascot |
| `rsing-ui` | State and layout of all screens, rules of Challenge and Teams, logic of the song editor, help, texts, motion; writes draw lists only |
| `rsing-platform` | System differences: paths, disks, microphones, cameras, gamepads, hardware choice, display |
| `rsing-bin` | The program `rsing`: window, input, and ownership of all live media and devices |
| `rsing-phone`, `rsing-phone-web` | Phones as microphones through their browsers: the server with guests, wishes and queue, and the page with its pitch detection, see [PHONES.md](PHONES.md) |

A frame runs like this: `rsing-bin` polls its workers, reads the song clock, advances the
state in `rsing-ui`, collects one draw list, and gives it to `rsing-render`. Microphone blocks
travel from the worker in `rsing-platform` through `rsing-pitch` into one scoring engine per
singer.

## Invariants

**The audio output is the only song clock.** The output callback counts the source frames it
has played, and `SongClock` publishes that number. Video, lyrics, pitch samples and scoring read
it. No timer, frame time or animation ever advances the song, so nothing can drift from what is
heard. The clock has two readings. `position_ms()` is exact and used for points. `display_ms()`
smooths the steps between two callbacks, which would make lyrics and notes jerk, and never runs
ahead of the exact position.

**Scores are exactly 0 to 10,000 for every singer and every song.** Golden notes weigh twice as
much. Silence and unvoiced sounds are not a wrong pitch, and a missing microphone block is not
silence. Presentation never changes points. The rules of a [game mode](#game-modes) keep points of
their own beside them, and a round with other points is never a record.

**No CPU color conversion in the normal video path.** Decoded planes go to the GPU as they are
and a shader converts them. On macOS, hardware frames reach Metal without a copy. The software
path stays complete, because every step above it may be refused by a driver. The same shader takes
the pictures of a camera.

**Every resource has a limit.** Queues, caches, frame windows, threads, retries and animation
events are bounded. A longer song, a larger library or a broken file may cost quality, never
unlimited memory.

**Nothing blocks the UI thread.** Files, decoders, devices, the database and even the closing of
media run on workers. Results carry a generation number, so an answer to an old question is
dropped. Media that fades out or is still in use by the GPU stays alive until it is safe to
release.

**System differences belong to `rsing-platform`.** Two exceptions exist: the zero-copy import in
`rsing-video` needs CoreVideo and Metal types at the place where frames are drawn, and
`rsing-bin` picks the usual fullscreen key of the system.

**Embedded fonts and theme tokens only.** The interface uses the embedded fonts and every color is a
token of the active theme. System fonts, emoji and colors written into a screen would look
different on every computer or fail in one of the themes. Writing in gold or in the color of a singer
goes through `inks::ink`: light themes darken it until it can be read, dark ones leave it as it is.
What works or is connected uses `inks::good`, because the color of success is a warm one in Sage and
would look like a warning.

## Song format and scanning

The format itself is described in [SONG-FORMAT.md](SONG-FORMAT.md).

- **Tolerant reading.** Libraries contain charts of twenty years. Malformed numbers fall back to
  defaults, unknown tags are skipped with a warning, and one bad song never stops the scan.
  Required are title, artist, a positive BPM and an audio file that exists.
- **Encoding.** UTF-8 comes first, then CP1252. CP1250 is used only if `#ENCODING` names it.
  Other values of that tag are ignored, because the tag is often wrong.
- **`#MP3` and `#RELATIVE`** are deprecated but frequent, so both work. In relative charts only
  the end of a phrase moves the offset, as in UltraStar Deluxe.
- **Continuation notes** (`~`) are drawn and scored, and word boundaries survive them. `Note::text`
  has no tildes beside letters, so search, preview and phones need no rule of their own.
  `Note::written` keeps them for the lyrics while singing, where a setting decides.
- **File names** that differ from the tag in case or accents only are accepted if exactly one
  file matches. Libraries move between systems with different rules for names.
- **A song is either solo or a duet.** The parser fills the common lines or both parts, never a
  mixture, so nobody has to ask what notes outside the parts mean. `Song::voice` shows one part
  as a solo song: scoring, notes and lyrics then need no rules for duets. Fingerprint, end and
  playback always take the whole song.
- **More than two voices** make a chart invalid, because no other reading of the extra notes
  would be right. The rules for all markers are in
  [SONG-FORMAT.md](SONG-FORMAT.md#how-duets-are-read).
- **A folder gives up to two songs:** its first usable solo chart and its first usable duet, the
  solo chart first. The one that is named like the folder is preferred, then the alphabet
  decides. A chart without its music leaves the place to the next one. The video collage takes one
  entry of each folder, because both show the same video. `chosen_of_its_kind` gives the same answer
  for one chart, before the next scan.
- **All versions of a song** is a setting, because most folders with several charts hold the same
  song again. With it, every chart that differs in notes, music or video is an entry of its own.
  `version_name` tells them apart by the name of the file or of a folder.
- **What is left out is said.** `Library::skipped` holds every chart that is not in the list with a
  `SkipReason`: mistakes, missing music, an unreadable file, another chart of the folder, a missing
  song folder. The settings show this list, and the terminal gets the same reasons.
- **The scan** reads every chart at each start, on 8 threads in the background, and all songs arrive
  at once. No index can point to a wrong song that way. It takes several song folders. One that lies
  inside another counts once.
- **The scan asks the disk as little as possible,** because each question takes long on a network
  share. A folder is listed once, and the names of music, cover and video are looked up in that list.
  `resolve_name` asks for them where only one chart is read. A chart costs one open file. Reading
  takes 8 threads on every computer, since they mostly wait. `Cores` lets only as many of them parse
  as there are cores, so the menu stays smooth.
- **The library keeps no times of the lyrics.** For 28,000 songs they took 1.25 GB, and only the
  lyrics that run in the round of a Challenge need them. The preview reads the chart of that song
  again on its audio thread.
- **A new library waits for everything alive that knows a song by its place in the old one**
  (`library_may_change`): a contest, a song from its count-in to its results, the queue of Karaoke, the
  group that is called to the stage of Open Mic, the editor and the check of a chart. It asks for these
  things and not for the page that is open. So the songs arrive on every menu and setup page, and a contest
  keeps its songs whichever page somebody opens during it. A list over the screen that points at songs is
  waited for, too.
- **Songs that are read again keep their place** (`read_again.rs`). `NewPlaces` finds every song of now in the
  new library: by its file, otherwise by its chart in another file. The song list and the queue of a medley
  follow, and the songs that nobody knew are counted for the message. If a root cannot be read, its songs of
  now stay behind the new ones, and the game names the folder. The list then has everything that can be read
  and nothing vanishes with a disk that sleeps.
- **A chart has an identity that does not depend on its place.** The fingerprint is a SHA-256 of
  title, artist, timing and notes. File names, category and lyrics are left out, so scores,
  favorites and the last song survive a moved or renamed folder. A chart with CP1250 letters
  keeps the fingerprint of its CP1252 reading, which older results use.
- **Results follow a chart that another program has changed.** `song_files` keeps in
  `song-files.json` which fingerprint every file had at the last scan. If a file has a new one, and
  no file of the library has the old one any more, results, favorite and playlists move as after a
  change in the song editor. They stay if a copy with the old content may be on a disk that is missing
  now, and if title and artist are both new: that is another song in the same file. The list is
  written after the statistics have moved the results, so a crash in between repeats the move and
  loses nothing. A file that was renamed and changed at once is not recognized.
- **Difficulty marks** from 1 to 5 come from four values: pitch range, number of different tones,
  steps between notes, and syllables per second in the quick lines. Each lies somewhere between
  easy and hard, and their weighted mean gives the marks, so no value alone tips a song over. The
  outermost 3% of the singing time do not count for the range: a single high note makes no song
  hard. Rap has only its speed. Weights and limits follow a comparison with some two thousand
  results of singers. Long notes were part of it once, but the songs with long notes had the
  better results. The marks are an estimate that divides a normal library into useful groups. A
  duet has the marks of its harder part.
- **Search** (`search`) compares folded text: case, accents, quotes and dashes do not matter. The index is
  built once during the scan and includes the lyrics. Five kinds of hits (`Hit`) follow each other: title or
  artist hold the text as it was typed, both together hold all its words in any order, names and facts
  together hold them, the lyrics hold the text, and all together hold every word. A word finds a name anywhere,
  but a fact and a single word of the lyrics only from its beginning: `rock` is not in `Shamrock`, and otherwise
  common syllables would find half of the library. A single letter looks at no facts.
- **Years and languages are understood, not compared** (`years.rs`, `languages.rs`). `80er`, `80s`, `anni 80`
  and `1990-1999` become spans of years, so a decade needs no field. A language is known by its English,
  its German and its own name. `SongQuery::reasons` says afterwards which part of which fact was found, and
  the screen colors exactly that. For 20,000 songs one typed letter takes less than 10 ms, because `memmem` goes
  through the lyrics and only songs without a better hit are looked at there.
- **Songs from MIDI files.** `midi` reads formats 0 and 1 without a dependency and never fails on the
  inside of a file: a damaged track ends where it is damaged. File, events and texts are bounded,
  whatever the file claims. A chart has one voice, so the highest note of a chord stays and a note
  ends where the next one begins. The page writes a new `.txt` beside the MIDI file and never
  replaces one.
- **The value of a chart** (`quality`) follows the mod named in the [credits](#credits): five
  values from 0 to 100, weighted. It is a pure function of the bytes and the best results.
- **Editing needs a second representation.** `Song` normalizes on purpose: spaces become word
  boundaries, `~` beside letters leaves the text, `#GAP` loses its fraction, unknown lines are dropped.
  That is right for scoring, lyrics and search, but a file written from it would lose all of
  this. The scan also reads every chart, and raw text would cost memory for nothing. So the editor
  works on `ChartDoc`, which keeps the lines of the file, whole beats and literal lyrics.
- **`ChartDoc` keeps no record of edits.** Every note, phrase end and tag knows the line it came
  from. The writer copies this line as long as it still says the same as the values, and writes
  the usual form otherwise. So an unedited chart stays identical, undoing an edit restores the old
  bytes, and no command of the editor has to think about it. Lines that belong to no note stay
  before the note that followed them; the longest run of notes in their old order decides where
  that is, whatever was moved, copied or deleted.
- **Document and game cannot disagree.** `ChartDoc::to_song` parses the bytes that would be saved.
  Tests compare the document with the parser for every note, phrase end and tag of generated
  charts, and on request of a real library.

## Files of the song editor

Charts belong to the player. Other programs and synchronized folders change them too, and many
have no second copy. All functions here block, so they run on a worker.

- **A save replaces the chart in one step.** The new content is written into a temporary file
  beside it, forced to the disk and renamed. A crash or a full disk leaves the old chart. Settings,
  shortcuts and recovery copies are written the same way.
- **A save that is reported is on the disk.** After the rename, the folder is forced to the disk
  too. Otherwise a power cut or a pulled USB disk some seconds later could bring the old chart
  back, when the recovery copy is already deleted. If the disk does not confirm this, the save
  says so (`unconfirmed`), and the saved text has to stay as a recovery copy. **Windows has no such
  call** in the standard library, so there this gap of some seconds remains.
- **Not every disk can confirm.** On macOS the standard library asks the drive to empty its own
  cache, which many network folders refuse. `disk::sync` in `rsing-platform` then asks for less. If
  the file system does not know that either, the save goes on and is `unconfirmed`. Any other error
  ends it, because a second request could be answered as if nothing had been lost.
- **Every temporary file has its own name,** `.dracanto-<time>-<process>-<count>.tmp`. With a
  shared name, two windows of the game that save the same chart at the same time would put each
  other's half-written files in place. The name does not contain the one of the chart, which may be
  as long as the system allows. Any error removes the file. What a crash left behind is removed by
  the next save in the folder when it is a day old.
- **The comparison is by content.** Time and size can stay the same when a file changes. The file
  must have the bytes that were opened or saved last. Otherwise the save is refused, and only a
  second function, meant for the time after a question, overwrites it. The file is compared once
  more directly before the rename, when everything slow is done, and after it. So a change during
  the save is an error for both functions. A save that would change nothing writes nothing.
- **One copy of the original.** The first save keeps the content that it replaces as
  `<name>.txt.bak`. The copy is never overwritten, so it stays the version from before the editor.
  It also stays if the save fails after this, because the reason can be another window that saved
  the same chart and relies on the copy. A name without room for `.bak` is an error, because
  there would be no way back. The scan reads only `.txt` files and sees neither the copy nor the
  temporary file.
- **Links are followed.** Everything happens beside the real file, and the link stays a link.
- **Protection counts.** A rename would replace a write-protected file, so the save asks first
  whether it may write into the old one. A write-protected file or folder, a missing folder, a full
  disk and a name that is too long are errors of their own, because the player can do something
  about them.
- **The new file is like the old one.** On macOS and Windows it starts as a copy, which keeps the
  attributes, and elsewhere it gets the permissions. The owner can change if the file belonged to
  somebody else. All this is a wish: on a Windows disk or network folder that Linux has mounted for
  another user, everybody may write and nobody may change a mode. Such a file is not
  write-protected.
- **Unsaved work** goes into the folder `recovery` beside the settings, because the folder of a
  song may be read-only. The file of a chart is named by the SHA-256 of its real path. Its first
  line is JSON with the path, the time and the hash of the chart that was opened; the rest is the
  edited chart, byte for byte, so the text can be rescued without the game. If the chart has
  changed since, the copy is offered with a mark. If the chart already has the same content, there
  is nothing to offer.

## Scoring and difficulty

- **Rules.** 9,000 points are shared among all notes by length, golden notes count twice. Another
  1,000 points are divided equally among all lines with scored notes. A line pays nothing up to
  40% of its beats, everything from 90%, and `((share - 0.4) * 2)²` between. These rules are the
  ones of Vocaluxe, see [Credits](#credits).
- **Pitch.** The sung pitch is rounded to a semitone and moved to the nearest octave of the note.
  It may be 2 semitones off on Easy, 1 on Medium, 0 on Hard. The free octave lets every voice
  sing every song.
- **Rap** is hit by any voiced sound, because charts leave its pitch at an arbitrary value.
  Freestyle notes earn nothing and cost nothing.
- **Each beat is decided once,** by the first pitch at or after its middle. The time is
  the song clock minus the delay of the singer's microphone. A beat stays open for one beat or two microphone
  blocks (93 ms), whichever is longer; otherwise fast charts could not reach full points even
  with perfect singing. Longer gaps earn nothing, so lost input is never filled in.
- **Tolerance in time.** Easy forgives 100 ms, Medium 50 ms, Hard nothing (`time_tolerance_ms`): within
  this time before and after the change of a note, the tone of the other note counts, and so does every
  tone on the way between the two. Without it, a singer who is right but 100 ms late lost about a third
  of the points on Easy, although the level promises to be kind.
- **Consonants.** A sound without a pitch does not miss a beat if the right tone is heard within 100 ms
  before or after it, on every level (`GAP_TOLERANCE_MS`). Nobody sings s, t or k at a pitch, and they
  cost even good singers about a tenth of their points. So such a beat is decided a little later. At the
  end of a song `settle` ends the waiting.
- **The picture shows what counts.** `ScoringEngine::judged` turns a pitch into the one that the points
  see. The bars on the screen take it; the delay hint and the statistics take the pitches as sung.
- **Pitches with their own time.** An input behind a network, such as a phone, stamps every pitch, and
  the stamp counts instead of the arrival (`GameplayEngine::process_stamped`). `SongTimeline` turns the
  time of the computer into song time. It is no second clock: it only relates the two, from about a
  second of looks at the song clock, and nothing from a pause or from before a jump gets a song time.
  For such a player the beats stay open 150 ms longer (`LATE_PITCH_MS`), and all that waits for the
  slowest microphone waits for that, too. What comes later is lost, and it is not drawn either, since a
  hit without points would be a lie. Phones use this, see [Phones as microphones](PHONES.md).
- **Without the line bonus** the notes alone make the 10,000 points, so the scale stays the same.
  **Sing together** gives everybody the average of the group. Both change what a score means. So such
  a round is stored like one with a changed difficulty (`ranked()` is false), and that keeps it out
  of all records in every version of the game.
- **Every singer is scored on their own voice.** The song is split into its voices once per round
  (`SongVoice`), and each singer has a scoring engine that knows only one of them. A part of a duet
  is therefore worth 10,000 points like any solo song, however short it is. Unless somebody chooses
  otherwise, the singers take part 1 and 2 in turn. The parts stay for a repeated song and are
  forgotten with the next selection.
- **What concerns everybody takes the whole song:** start, end, the last note, the start signal and
  the fingerprint. The parts of a duet do not end together, and a round has one clock.
- **Overlapping analysis windows** were tried and rejected: twice the work, no better scores.
- **No block is lost.** A device may deliver several blocks at once, and a picture may take longer than a
  block. Each block waits in a queue of 32 with its age, and gets the time at which it ended
  (`MicCapture::read_blocks`, `GameplayEngine::process_sound`). Each input callback takes one
  timestamp for the whole packet. Each read also takes one timestamp for all singers. The sample
  count determines the spacing between blocks even if the system interrupts the callback.
  Keeping only the newest block would cost hundreds of points on a slow computer.
- **Voice detection.** A 2048-sample window at 32 to 48 kHz gives possible tones, from the peaks of
  the autocorrelation and from the strongest partials. Five features and the tones of the window
  before decide between them and "nobody sings". No notes of the song and no later sound are used.
  The detector has a memory, so each microphone needs its own. Other window sizes and rates use
  time-domain YIN. [Measurements](HYBRID-PITCH-DETECTION.md) with real singing in simulated rooms
  led to these rules; the CAMDF of UltraStar Deluxe was tried and added nothing.
- **Loudspeaker sound.** During gameplay a bounded tap after mixing supplies stereo PCM at
  16 kHz. Each microphone looks for it at delays up to 500 ms, with spectra that add up over
  seconds. A Kalman filter in the frequency domain then learns 256 ms of the room for both
  channels, also while somebody sings. A few single reflections are not enough: they hold less
  than a quarter of the sound in a living room. Only a prediction that reduces energy is subtracted.
  The gate and detector see the result, and the detector lowers the frequencies where something
  may be left. Local recordings keep the original microphone signal.
- **Automatic delay.** Two consistent matches start a gradual adjustment per input. The saved
  value remains the fallback. A pause, jump or new input clears filter and delay. A loud voice
  that hides the music does not: the way of the sound stays the same. A loop that fits at several
  places gives no delay, and neither does a single long tone. After a change, the post-song delay
  suggestion is skipped.
- **A level for every singer.** A level is stored only if it differs from the common one. A
  change during a song applies to all singers and to the beats that follow, and marks the round
  as Mixed. Mixed rounds are no opponent for rounds at one level.
- **Memory** depends on the number of notes and lines, not on the length of the song. Live and
  final scores read the same sums.
- **Rounding.** The parts shown in the results are rounded together, so they always add up.
- **Delay hint.** After a song the program compares the singing with the notes at other delays, up
  to 300 ms in both directions. In a duet, everybody is compared with the notes of their own voice.
  The program speaks up only with about 9 seconds of voice, 60% matches and a clear gain, and never
  changes the setting itself: it cannot tell a late microphone from a singer who drags. Each
  microphone is examined on its own. Singers who share one have to agree, or nothing is suggested.

`SCORING_VERSION` is stored with each round, and only rounds with the same version compete. New
rounds have version 1. Version 2 belongs to rounds whose lyrics were scored too; they stay
readable, but nothing writes them. The tolerance in time and for consonants kept version 1 on purpose:
a new version would empty all best lists, and the scale is still 10,000 points. The same singing earns a
little more since then, above all on Easy. The pitch detection and the echo filter of 1.4 and later kept it for
the same reason: they hear better, but the rules stayed. Rules that change what is measured need version 3.

## Audio

- **Decoding is pure Rust** (Symphonia: MP3, Ogg Vorbis, WAV, FLAC, AAC and MP4). Sound works
  without FFmpeg, and there is one native dependency less where it matters most.
- **A song is decoded completely** on a worker while the count-in runs. Seeking, skipping and
  returning after a pause are then exact and immediate.
- **Damaged packets become silence of the same length.** The clock counts samples; leaving a
  packet out would move the rest of the song.
- **Song time is the time stamp in the file,** as in UltraStar Deluxe, whose charts are played
  here. `#GAP` and the notes count from there, and every path that plays a song (song, preview,
  medley, also with an MP4 as `#AUDIO`) uses the same decoder.

  | File | The music starts at |
  |---|---|
  | WAV, FLAC, Ogg Vorbis | 0 |
  | MP3, with or without a LAME header | the delay of encoder and decoder, with LAME 1105 samples (25 ms) |
  | M4A and MP4 with an edit list | 0, or later if the list says so |
  | M4A without an edit list | the delay of the encoder (23 to 48 ms) |

  The delay of an MP3 stays even though its header states it. UltraStar Deluxe skips those
  samples but counts them, so a chart that fits there would be 25 ms late here without them, and
  the same MP3 would play differently after a tag editor removed the header. `enable_gapless` of
  Symphonia is off for a second reason: for files without a header it cuts the end at a length
  that it only estimated. Symphonia ignores the edit list of MP4 files; `edit_list.rs` reads it.
- **One thread owns every output stream.** `cpal::Stream` cannot change threads, and opening or
  closing one takes 10 ms to a second, which would stop the picture.
- **Volume changes are ramps** per sample, and a stream closes only after its fade. Both avoid
  clicks.
- **A lost device:** the song goes on at the new default device, up to three times. A device that
  keeps failing ends the song.
- **Loudness.** Songs, previews and videos are brought to −16 LUFS (BS.1770) with −12 to +6 dB and
  a peak of at most −1 dBFS. The gain is constant within a song and measured on the worker that
  decodes it. A setting switches this off for the songs that are decoded afterwards.
- **Backing tracks.** The stage prefers supplied instrumental and vocal files. The optional
  `rsing-stems` worker separates vocals with a verified local model and subtracts them from the mix.
  It computes on a graphics card through Vulkan or Metal, otherwise on the processor. Direct3D 12
  is left out because Microsoft's compiler needs many minutes for the largest programs, and OpenGL
  because the library builds its programs on several threads and an OpenGL context belongs to one.
  If the card fails before the first block, the processor takes over.
  A replaceable queue holds one song. An idle engine expires after 90 seconds. The disk cache is
  keyed by model, format and decoded recording. Only completed files are published. Playback
  reads immutable one-second blocks at the master sample position and ramps over 60 ms.
  Missing blocks fall back to the original. Without a backing source, the vocal slider and K
  control the stereo center filter above 120 Hz. The stage shows the applied level for five
  seconds after activation or a change. The pause menu shows the selected level throughout.
  The manual benchmark bypasses the cache and compares the same local excerpt.
- **Clicks on notes and beats** are placed in song time and mixed into the output only. The
  visualizer does not see them, and the clock does not move. Both extras (`extras.rs`) run in the
  output callback on data that was prepared before, without a lock or an allocation.
- **Effects** for menus, count-in and results are synthesized in code, so they need no
  license. They are silent while a song exists, because the microphones would hear them. Only the
  bell of [Pitch Perfect](#game-modes) rings in it. The output rests after 30 seconds, since an open
  one keeps some computers awake.
- **Two sounds are recordings:** the applause and the piano of the [song editor](#song-editor).
- **The applause of a [medley](#medley)** is the file of the mod named in
  the [credits](#credits). Its origin and license are not known, see
  [THIRD-PARTY-NOTICES.md](../THIRD-PARTY-NOTICES.md). It is measured like a song and brought to the
  same −16 LUFS, with a peak of at most −9 dBFS. A gain from the peak alone would say nothing about
  how loud clapping is beside a song. At 100% it is therefore as loud as a song; the default of 40% is
  8 dB below. Its volume does not depend on the one of the effects, because it belongs to the song and
  not to the menus. The worker that prepares the excerpts decodes it once per run. It is also the only
  effect that starts in the middle of a song, behind the last note.
- **The song editor has a source of its own** (`Audition`). It plays a take: a stretch of song
  time with any mix of the song, clicks and tones. One callback mixes all three and counts the
  frames it gives to the device. That counter places every click and tone, ends the take on its
  last frame and moves the clock, also when only tones play, before the song begins and after it
  ends. Two streams or a timer would put clicks up to a block or a frame beside the note.
  - **Its ramps are 3 and 5 ms long, whatever the block.** `AudioPlayer` ramps over a whole block,
    which can swallow a short note.
  - **The output stays open between takes,** so a key press is heard with the next block. A new
    take begins while the old one fades out. The output rests like the one of the effects.
  - **Clicks and tones can be exchanged while the take goes on.** The song does not jump, and the
    clock and the end stay. A tone that sounds keeps its phase if it is still there. Otherwise it
    fades out under the one that takes its place. A click that has begun rings out.
  - **The output is opened with the format of the song before the song is decoded.** The header of
    the file tells it within a millisecond. Some devices need two seconds to open, and opening them
    a second time for the decoded song would double that.
  - **The picture waits for the queue of the device.** An open output is full of silence or of the
    old take: ALSA holds 75 ms, as much as a short note. ALSA and WASAPI ask for their whole buffer
    at first and later for what they have played, so the size of a request tells what is left.
    `display_ms()` stands at the beginning of a take until it is heard, and a take is finished only
    when its end was heard. An estimate from the time alone fades within seconds, because it has to
    follow a device whose clock runs fast.
  - **The notes are a piano or an even tone.** `piano.flac` has every third key; the callback plays
    the keys between them faster or slower. It is decoded on a thread when the editor opens, and until
    then the even tone is heard. A key that is let go rings for 110 ms under the next one.
  - **Clicks and tones have fixed levels.** Song, click and tone may take a half, a quarter and a
    quarter of full scale. The mix therefore cannot clip, no limiter changes the loudness of one
    sound because of another, and the song volume moves the song only. The song is 6 dB quieter
    than in the game.
  - **Tones are one voice.** A tone ends the one before it, and notes that follow each other at
    once cross over without a gap.
  - **The callback neither allocates nor frees.** Lists are sorted before they are handed over,
    and played takes are freed by the caller.
  - **Without an output device** the clock stands at the beginning of the take, and nothing plays
    or finishes. The next take looks for a device again, at most every 5 seconds. After a lost
    device a take goes on at the new one, up to three times.
- **Jetson modules** often have a default output that leads to pins instead of the television. The
  game then chooses the HDMI output for its own process only. It uses the sound server and not
  the device itself, because a crossfade needs two streams at once.
  An output that the user chose stays, but on the Orin NX the game has to name it to ALSA, which
  otherwise goes past the sound server. The start waits for the answers of the server for 5 seconds
  at most, because there is no window yet.

## Microphones

- **One worker owns all input streams,** and the search for devices has a thread of its own. Both
  can block for seconds or forever, for example while the system asks for permission.
- **States:** a microphone works, is muted or has failed; a phone can also be off or away. Exact zeros for 2 seconds mean
  muted, no data for 2 seconds means failed. The difference matters, because a singer can fix a
  mute switch at once if the screen names it.
- **A failed microphone** marks its singer for this round. The result appears, but does not count
  in highscores and personal statistics, even if the device comes back. The other singers are not
  affected, and a Challenge keeps the duel.
- **Missing devices** are tried again every 3 seconds. A silent one is reopened at most 6 times
  with growing pauses, because cpal does not release a closed input on macOS.
- **Assignment.** Up to 6 singers (`MAX_PLAYERS`), up to 8 channels per device. A saved choice is used while its
  device is present and kept while it is missing. Otherwise every device gives its first channel
  before any device gives its second one, starting with the default device.
  The microphone page asks before transferring a channel. An empty device name in
  `channel_map` keeps the previous seat unassigned across restarts. A missing entry
  allows automatic selection. A manually reserved channel cannot be a shared fallback.
  If older settings resolve two seats to the same channel, the first seat receives sound.
  The other stays silent until the conflict is resolved. The microphone page still asks
  before taking the channel from any of its saved owners. Outside Open Mic, only an
  actual phone can override the local microphone when the person in a seat changes.
- **Names, not numbers.** Devices are remembered by name, since their order changes. Two devices
  with one name are numbered. Swapping two identical ones cannot be detected.
- **The gate applies to all singers.** People in one room share the loudspeakers that it keeps out.
- **Every microphone has its own delay** (`Settings::mic_delays`, by device name and channel). A radio
  microphone and the one in the laptop differ by 100 ms and more, and one common value would be
  wrong for one of them. It belongs to the microphone and not to the player, so it stays right when
  people change places. The capture tells which microphone everybody really has
  (`MicCapture::inputs`), also without a saved choice, and a song follows it in every frame. A
  microphone without a value begins with `mic_delay_ms`, the common value of versions up to 1.2, so
  nobody loses an old setting. No page offers that value any more. What concerns everybody waits for
  the slowest microphone: the end of the song, skipping and the place after a pause.
- **Measuring the delay.** The microphone page plays twelve tones the way of a song and compares them
  with the pitches that arrive (`delay_tones` in `rsing-scoring`, `delay_test.rs` in `rsing-bin`).
  The page looks at the microphones once per frame and stamps with the song clock, exactly as a song
  does, so the result is the setting without any correction. Overlapping windows within a block find
  the beginning of a tone to about 12 ms, and the median of the tones removes the rest. Tones below
  the noise gate count, because the gate exists to keep the loudspeakers out. Only the microphone
  of the selected player is measured and changed: the others may lie far from the loudspeakers.
  Fewer than 9 tones or uneven ones change nothing.
- **The gain** is applied before the gate, the pitch detection and the recording, so all three hear the
  same voice. Loud samples are bent instead of cut off: clipping would add tones that nobody sang.
- **Hidden microphones** (`Settings::hidden_mics`, by name) are left out where the devices are listed
  (`DeviceCache`), so no list, no phone and no automatic choice can offer them. Only the microphone page
  gets them, in a list of their own. A saved choice stays and counts again when the device is shown.
- **The sung notes end where the microphone has told something** (`Voice::heard_ms`), a little behind the
  song. The bar of a held note once went on to the playhead in advance. It had to be taken back whenever
  the voice stopped or moved during the delay of the microphone, and that looked like a mistake of the
  game. The end moves evenly, one block behind the newest sample, and never goes back. The marker of the
  voice stands there as well.
- **The picture offset** (−300 to +300 ms) is separate from the microphone delay. It moves notes,
  lyrics, lights and video, because a television delays all of them. Scoring keeps the clock. The voice
  display has to know the offset, or its bar would jump or come too late.
- **Linux** offers many entries for the same device and some that are no microphones. The list is
  reduced to one entry per real capture device; `RSING_MIC_FILTER=0` shows everything.

### Phones

A phone finds its pitches itself and sends them with a time stamp. For the capture it is a device
without sound, and the scoring sorts its pitches into the song by their time. Everything about the
connection is in [PHONES.md](PHONES.md).

- **The server runs only after somebody asked for it,** with `F10` or in Open Mic, and from then on at every
  start until no phone is registered any more. Otherwise a phone in the list could not come back. It is the only
  part of the game that listens on the network, and only in the local one.
- **A phone never gets into `channel_map`.** What concerns somebody with a phone holds for this evening;
  only choices of microphones at the computer are saved.
- **A lost phone pauses the song.** It once changed silently to another microphone, and somebody sang on
  without points. Now it stays the input of its singer, as `Off` or `Away`, and only people choose another one.
- **What is given at the computer changes nothing at the phones.** The room keeps such choices apart
  (`given`), until the person or the organizer decides anew at a phone. Otherwise a step through the list
  would take the phone from its owner, and a phone that somebody else sings into would leave the list. For
  the same reason the microphone page saves only the place that was changed and follows the rest.
- **The delay is measured only on the microphone page,** never during a contest or Open Mic. Nobody could
  be quiet for it.

### Recording the voices

Off by default. While it runs, the stage shows it.

- **A worker writes one WAV file per singer,** without the song. Up to 512 blocks may wait for a slow
  disk; what does not fit becomes silence, and nobody on the stage notices.
- **A file begins with the song,** and every block knows its place in it. If file and song are more than
  250 ms apart, after a pause or a skip, silence fills the gap, or what is sung a second time is
  dropped. So all files of a round fit together. Smaller differences are only the size of the blocks.
- **Only a finished song keeps its files.** Dropping a `Recording` deletes them, so leaving and starting
  again need no code of their own. Finished files are never deleted.
- **Medleys are not recorded.** Their excerpts have no common beginning.
- **Listening** mixes voices and song on another worker and plays them with a clock of their own.

## Video

FFmpeg decodes, not GStreamer: it hands out the native frames that a zero-copy path needs, and it
is small enough to ship. The exception is the video chip of NVIDIA Jetson modules, which FFmpeg
cannot reach. There FFmpeg reads the file, GStreamer of the system takes the packets to the chip,
and the picture comes back in the same `AVFrame`. So jumps, times and colors need no second way.
There are three ways from the file to the screen.

| Way | Decoding | Transport |
|---|---|---|
| Software | CPU | Planes are uploaded, the shader converts |
| Hardware with copy | Video chip | Frame is copied to memory as NV12, then like software |
| Zero-copy, macOS only | VideoToolbox | `CVPixelBuffer` becomes a Metal texture without a copy |

- **Order of attempts.** `rsing-platform` lists the hardware decoders of each system, and
  `RSING_VIDEO_HWACCEL` overrides the list (`none` forces software). A chosen decoder must
  deliver 30 frames within 5 seconds on a separate thread, since a driver can hang. The frames
  must come from the device: FFmpeg changes to software without an error.
- **Failures.** A failing device type is switched off for the session, so it costs one attempt
  and not one per song. A damaged or unsuitable file falls back alone. Three suspect files in a
  row switch the device type off as well.
- **VideoToolbox decodes H.264 only.** Opening an HEVC session can block forever. Software decodes
  HEVC fast enough.
- **Other devices get H.264, HEVC, VP8, VP9 and AV1.** Older codecs do not define their pictures to
  the bit, and the processor is faster with such small videos. Videos with a side under 128 pixels
  do not go to a device either. CUDA and Vulkan devices stay open between videos, because creating one
  takes up to a second. Videos that start together, as in the collage, wait for the first and share
  its device: some drivers hang when several are created at once.
- **The chip of a Jetson can hand over to software.** It only starts at an IDR picture. If a jump
  leads to another key picture, the decoder goes on in software from there, before anything was
  shown.
- **Zero-copy** accepts 8-bit 4:2:0 surfaces in the exact size of the frame. Everything else is
  copied. A surface stays referenced until the GPU has finished with it, so the decoder cannot
  overwrite a frame that is being drawn. Surfaces count towards the memory limit of the window.
- **The frame window** holds 5 seconds ahead and 2 seconds behind, up to 1 GiB. Previews, Medley
  and the videos of the menu get much less. A full window pauses the decoder and never drops a
  frame that is due.
- **The decoder never holds the shared lock** while it decodes or sleeps, so drawing never waits.
- **Colors.** Matrix and range come from the file. Without a statement, HD sizes use BT.709 and
  smaller ones BT.601. The pixel aspect ratio is applied when the picture is cropped.
- **`#VIDEOGAP`** counts from the first picture of the video. The editor can change this offset
  during playback. The decoder
  keeps its distance from the new place, and `reach` tells whether the picture is in the window,
  comes soon, is a long way ahead of the decoder, or needs the video to be opened again.
- **A video is never a condition.** A worker opens it during the count-in and again during a pause
  for the rewind. On resume, `VideoPlayer::follow_clock` switches the prepared decoder to the song
  clock without discarding buffered frames. A slow decoder catches up while the sound plays.

Only `rsing-video` and `rsing-bin` need FFmpeg, and they do not build without it.

### Camera

The camera takes the place of the song video. The rest of the game knows a `Camera<T>` and its state;
`camera_source` in `rsing-platform` holds the three systems.

| System | Interface | Pictures |
|---|---|---|
| macOS | AVFoundation, through `nokhwa-bindings-macos` | YUYV; the system unpacks all others |
| Windows | Media Foundation, through `windows` | YUYV, NV12 or JPEG |
| Linux | Video4Linux, through `v4l` | YUYV, NV12 or JPEG |

- **Every open camera has a thread of its own,** `rsing-camera`, which opens the device, converts the
  pictures and keeps only the newest one. Opening takes seconds, and a driver can hang. Dropping the
  camera sets a flag and waits for nothing. The search for cameras is another thread.
- **Reading waits 200 ms at most,** so that the thread sees when nobody needs it. A camera without a
  picture for 3 seconds counts as lost, even if its thread hangs.
- **One thread per device.** Who switches a camera off and on again waits on the new thread until the
  old one has released it, at most 3 seconds. A hanging driver costs its own camera and no other.
- **A chosen camera is never replaced by another one.** Who points one at the stage does not want to
  be filmed by the one at the desk. Without a choice, the first one that opens is used.
- **It is opened after the song has begun** and released with it, so it cannot delay a start. Without
  the key `W` or its setting no camera is opened at all.
- **The shader converts its colors** as those of a video. Only JPEG is unpacked on the CPU, by FFmpeg
  on the thread of the camera. The mirror is a property of the frame.
- **Media Foundation is looked up at run time.** Windows N has none of its libraries, and a call to
  the functions `MF...` of the crate `windows` would put them into the import table: the game would
  not start there.
- **The backends of `nokhwa` for Windows and Linux are not used.** They wait forever for a silent camera
  and refuse fractional frame rates. On macOS only the capture session is its work; the game finds the
  cameras and sets the format itself.
- **No test films anybody.** In the tests of `rsing-bin` and with `RSING_CAMERA=test` a moving test
  picture takes the place of all devices.

## Renderer

- **An own 2D renderer on wgpu,** no GUI toolkit. The game needs a video layer, partly filled
  lyrics, notes and text in one order, and few ordinary controls. Every element is one instance
  of 80 bytes in one ordered list; the order of the list is the order on the screen.
- **Glows** are one distance field with a soft edge. Stacked transparent shapes show rings. A
  little dithering hides the steps of 8-bit color.
- **Clipping** is part of each instance, so moving content never leaves the note sheet.
- **A target without sRGB conversion** is preferred, since theme colors are written as sRGB. Sizes
  come from the acquired image and not from the window; both differ while a window is resized.
- **Layout.** Screens are designed for 1280x720 and scaled by the smaller side. The window cannot
  become smaller than half of that, because texts would cover each other.
- **The window gets whole frames only.** A frame takes several submissions, first the background
  alone. It is drawn on a texture of its own and handed to the window in one step (`whole_frame.rs` in
  `rsing-bin`). Drawn straight on the image of the window, unfinished frames can be seen as a short veil
  in the color of the theme where a system shows that image too early. The finished frame is copied:
  wgpu clears an image before anything is drawn on it, but not before a copy of the whole image. OpenGL
  takes no copies there, so the frame is drawn after that clearing, in the same submission.
- **The window waits for the screen with `Fifo`.** `AutoVsync` of wgpu becomes `FifoRelaxed` where the
  driver offers it, as on AMD with Vulkan, and a late frame then cuts the picture.
- **At most 60 frames per second,** without catching up after a delay. Faster drawing would
  only cost power, most of all on computers that draw without a graphics card.
- **Text** is shaped by cosmic-text and kept in a glyph atlas. Headings use Fraunces, everything
  else Dracanto Sans, a renamed subset of Source Sans 3. Letters that these fonts lack come from the embedded Noto fonts, because a
  system font would look different on every computer. Only scripts without an embedded font, such
  as Arabic or Thai in a song title, fall back to the fonts of the system.
- **Themes.** Starlight is the default; Aurora, Afterglow, Midnight, Warm Sand, Sage and Retro Blue are
  built in, and YAML files add others. Draw calls name a token, and the active palette resolves it once
  per frame. A missing token takes its value from a built-in palette, so a theme may be
  incomplete. Retro Blue also has another background (`Scenery::StarBand`); own themes always have the
  usual one.
- **Singers have fixed colors:** blue, red, amber, mint, magenta and green. Two-channel microphone sets
  are often marked in blue and red. Only the shade follows the background, for a contrast of at least
  3:1. Circle, diamond, triangle, square, a triangle upside down and a cross mark the singers without
  color, and a test keeps the six colors apart with a red-green deficiency too. `rsing-ui` does not
  compile if the number of colors is not `MAX_PLAYERS`.
- **Slanted letters** are leaned by the renderer, because the embedded fonts have no italics.
- **Motion** has three levels. Reduced shows the same states without movement. Keys and hits act at
  once, whatever an animation is doing.
- **Mouse targets are the drawn shapes.** Screens return the rectangles they have drawn, so a
  target cannot miss its control. A click counts when pressed and released on the same control.
  Whoever wants double clicks or dragging has `Clicks` and `Drag` in `pointer.rs`. A drag begins
  after 4 pixels, times the scale factor of the display, so a hand may shake during a click.
- **A picture of the screen** (`F12`) is not a copy of the window, which cannot be read everywhere. One
  frame is drawn on a texture of its own instead, and a thread reads it back and writes the PNG file.
  There is one at a time.
- **The 3D mascot** has a small renderer of its own, described in [CANTI.md](CANTI.md).

## Singing screen

- **One layout, one model, one show.** `stage_layout.rs` owns all geometry including mouse
  targets. `song_model.rs` answers questions about the chart as pure functions of the song time,
  so a pause, skip or restart cannot leave a wrong picture. `show.rs` smooths what is drawn and
  never influences points.
- **The view follows the melody.** The sheet shows the pitches of the current and the next line, at
  least 14 semitones, and moves only between lines. One range for the whole song makes notes flat.
- **Notes are gauges.** The sung part fills the note in the color of the singer, and all singers of a
  shared sheet share its height. Separate pitch traces would have to be compared by eye.
- **One sheet per singer** is a setting. `StageLayout::with_own_sheets` divides the storey of a voice
  into fields, and `field` gives the place of a singer; for a shared sheet it is the storey itself, so
  drawing needs no case of its own. Lyrics and time bar still belong to the voice.
- **The screen "Retro" is a stage of its own** (`singing/retro.rs`), after the CMD version and drawn
  anew. A line stands still over the whole width, every singer has own lines, and the picture
  stays free behind them. `retro_places` tells the count-in and the contest news where
  everybody stands. The time bar has another place, but `draw_lane` fills it on both screens, so both
  tell the same.
- **Stars say what was hit** (`star_effects.rs`): a single one on the corner of a note that was hit to
  95%, with a small explosion if the note is golden, and a large explosion when that is true of all scored
  notes of a line. Where a golden note is sung, arcs jump and sparks fly as on a spark plug. The arcs take
  turns, so that their light together stays the same. The stars that lie on a golden note turn, but keep
  their light until the voice comes to them; then they fly off. All are pure functions of age and seed,
  so a frame needs no state from the one before. A note that was hit does not light up; that looked like
  a flash.
- **Feedback comes from decided notes only,** so nothing shown is ever taken back. Every singer has
  one reserved place for messages. A more important message replaces another, the rest is dropped:
  a queue would praise a line that is long over.
- **Weak lines get no comment** below 30%. Nobody should be discouraged in front of others.
- **Vibrato and long notes** get praise but no points; points would make scores incomparable.
- **No light swings by itself,** neither with the beat nor with a timer, on any page. Players felt it as
  flashes, and it is a risk for people with photosensitive epilepsy. Light changes only when something
  happens: a note, a line, a chorus, a key. Things may move. The one exception is the disc of the picture
  offset, which has to flash with the click.
- **Long rests** of 8 seconds or more belong to the stage. Sheet and lyrics come back 4 seconds
  before the entry.
- **Lyrics have a smallest size.** Long lines break into two rows instead of shrinking. The next
  line appears halfway through a rest and at most 3 seconds early.
- **Three views:** everything, notes and lyrics, or lyrics only. Points always count. A contest has
  no view without notes; only its [mode](#game-modes) may hide them.
- **Hiding parts** with `N` and `L` is not stored, unlike the view: it is a dare for one song. A contest
  ignores both keys.
- **What the settings add or take away** is in `StageOptions` (`stage_extras.rs`) and `LyricLook`
  (`lyric_look.rs`). It is decoration and never changes points.
- **Count-in.** It is drawn over the real stage at a negative display time; the song clock does not
  start early. It waits for the chart and the sound, never for microphones or pictures. It shows
  what stands there when the song starts, so before a long intro there are no notes and no words.
- **Parts are chosen in the count-in,** where the stage already shows the result. A page before it
  would delay every start for a choice that is mostly right. So a change starts the count again,
  and `Space` stops it for groups that have to talk. A solo song has none of these keys. Every
  singer sees the record of the own part and level; only one that everybody can beat stands beside
  the title, with the name of its holder.
- **Pause** freezes the clock and score immediately. A separate 160 ms fade-out feeds only the
  speakers. The last picture stays on screen while the decoder prepares the rewind. On resume,
  the sound fades in over 300 ms. Video and countdown follow the output clock for up to three
  seconds before the cut. `Playback::stage_ms` holds lyrics, notes and progress at the cut until
  that clock catches up. The display offset applies after this limit. Only the original output
  position determines where scoring resumes, regardless of the delay of any microphone.
  Delayed input from before the cut keeps its original calibration. At the entry the scorer
  accounts for those pitches and closes only beats whose midpoint precedes the cut. Earlier
  scores stay final. The microphone and echo processing run through the count without a reset
  at the entry.
  The contest and skip controls wait for the entry. Only the initial karaoke lyrics can hold
  playback still (`Playback::karaoke_wait_ms`).
- **The page keys are the volume wherever music plays** (`App::music`). Every kind of music keeps
  the volume that it has in the settings. Pages and letters have other keys on these screens.
- **Settings in the middle of a song** (`song_settings.rs`). The state is the settings page while the
  paused song stays in `Screen::Gameplay`. On the way back only what is different reaches the song, so
  a level that was changed with `D` survives. What the points or the loaded files depend on counts from
  the next song on, and the library is not exchanged, because the song is known by its place in it. The
  microphone page opens the devices itself, so the song lets go of them meanwhile.
- **Skipping** needs 7 free seconds and leaves 4 as a run-up. It moves the audio player, so the
  clock stays the only source of time. In a duet all voices must rest that somebody sings. A
  part without a singer is a break: whoever sings alone skips the solos of the partner and has the
  results after their own last note.
- **Songs that leave parts out by themselves** (`rsing_ui::trim`). `Range::of` is the only place that
  decides what is played, for the count-in, the start and the end, so the time bar never promises
  another length. A shorter intro moves the start, because then nothing has to jump. A long break is
  left with the same jump as `S`, but only while the song passes that place: after a pause close to it,
  the run-up would otherwise be cut again. The volume follows the position of the song and not the time,
  so pausing in a fade needs no extra state. Medley excerpts have their own range and are left alone.
- **Two voices are two storeys.** `StageLayout` has one storey per voice that is sung: a sheet with
  its lyrics below it. With one voice it is the stage of a solo song, down to the pixel. Cards,
  messages and the upper edge of the first sheet have the same place in both cases, so only what
  belongs to a voice had to learn about storeys. A `Sheet` holds a voice, its storey and its
  singers. In the view without notes, `StageLayout::run_up` keeps a gap between the words of both
  voices for the number after a pause, because it counts for both.
- **A player has two numbers.** The number in the round decides color, shape, card and points. The
  place among the singers of the same voice decides where bars, markers and meters stand on their
  sheet. Mixing them up would show a voice in the wrong storey or color.
- **Nothing moves while somebody sings.** Long rests are those that all sung voices have in common
  (`common_rest`). A voice that rests alone keeps its place: its content dims, and the seconds
  until its entry stand in the free sheet. Its finished line fades away and the next one waits in
  the lower row, because a bright line beside a singing partner looks like something to sing. The
  panel behind it gets denser at the same time: in light themes the weaker words would be lost.
- **What the partner sings** is a small line in the long rests of a stage with one voice. It has no
  fill and no notes, so nobody takes it for their own.
- **Each voice has its own `LyricsCache`.** The cache tells songs apart by their number of lines
  only, and the two voices often have the same.
- **`#START` and `#END`** are honored unless they cut off a note or the count-in.
- **Leaving after the last note** keeps the result, since everything has been sung.

### Karaoke

A mode without players, points and microphones (`karaoke.rs` in `rsing-bin` and `rsing-ui`, drawn by
`singing/karaoke.rs`).

- **It is a session with 0 players** (`Session::karaoke`). It uses the same song start, clock, pause, jumps and
  videos as every other song. The engine gets both parts and no sound, so it only says what is sung when. Skipping
  and the end of the song need nothing of their own.
- **Nothing is opened or written.** The microphone capture has no players and is never started, no delay is added,
  and there is no record, statistics entry or recording of the voices.
- **A `Queue` holds the songs as the list showed them,** as places in the library. So `library_may_change` waits
  while there is one. It ends when the song selection is shown again. Only a playlist without a search goes on by itself.
- **Each song has its own title instead of the count-in.** It is the state `Countdown` with
  `karaoke::TITLE_MS`, so chart, sound and video are loaded meanwhile. A restart does not show it again.
- **A song that begins with words waits for them:** up to 3 seconds before its first note the song stands
  still (`GameplaySession::play_with_lead`), and the clock of the picture runs up to it. The song clock stays true.
- **A song that ends without having been heard is no end.** Without an audio device every song would be over at
  once, and a playlist would rush through all its songs. The game goes back to the list and says why.
- **The original vocals have a level of their own** (`karaoke_vocals`). `vocal_level_of` is the only place that
  decides which level counts.

## Results

- **The reveal** takes 4.2 seconds. The first key completes it and the next one acts. Keys are
  ignored for a moment, because somebody may still hold one from singing.
- **The race** of several singers shows the distance to the leader. Totals only grow, so their
  curves would all look like the same diagonal.
- **Stars follow the points,** not the share of notes. The first star needs a single point, the
  others 2,500, 5,000, 7,000 and 9,000.
- **The headline** has levels, because praise for zero points is not believable. It follows the
  best singer.
- **The trophy** marks the best counted score among at least two singers. A failed microphone, a
  solo or a round without points has none.
- **Party results** use the recorded round's winners, stake and rule before opening the standings,
  board or tournament overview. Recording happens once, before the reveal. A medley gets a single
  reveal after its last excerpt. When a rule adjusts the scores, the cards show the change and
  keep the original singing scores for statistics. The race would show the wrong totals, so it
  stays hidden. Only a completed song in a ranked mode with at least one eligible result
  of 100 points or more requests records and the Top 8.
- **Different parts are no contest.** They have different notes and lines, so there is no trophy, no
  crown while singing and no race. Records compare singers of the same part and level. If everybody
  sings the same part of a duet, it is a contest like any other. A Challenge takes solo songs only.
- **The shared average** stands where a contest has the race. `duet_average` leaves out failed
  microphones and needs two results that count and a point. It splits the rounded average like the
  points of a singer, so that it is counted, drawn and gets its stars with the same code. Nothing
  stores it: a common record would depend on who sang together.
- **The record of a part** stands on the card of its singer when there is none for everybody. In a
  contest the name of the part moves beside the singer, because the trophy comes to its place.

- **More pages** lie behind the points: the best results of the song, and after a medley one page per
  excerpt. The best results come from the statistics worker, so their page appears when it has answered.
  A round that counts nowhere has none.

## Song selection

- **Groups before folders:** Favorites, New, Never sung, Most sung, Duets and All songs, then the
  playlists. Empty
  groups are hidden, and so are New, Never sung and Duets if they hold every song. A song that leaves
  its group makes room for the next one, except for a duet that the editor has made a solo song: the
  list opens its folder and stays on it.
- **The sign of a duet** stands in the lower corner of the card, where neither the heart nor the
  title of a card without a picture is. Only the selected card has room for the word.
- **Covers** are decoded by two workers, at 512 pixels, 64 at a time, at most two uploads per
  frame. Neighbors in the direction of travel come first.
- **Previews** run on two workers. A fast change of the selection discards everything that belongs
  to the song before.
- **Esc ends the search first** and leaves the screen with the next press.
- **Tab picks a random song** from a shuffled bag, so songs do not repeat until all had a turn.
- **The key line names the key of the editor,** the one that the player assigned. Medley and
  Challenge have no such hint, because they cannot open the editor.
- **F6 changes the order.** While a statistics error is shown, the key means "continue without
  recording" instead; the button on the screen always changes the order.
- **F4 changes what the last groups are:** folder, genre, decade, language, edition, first letter, artist or
  medley part. The groups before them stay. A group is known by its code, in which case and accents do
  not matter, so `Pop` and `pop` are one group. A song with two genres stands in both.
- **Only the groups around the selected one are measured** in a frame. A library can have thousands: with artists
  it has. So a held `↑` or `↓` goes through them as fast as through songs, and with `Shift` they jump to the next
  letter. On a controller the shoulder buttons do that as long as the groups are artists.
- **Shuffle** (`shuffle.rs`) counts only the time in which something is heard, so a slow disk does not
  skip songs. A song that cannot be heard is left after 8 seconds. Every key and click begins the time
  anew.
- **Playback without singing** (`jukebox.rs`) is the preview of the selected song with other wishes:
  from its beginning, with its video, as loud as a song that is sung. The shuffle goes on when a song
  has ended. It is a mode of the song selection and not a state of the game, so the group stays, and
  leaving it does not interrupt the song.
- **A duet has two records,** with the name of the part below each holder. They take the place in
  which a solo song shows the best result of the first singer: three results do not fit there.

### Playlists, menu and lists

- **A playlist names its songs by the key of the chart,** and by artist and title for the case that the
  chart was edited or comes from a `.upl` file. A new library gives such an entry the new key, unless a
  song folder is missing, the folder of the song has a chart that was left out, or several songs with
  this name can be meant, like a solo song and its duet. A song that is not found stays in the list: its
  disk may be back tomorrow. `playlists.json` is a file of its own beside the settings, so that 1.0 and
  1.1, which drop what they do not know, cannot lose it. An export never replaces a file.
- **`F5` means the playlist at hand:** the one on the screen, otherwise the one that was used last,
  otherwise the only one. Only if there is none does the game ask. The button on the cover names it. The list that was used last is
  forgotten when the game ends. While statistics cannot be saved, the key tries that again first.
- **One widget draws every list in a dialog.** `list_panel.rs` has cursor, window and drawing and knows
  no keyboard. The menu of a song, playlists, choice of files, song folders and skipped songs are built
  on it.
- **They form a stack over the screen** (`panels.rs` in `rsing-bin`), not a state of the game: the song
  selection or the settings below keep theirs.
- **A list asks its worker one question at a time.** Files, folders and disks are only touched there,
  since a sleeping disk takes seconds. An answer for a list that was closed is dropped.
- **The menu shows only what is possible now,** instead of dimmed entries that need an explanation.

## Menus

The main menu has Sing, Party, Statistics and Settings. Sing and Party open a page of cards, one for each
mode (`mode_cards.rs` in `rsing-ui`, `entries.rs` in `rsing-bin`).

- **`Entry` names everything that a menu opens.** The title is a text of the catalog, and a code that never
  changes stands in the settings. No code compares titles, so a text can change without breaking a menu.
- **One function opens them all,** `App::open_entry`. The keyboard, the mouse and the gamepad end there.
- **Every mode begins with `App::leave_modes`,** which ends the medley, Karaoke, Challenge, Teams and Open Mic. A new
  mode adds itself there, and no other has to know it.
- **Only a mode that is built has a card.** The lists `SING` and `PARTY` say which these are. A page with all
  planned cards is drawn by the scenes `sing-menu-complete` and `party-menu-complete`, so the room is known
  before a mode comes.
- **The last card of each page is in the settings.** An unknown code, as from a later version, means the
  first card.
- **`Esc` leads back one level.** A setup goes to the page of its mode, and the page to the main menu.
- **A saved game shows on its card** (`Card::saved`), in the words of the mode. The strip for it lifts the
  texts of all cards of the page, so they stay in one line. `App::refresh_cards` fills it when the page opens.
- **A card with a saved game opens a small page** (`AppState::SavedGame`, `saved_page.rs` in both crates) with
  Continue, a new one and Back. It knows no mode: whoever opens it gives one `Game` for each kind of the mode,
  with name, state, date, people and rows. `saved_page::state_text` has the words for every `SummaryState`, for
  the cards as well. If the game says what would be lost at once, the page asks before a new one, with Back
  first. Otherwise the saved game stays until a new one has started, and the page says so.
- **Continue waits for the songs.** While the first library is read, the page remembers the choice
  (`follow_saved_page`), because nothing can find its songs yet.

## Challenge

Planned rounds for 2 to 24 people and 1 to 99 rounds. The rules follow the Challenge mode of
a mod for UltraStar Deluxe, see [Credits](#credits).

- **Rules.** The first singer of a duel chooses where the song comes from and draws one. Five jokers
  allow another draw; a setting changes their number. Every pair of a round is compared: a win gives 2 points,
  a draw 1, and less than 50 points apart are a draw. Equal points are ordered by the difference of the
  scores, and equal places are shared.
- **The old schedule** is a round robin with a return leg that swaps the roles. It stays for two singers and up to
  9 people, unless a setting draws the pairs or somebody would sing twice more than somebody else.
- **All other rounds are planned by chance with rules** (`contest/plan.rs`). First sings whoever has most songs to
  come, then whoever has met those of the round least, then whoever would not sing for the third time in a row. The
  fairest of 200 such plans counts. The number of songs always goes before the other rules, so it differs by one at most.
- **The setup counts sides.** In the League each of 2 to 8 teams is one side. A round has 2 to 6 singers.
  With 5, 7 or 9 single players the fixed plan uses special pairings to avoid back-to-back songs. A shortened
  schedule reassigns first places so that the choice of songs is shared.
- **The choice has two steps:** a kind, such as genre or year, and one of its shelves. `contest::choices`
  puts the shelves together once, when the Challenge starts, with the same grouping as the song selection.
  A kind that leaves no choice is not there. The choice may change as long as a draw is possible. It costs
  nothing by itself, since only the draw spends a joker.
- **Jokers belong to the first side** in each regular round. The plan distributes these turns
  among the available singers or teams. Medleys in both kinds of Challenge have no joker
  and do not consume a turn in the rotation. An unplayable song is replaced free of charge.
- **No duets.** Their parts have different notes, so points would not decide a duel. One rule
  (`suits_challenge`) keeps them out of the draw and out of the shelves, so nobody can choose a
  folder that holds nothing else. The countdown looks at the chart again, which may have become a
  duet since the scan.
- **One level for all.** Personal levels would decide a contest before it starts.
- **An aborted duel** gives no points and keeps its pairing. A setting lets it count, once somebody has
  finished a line. If it is sung again, chance inside of the round is another one (`Round::attempt`).
- **Without its options a Challenge is a row of normal duels.** Modes, handicap, drawn pairs and one
  folder or playlist as the source of the songs are choices, not a second mode.

### Game modes

A mode is the rule of one round, in a Challenge or in Teams: what the singers see, how points change,
when the song ends, who is out and who wins. There are 39 in 7 groups, 19 of them in the standard
selection. Most follow the party modes of the mod, as its descriptions state them.

- **The scoring engine never knows of a mode.** A `Referee` (`rules.rs`) reads the points of the
  engines and the finished lines and keeps the points of the round. Everything there is pure, and all
  chance comes from a seed, so each rule is tested without sound and window.
- **A `Verdict` is the only way out:** winners, ranks, points, hits, and whether the points are those of
  a normal song. Standings, statistics and results read it. If nobody reaches the goal, nobody wins.
- **Everything on the screen shows the points of the referee,** also the crown and the pause. The points
  that are still possible are left out where a rule changes the points, because nobody knows them.
- **Two singers are compared by one function,** `Verdict::versus`, also in a round of more than two. A mode
  with a goal asks who has reached it. If only one has, that one wins, and if nobody has, nobody does. All
  other modes compare their points, and where the points of the song decide
  (`Mode::decided_by_points`), the caller may ask for a distance below which it is a draw. Win by 500 has
  its own distance for each pair.
- **Song records use the same rule before and after a round.** The countdown and the referee
  both use `Mode::promises_records` to identify the [twelve eligible modes](help/en/modes.md#song-records).
  A mode that can stop a song stays unranked even if the song plays to the end. The same applies
  to At most 3000, Pitch Perfect and Music Off. Contest standings use the round's own rules.
- **The bell of Pitch Perfect** is the only short sound during a song. It rings when a line has just
  ended, and the output of the effects stays awake for it.
- **A mode has a code that never changes.** Settings and statistics store it. A Challenge and
  Teams each keep their own selection. Without one in the settings, Teams have the standard
  selection, so a later version can add modes to it. An empty selection means normal duels.
- **Modes are drawn at the start.** Each selected one comes once before one repeats. What cannot be
  played is left out before, and `Mode::obstacle` says why: Team Singing without a team of two, a medley with too few
  songs, Joker Bonus with fewer than four jokers, Regulator without standings.
- **In Team Singing** the microphone goes on after 7 lines, or earlier in a big team, so that everybody gets a turn:
  the lines of the song divided by the members, but at least 2.
- **Blind in Lead covers notes instead of hiding them** (`ink_blots.rs`). The blots move, so that about a
  tenth of the field is free, but never the same tenth for long. A test measures the covered share. They read
  the clock of the song and stand still in a pause. The lead changes only when all singers have finished the
  same number of lines, or it would jump with every note. In a medley the sum so far decides. Such a round
  always has one sheet per singer.
- **Music Off changes the volume, never the clock** (`silence.rs`). The silent lines are drawn when the song
  starts, from the seed of the round, so an aborted round is the same again. The echo filter takes its
  reference behind the volume and needs to know nothing of it. Clicks are mixed in behind the volume, so those of
  a silent line are left out.
- **The rating bar** begins at 50, stays between 0 and 99 and moves with every finished line. The
  extra display on the score cards uses the same function, so both always agree.
- **The handicap** compares the averages of the last ten results. The weakest keeps all points, the
  others a factor of `1 − difference / 10,000 / 1.75`. It needs four results of everybody in the
  round; with less, it stays off. A guess would be worse than none.
- **Songs come from a `Deck`** (`contest.rs`). Sung and broken songs stay out for the whole contest.
  A round also excludes its previous offers from both draws and neighbor cards, across all sources.
  A Challenge draw locks its source until the next round. Restoring an older save prefers the
  source that actually supplied the song over any later browsing.
  A paid change can never shorten a medley. With no replacement the song and the joker stay put.

### What all contests share

`Challenge`, `Party` (Teams), `Board` (Tic Tac Toe) and either `Bracket` or `Groups` (Tournament) each hold a `Core` (`contest/core.rs`) and
look like one through `Deref`. They add only what belongs to them: who sings in which round, what is planned anew when
people come and go, when it is over, and the focus of their pages.

- **People and sides are two lists.** A place in `Core::people` belongs to one person at a time, with all who had it
  before (`Member::holders`). A `Side` is what competes: a team, or somebody who sings alone. In a contest of
  single people both numbers are the same. A `Seat` is a microphone of a round.
- **A round knows what it decides** (`Stake`): points for the standings, a field, the whole board or a duel.
- **Back retraces the current route.** The microphone test remembers its caller, including
  setup and Open Mic. Standings opened from a round lead back to that round. Leaving a running
  contest for the Party menu waits for the save of that revision to finish.
- **The standings are never stored.** `Core::standings` adds up what the rounds gave (`Round::outcomes`), so
  a table cannot contradict its rounds.
- **One function decides the points of a round** (`contest/points.rs`). In a Challenge it compares pairs, in all other kinds places. The
  table, the winner of the round, the crown after the last note and the statistics read its answer. If several share
  the victory, nobody wears the crown. `Game::leaders` says the same for the whole contest: the table marks them, the
  statistics give them the first rank and Canti runs his lap. Without a point, nobody has won.
- **A result needs the number of its round** and counts once. `record` returns this number or the reason why the result
  does not count. The page then asks for the song again, because a round without a result would be lost.
- **Who of a team sings** (`contest/singers.rs`) is drawn or chosen. Chance takes whoever has sung least, and it draws one
  round ahead, so that everybody can see who comes next. A team that chooses sees shares: with 5 rounds and 3
  members everybody sings once or twice, and whoever has reached the own share is locked. Team Singing does not count.
- **People come and go** (`contest/people.rs`). Points, jokers, counters and planned rounds stay with the place. Whether somebody is
  here, and the average for the handicap, go with the person when two swap. Rounds of somebody who pauses wait behind
  the others with their songs. If somebody leaves or joins, the rounds to come are planned anew. Everybody keeps the number
  of songs, and the open round its mode, song and jokers. The People page opens here after Continue or from a running contest.
- **The songs beside the drawn one** (`contest/neighbors.rs`) are those before and after it by artist and title, among all that
  the round can draw. The function reads the whole pool, so a page asks it only when `Core::revision` has changed.
- **`Core::revision` changes with everything that a file would hold,** and with nothing else.
- **Whole evenings of chance test all this** (`contest/evening_tests.rs`): people come and go in every kind, and what
  must hold is checked after every step.
- **One field of the program holds the contest that runs** (`Contest::game` in `rsing-bin/src/party.rs`).
  `contest::Game` is an enum of all kinds and starts, asks and changes them. So no screen asks for one kind and forgets the
  other. Only the pages of a kind ask for it (`challenge()`, `party()`). The referee and the message beside it are the
  same for all.

### Tic Tac Toe and Tournament

The board, knockout bracket and group draw have their own overviews and share the round page.
Every point counts here. A board or knockout duel needs exactly one winner.
Knockout brackets take 3 to 16 players. Group tournaments take 3 to 32. Only a group
tournament with 17 or more players uses the compact four-column setup grid.

- **A board plans no rounds** (`contest/board.rs`). There is the open round and the one behind it, so that everybody can see who
  sings next. The open one has no mode and no song until the team whose turn it is has chosen a field (`Board::chooses`).
- **The winner of a board is computed from its fields,** like the standings from the rounds. A full board without a row and
  with equal numbers gets one more round about all of it, until somebody wins that.
- **A bracket is one list of duels** (`contest/bracket.rs`) in the order in which they are sung. Who comes to a duel follows from
  its place in the list, so nothing can lead into a wrong one.
- **Only the open duels of one stage are rounds.** If somebody of them pauses, another duel of the same stage comes first, never
  one of a later stage. A duel without a winner stands at the front again at once, as a normal duel.
- **Whoever has left loses without a song.** That is found out when the opponent is known. So nobody joins a bracket,
  and nobody comes back to it (`Refusal::Drawn`), but somebody else can take over a place.
- **The consolation round is drawn when it is known who sings in it.** That is after the quarterfinals, and with 16 people
  after the first stage. If somebody went on there without a song, it waits for the quarterfinals too: whoever loses
  there has lost the first duel.

- **Group tournaments** (`contest/groups.rs`) use the same contest kind and save slot as knockout tournaments.
  Each stage draws balanced groups from the remaining singers. Groups of two or three advance one singer,
  larger groups advance two. The last group is a final for one winner. A tie across the cutoff inserts
  a normal song for the tied singers only. Saved group indices refer to the complete draw history,
  so a resumed song keeps its stake, its qualified singers and its random state.

### Teams

Two or three teams of one to ten singers, 2 to 32 rounds.

- **Who sings is not chosen yet.** Each team sends the member who has sung least; chance decides between
  equals. In Team Singing the whole team sings, and the referee says who gets the microphone next.
- **Points** are those of the place: 1 and 0 with two teams, 2, 1 and 0 with three. Equal teams share
  the better place, and without a winner nobody gets any. A setting takes the places from the score
  instead of the rule of the mode.
- **`ContestKind` names the five kinds of a contest** (`rsing-library`), with a code that never changes and the
  limits for people, teams, members and jokers in one place. The menus show both kinds of Challenge on one card.
- **The page of the profiles knows for whom it is open** (`ProfileTarget`): a slot of a setup, a place in
  the running contest, a guest of Open Mic or the filter of the statistics. The choice reaches only this
  target, and the page leads back to where it was opened.
- **A guest without a name has a number that goes along** when the teams are mixed (`numbers` in
  `PlayerSelectState`). With the number of the place, mixing guests would change nothing that anybody
  sees. Mixing always puts somebody into another team.
- **Team names** are stored by contest kind and team position. A saved game keeps a copy,
  and the statistics keep the names used at the time. A blank name uses the localized number.
- **Pre-song monitoring** uses the same `SetupMic` as Open Mic and the countdown. A seat displays
  the level and five seconds of pitch only for its current input. Gaps in the lineup preserve seat order.
- **Teams and rounds are in the settings.** The code and the settings call this mode `party`, its name up to 1.4.

### Saved contests

The game saves a contest when its revision changes. The statistics worker acknowledges the end
with its id. Only after both that reply and dismissal of the final table can the file go. A late reply
for an earlier contest must leave the new one intact.

- **Closing the window** keeps the open round even if a deliberate abort would count. A song whose notes
  are over goes to the standings. If a voice is missing, the game waits for a decision before recording
  the round. A medley collects voices across all excerpts. Closing that question repeats the round.
- **The shared roster** and per-kind choices live in `contest_setups`. The old setup keys remain for 1.4.2.
  On first import, a named Teams roster keeps its grouping. Otherwise the Challenge roster supplies
  the names. The old settings carry no date that could tell which roster was used last.

- **`SavedContest` is plain data** (`saved_contests.rs` in `rsing-library`): people, sides, started rounds with
  their results, options, the deck, the chance and the plan of the kind. Everything points to the place of
  somebody and never to a person, because one place can have several persons one after the other. Songs are
  saved like those of a playlist, with key, artist and title, so they are found after a move.
- **`Game::to_saved` and `Game::from_saved`** (`contest/saved.rs` in `rsing-ui`) lose nothing: a contest that is written
  and read after every step ends like one that never stops, which a test proves. A drawn song that is gone can be
  drawn again for nothing. A folder, a playlist or a shelf that is gone gives way to all songs.
- **Codes and not types** stand for modes, options and sources. A name that this version does not know is left
  out alone, and the rest of the contest stays.
- **Each kind has one file,** `contests/<kind>.json` in the folder of the settings, with a version. It is
  replaced in one step. A state that contradicts itself is not written and not taken over (`Keep::check`).
- **One thread owns these files** (`Keeper` in `saved_states.rs`). For each file only the last order counts, so
  a slow disk never writes an old state over a new one. A write that is refused is tried again. The end
  of the program waits up to 2 seconds for it.
- **A file that this version cannot read is never lost.** It stays until a new state of its kind is saved. Then
  it is renamed once, to `<kind>.newer.json` or `<kind>.broken.json`.
- **Only the program that has the statistics has these files.** A second one keeps nothing.

### Open Mic

Guests choose songs on their phones, and whoever wants the same one sings together. The page is in
`rsing-ui/src/open_mic.rs`, the course of the evening in `rsing-bin/src/open_mic.rs`, and the queue in
`rsing-phone`. The decisions are in [OPEN-MIC-PLAN.md](OPEN-MIC-PLAN.md).

- **While the mode runs, every song leads back to its page,** however it ended: `return_to_open_mic()` is
  the one place for this. Whoever leaves the page ends the mode; the evening stays.
- **The microphones are checked before the song.** One counts as working only after something has arrived
  from it since it was assigned. Even if all of them do, a person starts the song, or the automatic start
  after 20 seconds: meanwhile, everybody sees the own pitch as a line (`Trace`) and warms up. A second tap on a
  phone within a second does not count, because it meant the group.
- **The automatic start only counts time** (`Automatic` in `rsing-ui/src/open_mic/automatic.rs`). Once per frame it is
  told what could happen next by itself (`next_step`): call a group, start the song, leave the results, or
  nothing, as below a dialog, the help or a panel. It says when that is due. Another step begins its time
  again, so nothing happens in the moment when a dialog closes.
- **A microphone on a table is not ready.** It arrives like any other, but nobody stands there. With the automatic
  start, one of the computer needs 300 ms of a voice since the group was called (`SetupMic::voiced`). The
  songs behind the page fade out meanwhile, so that it hears people and not the loudspeakers.
- **The evening is written down by itself** (`kept_evening.rs`), a second after every change, through the `Keeper` of the
  [saved contests](#saved-contests) and by the same rules. Nobody has to say goodbye, so a crash costs a
  second. Once a minute it is written for the waiting times alone. Until the songs or the network are there,
  the guests of the file wait (`Kept::pending`) and are written back unchanged.
- **An evening that was opened since the start needs no question.** The card leads straight back to it
  (`Kept::lives`). Only an evening from another start has the page with Continue and New evening.
- **The average decides,** since nobody sings equally often. A round with a failed microphone does not
  count for its singer, as in the statistics.
- **The organizer is named only at the computer.** The printed picture hangs where everybody can see it.
- **Open wishes and groups are one list,** in the order of the first wishes. A group is ready with two
  singers, or with one who also sings alone.
- **The queue is worked out, not kept.** `Wishes` knows the last turn of every guest and goes on song by
  song, as if everybody sang to the end: groups that were put first, then without anybody from the song
  before, then the first guest who has not sung for longest, then the older first wish. This happens once
  for each change of the wishes, so pictures and phones only read the result. The turns belong to the ids
  of the phones and last until the evening begins again.
- **The computer searches facts and lyrics** with the `SongQuery` of the song selection, and says in one line
  what was found. Titles and artists are found by the page itself, without a wait; its `plain` folds letters
  and signs as `fold` does.
- **Phones browse the shelves of the song list.** `SongSelectState` makes them, so the folders, groups and
  playlists are the same as in the game. They are read when the mode opens and never written.
- **The preview on the phone follows its player,** not the clock of the game: only this phone plays it. The
  video follows the sound, with the `#VIDEOGAP` of the chart.
- **Singing goes before watching.** While a song is sung, transfers to the phones rest after every
  64 KB, because the pitches of the other phones come over the same Wi-Fi.
- **A medley has five songs.** For the phones it is a wish like any other, with the ids of its songs.

## Medley

- **The excerpt** is taken from the medley tags of the chart if they are valid. Otherwise it is
  chosen from the lyrics: 20 to 75 seconds of whole phrases, with repeated words, much singing and
  a length near one minute. A song with less than 20 seconds from its first to its last note, for
  example only a chorus, is sung in full. Song files are never changed.
- **No duets,** as in the mod: one part may rest where the other has its chorus. The medley tags of
  a duet are ignored.
- **Every excerpt has its own 0 to 10,000 points,** and the round shows the average. Notes are cut
  at the borders of the excerpt.
- **The music never stops between two songs.** From the end of the last note, the song falls to about a
  third in 2 seconds while people clap, and goes on like that during the pause for the points. The next one
  rises from a tenth to its full volume at its first note, as in the mod. `Swell` in `rsing-audio` computes
  the volume from the position in the song, so a pause or a jump cannot shift it.
- **Two songs cross over.** The one before keeps its player and its clock (`Parting`) and fades out in
  3 seconds under the next. It is silent one second before somebody sings, so a short intro makes that
  faster. A pause and leaving end it at once, like the applause.
- **The time to the first note** is a setting, 3 to 15 seconds. The mod always takes 8 and then
  moves to the beginning of a line. Here the seconds are exact, unless the song itself starts
  later. The applause ends at least one second before the shortest of them is over. If a song
  begins with singing, the applause fades early, one second before the first note. It also fades
  in a pause and for players who leave.
- **`F2` in the song selection** is the `D` of the mod: five songs of the visible ones, all of them drawn,
  and the selected one has no advantage. Such a medley ends in the song selection, where group and
  search are still the same, and an error is told there. `F9` is its `F`: it
  begins a list, and there it sings the list. macOS may keep `Shift+F9` for itself. The
  mod had a key for tagged songs and one for all; here the setting below decides.
- **Only songs with medley tags** is a setting for groups that do not trust the automatic choice. It
  holds for random medleys, for the list, for whole groups and for the medley rounds of a contest,
  which keep the choice of their start.
- **A mixed order** of the list (`artists_apart`) keeps the songs of one artist apart. Chance alone would
  often put two of them behind each other. The visible list keeps its order.
- **The groups by medley part** (`F4`) hold every song exactly once: with valid tags, with a part that was
  found, or without one. So nobody has to guess why a song is in no medley. The phones do not have them.
- **The queue holds up to 90 songs.** It costs only indices, because no more than two excerpts are in
  memory.
- **The end of an excerpt is fixed,** 2 seconds behind the last note. That is longer than any
  microphone delay, so the last note is always scored.
- **A pause for the points** follows, 0 to 10 seconds, normally 3. The bonus of the last line reaches the
  score about 2.2 seconds behind the last note, later with a slow microphone, so without the pause nobody
  sees who has won. The song goes on quietly, and behind the end of its file there is
  silence. So the clock of the song measures the pause, and a change in the settings counts at once. An
  excerpt whose sound dies in the pause is complete. Where no points are shown there is no pause.
  The cards stay bright in it, while they step back in every other rest.
- **The crown** is slow while somebody sings: it needs a lead of 100 points and stays for 3 seconds. After
  the last note it goes to the best at once, and with equal points nobody has it.
- **Excerpts follow each other without a count-in,** except for the first. The title of the next
  song appears, and then the seconds to the first note. The note sheet stays away
  as in any break and comes back with its ring 4 seconds before the note. While one is sung, a
  worker prepares the next, and only that one, as soon as the one before is gone. This limits the
  memory to two excerpts: 256 MiB of sound and 64 MiB of video for each.
- **A failed excerpt** does not interrupt the singing. The message appears when it is due.
- **Results are not stored.** Averages of random excerpts would not be comparable with songs. A medley
  round of a contest counts in the standings only.

## Song editor

The editor follows the one of the UltraStar Deluxe Challenge, Medley & Duet Edition: the same
commands with the same keys, and the cursor goes to the same place afterwards. Its behavior was
taken over, not its code, see [Credits](#credits). The logic and the picture are in
`rsing-ui/src/editor` and know no window, no sound and no files. The live part is in
`rsing-bin/src/editor`: it turns presses into commands and does what the commands ask for.

- **Commands go in, effects come out.** `Editor` holds the chart, the cursors, the mode and what
  is playing. A command changes them and returns what is left for the live part: play this take,
  write these bytes, ask before leaving. So every command is tested with a chart and a key press,
  and the live part needs no rules.
- **One table has all commands** with their name, their help text and their first keys. Keyboard,
  mouse, help and the shortcut file use it, so none of them can lack a command.
- **Keys are places, except for undo and redo.** The original names the keys of a US keyboard. On
  another layout a shortcut keeps its place, but undo and redo go to the printed Z and Y, as in
  every other program. So a shortcut says whether it means a letter or a place, and a conflict is
  looked for on the real keys of the keyboard. After a change of the keyboard a letter and a place
  can meet on one key; then the command that the player assigned wins.
- **Some keys forgive a modifier that is still held,** where the original does not look at it: the
  space bar plays the note right after Ctrl+Up, and G makes a note golden with Shift, Ctrl or Alt
  held. An exact shortcut always comes first.
- **The shortcut file holds only what the player changed.** An entry that makes no sense is
  skipped and does not spoil the others, and no two commands get the same shortcut from it. The
  editor always keeps one key that opens it, and that is none that the song list needs.
- **The help decides everything about new keys.** `editor/help.rs` in `rsing-ui` holds the marked
  command and what the player is doing: looking, pressing new keys, or answering whether they may
  be taken from another command. It changes the keymap itself and reports that it did; the live part
  only writes the file. While it waits for new keys, no key has another meaning, not even the full
  screen. It keeps what has happened as data, not as text, and says it when it is drawn.
- **The help names the keys of this keyboard,** and asks the system for them each time it opens. A
  sign that the embedded fonts lack, such as a Hebrew letter, gives way to the US name, which such
  keyboards have too. A shortcut that belongs to another command on this keyboard is crossed out.
  On Linux only the keys that were pressed are known. A letter counts as missing only when all
  keys are known, so a German keyboard gets no warning about `Z` after the first undo.
- **Resetting a command takes keys only from the player's own choices.** On a Dvorak keyboard two
  original shortcuts meet on one key. Both commands keep theirs, as before any change, and undo
  comes first.
- **The help measures its texts once.** Laying out some hundred lines would take longer than a
  frame. Each line is measured when it is seen for the first time, and again only after a change of
  the size, the language or the keys. It scrolls by whole lines, so none is ever cut.
- **A drag is said in commands.** The way of the pointer gives a command and a number, and the note
  becomes what so many presses of the key make from the note before the drag. So the mouse has the
  limits of the keys, and only the place of the pointer counts, not its way there: going on step by
  step would leave line breaks behind that depend on the detours. `editor/drag.rs` decides this
  without a window.
- **The picture stands still during a drag.** The line would otherwise get a new scale with every
  beat, and the note would run away from the pointer. Only a note that leaves the field takes the
  picture along. The beats that go by while the pointer waits at the edge of the screen count for
  the note and for the picture alike, so the pointer still holds the same place of the note when it
  comes back.
- **The mouse does not drop a number.** What is typed into a syllable is in the chart with every
  letter, but a BPM is there only after `Enter`. Until then the buttons whose keys do nothing are
  dimmed and do nothing either (`Editor::offers`), and neither do the wheel and the notes. The wheel
  turns easily, and the digits after it would change GAP and VideoGap.
- **The selected note can always be taken.** It offers two ends and a middle, each at least 8 pixels
  wide, and for that it may lie over its neighbors. This is the only way to the ends of a note
  without a length. All other notes share their own bar, and a short one is taken as a whole. A
  click still means the note that is seen.
- **An edit makes a new chart from the old one.** Afterwards the same rules hold for every
  command: line breaks move only beside a changed note, the medley tags stay with their notes, and
  the cursor stands on a note that exists. The original sets all breaks and cleans all texts of the
  song each time, which would change lines that nobody touched. A line is cleaned when it is edited,
  and one where something was typed as soon as the syllable is finished.
- **A duet has two cursors and one active voice.** Commands, clicks, tones and recordings belong to
  the active voice only. Everything of the other voice is one large target below its notes, so
  that no click there is lost, and the wheel turns the lines of the voice below the pointer. If the
  active voice plays when its duet is dissolved, the sound stops: its notes are gone. While the song
  plays to its end, the other cursor goes along, and if the time goes back before the first note
  that began there, it is where its singer left it.
- **The name of a voice stands beside its syllables.** The notes of a line use their whole field, so
  the name would lie on a high one there. Syllables stay in the middle of their row and only give
  way when they reach the name.
- **The first save of another kind is announced,** not the command, because undo takes the command
  back. It is said in addition to mistakes in the notes and to medley tags that got lost. The worker of the song compares each save with the one before. If the folder already has a
  chart of the new kind, it asks the library which one the next scan takes. Until then both stay in
  the list, since no index may move, and the message says which one will be left.
- **Undo keeps whole charts,** 200 of them, with the cursor. A held key, a drag and the typing of
  one syllable are one step each. Reloading is a step as well, so it cannot lose anything. The line
  that is marked for pasting is no part of the chart: it does not go back, it follows its line.
- **Rescued edits wait behind redo.** What the last session could not save comes when nothing else
  is left to redo, however much was edited and saved before. Only fetching it uses it up.
- **An edit while playing** changes the clicks and tones that are still to come. The take keeps its
  beginning and its end, because the sound of the song goes on. The note where playing started stays
  the same one when others come or go before it, and the cursor returns to it.
- **The picture follows the sound.** The editor has a clock of its own, which only its sound moves.
  Every frame gives the state what is heard now, plus the picture offset of the settings. The
  shifted time stays inside the take: at its beginning the cursor would otherwise jump to the note
  before, and at its end into the next line. When the take is over, the time without the offset
  counts, so the last note is reached. After a stop the clock says nothing any more.
- **Commands follow the sound, not the picture.** For a late television the cursor runs up to
  300 ms ahead, which is often another note. So right before every command the cursor goes to the
  note that is heard, and with the next frame back to the picture. A new command from the live part
  has to go through `App::run_editor_command`, which does this. What plays also ends as soon as
  another screen is open, because no key would stop it there.
- **Editing never waits for the sound.** The song is decoded and the output opened in the
  background. Without a song the tones still play. Without an output device the editor says so and
  stops, since the cursor would wait for a clock that stands.
- **One worker per open song does everything with its files,** in order: open, save, read again,
  keep unsaved work. A save is confirmed or refused before the next one starts, because each one
  compares the file with the content of the one before. Reading the file again waits for all saves
  that came first, and no edit is taken until then: it would be lost. The next song waits for the
  worker of the last one, which may still write its copy.
- **What cannot be saved is said first.** Opening a song tries out whether its folder can be
  written, with a temporary file and without touching the chart. Nobody edits for an hour in vain.
- **The copy of unsaved work** is written right after the first edit and then every five seconds,
  when something has changed, and when the editor or the program is closed. An offer from last time
  that the player has not looked at is put back as soon as other edits are saved or undone.
- **Rescued work belongs to the file from which it came.** The copy holds a hash of that file, and
  whatever goes on from it keeps the hash. So the player hears every time that the file has changed
  since, not only the first time. Once it is in the file, no state behind undo and redo counts as
  rescued any more.
- **A saved chart changes its place in the library, not its position.** All screens refer to songs
  by their index, so the new entry replaces the old one, in every folder that links to the file. If
  the scan would skip the chart now, the old entry stays and the editor says why. Results, favorite
  mark and the remembered song follow the chart only if no other file has the old content.
  Results that came there with this chart go on in any case.
- **The program repeats held keys itself,** 125 ms after the press and then every 125 ms, as the
  original does. The rate of the system differs from computer to computer, and half of the commands
  must not repeat at all. The press keeps its modifiers, so letting go of `Ctrl` before the arrow
  does not leave the line. Only typed letters wait 500 ms, since slow typing would double them.
- **A key that was down before the window got the focus was meant for another program.** Windows and
  X11 report it as a press all the same, for example the `Tab` of `Alt+Tab`. No screen reacts to it
  until it was let go and pressed again.
- **Printed letters come from the system** on macOS and Windows, for the hints and for undo and
  redo. On Linux nothing tells them without a dependency, so they are learned from key presses.
- **Accents are composed only while text is typed.** Everywhere else a dead key is a key like all
  others, because the original has commands on such places. On macOS the program turns off the menu
  with accents that a held letter opens, for itself only: it would swallow the repeated letters.
- **While an input method composes, the keys are its own.** Windows reports them all the same,
  marked as taken. macOS and X11 keep the release of a key to themselves, so a held key ends there.
  A key that is handed back before the text is finished does nothing.
- **Typed text does not need a known key.** Shortcuts only know the keys that every keyboard has,
  but a sign is written by whatever key the system reports, as Brazilian and Japanese keyboards have
  more of them.
- **The kind of a note never depends on its color alone.** Golden notes have a star, freestyle
  notes are slim outlines and rap notes are blocks, on the staff and under the syllables. Accents
  of the light themes are mixed with the color for dark fields there, or the selection would
  hardly show.
- **One microphone for the whole time that a song is open,** that of player 1. A device needs up to
  some seconds to start, which is too long after a key press, and cpal does not release a closed
  input on macOS. It opens in the background when the chart is there, and rests when quitting leads
  out of the editor. Without it every command still works; `N` and the recordings say what is wrong.
- **A sung pitch has no octave.** The recording takes the octave next to the note, as the scoring
  does. Each beat gets the median of its samples, since single measurements jump. In a fast song a
  beat is shorter than a block of the microphone; then the next sample speaks for it. This holds
  from the first beat on, or the singer would seem to come in late by chance.
- **The track has gaps where nothing was sung.** The original goes on with the last pitch, so one
  cannot see where a sung note ends. The last pitch only stays on the bar, because `N` takes it.
- **What is recorded belongs to the time at which it was sung:** the song time that the output has
  reached, less the microphone delay, exactly as the scoring counts. So a recording plays on by the
  delay after its last note, even when the song ends with that note. What arrives before the first
  sound of the take was sung before it and is dropped. The track lies in the song and not on the
  notes: it stays where it is when notes move, and undo does not touch it. It also belongs to one
  part of a duet, as the other one sings something else at the same time.
- **The video follows the sound and the VideoGap of the chart,** each frame anew. So the command
  that changes the gap needs no effect. Within the frame window the picture moves at once. Outside
  of it the worker opens the video again, 200 ms after the last change, which is longer than the
  pause between two repeats of a held key. Until then the last picture stays. Each jump of the song
  or the gap opens it at most once: a file that has no picture for the place would otherwise be
  opened for ever. Undo and redo stop the song, as they can lead anywhere, and with it the video.
- **A video is opened again only if that is faster than going on.** The decoder begins at the
  keyframe before the place, often ten seconds earlier, and for large pictures that takes a while.
  Opened again for a small change it would begin there once more, so jumps of less than the
  lookahead leave it on its way. Backwards, 4K pictures fill the memory budget and none are kept
  behind the playhead. Then the picture stands still for up to half a second until the song is
  there.
- **Which video it is, the chart says as well.** Reading the file again can name another one, and
  undo turns that back. The worker looks for the file as the scan does.
- **A file can be fine and its pictures not.** If the decoder ends without any, the video is
  broken when the place lies before the end that the container states, or when there is no picture
  at the beginning either. Everything else is a video that is over, and no reason for a message.
- **The video lies between two parts of the draw list,** because the list has no pictures.
  `editor::draw` says where: above its dark ground, below its edge, dialogs and everything else that
  is drawn later. The bar stays until the first picture is there, so a video that cannot be opened
  changes nothing but the message.

## Statistics database

SQLite, bundled with the program, in the folder of the settings.

- **One worker thread owns the database.** Up to 64 records wait for it, and a song starts only if
  its own records will fit. Queries give up after 2 seconds; outdated ones are skipped.
- **Every record has a stable identity,** and writing it twice changes nothing. A retry after an
  error is therefore always safe.
- **Safety before speed:** write-ahead log, full synchronization, foreign keys. A song that was
  running when the program stopped is marked as interrupted at the next start.
- **One program at a time** uses the file. A second instance offers to go on without recording.
- **Schema version 2.** An older file is copied before it is changed. If the change fails, the
  file stays as it was and the copy is removed, so that new attempts do not pile up copies. A newer
  or unknown file is left alone, and the program offers to go on without recording.
- **Every result knows its part:** 0 in a solo song, 1 or 2 in a duet. Records are kept per song,
  part and difficulty, because the parts have different notes. The key of the song always comes
  from the whole chart. The part cannot be in it, because a round has one song but singers in both
  parts.
- **The column "Part"** is the last one of records and history, and the query leaves it out while no
  result in the list has a part. Whoever sings no duets sees the tables, and reads the texts above
  them, as before.
- **The part did not raise the version number.** Dracanto 1.0 refuses a file with a higher number,
  and players may go back to it. A file without the column `part` gets it after a copy
  (`statistics.before-parts-….sqlite3`), and 1.0 goes on reading and writing the same file: it
  names the columns when it writes a result, and the default of `part` means a solo song. It
  cannot tell the parts of a duet apart, so its records mix them. A test runs the statements of 1.0
  against the current file. The other tables must keep their columns, because 1.0 fills them by
  position; something new needs a table of its own.
- **`more_performances` holds singers five and six.** The table `performances` has had the condition
  "slot from 0 to 3" since 1.0, and SQLite cannot change a condition in place. The second table has the
  same columns for the slots from 4 on. Every query of results goes through `store::both`, which asks
  both with `UNION ALL`. The versions 1.0 and 1.1 do not see it: they show the first four singers of
  such a round and go on reading and writing the file.
- **New song statistics require 100 points per singer.** Only qualifying performances
  contribute to a play. Empty places still identify the participants of the contest and
  support retries. The rule leaves historical and imported results intact.
- **A song and its contest are two questions** (`rsing-bin/src/contest_record.rs`). `counts_as_record` tells whether
  the points are those of a whole normal song. What the contest gets, such as the winner by the rule of
  the mode, is said in every case.
- **What a contest tells is plain data** (`stats/contests.rs`): its start, changes of its people, the
  result of each round and its state. `contest_record.rs` reads all of it from the `Core`, so no page has to report
  anything: `tell_contest` compares who takes part with what the statistics heard last, before every round and before the
  end. A round has the number that `Core::record` returned, which is its place in the list of all rounds. Without that
  number the statistics get nothing.
- **Contests have six tables of their own** (`contests.sql`), beside the ones that Dracanto 1.4.2 knows. The version
  number stays 2, and `ON DELETE CASCADE` from the attempts keeps the deletion of that version working. It leaves
  singers of a contest without a result behind; every opening clears them away. That version shows the songs of a
  new contest in its history, but not the contest. A test runs the statements of 1.4.2 against a file of today
  and opens it again.
- **The outcome is stored as it stood in the table** and never worked out again, because the rules of the modes
  change. A place of the table can have several people one after the other (`since`, `until`): the points
  belong to the place, a song to whoever sang it, and the final rank to whoever holds the place at the end.
- **Nothing in these tables uses `REPLACE`.** It would delete the old row, and with it by the cascade all
  rounds. A contest that begins again under its old id is brought up to date. If the statistics
  were written before the saved game when the program stopped, the saved game decides where
  to continue. Only later rounds and new places leave the contest. The songs stay in the history.
- **The scores do not depend on the contest.** Both come in one record, but the part of the contest has a savepoint of
  its own. If it is refused, the scores are saved, and the reason goes to the terminal (`Reply::ContestRefused`).
- **Of each kind one contest can be open.** One that was cut off is paused at the next start. Then the game names the
  contests whose [saved state](#saved-contests) it has, and all others count as aborted. The same message
  names the profiles in them; whoever was deleted meanwhile stays as a guest of the same name.
- **Old Challenges stay where they are** and appear as Everybody against everybody. `contest_views.sql` puts the
  old and the new tables side by side for all queries. `tournaments`, its two tables and `contest_results` are
  only read. Rounds of Teams from before do not say which of them belong together, so they are only in the history.
- **50,000 songs and 2,000 contests** are measured by `benchmark_contests`. The list of the contests and
  one of them with all rounds need some milliseconds, the page about the singers half a second, on the
  thread of the database. A list that is read as a whole needs no second statement that counts its rows.
- **One copy per start.** The steps of a file are a list, and a start copies the file once, before the
  first step that needs it (`before-v2`, `before-parts`, `before-six-players`). A new table that no
  older version reads needs no copy.
- **Song records** exclude a changed difficulty, a disabled line bonus, singing together, an
  unranked mode, an applied handicap and songs that ended early. A changed difficulty is stored as
  Mixed, everything else without a number of hits (`hit` is NULL), and every version leaves both out of
  records and averages. The song was sung all the same, so such a round counts as a play, in the
  list of the songs as in the statistics (`rounds` in `query.rs`).
- **Deleted results are gone, but only after a copy** (`stats/erase.rs`). Every row of the statistics
  carries what it is about: the place in a round or the line of an import, the song and the singer. The
  name of a singer would not be enough, because two guests of a round can have the same one. One
  transaction removes the results, the rounds and contests with nothing left, and what the payloads of
  a remaining round say about the deleted singer. Final standings keep their names. The round that is being sung is
  never touched, because its result has to fit to what is stored. The first deletion
  after a start copies the file to `statistics.before-delete.sqlite3`; without the copy nothing is deleted.
  A deletion that fails is not tried again like other writes: results must not vanish later.
- **Results follow an edited chart.** A change of notes or timing gives a chart a new key, and one
  transaction moves all results to it. If a solo song becomes a duet, they belong to part 1. If a
  duet becomes a solo song, the results of part 1 go along. Those of part 2 stay in the history and
  in the personal statistics but hold no record; the table `dissolved_duets` names such songs. What
  is already in memory for the song list changes by the same rule, before the database answers. The
  start record keeps the key of the chart that was really sung.
- **Two charts can share a key for a while.** If another file still has the old content, its results
  stay. But a duet that is dissolved beside its solo song becomes the same chart as that song, and
  undo has to find its results again. So the database worker remembers until the end of the program
  which attempts came with which file, and those go on with it.
- **Results of UltraStar are stored apart.** `imported_scores` holds them beside the rounds of this game, with
  the names, the date and the voice exactly as the file has them. That is their key, so a second import
  adds nothing, and an export gives them back unchanged. Records and lists of best results beside a
  song and in a round read the table like the rounds of this game
  (`leaders`, `top_lists`, `song_history`, `record_holder`, `records_before`): somebody who brings old
  results along expects to see them there. So do the records and the charts of the overview in the
  statistics, which also have a page with everything that was imported. How often a song was played or
  somebody sang has nothing to do with points, so it counts both games: results of one song with the same
  date are one round (`ROUNDS`). So do the averages, although UltraStar has slightly other rules for
  points: otherwise most singers would be missing there. The scores of a single singer name the rules in a
  column, and the handicap of a contest counts only rounds of this game. The history has only the rounds of this game, but the page of one singer or song also lists imported results.
  A result without a song waits there and is connected when the library is read, after an import and when a
  song is added or edited (`connect_imports`). A result whose chart is gone goes to another chart with
  the same names, if there is exactly one.
- **A second import knows the answers of the first.** Which profile a name got, that it was to stay a name, and
  which of several charts was meant: all this can be read from the stored rows, so the dialog begins with it.
- **A list of the statistics scrolls through all its rows.** The worker reads `ROWS_READ` of them at once, and the next
  ones before the list gets to the end of those (`StatsState::follow`), so nobody waits. Equal rows are sorted by
  everything in them. Otherwise one could be missing or be there twice between two reads.
- **A chart has one color.** Its data come with the page from the same query and the same filters (`Charts`).
  Results from UltraStar are the same color, paler: this can be told apart in every theme and without seeing
  colors. Days, months or years have columns without gaps, whichever fits the time that is covered.
- **UltraStar deletes its database when anything in it surprises it,** so an export writes the tables
  exactly as its source creates them, always into a new file, and leaves the rest to UltraStar. The file
  has the format from before 2026.5, with a zero behind every name: older versions find nothing without
  it, and newer ones remove it when they open the file. Its dates
  are the clock of the computer counted as if it were UTC (`clock_to_utc`, `utc_to_clock`). An own result
  that comes back with such a file is recognized by date, points and difficulty. If the date is off by
  whole quarters of an hour, up to 26 hours, the file comes from another time zone, and singer and song have
  to agree as well. The voice says nothing, because the chart may have become a duet since then.
- **Two seconds for a statement, not for a page.** A page runs up to ten statements over all results, and
  with 200,000 of them a common limit was too short. The number of plays of a song is counted while an export
  writes: a query for every song took 20 seconds with 140,000 results.
- **A singer is a profile or a name, and both count alike.** The views in `people.sql` give every result one
  singer: its profile, or else the only profile of the same name, or else the name. All pages, records
  and averages read these views and never `performances` itself. The views belong to the connection, so nothing about it is
  stored, and a result without a profile stays one in the file. Two profiles may share a name; then nobody
  knows which of them a bare name is, and it is a singer of its own. A deleted profile disappears from the
  choice, but its results stay.
- **A Challenge round is stored together with its result,** so the table can never disagree with
  the duels.
- **Temporary errors are shown and can be retried** or ignored. A record that can never be stored
  is dropped with a message, so it does not block the ones behind it.
- **Quitting waits** up to 3 seconds for open records and then asks.

Settings are a JSON file next to the database. It is saved with every change through a temporary
file and a rename. A damaged file is kept as `settings.json.bak`. Both files are in the folder
`rsing`, for example `~/.config/rsing` on Linux. `--data` on the command line names another one.

**The portable game** is a decision of one file: with `portable.txt` beside the program (on macOS
beside the app), `rsing_platform::portable` puts all data into `Data` there, before anything is
read. A folder that cannot be written ends the program, because a quiet change to the user folder
would look like lost results. The data of the user folder is copied only when the player says so, and
only at the next start, while no database is open; the game starts itself again for that. A copy that
fails changes nothing. `settings.json` keeps the full paths of the song folders, so an older version
still finds them, and beside them in `song_folder_ways` the way from the program, for a disk with
another letter.

The player's own keys of the song editor are in `editor-shortcuts.json` beside them, with the same
rules. They are not in the settings, because Dracanto 1.0 drops what it does not know there. The
file lists only the commands that differ from the default, so a better default still reaches
everybody else. One unreadable entry costs only its own command. A file with a higher `version` is
moved aside like a damaged one instead of being misread.

## Settings page

- **The enum `Row` is the table.** Category, text, explanation, value and what the arrows do are `match`
  expressions over it, so the compiler asks for each of them when a row is added.
- **A changed value** is found by comparison with the default. The macro `fields!` maps a row to its
  field in `Settings`; mark and reset both come from it. Rows that open something have no field. A row
  with a value that is missing there looks unchanged and cannot be reset.
- **Defaults keep the behavior** that players know. What a setting changes is written in the help, not
  only in the row.
- **The choices of the singing screen** are one object in the file (`SingingPrefs`), and a word that is
  not known there falls back alone. Versions before it ignore the object.

## Help

- **The pages are the Markdown files in [help](help/en/getting-started.md),** embedded into the program.
  The articles, pictures and extra shortcut descriptions are available in English, German,
  Spanish and French. Other languages use the English articles. `tools/build-wiki.py` exports
  the same four sets of pages and links their translations.
- **The page with the keys is made from a table** (`help/keys.rs`) and speaks every language. Tests
  compare the files `keys.md` with it.
- **Tests keep the help complete:** every screen has a page, every row of the settings has a heading
  with `<!-- id: Row -->`, and no link leads nowhere.
- **The reader knows only the Markdown that the pages use.** A complete one would be a dependency for
  signs that nobody writes.
- **The help lies over a screen and is no state of the game.** What is below keeps its state. A running
  song pauses, and goes on only when a singer says so.
- **Help opens with focus on the text.** Up and Down scroll immediately. Left selects the list
  and Right returns to the text. Back closes a freshly opened page and follows link history first.
  After entering from the list, Back returns to that list.
- **A scroll bar that can be dragged is one piece of code,** `scroll_bar.rs` in `rsing-ui`: statistics,
  help and the commands of the editor only say where their thumb is. `Bar` in `rsing-bin/src/mouse.rs`
  remembers whose bar the mouse holds, so the mouse may leave it.
- **Pictures are decoded on a thread** and dropped with their page.

## Gamepads

- **Direct buttons** use `meaning` in `rsing-bin/src/gamepad.rs`. Menus default to arrows, Enter and Esc.
  View or Share opens `gamepad/actions.rs` for context-specific actions. It checks the screen and
  available commands again when the player confirms. Typed fields can open the on-screen keyboard.
- **Stage controls** keep the duet part selectors until the song starts. During playback
  the shoulders change view and toggle original vocals. The triggers adjust vocal level,
  including in the pause menu. They never send the master volume keys. The contest setup
  and round pages reuse the triggers to open the existing microphone and board controls.
- **A thread listens,** `rsing-gamepad`, and sleeps in the system until something moves. The search
  for controllers takes time at the start, and their sticks send a stream of small movements. The game
  empties a bounded queue once per frame. If the queue was full, a release may be lost, so all buttons
  are let go. The thread lives until the program ends, because nothing can wake it.
- **`Pads` is the logic without a device:** dead zone, triggers, and repeats that become faster. A
  stick that was held when the window lost the focus counts only after it was back at its center.
- **The hints change with the hand.** After a button they show its signs, after a key or a click the
  keys. There is one translated text for both: `pad::hint` finds the keys in it and puts signs in their
  place. That needs the parts in the order of the English text, see
  [LOCALIZATION.md](LOCALIZATION.md#hints-with-keys).
- **Signs are own drawings** in the private area of Unicode, so every text can hold one. They are no
  logos.
- **A lost controller pauses the song,** if it was used last. Otherwise it was only put away.
- **The editor** uses its existing commands for controller actions. File selection, chart
  checks and MIDI conversion have their own context. Keyboard remapping leaves pad actions intact.

## Localization

The interface has 21 languages; [LOCALIZATION.md](LOCALIZATION.md) explains how to change them.

- **The English text is the key.** Source code stays readable, and a missing translation shows
  English instead of a code.
- **Everything is embedded,** texts and fonts for all scripts. Tests compare the keys and the
  placeholders of all languages.
- **Song titles, lyrics, names and log messages are never translated.**

## Packaging and licenses

- **Dracanto** is published under the MIT license. The embedded fonts are under the SIL Open Font
  License; their notices are beside the font files.
- **FFmpeg 7.1.3 is built from a pinned source archive** with a checksum, without GPL parts
  and network access. AAC and MP4 are the only encoder and muxer: phones get small copies of songs. It is linked dynamically under the LGPL 2.1, and the
  packages contain its source, the configuration and the license.
- **The packages use their own FFmpeg.** An update of a package manager cannot break them, and all
  systems decode the same. The program finds the libraries relative to itself.
- **Windows** has separate packages for x64 and ARM64. Emulation would cost too much on ARM64.
- **Linux** packages are built in a container with the system libraries of the target, because a
  program does not run on an older glibc than the one it was built with. Libraries that winit
  opens at run time are included.

## Not included, and why

| Idea | Reason |
|---|---|
| Practicing a passage | Needs its own scoring for every repetition |
| Chinese characters on the keyboard for gamepads | Need a dictionary |
| Vibration of gamepads | Costs a second thread that wakes up all the time |
| Saving a delay based on agreement with the chart | A late singer looks like a late microphone. Live compensation uses the loudspeaker signal and leaves the saved value intact |
| Preventing display sleep on Linux | Needs another dependency, and every desktop has its own way |

## Credits

The author of Dracanto also wrote the mod named below and developed Vocaluxe. Both projects have
other contributors too, so Dracanto took over rules and one sound, not code.

- **Challenge and Teams.** The rules, the game modes and the handicap follow the Challenge and the
  party modes of the *UltraStar Deluxe Challenge, Medley & Duet Mod r9.22* by brunzel(chen):
  [Challenge](https://github.com/UltraStar-Deluxe/legacy-sourceforge-svn-mirror/blob/883cae94532aad800827cf34746d615ad1eccc4f/Game/Code/Classes/UPartyM2.pas),
  [options](https://github.com/UltraStar-Deluxe/legacy-sourceforge-svn-mirror/blob/883cae94532aad800827cf34746d615ad1eccc4f/Game/Code/Screens/UScreenPartyOptionsM2.pas),
  [song choice](https://github.com/UltraStar-Deluxe/legacy-sourceforge-svn-mirror/blob/883cae94532aad800827cf34746d615ad1eccc4f/Game/Code/Screens/UScreenSong.pas).
  The schedule of the duels is a different one.
- **Medley.** The way an excerpt rises follows the same mod, and the applause is its file.
- **Song editor.** Commands, keys and what they do to the notes follow the editor of the same mod:
  [edit screen](https://github.com/UltraStar-Deluxe/legacy-sourceforge-svn-mirror/blob/883cae94532aad800827cf34746d615ad1eccc4f/Game/Code/Screens/UScreenEditSub.pas).
- **Scoring.** The distribution of the points, the curve of the line bonus and the tolerances
  follow `UpdatePoints` in
  [CGame.cs](https://github.com/Vocaluxe/Vocaluxe/blob/develop/Vocaluxe/Base/CGame.cs) of
  Vocaluxe. The code is written for Dracanto: it decides beats one by one from timed samples.
- **Ideas.** [UltraStar Deluxe](https://github.com/UltraStar-Deluxe/USDX) and
  [Vocaluxe](https://github.com/Vocaluxe/Vocaluxe) were the references for what singers expect:
  the behavior of the two games, their themes and the wishes of their users.

---

*This text was written with AI. See [Made with AI](../README.md#made-with-ai).*
