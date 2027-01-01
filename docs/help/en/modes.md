# All modes

A mode is a rule for one round. For [Teams](party.md), 19 are selected at first, for a
[Challenge](challenge.md) none. Without modes, all rounds are normal duels.

There are 39 modes. They are drawn at the start, and every selected mode comes once
before one comes again. The name and the rule stand on the page of the round.

## Choose the modes

Open **Options → Choose modes** when you set up a contest. In **Settings → Party**,
the rows are **Modes of a Challenge** and **Modes for Teams**. Both have a
selection of their own, and the title of the page says which one you change.

![The page with all 39 modes in seven groups; 19 are selected for Teams](pictures/modes.jpg)

| Key | Effect |
|---|---|
| arrow keys, `Tab` | choose a mode |
| `Enter` or `Space` | switch the mode on or off |
| `Esc` | back |

- **Standard selection** switches on 19 modes: Duel, Blind, Unscored Battle, Blind in Lead,
  First to 5000, Blind to 5000, Unscored to 5000, Lead by 500, Lead by 1000, Pitch Perfect, Battle
  Lines, Music Off and the seven medleys.
- **Select all** switches on all 39.
- **Deselect all** switches all of them off. Then every round is a normal duel.

## Which modes can come

Modes that cannot be played are left out:

- **Team Singing** needs at least two people on one team. You can play it in
  [Teams](party.md), [League](challenge.md) and [Tic Tac Toe](party.md#tic-tac-toe).
- **Regulator** needs standings. It is unavailable in Tic Tac Toe and the Tournament.
- **The medleys** need five songs with a suitable excerpt. With
  [Only songs with medley tags](settings.md#only-songs-with-medley-tags), the song file has to name it.
  If there are fewer, the list shows the medleys in gray with a lock, and you cannot select them. What you had
  selected before counts again as soon as there are enough songs.
  If some of them turn out not to be playable and there is no other, the medley is shorter.
- **Joker Bonus** needs at least four jokers.

## Who wins

The rule of the mode decides. Several who fulfill it equally share the win. If nobody
fulfills it, nobody gets points. With **Settings → Party → Who wins a round →
Higher score**, the higher score always wins.

<!-- id: SongRecords -->
## Song records

You can set a song record in these twelve modes only.

- **Duel**, **Blind**, **Unscored Battle**, **Blind and unscored** and **Blind in Lead**
- **Secret 5000**, **At least 3500**, **At least 5000**, **At least 7500** and **Reach 7000**
- **Win by 500** and **Thousand Marks**

The [song statistics rules](statistics.md#how-it-counts) apply to all twelve.
In every other mode the round counts towards the contest and has no Top 8.
If a mode can end a song early, this applies even when you sing the whole song.

## Duel

| Mode | Rule |
|---|---|
| **Duel** | The highest score wins. |
| **Blind** | You see no notes. The highest score wins. |
| **Unscored Battle** | You see no scores until the end. The highest score wins. |
| **Blind and unscored** | You see neither notes nor scores. The highest score wins. |
| **Blind in Lead** | Moving ink covers most of the notes of whoever leads, and only theirs. The highest score wins. |

In **Blind in Lead** everybody has their own notes, whatever
[Note sheets](settings.md#note-sheets) says. The ink comes and goes at the end of a line. With equal scores
nobody has any. The lyrics stay for everybody.

## Goal

| Mode | Rule |
|---|---|
| **First to 5000** | Whoever has 5000 points first wins, and the song ends. |
| **Blind to 5000** | The same without notes. |
| **Unscored to 5000** | The same without scores. |
| **Secret 5000** | You see no scores and sing the whole song. Everybody with 5000 points or more wins. |
| **At least 3500** | The highest score wins, but only from 3500 points on. |
| **At least 5000** | The highest score wins, but only from 5000 points on. |
| **At least 7500** | The highest score wins, but only from 7500 points on. |
| **Reach 7000** | Everybody with 7000 points or more wins. |
| **At most 3000** | You see no notes. The highest score up to 3000 wins, and with more you lose. 0 points cannot win. |

## Lead

| Mode | Rule |
|---|---|
| **Lead by 500** | The song ends when somebody leads by 500 points. Otherwise the highest score wins. |
| **Lead by 1000** | The same with 1000 points. |
| **Lead by 2000** | The same with 2000 points. |
| **Lead by 3000** | The same with 3000 points. |
| **Win by 500** | You win only if you lead by 500 points at the end of the song. |
| **1000 behind** | Whoever is more than 1000 points behind is out. The song ends when one is left. |

## Bar

In these modes everybody has a bar from 0 to 99. It moves after every line: a perfect line
raises it by 14, a missed line lowers it by 26. With about two thirds of a line it stays
where it is. It starts at 50.

| Mode | Rule |
|---|---|
| **Pitch Perfect** | A full bar is one hit: a bell rings, and the bar starts again at 0. The most hits win. Every hit counts 1000 points, up to 10,000. |
| **Battle Lines** | Keep your bar above the mark, or you are out. The mark is 20 at first, 50 after two fifths of the lines and 75 after two thirds. The song ends when only one is left. Everybody who is still in at the end wins. |
| **Line Bonus** | The song ends at a secret score between 4000 and 8000. The fuller bar wins. |
| **Line Points** | New points count only as much as your bar is full. The highest score wins. |

## Balance

In these modes the highest score wins, but not everybody gets the same points for a note.

| Mode | Rule |
|---|---|
| **Handicap 5000** | Whoever has 5000 points first gets 10% less from then on. |
| **Handicap 1000** | Whoever leads by 1000 points gets 10% less from then on. |
| **Regulator** | Of the singers of the round, whoever is alone at the bottom of the standings gets 10% more. |
| **Joker Bonus** | Whoever has four or more jokers left gets 5% more. In a Challenge that can only be the singer who draws the song. |

## Special

| Mode | Rule |
|---|---|
| **Thousand Marks** | Whoever reaches a new thousand first gets a mark. The most marks win. |
| **Score Swap** | Every 12 to 40 seconds two scores change places. The highest score wins. |
| **Team Singing** | Pass the microphone to the next one of your team when the game says so: after 2 to 7 lines, depending on the length of the song and the size of your team. The next name appears two lines before. The highest score wins. |
| **Music Off** | The song is silent for a line now and then, and you go on singing. The highest score wins. |

In **Music Off** the original vocals and the [clicks](settings.md#clicks) are silent too; notes, lyrics and
video go on. The first line always sounds, and so does the line after a silent one. The
[settings](settings.md#music-off-chance-per-line) say how likely a silent line is.

## Medley

You draw five songs one after the other and sing an excerpt of each. In the two surprise modes you
draw only the first one. These draws are free; after that, a joker replaces the last song. A
Challenge lets you choose no genre, year and so on in these rounds. The highest average wins.

| Mode | Rule |
|---|---|
| **Medley** | You see everything. |
| **Blind Medley** | You see no notes. |
| **Blind in Lead Medley** | Ink covers the notes of whoever leads in the whole medley so far. |
| **Unscored Medley** | You see no scores. |
| **Music Off Medley** | The song is silent for a line now and then. |
| **Surprise Medley** | You know only the first song. |
| **Blind Surprise Medley** | You know only the first song and see no notes. |

---

*This page was written with AI. See [Made with AI](about.md#made-with-ai).*
