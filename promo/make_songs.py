#!/usr/bin/env python3
"""Make a small library of invented songs for the promo video and for trying the game.

    python3 promo/make_songs.py OUTPUT_FOLDER

Melodies, words, sounds, covers and videos are computed here; nothing is taken
from anywhere else. Needs NumPy and the ffmpeg command. "Dragonlight" is written
note by note and is also the music of the promo video; the others follow from
their title.
"""
import colorsys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
import subprocess
import sys

import numpy as np

RATE = 44100
STEP = 0.125  # one beat of a chart at #BPM:120, a sixteenth
BAR = 16 * STEP
VOWELS = {  # formants in Hz with their strength
    "a": ((750, 1.0), (1200, 0.55), (2600, 0.25)),
    "e": ((480, 1.0), (1900, 0.45), (2600, 0.25)),
    "i": ((320, 1.0), (2300, 0.35), (3000, 0.25)),
    "o": ((480, 1.0), (850, 0.6), (2500, 0.12)),
    "u": ((330, 1.0), (750, 0.35), (2400, 0.08)),
}

# Syllables (a dash joins, "*" is golden), then start, length and pitch of each.
VERSE = [
    ("Ci-ty lights are wa-king slow", "0 2 4 8 10 12 16", "2 2 3 2 2 3 11", "-3 0 4 2 0 2 0"),
    ("Ev-ery win-dow starts to glow", "0 2 4 6 8 11 16", "2 2 2 2 3 3 11", "4 4 7 4 2 4 2"),
    ("Some-bo-dy is hum-ming low", "0 2 4 6 8 11 16", "2 2 2 2 3 3 11", "-3 0 4 4 2 4 5"),
    ("And the whole street seems to know", "0 2 4 8 11 14 16", "2 2 4 3 3 2 11", "4 4 7 7 5 4 7"),
]
CHORUS = [
    ("So *sing it out, sing it *loud", "0 2 6 8 12 14 16", "2 4 2 3 2 2 12", "5 9 7 9 7 9 11"),
    ("One voice a-bove the *crowd", "0 4 8 10 14 16", "3 4 2 4 2 12", "12 12 9 11 9 7"),
    ("Dra-gon-*light, car-ry me *on", "0 2 4 9 11 13 16", "2 2 5 2 2 2 12", "9 9 12 9 7 9 11"),
    ("Hold the *night un-til it's *gone", "0 3 4 9 11 13 16", "3 1 5 2 2 2 12", "12 11 9 7 9 11 12"),
]
BRIDGE = [
    ("Hey oh, hey oh", "0 4 16 20", "3 10 3 9", "2 5 5 9"),
    ("Ev-ry-bo-dy, here we *go", "0 2 4 6 10 13 16", "2 2 2 3 3 2 13", "7 7 9 7 11 11 14"),
]
CHORDS = {"C": (0, 4, 7), "Dm": (2, 5, 9), "F": (5, 9, 12), "G": (7, 11, 14), "Am": (9, 12, 16)}
DRAGONLIGHT = dict(
    lines=VERSE + CHORUS + BRIDGE + CHORUS[2:],
    chords="Am F Am F C G Am F C G F G Am C F G Am C Dm F G G F G Am C F G C C".split(),
    full=(10, 28),  # bars with the whole band
    key=0,
)

