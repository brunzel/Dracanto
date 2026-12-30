# Pitch detection, automatic delay measurement and echo cancellation

Dracanto uses the playing song to find out how late each microphone hears the loudspeakers.
It takes that sound away and then looks for the pitch of the singer. The same Rust code runs
on the computer for local microphones and in the browser for phones.

Version 1.4.0 introduced the method. It had been tested with synthetic tones and with rooms of
four reflections. A test with real singing in simulated living rooms showed how much was
missing, so all three parts were rebuilt for 1.4.1. The tables call the old version 1.4:

| Real singing in simulated rooms, songs that were not used for tuning | 1.4 | Now |
|---|---:|---:|
| Pitch within half a semitone | 59.8% | **92.4%** |
| Wrong octave | 15.8% | **2.8%** |
| Points on Easy, of 10,000 | 7,451 | **8,567** |
| Points on Easy when nobody sings, only the loudspeakers | 4,439 | **341** |

These are simulations. So far there is one recording with a real microphone and one round with an
iPhone beside real loudspeakers, see [One real voice](#one-real-voice).

## 1. How the signal is processed

```mermaid
flowchart TD
    Mix[Song after mixing] --> Speakers[Loudspeakers]
    Mix --> Reference[Time-stamped stereo reference]
    Speakers --> Mic[Microphone]
    Singer[Target singer] --> Mic
    Room[Other singers and room noise] --> Mic
    Mic --> Search[Find the delay]
    Reference --> Search
    Search --> Filter[Learn the room, take the song away]
    Reference --> Filter
    Mic --> Filter
    Filter --> Pitch[Pitch detector]
    Filter -->|What may be left of the song| Pitch
    Pitch --> Score[Score the note]
    Search --> Timing[Correct the recording time]
    Timing --> Score
```

### Finding the delay

Every 0.4 s, 256 ms of the microphone are compared with the song at delays up to 500 ms. One
comparison is not enough while somebody sings and the room answers with hundreds of
reflections. The spectra therefore add up with a weight of 0.9 per step, and each frequency
counts by its coherence. The song adds up, everything else averages out.

A match counts if it stands out by a factor of 8, if at least half of the spectrum carries
sound, and if the match before was within 3 ms. A single long tone fits everywhere and gives
no delay. Neither does a drum loop: if a second place reaches half of the best match, the filter
is used, but the delay is not measured.

The delay moves gradually toward the measurements, for each input on its own. The saved
calibration stays unchanged. A pause, a jump or another microphone starts from the beginning. A
loud voice that hides the music for a while changes nothing.

### Taking the song away

A Kalman filter in the frequency domain learns how the room changes the left and the right
channel, for 256 ms of reverberation. In every frequency it weighs what it does not know yet
against how loud everything else is. A voice therefore stops the learning by itself, and it
goes on in the next breath. The filter knows the song before the microphone hears it, so it
adds no delay.

Something is always left. The filter estimates how much that is in each frequency, and the
detector lowers these frequencies by that share. The recording for the playback after a song
keeps the original sound.

### Finding the pitch

The detector analyses 2,048 samples at a time and uses neither notes of the song nor later sound.

1. **Which tones are possible?** Every peak of the normalized autocorrelation, and the eight
   strongest partials of the spectrum, each taken as harmonic 1 to 5. Loud music hides a voice
   in the correlation, but rarely in both.
2. **What speaks for each tone?** Five numbers: the correlation, the share of the power on its
   harmonics, the same share with softened loudness, the share of the odd harmonics, and the
   length of the period. The odd harmonics tell a tone from its lower octave.
3. **Does anybody sing at all?** "Nobody" is one more candidate with a fixed value.
4. **What was there before?** A jump costs a little, and so do beginning and ending. This lead
   fades within a few blocks. There is no way back: what was reported is never changed.

The detector supports 32 to 48 kHz. Other rates and window sizes use the original YIN. It has a
memory, so every microphone needs its own.

## 2. Results

All methods heard the same sound at 44.1 kHz. "UltraStar" is the CAMDF of UltraStar Deluxe and
"CAMDF" the same function with a threshold for its minimum; section 4 explains both. Only
version 1.4 and the current one have an echo filter. Unless a table says otherwise, it covers the
16 songs that were kept back while the weights were chosen.

### Known pitch

Real singing was taken apart into partials and put together again at a pitch that is known
exactly. Pitch within half a semitone, in the right octave:

| Scene | YIN | UltraStar | CAMDF | 1.4 | Now |
|---|---:|---:|---:|---:|---:|
| Headphones | 93.2% | 84.2% | 94.0% | 91.4% | **95.6%** |
| Microphone at the mouth, singer 15 dB louder than the music | 86.8% | 76.0% | 83.4% | 87.1% | **94.8%** |
| Party, singer 8 dB louder | 60.0% | 60.3% | 50.9% | 75.7% | **92.5%** |
| Loud music, singer 2 dB louder | 30.4% | 40.6% | 20.1% | 50.8% | **92.4%** |
| The same without the original vocals | 32.5% | 43.4% | 25.8% | 53.6% | **92.0%** |
| Phone in the hand, singer 5 dB *quieter* | 8.5% | 19.2% | 3.4% | 17.7% | **86.0%** |
| Second singer beside, 6 dB quieter | 52.6% | 56.5% | 44.9% | 68.1% | **79.9%** |
| **All** | 52.0% | 54.3% | 46.1% | 63.5% | **90.5%** |
| Wrong octave, all | 12.1% | 15.5% | 4.3% | 11.8% | **1.1%** |
| A tone in a pause, all | 7.8% | 93.0% | **2.3%** | 23.0% | 7.7% |

### Real voices

The original voice of the record, with the points that the scoring of the game gives for the
notes of the song. The best possible value is unknown: professionals do not sing exactly what
the chart says.

| Scene | 1.4 | Now | Points on Easy, 1.4 | Now | Points on Hard, 1.4 | Now |
|---|---:|---:|---:|---:|---:|---:|
| Headphones | 79.5% | **95.4%** | 8,492 | **8,637** | 5,189 | **5,353** |
| Microphone at the mouth | 74.8% | **94.6%** | 8,491 | **8,697** | 5,320 | **5,395** |
| Party | 70.2% | **93.1%** | 8,216 | **8,633** | 5,317 | **5,400** |
| Loud music | 57.9% | **92.6%** | 7,291 | **8,573** | 4,824 | **5,314** |
| Phone in the hand | 16.6% | **86.1%** | 4,762 | **8,296** | 2,877 | **5,179** |

With headphones the gain is small in points, because the scoring ignores octaves. With
loudspeakers the same singing now earns more than in 1.4.

### One real voice

One song, sung into a wireless microphone with headphones and recorded by the game on
2026-12-30. The recording went through both versions as in the game. Then the song was added as
loudspeakers in six simulated rooms would have brought it to the microphone. Points on Easy:

| Voice over loudspeakers | Sung, 1.4 | Sung, now | Nobody sings, 1.4 | Nobody sings, now |
|---|---:|---:|---:|---:|
| Headphones, as recorded | 8,703 | 8,696 | | |
| 15 dB | 8,785 | 8,732 | 5,706 | **23** |
| 8 dB | 8,740 | 8,727 | 5,700 | **367** |
| 2 dB | 8,651 | 8,718 | 5,711 | **788** |
| -3 dB | 8,131 | 8,691 | 5,706 | **977** |

With headphones both versions are equal; the difference is smaller than what the timing of the
blocks alone changes (about 130 points). Beside loudspeakers 1.4 gave the singer points for the
voice of the record: on Hard the same singing got 5,212 instead of 3,006 points at -3 dB. Now
it stays at 2,925. The delay was found in 6 of 6 rooms at every loudness, by 1.4 in 1 of 6.

This singer was late, probably because the headphones play over Bluetooth. With the voice moved
200 ms towards the start both versions give 9,500 points on Easy with headphones. Beside
loudspeakers it is now 9,479 to 9,501 at every loudness; 1.4 falls to 8,719 at -3 dB.

The same singer then sang the song into an iPhone while real loudspeakers played it: 201 of 214
notes and 9,509 points on Easy. A phone keeps no recording, so 1.4 could not be compared, and the
round does not show how many of the points came from the voice of the record.

### Singing exactly like the record

The filter takes away a waveform, not a pitch. A singer who hits the same notes at the same time
keeps their voice, because the vibrations of two voices do not stay in step. Twelve songs, with
the voice of the record in the loudspeakers and, for comparison, without it. Pitch within half a
semitone, and points on Easy:

| The singer is | Loud music | Without the record's voice | Phone, music louder than the singer | Without the record's voice |
|---|---:|---:|---:|---:|
| another voice with the same notes | 91%, 7,564 | 92%, 7,540 | 86%, 7,432 | 89%, 7,480 |
| the voice of the record, 25 cents off | 90%, 8,182 | 91%, 8,230 | 83%, 7,595 | 88%, 7,762 |
| the voice of the record, 10 cents off | 86%, 8,034 | 91%, 8,263 | 80%, 7,407 | 89%, 7,861 |
| the voice of the record, 3 cents off | 82%, 7,653 | 92%, 8,301 | 68%, 6,571 | 86%, 7,886 |
| the record itself, played into the microphone | 71%, 6,961 | 92%, 8,316 | 43%, 4,620 | 89%, 8,287 |

Only a copy of the record is taken away, and even that not completely.

### Nobody sings

A microphone lies in the room, and the loudspeakers play the song.

| | YIN | UltraStar | CAMDF | 1.4 | Now |
|---|---:|---:|---:|---:|---:|
| Blocks with a tone | 19.4% | 99.6% | 5.2% | 46.6% | **2.4%** |
| Points on Easy | 2,610 | 5,251 | 902 | 4,439 | **341** |
| Points on Hard | 1,595 | 2,557 | 602 | 2,483 | **120** |

### Delay

| Scenes with loudspeakers | 1.4 | Now |
|---|---:|---:|
| Delay found while somebody sings | 23 of 96 | **89 of 96** |
| Delay found while nobody sings | 20 of 32 | **32 of 32** |
| Largest error | 27.8 ms | **25.6 ms** |

The median of the errors is 9 to 18 ms, nearly always late. About 9 ms of that are the way of the
sound through the air, which is part of the true delay.

### Conditions that were not part of the tuning

33 songs in six more scenes. The songs were partly used for tuning, the conditions were not.

| Scene | 1.4 | Now |
|---|---:|---:|
| The hand moves every 1.3 s, party | 83.1% | **94.1%** |
| The hand moves every 1.3 s, loud music | 48.2% | **87.9%** |
| Bluetooth headset, nothing above 3.8 kHz, level pumped | 79.8% | **95.5%** |
| Overdriven microphone | 85.1% | **95.8%** |
| Microphone set 9 dB too low | 71.8% | **88.0%** |
| Music from another source, so there is no reference | 76.5% | **84.5%** |

## 3. How it was measured and tuned

**Singing.** Excerpts of 40 s from 36 songs with UltraStar charts, separated into voice and
accompaniment with HTDemucs. In three of them hardly anybody sings, which leaves 33. A pitch
tracker for whole recordings follows the voice. For scenes with a known pitch, the voice is then
put together again from its measured partials, breath and loudness, one octave or a few
semitones away from the record. The tracker finds the known pitch again in 98.2 to 99.9% of the
blocks. The original voice of the record is mixed with the accompaniment only: beside the whole
record the filter would take it for the loudspeaker, because it is the very same recording.

**Rooms.** Living rooms after the image source method with reverberation that depends on the
frequency, two loudspeakers, a cardioid microphone in a random direction or, for phones, one that
hears all around. Added are babble, air noise, slight distortion of the loudspeakers, a delay of
35 to 160 ms and two sound cards whose clocks differ by up to 35 ppm.

Four reflections, as version 1.4 assumed, hold 12 to 23% of the energy in such a room. Its
filter could take away about 1 dB. That is why it looked excellent in its own test and did
little here.

**Tuning.** Every second song was used to fit the weights, with a logistic model that chooses
between all candidates and "nobody". The other half gave the tables above and was evaluated only
after all values were fixed. A model with 23 features was no better than the five that are left.

**What helped how much,** measured with the songs for tuning:

| Step | Effect |
|---|---|
| New echo filter and delay search | largest gain in all scenes with loudspeakers |
| Lowering what the filter leaves | phone 55% → 79%, loud music 78% → 87% |
| Tones from the spectrum as candidates | +2.8 points |
| Memory of the blocks before | wrong octaves 3.4% → 1.7%, tones in pauses 14.8% → 8.4% |

## 4. CAMDF

UltraStar Deluxe finds the pitch with the circular average magnitude difference function: for
each of 49 semitones it shifts 4,096 samples in a circle and adds up the differences. The
smallest sum wins. Only the volume decides whether anybody sings, so it reports a tone in
93% of all pauses. Pauses between notes give no points, but loudspeakers earn them during the notes.

The question was whether it could improve the detector here:

| Features of the tone, cross-validated | Right tone |
|---|---:|
| YIN alone | 66.5% |
| Autocorrelation alone | 66.6% |
| **CAMDF alone** | **69.2%** |
| Features of 1.4 | 71.1% |
| Features of 1.4 and CAMDF | 72.4% |
| All other new features | 74.4% |
| All with CAMDF | 75.1% |

CAMDF is the best single measure. Beside the harmonics and the new echo filter nothing of that is
left: 86.0% with it and 85.9% without it. The sum also has no fast
transform, so it would double the cost of the detector. It is therefore not used.

## 5. Processing cost

Apple M3 Pro, one thread, one microphone, 2,048 samples every 46 ms, other programs running:

| | 1.4 | Now |
|---|---:|---:|
| Detector, median | 0.05 ms | 0.10 ms |
| Echo filter, mean | 0.07 ms | 0.32 ms |
| Echo filter, block with a search | 0.7 ms | 1.8 ms |

That is about 1% of one core for each microphone. The searches of several microphones fall on
different blocks.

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

Blocks of 512 samples are as good as the longer ones of the computer: 88.0% against 88.3% with
the songs for tuning. The compiled module was run under Node.js on the Mac with a sung tone behind
noise that was 9 dB louder, in a room with reverberation. It found the delay of 120 ms and the
tone in all 1,638 blocks; the module of 1.4 found the delay, but no tone. It needs 0.25 ms per
block on average and 1 ms with a search, of 10.67 ms. A phone is slower than that Mac by a factor that has
not been measured.

## 7. Remaining limitations

**Other singers.** The reference contains only the song. A second singer 6 dB quieter is
reported in 35% of the pauses of the first one, hardly less often than in 1.4 (39%). Nothing in
one microphone tells whose voice it is.

**Music from another source** has no reference. It is still reported in 21% of the pauses.

**The original singer.** If the record sings the same notes and the filter leaves something of
it, this can earn points. With nobody at the microphone it was 341 points of 10,000 on Easy.

**Simulation.** One singer has tried one song, with a local microphone and headphones and with an
iPhone beside loudspeakers. The next step is a karaoke evening with several microphones, Android
phones and iPhones. Browsers process sound in ways that no simulation here contains.

## 8. Implementation and verification

The signal processing adds no external dependencies.

| Area | Source and tests |
|---|---|
| Pitch detection | [Detector](../crates/rsing-pitch/src/hybrid.rs) and [FFT](../crates/rsing-pitch/src/fft.rs) |
| Playback and acoustics | [Playback reference](../crates/rsing-audio/src/reference.rs) and [echo filter](../crates/rsing-pitch/src/echo.rs) |
| Timing and scoring | [Gameplay engine](../crates/rsing-ui/src/gameplay.rs) and [integration tests](../crates/rsing-ui/tests/gameplay.rs) |
| Phone processing | [WebAssembly module and tests](../crates/rsing-phone-web/src/lib.rs), [reference transport](../crates/rsing-phone/src/room/reference.rs) and [phone architecture](PHONES.md) |

The benchmark is stored outside this repository, because it needs real songs. In the benchmark
workspace it is `pitch-benchmark/realistic`. The tests in the repository use synthetic sound only.

---

*This text was written with AI. See [Made with AI](../README.md#made-with-ai).*
