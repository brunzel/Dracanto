# UltraStar Format – Specification

**Version:** 1.1.0 · **Last update:** 21 Nov 2023 · Source: [usdx.eu/format](https://usdx.eu/format/#source)

Sections 1 to 7 are adapted from the specification of the
[UltraStar format project](https://github.com/UltraStar-Deluxe/format), © 2023 UltraStar Karaoke,
under the [MIT License](../packaging/licenses/UltraStar-format-MIT.txt).

The UltraStar format is an open, community-driven text format (`.txt`) for karaoke songs, used by numerous games/editors (UltraStar Deluxe, UltraStar World Party, Vocaluxe, Performous, UltraStar Play, Yass, Karedi). The goal of the FORMAT project is to unite the various communities, define tags consistently, and version the format.

---

## 1. Encoding & File

- **Encoding:** UTF-8 **without BOM** (important for correct display of special characters across all languages).
- **File container:** plain **TXT** file (deliberately not XML etc., for simplicity for non-coders).
- **Empty lines** are ignored (including lines that consist only of whitespace).

---

## 2. Mandatory Attributes

| Tag | Meaning | Example |
|---|---|---|
| `#VERSION` *(new)* | Semantic-versioning number of the file, helps apps recognize how up to date the file is. Should be set automatically by editors/tools. | `#VERSION:1.1.0` |
| `#TITLE` | Song title, shown in the song selection screen. | `#TITLE:Song Title` |
| `#ARTIST` | Artist/performer of the song. | `#ARTIST:Artist` |
| `#MP3` *(deprecated, removed in 2025)* | Filename of the audio file, must be in the same folder as the TXT file. Supports at least MP3 (CBR), WAV, OGG. Replaced by `#AUDIO`. | `#MP3:Artist - Title.mp3` |
| `#AUDIO` *(new, successor of #MP3)* | Audio file containing the full mix (vocals + instrumental). | `#AUDIO:Artist - Title.mp3` |
| `#BPM` | Speed in UltraStar beats per minute. This is not the real beat per minute of the song. It is just used inside the program for this specific song. Internally it will be multiplied with 4 for the calculations. | `#BPM:400` |

**App support (status):** `VERSION` and `AUDIO` are to be supported starting 2024 (except UltraStar World Party: declined). `TITLE`, `ARTIST`, `MP3`, `BPM` are already supported by all listed apps.

---

## 3. Note Lines (Notes)

Each note line has the format:

```
NoteType StartBeat Length Pitch Text
```
Example: `: 10 10 10 Text`

- **StartBeat/Length:** beat numbers, calculated taking `BPM`, `GAP`, and `RELATIVE` into account.
- **Pitch:** a number, where `0` = note C4 = MIDI note 60.
- **Text:** the part of the lyrics sung on this note.

### Special Lines
- **End of phrase:** `- StartBeat` – marks the end of a line/phrase.
- **End of file:** `E` – marks the end of the file.
- **Player delimiter:** `P1` / `P2` – separates note sections for player 1 or player 2 (duet).
  `P3` is a common extension for notes that both sing. [Section 8](#8-what-dracanto-does-differently)
  says how Dracanto reads duets.

### NoteTypes

Dracanto preserves word boundaries authored either as an extra space before a
syllable or as trailing whitespace after the previous syllable. One whitespace
character after Pitch is the syntax separator. Syllables without an authored
boundary remain joined; gaps in note timing do not imply spaces. Boundaries
survive intervening `~` continuation notes, and mixed leading/trailing styles
produce a single separating space.

A `~` lyric continues the previous syllable. It
still has its own authored pitch and duration on the note sheet, and scoring
follows its NoteType. While singing, the tilde stands directly behind the syllable;
**Show tildes in the lyrics** turns that off, and then the time of the note belongs
to the syllable. The same holds for a `~` attached to letters (`~oh`, `lo~`). Search,
preview and phones never show tildes. At BPM 120, for example, a Length of 8 lasts 1000 ms
(`8 × 60000 / (120 × 4)`), regardless of the lyric marker.

| Symbol | Name | Meaning |
|---|---|---|
| `:` | Normal | Standard note. |
| `*` | Golden | Gives double the points of a normal note. |
| `F` | Freestyle | **Not** scored. |
| `R` | Rap | Rap note (treated as Freestyle in Vocaluxe). |
| `G` | Rap Golden | Golden rap note, double the points of a rap note (treated as Freestyle in Vocaluxe). |

**App support:** `Normal` and `Freestyle` supported by all; `Golden` by nearly all (unclear for Performous); `Rap`/`Rap Golden` mostly supported, treated as Freestyle in Vocaluxe; `P1`/`P2` supported by all.

---

## 4. Optional Attributes

| Tag | Meaning | Example |
|---|---|---|
| `#GAP` | Delay (ms) before the vocals start, so the first word starts at 0. | `#GAP:12345` |
| `#COVER` | Cover image, filename ending in `[CO].jpg`, square aspect ratio, max. 1920×1920px. | `#COVER:Artist - Title [CO].jpg` |
| `#BACKGROUND` | Background image, filename ending in `[BG].jpg`, shown when no video is available. | `#BACKGROUND:Artist - Title [BG].jpg` |
| `#VIDEO` | Music video file (e.g. MP4, AVI); audio track is generally not played (exception: no audio file present). | `#VIDEO:Artist - Title.mp4` |
| `#VIDEOGAP` | Delay (seconds) between video start and song start, for synchronization. | `#VIDEOGAP:12345` |
| `#VOCALS` *(new)* | Audio file containing only vocals (a cappella), e.g. for adjusting the singer's volume; requires `#INSTRUMENTAL`. Filename with `[VOC]`. | `#VOCALS:Artist - Title [VOC].mp3` |
| `#INSTRUMENTAL` *(new)* | Audio file containing only instruments (no vocals), for true karaoke. Filename with `[INSTR]`. | `#INSTRUMENTAL:Artist - Title [INSTR].mp3` |
| `#GENRE` | Genre(s) of the song, comma-separated for multiple values. | `#GENRE:Pop, Rock, Punkfunk` |
| `#TAGS` *(new)* | Free-form keywords for categorization (e.g. Party, Christmas), comma-separated. | `#TAGS:Love Songs, Movie, 80s` |
| `#EDITION` | Membership in a curated list/series (e.g. SingStar, GuitarHero, Rockband), comma-separated for multiple values. | `#EDITION:SingStar Rocks! [DE]` |
| `#CREATOR` | Creator(s) of the TXT file, comma-separated for multiple people. | `#CREATOR:dagegg, bohning, roller girl` |
| `#LANGUAGE` | Language(s) of the song, in **English** language names (e.g. "French", not "Français"), comma-separated. | `#LANGUAGE:English, French` |
| `#YEAR` | Release year (four digits). | `#YEAR:2022` |
| `#START` | Start time (seconds) from the beginning of the audio file, to skip silence/intro. | `#START:1.5` |
| `#END` | End time (milliseconds) from the beginning of the audio file, to stop playback before silence/outro (simple rule: seconds + "000"). | `#END:678000` |
| `#PREVIEWSTART` | Start time (seconds) for the preview played while browsing songs. | `#PREVIEWSTART:12,34` |
| `#MEDLEYSTARTBEAT` | Start beat of a medley section (requires `MEDLEYENDBEAT`). | `#MEDLEYSTARTBEAT:10` |
| `#MEDLEYENDBEAT` | End beat of a medley section (requires `MEDLEYSTARTBEAT`). | `#MEDLEYENDBEAT:20` |
| `#CALCMEDLEY` | `on`/`off` – enable/disable automatic medley calculation based on note data. | `#CALCMEDLEY:on` |
| `#P1` / `#P2` | Names of the singers for a duet song. | `#P1:John` |
| `#PROVIDEDBY` *(new)* | Source/URL the TXT file originated from (for traceability of quality). | `#PROVIDEDBY:https://usdb.animux.de` |
| `#COMMENT` | Free-text comment for song creators, not shown in-game, no fixed definition. | `#COMMENT:made with Karedi and YASS Editor` |

**App support (brief):** Most optional attributes are already widely supported; `VOCALS`, `INSTRUMENTAL`, `TAGS`, `PROVIDEDBY` are new tags planned for support starting 2024 (except UltraStar World Party: declined). `CALCMEDLEY`, `MEDLEYSTARTBEAT/ENDBEAT`, and `P1/P2` are not supported by all apps (e.g. UltraStar Play lacks medley support, World Party lacks P1/P2/CALCMEDLEY).

---

## 5. Deprecated Attributes (do not use anymore)

| Tag | Reason |
|---|---|
| `#RESOLUTION` | Only affects the editor's grid view, nothing to do with singing. |
| `#NOTESGAP` | Unclear origin/purpose, should not be used. |
| `#RELATIVE` | Indicates whether note timings are relative (`yes`) instead of absolute. If absent, absolute timing is assumed. Relative timing makes editing easier (inserting a pause without adjusting all following timestamps), but is considered legacy. Beats then count from the start of their line; a phrase end `- a b` closes the line at `a` and moves the start of the next one on by `b` (by `a` if `b` is missing). |
| `#DUETSINGERP1` / `#DUETSINGERP2` | Duplicate of `#P1` / `#P2` – use those instead. |
| `#ENCODING` | Not needed, since UTF-8 without BOM is mandatory by default. Files that are not UTF-8 are read as CP1252, or as CP1250 if this tag says so. |
| `#AUTHOR` | Duplicate of `#CREATOR`. |
| `#PREVIEW` | Duplicate of `#PREVIEWSTART`. |
| `#ALBUM`, `#SOURCE`, `#YOUTUBE`, `#LENGTH`, `#FIXER` | Not necessary; should be removed/updated from files. |

---

## 6. Source Code References (parsers of the individual programs)

To understand exactly how each software interprets the song files:

- **USDX:** [USong.pas](https://github.com/UltraStar-Deluxe/USDX/blob/master/src/base/USong.pas#L1246)
- **US World Party:** [USong.pas](https://github.com/ultrastares/ultrastar-worldparty/blob/master/src/base/USong.pas#L649)
- **Vocaluxe:** [CSongLoader.cs](https://github.com/Vocaluxe/Vocaluxe/blob/develop/VocaluxeLib/Songs/CSongLoader.cs#L135)
- **Yass:** [YassSong.java](https://github.com/SarutaSan72/Yass/blob/master/src/yass/YassSong.java), [YassNote.java](https://github.com/SarutaSan72/Yass/blob/master/src/yass/renderer/YassNote.java), [YassSongList.java](https://github.com/SarutaSan72/Yass/blob/master/src/yass/YassSongList.java#L3260)
- **UltraStar Play:** [SongMetaBuilder.cs](https://github.com/UltraStar-Deluxe/Play/blob/master/UltraStar%20Play/Packages/playshared/Runtime/Song/Builder/SongMetaBuilder.cs#L11)
- **Performous:** [song.cc](https://github.com/performous/performous/blob/master/game/song.cc)

---

## 7. Project & Community

The FORMAT project is a collaboration effort within the open-source karaoke scene (backed by, among others, UltraStar Deluxe, Karedi, USDB.animux, UltraStar Manager, UltraSinger, Melody Mania, USDB Syncer, Performous, Yass reloaded, UltraStar Play, My Little Karaoke, Vocaluxe). Contribute via [GitHub](https://github.com/UltraStar-Deluxe/format) or [Discord](https://discord.gg/tNEXZw2QJX).

---

## 8. What Dracanto Does Differently

- A byte order mark at the start of the file is accepted.
- A folder can hold a solo chart and a duet chart (`P1` / `P2`) of the same song. The library
  shows both. With the setting **All versions of a song**, it shows every chart of the folder that
  differs in notes, music or video.
- `#MEDLEYSTARTBEAT` and `#MEDLEYENDBEAT` name the excerpt for a medley. Without usable tags the game
  chooses one, unless the setting **Only songs with medley tags** is on.
- `#GENRE`, `#YEAR`, `#LANGUAGE` and `#EDITION` can sort the song selection into groups. A song with
  several genres is in each of these groups.
- `#MP3`, `#RELATIVE` and `#DUETSINGERP1` / `#DUETSINGERP2` still work. The other
  deprecated tags are skipped with a warning; `#ENCODING` only selects CP1250.
- The stage accepts `#INSTRUMENTAL` alone or with `#VOCALS`. As an extension a lone vocal track
  can also be subtracted from the master. Tracks must share the same start, and their duration
  must match within 1.5 seconds. Use one file format for all of them: an MP3 starts with the short delay of its
  encoder, other formats do not. `#AUDIO` takes priority over `#MP3` in either order. The
  original is still required. Automated separation never changes a song file.

One thing is the same on purpose: `#GAP` counts from the zero of the audio file's own time stamps.
An MP3 therefore starts with the short delay of its encoder, as in UltraStar Deluxe. The table in
[ARCHITECTURE.md](ARCHITECTURE.md#audio) lists all formats.

### How duets are read

- `P1` and `P2` start a section of the first or the second part. `P 1` with a space or a tab
  is the older spelling. A part may come in several sections. With `#RELATIVE`, each of them
  goes on where the last one of the same part ended.
- The sections may stand in any order, for example all of `P1`, then `P2`, then `P3`. Dracanto
  sorts the phrases of each part by time. Charts without sections keep the order of the file,
  because stored scores depend on it.
- `P3` stands for both parts: its notes and phrase ends belong to each of them. With
  `#RELATIVE`, each part counts them from its own place.
- Notes before the first marker belong to the first part.
- A marker also ends the phrase before it. A phrase of a duet without a phrase end of its own
  ends with its last note.
- **Notes in one part only:** the chart is a solo song, whatever its markers say.
- **More than two voices:** `P4` and higher, or a tag `#P3` or higher with a name, announce a
  third voice. Dracanto cannot sing such a chart and leaves it out of the library. The notes
  of the third voice never end up in another part. With a third singer, `P3` means that singer.
- `#P1` and `#P2` win over `#DUETSINGERP1` and `#DUETSINGERP2`, whatever their order. An empty
  tag names nobody, so the older one counts then.

### What the song editor keeps

The game reads a chart once and needs only what it plays. The editor writes the file again, so it
works on a document of its own (`ChartDoc` in `rsing-format`). A chart that nobody edits keeps
every byte, except for `#RELATIVE` and `P3` as described below. After an edit, only the lines that
say something new are written anew, in the usual form `: start length pitch text`.

- **Kept:** the order and spelling of all tags, also unknown, empty, repeated and damaged ones;
  blank lines; lines that the game skips, such as `B` (change of tempo); rap notes; spaces inside
  and around the lyrics; a phrase end behind the last line; the sections of a duet; everything
  behind `E`, or a missing `E`; the line ending of every line; a byte order mark; and the encoding.
- **Encoding:** if a new text does not fit into CP1252 or CP1250, the file becomes UTF-8 without
  byte order mark, and an `#ENCODING` tag that names another encoding is left out.
- **Numbers:** a changed tag keeps its decimal comma, also after a whole number in between. The
  document reads `#GAP` with its fraction, which the game cuts off.
- **`#RELATIVE`:** all beats are absolute in the document. Saving writes absolute beats without the
  tag, or on request `#RELATIVE:yes` with phrase ends `- a a`. That is only possible for solo songs
  and leaves out the medley tags, as in the editor of the UltraStar Deluxe Challenge, Medley & Duet
  Mod. That program understands no other value, so `true`, `1` and `on` become `yes` there. A
  `#RELATIVE:yes` that a later tag takes back before the first note goes with the first edit.
- **`P3`** becomes a copy of the notes in each part. The file then has one section `P1` and one
  section `P2`. The same happens with the first edit if sections are not in time order.
- **Note lines** are read as the game reads them. Any whitespace may stand between the fields, but
  the type needs some behind it: `:0 1 2` is no note. One whitespace character after the pitch
  separates the text, all others belong to it. An unreadable pitch is 0.
- **Refused** with the number of the line: beats with a fraction, a start or length that is no
  number, and more than two voices. The editor moves whole beats, and it does not guess.

---

*This text was written with AI. See [Made with AI](../README.md#made-with-ai).*
