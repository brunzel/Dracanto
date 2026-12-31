# Song editor

The editor corrects the notes and the lyrics of a song. Choose the song in the song
selection and press `Ctrl+E` (`Cmd+E` on a Mac) or choose **edit** at the bottom of the screen.
With a controller, choose **Song menu → Edit song**. You cannot edit songs from the Medley or Challenge lists.

It works like the editor of the *UltraStar Deluxe Challenge, Medley & Duet Mod*, with the
same keys. `F1` or `Tab` shows the commands, keyboard shortcuts and controller buttons.
The View or Share/Create symbol marks commands in **Actions and help**.

In the [song menu](song-selection.md#the-song-menu), it is **Edit song**. You can edit while the music is
still loading, and also if it cannot be played.

## What you see

- **At the top:** the song with BPM, GAP and VideoGap, and the numbers of the selected note.
  **Line break** is the beat at which its line appears. A bar shows what you sing. The sign
  **Not saved** shows that there are unsaved changes.
- **In the middle:** the notes of the current line. Golden notes have a star, freestyle
  notes are a slim outline, and rap notes are cut into blocks. A note without a length is a
  slim, high mark. Each note has its name on or above it (C, C#, D …); the octave stands at
  the left edge. Flags show the start of the preview and the medley.
- **Below:** a bar with all lines of the song, and the syllables of the line. On the bar an
  arrow shows where the preview starts, and two square brackets show where the medley begins
  and ends. A mark that is missing is not set.
- **At the bottom:** buttons with their keys, and messages.

![The song editor with the notes of a line and the tools around them](pictures/editor.jpg)

## With a controller

Open **Edit song** in the song menu. **View** on Xbox or **Share/Create** on PlayStation opens
the list of actions. Pick a command and confirm. The buttons shown in the editor follow your
[controller settings](gamepad.md).

| Xbox | PlayStation | Effect |
|---|---|---|
| D-pad, left stick | D-pad, left stick | move between notes and lines |
| A | Cross | play the note |
| X | Square | play the line |
| LT, RT | L2, R2 | lower or raise the pitch, or adjust VideoGap while watching the video |
| LB, RB | L1, R1 | undo, redo |
| Press either stick | Press either stick | type the syllable |
| Y | Triangle | open **Commands and keys** |
| Menu | Options | save |
| B | Circle | cancel or leave |

For the tempo, choose **Type the BPM** from the actions. **Menu** or **Options** finishes typing.
Back hides the keyboard. Press a stick to keep typing, confirm to accept the text or number,
or go back again to cancel the change.

In **Commands and keys**, confirm to run the selected command. To change its keyboard shortcut,
choose **Change** or **Add**. Left and right select a key, up and down jump ten keys.
The signs at the top show how to toggle Shift, Ctrl and Alt. Confirm the combination to assign it.
Changing a keyboard shortcut leaves the controller buttons as they are.

## Move around

`←` and `→` go to the next note, `↑` and `↓` to the next line. Hold a key to go on. You can
also click a note, a syllable or a line of the bar, and the wheel changes the line. A double
click on a syllable lets you type.

## Drag notes

Hold a note with the mouse and move it sideways, or up and down to change its pitch. Take it
at its left or right end to move only this end. The first direction counts, and the note goes
by whole beats and semitones.

- `Esc` or a right-click puts the note back as long as you hold it. Later, `Ctrl+Z` takes
  back the whole drag.
- The ends of a short note are easier to take when it is selected: click it first.
- At the edge of the screen, the note goes on by itself.

## Listen

`P` plays the current line from its first note, with a click where each note begins. The space
bar or a double click plays only the selected note. With `Shift` you hear the notes as a
[piano](settings.md#notes-in-the-editor) instead of the song, with `Ctrl+Shift` both. `Alt+P`
plays from this line to the end of the song, and `Alt+J` plays the medley.

A white line shows where the song is, and the cursor goes along:

- Marks such as `G` for golden go to the note that you hear, and the song goes on.
- The first `←` or `→` only stops. In the line where you started, the cursor goes back to its
  note. In another line it stays at the note that you heard last.
- `↑` and `↓` stop as well and change the line at once.

The song starts at half volume. `Page Up` and `Page Down` change it; clicks and tones stay as
loud as they are. The [picture offset](settings.md#picture-offset) moves only the picture here: every key means the
note that you hear.

## Fit the video to the song

`V` plays the song from this line on and shows the video at the top right. `Shift+V` adds the
clicks. Another `V` starts again from the line where you pressed it first.

- `8` and `7` change the VideoGap by 10 ms while you watch, with `Shift` by 100 ms and with
  `Ctrl` by a whole second. If the lips move too late, press `8`; if they move too early,
  press `7`.
- `N` closes the video, and the song goes on.

## Sing the notes in

The editor listens to the microphone of player 1 as long as the song is open. It does not use phones. The bar at the
top right shows the pitch that you sing, with its number and its name. The small marks below the
bar are the selected note in every octave, so you see how far away you are.

- `N` gives the selected note the last pitch that you sang. The octave does not matter: the note
  takes the one nearest to its old pitch.
- `Shift+N` plays the line and records your voice, `Alt+N` does this from here to the end of the
  song. Your voice appears as a track behind the notes. It changes no notes and stays until the
  next recording.
- At the end of the line the song plays on for a moment, because your voice arrives later than the song.
- Every key ends the recording, except `Shift`, `Ctrl` and `Alt` alone, the full-screen key,
  and `F12` or `Print Screen` for a picture.

> Wear headphones for this. Otherwise the microphone hears the song from the loudspeakers. If you
> have none, turn the song down with `Page Down` and raise the
> [noise gate](settings.md#noise-gate). Some Bluetooth headphones sound worse while their own microphone is
> in use. Then choose another microphone for player 1.

If the track is always a bit too late, raise the [mic delay](microphones.md#three-values-below-the-channel) of this microphone.
If the microphone is [muted or not working](microphones.md#messages-about-microphones), a message stands in place of the bar.

## Type lyrics

`F4` lets you type the text of the selected note; `F4` or `Enter` ends this. A space before or
after a syllable separates words. Dots show the spaces while you type.

## Duets

A duet shows both parts, part 1 at the top and part 2 at the bottom. The keys work in the
bright part. `Shift+↑` and `Shift+↓` change the part, and so does a click into the other one.
Clicks and tones come from the bright part only. What belongs to the whole song, such as BPM and
GAP, changes for both.

- `Ctrl+Shift+D` makes a duet out of a song. Both parts sing the same at first. Then change
  them, or delete lines in one of them. As a duet, the song no longer appears in contests and
  Medley.
- `Ctrl+Shift+D` in a duet makes a normal song again. Only part 1 stays. `Ctrl+Z` brings part 2
  back.
- Records from before a song became a duet belong to part 1. When you save a duet as a normal
  song, it keeps the records of part 1.
- Normally, Dracanto uses one normal song and one duet from each folder. If the folder has
  another duet already, the editor says which one the song list will show. To keep both, move
  one of them into a folder of its own, or switch on
  [All versions of a song](settings.md#all-versions-of-a-song).

<!-- id: SaveAndLeave -->
## Save and leave

`S` saves the song. The editor writes only the lines that you changed.

- The first save keeps the file from before as `Artist - Title.txt.bak`. This copy is never
  overwritten. To go back to it, delete the `.txt` file and remove `.bak` from the name of the
  copy.
- If the song has mistakes, such as a note that lasts into the next one, it is saved all the
  same. The message says how many there are and where the first one is.
- If another program has changed the file in the meantime, the editor asks before it overwrites
  it.
- If the file or its folder is write-protected, the editor says so when you open the song.
- Records, results and the favorite mark move to the changed song. If another copy of the old
  song is in your library, the results stay with that copy. The same happens when you change the file
  with another program: the game notices it the next time it reads your songs, as long as the file keeps
  its name, and the song its title or its artist.

`Esc` or a right-click asks whether you want to leave. Changes that you have not saved are not
lost: the editor offers them the next time you open the song, and `Ctrl+Y` brings them back. This
also works after a crash; at most the last five seconds are missing. New
unsaved changes of a song replace older ones. If you save or take back the new ones, the older ones are offered
again, until you have brought them back once.

<!-- id: Midi -->
## Songs from MIDI files

A MIDI file with a melody can become a song. Choose **Song from a MIDI file** in the song menu or press
`Ctrl+M` in the song selection. Use `Ctrl+M` on a Mac too, because macOS reserves `Cmd+M`. You can also
drop a file with the ending `.mid`, `.midi` or `.kar` on the window.

1. **Choose the file.** The arrow keys move, `Enter` opens a file or a folder, `Backspace` goes to the folder
   above. Above the topmost folder you find your own folders and the disks.
2. **Check artist and title.** You can change both. A song needs both.
3. **Mark the tracks.** In the column **Notes**, mark the one with the melody, and under **Sung lyrics** the one with
   the words. The game marks what fits best. **Play** lets you hear a single track, **Play the melody** what the song
   will have.
4. **Save as a song** writes the text file beside the MIDI file. It never replaces a file.

On a controller, **X** or **Square** goes up one folder. The triggers turn pages and the shoulder
buttons jump to the beginning or end. To type, select the artist or title and confirm or press a stick.

The song still needs a recording in the same folder, with the name of the MIDI file, for example as MP3. If it is
there and the folder is in your song folder, the song is in the song list at once. Then open it here and set the
GAP, because the MIDI file does not say when the recording begins.

If the folder has more than one normal song now, the page says which one the song list will show from the next start
on. With [All versions of a song](settings.md#all-versions-of-a-song) it shows all of them.

A singer can only sing one note at a time: of a chord, the highest one stays. The page reads MIDI files of the formats
0 and 1, up to 16 MB.

<!-- id: ChartCheck -->
## Check a song file

**Check song file** in the song menu (`F8`) looks for mistakes in the notes of the selected song. It changes nothing.

- **Quality** is a value from 0 to 100 %. It comes from five others: **No mistakes in the notes**, **Fine beats
  (BPM)**, **Rests between notes**, **No jumps without a rest** and **Best results so far**. Fine beats weigh most.
- **On the right** are the numbers of the song: BPM, lines, notes, golden notes, notes without a rest, and jumps.
- **Below them** stands every mistake with its place, also files that are missing, tags that are missing, and tags
  that the game does not know.

`↑` `↓` and `Page Up` `Page Down` scroll. `Enter` opens the song in the editor, and `Esc` leads back to the song
list. On a controller, use the triggers to turn pages and confirm to edit. The editor is unavailable
while you put together a medley.

## All keys

These are the usual keys. They are places on a US keyboard: on other keyboards, use the key in
the same place. Only undo and redo go by the letters `Z` and `Y`. On a Mac, `Cmd` works like
`Ctrl`, except where the system needs it. On a keyboard without `Delete`, use `Backspace`.

| Key | Effect |
|---|---|
| `F1` or `Tab` | show the commands and their keys |
| `←` `→` | previous or next note |
| `↑` `↓` | previous or next line |
| `S` | save |
| `Shift+S` | save with `#RELATIVE` |
| `R` | load the song from the file again |
| `Ctrl+Z`, `Ctrl+Y` | undo, redo |
| `Esc` | leave |

### Keys for listening

| Key | Effect |
|---|---|
| `Space` | play the note |
| `P` | play the line, with a click on every note |
| `Alt+P` | play from this line to the end of the song |
| the same with `Shift` | tones instead of the song |
| the same with `Ctrl+Shift` | the song and tones |
| `V`, `Shift+V` | play with the video, with the video and clicks |
| `Alt+J` | play the medley |
| `Shift+N`, `Alt+N` | play the line or the rest of the song and record your voice |
| `Page Up` `Page Down` | volume of the song |
| `←` `→` | stop |

### Keys for notes

| Key | Effect |
|---|---|
| `Ctrl+↑` `Ctrl+↓` | pitch of the note |
| `N` | give the note the pitch that you sang last |
| `Ctrl+Page Up` `Ctrl+Page Down` | pitch of the line, with `Shift` a whole octave |
| `Ctrl+Alt+Page Up` `Ctrl+Alt+Page Down` | pitch of the whole part, with `Shift` a whole octave; also `+` and `-` of the number pad |
| `Shift+←` `Shift+→` | move the note |
| `Ctrl+←` `Ctrl+→` | move the start of the note |
| `Alt+←` `Alt+→` | move the end of the note |
| the key left of `1` | make the note longer |
| `Ctrl+Alt+Shift+←` `Ctrl+Alt+Shift+→` | move all notes from here on |
| `G`, `F` | golden note, freestyle note |
| `Ctrl+/` | split the note |
| `Ctrl+Delete`, `Shift+Delete` | delete the note, the line |

### Keys for lyrics and lines

| Key | Effect |
|---|---|
| `F4` | type the text |
| `.` | move the text from here on to the next notes of the line |
| `/` | start a new line here |
| `Shift+/` | join the line with the next one |
| `T` | recalculate all line breaks |
| `C`, `Shift+C` | capital letters at the start of lines, remove unnecessary spaces |
| `Ctrl+C` | mark the line for pasting |
| `Ctrl+V` | paste its text |
| `Ctrl+Alt+V` | paste its notes |
| `Ctrl+Shift+V` | paste both |
| `Ctrl+Shift+4` `Ctrl+Shift+5` | paste 4 or 5 lines over the lines from here on |
| `Ctrl+Alt+Shift+4` `Ctrl+Alt+Shift+5` | the same, but over this line and new lines behind it |

### Song

| Key | Effect |
|---|---|
| `F5` | type the BPM; the notes keep their time; a click on the BPM does the same |
| `=` `-` | BPM 0.05 up or down, with `Shift` 1, with `Ctrl` 0.01 |
| `Shift+M`, `Shift+D` | double or halve the BPM; the notes keep their time |
| `0` `9` | GAP 10 ms up or down, with `Shift` 1000 ms |
| `8` `7` | VideoGap 10 ms up or down, with `Shift` 100 ms, with `Ctrl` 1000 ms |
| `K`, `Shift+K` | set or remove the start of the preview, go there |
| `A`, `Shift+A` | set or remove the start and the end of the medley |
| `J`, `Shift+J` | go to the start or the end of the medley |

### Keys for duets

| Key | Effect |
|---|---|
| `Ctrl+Shift+D` | make a duet, or a normal song out of a duet |
| `Shift+↑` `Shift+↓` | go to part 1, part 2 |
| `Ctrl+Shift+↑` `Ctrl+Shift+↓` | copy the line to part 1, part 2 |
| `Ctrl+Alt+Shift+↑` `Ctrl+Alt+Shift+↓` | move the line to part 1, part 2 |

## Your own keys

Press `F1` or `Tab` in the editor and choose a command. Every change is saved at once.

| Key | Effect |
|---|---|
| `↑` `↓`, `Page Up` `Page Down`, `Home` `End` | choose a command |
| `F2` | press new keys for it, instead of the old ones |
| `Shift+F2` | press more keys for it; the old ones stay |
| `Delete` | remove its keys; without this key, click **Remove**, because `Backspace` closes the list |
| `F9`, `Shift+F9` | give this command or all commands the usual keys again |
| `F1`, `Tab` or `Esc` | close the list |

- **Keys that are taken:** the list names the other command. `Enter` takes the keys away from
  it, `Esc` leaves everything as it is.
- **Keys that cannot be changed:** `Tab` always opens the list, `Esc` always leaves, `F12`
  always saves a picture of the screen, and the full-screen key stays what it is.
- **The command that opens the editor** needs at least one key, and it cannot have one that the song
  selection uses.
- **Nothing happens when you press the new keys?** Your system uses them itself. Choose others,
  or change the shortcut in the settings of your system. On Linux with GNOME, `Ctrl+Alt+Shift` with an arrow
  often moves the window to another workspace. macOS keeps some combinations of `Ctrl` and an arrow; `Cmd`
  works there.
- **Signs in the list:** a dot stands before a command whose keys you have changed. Keys that are crossed out
  do something else on your keyboard.
- **On Linux,** the game learns what is printed on a key when you press it. Until then, the list names the key
  as on a US keyboard.

---

*This page was written with AI. See [Made with AI](about.md#made-with-ai).*
