# Song selection

![The song selection with covers in the middle, groups at the top left and the search at the top right](pictures/song-selection.jpg)

1. **Groups** of songs. `↑` and `↓` change the group.
2. **Search.** Just type, no click is needed.
3. **Order** of the songs in a group. `F6` changes it.
4. **The selected song.** `Enter` starts it, `F3` marks it as a favorite, and `F5` puts it into a
   [playlist](playlists.md).
5. **About the song:** year, language, genres and length. After it was sung, the record
   with its holder and the best result of the first singer are on the right. You can have
   [other results](settings.md#best-results-of-a-song) there. A click on them opens
   [the ranking](#the-ranking).
6. **Difficulty** of the song itself, one to five marks. The game estimates it from the
   range, the number of different tones, the leaps and the speed. For rap only the speed counts.
   You can [hide it](settings.md#show-difficulty) in the settings.

## Browse

- `←` and `→` go through the covers. Hold the key to go faster.
- `Shift+←` and `Shift+→` jump to the previous or next letter, `Home` and `End` to
  the first or last song.
- `Tab` picks a random song of the group. Every song comes once before one repeats.
  `Shift+Tab` picks one from all groups.
- A preview plays when you stay on a song. `Page Up` and `Page Down` change its volume.
- With [Shuffle](settings.md#shuffle), the song selection goes on by itself.
- `F2` sings a [medley of 5 random songs](medley.md#from-the-song-selection) of the group or the search.
- `F7` only [plays songs](#playback-without-singing), without singing.
- In [Karaoke](karaoke.md) you choose songs in the same way. Results and medleys are missing there.
- A sign with two people on the cover marks a [duet](duets.md). It shows the record of
  each part.

## Search

Type a part of a title, an artist or the lyrics. The search looks in all groups.
Accents and apostrophes do not matter. You can also type several words from the title and the
artist, in any order. The number of hits is beside your text. If a song was found by its
lyrics, the line appears below the cover. `Esc` clears the search.

<!-- id: SongMenu -->
## The song menu

`F8` opens a menu for the selected song. It shows only what is possible.

![The song menu with everything that can be done with the selected song](pictures/song-menu.jpg)

| Entry | What it does |
|---|---|
| **Sing** | starts the song, like `Enter` |
| **Sing together** | first choose who sings, then this song starts |
| **Medley with this song** | begins a list for a [medley](medley.md) with this song, like `F9` |
| **Medley of 5 random songs** | sings [five songs of the group](medley.md#from-the-song-selection) at once, like `F2` |
| **Medley from this group** | sings up to 90 songs of the group in random order, a playlist in its own order |
| **Playlists** | shows all [playlists](playlists.md), like `Shift+F5` |
| **Add to favorites** | marks the song, like `F3` |
| **Ranking** | shows [everybody who sang the song](#the-ranking) |
| **Random song from all groups** | goes to another song, like `Shift+Tab` |
| **Playback without singing** | [plays songs at random](#playback-without-singing), like `F7` |
| **Check song file** | [looks for mistakes](editor.md#check-a-song-file) in the notes |
| **Edit song** | opens the [song editor](editor.md) |

<!-- id: Ranking -->
## The ranking

It lists everybody who sang the song, each of them once with their best result and its date. Open
it with a click on the results beside the song, or in the song menu. `↑` and `↓` scroll, `←` and `→`
change the difficulty, in a duet also the part. First you see the difficulty of the first singer.

<!-- id: Playback -->
## Playback without singing

`F7` plays the selected song from beginning to end, and then the other songs of the group in random
order. Every song comes once before one repeats. The video fills the screen; a song without a video
shows its cover. The volume is that of the [song](settings.md#song-volume).

- `Tab` or `→` goes to another random song.
- `Page Up` and `Page Down` change the volume.
- `Enter` sings the song that is playing.
- `F7` or `Esc` goes back to the song selection.

The name of the song and the keys disappear over a video after a few seconds. Move the mouse to see
them again.

## Groups

These groups come first. Empty ones are hidden, and so are **New**, **Never sung** and
**Duets** as long as every song would be in them. **All songs** is only there if your library
has more than one group.

| Group | Contents |
|---|---|
| **Favorites** | the songs that you marked |
| **New** | songs whose text file changed within the last 30 days |
| **Never sung** | songs that nobody has finished |
| **Most sung** | your 50 most sung songs |
| **Duets** | songs with two parts |
| **All songs** | the whole library |

After them come your [playlists](playlists.md) and the groups of your library. `F4` changes what they stand for:

| Group by | Taken from |
|---|---|
| **Folder** | the folders of your library |
| **Genre**, **Language**, **Edition** | what the song says about itself. A song with two genres is in both groups. |
| **Decade** | its year |
| **Letter** | the first letter of the artist |
| **Medley** | where the [excerpt for a medley](medley.md#the-excerpts) comes from: **With marks**, **Found automatically** or **No medley part** |

Songs that do not say it are in the group **Unknown** at the end.

## Order

`F6` sorts the songs inside a group by artist, title, year, length or best result,
or puts them in a random order. **Most sung** and the playlists keep their own order.

## Edit a song

`Ctrl+E` opens the selected song in the [song editor](editor.md), on a Mac also
`Cmd+E`. `Ctrl+M` opens the page for songs [from MIDI files](editor.md#songs-from-midi-files).

---

*This page was written with AI. See [Made with AI](about.md#made-with-ai).*
