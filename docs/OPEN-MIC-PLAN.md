# Plan: Open Mic, the party mode with phones

Written down on 2026-12-28, while the first version was built on the branch
`phone-microphones`. It says what was decided and why, so that later work does not have to
guess. [PHONES.md](PHONES.md) describes the technology behind it.

## What it is for

A picture with a QR code hangs on the wall. Guests scan it, enter a name and choose songs on
their phones. Whoever wants the same song sings together. Nothing has to be installed, and
one person stays the organizer.

## Decisions

| Topic | Decision |
|---|---|
| Place in the game | A party mode of its own, **Open Mic**, on the page behind **Party** in the main menu. It is a name like *Medley* and is not translated. Languages with another script may write it in their letters. |
| The picture | It can be printed. Key and port stay the same over restarts; the address of the computer has to stay the same, too. |
| Signing in | A name is enough. The microphone of the phone stays off until somebody sings. iPads work like phones. |
| Songs | Search titles, artists, facts and lyrics of the library on the phone, or browse it by the groups and playlists of the game in any order. Preview a song with video, notes and lyrics, wish for it. At most five open wishes for each guest. |
| Matching | The same wish makes a group and puts it in the queue. Others can see open wishes and groups and join them, up to six singers. Both phones say so. |
| Order | Whoever has not sung for longest sings next, and nobody twice in a row while others are ready. The first guest of a group counts, so joining does not move it. Between equals, the older first wish decides. Only the organizer changes the order by hand. Up to 1.3.0, the first wish alone decided, so a guest with five quick wishes sang five times in a row. |
| Singing alone | Only if the guest says so at the own wish. The wish then stands in the queue at its place, and others can still join. Nobody decides this for others, except the organizer, who can assign a song to a single person. |
| Medleys | Exactly five songs, chosen by a guest or filled up at random. Others join a medley like a song. |
| Microphones | The phone, or a microphone at the computer. The singer decides on the phone, the organizer there or at the computer. |
| Check before a song | The game shows whether every microphone works, and what everybody sings, as a note and a line. The song waits for somebody at the computer or the organizer, also when everything works, so that singers can warm up. Starting anyway is possible. After 90 seconds the page names those who are missing. |
| Automatic start | Off at first, and remembered. The next group is called after 10 seconds, the song starts 20 seconds after all microphones are ready, and the results close after 20 seconds unless somebody presses a key there. The pages and the phones of the singers count down. A microphone of the computer is ready only after a voice was heard in it since the group was called, because it also arrives while it lies on the table. `A`, the button **Stop** or the organizer stop it, `Esc` as well until somebody goes on. Nothing starts below a dialog, the help or a panel, or after the last round. |
| Later | A group can let the next one sing first. It comes right after it. |
| Restart | The evening is kept over a restart or a crash: guests, wishes, queue, standings, rounds, organizers. The card offers **Continue** and **New evening**, which asks once and says what is lost. Leaving the page asks nothing. **New standings** on the page of the standings keeps the wishes. |
| Waiting time | Shown beside every wish and group, in the game and on the phone. For a group, that of its first guest counts. |
| The page on the phone | Four parts: what comes next, songs, microphone, and for the organizer the evening. It has the theme of the game and always shows the connection. |
| Delay | One value for each phone model. A model without a measurement gets the default of 120 ms. Measuring happens only when somebody asks for it on the microphone page, never during a song or a party. |
| Organizer | Somebody at the computer gives a signed-in phone or tablet this role. The printed picture alone never does. The organizer enters singers without a phone, assigns songs to one to six people, adds singers to groups and open wishes, gives out microphones, chooses the profiles that get the results, orders the queue and starts the next song. |
| After each round | The usual results, then the standings of the evening. The average of a singer decides, because nobody sings equally often. A song with a failed microphone does not count for its singer. |
| Length | An open end, or a number of rounds with a winner at the end. |
| Who joins when | People can come and go at any time between songs. Nobody is added to a song that already runs, but a phone that was away works again at once. |

## Limits that remain

- A phone page cannot wake a locked phone. Whoever is matched meanwhile sees it when they
  open the page again. Real notifications need an app or a certificate from an authority.
- Phones warn once because the computer signs its page itself.
- The voices of phones cannot be recorded, because only pitches reach the computer.

## Ideas for later

- A list of measured delays for common phone models that comes with the game. It needs
  measurements of real phones first.
- A computer name instead of an address in the picture, so that it survives a new address.

---

*This text was written with AI. See [Made with AI](../README.md#made-with-ai).*
