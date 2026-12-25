#!/usr/bin/env python3
"""Make "Two Lanterns High", the duet of the film about the song editor.

    python3 promo/make_duet.py OUTPUT_FOLDER

Two singers signal each other with lanterns across a harbour. The song is written
note by note, and the pictures of the film are cut to it: bars take two seconds,
line n of the lyrics covers the seconds 4n to 4n + 4. Everything is computed here
and always comes out the same; nothing is taken from anywhere else. Needs NumPy
and the ffmpeg command.

The folder gets the finished duet and a rough solo draft with mistakes made on
purpose, which the film corrects in the editor.
"""
from concurrent.futures import ProcessPoolExecutor
from functools import lru_cache
from pathlib import Path
import subprocess
import sys

import numpy as np

sys.dont_write_bytecode = True  # no __pycache__ in the repository
from make_songs import BAR, RATE, STEP, VOWELS, Studio, blend, ffmpeg, hz, note_events, save_picture  # noqa: E402

TITLE, ARTIST = "Two Lanterns High", "Canti & the Embers"
INTRO = 2 * BAR  # seconds before the first word
END, SECONDS = 78.0, 78.4  # the sound has faded away, the files end
MP3_DELAY = 1105  # samples that an MP3 encoder and decoder add in front

# Number of the line: syllables (a dash joins, "*" is golden), then start, length and
# pitch of each, then how it sounds (see SOUNDS). A line has 32 beats, two bars.
CANTI = {
    1: ("Night is fal-ling on the *bay", "0 4 6 10 12 14 16", "4 2 4 2 2 2 12", "3 2 7 5 3 2 0", "nAt iz fo liN on Du bE"),
    2: ("I can see your win-dow glow", "0 2 4 8 10 12 16", "2 2 4 2 2 3 12", "7 5 10 7 8 7 5", "A kcn sI yor win dO glO"),
    3: ("Half the wa-ter in be-tween", "0 4 6 10 12 14 16", "4 2 4 2 2 2 12", "3 2 7 5 3 5 3", "hcf Du wo tR in bI twIn"),
    4: ("Light a lan-tern, let me *know", "0 4 6 10 12 14 16", "4 2 4 2 2 2 12", "5 3 8 7 5 3 2", "lAt u lcn tRn let mI nO"),
    9: ("Can you see me, can you see me", "0 2 4 6 12 14 16 20", "2 2 2 5 2 2 4 9", "0 3 5 8 8 10 12 7", "kcn yU sI mI kcn yU sI mI"),
    11: ("One light here", "0 4 8", "3 3 6", "5 8 12", "wun lAt hIr"),
    12: ("Two *lan-terns *high a-bove the sea", "0 3 6 8 14 16 19 22", "3 3 2 5 2 3 3 7", "7 12 10 15 15 14 12 10", "tU lcn tRnz hA u buv Du sI"),
    13: ("One burns for *you, one burns for me", "0 3 6 8 14 16 19 22", "3 3 2 5 2 3 3 7", "8 10 8 12 12 10 7 5", "wun bRnz for yU wun bRnz for mI"),
    14: ("Two *lan-terns *high and no-thing more", "0 3 6 8 14 16 19 22", "3 3 2 5 2 3 3 7", "7 12 10 15 12 14 15 14", "tU lcn tRnz hA cnd nu TiN mor"),
    15: ("They lead the *way un-til the *shore", "0 3 6 8 14 16 18 20", "3 3 2 5 2 2 2 9", "8 10 12 15 15 14 12 10", "DE lId Du wE un til Du Sor"),
    16: ("Two lan-terns *high", "0 3 6 8", "3 3 2 21", "7 12 10 15", "tU lcn tRnz hA"),
}
EMBER = {
    5: ("Here's my an-swer, warm and bright", "0 4 6 10 12 14 16", "4 2 4 2 2 2 12", "-5 -5 -9 -7 -5 -2 0", "hIrz mA cn sR worm cnd brAt"),
    6: ("Swing-ing slow-ly, left to *right", "0 2 4 8 10 13 16", "2 2 4 2 3 3 12", "-2 -5 -2 -5 -2 0 2", "swiN iN slO lI left tU rAt"),
    7: ("Ev-ery wave is on our side", "0 2 4 8 10 13 16", "2 2 4 2 3 3 12", "3 5 3 0 3 5 7", "ev rI wEv iz on ar sAd"),
    8: ("Count to three and cross the *night", "0 4 8 12 14 18 20", "3 3 4 2 4 2 9", "0 3 7 7 5 3 5", "kWnt tU TrI cnd kros Du nAt"),
    10: ("Clear as mor-ning, clear as *day", "0 2 4 6 12 14 16", "2 2 2 5 2 2 12", "-4 -2 0 3 0 2 3", "klIr cz mor niN klIr cz dE"),
    11: ("and one light there", "16 18 20 24", "2 2 3 5", "-2 -2 2 5", "cnd wun lAt Der"),
    12: ("Hold on, hold on", "0 10 16 24", "8 5 7 5", "3 7 5 2", "hOld on hOld on"),
    13: ("I'm on my *way", "0 4 13 16", "3 8 3 12", "0 3 5 2", "Am on mA wE"),
    14: ("Row on, row on", "0 10 16 24", "8 5 7 5", "3 7 7 5", "rO on rO on"),
    15: ("To-geth-er *now", "0 4 13 16", "3 8 3 12", "0 3 7 5", "tU geD R nW"),
    16: ("Two lan-terns *high", "0 3 6 8", "3 3 2 21", "3 3 2 7", "tU lcn tRnz hA"),
}

