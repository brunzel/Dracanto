# Hybrid pitch detection, automatic delay measurement and echo cancellation

Dracanto uses the playing song to estimate how late each microphone hears the loudspeakers.
It then reduces that sound before estimating the singer's pitch. The same Rust code runs
on the computer for local microphones and in the browser for phones.

The hybrid detector identified the exact semitone in **98.29%** of 14,400 synthetic test
windows. Dracanto's previous YIN detector reached 91.18% and Vocaluxe reached 92.06%.
The largest improvement with loud music came from using the playback signal as a reference.
With music 6 dB louder than the singer, a prototype raised accuracy from **8.44% to 93.48%**.

These figures come from separate experiments. The detector comparison used identical audio
for all three methods. The song experiment used an earlier echo filter. The integrated
Rust and WebAssembly versions were tested with simulated microphones. Performance in real
rooms and on physical phones remains to be measured.

## 1. How the signal is processed

```mermaid
flowchart TD
    Mix[Song after mixing] --> Speakers[Loudspeakers]
    Mix --> Reference[Time-stamped stereo reference]
    Speakers --> Mic[Microphone]
    Singer[Target singer] --> Mic
    Room[Other singers and room noise] --> Mic
    Mic --> Delay[Estimate delay and reflections]
    Reference --> Delay
    Delay --> Echo[Predict and subtract loudspeaker sound]
    Reference --> Echo
    Mic --> Echo
    Echo --> Pitch[Hybrid pitch detector]
    Pitch --> Score[Score the note]
    Delay --> Timing[Correct the recording time]
    Timing --> Score
```

### Finding the pitch

The detector removes the DC offset and skips very quiet input. It analyses 2,048 samples
at a time. A shared fast Fourier transform (FFT) supplies the information needed to compare
candidate periods and check their harmonics.

| Component | Weight in the candidate score | What it checks |
|---|---:|---|
| YIN | 15% | How closely the waveform repeats after a candidate period |
| Normalized autocorrelation (ACF) | 20% | How strongly the signal correlates with a delayed copy |
| Harmonic analysis | 65% | How well the spectral peaks fit multiples of the candidate frequency |

Two corrections discourage octave errors and reward a particularly clear YIN minimum.
The final frequency estimate combines the period estimate (15%) and the estimate from
the harmonics (85%). The detector uses no target notes or future samples. It supports
sample rates from 32 to 48 kHz. Other rates and window sizes use the original time-domain YIN.

## 2. Pitch accuracy on identical input

Each method received the same 44.1 kHz mono samples. The test set excluded the notes
and sentences used to tune the hybrid. An exact match means the same rounded semitone,
including the octave. A missing pitch counts as an error. Pitch class ignores the octave.
These percentages measure detector output before game scoring.

| Test | Vocaluxe ACF | Dracanto YIN | Hybrid |
|---|---:|---:|---:|
| Exact semitone, all 14,400 synthetic windows | 92.06% | 91.18% | **98.29%** |
| Correct pitch class, same windows | 94.09% | 94.53% | **99.35%** |
| Vowel with white noise at 5 dB signal-to-noise ratio | 98.69% | 86.94% | **99.25%** |
| Two voices, second voice at half the amplitude | 61.50% | 46.25% | **87.44%** |
| Recorded speech, 1,785 voiced windows | 58.10% | 62.97% | **67.00%** |
| Octave errors, all synthetic windows, lower is better | 2.03% | 3.35% | **1.06%** |

The hybrid reduced the synthetic error rate from 8.82% to 1.71% compared with YIN,
a relative reduction of about **81%**. In the two-voice test the louder voice was the
target, and the starting pitches differed by at least three semitones.

The speech recordings came from two speakers in the University of Edinburgh's FDA
database, with a laryngograph reference. The hybrid reported a pitch in 12 of 2,056
unvoiced windows, compared with 1 for YIN and 288 for Vocaluxe. These recordings give
limited evidence about live singing.

## 3. Echo cancellation with the song as a reference

Dracanto takes a stereo copy of the playback after mixing. For each microphone, it
estimates how the left and right channels reach the microphone, including reflections.
It uses the previous fit to predict the loudspeaker contribution to subsequent audio.
Subtraction is applied only when it reduces signal energy. A residual below 17% of the
original RMS amplitude is treated as silence. This can also suppress a quiet singer.