OTHERS = [
    # title, artist, folder, year, genre, hue, picture, words
    ("Paper Rockets", "The Paper Tailors", "Pop", 2021, "Indie Pop", 30, "rays", "Fold the mor-ning in-to wings/Count to three and let it go/Pa-per roc-kets o-ver roofs/High-er than we e-ver know"),
    ("Golden Hour Drive", "Seven Teaspoons", "Pop", 2019, "Soft Rock", 42, "hills", "Win-dows down and ra-dio on/Dust is dan-cing in the light/Gol-den hou-r, long way home/No-thing left to do but drive"),
    ("Thunder in the Attic", "Iron Teapot", "Rock", 2016, "Rock", 265, "bolt", "Thun-der in the at-tic now/Shake the dust from ev-ery beam/Turn it up un-til it cracks/Lou-der than a wa-king dream"),
    ("Seven Stairs", "Iron Teapot", "Rock", 2018, "Rock", 350, "stairs", "Se-ven stairs and one more door/Hold your breath and take my hand/Ech-oes rol-ling through the hall/Mar-ching like a ti-ny band"),
    ("Marzipan Moon", "Otto & Wilma", "Folk", 1988, "Folk", 225, "moon", "Mar-zi-pan moon in the trees/Whis-per a wish to the hill/Lan-terns are swin-ging with ease/Dance with me, dance with me still"),
    ("Harbor Bells", "Old Ferry Choir", "Folk", 1979, "Ballad", 195, "bokeh", "Har-bor bells are cal-ling low/Bring the woo-den boats back in/Ev-ery tide will turn, you know/Let the qui-et night be-gin"),
    ("Pixel Parade", "The Sleepy Lampposts", "Dance", 2025, "Electronic", 300, "pixels", "Mar-ching in a pix-el line/Jump the gap and catch the star/One more le-vel, one more time/Look at us, how good we are"),
    ("Velvet Static", "The Borrowed Ladders", "Dance", 2023, "House", 325, "waves", "Vel-vet sta-tic on the line/Ev-ery word a lit-tle spark/Keep the bass a-gainst your spine/We are bright-er in the dark"),
    ("Marmalade Weather", "Velvet Teapots", "Pop", 2020, "Pop", 55, "bokeh", "Mar-ma-lade wea-ther a-gain/Bare feet on the war-mest stone/Who needs a rea-son to stay/When the ra-dio is on"),
    ("North of Maybe", "Fourteen Wet Umbrellas", "Folk", 1994, "Country", 150, "hills", "North of may-be, turn a-round/Fol-low where the ri-ver bends/If the road runs out of ground/We will build it up a-gain"),
    ("Satellite Hearts", "Orbit Avenue", "Pop", 1986, "Synth-Pop", 250, "moon", "Sa-tel-lite hearts in the sky/Tur-ning a-round and a-round/Send me a sig-nal to-night/I will be watch-ing for you"),
    ("Pancake Disco", "Brass & Biscuits", "Dance", 1978, "Disco", 12, "rays", "Pan-cake dis-co, turn it on/Spoons and spa-tu-las and all/Mo-ther sings the se-cond part/Neigh-bors knoc-king on the wall"),
    ("Slow Lightning", "Iron Teapot", "Rock", 2009, "Alternative", 280, "bolt", "Slow light-ning o-ver the bay/Dra-wing its name in the rain/Say what you wan-ted to say/Soon it is mor-ning a-gain"),
    ("Umbrella Waltz", "Brass & Biscuits", "Folk", 1965, "Swing", 205, "waves", "Um-brel-las are tur-ning in time/Pud-dles are kee-ping the beat/Your hand is a pocket for mine/And rain is the sound of our feet"),
]


def hz(pitch):
    return 440.0 * 2 ** ((np.asarray(pitch, float) - 9) / 12)


def note_events(lines, start):
    """(time, length, pitch, golden, text) of every syllable, one list per line."""
    result = []
    for number, (words, starts, lengths, pitches) in enumerate(lines):
        syllables = [
            (" " if part == 0 and word else "") + piece
            for word, letters in enumerate(words.split(" "))
            for part, piece in enumerate(letters.split("-"))
        ]
        columns = [list(map(int, column.split())) for column in (starts, lengths, pitches)]
        assert len(syllables) == len(columns[0]) == len(columns[1]) == len(columns[2]), words
        result.append([
            (start + 32 * number + at, length, pitch, "*" in text, text.replace("*", ""))
            for text, at, length, pitch in zip(syllables, *columns)
        ])
    return result


