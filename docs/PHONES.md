# Phones as microphones

A prototype. Guests scan a picture, open a page in the browser of their phone and sing; nothing is
installed. The game does not use it yet, and the release packages do not contain it. It answers
one question on real phones: how late and how reliably does a voice arrive?

## Try it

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
  The voice does not leave the phone; pitch, level and time do, about 50 messages a second.
- **Every pitch carries its time.** Wi-Fi is mostly fast, but single packets come 100 ms late. If the
  arrival counted, the notes would tremble. The page finds the time in two steps, from the frames of
  the recording to its own clock and from there to the clock of the computer. In both, the earliest
  events are the truth, since everything else has only waited.
- **What no browser tells is measured:** the delay of loudspeaker, air and recording. The tones take
  the way of a song, and the result refers to the song clock, as the scoring does.
- **The address contains a random key** that changes with every start, so only who sees the screen can
  join. The page for the computer answers only on the computer itself.
- **Up to six phones.** Each keeps its place when its connection breaks.
- **Standby stops the recording.** The page keeps the screen on. If somebody locks the phone anyway, the
  computer shows it as paused, and the page goes on by itself when it is visible again. If the browser
  insists on a tap, the page asks for one.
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
- **Not checked:** Android, Safari on a real iPhone, calls, and going on after standby on a real phone.

## The way into the game

The scoring is ready for phones. It counts a pitch by its time stamp and waits up to 150 ms longer for
it than for a microphone: with the 124 ms of the iPhone, about 275 ms after the song. In a simulation
with packets as late as those measured, a perfect singer gets the same points as without a network,
and 10,000 up to 360 BPM. By the time of the arrival it would be little more than half of them from
280 BPM on. What is later than that, for example in a gap of the Wi-Fi, is lost.

Still missing: phones as inputs beside the microphones with a delay for each phone, and the pages for
guests and an organizer of a party.

---

*This text was written with AI. See [Made with AI](../README.md#made-with-ai).*