### Prototype experiment with music

The experiment mixed 16 song excerpts with synthetic singing and simulated acoustic
paths. All methods received the same mixture for each case. Each row covers 1,872
voiced windows. The last column adds the residual threshold to the prototype filter.

| Test | Previous YIN | Hybrid alone | Hybrid + echo | Hybrid + echo + threshold |
|---|---:|---:|---:|---:|
| Music and singer equally loud | 17.15% | 55.24% | 97.12% | 97.12% |
| Music 6 dB louder | 1.87% | 8.44% | 93.48% | 93.16% |
| Singer 12 dB quieter than the music | 0.21% | 0.53% | 74.73% | 72.81% |
| Microphone movement, 1.7 ms change in path delay | 19.71% | 56.94% | 91.61% | 91.61% |
| Music and a second singer at half amplitude | 1.98% | 36.16% | 95.89% | 95.89% |
| Music and two equally loud singers | 0.00% | 1.87% | 11.49% | 11.49% |

The prototype ran the echo filter in Python before WebAssembly pitch detection. It used
620 ms of history and searched up to 300 ms of delay. The integrated Rust filter uses
different analysis settings, described below. The song experiment has yet to be repeated
with that implementation.

## 4. Automatic delay measurement

The integrated filter compares 256 ms of microphone sound with the time-stamped song
using phase-weighted cross-correlation (GCC-PHAT). It searches up to 500 ms of delay,
models up to four acoustic paths and updates roughly every 400 ms. No test tones are
needed during play.

Two consistent matches let the scoring clock adjust gradually for that input. A pause,
seek or microphone change resets the estimate, and the game returns toward the saved delay.
The saved calibration stays unchanged.

After two seconds without a successful fit only the echo filter ends. The measured delay
stays: a loud voice hides the music for whole phrases, but the way of the sound does not
change. In a simulation with a singer 20 dB louder than the loudspeakers, the scoring clock
otherwise swung between both values in most phrases.

Music that repeats within 500 ms, such as a drum loop, fits at several places. If a second
match outside the range of the reflections reaches 40 % of the best one, the filter is still
used, but the delay is not measured. In a simulation with 10 instrumentals and 40 complete
songs, no measured delay was more than 20 ms wrong. A synthetic loop without anything else
in it gives no measurement, and the saved delay counts.

### Integrated Rust test with six simulated microphones

| Microphone | Applied delay | Measured delay | Absolute error |
|---|---:|---:|---:|
| 1 | 45 ms | 45.04 ms | 0.04 ms |
| 2 | 75 ms | 75.03 ms | 0.03 ms |
| 3 | 120 ms | 120.04 ms | 0.04 ms |
| 4 | 164 ms | 164.04 ms | 0.04 ms |
| 5 | 215 ms | 215.02 ms | 0.02 ms |
| 6 | 320 ms | 320.02 ms | 0.02 ms |

In the separate prototype experiment with equally loud music and singing, 62 of 64
delay estimates passed the confidence check. All accepted estimates were within 0.5 ms
of the simulated direct path. With no song in the microphone, the filter accepted 0 of
64 estimates.

The simulation used synchronized clocks. The measured delay covers the path from the
playback time reference to the microphone timestamp. It cannot separate speaker latency,
sound travel and recording latency, or measure mouth-to-microphone distance independently.

## 5. Processing cost for six active microphones

On an Apple M3 Pro, one thread processed six independent mono streams at 44.1 kHz.
Every 46.44 ms, each stream supplied 2,048 fresh samples.

### Detector-only comparison at the audio cadence

| Detector | Mean CPU time for six channels | Share of one CPU core | 99th percentile of elapsed time |
|---|---:|---:|---:|
| Vocaluxe ACF, standard build | 13.20 ms | 28.43% | 23.90 ms |
| Vocaluxe ACF, optimized with `-O3` | 2.72 ms | 5.86% | 5.22 ms |
| Dracanto YIN | 2.10 ms | 4.52% | 3.50 ms |
| Hybrid | **0.94 ms** | **2.02%** | **2.81 ms** |

