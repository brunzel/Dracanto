# Phones as microphones

Guests scan a picture, open a page in the browser of their phone and sing; nothing is installed.
The game uses this in every mode (`F10`) and in the party mode [Open Mic](help/en/open-mic.md).
This document is about the technology. The decisions behind the party mode are in
[OPEN-MIC-PLAN.md](OPEN-MIC-PLAN.md).

## Connected guests

The `F10` card lists four names per page. Page Up, Page Down, the gamepad triggers and
the on-screen arrows turn pages. The list comes from `Room::everybody()` and includes only
entries with both `phone` and `here`. A remembered name alone does not count as a connection.

In contest setup the card also shows each guest's current place. **Fill empty places**
checks the connections again, skips names already in the roster and fills only empty slots.
It leaves the chosen profiles intact. Guests can sign in without enabling a microphone.

## Measure without the game

`rsing-phone` also is a small program of its own. It answers one question on real phones: how late
and how reliably does a voice arrive?

```sh
cargo run --release -p rsing-phone
```

1. Open <http://localhost:8444> on the computer and scan the picture with a phone in the same Wi-Fi.
2. Accept the warning once. The computer signs its certificate itself, because no authority signs
   one for an address in a home network, and browsers give out the microphone only over HTTPS.
   iPhone: **Show Details**, **visit this website**. Android: **Advanced**, **Proceed**.
3. Enter a name, tap the button and allow the microphone.
4. Press **Measure the delay** on the computer. Hold the phone as for singing, near the
   loudspeakers, and be quiet for ten seconds.

The terminal prints the result with the data of the phone, for a comparison of devices. `--help`
shows the options. If the phone finds nothing, a firewall or a guest network that keeps devices
apart is in the way.

| Number | Meaning |
|---|---|
| Arrival | from a tone at the loudspeaker to its pitch at the computer: so late a sung note can appear |
| Mic delay | the constant part that remains in the time stamps; it compares with the **Mic delay** of the game, and the scoring would subtract it for each phone |
| Pitch detection and network | from the middle of the analyzed sound to its arrival, without the recording of the phone |

## How it works

- **The pitch is found on the phone.** `rsing-phone-web` is the detector of the game as WebAssembly.
  The voice stays on the phone. About 50 messages a second carry pitch, level, time and delay.
- **Echo suppression runs on the phone.** During gameplay only assigned microphones that opt in
  receive stereo PCM16 at 16 kHz over the existing socket (64 kB/s per phone, plus framing).
  A binary reply starts with a little-endian stream identifier and sample index (u32 each),
  then the difference between song and host time in milliseconds (f64). An empty reply
  ends the stream. Each socket catches up by at most 4096 frames. Gaps reset the estimate.
  The phone retains the raw overlap and advances the filter only by new samples. The game
  subtracts the reported delay once, after mapping the original timestamp into song time.
- **Every pitch carries its time.** Wi-Fi is mostly fast, but single packets come 100 ms late. If the
  arrival counted, the notes would tremble. The page finds the time in two steps, from the frames of
  the recording to its own clock and from there to the clock of the computer. In both, the earliest
  events are the truth, since everything else has only waited.
- **What no browser tells is measured:** the delay of loudspeaker, air and recording. The tones take
  the way of a song, and the result refers to the song clock, as the scoring does.
- **The address contains a random key.** Key, port and certificate lie in the folder `phones` of the
  settings and stay the same, so that a printed picture stays valid. Whoever has the picture can join;
  deleting the folder makes a new key. The page for the computer answers only on the computer itself.
- **A phone follows its singer.** The capture knows phones as devices without sound
  (`RemoteInput` in `rsing-platform`). A phone keeps its person when its connection breaks.
  Outside Open Mic, only registered phones override the input of a seat. A local channel
  chosen on the microphone page is saved for that seat even if the singer had a phone.
  Open Mic keeps personal choices of local microphones for its guests.
- **A phone that was a microphone is registered.** `phones/registered.json` keeps its name, person and model,
  so it is in the list after the next start, as not connected. Only somebody at the computer removes it. If
  the browser has forgotten who it is, a phone that signs in with the same name takes its place. If phones are
  registered, the game opens the page when it starts.
- **The evening of Open Mic is a file of its own,** `phones/evening.json`: guests with the ids of their phones,
  organizers, wishes, turns, standings and rounds. `Room::party` gives the part of the room and `Room::resume`
  takes it back, as soon as the songs are there. The ids are what a browser remembers, so a phone that opens the
  page again is its guest. `Room::revision` changes with everything that the file holds, so nobody has to
  remember to save.
- **Phones are told whose turn it is, in any mode.** The game announces a `Stage` with `Room::announce`: the name of
  the mode, and an `Act` for now and for next, with the names of the singers, the song and the seconds until it
  begins. Each phone gets its own `Turn` from this, found by the name of its person. The page counts the
  seconds down by itself. `tell_stage` in `rsing-bin/src/open_mic.rs` publishes the current and next groups for Open Mic and every contest. An unknown song stays blank until the draw. A paused or finished contest clears the announcement.
- **What somebody sings into is one question,** `Room::voice`: no phone, a microphone of the computer, a phone that
  is on, off, or away. The pages before a round use it.
- **The organizer asks, the game decides.** Starting, letting others go first and the automatic start are orders
  (`Order`) that the room keeps as `Wanted` until the game reads them in the next frame. The game knows whether
  a dialog is open or the evening is over; the room does not.