def improvise(title, words, key):
    """A melody that follows from the title: the same idea twice, then an answer."""
    rng = np.random.default_rng(sum(map(ord, title)))
    scale = [0, 2, 4, 5, 7, 9, 11, 12]
    ideas = [np.clip(np.cumsum(rng.integers(-1, 3, 16)) - 2, 0, 7) for _ in range(2)]
    lines = []
    for number, text in enumerate(words.split("/") * 3):
        count = sum(len(word.split("-")) for word in text.split(" "))
        starts, lengths = [], []
        at = 0
        for i in range(count):
            length = 10 if i == count - 1 else int(rng.choice([2, 2, 3]))
            starts.append(at)
            lengths.append(length)
            at += length + (1 if length == 3 else 0)
        idea = ideas[1 if number % 4 == 2 else 0]
        pitches = [scale[idea[i % 16]] + key + (2 if number % 4 == 3 else 0) for i in range(count)]
        if number % 2:
            text = text[: text.rfind(" ") + 1] + "*" + text[text.rfind(" ") + 1 :]
        lines.append((text, *(" ".join(map(str, column)) for column in (starts, lengths, pitches))))
    return lines


class Studio:
    """Stems in stereo, mixed with a side chain, an echo and a room."""

    def __init__(self, seconds, seed):
        self.n = int(seconds * RATE)
        self.rng = np.random.default_rng(seed)
        self.stems = {}

    def add(self, stem, time, sound, pan=0.0):
        track = self.stems.setdefault(stem, np.zeros((2, self.n)))
        start = int(time * RATE)
        sound = sound[: max(0, self.n - start)]
        track[0, start : start + len(sound)] += sound * np.cos((pan + 1) * np.pi / 4)
        track[1, start : start + len(sound)] += sound * np.sin((pan + 1) * np.pi / 4)

    @staticmethod
    def saw(frequency, seconds, top=9000.0):
        t = np.arange(round(seconds * RATE)) / RATE
        return sum(
            np.sin(2 * np.pi * frequency * k * t) / k
            for k in range(1, max(2, int(min(40, top / frequency))))
        )

    @staticmethod
    def fade(sound, attack, release):
        n = len(sound)
        shape = np.minimum(1, np.arange(n) / max(1, attack * RATE))
        return sound * shape * np.minimum(1, (n - np.arange(n)) / max(1, release * RATE))

    def noise(self, seconds, low, high):
        size = round(seconds * RATE)
        spectrum = np.fft.rfft(self.rng.standard_normal(size))
        f = np.fft.rfftfreq(size, 1 / RATE)
        return np.fft.irfft(spectrum * (f > low) * (f < high), size)

    def drums(self, time, bar_full, fill):
        for beat in range(4):
            at = time + beat * 0.5
            t = np.arange(round(0.32 * RATE)) / RATE
            kick = np.sin(2 * np.pi * (46 * t + 105 / 28 * (1 - np.exp(-28 * t)))) * np.exp(-9 * t)
            self.add("kick", at, 0.95 * kick)
            if bar_full and beat % 2:
                t = np.arange(round(0.25 * RATE)) / RATE
                clap = self.noise(0.25, 900, 9000) * np.exp(-17 * t)
                self.add("clap", at, 0.30 * clap + 0.25 * np.sin(2 * np.pi * 190 * t) * np.exp(-24 * t))
        for eighth in range(8):
            t = np.arange(round(0.09 * RATE)) / RATE
            loud = 0.10 if eighth % 2 else 0.05
            if bar_full or eighth % 2:
                self.add("hat", time + eighth * 0.25, loud * self.noise(0.09, 7000, 16000) * np.exp(-45 * t), 0.25)
        if fill:
            for i in range(8):
                t = np.arange(round(0.12 * RATE)) / RATE
                self.add("clap", time + 1 + i * STEP, (0.08 + 0.025 * i) * self.noise(0.12, 700, 8000) * np.exp(-28 * t))

    def band(self, time, chord, bar, full, key):
        pitches = [p + key for p in CHORDS[chord]]
        for i, pitch in enumerate(pitches):
            for voice, cents in enumerate((-11, -4, 5, 12)):
                sound = self.saw(hz(pitch - (12 if pitch > 9 else 0)) * 2 ** (cents / 1200), BAR + 0.1, 3200 if full else 1500)
                self.add("pad", time, self.fade(sound, 0.05, 0.12) * 0.030, (-0.8, 0.5, -0.4, 0.8)[voice])
        root = pitches[0] - 24 - (12 if pitches[0] > 7 else 0)
        for i in range(8):
            sound = self.saw(hz(root + (12 if full and i % 4 == 3 else 0)), 0.22, 700)
            t = np.arange(len(sound)) / RATE
            sound = np.tanh(1.4 * sound * np.exp(-5 * t)) + 0.6 * np.sin(2 * np.pi * hz(root) * t)
            self.add("bass", time + i * 0.25, 0.22 * self.fade(sound, 0.004, 0.02))
        if full or bar % 2:
            order = (0, 1, 2, 1, 2, 0, 1, 2, 0, 2, 1, 2, 0, 1, 2, 1)
            for i, which in enumerate(order):
                sound = self.saw(hz(pitches[which] + 12), 0.16, 5200)
                t = np.arange(len(sound)) / RATE
                self.add("arp", time + i * STEP, 0.075 * self.fade(sound * np.exp(-17 * t), 0.002, 0.02), -0.6 if i % 2 else 0.6)

    def voice(self, notes, offset, key):
        """A singing synthesizer: harmonics shaped by the formants of the vowel."""
        for line in notes:
            for i, (at, length, pitch, _, text) in enumerate(line):
                seconds = length * STEP * 0.97 + 0.06
                t = np.arange(round(seconds * RATE)) / RATE
                before = line[i - 1][2] if i and at - sum(line[i - 1][:2]) < 2 else pitch
                glide = pitch + (before - pitch) * np.exp(-t * 32)
                vibrato = 0.22 * np.sin(2 * np.pi * 5.6 * t) * np.clip((t - 0.28) * 3, 0, 1)
                vowel = next((c for c in text.lower() if c in VOWELS), "a")
                for cents, pan, gain in ((0, 0, 1.0), (-9, -0.7, 0.45), (8, 0.7, 0.45)):
                    f = hz(glide + vibrato + cents / 100)
                    phase = 2 * np.pi * np.cumsum(f) / RATE
                    sound = np.zeros(len(t))
                    for k in range(1, int(min(30, 7500 / hz(pitch)))):
                        weight = sum(
                            g * np.exp(-(((k * hz(pitch) - center) / (90 + center * 0.10)) ** 2))
                            for center, g in VOWELS[vowel]
                        )
                        sound += (weight + 0.10 / k) * np.sin(k * phase)
                    breath = self.noise(len(t) / RATE, 2500, 7000) * 0.010 * np.exp(-t * 14)
                    self.add("voice", offset + at * STEP, gain * 0.17 * self.fade(sound + breath, 0.018, 0.07), pan)

    def mix(self, levels):
        kicks = self.stems.get("kick")
        duck = np.ones(self.n)
        if kicks is not None:
            step = int(0.5 * RATE)
            t = np.arange(self.n) % step / RATE
            quiet = np.repeat([np.abs(kicks[:, i : i + step]).max() < 0.01 for i in range(0, self.n, step)], step)[: self.n]
            duck = np.where(quiet, 1.0, 1 - 0.55 * np.exp(-t * 9))
        dry = np.zeros((2, self.n))
        wet = np.zeros((2, self.n))
        sends = dict(voice=0.30, clap=0.25, arp=0.35, pad=0.22)
        for name, stem in self.stems.items():
            stem = stem * levels.get(name, 1.0)
            if name in ("pad", "bass", "arp"):
                stem = stem * duck
            if name in ("arp", "voice"):  # an echo on dotted eighths, from side to side
                for repeat, gain in ((1, 0.30), (2, 0.13)):
                    shift = int(repeat * 3 * STEP * RATE)
                    late = np.zeros_like(stem)
                    late[:, shift:] = stem[::-1, :-shift] if repeat % 2 else stem[:, :-shift]
                    stem = stem + gain * (0.5 if name == "voice" else 1.0) * late
            dry += stem
            wet += sends.get(name, 0.0) * stem
        size = int(2.2 * RATE)
        t = np.arange(size) / RATE
        for side in (0, 1):
            room = np.random.default_rng(side + 5).standard_normal(size) * np.exp(-t * 3.4)
            spectrum = np.fft.rfft(room)
            f = np.fft.rfftfreq(size, 1 / RATE)
            room = np.fft.irfft(spectrum * (f > 250) / (1 + (f / 4500) ** 2), size)
            room /= np.sqrt((room**2).sum())
            n = 1 << int(np.ceil(np.log2(self.n + size)))
            dry[side] += np.fft.irfft(np.fft.rfft(wet[side], n) * np.fft.rfft(room, n), n)[: self.n]
        loud = np.tanh(dry * 1.35)
        return 0.93 * loud / np.abs(loud).max()