The hybrid used about **55% less CPU time** than the previous YIN detector. Two of
360 hybrid batches missed their deadline in the first run despite using less than
1 ms of CPU time each. A repeat in reverse order had no missed deadlines.

### Integrated release build with echo cancellation

The game spreads correlation updates across frames while continuing to detect pitch
on every block. In a separate benchmark, six simulated inputs ran continuously for
645 batches. Three runs averaged 0.55–0.60 ms of elapsed time per batch, about
1.2–1.3% of the 46.44 ms available. The 99th percentile ranged from 0.93 to 2.09 ms.

This benchmark ran as fast as possible and measured elapsed time. The table above
measured CPU time at the audio cadence. The two measurements cannot establish the
incremental CPU cost of echo cancellation.

## 6. Phones as microphones

During gameplay the computer sends time-stamped stereo samples to assigned phone
microphones over the existing WebSocket connection. Each phone performs delay
estimation, echo cancellation and pitch detection locally in WebAssembly. Microphone
audio stays on the phone. The computer receives pitch, level, recording time and
estimated delay. It maps the timestamp to song time and applies the delay once.

| Parameter | Value |
|---|---|
| Playback reference | 16 kHz stereo, 16-bit PCM |
| Payload per phone | 64 kB/s |
| Payload for six phones | 384 kB/s or 3.07 Mbit/s, excluding protocol overhead |
| Analysis window | 2,048 samples |
| New samples per update | 512, or 10.67 ms at 48 kHz |
| Installation | A browser is sufficient |

### Integrated WebAssembly test

| Recording rate | Applied delay | Measured delay | Windows detecting the 440 Hz tone within 20 cents |
|---|---:|---:|---:|
| 44.1 kHz | 120 ms | 120.045 ms | 103 / 103 |
| 48 kHz | 120 ms | 120.025 ms | 113 / 113 |

The compiled phone module ran under Node.js on the Mac. The update interval describes
how often a pitch is available. End-to-end latency also includes recording, analysis,
network transfer and display.

## 7. Remaining limitations

**Pauses in singing.** With equally loud music, the prototype reported a pitch in
38.48% of the target singer's silent windows after echo cancellation. The residual
threshold reduced this to 34.38%. With music 6 dB louder, 41.60% still produced a pitch
with the threshold enabled. A pitch report does not automatically award points.

**Other singers.** The playback reference cannot identify which live singer owns a
microphone. In one experiment, comparing pitch and level across two phones reduced
false reports during pauses from 100% to 7.62% when the second singer had half the
amplitude. With equally loud singers the rate stayed at 100%. This rule could suppress
a quieter singer performing in unison, so it remains experimental and is disabled in
the integrated version.

**Real devices.** The next validation step is a live karaoke test with local microphones,
Android phones and iPhones. It should cover room reflections, moving singers, browser
audio processing, clock drift, Wi-Fi jitter, battery use and scoring during pauses.

## 8. Implementation and verification

The Rust implementation and the rebuilt phone module are part of Dracanto since version 1.4.0.
The signal processing adds no external dependencies.

| Area | Source and tests |
|---|---|
| Pitch detection | [Hybrid detector](../crates/rsing-pitch/src/hybrid.rs) and [FFT](../crates/rsing-pitch/src/fft.rs) |
| Playback and acoustics | [Playback reference](../crates/rsing-audio/src/reference.rs) and [echo filter](../crates/rsing-pitch/src/echo.rs) |
| Timing and scoring | [Gameplay engine](../crates/rsing-ui/src/gameplay.rs) and [integration tests](../crates/rsing-ui/tests/gameplay.rs) |
| Phone processing | [WebAssembly module and tests](../crates/rsing-phone-web/src/lib.rs), [reference transport](../crates/rsing-phone/src/room/reference.rs) and [phone architecture](PHONES.md) |

The original benchmark tables are stored separately from this repository. Their paths
in the benchmark workspace are `pitch-benchmark/hybrid/results.csv`,
`pitch-benchmark/cpu/results.csv`, `pitch-benchmark/phone/playback-results.csv` and
`pitch-benchmark/phone/delay.csv`.

---

*This text was written with AI. See [Made with AI](../README.md#made-with-ai).*