# Bass note and the voices above it.
CHORDS = {
    "Cm9": (-24, (-9, -5, -2, 2)), "Cm": (-24, (-5, 0, 3, 7)), "AbM7": (-28, (-9, -5, 0, 3)), "Ab": (-28, (-4, 0, 3, 8)),
    "Eb": (-21, (-9, -5, -2, 3)), "Eb/G": (-29, (-5, -2, 3, 7)), "Eb/Bb": (-26, (-5, -2, 3, 7)), "Eb9": (-33, (-9, -2, 3, 5, 7, 10)),
    "Bb": (-26, (-7, -2, 2, 5)), "Bb4": (-26, (-7, -2, 3, 5)), "Fm7": (-31, (-7, -4, 0, 3)), "Gm7": (-29, (-5, -2, 2, 5)),
}
# Chords of the bars, drums, bass, arpeggio, stabs, brightness of the pads in Hz, energy.
SECTIONS = [
    ("Cm9 AbM7", "none", "long", "drops", "", 1100, 0.74),
    ("Cm9 AbM7 Eb Bb", "soft", "long", "drops", "", 1100, 0.76),
    ("Cm9 AbM7 Fm7 Bb", "light", "walk", "drops", "", 1400, 0.80),
    ("Cm9 AbM7 Eb", "steady", "eighths", "steps", "", 1700, 0.77),
    ("Bb", "build", "eighths", "steps", "", 2400, 0.80),
    ("Ab Eb Cm Bb", "full", "octaves", "stream", "answer", 3000, 0.89),
    ("Fm7 Cm9", "none", "long", "drops", "", 1500, 0.72),
    ("AbM7 Eb/G", "heart", "walk", "steps", "", 1900, 0.78),
    ("Fm7", "march", "eighths", "steps", "", 2400, 0.80),
    ("Bb", "roll", "pulse", "stream", "", 3600, 0.82),
    ("Eb Gm7 Ab Bb Eb Gm7 Ab Bb", "chorus", "gallop", "stream", "hook", 4200, 1.06),
    ("Cm Eb/Bb", "chorus", "gallop", "stream", "hook", 4200, 1.0),
    ("Ab Eb/G Fm7", "chorus", "octaves", "stream", "hook", 3600, 0.92),
    ("Bb4", "last", "pulse", "steps", "", 3000, 0.84),
    ("Eb9", "none", "", "", "", 2600, 0.95),
]
# How loudly the lines are sung.
FORCE = dict(zip(range(1, 17), (0.78, 0.78, 0.82, 0.82, 0.84, 0.86, 1.31, 1.33, 1.20, 1.28, 1.12, 1.32, 1.32, 1.32, 1.32, 1.30)))
# Loudness of every sixteenth of a bar from 1 to 9.
DRUMS = {
    "none": {},
    "soft": dict(kick="7.......6.......", hat="..5...5...5...52", tick="....4.......4..."),
    "light": dict(kick="7.....4.7.......", hat="3.6.3.6.3.6.3.63", snare="....4.......4..."),
    "steady": dict(kick="8...8...8...8...", hat="2.5.2.5.2.5.2.53", snare="....6.......6...", tick="..2..2....2..2.."),
    "build": dict(kick="8...8...8.8.8...", hat="2.5.2.5.3535353.", snare="2.2.3.3.4455667.", tom="........5..5.67."),
    "full": dict(kick="9...9...9...9...", hat="3254325432543254", open="..5...5...5...5.", snare="....8.......8..1", clap="....7.......7..."),
    "heart": dict(kick="6.......6.......", hat="1.2.1.2.1.3.1.3."),
    "march": dict(kick="7...7...7...7...", hat="2.4.2.4.2.4.2.4.", snare="2..2..2.3..3..34"),
    "roll": dict(kick="7...7...7.7.....", snare="33334444556677..", tom="........4.5.6..."),
    "chorus": dict(kick="9...9...9...9..3", hat="4365436543654365", open="..7...7...7...7.", snare="....9.......9..2", clap="....9.......9..."),
    "last": dict(kick="9...9...9.......", open="..6...6.........", snare="....8...3.4.5678", clap="....8...........", tom="........6..6.7.8"),
}
# 0 is the root, 8 the octave above, a dash holds the note.
BASSES = {
    "": "", "long": "0-------------0-", "walk": "0-----0-0---0-8-", "eighths": "0-0-0-0-0-0-0-8-", "octaves": "0-8-0-8-0-8-0-88",
    "gallop": "0--0--8-0--0--80", "pulse": "0-0-0-0-0-0-0-..",
}
# Voices of the chord, "a" to "h" are the same an octave higher.
ARPS = {"": "", "drops": "1..3..a.3..2..3.", "steps": "1.3.2.a.3.2.3.a.", "stream": "13a231ab3a2b13ab"}
STABS = {"": "", "hook": "9--7--9-9-----6-", "answer": "8-----6-7-------"}
# The signature: the hook of the chorus, sent by one lantern and answered by the other.
BELLS = [  # bar, side, beats, pitches
    (0, -1, "0 3 6 8", "19 24 22 27"), (1, 1, "0 3 6 8 14", "15 12 10 7 10"),
    (3, -1, "13 14 15", "12 15 19"), (5, 1, "13 14 15", "10 14 17"), (7, -1, "13 14 15", "12 15 19"),
    (11, 1, "13 14 15", "12 15 19"), (18, -1, "11 12 14", "24 27 22"), (19, 1, "13 14 15", "19 15 22"),
    (20, -1, "11 12 14", "24 27 22"), (21, 1, "13 14 15", "19 22 27"),
    (34, -1, "0 3 6 8", "19 24 22 27"), (35, 1, "0 3 6 8", "27 26 24 22"), (36, -1, "0 3 6 8", "20 24 22 27"),
    (37, 1, "0 4 8 12", "27 24 22 20"), (38, 0, "0 0 0 2 4", "15 19 22 27 31"),
]

# Formants of the sounds in Hz with their strength, vowels first.
SOUNDS = {
    "a": VOWELS["a"], "e": VOWELS["e"], "I": VOWELS["i"], "o": VOWELS["o"], "U": VOWELS["u"],
    "c": ((720, 1.0), (1650, 0.5), (2500, 0.25)), "i": ((400, 1.0), (1950, 0.42), (2600, 0.25)),
    "u": ((640, 1.0), (1250, 0.5), (2500, 0.2)), "R": ((490, 1.0), (1350, 0.5), (1800, 0.3)),
    "m": ((270, 1.0), (1000, 0.12), (2200, 0.08)), "n": ((280, 1.0), (1500, 0.14), (2500, 0.08)), "N": ((280, 1.0), (1900, 0.12), (2600, 0.08)),
    "l": ((360, 1.0), (1150, 0.25), (2700, 0.12)), "r": ((340, 1.0), (1080, 0.35), (1600, 0.2)), "w": ((310, 1.0), (640, 0.4), (2300, 0.05)),
    "y": ((290, 1.0), (2150, 0.3), (2900, 0.2)), "b": ((260, 1.0), (850, 0.2), (2200, 0.05)), "d": ((280, 1.0), (1650, 0.2), (2600, 0.1)),
}
SOUNDS |= {"v": SOUNDS["b"], "z": SOUNDS["d"], "D": SOUNDS["d"], "g": SOUNDS["y"]}
GLIDES = {"A": "aI", "E": "eI", "O": "oU", "W": "aU"}  # night, bay, glow, now
SOFT = dict(m=0.5, n=0.5, N=0.5, l=0.6, r=0.6, w=0.5, y=0.6, v=0.3, z=0.25, D=0.35, b=0.12, d=0.12, g=0.1)  # how loud the voice stays
NOISES = {  # from and to in Hz, seconds, loudness
    "s": (4200, 10000, 0.10, 0.50), "z": (4200, 9000, 0.06, 0.20), "S": (2200, 8000, 0.10, 0.50), "f": (1800, 9000, 0.08, 0.22), "T": (2500, 9000, 0.07, 0.20),
    "h": (900, 5000, 0.07, 0.26), "t": (3000, 9500, 0.045, 0.45), "k": (1500, 5500, 0.045, 0.45), "d": (2500, 7000, 0.02, 0.15), "g": (1300, 4500, 0.02, 0.15),
}


def score(voice):
    """(time, length, pitch, golden, text) of every syllable of a voice, by number of the line."""
    return {number: note_events([line[:4]], 32 * (number - 1))[0] for number, line in voice.items()}


def shaped(cut, frequency, steep=4):
    """Harmonics of a saw behind a low-pass filter."""
    k = np.arange(1, max(2, int(min(64, 15000 / frequency))))
    return 1 / k / np.sqrt(1 + (k * frequency / cut) ** steep)


def wave(frequency, seconds, harmonics, phase=0.0):
    """A tone from the strengths of its harmonics; the frequency may be a curve."""
    size = 4096
    period = np.fft.irfft(np.concatenate([[0], -0.5j * np.asarray(harmonics)]), size) * size
    turns = np.cumsum(frequency) / RATE if np.ndim(frequency) else frequency * np.arange(round(seconds * RATE)) / RATE
    return np.interp((turns + phase) % 1, np.arange(size + 1) / size, np.append(period, period[0]))


def smooth(track, width):
    """A curve without corners; its ends stay where they are."""
    shape = np.hanning(2 * width + 3)[1:-1]
    return np.convolve(np.pad(track, width, mode="edge"), shape / shape.sum(), mode="valid")


def steps(pattern):
    """(start, length, sign) of the notes in a pattern of sixteenths."""
    for at, sign in enumerate(pattern):
        if sign not in "-.":
            rest = pattern[at + 1 :]
            yield at, 1 + len(rest) - len(rest.lstrip("-")), sign


