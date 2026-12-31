# Songs

Dracanto reads songs in the UltraStar format, which many karaoke games share. A song
is a text file with the notes and the lyrics, and a music file.

## The song library

The library is a folder on your disk. Where it is depends on your system:

| System | Folder |
|---|---|
| macOS, started from the Finder | `Dracanto` in your Music folder; the game creates it at the first start |
| Windows, Linux | `Songs` in the folder in which you start the game, otherwise `Songs` beside the program |

If the game finds no songs, the song selection shows the folder in which it looked.

## New songs

Songs that you add while the game runs appear when you press `Ctrl+R` (`Cmd+R` on a Mac) in the song selection.
**Read the songs again** in the [song menu](song-selection.md#the-song-menu) and in the settings does the same.
The list of now stays until the new one is there. Your song stays selected, and a list for a medley
keeps its songs. Then the game says how many songs there are and how many are new.

If a folder cannot be read, for example because its disk is not connected, its songs stay in the list and
the game names the folder. During a song or a contest, the new list waits for the end.

## Another folder

Your songs can also stay where they are. Open **Settings → Song selection → Song folders** and
add their folder. You can add several folders, also on other disks. The game searches them
together with the main folder and reads all songs again at once.

You can also name the main folder when you start the game:

- **Windows:** drag your library folder onto `Dracanto.exe`.
- **macOS and Linux:** start the game in a terminal and name the folder.

```sh
# macOS
RSING_SONGS=/path/to/songs open Dracanto.app

# Linux
./dracanto /path/to/songs
```

## A song folder

Every song has a folder of its own. It holds these files:

| File | Content |
|---|---|
| `Artist - Title.txt` | the notes and the lyrics, required |
| `Artist - Title.mp3` | the music, required; also OGG Vorbis, FLAC, WAV or M4A (AAC) |
| `Artist - Title.mp4` | a video, optional |
| `cover.jpg` | a cover, optional |

- The text file names the music, the video, the cover and the background. Upper and
  lower case do not matter.
- The first folder level becomes the group: a song in `Songs/Pop/Artist - Title` is
  in the group **Pop**. Songs that lie directly in the library are in
  **Uncategorized**. You can also [group by something else](song-selection.md#groups).
- One song per folder, and beside it the same song as a duet if you have one. With
  several text files of one kind, the game prefers the one that is named like the
  folder, otherwise the first that works. With
  [All versions of a song](settings.md#all-versions-of-a-song), it shows all of them.
- The game never changes your files by itself. Only the [song editor](editor.md)
  writes, and only when you save.
- You can also make a song [from a MIDI file](editor.md#songs-from-midi-files).

## Where to get songs

These two ways are safe:

1. **Songs whose authors allow it.** The project Performous offers songs with music
   and notes under Creative Commons and similar licenses at `performous.org/songs`.
   Most of them are free for non-commercial use only.
2. **Notes that you write yourself,** for music that you own or have made.

Music and lyrics belong to their authors. Singing in public may need a permission as
well.

## A song is missing

A song does not appear if its text file or its music has a mistake, or if it has more
than two voices. **Settings → Song selection → Skipped songs** names every file that is not in
the list, and the reason. More is under
[Troubleshooting](troubleshooting.md#one-song-is-missing).

![The list of skipped songs with the reason for each one](pictures/skipped-songs.jpg)

---

*This page was written with AI. See [Made with AI](about.md#made-with-ai).*