- **One room for the whole evening.** If the computer gets another address, a second page opens at it with the
  same room (`Phones::open_also`), and the old one stays open for whoever is still there. Names, wishes, the
  queue and the organizers stay. A phone keeps its name for the evening, also while it is gone, and nobody
  who waits, sings or organizes loses the place to somebody new.
- **A phone keeps the profile that it was given.** The same file holds its id, also for a phone that was never a
  microphone. It belongs to the name that was entered there, so another name ends it. The results get the
  profile only when a group begins to sing (`people_of` in `rsing-bin/src/open_mic.rs`); on the stage and in the
  standings everybody keeps the name of the evening. Only the organizer's page gets the list of the profiles.
- **A lost phone pauses the song** (`Watch` in `rsing-bin/src/phones.rs`) after two seconds without pitches, once
  for every loss. Nobody gets another microphone without asking. Who goes on without the phone gets no
  counted result.
- **The covers** (`/cover`) are squares of 192 pixels. The computer makes them one at a time when a row
  comes into view, and slower while somebody sings, because the pitches go first.
- **The saved delay belongs to the model** (`Settings::phone_delays`). Android tells the model; an iPhone only
  says that it is one, but its screen narrows it down. Models without a measurement get 120 ms.
- **The room holds everything that phones share** (`Room` in `rsing-phone`): who is there, the wishes,
  the queue and the organizers. A page gets it only when its number has changed. `Wishes` has the
  rules, also for the order of the queue, and knows nothing of phones or the network.
- **The song on the phone** is loaded whole and then played. Safari plays no media over a certificate that
  was only accepted by hand. MP3 and M4A go as they are. Of everything else the computer makes a small
  AAC copy in MP4 (`small_sound` in `rsing-video`, kept for eight songs). A FLAC file has 40 MB, and most
  have no table of places: a jump to 40 s landed at 29.5 s on Apple systems, while the player claimed 40 s,
  so words and video were ten seconds off. In the copy, jumps are exact. The lines of its lyrics come with their notes and times from the chart.
- **The video** is tried as a stream first. If the browser refuses that or says nothing for five seconds, it
  is loaded whole as well, up to 200 MB. The files are sent as they are: MP4 and WebM play, others do not.
  The picture always fills its area; what does not fit is cut off.
- **What was sung this evening** is counted by `Wishes` when a round came to its end, and starts over with
  the standings. The counts belong to the board that every phone gets.
- **The full screen** is that of the browser where a page may use it. Safari on the iPhone gives it only to a
  video. So the page draws video, notes and words into a canvas and plays that as the video `#whole`. It has
  to run before, in full size below the preview: with 2 pixels or without opacity the whole screen stayed
  black. Where even that is missing, the picture fills the page and lies on its side.
- **The colors come from the game** (`style_sheet` in `rsing-bin/src/phones.rs`): the palette of the theme as
  CSS variables, in the page itself and on the board when the theme changes. The fonts are those of the game.
- **Standby stops the recording.** The page keeps the screen on. If somebody locks the phone anyway, the
  computer shows it as paused, and the page goes on by itself when it is visible again. If the browser
  insists on a tap, the page asks for one.
- **A short stop is no delay.** A call or a busy phone can stop the recording for a moment, and all later
  frames would seem early or late by that time. The page compares the last half second with what it knew
  and starts anew if they differ by more than 30 ms (`timing.rs` in `rsing-phone-web`).
- **The measurement is that of the game.** The microphone page uses the same tones and the same
  comparison (`delay_tones` in `rsing-scoring`).

`crates/rsing-phone/web/phone.wasm` is built by `tools/build-phone-wasm.sh`. Run it after a change of
`rsing-phone-web` or `rsing-pitch`, and check in the result.

## Checked and not checked

- Checked in Chrome with an artificial microphone: 120 ms were put in and 126 ms measured, with a
  spread of 4 ms.
- Checked in Safari of iOS 27 in the simulator: the page, the certificate and the question for the
  microphone.
- Measured on an iPhone with Brave, on 27 December 2026: mic delay 124 ms with a spread of 5 ms,
  arrival after 160 ms, slowest tone 231 ms, 12 of 12 tones.
- Checked with simulated phones over the real connection, on 28 December 2026: wishes, groups, an
  organizer who assigns a medley, a microphone that comes late, and a lost connection. With packets up to
  120 ms late, a perfect singer reached 10,000 points.
- Checked in Safari of iOS 27 in the simulator, on 28 December 2026: the covers, and the full screen with
  video, notes and words, with its buttons to pause, go on and leave.
- Checked in Chrome at the size of a phone and of a tablet: signing in, wishing, joining, listening
  with lyrics, searching in lyrics, singing alone, assigning, adding singers. With an artificial
  microphone: the line of the pitch, the check before the song and its start by the organizer; the pause of
  the microphone while listening; the preview with a video, notes and full screen in both directions; the
  shelves and playlists; three themes; a lost connection.
- **Not checked:** the finished game with real phones, Android, Safari on a real iPhone, there above all the
  video, calls, going on
  after standby on a real phone, and many phones at once in one Wi-Fi.

To repeat the evening with simulated phones or with the page in a browser, see
[DEVELOPMENT.md](DEVELOPMENT.md).

## Scoring

The scoring counts a pitch by its time stamp and waits up to 150 ms longer for it than for a
microphone: with the 124 ms of the iPhone, about 275 ms after the song. In a simulation with packets as
late as those measured, a perfect singer gets the same points as without a network, and 10,000 up to
360 BPM. By the time of the arrival it would be little more than half of them from 280 BPM on. What is
later than that, for example in a gap of the Wi-Fi, is lost.

---

*This text was written with AI. See [Made with AI](../README.md#made-with-ai).*