def color(hue, saturation, value):
    return np.array(colorsys.hsv_to_rgb((hue % 360) / 360, saturation, value))


def blend(base, paint, amount):
    return base + (np.asarray(paint) - base) * np.clip(amount, 0, 1)[..., None]


def picture(kind, hue, width, height, seed=0, time=0.0):
    """An invented cover, or one frame of a video, as RGB bytes."""
    rng = np.random.default_rng(seed)
    y, x = np.mgrid[0:height, 0:width].astype(np.float32)
    u = (x - width / 2) / height
    v = y / height
    top, low = color(hue + 25, 0.75, 0.22), color(hue - 15, 0.70, 0.80)
    image = top + (low - top) * v[..., None] ** 1.3
    soft = 1.5 / height
    disc = lambda cx, cy, r, s=1.0: (r - np.hypot(u - cx, v - cy)) / (soft * s) + 0.5
    light = color(hue + 12, 0.35, 1.0)
    if kind == "neon":
        horizon = 0.60
        for i in range(90):
            column, row = rng.integers(3, width - 3), rng.integers(3, height // 2)
            b, a = np.mgrid[-3:4, -3:4]
            glow = np.exp(-(a**2 + b**2) / 1.7) * (0.6 + 0.4 * np.sin(time * 2 + i))
            spot = (slice(row - 3, row + 4), slice(column - 3, column + 4))
            image[spot] = blend(image[spot], light, glow)
        sun = color(35, 0.75, 1.0) + (color(325, 0.8, 1.0) - color(35, 0.75, 1.0)) * np.clip((v - 0.2) / 0.4, 0, 1)[..., None]
        stripes = ((v * 26 - time * 0.35) % 1.0) > np.clip((v - 0.36) * 2.6, 0, 0.8)
        glow = np.exp(-np.maximum(0, np.hypot(u, v - 0.42) - 0.24) * 7) * 0.55
        image = blend(image, color(330, 0.7, 1.0), glow)
        image = blend(image, sun, np.clip(disc(0, 0.42, 0.24), 0, 1) * stripes * (v < horizon))
        ridge = horizon - 0.05 - 0.05 * np.abs(np.sin(u * 5 + 1.3)) - 0.03 * np.abs(np.sin(u * 13))
        image = blend(image, color(262, 0.8, 0.14), ((v > ridge) & (np.abs(u) > 0.27)) * np.clip((np.abs(u) - 0.27) * 12, 0, 1))
        depth = np.maximum(v - horizon, 1e-4)
        floor = v > horizon
        image = np.where(floor[..., None], color(265, 0.85, 0.12) * (1 - 0.5 * (v - horizon)[..., None]), image)
        across = np.abs((u / depth * 0.8 + 0.5) % 1.0 - 0.5) * depth / 0.8
        along = np.abs((0.22 / depth + time * 1.0) % 1.0 - 0.5) * depth * 2.2 / (0.22 / depth)
        lines = np.exp(-((across / 0.0018) ** 2)) + np.exp(-((along / 0.0035) ** 2))
        image = blend(image, color(185, 0.75, 1.0), floor * np.clip(lines, 0, 1) * np.clip(depth * 7, 0, 0.95))
        image = blend(image, color(320, 0.6, 1.0), np.exp(-((np.abs(v - horizon) / 0.006) ** 2)) * 0.8)
    elif kind == "rays":
        angle = np.arctan2(v - 1.05, u) + time * 0.05
        image = blend(image, light, ((angle * 9 / np.pi) % 1.0 > 0.5) * 0.35)
        for cx, cy, size in ((-0.18, 0.40, 0.20), (0.16, 0.27, 0.12), (0.20, 0.62, 0.09)):
            a, b = (u - cx) / size, (v - cy) / size
            wing = (np.abs(b + 0.45 * a) < 0.42 * (0.8 - a) / 1.3) & (a > -0.8) & (a < 0.8)
            image = blend(image, [1, 0.98, 0.94], wing * np.where(b + 0.45 * a > 0, 0.72, 1.0))
    elif kind == "hills":
        image = blend(image, light, disc(0.12, 0.40, 0.14, 2))
        for i in range(5):
            edge = 0.50 + 0.10 * i + 0.05 * np.sin(u * (3 + i) + i * 2.1 + time * 0.1)
            image = blend(image, color(hue - 10 * i, 0.75, 0.62 - 0.11 * i), (v - edge) / soft)
    elif kind == "bolt":
        points = [(-0.05, 0.05), (0.09, 0.33), (-0.06, 0.40), (0.10, 0.72), (-0.02, 0.76), (0.06, 1.0)]
        distance = np.full(u.shape, 9.0)
        for (ax, ay), (bx, by) in zip(points, points[1:]):
            t = np.clip(((u - ax) * (bx - ax) + (v - ay) * (by - ay)) / ((bx - ax) ** 2 + (by - ay) ** 2), 0, 1)
            distance = np.minimum(distance, np.hypot(u - ax - t * (bx - ax), v - ay - t * (by - ay)))
        image = blend(image, light, np.exp(-distance * 9) * 0.8)
        image = blend(image, [1, 1, 0.92], (0.016 - distance) / soft)
    elif kind == "stairs":
        for i in range(7):
            shade = color(hue - 9 * i, 0.72, 0.95 - 0.10 * i)
            image = blend(image, shade, (u > -0.5 + 0.13 * i) * (v > 0.90 - 0.11 * i) * 1.0)
        image = blend(image, light, (np.abs(u - 0.36) < 0.06) * (v > 0.02) * (v < 0.24) * 1.0)
    elif kind == "moon":
        image = blend(image * 0.7, light, np.exp(-np.maximum(0, np.hypot(u - 0.08, v - 0.36) - 0.2) * 9) * 0.5)
        image = blend(image, [1, 0.96, 0.82], disc(0.08, 0.36, 0.2, 2))
        for i in range(26):
            cx, size = rng.uniform(-1, 1), rng.uniform(0.18, 0.42)
            tree = (np.abs(u - cx) < (v - (1.02 - size)) * 0.32) & (v > 1.02 - size)
            image = blend(image, color(hue + 10, 0.7, rng.uniform(0.05, 0.16)), tree * 1.0)
    elif kind == "bokeh":
        for i in range(34):
            cx, cy, r = rng.uniform(-0.9, 0.9), rng.uniform(0.1, 1), rng.uniform(0.03, 0.13)
            image = blend(image, color(hue + rng.uniform(-60, 60), 0.45, 1.0), np.clip(disc(cx, cy, r, 4), 0, 1) * rng.uniform(0.15, 0.55))
    elif kind == "pixels":
        cell = 1 / 14
        i, j = np.floor(u / cell).astype(int), np.floor(v / cell).astype(int)
        noise = np.modf(np.abs(np.sin(i * 12.9898 + j * 78.233 + seed) * 43758.5453))[0]
        image = blend(image, light, (noise > 0.70) * 0.55)
        heart = ["0110110", "1111111", "1111111", "0111110", "0011100", "0001000"]
        for row, bits in enumerate(heart):
            for column, bit in enumerate(bits):
                if bit == "1":
                    image = blend(image, [1.0, 0.95, 0.98], ((i == column - 3) & (j == row + 4)) * 1.0)
    else:  # waves
        for i in range(9):
            edge = 0.18 + 0.09 * i + 0.045 * np.sin(u * 7 + i * 0.9 + time * 0.8)
            image = blend(image, color(hue - 11 * i, 0.72, 0.95 - 0.07 * i), (v - edge) / soft)
    image = image * (1 - 0.35 * np.clip(np.hypot(u, v - 0.5) - 0.35, 0, 1)[..., None])
    return (np.clip(image, 0, 1) * 255).astype(np.uint8)


def ffmpeg(*arguments, **options):
    subprocess.run(["ffmpeg", "-y", "-v", "error", *map(str, arguments)], check=True, **options)


def save_picture(path, pixels):
    height, width, _ = pixels.shape
    raw = ["-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{width}x{height}", "-i", "-"]
    ffmpeg(*raw, "-frames:v", 1, "-q:v", 3, path, input=pixels.tobytes())


def video_frame(arguments):
    return picture(*arguments).tobytes()


def save_video(path, kind, hue, seconds, fps=30):
    width, height = 1280, 720
    raw = ["-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{width}x{height}", "-r", fps, "-i", "-"]
    command = ["ffmpeg", "-y", "-v", "error", *raw, "-c:v", "libx264", "-preset", "medium", "-crf", 20, "-g", 60, "-pix_fmt", "yuv420p", path]
    encoder = subprocess.Popen(list(map(str, command)), stdin=subprocess.PIPE)
    frames = ((kind, hue, width, height, 1, frame / fps) for frame in range(int(seconds * fps)))
    with ProcessPoolExecutor(6) as pool:
        for pixels in pool.map(video_frame, frames, chunksize=8):
            encoder.stdin.write(pixels)
    encoder.stdin.close()
    assert encoder.wait() == 0


def save_song(out, song):
    title, artist, group, year, genre, hue, kind, words = song
    composed = words is None
    folder = out / group / f"{artist} - {title}"
    folder.mkdir(parents=True, exist_ok=True)
    seed = sum(map(ord, title))
    if composed:
        plan = DRAGONLIGHT
    else:
        key = seed % 7 - 3
        progression = [["Am", "F", "C", "G"], ["C", "G", "Am", "F"], ["F", "G", "C", "Am"], ["Dm", "G", "C", "Am"]][seed % 4]
        plan = dict(lines=improvise(title, words, key), chords=progression * 7, full=(10, 26), key=key)
    notes = note_events(plan["lines"], 0)
    intro = 2  # bars before the first word
    seconds = len(plan["chords"]) * BAR + 2.5
    studio = Studio(seconds, seed)
    for bar, chord in enumerate(plan["chords"]):
        full = plan["full"][0] <= bar < plan["full"][1]
        studio.band(bar * BAR, chord, bar, full, plan["key"])
        if 2 <= bar < len(plan["chords"]) - 2:
            studio.drums(bar * BAR, full or bar >= 4, bar in (9, 19, 21))
    studio.voice(notes, intro * BAR, 0)
    sound = studio.mix(dict(voice=1.25, pad=1.0, arp=1.0, kick=0.85))
    raw = ["-f", "f32le", "-ar", RATE, "-ac", 2, "-i", "-"]
    ffmpeg(*raw, "-b:a", "192k", folder / "song.mp3", input=sound.T.astype(np.float32).tobytes())

    save_picture(folder / "cover.jpg", picture(kind, hue, 800, 800, seed))
    tags = {"TITLE": title, "ARTIST": artist, "LANGUAGE": "English", "GENRE": genre, "YEAR": year, "BPM": 120, "GAP": int(intro * BAR * 1000), "AUDIO": "song.mp3", "COVER": "cover.jpg"}
    if composed:
        save_video(folder / "video.mp4", kind, hue, seconds)
        tags["VIDEO"] = "video.mp4"
    else:
        save_picture(folder / "background.jpg", picture(kind, hue, 1920, 1080, seed))
        tags["BACKGROUND"] = "background.jpg"
    chart = [f"#{tag}:{value}" for tag, value in tags.items()]
    for number, line in enumerate(notes):
        chart += [f"{'*' if golden else ':'} {at} {length} {pitch} {text}" for at, length, pitch, golden, text in line]
        if number + 1 < len(notes):
            chart.append(f"- {line[-1][0] + line[-1][1] + 1}")
    (folder / f"{artist} - {title}.txt").write_text("\n".join([*chart, "E", ""]), encoding="utf-8")
    return f"{artist} - {title}: {seconds:.0f} s"


def main():
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    out = Path(sys.argv[1])
    songs = [("Dragonlight", "Canti & the Embers", "Pop", 2024, "Synth-Pop", 285, "neon", None), *OTHERS]
    with ProcessPoolExecutor(8) as pool:
        for line in pool.map(save_song, [out] * len(songs), songs):
            print(line)


if __name__ == "__main__":
    main()