class Harbour(Studio):
    """The band of make_songs.py with more instruments, two singers and a mastering desk."""

    def __init__(self, seconds, seed):
        super().__init__(seconds, seed)
        self.kicks = []
        self.hits = {}

    # Drums. Four takes of each, so that no two neighbours are the same.
    def take(self, kind, number):
        if (kind, number) not in self.hits:
            time = lambda seconds: np.arange(round(seconds * RATE)) / RATE
            if kind == "kick":
                t = time(0.36)
                sound = np.sin(2 * np.pi * (47 * t + 118 / 30 * (1 - np.exp(-30 * t)))) * np.exp(-7.5 * t)
                sound = np.tanh(1.6 * sound) + 0.10 * self.noise(0.36, 1500, 7000) * np.exp(-160 * t)
            elif kind == "snare":
                t = time(0.30)
                sound = 0.42 * self.noise(0.30, 1200, 11000) * np.exp(-19 * t)
                sound += 0.55 * np.sin(2 * np.pi * (185 * t + 1.1 * (1 - np.exp(-40 * t)))) * np.exp(-23 * t)
            elif kind == "clap":
                t = time(0.28)
                bursts = sum(np.exp(-90 * np.maximum(0, t - d)) * (t >= d) for d in (0, 0.011, 0.023)) + 0.8 * np.exp(-16 * t) * (t >= 0.03)
                sound = 0.34 * self.noise(0.28, 900, 7500) * bursts
            elif kind == "hat":
                t = time(0.08)
                sound = 0.26 * self.noise(0.08, 7000, 15000) * np.exp(-60 * t)
            elif kind == "open":
                t = time(0.24)
                sound = 0.24 * self.noise(0.24, 6500, 14500) * np.exp(-13 * t)
            elif kind == "tick":
                t = time(0.07)
                sound = 0.5 * np.sin(2 * np.pi * 1660 * t) * np.exp(-85 * t) + 0.12 * self.noise(0.07, 2500, 7000) * np.exp(-90 * t)
            elif kind == "tom":
                t = time(0.42)
                sound = np.sin(2 * np.pi * ((150 - 22 * number) * t + 55 / 18 * (1 - np.exp(-18 * t)))) * np.exp(-8 * t)
                sound += 0.10 * self.noise(0.42, 300, 3000) * np.exp(-40 * t)
            else:  # crash
                t = time(3.4)
                sound = self.noise(3.4, 3200, 15000) * (0.16 * np.exp(-1.7 * t) + 0.14 * np.exp(-9 * t))
            self.hits[kind, number] = self.fade(sound, 0.0008, 0.02)
        return self.hits[kind, number]

    def drums(self, time, groove, energy):
        pans = dict(hat=0.28, open=-0.30, tick=-0.45)
        for kind, pattern in DRUMS[groove].items():
            for at, sign in enumerate(pattern):
                if sign != ".":
                    loud = (int(sign) / 9) ** 1.4 * (0.4 + 0.6 * energy)
                    when = time + at * STEP
                    pan = (at / 8 - 1) * 0.5 if kind == "tom" else pans.get(kind, 0.0)
                    self.add(kind, when, loud * self.take(kind, at // 2 % 4 if kind == "tom" else at % 4), pan)
                    if kind == "kick":
                        self.kicks.append((when, loud))

    # Instruments
    def pad(self, time, seconds, pitches, cut, loud, attack=0.10, release=0.30):
        for pitch in pitches:
            for cents, pan in ((-13, -0.9), (-6, 0.55), (0, 0.0), (7, -0.55), (12, 0.9)):
                f = hz(pitch + cents / 100)
                sound = wave(f, seconds + release, shaped(cut, f, 3), self.rng.random())
                drift = 1 + 0.12 * np.sin(2 * np.pi * (0.21 + 0.01 * cents) * (time + np.arange(len(sound)) / RATE))
                self.add("pad", time, 0.026 * loud * drift * self.fade(sound, attack, release), pan)

    def choir(self, time, seconds, pitches, loud, release=0.35):
        for pitch in pitches:
            k = np.arange(1, 22)
            tone = sum(g * np.exp(-(((k * hz(pitch) - center) / (110 + center * 0.13)) ** 2)) for center, g in VOWELS["a"]) + 0.03 / k
            for cents, pan in ((-10, -0.8), (3, 0.1), (11, 0.8)):
                t = np.arange(round((seconds + release) * RATE)) / RATE
                sway = 0.12 * np.sin(2 * np.pi * (4.6 + 0.04 * cents) * t + cents)
                sound = wave(hz(pitch + cents / 100 + sway), None, tone, self.rng.random())
                self.add("choir", time, 0.030 * loud * self.fade(sound, 0.16, release), pan)

    def bass(self, time, root, pattern, loud, cut):
        for at, length, sign in steps(pattern):
            pitch = root + (12 if sign == "8" else 0)
            seconds = length * STEP - 0.012
            t = np.arange(round(seconds * RATE)) / RATE
            growl = wave(hz(pitch), seconds, shaped(cut, hz(pitch))) * np.exp(-2.2 * t)
            growl += 0.6 * wave(hz(pitch + 0.07), seconds, shaped(3 * cut, hz(pitch)), 0.3) * np.exp(-14 * t)
            sound = 0.55 * np.tanh(1.5 * growl) + 0.75 * np.sin(2 * np.pi * hz(pitch if pitch > -30 else pitch + 12) * t)
            self.add("bass", time + at * STEP, 0.30 * loud * self.fade(sound, 0.005, 0.03))

    def arp(self, time, pitches, pattern, loud, cut):
        for at, _, sign in steps(pattern):
            which = "123ab".index(sign)
            pitch = pitches[which % 3 + (1 if len(pitches) > 3 else 0)] + (24 if which > 2 else 12)
            t = np.arange(round(0.42 * RATE)) / RATE
            sound = wave(hz(pitch), 0.42, shaped(cut, hz(pitch)), 0.1) * np.exp(-24 * t)
            sound += 0.6 * wave(hz(pitch + 0.06), 0.42, shaped(cut / 3, hz(pitch)), 0.6) * np.exp(-9 * t)
            self.add("arp", time + at * STEP, 0.10 * loud * self.fade(sound, 0.002, 0.05), -0.65 if at % 2 else 0.65)

    def stab(self, time, pitches, pattern, loud):
        for at, length, sign in steps(pattern):
            seconds = min(length * STEP, 0.42)
            for pitch in pitches:
                for cents, pan in ((-14, -0.85), (-5, 0.4), (6, -0.4), (13, 0.85)):
                    f = hz(pitch + 12 + cents / 100)
                    sound = wave(f, seconds, shaped(4200, f, 3), self.rng.random())
                    t = np.arange(len(sound)) / RATE
                    self.add("stab", time + at * STEP, 0.022 * loud * int(sign) / 9 * self.fade(sound * np.exp(-3.5 * t), 0.004, 0.06), pan)

    def bell(self, time, pitch, loud, pan):
        t = np.arange(round(2.6 * RATE)) / RATE
        partials = ((1, 1.0, 2.0), (2.0, 0.40, 3.0), (3.01, 0.20, 4.5), (4.07, 0.13, 7), (6.9, 0.07, 14), (9.2, 0.04, 25))
        sound = sum(g * np.sin(2 * np.pi * hz(pitch) * ratio * t) * np.exp(-decay * t) for ratio, g, decay in partials)
        self.add("bell", time, 0.20 * loud * self.fade(sound, 0.003, 0.3), pan)

    def lead(self, time, seconds, pitch, loud, before=None):
        t = np.arange(round((seconds + 0.12) * RATE)) / RATE
        curve = pitch + ((before if before is not None else pitch) - pitch) * np.exp(-t * 38)
        curve = curve + 0.16 * np.sin(2 * np.pi * 5.4 * t) * np.clip((t - 0.25) * 3, 0, 1)
        for cents, pan in ((-11, -0.6), (0, 0.0), (10, 0.6)):
            sound = wave(hz(curve + cents / 100), None, shaped(3000, hz(pitch), 3), self.rng.random())
            self.add("lead", time, 0.085 * loud * self.fade(sound, 0.012, 0.12), pan)

    # Transitions
    def riser(self, time, seconds, loud):
        """Rushing air and a tone that climb to the next section, and a cymbal played backwards."""
        t = np.arange(round(seconds * RATE)) / RATE
        x = t / seconds
        bands = np.geomspace(350, 12000, 9)
        air = sum(self.noise(seconds, low, high) * np.exp(-((x * 8.5 - i - 0.7) ** 2) / 3) for i, (low, high) in enumerate(zip(bands, bands[1:])))
        self.add("fx", time, 0.30 * loud * self.fade(air * x**1.6, 0.05, 0.015))
        for cents, pan in ((-14, -0.7), (0, 0), (14, 0.7)):
            tone = wave(hz(-2 + 12 * x**2 + cents / 100), None, shaped(2600, 460, 3), self.rng.random())
            self.add("fx", time, 0.045 * loud * self.fade(tone * x**2, 0.05, 0.015), pan)
        self.swell(time + seconds, min(seconds, 1.5), loud)

    def swell(self, end, seconds, loud):
        cymbal = self.take("crash", 0)[: round(seconds * RATE)][::-1]
        self.add("fx", end - seconds, 0.85 * loud * self.fade(cymbal, 0.02, 0.01))

    def impact(self, time, loud):
        t = np.arange(round(1.9 * RATE)) / RATE
        boom = np.sin(2 * np.pi * (34 * t + 62 / 9 * (1 - np.exp(-9 * t)))) * np.exp(-2.6 * t)
        rumble = self.noise(1.9, 40, 420) * np.exp(-5 * t)
        self.add("boom", time, loud * self.fade(0.75 * np.tanh(1.3 * boom) + 0.28 * rumble, 0.002, 0.3))
        for take, pan in ((0, -0.6), (1, 0.6)):
            self.add("crash", time, 0.9 * loud * self.take("crash", take), pan)

    # Singers
    def sing(self, stem, notes, words, force, throat, bright, sway, pan):
        """One line of a singer: harmonics of a gliding tone, shaped by formants that move from sound to sound."""
        grid = 0.004  # seconds between two positions of the mouth
        first = INTRO + notes[0][0] * STEP - 0.25
        count = round((INTRO + sum(notes[-1][:2]) * STEP + 0.30 - first) / grid)
        seconds = grid * np.arange(count)
        level, vibrato = np.zeros(count), np.zeros(count)
        pitch = np.full(count, float(notes[0][2]))
        mouth = np.tile(np.array(SOUNDS["a"], float), (count, 1, 1))
        noises = []

        def mark(begin, end, sound, loud):
            here = slice(max(0, round(begin / grid)), max(0, round(end / grid)))
            level[here] = loud
            mouth[here.start :] = SOUNDS[sound]

        for i, ((at, length, height, golden, _), word) in enumerate(zip(notes, words.split(" "))):
            start = INTRO + at * STEP - first
            joined = i > 0 and at == sum(notes[i - 1][:2])
            legato = i + 1 < len(notes) and at + length == notes[i + 1][0]
            end = start + length * STEP - (0.0 if legato else 0.03)
            vowel = next(k for k, sound in enumerate(word) if sound in "aeiouUIRc" or sound in GLIDES)
            onset, coda = word[:vowel], word[vowel + 1 :]
            loud = force * (1.10 if golden else 1.0)
            # Consonants come before the beat, so that the vowel is in time.
            when = start
            for sound in reversed(onset):
                lasts = NOISES[sound][2] if sound in NOISES else 0.060
                lasts = min(lasts, 0.07) if joined else lasts
                if sound in NOISES:
                    noises.append((when - lasts, sound, 1.0))
                mark(when - lasts, when, sound if sound in SOUNDS else (GLIDES.get(word[vowel], word[vowel])[0]), SOFT.get(sound, 0.0))
                when -= lasts
            path = GLIDES.get(word[vowel], word[vowel])
            tail = min(0.06 * len(coda), 0.35 * (end - start))
            mark(start, end - tail, path[0], loud)
            if len(path) == 2:
                mark(max(start + 0.45 * (end - start), end - tail - 0.28), end - tail, path[1], loud * 0.92)
            for k, sound in enumerate(coda):
                begin = end - tail + k * tail / len(coda)
                if sound in NOISES:
                    noises.append((begin, sound, 0.45))
                mark(begin, begin + tail / len(coda), sound if sound in SOUNDS else path[-1], SOFT.get(sound, 0.0))
            sets = round((max(when, start - 0.012) if joined else when - 0.05) / grid)
            pitch[sets:] = height  # after a rest it slides up to the note
            if not joined:
                pitch[sets:] -= 0.9 * np.exp(-np.maximum(0, seconds[sets:] - when) / 0.045)
            if length > 3:
                late = np.clip((seconds - start - 0.26) * 2.2, 0, 1) * (seconds < end + 0.1)
                vibrato = np.where(seconds >= start, late, vibrato)
        for i in range(1, count):  # the voice does not stop at once
            level[i] = max(level[i], 0.84 * level[i - 1])
        level = smooth(level, 7) * (1 + 0.05 * smooth(self.rng.standard_normal(count), 30))
        pitch = smooth(pitch, 9) + 0.25 * smooth(self.rng.standard_normal(count), 25)
        mouth = np.stack([smooth(mouth[:, i, j], 9) for i in range(3) for j in range(2)]).reshape(3, 2, count)
        n = round(count * grid * RATE)
        fine = np.arange(n) / (grid * RATE)
        place = np.arange(count)
        for cents, side, gain, late in ((0, pan, 1.0, 0.0), (-9, -0.75, 0.34, 0.013), (8, 0.75, 0.34, 0.019)):
            curve = pitch + 0.30 * smooth(vibrato, 12) * np.sin(2 * np.pi * sway * seconds + cents) + cents / 100
            f = hz(curve)
            k = np.arange(1, int(min(40, 9500 / f.min())))[:, None]
            strength = 0.035 / k
            for center, g in mouth:
                center = center * throat
                strength = strength + g * np.exp(-(((k * f - center) / (85 + 0.10 * center)) ** 2))
            strength = strength + bright * np.exp(-(((k * f - 3050 * throat) / 480) ** 2))
            strength = strength / np.sqrt((strength**2).sum(0)) ** 0.75 * level
            phase = 2 * np.pi * np.cumsum(np.interp(fine, place, f)) / RATE
            sound = sum(np.interp(fine, place, row) * np.sin(number * phase) for number, row in enumerate(strength, 1))
            if gain == 1.0:
                sound = sound + 0.05 * self.noise(n / RATE, 2600, 14000)[:n] * np.interp(fine, place, level)
            self.add(stem, first + late, 0.20 * gain * sound, side)
        for begin, sound, loud in noises:
            low, high, lasts, strong = NOISES[sound]
            hiss = self.noise(lasts + 0.02, low, high)
            x = np.arange(len(hiss)) / len(hiss)
            shape = np.exp(-7 * x) * np.minimum(1, x * 40) if lasts < 0.05 else np.sin(np.pi * x) ** 0.7
            self.add(stem, first + begin, 0.16 * loud * strong * hiss * shape, pan)

    # Desk: level, how far kicks and singers push it down, echo, room, high-pass in Hz.
    DESK = dict(
        kick=(0.74, 0, 0, 0, 0), snare=(0.95, 0, 0, 0.18, 120), clap=(0.90, 0, 0, 0.30, 300), hat=(1.10, 0, 0, 0.05, 3000),
        open=(0.95, 0.3, 0, 0.08, 3000), tick=(1.10, 0, 0.35, 0.30, 500), tom=(0.60, 0, 0, 0.22, 60), crash=(0.95, 0.15, 0, 0.25, 1500),
        boom=(0.85, 0, 0, 0.10, 0), fx=(1.10, 0, 0, 0.35, 150), bass=(0.78, 0.55, 0, 0, 34), pad=(1.20, 0.55, 0, 0.30, 170),
        choir=(1.0, 0.45, 0, 0.45, 220), arp=(2.10, 0.40, 0.45, 0.30, 300), stab=(1.90, 0.45, 0.15, 0.25, 250), bell=(1.15, 0, 0.40, 0.45, 300),
        lead=(0.65, 0.25, 0.30, 0.30, 250), canti=(1.0, 0, 0.18, 0.24, 140), ember=(1.0, 0, 0.18, 0.24, 85),
    )

    def filtered(self, stem, low):
        spectrum = np.fft.rfft(stem)
        f = np.fft.rfftfreq(self.n, 1 / RATE)
        return np.fft.irfft(spectrum / np.sqrt(1 + (low / np.maximum(f, 1e-3)) ** 6), self.n)

    def master(self, gain):
        t = np.arange(self.n) / RATE
        pump = np.zeros(self.n)
        for when, loud in self.kicks:
            start = int(when * RATE)
            size = min(self.n - start, RATE // 2)
            pump[start : start + size] = loud * np.exp(-9.5 * np.arange(size) / RATE) * np.minimum(1, np.arange(size) / 200)
        voices = np.abs(self.stems["canti"]).max(0) + np.abs(self.stems["ember"]).max(0)
        coarse = voices[: self.n // 441 * 441].reshape(-1, 441).max(1)
        sung = np.interp(np.arange(self.n) / 441, np.arange(len(coarse)), smooth(np.clip(coarse / 0.30, 0, 1), 9))
        dry, wet = np.zeros((2, self.n)), np.zeros((2, self.n))
        for name, stem in self.stems.items():
            level, duck, echo, room, low = self.DESK[name]
            stem = level * (self.filtered(stem, low) if low else stem) * (1 - duck * pump)
            if name in ("pad", "choir", "arp", "stab", "lead"):
                stem = stem * (1 - 0.36 * sung)
            for repeat in (1, 2, 3) if echo else ():  # on dotted eighths, from side to side
                shift = int(repeat * 3 * STEP * RATE)
                late = np.zeros_like(stem)
                late[:, shift:] = stem[::-1, :-shift] if repeat % 2 else stem[:, :-shift]
                wet += 0.4 * echo**repeat * late
                dry += echo**repeat * late
            dry += stem
            wet += room * stem
        size = int(2.4 * RATE)
        decay = np.arange(size) / RATE
        for side in (0, 1):
            tail = np.random.default_rng(side + 17).standard_normal(size) * np.exp(-3.0 * decay) * np.minimum(1, decay * 90)
            spectrum = np.fft.rfft(tail)
            f = np.fft.rfftfreq(size, 1 / RATE)
            tail = np.fft.irfft(spectrum * (f > 220) / (1 + (f / 5000) ** 2), size)
            tail /= np.sqrt((tail**2).sum())
            n = 1 << int(np.ceil(np.log2(self.n + size)))
            dry[side] += np.fft.irfft(np.fft.rfft(wet[side], n) * np.fft.rfft(tail, n), n)[: self.n]
        # Warmth, then a limiter that sees peaks 4 ms ahead, then the end.
        loud = dry * gain
        loud = np.where(np.abs(loud) < 0.6, loud, np.sign(loud) * (0.6 + 0.6 * np.tanh((np.abs(loud) - 0.6) / 0.6)))
        block = 44
        peaks = np.abs(loud[:, : self.n // block * block]).max(0).reshape(-1, block).max(1)
        ceiling = 0.78
        need = np.minimum(1, ceiling / np.maximum(peaks, 1e-9))
        need = np.min([np.roll(need, shift) for shift in range(-4, 5)], axis=0)
        for i in range(1, len(need)):  # it lets go slowly
            need[i] = min(need[i], need[i - 1] + 0.004)
        gains = np.interp(np.arange(self.n) / block, np.arange(len(need)) + 0.5, smooth(need, 3))
        ends = np.clip((t - MP3_DELAY / RATE) / 0.02, 0, 1) * np.cos(np.pi / 2 * np.clip((t - END + 0.9) / 0.9, 0, 1)) ** 2
        return np.clip(loud * gains, -ceiling, ceiling) * ends


def perform():
    """The whole song in stereo."""
    band = Harbour(SECONDS, sum(map(ord, TITLE)))
    bar = 0
    for chords, groove, bass, arp, stab, cut, energy in SECTIONS:
        for number, name in enumerate(chords.split(" ")):
            time = bar * BAR
            root, pitches = CHORDS[name]
            last = bar == 38
            band.drums(time, groove, energy)
            ring = (0.4, 2.0) if last else (BAR, 0.3)  # the last chord dies away
            band.pad(time, ring[0], pitches, cut, energy * (1.25 if last else 1.0), 0.02 if last or bar in (0, 14, 24) else 0.10, ring[1])
            band.bass(time, root, BASSES[bass], energy, 420 + 0.16 * cut)
            band.arp(time, pitches, ARPS[arp], energy, 700 + 1.7 * cut)
            band.stab(time, pitches, STABS[stab], energy)
            if bar in (14, 15, 16, 17) or bar >= 32:
                band.choir(time, ring[0], pitches, 0.8 if bar < 32 else 1.0, ring[1])
            bar += 1
    for number, side, beats, pitches in BELLS:
        for beat, pitch in zip(beats.split(" "), pitches.split(" ")):
            low = number in (3, 5, 7, 11, 19, 21)
            band.bell(number * BAR + int(beat) * STEP, int(pitch), 0.45 if low else 1.0, 0.55 * side)
            if 34 <= number < 38:
                band.lead(number * BAR + int(beat) * STEP, STEP * (8 if beat == "8" and number < 37 else 3), int(pitch) - 12, 0.9)
    band.bass(76, -21, "0-----------....", 1.0, 500)
    band.impact(0, 0.22)
    band.swell(4, 1.5, 0.5)
    band.riser(26, 1.90, 0.65)
    band.impact(28, 0.95)
    band.swell(44, 1.2, 0.4)
    band.riser(44.5, 3.3, 1.1)
    band.impact(48, 1.0)
    for time, loud in ((56, 0.5), (64, 0.7), (68, 0.6)):
        band.swell(time, 1.0, 0.5 * loud)
        for take, pan in ((0, -0.6), (1, 0.6)):
            band.add("crash", time, loud * band.take("crash", take), pan)
    band.riser(74, 1.93, 0.6)
    band.impact(76, 1.0)
    for stem, voice, *manner in (("canti", CANTI, 1.04, 0.05, 5.6, -0.22), ("ember", EMBER, 0.87, 0.13, 5.0, 0.22)):
        for number, notes in score(voice).items():
            band.sing(stem, notes, voice[number][4], FORCE[number], *manner)
    return band, band.master(0.70)


# Picture: u runs from left to right and is 0 in the middle, v runs down from 0 to 1.
CYAN, CORAL = np.array([0.22, 0.68, 1.0], np.float32), np.array([1.0, 0.36, 0.29], np.float32)
HORIZON = 0.585


def curve(points, x):
    """A smooth line through values at fixed places."""
    places, values = zip(*points)
    fine = np.linspace(places[0], places[-1], 400)
    return np.interp(x, fine, smooth(np.interp(fine, places, values), 18))


@lru_cache(2)
def scenery(width, height):
    """What stands still: sky, hills, water, quays and poles, and where the lanterns shine on them."""
    rng = np.random.default_rng(11)
    y, x = np.mgrid[0:height, 0:width].astype(np.float32)
    u, v = (x + 0.5 - width / 2) / height, (y + 0.5) / height
    soft = 1.3 / height
    edge = width / height / 2
    pole = edge * 0.86 - 0.03  # where the poles stand, left and right
    lamp = pole - min(0.17, 0.36 * edge)  # and where the lanterns hang
    away = np.abs(u)

    # Sky: deep blue to violet, with some light left over behind the hills.
    height_in_sky = np.clip(v / HORIZON, 0, 1)
    image = np.zeros((height, width, 3), np.float32)
    colors = [(0, (0.018, 0.026, 0.100)), (0.45, (0.055, 0.050, 0.185)), (0.80, (0.145, 0.085, 0.300)), (1, (0.300, 0.140, 0.400))]
    for channel in range(3):
        image[..., channel] = np.interp(height_in_sky, [at for at, _ in colors], [rgb[channel] for _, rgb in colors])
    haze = np.exp(-(((v - 0.20 - 0.22 * u) / 0.13) ** 2)) * (0.5 + 0.5 * np.sin(u * 5 + 1 + 2 * np.sin(v * 9 + u * 3)))
    image += haze[..., None] * np.array([0.020, 0.016, 0.050], np.float32)

    # Two rows of hills. Behind the shore lies a small town.
    far = curve([(-1, 0.475), (-0.7, 0.500), (-0.42, 0.455), (-0.2, 0.520), (0.05, 0.545), (0.3, 0.505), (0.5, 0.440), (0.75, 0.490), (1, 0.460)], u[0])
    near = curve([(-1, 0.510), (-0.6, 0.545), (-0.3, 0.572), (0, 0.581), (0.25, 0.574), (0.6, 0.530), (0.85, 0.548), (1, 0.500)], u[0])
    far, near = far + 0.004 * np.sin(u[0] * 41) + 0.003 * np.sin(u[0] * 97 + 1), near + 0.003 * np.sin(u[0] * 63 + 2) + 0.002 * np.sin(u[0] * 151)
    hills = np.clip((v - np.minimum(far, near)) / soft + 0.5, 0, 1)
    image = blend(image, [0.082, 0.058, 0.200], (v - far) / soft + 0.5)
    image = blend(image, [0.038, 0.031, 0.108], (v - near) / soft + 0.5)
    windows = []
    for _ in range(46):
        side = rng.choice([-1, 1])
        at = side * (0.10 + 0.80 * rng.random() ** 1.2)
        ground = near[min(width - 1, max(0, int((at + edge) * height)))]
        row = ground + 0.006 + (HORIZON - 0.004 - ground) * rng.random()
        warm = np.array([1.0, rng.uniform(0.62, 0.82), rng.uniform(0.30, 0.50)], np.float32)
        windows.append((at, row, warm, rng.uniform(0.25, 0.8)))
        spot = np.exp(-(((u - at) ** 2 + (v - row) ** 2) / 0.0017**2)) + 0.10 * np.exp(-np.hypot(u - at, v - row) / 0.006)
        image += (windows[-1][3] * spot * (v < HORIZON))[..., None] * warm

    # Water: the sky once more, upside down and darker.
    deep = np.clip((v - HORIZON) / (1 - HORIZON), 0, 1)
    water = (v > HORIZON).astype(np.float32)
    tint = np.array([0.150, 0.088, 0.275], np.float32) * np.exp(-3.0 * deep)[..., None] + np.array([0.014, 0.018, 0.058], np.float32)
    image = np.where(water[..., None] > 0, tint, image)
    image += (np.exp(-(((v - HORIZON) / 0.0022) ** 2)) * 0.10)[..., None] * np.array([0.7, 0.5, 1.0], np.float32)
    shine = np.zeros_like(u)  # of the windows on the water
    for at, _, _, loud in windows:
        shine += 0.16 * loud * np.exp(-(((u - at) / 0.0035) ** 2)) * np.exp(-deep * 14) * water

    # A quay, a pole with an arm and stays on each side.
    solid = np.zeros_like(u)
    top = 0.845 + 0.012 * np.clip((pole + 0.13 - away) * 8, -1, 1) ** 2
    quay = np.clip((away - (pole - 0.115 - 0.10 * np.clip(v - 0.85, 0, 1))) / soft, 0, 1) * np.clip((v - top) / soft + 0.5, 0, 1)
    thick = 0.0075 + 0.0045 * v
    solid = np.maximum(solid, np.clip((thick - np.abs(away - pole)) / soft + 0.5, 0, 1) * np.clip((v - 0.030) / soft, 0, 1) * (v < 0.86))
    arm = 0.078 + 0.05 * (away - lamp) * (pole - away) / (pole - lamp) ** 2 * -0.6
    beam = np.clip((0.0055 - np.abs(v - arm)) / soft + 0.5, 0, 1) * (away > lamp - 0.012) * (away < pole + 0.035)
    solid = np.maximum(solid, beam)

    def rope(a, b, size):
        (ax, ay), (bx, by) = a, b
        t = np.clip(((away - ax) * (bx - ax) + (v - ay) * (by - ay)) / ((bx - ax) ** 2 + (by - ay) ** 2), 0, 1)
        return np.clip((size - np.hypot(away - ax - t * (bx - ax), v - ay - t * (by - ay))) / soft + 0.5, 0, 1)

    solid = np.maximum(solid, rope((pole, 0.165), (lamp + 0.45 * (pole - lamp), 0.083), 0.0038))
    solid = np.maximum(solid, 0.75 * rope((pole, 0.04), (lamp + 0.01, 0.075), 0.0012))
    solid = np.maximum(solid, 0.75 * rope((pole, 0.05), (pole + 0.24, 0.86), 0.0013))
    solid = np.maximum(solid, 0.75 * rope((pole, 0.05), (pole - 0.085, 0.85), 0.0013))
    for post in (pole - 0.10, pole + 0.085):  # bollards
        solid = np.maximum(solid, np.clip((0.013 - np.abs(away - post)) / soft + 0.5, 0, 1) * np.clip((v - 0.815) / soft, 0, 1) * (v < 0.86))
    dark = np.maximum(solid, quay)
    planks = 0.75 + 0.25 * (np.abs(((v - top) * 26) % 1 - 0.5) < 0.42)
    image = blend(image, np.array([0.022, 0.018, 0.050], np.float32) * planks[..., None], dark)

    # How much light of the lantern on its side the things catch.
    distance = np.hypot(away - lamp, v - 0.225)
    inner = np.clip((pole + thick - away) / (2 * thick), 0, 1) ** 1.5 * (np.abs(away - pole) < thick + soft)
    upper = np.exp(-np.maximum(0, v - top) / 0.010) * quay
    rim = solid * (0.12 + 0.75 * inner + 0.60 * beam * np.clip((v - arm) / 0.004 + 0.4, 0, 1)) * np.exp(-distance / 0.30)
    rim += upper * 0.32 * np.exp(-np.abs(away - lamp) / 0.16) + 0.05 * quay * planks * np.exp(-distance / 0.45)
    ridges = np.exp(-(((v - near) / 0.006) ** 2)) * 0.10 * np.exp(-np.abs(away - lamp) / 0.25)
    stars = [
        (rng.uniform(-1.05, 1.05) * edge, 0.52 * rng.random() ** 1.15, rng.uniform(0.0010, 0.0021), rng.random() ** 2.2, rng.uniform(0, 7), rng.uniform(0.5, 1.6))
        for _ in range(230)
    ]
    return dict(
        u=u, v=v, base=image, open=(1 - hills) * (1 - dark) * (v < HORIZON), water=water * (1 - dark), deep=deep, shine=shine,
        rim=rim + ridges, dark=dark, lamp=lamp, stars=stars, first=int(HORIZON * height), grain=rng.uniform(-0.8, 0.8, (height, width, 1)).astype(np.float32),
    )


@lru_cache(1)
def singing():
    """When each voice sings, as (from, to) in seconds. Short rests between lines do not count."""
    result = []
    for voice in (CANTI, EMBER):
        spans = []
        for notes in score(voice).values():
            begin, end = INTRO + notes[0][0] * STEP, INTRO + sum(notes[-1][:2]) * STEP
            if spans and begin - spans[-1][1] < 1.0:
                spans[-1][1] = end
            else:
                spans.append([begin, end])
        result.append(spans)
    return result


def flash(time):
    """Sharp on every beat, then gone: it shows even in a small picture whether the video is in time."""
    return np.exp(-(time % 0.5) * 8.5)


def lights(time):
    """Brightness of the left and the right lantern: a voice, and a flash on every beat."""
    rest = 0.15 + 0.17 * np.clip(time - 67.6, 0, 1)  # they stay awake for the end
    return [
        rest + 0.46 * max(np.clip((time - begin) / 0.10 + 1, 0, 1) * np.clip(1 - (time - end) / 0.45, 0, 1) for begin, end in spans) + 0.58 * flash(time)
        for spans in singing()
    ]


def harbour(width, height, time):
    """One frame of the video, or the cover, as RGB bytes."""
    s = scenery(width, height)
    u, v, first = s["u"], s["v"], s["first"]
    image = s["base"].copy()
    left, right = lights(time)
    both = np.clip(min((time - 48) / 0.3, (77.5 - time) / 1.5), 0, 1)  # the chorus joins their light
    strike = sum(np.exp(-(time - at) / 0.55) * (time >= at) for at in (28, 48, 76))

    for at, row, size, bright, turn, speed in s["stars"]:
        at = (at + 0.0016 * time + 1) % 2 - 1
        x, y = (at * height + width / 2), row * height
        reach = 3
        if reach <= x < width - reach - 1 and reach <= y < height - reach - 1:
            spot = (slice(int(y) - reach, int(y) + reach + 1), slice(int(x) - reach, int(x) + reach + 1))
            glow = np.exp(-((u[spot] - at) ** 2 + (v[spot] - row) ** 2) / size**2) * s["open"][spot]
            image[spot] += (glow * (0.12 + 0.88 * bright) * (0.72 + 0.28 * np.sin(time * speed + turn)) * (1 + 0.5 * strike))[..., None] * np.float32([0.82, 0.86, 1.0])

    # A ribbon of light across the sky while both sing.
    sky = slice(0, int(0.42 * height))
    if both > 0:
        a, b = u[sky], v[sky]
        line = 0.185 + 0.030 * np.sin(a * 3.1 + time * 0.35) + 0.014 * np.sin(a * 7.7 - time * 0.55)
        folds = 0.62 + 0.38 * np.sin(a * 23 + 4 * np.sin(a * 5 + time * 0.3) + time * 0.5)
        veil = np.where(b < line, np.exp((b - line) / 0.075), np.exp(-(((b - line) / 0.030) ** 2))) * folds
        mix = np.clip(a / s["lamp"] * 0.5 + 0.5, 0, 1)[..., None]
        image[sky] += (veil * both * (0.13 + 0.07 * (left + right) / 2) * s["open"][sky])[..., None] * (CYAN * (1 - mix) + CORAL * mix + 0.12)

    # Waves: rows of light that come nearer and wander from side to side.
    a, b, deep = u[first:], v[first:], s["deep"][first:]
    near = np.log(deep + 0.055)
    bend = np.sin(a * 4.2 / (0.30 + deep) + 0.7 * time)
    one = np.sin(23 * near + 1.5 * bend - 1.25 * time)
    two = np.sin(37 * near - 2.1 * np.sin(a * 6.5 / (0.35 + deep) - 0.5 * time) - 1.9 * time + 1)
    glint = np.clip(0.42 + 0.36 * one + 0.30 * two, 0, 1.1) ** 2
    open_water = s["water"][first:]
    image[first:] += (open_water * (glint - 0.25) * 0.055 * np.exp(-2.0 * deep))[..., None] * np.float32([0.75, 0.60, 1.0])
    image[first:] += (open_water * s["shine"][first:] * (0.3 + glint))[..., None] * np.float32([1.0, 0.72, 0.42])

    swing = [0.085 * np.sin(np.pi * time / 2), 0.085 * np.sin(np.pi * time / 2 + 2.6)]  # there and back in two bars
    for side, paint, light, angle in ((-1, CYAN, left, swing[0]), (1, CORAL, right, swing[1])):
        light = light * (1 + 0.25 * strike)
        hang = side * s["lamp"]
        cx, cy = hang + 0.156 * np.sin(angle), 0.082 + 0.156 * np.cos(angle)
        # On the water
        sway = (0.010 + 0.030 * deep) * two + 0.012 * bend * deep
        wide = 0.013 + 0.050 * deep
        streak = np.exp(-(((a - cx - sway) / wide) ** 2)) * (0.10 + 1.15 * glint) * np.exp(-1.3 * deep)
        spread = 0.16 * np.exp(-(((a - cx) / (0.10 + 0.22 * deep)) ** 2)) * (0.25 + glint) * np.exp(-1.6 * deep)
        image[first:] += (open_water * (0.62 * streak + spread) * light)[..., None] * (paint * 0.92 + 0.05)
        # On quay, pole and hills, and in the air
        half = u < 0 if side < 0 else u > 0
        image += (s["rim"] * half * light)[..., None] * paint
        far = (u - cx) ** 2 + (v - cy) ** 2
        halo = (0.42 * np.exp(-far / 0.0064) + 0.21 / (1 + far / 0.0075) ** 1.35) * light + 0.20 * flash(time) * np.exp(-far / 0.022)
        image += halo[..., None] * paint * (1 - 0.35 * s["dark"])[..., None]
        lantern(image, u, v, hang, angle, paint, light, height)
        rowing(image, u, v, side, paint, light, time)
        embers(image, u, v, cx, cy - 0.07, side, paint, time, 0.55 + 0.45 * both, s["open"])

    image += 0.020 * strike * np.exp(-((u / 0.9) ** 2))[..., None] * np.float32([0.7, 0.6, 1.0])
    image *= (1 - 0.30 * np.clip(np.hypot(0.75 * u, v - 0.5) - 0.35, 0, 1))[..., None]
    image = np.where(image > 0.72, 0.72 + 0.28 * np.tanh((image - 0.72) / 0.28), image)
    return (np.clip(image * 255 + s["grain"], 0, 255) + 0.5).astype(np.uint8)


def lantern(image, u, v, hang, angle, paint, light, height):
    """A ship's lantern on a chain, turned around the end of the arm."""
    scale = 1.18
    rows = slice(int(0.06 * height), int(0.36 * height))
    middle = int(hang * height + image.shape[1] / 2)
    place = (rows, slice(max(0, middle - int(0.12 * height)), middle + int(0.12 * height)))
    x, y = (u[place] - hang) / scale, (v[place] - 0.082) / scale
    a = x * np.cos(angle) - y * np.sin(angle)
    b = x * np.sin(angle) + y * np.cos(angle) - 0.132  # 0 in the middle of the glass
    soft = 1.3 / height / scale
    box = lambda wide, up, down: np.clip((wide - np.abs(a)) / soft + 0.5, 0, 1) * np.clip((b - up) / soft + 0.5, 0, 1) * np.clip((down - b) / soft + 0.5, 0, 1)
    belly = 0.036 + 0.010 * np.cos(np.clip(b / 0.046, -1, 1) * np.pi / 2)
    metal = np.float32([0.030, 0.026, 0.055]) + paint * 0.10 * light
    glass = box(belly, -0.046, 0.046)
    heart = np.exp(-((a / 0.017) ** 2 + ((b - 0.006) / 0.027) ** 2))
    fill = paint * (0.30 + 0.62 * light) * (0.62 + 0.38 * np.cos(a / belly * 1.3))[..., None] + (heart * (0.45 + 0.75 * light))[..., None]
    part = blend(image[place], fill, glass)
    ribs = sum(np.exp(-(((a - at * belly) / 0.0021) ** 2)) for at in (-0.98, -0.42, 0.42, 0.98)) * (np.abs(b) < 0.048)
    part = blend(part, metal, 0.85 * ribs)
    roof = np.clip((0.050 - 0.95 * np.clip(-0.046 - b, 0, 1) * 1.25 - np.abs(a)) / soft + 0.5, 0, 1) * (b <= -0.046) * (b > -0.078)
    ring = np.exp(-(((np.hypot(a, b + 0.088) - 0.009) / 0.0022) ** 2))
    chain = np.exp(-((a / 0.0017) ** 2)) * (b < -0.096) * (b > -0.135) * (0.65 + 0.35 * np.sin(b * 900))
    for shape in (roof, box(0.050, -0.052, -0.044), box(0.043, 0.044, 0.051), box(0.030, 0.050, 0.060)):
        part = blend(part, metal, shape)
    part = blend(part, metal + paint * 0.32 * light, np.maximum(ring, chain))
    image[place] = part


def rowing(image, u, v, side, paint, light, time):
    """A small boat that sets out when the song lifts off and meets the other one at the last chord."""
    height, width = u.shape
    way = np.clip((time - 28) / 48, 0, 1)
    cx = side * (0.045 + (min(0.50, 0.30 * width / height) - 0.045) * (1 - way * way * (3 - 2 * way)))
    cy = 0.652 + 0.0022 * np.sin(2.1 * time + side)
    shown = np.clip((time - 28) / 2, 0, 1)
    if shown == 0:
        return
    row, column = int(cy * height), int(cx * height + width / 2)
    reach = int(0.10 * height)
    place = (slice(row - reach, row + reach), slice(column - reach, column + reach))
    a, b = -side * (u[place] - cx), v[place] - cy  # the bow points to the middle
    soft = 1.3 / height
    stroke = 0.5 + 0.5 * np.sin(np.pi * time)  # one pull a bar
    inside = lambda distance: np.clip(-distance / soft + 0.5, 0, 1)
    hull = inside(np.maximum(np.abs(a) - 0.034 + 0.9 * np.maximum(b, 0), np.maximum(-b - 0.10 * np.abs(a) + 0.001, b - 0.011)))
    lean = -0.008 + 0.012 * stroke
    body = inside(np.hypot((a - lean * np.clip(-b / 0.02, 0, 1)) / 0.0055, (b + 0.009) / 0.013) * 0.006 - 0.006)
    head = inside(np.hypot(a - 1.2 * lean, b + 0.0265) - 0.0044)
    oar = np.exp(-(((b - 0.002 - 0.35 * (a - 0.002) * (stroke - 0.4)) / 0.0013) ** 2)) * (a > -0.052) * (a < 0.004)
    stick = np.exp(-(((a - 0.026) / 0.0012) ** 2)) * (b < 0) * (b > -0.026)
    shape = np.max([hull, body, head, 0.7 * oar, stick], axis=0) * shown
    image[place] = blend(image[place], np.float32([0.020, 0.017, 0.045]) + paint * 0.09 * light * np.exp(-np.hypot(a - 0.026, b + 0.026) / 0.03)[..., None], shape)
    far = (a - 0.026) ** 2 + (b + 0.029) ** 2
    ripple = 0.55 + 0.45 * np.sin(b * 620 - 5 * time + 40 * a)
    glow = 1.1 * np.exp(-far / 0.0036**2) + 0.16 * np.exp(-np.sqrt(far) / 0.016)
    glow = glow + 0.50 * np.exp(-(((a - 0.026) / (0.004 + 0.07 * np.maximum(b, 0))) ** 2)) * (b > 0.011) * np.exp(-(b - 0.011) / 0.028) * ripple
    image[place] += (glow * shown * (0.45 + 0.55 * light))[..., None] * (paint * 0.8 + 0.2)


def embers(image, u, v, cx, cy, side, paint, time, amount, sky):
    """Sparks that rise from a lantern and drift towards the other one."""
    height, width = u.shape
    for i in range(26):
        chance = np.random.default_rng(100 * (side + 2) + i).random(6)
        life = 3.5 + 3 * chance[0]
        age = (time / life + chance[1]) % 1.0
        at = cx - side * (0.015 + 0.16 * chance[2]) * age**1.4 + 0.05 * (chance[3] - 0.5) + 0.010 * np.sin(time * (1 + chance[4]) + 9 * chance[5])
        row = cy - (0.10 + 0.16 * chance[4]) * age + 0.16 * (1 - age) * chance[3] ** 3
        x, y = int(at * height + width / 2), int(row * height)
        if 4 <= x < width - 5 and 4 <= y < height - 5:
            spot = (slice(y - 4, y + 5), slice(x - 4, x + 5))
            glow = np.exp(-((u[spot] - at) ** 2 + (v[spot] - row) ** 2) / (0.0010 + 0.0010 * chance[5]) ** 2)
            image[spot] += (glow * amount * np.sin(np.pi * age) ** 0.8 * (0.4 + 0.6 * chance[0]))[..., None] * (paint * 0.7 + 0.3)


def frame(number):
    return harbour(1280, 720, number / 30).tobytes()


def save_film(path):
    """The video, 1280 x 720 at 30 frames per second. More bits than usual go to the dark parts."""
    raw = ["-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "1280x720", "-r", 30, "-i", "-"]
    coder = ["-c:v", "libx264", "-preset", "medium", "-crf", 19, "-g", 60, "-x264-params", "aq-mode=3:aq-strength=1.0:deblock=-1,-1", "-pix_fmt", "yuv420p"]
    encoder = subprocess.Popen(list(map(str, ["ffmpeg", "-y", "-v", "error", *raw, *coder, path])), stdin=subprocess.PIPE)
    with ProcessPoolExecutor(6) as pool:
        for pixels in pool.map(frame, range(round(SECONDS * 30)), chunksize=8):
            encoder.stdin.write(pixels)
    encoder.stdin.close()
    assert encoder.wait() == 0


def written(line):
    return [f"{'*' if golden else ':'} {at} {length} {pitch} {text}" for at, length, pitch, golden, text in line]


def lined(lines, right=None):
    """Note lines with a phrase end between two lines, where the right ones want it."""
    ends = [[f"- {sum(line[-1][:2]) + 1}"] for line in (right or lines)[:-1]] + [[]]
    return [row for line, end in zip(lines, ends) for row in written(line) + end]


def rough_draft():
    """All lines in one voice, with the mistakes that the film corrects."""
    canti, ember = score(CANTI), score(EMBER)
    right = [list(canti.get(number) or ember[number]) for number in range(1, 17)]
    (*first, text), *others = ember[11]
    right[10] += [(*first, " " + text), *others]  # it begins a word inside a line now
    lines = [list(line) for line in right]

    def change(line, note, later=0, longer=0, higher=0, **other):
        at, length, pitch, golden, text = lines[line - 1][note]
        lines[line - 1][note] = (at + later, length + longer, pitch + higher, other.get("golden", golden), other.get("text", text))

    change(1, 2, higher=-4)
    change(1, 3, higher=-2)
    change(1, -1, later=2, longer=-6, golden=False)
    change(4, -1, text=" now")
    change(5, -1, higher=3)
    return lined(lines, right)


def main():
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    name = f"{ARTIST} - {TITLE}"
    folder = Path(sys.argv[1]) / name
    folder.mkdir(parents=True, exist_ok=True)

    tags = {"TITLE": TITLE, "ARTIST": ARTIST, "LANGUAGE": "English", "GENRE": "Synth-Pop", "YEAR": 2026, "BPM": 120, "GAP": int(INTRO * 1000)}
    files = {"AUDIO": "song.mp3", "COVER": "cover.jpg", "VIDEO": "video.mp4"}
    duet = ["P1", *lined(list(score(CANTI).values())), "P2", *lined(list(score(EMBER).values()))]
    for ending, more, notes in ((" [DUET]", {"P1": "Canti", "P2": "Ember"}, duet), ("", {"VIDEOGAP": "-0.33"}, rough_draft())):
        header = [f"#{tag}:{value}" for tag, value in (tags | files | more).items()]
        (folder / f"{name}{ending}.txt").write_text("\n".join([*header, *notes, "E", ""]), encoding="utf-8")

    # Decoders play an MP3 a little late, and only some of them make up for it. So the file
    # does not ask for it, and the sound starts earlier by the same time (master() is silent there).
    sound = perform()[1][:, MP3_DELAY:]
    raw = ["-f", "f32le", "-ar", RATE, "-ac", 2, "-i", "-"]
    ffmpeg(*raw, "-b:a", "192k", "-write_xing", 0, folder / "song.mp3", input=sound.T.astype(np.float32).tobytes())
    save_picture(folder / "cover.jpg", harbour(800, 800, 67.5))
    save_film(folder / "video.mp4")
    print(f"{name}: {SECONDS} s")


if __name__ == "__main__":
    main()
