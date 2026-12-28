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
| Place in the game | A party mode of its own in the main menu, **Open Mic**. It is a name like *Medley* and is not translated. Languages with another script may write it in their letters. |
| The picture | It can be printed. Key and port stay the same over restarts; the address of the computer has to stay the same, too. |
| Signing in | A name is enough. The microphone of the phone stays off until somebody sings. iPads work like phones. |
| Songs | Search titles, artists and lyrics of the library on the phone, listen to a song with its lyrics moving along, wish for it. At most five open wishes for each guest. |
| Matching | The same wish makes a group and puts it in the queue. Others can see open wishes and groups and join them, up to six singers. Both phones say so. |
| Order | The first wish for a song decides the place of its group, even if others join much later. Whoever remains alone keeps the place. Only the organizer changes the order. |
| Singing alone | Only if the guest says so at the own wish. The wish then stands in the queue at its place, and others can still join. Nobody decides this for others, except the organizer, who can assign a song to a single person. |
| Medleys | Exactly five songs, chosen by a guest or filled up at random. Others join a medley like a song. |
| Microphones | The phone, or a microphone at the computer. The singer decides on the phone, the organizer there or at the computer. |
| Check before a song | The game shows for a moment whether every microphone works. It starts by itself if they do, and waits if not. Somebody at the computer or the organizer can start anyway. |
| Delay | One value for each phone model. A model without a measurement gets the default of 120 ms. Measuring happens only when somebody asks for it on the microphone page, never during a song or a party. |
| Organizer | Somebody at the computer gives a signed-in phone or tablet this role. The printed picture alone never does. The organizer enters singers without a phone, assigns songs to one to six people, adds singers to groups and open wishes, gives out microphones, orders the queue and starts the next song. |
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
- Covers of the songs on the phones.
- Keep the organizers and the standings over a restart of the game.
- A computer name instead of an address in the picture, so that it survives a new address.

---

*This text was written with AI. See [Made with AI](../README.md#made-with-ai).*
