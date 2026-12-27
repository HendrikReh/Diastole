"""Synthesises the DIASTOLE soundtrack and sound effects.

Run:  Blender -b --factory-startup -P tools/make_audio.py
(Blender is used only for its bundled Python + numpy. ffmpeg encodes to FLAC.)

All drums, basses, stabs and scratches are synthesised here and every riff is
original to this game. The flavour is late-80s sampler breakbeat: four voices,
each crushed to 8 bits at a low sample rate and placed wide in the stereo field.
Loops are mixed into circular buffers, so tails wrap and the loop is seamless.
"""
import os
import subprocess
import sys
import wave

import numpy as np

SR = 32000
OUT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "assets", "audio")
os.makedirs(OUT, exist_ok=True)
rng = np.random.default_rng(303)


def tt(d):
    return np.arange(int(d * SR)) / SR


def hz(midi):
    return 440.0 * 2 ** ((midi - 69) / 12)


def sweep(f):
    return 2 * np.pi * np.cumsum(f) / SR


def band(x, lo, hi):
    """Zero-phase band-pass by spectral masking with soft skirts."""
    f = np.fft.rfftfreq(len(x), 1 / SR)
    g = 1 / (1 + (lo / np.maximum(f, 1)) ** 6) / (1 + (f / hi) ** 6)
    return np.fft.irfft(np.fft.rfft(x) * g, len(x))


def fade(x, a=0.002, r=0.006):
    n, m = max(1, int(a * SR)), max(1, int(r * SR))
    x = x.copy()
    x[:n] *= np.linspace(0, 1, n)
    x[-m:] *= np.linspace(1, 0, m)
    return x


def crush(x, bits=8, hold=2):
    q = 2 ** (bits - 1) - 1
    x = np.repeat(x[::hold], hold)[: len(x)]
    return np.round(np.clip(x, -1, 1) * q) / q


# --- instruments --------------------------------------------------------------

def kick():
    t = tt(0.30)
    return fade(np.tanh(2.2 * np.sin(sweep(46 + 130 * np.exp(-t * 38))) * np.exp(-t * 10)) + 0.3 * rng.standard_normal(len(t)) * np.exp(-t * 320))


def snare(level=1.0):
    t = tt(0.24)
    body = np.sin(sweep(182 + 70 * np.exp(-t * 60))) * np.exp(-t * 26)
    return fade(np.tanh(1.7 * (0.7 * body + 0.85 * band(rng.standard_normal(len(t)), 900, 9000) * np.exp(-t * 19)))) * level


def hat(d=0.05, k=70):
    t = tt(d)
    metal = sum(np.sign(np.sin(2 * np.pi * f * t + i)) for i, f in enumerate((3170, 4230, 5410, 6890, 8130)))
    return fade(band(metal * 0.22 + rng.standard_normal(len(t)) * 0.6, 5500, 15000) * np.exp(-t * k)) * 0.7


def crash():
    t = tt(1.3)
    return fade(band(rng.standard_normal(len(t)), 2800, 15000) * np.exp(-t * 3.4)) * 0.6


def tick(f=2300):
    """A woody pluck, for menus."""
    t = tt(0.07)
    return fade((np.sin(sweep(f * 0.35 * (1 + 0.8 * np.exp(-t * 160)))) + 0.3 * np.sin(2 * np.pi * f * 0.9 * t)) * np.exp(-t * 75), 0.0005) * 0.8


def thump(f=52, k=9.0):
    """One half of a heartbeat."""
    t = tt(0.42)
    return fade(np.tanh(2.0 * np.sin(sweep(f * (1 + 1.1 * np.exp(-t * 28)))) * np.exp(-t * k)), 0.006, 0.05)


def tom(f):
    t = tt(0.3)
    return fade(np.sin(sweep(f * (1 + 0.6 * np.exp(-t * 25)))) * np.exp(-t * 11))


def saw_bank(freq, d, cutoff, reso=0.0, detune=(0.0,), odd=False):
    """Band-limited saw/square with a time-varying resonant low-pass, done additively."""
    t = tt(d)
    f = np.broadcast_to(freq, t.shape)
    cut = np.broadcast_to(cutoff(t) if callable(cutoff) else cutoff, t.shape)
    out = np.zeros_like(t)
    for c in detune:
        ph = sweep(f * 2 ** (c / 1200))
        for k in range(1, min(90, int(SR * 0.46 / f.max())) + 1, 2 if odd else 1):
            r = k * f / cut
            out += np.sin(k * ph) / k / np.sqrt(1 + r ** 8) * (1 + reso * np.exp(-((r - 1) * 5) ** 2))
    return out / len(detune)


def bass(note, d, acc=1.0):
    t = tt(d)
    x = saw_bank(hz(note), d, lambda t: 170 + 1000 * acc * np.exp(-t * 14), 1.2, odd=True) + 0.8 * np.sin(2 * np.pi * hz(note) * t)
    return fade(np.tanh(1.3 * x) * np.exp(-t * 1.6), 0.003, 0.02)


def acid(note, d, cut=900, slide=None, acc=1.0):
    t = tt(d)
    f = np.full_like(t, hz(note))
    if slide is not None:
        f = hz(note) * (hz(slide) / hz(note)) ** np.clip(t / d * 1.4 - 0.4, 0, 1)
    return fade(np.tanh(1.5 * saw_bank(f, d, lambda t: cut * (0.35 + 1.5 * acc * np.exp(-t * 16)), 4.5)), 0.002, 0.012)


def stab(notes, d=0.34, bright=3200):
    """Orchestra-hit flavour: octave-stacked detuned saws and a bow-noise attack."""
    t = tt(d)
    x = sum(saw_bank(hz(n + o), d, lambda t: 500 + bright * np.exp(-t * 11), 0.3, (-9, 7)) * g for n in notes for o, g in ((0, 1), (12, 0.6)))
    return fade(np.tanh(0.62 * x + 0.5 * band(rng.standard_normal(len(t)), 700, 5000) * np.exp(-t * 60)) * np.exp(-t * 5.5), 0.002, 0.03)


def pad(notes, d):
    x = sum(saw_bank(hz(n), d, lambda t: 900 + 400 * np.sin(2 * np.pi * t / d), 0.2, (-11, 0, 10)) for n in notes)
    return fade(x / len(notes), 0.12, 0.2)


def chime(note, d=0.9):
    t = tt(d)
    return fade(sum(np.sin(2 * np.pi * hz(note) * r * t) * g * np.exp(-t * k) for r, g, k in
                    ((1, 1, 5), (2.0, 0.5, 7), (2.76, 0.55, 9), (5.40, 0.3, 15), (8.93, 0.15, 24))), 0.001) * 0.5


def throat(note, d, vowel):
    """Formant-synthesised wordless chop."""
    t = tt(d)
    f = hz(note) * (1 + 0.012 * np.sin(2 * np.pi * 5.5 * t))
    ph, out = sweep(f), np.zeros_like(t)
    forms = {"ah": (730, 1090, 2440), "oh": (450, 800, 2830), "eh": (550, 1840, 2480)}[vowel]
    for k in range(1, int(4200 / hz(note))):
        a = sum(g * np.exp(-((k * hz(note) - c) / 130) ** 2) for c, g in zip(forms, (1, 0.7, 0.35)))
        out += a * np.sin(k * ph)
    return fade(np.tanh(out * 1.3), 0.008, 0.02)


def growl(note, d, acc=1.0):
    """A bass with a mouth: it opens and shuts once per note, and rasps while it is open."""
    t = tt(d)
    jaw = np.sin(np.pi * np.clip(t / d, 0, 1)) ** 1.5
    x = saw_bank(hz(note), d, 190 + 950 * acc * jaw, 2.6, (-7, 7)) * (1 + 0.35 * jaw * np.sin(2 * np.pi * 29 * t))
    return fade(np.tanh(1.5 * x + 0.8 * np.sin(2 * np.pi * hz(note) * t)) * np.exp(-t * 0.9), 0.004, 0.02)


def bone(note, d=0.35):
    """A rib struck with a rib: dry, hollow and quickly over."""
    t = tt(d)
    x = sum(np.sin(2 * np.pi * hz(note) * r * t) * g * np.exp(-t * k) for r, g, k in ((1, 1, 12), (3.93, 0.5, 30), (9.2, 0.2, 70)))
    return fade(x + 0.5 * band(rng.standard_normal(len(t)), 1500, 6000) * np.exp(-t * 260), 0.0005) * 0.7


def rattle():
    """Seeds in a dry pod."""
    x = np.zeros(int(0.10 * SR))
    for _ in range(7):
        i, n = int(rng.uniform(0, 0.06) * SR), int(0.012 * SR)
        x[i:i + n] += band(rng.standard_normal(n), 2600, 8000) * np.exp(-np.arange(n) / SR * 320) * rng.uniform(0.4, 1)
    return fade(x) * 0.8


def snap():
    """Three dry cracks so close that they are one."""
    t = tt(0.16)
    hits = sum(np.where(t >= at, np.exp(-np.maximum(t - at, 0) * k), 0) for at, k in ((0, 210), (0.011, 210), (0.023, 32)))
    return fade(np.tanh(1.8 * band(rng.standard_normal(len(t)), 900, 5200) * hits))


def drip(note, d=0.22):
    """A drop that lands in still water and curls upwards."""
    t = tt(d)
    return fade(np.sin(sweep(hz(note) * (0.82 + 0.30 * np.minimum(1, t / 0.07) ** 2))) * np.exp(-t * 17), 0.002) * 0.8


def conch(note, d):
    """A call through a shell: it scoops up to its note, with breath around it."""
    t = tt(d)
    f = hz(note) * (1 - 0.055 * np.exp(-t * 13)) * (1 + 0.006 * np.sin(2 * np.pi * 5 * t) * np.minimum(1, t / 0.5))
    x = saw_bank(f, d, 420 + 900 * np.minimum(1, t / 0.16) * np.exp(-t * 0.8), 0.4, (-4, 5))
    return fade(np.tanh(1.2 * x + 0.10 * band(rng.standard_normal(len(t)), 500, 2600)), 0.05, min(0.18, d * 0.3))


def glass(note, d):
    """Ice that is bowed: a thin tone with a shiver in it."""
    t = tt(d)
    x = sum(np.sin(2 * np.pi * hz(note) * r * t + r) * g for r, g in ((1, 1), (1.004, 0.7), (2.003, 0.35), (3.01, 0.18), (4.24, 0.07)))
    return fade(x * (0.72 + 0.28 * np.sin(2 * np.pi * 11 * t)) * np.exp(-t * 0.7), 0.03, min(0.25, d * 0.4)) * 0.42


def thick(note, d):
    """A slow, heavy voice for themes: a struck bell with a horn an octave under it."""
    return fade(0.8 * chime(note, d) + 0.6 * saw_bank(hz(note - 12), d, 1700, 0.4, (-10, 10)) * np.exp(-tt(d) * 1.6), 0.004, 0.03)


def choir(notes, d, vowel="oh"):
    x = sum(throat(n + c, d, vowel) for n in notes for c in (-0.07, 0.08)) / len(notes)
    return fade(x, min(0.15, d * 0.2), min(0.3, d * 0.3)) * 0.8


SCRATCH_SRC = np.tanh(throat(57, 0.6, "ah") + 0.5 * band(rng.standard_normal(int(0.6 * SR)), 1200, 6000))


def scratch(moves, d):
    """Drags a synthetic vocal under the needle: `moves` are playhead positions."""
    n = int(d * SR)
    pos = np.interp(np.linspace(0, len(moves) - 1, n), range(len(moves)), moves)
    pos = np.convolve(np.pad(pos, 200, mode="edge"), np.hanning(401) / np.hanning(401).sum(), "valid")[:n]
    speed = np.abs(np.gradient(pos)) * len(SCRATCH_SRC)
    x = np.interp(pos * (len(SCRATCH_SRC) - 1), np.arange(len(SCRATCH_SRC)), SCRATCH_SRC)
    return fade(x * np.clip(speed * 1.6, 0, 1))


# --- sequencer ------------------------------------------------------------------

class Song:
    """16-step bars mixed into four wide-panned, bit-crushed voices."""
    PAN = {"drums": (0.86, 0.62), "bass": (0.72, 0.72), "stab": (0.30, 0.92), "lead": (0.92, 0.30)}

    def __init__(self, bpm, bars, swing=0.12):
        self.step, self.bars, self.swing = 60 / bpm / 4, bars, swing
        self.n = int(round(self.step * 16 * bars * SR))
        self.bus = {k: np.zeros(self.n) for k in self.PAN}

    def put(self, bus, bar, step, x, gain=1.0):
        s = step + (self.swing if int(step) % 2 else 0)
        i = int((bar * 16 + s) * self.step * SR)
        idx = (i + np.arange(len(x))) % self.n
        np.add.at(self.bus[bus], idx, x * gain)

    def drums(self, bar, k="", s="", h="", o="", g=1.0):
        """Pattern strings: x = hit, o = ghost."""
        for pat, make, gain in ((k, kick, 0.95), (s, snare, 0.85), (h, hat, 0.42), (o, lambda: hat(0.22, 16), 0.42)):
            for i, c in enumerate(pat):
                if c in "xo":
                    self.put("drums", bar, i, make(), gain * g * (1 if c == "x" else 0.32))

    def line(self, bus, bar, notes, make, gain=1.0):
        """notes: list of (step, midi, length in steps, *extra)."""
        for st, n, ln, *ex in notes:
            self.put(bus, bar, st, make(n, ln * self.step, *ex), gain)

    def save(self, name, gains=None, echo=("lead", 3, 0.32)):
        gains = {"drums": 0.62, "bass": 0.42, "stab": 0.34, "lead": 0.30, **(gains or {})}
        bus = dict(self.bus)
        if echo:
            b, steps, fb = echo
            d = int(steps * self.step * SR)
            bus[b] = bus[b] + fb * np.roll(bus[b], d) + fb * fb * np.roll(bus[b], 2 * d)
        # Gentle duck under the kick keeps the low end punchy.
        env = np.abs(band(self.bus["drums"], 30, 110))
        w = int(0.05 * SR)
        env = np.convolve(np.concatenate([env[-w:], env]), np.ones(w) / w, "valid")[: self.n]
        bus["bass"] = bus["bass"] * (1 - 0.5 * np.clip(env * 2.4, 0, 1))
        l = r = 0
        for k, x in bus.items():
            y = crush(np.tanh(x * 0.8) / np.tanh(1.1), 8, 3 if k == "stab" else 2) * gains[k]
            l, r = l + y * self.PAN[k][0], r + y * self.PAN[k][1]
        write(name, np.stack([l, r], 1))


def write(name, x, peak=0.89):
    if x.ndim == 1:
        x = np.stack([x, x], 1)
    x = np.tanh(x / max(1e-9, np.abs(x).max()) * 1.35) / np.tanh(1.35) * peak
    tmp = os.path.join(OUT, name + ".tmp.wav")
    with wave.open(tmp, "wb") as f:
        f.setnchannels(2)
        f.setsampwidth(2)
        f.setframerate(SR)
        f.writeframes((x * 32767).astype("<i2").tobytes())
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", tmp, "-compression_level", "8", os.path.join(OUT, name + ".flac")], check=True)
    os.remove(tmp)
    print(f"audio {name:14} {len(x) / SR:6.1f}s")


BREAKS = [
    ("x..x......x..x..", "....x..o.o..x..o", "x.x.x.x.x.x.x.x.", "..............x."),
    ("x.....x...xx....", "....x.o..o..x...", "x.xxx.x.x.xxx.x.", "......x........."),
    ("x..x..x....x..x.", "....x..o..o.x.o.", "xxx.x.x.xxx.x.x.", "..........x....."),
    ("x.x.......x.....", "....x..x.o..x.oo", "x.x.x.x.x.x.x.x.", "...x..........x."),
]
FILL = ("x..x..x.........", "....x.x.xoxoxxxx", "x.x.x.x.........", "")


def heartbeat(s, bars, gain=0.8):
    """The world's pulse is the fifth player: lub on the beat, dub just after."""
    for b in bars:
        for i in (0, 8):
            s.put("drums", b, i, thump(54), gain)
            s.put("drums", b, i + 2.6, thump(44, 12), gain * 0.7)


def title():
    s = Song(108, 16)
    A = [(0, 38, 2), (3, 38, 1), (5, 45, 1.5), (7, 43, 1), (10, 41, 2), (13, 36, 1), (14, 37, 1.5)]
    B = [(0, 34, 2), (3, 34, 1), (6, 41, 1.5), (9, 39, 1), (11, 38, 2), (14, 33, 1.5)]
    hook = [(0, 74, 2), (3, 77, 1), (4, 76, 2), (7, 72, 1), (10, 69, 3), (14, 70, 1)]
    for b in range(16):
        if b >= 2:
            s.drums(b, *(FILL if b % 8 == 7 else BREAKS[b % 3]))
        s.line("bass", b, A if b % 4 < 3 else B, bass)
        if b >= 4:
            for st, ch in (((2, (62, 65, 69)), (11, (60, 64, 67))) if b % 2 else ((6, (62, 65, 69)),)):
                s.put("stab", b, st, stab(ch), 0.8)
        if 8 <= b < 16:
            s.line("lead", b, hook if b % 2 == 0 else [(n[0], n[1] - (5 if n[0] > 6 else 0), n[2]) for n in hook],
                   lambda n, d: chime(n, max(0.4, d * 2)), 0.8)
        if b in (3, 7, 11):
            s.put("lead", b, 10, scratch([0, .5, .1, .7, .2, .9, .4], 6 * s.step), 0.9)
    s.put("drums", 2, 0, crash(), 0.6)
    s.put("drums", 8, 0, crash(), 0.6)
    heartbeat(s, (0, 1, 2, 3))
    s.save("music_title")


def jungle():
    """The Canopy: strutting break, elastic bass in G minor."""
    s = Song(116, 24)
    A = [(0, 43, 1.5), (2, 43, 0.8), (5, 46, 1), (6, 48, 1.5), (9, 41, 1), (11, 42, 1), (12, 43, 1.5), (15, 50, 0.8)]
    B = [(0, 39, 1.5), (2, 39, 0.8), (5, 43, 1), (6, 46, 1.5), (9, 38, 1), (11, 38, 1), (13, 41, 1), (14, 42, 1.5)]
    for b in range(24):
        sec = b // 8
        s.drums(b, *(FILL if b % 8 == 7 else BREAKS[(b + sec) % 4]))
        s.line("bass", b, B if b % 4 == 3 else A, bass)
        if sec != 1:
            for st, ch in ((4, (67, 70, 74)), (7, (67, 70, 74)), (14, (65, 69, 72)))[: 2 + b % 2]:
                s.put("stab", b, st, stab(ch, 0.26), 0.75)
        if sec == 1:
            s.line("lead", b, [(0, 79, 1), (3, 77, 1), (6, 74, 2), (10, 70 + b % 2 * 2, 1), (12, 72, 3)],
                   lambda n, d: saw_bank(hz(n), d, 2400, 0.4, (-6, 6), True) * np.exp(-tt(d) * 6), 0.7)
        if sec == 2:
            for st, v, n in ((2, "ah", 55), (3, "ah", 55), (8, "oh", 58), (11, "eh", 53)):
                s.put("lead", b, st, throat(n, 1.1 * s.step, v), 0.5)
        if b % 8 == 6:
            s.put("lead", b, 8, scratch([.1, .8, .1, .5, .3, 1, 0], 8 * s.step), 0.9)
    for b in (0, 8, 16):
        s.put("drums", b, 0, crash(), 0.6)
    s.save("music_jungle")


def swamp():
    """The Drowned Wood: half-lit, dubby, B-flat minor."""
    s = Song(98, 20, 0.18)
    ch = [(58, 61, 65, 68), (54, 58, 61, 65), (56, 60, 63, 67), (53, 56, 60, 63)]
    roots = (34, 30, 32, 29)
    for b in range(20):
        c = b % 4
        s.drums(b, "x.....x..x......" if b % 2 else "x.........x..x..", "....x..o....x.o.", "..x...x...x...xx", "", 0.95)
        s.line("bass", b, [(0, roots[c], 3), (6, roots[c] + 12, 1), (7, roots[c] + 7, 1), (10, roots[c], 2), (14, roots[c] + 3, 1.5)], bass)
        s.put("stab", b, 0, pad(ch[c], 15 * s.step), 0.85)
        if b >= 4:
            for i, st in enumerate((0, 3, 5, 8, 11, 14)):
                s.put("lead", b, st, chime(ch[c][(i * 3 + b) % 4] + 12 + (12 if i % 3 == 1 else 0), 0.8), 0.62)
        if b % 8 == 7:
            s.put("lead", b, 10, scratch([.9, .2, .7, 0, .4], 6 * s.step), 0.7)
    heartbeat(s, range(4))
    s.save("music_swamp", {"stab": 0.24, "lead": 0.38}, ("lead", 3, 0.45))


def lava():
    """The Lava Field: acid line over a hammering floor, E phrygian."""
    s = Song(128, 32, 0.0)
    seq = [40, 40, 52, 40, 41, 40, 47, 52, 40, 45, 40, 53, 40, 41, 43, 40]
    for b in range(32):
        sec = b // 8
        s.drums(b, "x...x...x...x.x." if sec % 2 == 0 else BREAKS[2][0], "....x..o....x..o" if b % 8 != 7 else FILL[1],
                "..x...x...x...x.", "..x...x...x...x." if sec else "")
        cut = 500 + 1500 * (0.5 - 0.5 * np.cos(2 * np.pi * b / 16))
        for i, n in enumerate(seq):
            if (i * 7 + b // 4) % 5 == 4:
                continue
            s.put("bass", b, i, acid(n + (12 if (i + b) % 11 == 0 else 0), s.step * 0.95, cut,
                                     seq[(i + 1) % 16] if i % 5 == 2 else None, 1.4 if i % 4 == 0 else 0.9), 0.75)
        if sec in (1, 3):
            for st, c in ((0, (64, 67, 71)), (3, (64, 67, 71)), (6, (65, 69, 72)), (11, (62, 65, 69))):
                s.put("stab", b, st, stab(c, 0.22, 4200), 0.8)
        if sec == 2:
            s.line("lead", b, [(0, 76, 2), (4, 77, 1), (6, 76, 1), (8, 71, 3), (12, 74, 2)], lambda n, d: chime(n, d * 3), 0.8)
        if b % 4 == 3:
            s.put("lead", b, 12, scratch([0, .9, .1, .6], 4 * s.step), 0.8)
    for b in (0, 8, 16, 24):
        s.put("drums", b, 0, crash(), 0.6)
    s.save("music_lava", {"bass": 0.46})


def water():
    """The Reef: rolling arpeggios and a buoyant bass, D-flat lydian."""
    s = Song(108, 24, 0.08)
    ch = [(61, 65, 68, 72), (63, 67, 70, 75), (58, 61, 65, 68), (56, 60, 63, 67)]
    roots = (37, 39, 34, 32)
    for b in range(24):
        c, sec = (b // 2) % 4, b // 8
        s.drums(b, *(FILL if b % 8 == 7 else BREAKS[(b // 2) % 3]), g=0.9)
        s.line("bass", b, [(0, roots[c], 2), (3, roots[c] + 7, 1), (6, roots[c] + 12, 1.5), (8, roots[c], 1), (11, roots[c] + 7, 1), (14, roots[c] + 2, 1.5)], bass)
        if b % 2 == 0:
            s.put("stab", b, 0, pad(ch[c], 31 * s.step), 0.7)
        for i in range(0, 16, 2 if sec != 1 else 1):
            n = ch[c][(i * 3 // 2 + b) % 4] + (12 if i % 8 < 5 else 24)
            s.put("lead", b, i, chime(n, 0.45), 0.5 if i % 4 else 0.7)
        if sec == 2 and b % 2:
            for st in (4, 7, 12):
                s.put("stab", b, st, stab(ch[c][:3], 0.22, 2600), 0.6)
    for b in (0, 8, 16):
        s.put("drums", b, 0, crash(), 0.5)
    s.save("music_water", {"stab": 0.27, "lead": 0.36}, ("lead", 3, 0.42))


def desert():
    """The Bone Desert: rolling toms, a lone throat and a low drone, D phrygian dominant."""
    s = Song(100, 20, 0.16)
    lead = lambda n, d: saw_bank(hz(n) * (1 + 0.010 * np.sin(2 * np.pi * 6 * tt(d))), d, 1900, 0.7, (-5, 5), True) * np.exp(-tt(d) * 3.2)
    calls = [[(0, 74, 3), (4, 75, 1), (5, 78, 2), (8, 75, 1), (10, 74, 4)], [(2, 69, 2), (5, 70, 1), (6, 72, 1), (8, 70, 2), (12, 69, 3)]]
    for b in range(20):
        s.drums(b, "x.....x.x..x...." if b % 2 else "x..x....x.....x.", "....x..o....x..o", "x.xxx.xxx.xxx.xx", "", 0.85)
        for st, f in ((2, 150), (3, 120), (7, 98), (10, 150), (11, 130), (15, 90)):
            s.put("drums", b, st, tom(f), 0.42 if (st + b) % 3 else 0.6)
        s.line("bass", b, [(0, 38, 2.5), (4, 38, 0.8), (6, 39, 1.5), (9, 42, 1), (10, 39, 1), (12, 38, 2), (15, 36, 0.8)], bass)
        if b >= 4 and b % 4 < 2:
            s.line("lead", b, calls[b % 2], lead, 0.75)
        if b % 4 == 3:
            s.put("lead", b, 4, throat(50, 9 * s.step, "ah"), 0.55)
        if b >= 8 and b % 2 == 0:
            for st in (6, 14):
                s.put("stab", b, st, stab((62, 66, 69), 0.3, 2400), 0.7)
    s.put("drums", 0, 0, crash(), 0.5)
    s.save("music_desert", None, ("lead", 4, 0.40))


def mountain():
    """The High Ridge: wide open chords over a galloping break, B minor."""
    s = Song(122, 24, 0.0)
    ch = [(59, 62, 66), (55, 59, 62), (57, 61, 64), (54, 57, 61)]
    roots = (35, 31, 33, 30)
    tune = [[(0, 78, 3), (4, 76, 1), (6, 74, 2), (10, 71, 4)], [(0, 74, 2), (3, 76, 2), (6, 78, 2), (10, 81, 5)]]
    for b in range(24):
        c, sec = b % 4, b // 8
        s.drums(b, *(FILL if b % 8 == 7 else BREAKS[(b + 1) % 4]))
        s.line("bass", b, [(i, roots[c] + (12 if i in (6, 14) else 0), 0.9) for i in (0, 2, 3, 6, 8, 10, 11, 14)], bass)
        s.put("stab", b, 0, pad(ch[c], 15 * s.step), 0.75)
        if sec:
            for st in (4, 12) if b % 2 else (4, 7, 12):
                s.put("stab", b, st, stab(tuple(n + 12 for n in ch[c]), 0.26, 4200), 0.6)
        if sec != 1:
            s.line("lead", b, tune[b % 2], lambda n, d: chime(n, d * 2.2) + 0.3 * saw_bank(hz(n), d * 2.2, 2200, 0.2, (-7, 7)) * np.exp(-tt(d * 2.2) * 4), 0.75)
        if b % 8 == 6:
            s.put("lead", b, 8, scratch([0, .8, .2, 1, .4, .6, 0], 8 * s.step), 0.8)
    for b in (0, 8, 16):
        s.put("drums", b, 0, crash(), 0.6)
    s.save("music_mountain", {"stab": 0.28})


def trench():
    """The Midnight Trench: no daylight and a very long way down. Half-time in F minor. Something calls, and much later something
    answers. A sweet little tune promises nectar, and is a hair out of tune."""
    s = Song(100, 24, 0.08)
    ch = [(53, 56, 60), (49, 53, 56), (51, 54, 58), (48, 52, 55)]
    roots = (29, 37, 34, 36)
    calls = [[(0, 60, 9)], [(6, 56, 8)], [(0, 58, 5), (6, 61, 8)], [(4, 55, 11)]]
    bait = [(0, 84, 1), (1.5, 87, 1), (3, 91, 1.5), (6, 89, 1), (8, 87, 3)]
    for b in range(24):
        c, sec = b % 4, b // 8
        s.drums(b, "x.....o...x.....", "........x......o" if c != 3 else "........x..o.o.x", "..x...x...x...x." if sec else "......x.......x.", "", 0.85)
        s.line("bass", b, [(0, roots[c], 7), (7, roots[c] + 12, 1), (8, roots[c], 3), (11, roots[c] + 7, 2), (14, roots[c] - (1 if c == 2 else 0), 2)], bass, 1.05)
        s.put("stab", b, 0, choir(ch[c], 15.5 * s.step), 0.55)
        for i in range(7):                                  # small lights, no two bars alike
            st = (i * 5 + b * 3) % 16
            s.put("lead", b, st, drip(ch[c][(i * 2 + b) % 3] + 24 + 12 * (i % 3 == 1), 0.3), 0.50 if i % 3 else 0.72)
        if sec != 1:
            s.line("stab", b, calls[c], conch, 0.75)
        if sec == 1 or c == 3:
            s.line("lead", b, bait, lambda n, d: chime(n, d * 3) + 0.6 * chime(n + 0.22, d * 3), 0.62)
        if sec == 2 and c % 2:
            s.put("stab", b, 4, throat(41, 10 * s.step, "oh"), 0.55)
    heartbeat(s, range(12, 16), 0.6)
    for b in (0, 8, 16):
        s.put("drums", b, 0, crash(), 0.4)
    s.save("music_trench", {"stab": 0.36, "lead": 0.34, "bass": 0.48}, ("lead", 3, 0.46))


# --- the fights -----------------------------------------------------------------
# One for each region, for its guardian and its boss. Each stays in the key of its region and is
# faster than it, so that the change is heard as the same place getting dangerous.
# Most fights are over within half a minute, and a guardian's often within 15 seconds. So the melody comes in with the
# third bar, and only rests in the middle.

def boss_jungle():
    """The Sunmaw: something with a mouth as wide as the clearing. G minor with a hungry A flat."""
    s = Song(138, 24, 0.10)
    A = [(0, 31, 2), (3, 43, 0.8), (4, 31, 1), (6, 44, 1.5), (8, 43, 1), (10, 31, 1), (11, 46, 1), (13, 44, 1), (14, 43, 1.5)]
    B = [(0, 31, 2), (3, 43, 0.8), (4, 31, 1), (6, 41, 1.5), (8, 40, 1), (10, 39, 1), (12, 37, 1.5), (14, 38, 1.5)]
    theme = [[(0, 79, 2), (2, 80, 1), (4, 79, 1), (6, 75, 2), (10, 74, 1), (12, 70, 2), (14, 68, 2)],
             [(0, 67, 3), (4, 70, 1), (6, 74, 2), (8, 75, 2), (11, 80, 1), (12, 79, 4)]]
    reed = lambda n, d: saw_bank(hz(n), d, 2300, 0.6, (-7, 7), True) * np.exp(-tt(d) * 3.5)
    for b in range(24):
        sec = b // 8
        s.drums(b, *(FILL if b % 8 == 7 else BREAKS[(1, 3, 2)[(b + sec) % 3]]))
        for i, (st, f) in enumerate(((0, 88), (3, 118), (6, 150), (7, 118), (10, 88), (12, 150), (14, 178))):
            s.put("drums", b, st, tom(f), 0.55 if (i + b) % 3 else 0.34)
        s.line("bass", b, B if b % 4 == 3 else A, growl)
        s.put("stab", b, 0, stab((67, 70, 74), 0.36, 4200), 0.85)
        for st, c in ((6, (68, 72, 75)), (11, (66, 69, 72)))[: 1 + b % 2]:
            s.put("stab", b, st, stab(c, 0.28, 4200), 0.8)
        if sec == 1:
            for st, n, v in ((2, 55, "ah"), (3, 55, "ah"), (6, 56, "eh"), (10, 58, "ah"), (12, 56, "oh"))[: 5 if b % 2 else 3]:
                s.put("lead", b, st, throat(n, 1.3 * s.step, v), 0.65)
        if sec != 1 and b >= 2:
            s.line("lead", b, theme[b % 2], reed, 0.75)
        if b % 8 == 6:
            s.put("lead", b, 8, scratch([1, .3, .8, .2, .6, .1, 0], 8 * s.step), 0.9)
    for b in (0, 8, 16):
        s.put("drums", b, 0, crash(), 0.6)
    s.save("music_boss_jungle", {"lead": 0.34})


def boss_swamp():
    """The Pale Cap: huge, soft and in no hurry. A lurching half-time in B-flat minor, five spores against four beats."""
    s = Song(106, 20, 0.20)
    ch = [(58, 61, 65), (59, 63, 66), (58, 61, 65), (52, 58, 61)]
    roots = (34, 35, 34, 28)
    theme = [[(0, 70, 4), (4, 73, 2), (6, 75, 2), (8, 71, 7)], [(0, 70, 3), (4, 65, 2), (6, 61, 2), (8, 64, 7)]]
    for b in range(20):
        c, sec = b % 4, b // 4
        s.drums(b, "x.....x..x......" if b % 2 else "x..x......x....x", "....o...x..o..o." if c != 3 else "....o...x.x.xoxx", "x...x...x...x.x.", "......x.......x.")
        for st in (2, 5, 7, 10, 13, 15):
            s.put("drums", b, st, rattle(), 0.5 if st % 5 else 0.75)
        r = roots[c]
        s.line("bass", b, [(0, r, 3), (3, r, 2), (6, r + 12, 1.5), (9, r + 1, 1), (10, r, 3), (14, r + (6 if c != 3 else 5), 1.5)], growl, 1.05)
        s.put("stab", b, 0, choir(ch[c], 15 * s.step), 0.7)
        if sec in (1, 3, 4):
            s.put("stab", b, 6, stab(ch[c], 0.5, 1700), 0.75)
        if sec != 3:
            for i in range(5):
                s.put("lead", b, i * 3.2, drip(ch[c][(2 * i + b) % 3] + 24 - (i if b % 2 else 0), 0.3), 0.42 if i else 0.6)
        if 2 <= b < 8 or b >= 14:
            s.line("lead", b, theme[(b // 2) % 2] if b % 2 == 0 else [(0, ch[c][2] + 12, 6), (8, ch[c][1] + 12, 6)], thick, 1.0)
    for b in (0, 8, 16):
        s.put("drums", b, 0, crash(), 0.5)
    heartbeat(s, range(12, 16), 0.7)
    s.save("music_boss_swamp", {"stab": 0.33, "lead": 0.54, "bass": 0.44}, ("lead", 3, 0.40))


def boss_water():
    """The Drowned Lotus: a whirlpool. Everything turns in threes and sixes over a straight beat; the region's D flat, gone minor."""
    s = Song(126, 24, 0.0)
    ch = [(61, 64, 68, 73), (57, 61, 64, 69), (54, 57, 61, 66), (56, 60, 63, 68)]
    roots = (37, 33, 30, 32)
    calls = [[(0, 68, 6), (8, 66, 2), (10, 64, 5)], [(0, 64, 8), (10, 61, 5)], [(0, 66, 6), (8, 69, 2), (10, 66, 5)], [(0, 68, 6), (8, 72, 7)]]
    for b in range(24):
        c, sec = b % 4, b // 8
        deep = 8 <= b < 12                                 # pulled under: the snare is gone, the pulse stays
        if deep:
            s.drums(b, "x.....x...x.....", "", "..x..x..x..x..x.", "", 0.9)
        else:
            s.drums(b, *(FILL if b % 8 == 7 else BREAKS[(0, 2, 1, 2)[c]]))
        s.line("bass", b, [(0, roots[c], 3), (3, roots[c], 2), (6, roots[c] + 12, 2), (10, roots[c] + 7, 1.5), (13, roots[c] + 12, 1), (14, roots[c] + 7, 1.5)], bass)
        s.put("stab", b, 0, pad(ch[c][:3], 15 * s.step), 0.55)
        for i in range(16):
            j = (b * 16 + i) % 6
            s.put("lead", b, i, chime(ch[c][(0, 1, 2, 3, 2, 1)[j]] + 12, 0.35), 0.62 if j == 0 else 0.36)
        if 2 <= b < 16 or b >= 20:
            s.line("stab", b, calls[c], conch, 0.7)
        if sec != 1:
            for st in (3, 6, 12):
                s.put("stab", b, st, stab(ch[c][:3], 0.22, 3600), 0.65)
        for i in range(3):
            s.put("lead", b, (b * 5 + i * 5) % 16, drip(ch[c][i] + 24), 0.4 if not deep else 0.7)
    for b in (0, 12, 16):
        s.put("drums", b, 0, crash(), 0.6)
    s.save("music_boss_water", {"stab": 0.36, "lead": 0.32}, ("lead", 3, 0.36))


def boss_desert():
    """Old Bones: it never learned to stay dead, so it dances. Ribs for a xylophone, seeds and snaps, D phrygian dominant."""
    s = Song(120, 24, 0.14)
    dance = [[(0, 74), (2, 75), (3, 78), (5, 75), (6, 74), (8, 69), (10, 70), (11, 74), (13, 72), (14, 70)],
             [(0, 69), (2, 70), (3, 74), (5, 70), (6, 69), (8, 66), (10, 67), (11, 69), (13, 67), (14, 66), (15, 63)]]
    calls = [[(0, 74, 3), (4, 75, 1), (5, 78, 2), (8, 79, 2), (10, 78, 5)], [(0, 75, 2), (3, 74, 1), (4, 72, 2), (6, 70, 2), (8, 69, 7)]]
    reed = lambda n, d: saw_bank(hz(n) * (1 + 0.012 * np.sin(2 * np.pi * 6 * tt(d))), d, 2100, 0.8, (-5, 5), True) * np.exp(-tt(d) * 2.0)
    for b in range(24):
        sec = b // 8
        alone = b in (8, 9, 10, 11)                        # the skeleton walks by itself
        s.drums(b, "x...x...x...x.x." if b % 2 else "x...x...x..xx...", "" if alone else ("............x.xx" if b % 8 == 7 else "...o......o....o"), "", "")
        for st in (4, 12):
            s.put("drums", b, st, snap(), 0.9)
        for st in range(16):
            s.put("drums", b, st, rattle(), 0.75 if (b * 16 + st) % 3 == 0 else 0.35)
        if not alone:
            for st, f in ((3, 150), (6, 120), (7, 98), (11, 130), (14, 90), (15, 76)):
                s.put("drums", b, st, tom(f), 0.5)
            s.line("bass", b, [(0, 38, 1.5), (3, 26, 1.5), (6, 39, 1.5), (8, 38, 1), (10, 26, 1), (11, 42, 1), (12, 39, 1), (14, 36, 1.5)], bass, 1.05)
            for st, c in ((0, (62, 66, 69)), (6, (63, 67, 70)), (14, (60, 63, 67)))[: 3 if b % 2 else 2]:
                s.put("stab", b, st, stab(c, 0.24, 3400), 0.8)
        for st, n in dance[b % 2]:
            s.put("lead", b, st, bone(n), 0.95)
            if alone or sec == 2:
                s.put("lead", b, st, bone(n + 12), 0.4)
        if sec != 1 and b >= 2:
            s.line("stab", b, calls[b % 2], reed, 0.75)
        if b % 8 in (3, 7):
            s.put("stab", b, 8, throat(50, 7 * s.step, "ah"), 0.6)
    for b in (0, 12, 16):
        s.put("drums", b, 0, crash(), 0.5)
    s.save("music_boss_desert", {"lead": 0.36, "stab": 0.36}, ("lead", 3, 0.22))


def boss_mountain():
    """The Frost Bloom: a gallop through blowing snow, B minor. Twice the air freezes and only the pulse is left."""
    s = Song(144, 32, 0.0)
    ch = [(59, 62, 66), (55, 59, 62), (52, 55, 59), (54, 58, 61)]
    roots = (35, 31, 28, 30)
    theme = [[(0, 78, 6), (6, 81, 2), (8, 79, 6), (14, 78, 2)], [(0, 74, 8), (8, 79, 4), (12, 78, 4)], [(0, 76, 6), (6, 79, 2), (8, 83, 8)], [(0, 82, 8), (8, 78, 4), (12, 73, 4)]]
    for b in range(32):
        c, sec = b % 4, b // 8
        if b % 16 == 15:
            heartbeat(s, (b,), 1.0)
            for i in range(9):
                s.put("lead", b, i * 1.5, chime((90, 85, 82, 78, 73, 70, 66, 61, 58)[i] + 12, 1.1), 0.7 - 0.05 * i)
            continue
        s.drums(b, *(FILL if b % 8 == 7 else BREAKS[(b + sec) % 4]))
        s.line("bass", b, [(i, roots[c] + (12 if i % 8 == 6 else 0), 0.9, 1.3 if i % 4 == 0 else 0.7) for i in range(16) if i % 4 != 1], bass)
        s.put("stab", b, 0, pad(ch[c], 15 * s.step), 0.6)
        for st in (2, 6, 10, 14) if sec % 2 else (4, 12):
            s.put("stab", b, st, stab(tuple(n + 12 for n in ch[c]), 0.2, 5200), 0.7)
        if sec in (0, 2):                                  # flakes, falling
            for i in range(0, 16, 2):
                s.put("lead", b, i, chime(ch[c][(2 - i // 2) % 3] + 36 - 12 * (i // 6), 0.4), 0.5 if i % 6 else 0.75)
        if 2 <= b < 16 or b >= 20:
            s.line("lead", b, theme[c], glass, 1.0)
    for b in (0, 8, 16, 24):
        s.put("drums", b, 0, crash(), 0.65)
    s.save("music_boss_mountain", {"lead": 0.36, "stab": 0.30}, ("lead", 3, 0.34))


def boss_trench():
    """The Long Chain: twelve links, and a light that runs up them. A run of twelve against bars of sixteen, so that it starts
    somewhere else each time. F minor, and at the end of every fourth bar it bites into G flat."""
    s = Song(134, 24, 0.0)
    links = (53, 56, 60, 61, 65, 68, 72, 73, 77, 80, 84, 85)
    ch = [(65, 68, 72), (61, 65, 68), (63, 66, 70), (66, 70, 73)]
    roots = (29, 37, 34, 30)
    theme = [[(0, 72, 3), (3, 73, 1), (4, 72, 2), (6, 68, 2), (8, 65, 6), (14, 68, 2)], [(0, 73, 6), (6, 72, 2), (8, 68, 7)],
             [(0, 70, 3), (3, 73, 3), (6, 75, 2), (8, 77, 6), (14, 75, 2)], [(0, 78, 6), (6, 77, 2), (8, 73, 3), (11, 72, 5)]]
    for b in range(24):
        c, sec = b % 4, b // 8
        s.drums(b, *(FILL if b % 8 == 7 else BREAKS[(0, 2, 3, 1)[(b + sec) % 4]]))
        for st, f in ((0, 96), (3, 96), (6, 128), (10, 96), (13, 160))[: 5 if b % 2 else 3]:
            s.put("drums", b, st, tom(f), 0.45)
        r = roots[c]
        s.line("bass", b, [(0, r, 1.6, 1.3), (2, r, 0.8), (3, r + 12, 1.2), (5, r, 0.8), (6, r, 1.6), (8, r, 1.2, 1.3), (10, r + 12, 0.8), (11, r + 13 if c == 3 else r + 7, 1.6), (13, r, 0.8), (14, r + 12, 1.6)], growl, 1.0)
        for i in range(16):                                 # the light
            j = (b * 16 + i) % 12
            s.put("lead", b, i, chime(links[j] + (0 if sec != 1 else 12), 0.32), 0.30 + 0.036 * j)
            if j == 11:                                     # it has reached the head
                s.put("stab", b, i, stab(ch[c], 0.30, 4800), 0.95)
        s.put("stab", b, 0, pad(ch[c], 15 * s.step), 0.45)
        if sec != 1 and b >= 2 or b >= 12:
            s.line("lead", b, theme[c], thick, 1.05)
        if sec == 1:
            for st, v in ((2, "ah"), (6, "oh"), (10, "ah"), (12, "eh"))[: 4 if b % 2 else 2]:
                s.put("stab", b, st, throat(53 + (1 if c == 3 else 0), 1.6 * s.step, v), 0.7)
        if b % 8 == 6:
            s.put("lead", b, 8, scratch([0, 1, .3, .8, .1, .6, 0], 8 * s.step), 0.7)
    for b in (0, 8, 16):
        s.put("drums", b, 0, crash(), 0.6)
    s.save("music_boss_trench", {"stab": 0.34, "lead": 0.36, "bass": 0.42}, ("lead", 3, 0.24))


def boss_lava():
    """The Overgrown Heart: it is choking on itself. Two acid lines strangle each other over a racing pulse, E phrygian,
    and at the end of every fourth bar the heart misses a beat."""
    s = Song(140, 32, 0.0)
    seq = [28, 40, 40, 41, 28, 40, 43, 40, 28, 41, 40, 47, 28, 45, 43, 41]
    ch = [(52, 55, 59), (53, 57, 60), (52, 55, 59), (50, 53, 57)]
    theme = [[(0, 76, 3), (3, 77, 3), (6, 76, 2), (8, 74, 4), (12, 72, 4)], [(0, 71, 6), (6, 72, 2), (8, 74, 2), (10, 71, 6)],
             [(0, 76, 3), (3, 77, 3), (6, 79, 2), (8, 81, 4), (12, 79, 4)], [(0, 77, 6), (6, 76, 2), (8, 74, 4)]]
    for b in range(32):
        c, sec = b % 4, b // 8
        end = 12 if c == 3 else 16                         # where this bar chokes
        cut = 600 + 1500 * (0.5 - 0.5 * np.cos(2 * np.pi * b / 16))
        s.drums(b, ("x..x....x..x...." if sec != 3 else "x..x..x.x..x..x.")[:end], "....x..o....x.oo"[:end], "..x...x...x...x."[:end], "......x.......x."[:end] if sec else "")
        for st in (0, 3, 8, 11):
            if st < end:
                s.put("drums", b, st, thump(56 if st % 8 == 0 else 46, 11), 0.75)
        for i, n in enumerate(seq[:end]):
            s.put("bass", b, i, acid(n, s.step * 0.95, cut, seq[(i + 1) % 16] if i % 7 == 3 else None, 1.4 if i % 4 == 0 else 0.9), 0.8)
            if sec % 2 and (i * 5 + b) % 8 < 3:
                s.put("lead", b, i, acid(seq[(i * 3 + 1) % 16] + 24, s.step * 0.9, 2600 - cut, None, 1.2), 0.38)
        s.put("stab", b, 0, choir(ch[c], (end - 1) * s.step, "ah" if sec > 1 else "oh"), 0.65)
        for st, o in ((0, 12), (6, 12), (11, 12)) if b % 2 else ((0, 12), (3, 12)):
            s.put("stab", b, st, stab(tuple(n + o for n in ch[c]), 0.22, 4600), 0.75)
        if 2 <= b < 8 or b >= 14:
            s.line("lead", b, theme[c], thick, 0.9)
        if c == 3:
            s.put("lead", b, 12, scratch([.2, 1, .3], 3 * s.step), 0.55)
    for b in (0, 8, 16, 24):
        s.put("drums", b, 0, crash(), 0.65)
    s.save("music_boss_lava", {"bass": 0.46, "stab": 0.36, "lead": 0.42}, ("lead", 3, 0.28))


def shop():
    """The Grafter's Hollow: slow head-nod with a kalimba, F dorian."""
    s = Song(88, 8, 0.28)
    ch = [(53, 56, 60, 63), (58, 62, 65, 68), (51, 55, 58, 62), (53, 56, 60, 63)]
    for b in range(8):
        c = ch[b % 4]
        s.drums(b, "x......x..x.....", "....x..o....x...", "x.x.x.x.x.x.x.xx", "", 0.8)
        s.line("bass", b, [(0, c[0] - 24, 2.5), (5, c[0] - 24, 1), (7, c[2] - 24, 1.5), (10, c[3] - 24, 2), (14, c[1] - 24, 1)], bass)
        s.put("stab", b, 2, stab(c, 0.5, 1200), 0.55)
        s.put("stab", b, 9, stab(c, 0.3, 1200), 0.45)
        for i, st in enumerate((0, 2, 3, 6, 8, 11, 12)):
            s.put("lead", b, st, chime(c[(i * 2 + b) % 4] + 24, 0.7), 0.5)
    s.save("music_shop")


def jingles():
    s = Song(116, 3, 0.1)
    for st, c in ((0, (67, 71, 74)), (3, (67, 71, 74)), (6, (69, 72, 76)), (10, (71, 74, 79))):
        s.put("stab", 0, st, stab(c, 0.4, 4000))
    s.put("stab", 1, 0, stab((67, 71, 74, 79), 1.4, 4000))
    s.drums(0, *FILL)
    s.put("drums", 1, 0, crash())
    s.put("drums", 1, 0, kick())
    for i, n in enumerate((79, 83, 86, 91)):
        s.put("lead", 1, i * 2, chime(n, 1.2))
    s.save("jingle_win")
    s = Song(84, 2, 0.1)
    for st, c in ((0, (58, 61, 65)), (4, (56, 60, 63)), (8, (54, 58, 61)), (14, (53, 56, 59))):
        s.put("stab", 0, st, stab(c, 0.6, 1800))
        s.put("drums", 0, st, tom(110 - st * 3))
    s.put("lead", 0, 0, scratch([1, .6, .7, .3, .35, 0], 14 * s.step))
    s.put("bass", 0, 14, bass(29, 1.2))
    s.save("jingle_over")


def scatter(out, n, start, end, make):
    """Drops n small sounds into `out`, thinning out and growing quieter towards the end."""
    for _ in range(n):
        u = rng.random() ** 1.7
        x = make() * (1 - 0.75 * u) * rng.uniform(0.4, 1.0)
        j = int((start + (end - start) * u) * SR)
        m = min(len(x), len(out) - j)
        out[j:j + m] += x[:m]


def burst(size):
    """A ripe pod, a gourd or a whole boss bursting. Nothing in it rings: a dull thump, flesh tearing
    whose brightness dies first, wet bubbles, and crumbs pattering down."""
    d, low, k = ((0.50, 78, 11.0), (1.10, 52, 5.2), (2.9, 38, 2.0))[size]
    t = tt(d)

    def tear(at, gain):
        """One tear, starting `at` seconds in. High bands fade fastest, as they do in anything soft."""
        u = np.maximum(0, t - at)
        on = np.clip((t - at) / 0.004, 0, 1)
        body = 1.1 * np.sin(sweep(low * (1 + 2.6 * np.exp(-u * 26)))) * np.exp(-u * k)
        for lo, hi, level, fall in ((60, 260, 1.2, 1.0), (260, 800, 2.0, 1.5), (800, 2200, 1.9, 2.4), (2200, 4800, 0.9, 7.0)):
            body = body + level * 3.0 * band(rng.standard_normal(len(t)), lo, hi) * np.exp(-u * k * fall)
        return gain * on * body

    def bubble():
        u = tt(rng.uniform(0.03, 0.09))
        f = rng.uniform(150, 620) / (1 + 0.35 * size)
        return np.sin(sweep(f * (1 + 0.9 * u / u[-1]))) * np.sin(np.pi * np.minimum(1, u / u[-1])) ** 0.7 * np.exp(-u * 26) * 1.2

    def crumb():
        u = tt(rng.uniform(0.012, 0.03))
        c = rng.uniform(420, 1500)
        return band(rng.standard_normal(len(u)), c * 0.6, c * 1.7) * np.sin(np.pi * u / u[-1]) ** 2 * 3.0

    x = tear(0.0, 1.0)
    if size == 2:                                         # a boss goes in three heaves, with a last groan
        x = x + tear(0.22, 0.8) + tear(0.55, 0.9)
        groan = band(saw_bank(62 - 11 * t, d, 420), 50, 420)
        x = x + 1.1 * groan / np.abs(groan).max() * np.sin(np.pi * np.minimum(1, t / 1.9)) * (1 + 0.25 * np.sin(2 * np.pi * 7 * t))
    scatter(x, (5, 12, 34)[size], 0.01, d * 0.6, bubble)
    scatter(x, (7, 22, 70)[size], 0.05, d * 0.9, crumb)
    return fade(band(np.tanh(x * 0.8), 30, 5200), 0.001, d * 0.25)


def sfx():
    def noise(d, lo, hi):
        return band(rng.standard_normal(int(d * SR)), lo, hi)

    def fx(name, x, hold=1, peak=0.8):
        write("sfx_" + name, crush(x / max(1e-9, np.abs(x).max()), 10, hold), peak)

    t = tt(0.12); fx("shot", fade(np.sin(sweep(420 + 1500 * np.exp(-t * 45))) * np.exp(-t * 30) + 0.35 * noise(0.12, 2000, 9000) * np.exp(-t * 90)))
    t = tt(0.22); fx("lance", fade(chime(88, 0.22) + 0.4 * np.sin(sweep(2200 - 6000 * t)) * np.exp(-t * 16)))
    t = tt(0.35); fx("hornet", fade(noise(0.35, 500, 5000) * np.exp(-t * 9) * (0.4 + t * 3) + 0.4 * np.sin(sweep(180 + 900 * t))) * np.exp(-t * 4))
    t = tt(0.06); fx("hit", fade(3.0 * noise(0.06, 500, 2600) * np.exp(-t * 80) + 0.5 * np.sin(sweep(190 + 260 * np.exp(-t * 90))) * np.exp(-t * 70)))
    t = tt(0.16); fx("thud", fade(np.tanh(2 * np.sin(sweep(95 + 260 * np.exp(-t * 50)))) * np.exp(-t * 24) + 0.5 * noise(0.16, 200, 1600) * np.exp(-t * 45)))
    for i, name in enumerate(("boom_small", "boom_big", "boom_boss")):
        fx(name, burst(i))
    x = np.zeros(int(0.22 * SR)); a, b = chime(91, 0.12), chime(98, 0.16)
    x[:len(a)] += a; x[int(.05 * SR):int(.05 * SR) + len(b)] += b; fx("nectar", x, peak=0.6)
    x = np.zeros(int(0.9 * SR))
    for i, n in enumerate((72, 76, 79, 84, 88)):
        p = chime(n, 0.5); j = int(i * 0.07 * SR); x[j:j + len(p)] += p
    fx("power", x)
    t = tt(0.4); fx("hurt", fade(np.tanh(3 * np.sin(sweep(210 - 260 * t))) * np.exp(-t * 7) + noise(0.4, 200, 2400) * np.exp(-t * 14)))
    t = tt(0.5); fx("slow_in", fade(np.sin(sweep(760 * np.exp(-t * 3.4))) * (1 - t / 0.5) + 0.3 * noise(0.5, 300, 2000) * (1 - t / 0.5), 0.02))
    t = tt(0.35); fx("slow_out", fade(np.sin(sweep(180 + 1500 * t ** 1.5)) * t / 0.35, 0.02))
    fx("move", tick(2100)); fx("buy", np.concatenate([tick(2600), tick(1900), chime(84, 0.6) + chime(91, 0.6)]))
    t = tt(0.25); fx("deny", fade(np.sign(np.sin(2 * np.pi * 110 * t)) * np.exp(-t * 6)), 3, 0.5)
    t = tt(1.6); fx("warning", fade(saw_bank(np.where((t * 2.5) % 1 < 0.5, hz(58), hz(64)), 1.6, 1800, 1.5) * (0.6 + 0.4 * np.cos(2 * np.pi * 2.5 * t))), 2)
    x = np.zeros(int(1.3 * SR)); a, b = thump(46, 6), thump(38, 7); x[:len(a)] += a; x[int(.26 * SR):int(.26 * SR) + len(b)] += 0.8 * b; fx("heart", np.tanh(x * 1.8))
    # A wet pop from a narrow throat.
    t = tt(0.20); fx("spit", fade(np.sin(sweep(150 + 520 * np.exp(-t * 34))) * np.exp(-t * 26) + 0.8 * noise(0.20, 500, 2600) * np.exp(-((t - 0.012) * 70) ** 2) + 0.25 * noise(0.20, 300, 1500) * np.exp(-t * 28)))
    # Something the size of a hill clears its throat: slow, uneven pulses through a gaping mouth.
    t = tt(2.3); wob = np.interp(t, np.linspace(0, 2.3, 40), rng.uniform(0.82, 1.18, 40))
    ph = sweep((44 + 26 * np.sin(np.pi * np.clip(t / 2.3, 0, 1)) ** 2) * wob)
    pulse = np.exp(3.2 * (np.sin(ph) - 1)) + 0.6 * np.exp(5.0 * (np.sin(ph * 0.5 + 0.7) - 1))
    air = noise(2.3, 120, 1500) * (0.25 + pulse)
    form = sum(g * band(pulse - pulse.mean() + 0.8 * air, lo, hi) for lo, hi, g in ((40, 160, 1.0), (240, 420, 0.9), (620, 900, 0.45), (1500, 2300, 0.12)))
    env = np.minimum(t / 0.16, 1) * np.exp(-np.maximum(t - 0.9, 0) * 2.3)
    fx("roar", fade(np.tanh(2.4 * form * env), 0.02, 0.2))
    # Light under pressure: a swarm's drone that swells and flutters.
    t = tt(2.0); f = 96 + 14 * np.sin(2 * np.pi * 5.5 * t)
    x = sum(np.sin(sweep(f * k * (1 + 0.004 * k))) / k for k in (1, 2, 3, 5)) * (0.75 + 0.25 * np.sin(2 * np.pi * 23 * t)) + 0.7 * noise(2.0, 250, 1800)
    fx("ray", fade(np.tanh(x) * np.minimum(t / 0.9, 1) ** 3 * np.exp(-np.maximum(t - 1.5, 0) * 7), 0.02, 0.1))
    # Hot resin gives way: a soft crack, then steam that runs out of breath.
    t = tt(1.1); crack = noise(1.1, 300, 1800) * np.exp(-t * 38) + 0.6 * np.sin(sweep(130 * np.exp(-t * 9) + 60)) * np.exp(-t * 16)
    steam = (noise(1.1, 1600, 5200) + 0.6 * noise(1.1, 500, 1500)) * np.minimum(t / 0.05, 1) * np.exp(-t * 3.6) * (0.8 + 0.2 * np.sin(2 * np.pi * 11 * t))
    fx("hiss", fade(crack + 0.55 * steam, 0.004, 0.2))
    # A skin of dew closes over the ship, and draws back: one breath up, one breath down.
    t = tt(0.55); rise = t / 0.55
    skin = lambda f: sum(np.sin(sweep(f * k)) / k ** 1.5 for k in (1, 1.5, 2, 3)) * (0.8 + 0.2 * np.sin(2 * np.pi * 17 * t))
    fx("shield_on", fade(skin(170 + 260 * rise ** 0.6) * np.minimum(t / 0.10, 1) * np.exp(-np.maximum(t - 0.22, 0) * 9) + 0.5 * noise(0.55, 900, 4200) * np.exp(-((t - 0.16) * 11) ** 2), 0.01, 0.1), peak=0.7)
    fx("shield_off", fade(skin(400 - 270 * rise ** 0.7) * np.minimum(t / 0.03, 1) * np.exp(-t * 7) + 0.4 * noise(0.55, 500, 2600) * np.exp(-((t - 0.12) * 10) ** 2), 0.01, 0.1), peak=0.7)

    # A shot brushes past: air parts, and something in the wing hums.
    t = tt(0.24); sweep_by = np.exp(-((t - 0.07) * 22) ** 2)
    fx("dare", fade(noise(0.24, 900, 5200) * sweep_by + 0.55 * np.sin(sweep(520 + 620 * t / 0.24)) * np.exp(-((t - 0.10) * 17) ** 2) * (0.8 + 0.2 * np.sin(2 * np.pi * 38 * t)), 0.004, 0.05), peak=0.7)


# --- the bionic world -------------------------------------------------------------
# No swing, no breaks: everything falls on the grid, and what lives in there has to follow.

def anvil(f=310, k=9.0, d=0.5):
    """Plate struck with plate."""
    t = tt(d)
    x = sum(np.sin(2 * np.pi * f * r * t + r) * g * np.exp(-t * k * q) for r, g, q in ((1, 1, 1), (1.47, 0.8, 1.3), (2.09, 0.7, 1.5), (2.56, 0.5, 2.2), (3.93, 0.45, 3), (6.21, 0.3, 5)))
    return fade(np.tanh(0.8 * x + 0.9 * band(rng.standard_normal(len(t)), 1800, 9000) * np.exp(-t * 130)), 0.0005, 0.03)


def relay(f=2900):
    """A contact closes, and opens again."""
    t = tt(0.05)
    hit = lambda at, g: np.where(t >= at, np.exp(-np.maximum(t - at, 0) * 420), 0) * g
    return fade(band(rng.standard_normal(len(t)), f * 0.6, f * 2.4) * (hit(0, 1) + hit(0.017, 0.55)) * 2.2, 0.0005)


def press(d=0.42):
    """A piston comes down, and lets its air out."""
    t = tt(d)
    return fade(np.tanh(2.4 * np.sin(sweep(38 + 90 * np.exp(-t * 30))) * np.exp(-t * 11)) + 0.5 * band(rng.standard_normal(len(t)), 1400, 6500) * np.exp(-np.maximum(t - 0.09, 0) * 13) * (t > 0.09), 0.001, 0.04)


def motor(note, d, bite=1.0):
    """A bass without a finger on it: two oscillators, one bent by the other, cut off square."""
    t = tt(d)
    f = hz(note)
    x = np.sin(2 * np.pi * f * t + (1.0 + 2.6 * bite * np.exp(-t * 18)) * np.sin(2 * np.pi * f * 2 * t)) + 0.5 * np.sin(np.pi * f * 2 * t)
    return fade(np.tanh(1.7 * x), 0.002, 0.012)


def cell(note, d=0.3, index=2.2):
    """A struck reed of glass and wire: the voice of the machine's own melodies."""
    t = tt(d)
    f = hz(note)
    return fade(np.sin(2 * np.pi * f * t + index * np.exp(-t * 9) * np.sin(2 * np.pi * f * 3.5 * t)) * np.exp(-t * 5.5), 0.001, 0.02) * 0.8


def everyone(notes, d, vowel="ah"):
    """All of them on one vowel, cut off as if by a switch."""
    x = sum(throat(n + o + c, d, vowel) * g for n in notes for o, g in ((0, 1), (-12, 0.8)) for c in (-0.09, 0.0, 0.08)) / len(notes)
    t = tt(d)
    return fade(np.tanh(0.7 * x[:len(t)] * (0.80 + 0.20 * np.sign(np.sin(2 * np.pi * 32 * t)))), 0.02, 0.012) * 0.8


def siren(a, b, d):
    """A servo that turns from one place to another."""
    t = tt(d)
    f = hz(a) * (hz(b) / hz(a)) ** (0.5 - 0.5 * np.cos(np.pi * np.clip(t / d * 1.25, 0, 1)))
    return fade(saw_bank(f, d, 2600, 0.8, (-6, 6), True), 0.02, 0.05) * 0.6


def march(s, b, k="x...x...x...x...", c="....x.......x...", r="x.x.x.x.x.x.x.x.", a="", p="", f=310):
    """Kick, clap of plate, relays, anvil and press, each with a pattern of its own."""
    for pat, make, gain in ((k, kick, 0.95), (c, snap, 0.85), (r, relay, 0.40), (a, lambda: anvil(f), 0.42), (p, press, 0.80)):
        for i, x in enumerate(pat):
            if x in "xo":
                s.put("drums", b, i, make(), gain * (1 if x == "x" else 0.4))


def title_bionic():
    """The melody of the title, counted in: the same notes, none of them late, and a crowd that knows only one of them."""
    s = Song(108, 16, 0.0)
    hook = [(0, 74, 2), (3, 77, 1), (4, 76, 2), (7, 72, 1), (10, 69, 3), (14, 70, 1)]
    for b in range(16):
        root = (38, 38, 38, 34)[b % 4]
        for i in range(16):
            s.put("bass", b, i, motor(root + (12 if i % 4 == 2 else 0), s.step * 0.8, 0.4 + 0.6 * (i % 4 == 0)), 0.85 if i % 4 else 1.0)
        if b >= 2:
            march(s, b, "x...x...x...x..." if b % 8 != 7 else "x...x...x.x.xxxx", "....x.......x..." if b >= 4 else "", a="......x.......x." if b % 2 else "", p="x..............." if b % 4 == 0 else "")
        else:
            march(s, b, "x.......x.......", "", "x...x...x...x...")
        if b % 4 == 0 and b >= 4:
            s.put("stab", b, 0, everyone((62,), 14 * s.step), 0.9)
        if b % 4 == 2 and b >= 4:
            s.put("stab", b, 0, everyone((62, 65), 6 * s.step, "oh"), 0.8)
            s.put("stab", b, 8, everyone((58, 65), 6 * s.step, "oh"), 0.8)
        if b >= 6:
            s.line("lead", b, hook if b % 2 == 0 else [(n[0], n[1] - (5 if n[0] > 6 else 0), n[2]) for n in hook], lambda n, d: cell(n, max(0.3, d * 1.5)), 0.95)
        if b in (3, 11):
            s.put("lead", b, 8, siren(62, 74, 8 * s.step), 0.5)
    s.save("music_title_bionic", {"stab": 0.36, "lead": 0.33})


def skin():
    """The Plated Skin: a march across a hull, E minor. Under it, something still hums to itself."""
    s = Song(112, 24, 0.0)
    ch = [(64, 67, 71), (64, 67, 71), (60, 64, 67), (62, 66, 69)]
    roots = (40, 40, 36, 38)
    for b in range(24):
        c, sec = b % 4, b // 8
        march(s, b, "x...x...x...x..." if c != 3 else "x...x...x..xx.x.", "....x.......x...", "x.xxx.xxx.xxx.xx" if sec else "x.x.x.x.x.x.x.x.", "..........x....." if b % 2 else "......x.........", "x..............." if b % 4 == 0 else "")
        s.line("bass", b, [(i, roots[c] + o, 0.85, 0.5 + 0.5 * (i % 4 == 0)) for i, o in ((0, 0), (2, 0), (3, 12), (4, 0), (6, 0), (7, 10), (8, 0), (10, 0), (11, 12), (12, 7), (14, 10), (15, 12))], motor)
        if sec != 1 and b >= 2:
            for st in (0, 6) if b % 2 else (0, 6, 12):
                s.put("stab", b, st, stab(ch[c], 0.20, 2600), 0.7)
        if sec == 1:
            s.put("stab", b, 0, everyone((ch[c][0], ch[c][2]), 15 * s.step, "oh"), 0.75)
        if sec != 0:
            s.line("lead", b, [(0, 76, 3), (4, 79, 1), (6, 78, 1), (8, 76, 3), (12, 71, 3)] if b % 2 == 0 else [(0, 74, 3), (4, 72, 1), (6, 71, 1), (8, 72, 5)], lambda n, d: cell(n, d * 1.6), 0.9)
        elif b >= 2:
            for i in range(0, 16, 2):
                s.put("lead", b, i, cell(ch[c][(i // 2 + b) % 3] + 12, 0.16, 1.2), 0.4)
    s.save("music_skin")


def mains():
    """The Red Mains: pumps that push in threes against the four of the floor. A minor with a flat second."""
    s = Song(118, 24, 0.0)
    roots = (33, 33, 34, 31)
    ch = [(57, 60, 64), (57, 60, 64), (58, 62, 65), (55, 58, 62)]
    for b in range(24):
        c, sec = b % 4, b // 8
        march(s, b, "x...x...x...x...", "....x.......x..x" if c == 3 else "....x.......x...", "..x...x...x...x.", "", "x.....x.....x..." if b % 2 == 0 else "..x.....x.....x.")
        s.line("bass", b, [(i, roots[c] + (12 if i % 6 == 3 else 0), 1.4, 1.0 if i % 6 == 0 else 0.4) for i in range(0, 16, 3)] + [(14, roots[c] + 7, 1.2, 0.5)], motor, 1.05)
        for i in range(16):                                         # the flow
            if (i + b * 16) % 3 != 1:
                s.put("lead", b, i, drip(ch[c][(i + b * 16) % 3] + 24, 0.14), 0.30 if sec != 1 else 0.5)
        if sec >= 1:
            s.line("stab", b, [[(0, 69, 5), (6, 70, 5), (12, 67, 4)], [(0, 64, 11), (12, 65, 3)], [(0, 65, 5), (6, 62, 5), (12, 70, 4)], [(0, 69, 14)]][c], conch, 0.75)
        if sec != 1 and b >= 2:
            for st in (4, 12):
                s.put("stab", b, st, stab(ch[c], 0.24, 3000), 0.7)
        if c == 3:
            s.put("lead", b, 8, siren(69, 57, 8 * s.step), 0.45)
    s.save("music_mains", {"bass": 0.46})


def cradle():
    """The Cradles: a lullaby from a box that nobody winds up. F sharp minor, slow, a little too even."""
    s = Song(96, 20, 0.0)
    song = [[(0, 78, 3), (4, 81, 1), (6, 80, 1), (8, 78, 3), (12, 73, 3)], [(0, 74, 3), (4, 76, 1), (6, 74, 1), (8, 73, 6)], [(0, 71, 3), (4, 74, 1), (6, 73, 1), (8, 71, 3), (12, 69, 3)], [(0, 68, 5), (6, 69, 1), (8, 66, 7)]]
    ch = [(54, 57, 61), (50, 54, 57), (47, 50, 54), (49, 53, 56)]
    for b in range(20):
        c, sec = b % 4, b // 4
        march(s, b, "x.......x......." if sec % 2 == 0 else "x.....x.x.......", "........x......." if sec else "", "x...x...x...x..." if sec < 2 else "x.x.x.x.x.x.x.x.", "", "x..............." if b % 2 == 0 else "")
        s.put("bass", b, 0, motor(ch[c][0] - 12, 6 * s.step, 0.2), 0.9)
        s.put("bass", b, 8, motor(ch[c][0] - 12, 3 * s.step, 0.2), 0.8)
        s.put("bass", b, 12, motor(ch[c][2] - 24, 3 * s.step, 0.2), 0.7)
        s.put("stab", b, 0, pad(ch[c], 15.5 * s.step) if sec % 2 == 0 else everyone(ch[c][:2], 15 * s.step, "oh"), 0.7)
        if b >= 2:
            s.line("lead", b, song[c], lambda n, d: chime(n, max(0.7, d * 2.2)), 1.0)
        for i in range(0, 16, 2):
            s.put("lead", b, i, cell(ch[c][(i // 2) % 3] + 24, 0.12, 0.8), 0.28)
    heartbeat(s, (0, 1, 8, 9), 0.6)
    s.save("music_cradle", {"lead": 0.40, "stab": 0.26}, ("lead", 6, 0.36))


def works():
    """The Bone Works: anvils in canon over a hammer that never rests. C minor."""
    s = Song(124, 24, 0.0)
    roots = (36, 36, 39, 34)
    ch = [(60, 63, 67), (60, 63, 67), (63, 67, 70), (58, 62, 65)]
    beats = ("x..x..x...x.x...", "..x..x..x..x..x.", "x.x...x..x..x..x")
    for b in range(24):
        c, sec = b % 4, b // 8
        march(s, b, "x...x...x...x..." if c != 3 else "x...x.x.x...x.xx", "....x.......x...", "x.x.x.x.x.x.x.x.", beats[(b + sec) % 3], "x.......x......." if sec else "x...............", f=(262, 311, 392)[c % 3])
        for i, x in enumerate(beats[(b + sec + 1) % 3]):
            if x == "x" and sec:
                s.put("drums", b, i, anvil((466, 523, 622)[(i + b) % 3], 16, 0.3), 0.26)
        s.line("bass", b, [(0, roots[c], 1.8), (2, roots[c], 0.8), (4, roots[c] + 12, 0.8), (6, roots[c], 1.5), (8, roots[c], 0.8), (10, roots[c] + 1, 1.2), (12, roots[c] + 12, 0.8), (14, roots[c] + 10, 1.2)], growl, 1.0)
        if b >= 2 and sec != 1:
            for st in (0, 3, 6):
                s.put("stab", b, st, stab(ch[c], 0.22, 3600), 0.8)
        if sec == 1:
            s.put("stab", b, 0, everyone((ch[c][0],), 3 * s.step), 0.95)
            s.put("stab", b, 4, everyone((ch[c][0],), 3 * s.step), 0.95)
            s.put("stab", b, 8, everyone((ch[c][2],), 7 * s.step), 0.95)
        if sec >= 1:
            s.line("lead", b, [(0, 72, 2), (3, 75, 1), (5, 79, 2), (8, 78, 3), (12, 75, 3)] if b % 2 == 0 else [(0, 74, 2), (3, 72, 1), (5, 70, 2), (8, 72, 6)], thick, 0.75)
    for b in (0, 8, 16):
        s.put("drums", b, 0, crash(), 0.5)
    s.save("music_works", {"drums": 0.66})


def mind():
    """The Quiet Mind: one thought in sevens, turned over until it is smooth. B flat minor and a lot of room."""
    s = Song(100, 28, 0.0)
    thought = (70, 77, 73, 80, 77, 72, 75)
    ch = [(58, 61, 65), (54, 58, 61), (56, 60, 63), (53, 56, 60)]
    for b in range(28):
        c, sec = (b // 2) % 4, b // 7
        march(s, b, "x.......x......." if b % 2 == 0 else "x.....x...x.....", "........x......." if sec else "", "..x...x...x...x.", "", "")
        s.put("bass", b, 0, motor(ch[c][0] - 24, 7 * s.step, 0.3), 1.0)
        s.put("bass", b, 10, motor(ch[c][0] - 24 + (12 if b % 2 else 7), 4 * s.step, 0.3), 0.8)
        for i in range(16):                                         # seven against sixteen comes round after seven bars
            j = (b * 16 + i) % 7
            s.put("lead", b, i, cell(thought[j] - (12 if sec % 2 else 0), 0.30, 1.0 + 0.8 * (j == 0)), 0.62 if j == 0 else 0.34)
        if b % 2 == 0:
            s.put("stab", b, 0, glass(ch[c][2] + 24, 30 * s.step), 0.55)
            s.put("stab", b, 0, choir(ch[c], 28 * s.step, "oh"), 0.75 if sec else 0.5)
        if sec in (1, 3) and b % 2:
            s.put("stab", b, 8, everyone((ch[c][0],), 4 * s.step), 0.8)
    s.save("music_mind", {"stab": 0.34, "lead": 0.33}, ("lead", 7, 0.42))


def engine():
    """The Engine Heart: the clock, seen from inside. D minor, and the melody of the title as a memory."""
    s = Song(130, 32, 0.0)
    roots = (38, 38, 34, 36)
    ch = [(62, 65, 69), (62, 65, 69), (58, 62, 65), (60, 64, 67)]
    hook = [(0, 74, 2), (3, 77, 1), (4, 76, 2), (7, 72, 1), (10, 69, 3), (14, 70, 1)]
    for b in range(32):
        c, sec = b % 4, b // 8
        march(s, b, "x...x...x...x..." if c != 3 else "x...x...x...xx.x", "....x.......x...", "xoxoxoxoxoxoxoxo", "....x.......x..." if sec % 2 else "", "x..............." if b % 2 == 0 else "", f=587)
        for i in range(16):
            s.put("bass", b, i, motor(roots[c] + (0, 0, 12, 0, 7, 0, 12, 10)[i % 8], s.step * 0.75, 1.0 if i % 4 == 0 else 0.45), 0.85)
        if sec in (1, 3):
            for st in (0, 3, 6, 10):
                s.put("stab", b, st, stab(ch[c], 0.18, 3800), 0.75)
        elif b >= 2:
            s.put("stab", b, 0, everyone(ch[c][:2], 7 * s.step), 0.75)
            s.put("stab", b, 8, everyone(ch[c][1:], 7 * s.step), 0.75)
        if sec >= 1:
            up = 0 if sec < 3 else 12
            s.line("lead", b, hook if b % 2 == 0 else [(n[0], n[1] - (5 if n[0] > 6 else 0), n[2]) for n in hook], lambda n, d: cell(n + up, max(0.25, d * 1.4), 2.8), 0.85)
    for b in (8, 16, 24):
        s.put("drums", b, 0, crash(), 0.5)
    heartbeat(s, range(8), 0.6)
    s.save("music_engine", {"bass": 0.44})


def boss_skin():
    """The Unblinking: it sweeps the hull with a light, and the light has a pitch. E minor, pressing."""
    s = Song(134, 24, 0.0)
    roots = (40, 41, 40, 38)
    ch = [(64, 67, 71), (65, 69, 72), (64, 67, 71), (62, 66, 69)]
    theme = [[(0, 76, 2), (2, 77, 1), (4, 76, 2), (7, 71, 1), (8, 79, 4), (12, 77, 3)], [(0, 76, 2), (3, 74, 1), (4, 72, 2), (7, 74, 1), (8, 71, 7)]]
    for b in range(24):
        c, sec = b % 4, b // 8
        march(s, b, "x...x...x...x..." if b % 8 != 7 else "x...x...x.x.xxxx", "....x..o....x.o.", "xoxoxoxoxoxoxoxo", "x..x..x....x..x." if b % 2 else "..x..x....x..x..", "x.......x.......")
        for i in range(16):
            s.put("bass", b, i, motor(roots[c] + (12 if i in (3, 6, 11, 14) else 0), s.step * 0.8, 1.2 if i % 4 == 0 else 0.6), 0.9)
        for st in (0, 6, 11)[: 2 + b % 2]:
            s.put("stab", b, st, stab(ch[c], 0.26, 4200), 0.8)
        if b % 2 == 0:
            s.put("lead", b, 0, siren(64, 76, 16 * s.step), 0.34)
            s.put("lead", b + 1, 0, siren(76, 64, 16 * s.step), 0.34)
        if b >= 2 and sec != 1:
            s.line("lead", b, theme[b % 2], lambda n, d: acid(n, d, 2200), 0.62)
        if sec == 1:
            s.put("stab", b, 0, everyone((ch[c][0], ch[c][2]), 7 * s.step), 0.9)
            s.line("lead", b, theme[b % 2], lambda n, d: cell(n + 12, d * 1.4, 3), 0.8)
    for b in (0, 8, 16):
        s.put("drums", b, 0, crash(), 0.6)
    s.save("music_boss_skin", {"lead": 0.33})


def boss_mains():
    """The Siphon: six strokes to the bar, and each takes a little more than it gives. A minor, B flat always near."""
    s = Song(128, 24, 0.0)
    roots = (33, 34, 33, 29)
    ch = [(57, 60, 64), (58, 62, 65), (57, 60, 64), (53, 57, 60)]
    theme = [[(0, 69, 5), (6, 70, 2), (8, 69, 2), (10, 64, 5)], [(0, 65, 5), (6, 62, 2), (8, 65, 7)], [(0, 72, 5), (6, 70, 2), (8, 69, 2), (10, 76, 5)], [(0, 72, 3), (4, 69, 3), (8, 65, 7)]]
    for b in range(24):
        c, sec = b % 4, b // 8
        hold = b in (8, 9)                                          # it breathes in
        march(s, b, "x.....x.....x..." if hold else "x..x..x..x..x.x.", "" if hold else "....x.......x..o", "x.xx.xx.xx.xx.x.", "", "x.....x.....x..." if b % 2 == 0 else "..x.....x.....x.")
        for i, (st, f) in enumerate(((0, 72), (3, 96), (6, 72), (9, 110), (12, 84), (14, 128))):
            s.put("drums", b, st, tom(f), 0.55)
        s.line("bass", b, [(i, roots[c] + (12 if i % 6 == 3 else 0), 2.4) for i in range(0, 16, 3)], growl, 1.05)
        if not hold:
            for st in (0, 6, 12)[: 2 + b % 2]:
                s.put("stab", b, st, stab(ch[c], 0.26, 3800), 0.8)
        if b >= 2:
            s.line("stab", b, theme[c], conch, 0.85 if sec != 1 else 0.6)
        if sec == 1:
            s.put("stab", b, 0, everyone(ch[c][:2], 14 * s.step, "oh"), 0.7)
        for i in range(0, 16, 3):
            s.put("lead", b, i, drip(ch[c][i % 2 + 1] + 24, 0.18), 0.55)
        if c == 3:
            s.put("lead", b, 4, siren(81, 57, 12 * s.step), 0.5)
    for b in (0, 10, 16):
        s.put("drums", b, 0, crash(), 0.6)
    s.save("music_boss_mains", {"stab": 0.38})


def boss_cradle():
    """The Midwife: the lullaby again, with the door locked. F sharp minor, twice as fast."""
    s = Song(140, 24, 0.0)
    song = [[(0, 78, 2), (3, 81, 1), (4, 80, 2), (7, 78, 1), (8, 73, 4), (12, 78, 3)], [(0, 74, 2), (3, 76, 1), (4, 74, 2), (7, 73, 1), (8, 69, 7)], [(0, 71, 2), (3, 74, 1), (4, 73, 2), (7, 71, 1), (8, 69, 4), (12, 71, 3)], [(0, 68, 3), (4, 71, 3), (8, 73, 7)]]
    ch = [(54, 57, 61), (50, 54, 57), (47, 50, 54), (49, 53, 56)]
    for b in range(24):
        c, sec = b % 4, b // 8
        march(s, b, "x...x...x...x..." if sec != 1 else "x.....x...x.....", "....x.......x..." if c != 3 else "....x..x..x.xoxx", "xoxxxoxxxoxxxoxx", "......x.......x.", "x..............." if b % 2 == 0 else "", f=740)
        for i in range(0, 16, 1 if sec == 2 else 2):
            s.put("bass", b, i, motor(ch[c][0] - 12 + (0, 0, 12, 0)[(i // 2) % 4], s.step * (0.8 if sec == 2 else 1.5), 0.9 if i % 4 == 0 else 0.5), 0.9)
        for st in (0, 3, 6, 11)[: 3 + b % 2]:
            s.put("stab", b, st, stab([n + 12 for n in ch[c]], 0.20, 4200), 0.72)
        if b >= 2:
            s.line("lead", b, song[c], (lambda n, d: chime(n, max(0.5, d * 1.8))) if sec == 1 else (lambda n, d: thick(n, d * 1.1)), 1.0)
        if sec == 1:
            s.put("stab", b, 0, everyone(ch[c][:2], 15 * s.step, "oh"), 0.85)
        elif c == 3:
            for st in (8, 10, 12, 14):
                s.put("stab", b, st, everyone((61,), 1.6 * s.step, "eh"), 0.8)
    for b in (0, 8, 16):
        s.put("drums", b, 0, crash(), 0.6)
    s.save("music_boss_cradle", {"lead": 0.40})


def boss_works():
    """The Millwheel: it turns, everything else gives way. A hammer on every beat and anvils between, C minor."""
    s = Song(122, 24, 0.0)
    roots = (36, 37, 36, 34)
    ch = [(60, 63, 67), (61, 65, 68), (60, 63, 67), (58, 62, 65)]
    theme = [[(0, 72, 3), (3, 75, 3), (6, 73, 2), (8, 72, 7)], [(0, 73, 3), (3, 77, 3), (6, 75, 2), (8, 73, 4), (12, 70, 3)], [(0, 72, 3), (3, 75, 3), (6, 79, 2), (8, 78, 7)], [(0, 77, 3), (3, 75, 3), (6, 73, 2), (8, 70, 7)]]
    for b in range(24):
        c, sec = b % 4, b // 8
        march(s, b, "x...x...x...x...", "....x.......x...", "", "..x.x.x...x.x.x." if b % 2 else "x.x...x.x.x...x.", "x...x...x...x...", f=(262, 277, 311, 233)[c])
        for i, x in enumerate("..xx..x..xx...x."):
            if x == "x":
                s.put("drums", b, i, anvil((523, 622, 784)[(i + b) % 3], 18, 0.25), 0.30)
        s.line("bass", b, [(0, roots[c] - 12, 3.5), (4, roots[c], 1.5), (6, roots[c], 1.5), (8, roots[c] - 12, 3.5), (12, roots[c] + 6, 1.5), (14, roots[c], 1.5)], growl, 1.1)
        for st in (0, 8) if sec == 1 else (0, 3, 8, 11):
            s.put("stab", b, st, stab(ch[c], 0.30, 3400), 0.85)
        if b >= 2:
            s.line("lead", b, theme[c], thick, 1.0)
        if sec == 1:
            for st in (0, 4, 8, 12):
                s.put("stab", b, st, everyone((ch[c][0],), 3 * s.step), 1.0)
    for b in (0, 8, 16):
        s.put("drums", b, 0, crash(), 0.6)
    s.save("music_boss_works", {"drums": 0.68, "lead": 0.40})


def boss_mind():
    """The Choir: a thousand mouths and one word. The word is long, short, short, long. B flat minor."""
    s = Song(116, 24, 0.0)
    roots = (34, 30, 35, 29)
    ch = [(58, 61, 65), (54, 58, 61), (59, 62, 66), (53, 57, 60)]
    top = [(70, 73), (66, 70), (71, 74), (69, 72)]
    for b in range(24):
        c, sec = b % 4, b // 8
        march(s, b, "x...x...x...x..." if sec else "x.....x...x.....", "....x.......x..." if b >= 2 else "", "x.xxx.xxx.xxx.xx", "", "x..............." if b % 2 == 0 else "")
        s.line("bass", b, [(0, roots[c], 3), (4, roots[c], 1), (6, roots[c], 1), (8, roots[c], 3), (11, roots[c] + 12, 1), (12, roots[c] + 7, 1.5), (14, roots[c] + 12, 1.5)], motor, 1.05)
        for st, ln in ((0, 4), (5, 1), (7, 1), (9, 5)):             # the word
            s.put("stab", b, st, everyone(ch[c] if sec != 1 else ch[c][:1], ln * s.step, "ah" if b % 2 == 0 else "oh"), 1.0)
        if b >= 2:
            for st, n, ln in ((0, top[c][1], 4), (5, top[c][1], 1), (7, top[c][0], 1), (9, top[c][1] + (0 if b % 2 else 3), 6)):
                s.put("lead", b, st, glass(n + 12, (ln + 1.5) * s.step), 0.9)
                s.put("lead", b, st, cell(n, max(0.25, ln * s.step), 2.4), 0.75)
        if sec == 2:
            for i in range(16):
                s.put("lead", b, i, cell(ch[c][(i * 7) % 3] + 24, 0.12, 1.0), 0.32)
    for b in (0, 8, 16):
        s.put("drums", b, 0, crash(), 0.6)
    s.save("music_boss_mind", {"stab": 0.42, "lead": 0.32}, ("lead", 3, 0.30))


def boss_engine():
    """The Metronome: it decides when you beat. D minor, one tick for every step, and now and then it stops to see who goes on."""
    s = Song(144, 32, 0.0)
    roots = (38, 39, 38, 34)
    ch = [(62, 65, 69), (63, 67, 70), (62, 65, 69), (58, 62, 65)]
    theme = [[(0, 74, 2), (3, 77, 1), (4, 76, 2), (7, 72, 1), (8, 81, 4), (12, 79, 3)], [(0, 75, 2), (3, 79, 1), (4, 77, 2), (7, 75, 1), (8, 70, 7)],
             [(0, 74, 2), (3, 77, 1), (4, 76, 2), (7, 72, 1), (8, 69, 4), (12, 74, 3)], [(0, 77, 3), (4, 74, 3), (8, 70, 3), (12, 73, 3)]]
    for b in range(32):
        c, sec = b % 4, b // 8
        still = b in (16, 17)                                       # only the tick is left, and a heart
        if still:
            march(s, b, "", "", "x...x...x...x...", "x.......x.......", "", f=880)
            heartbeat(s, (b,), 1.0)
            continue
        march(s, b, "x...x...x...x..." if b % 8 != 7 else "x.x.x.x.xxx.xxxx", "....x..o....x..o", "xxxxxxxxxxxxxxxx", "x.......x......." if b % 2 else "....x.......x...", "x.......x.......", f=587)
        for i in range(16):
            s.put("bass", b, i, motor(roots[c] + (0, 0, 12, 0, 0, 12, 0, 7)[i % 8], s.step * 0.8, 1.3 if i % 4 == 0 else 0.7), 0.95)
        for st in (0, 3, 6, 8, 11, 14)[:: 1 if sec % 2 else 2]:
            s.put("stab", b, st, stab(ch[c], 0.20, 4600), 0.78)
        if b >= 2:
            s.line("lead", b, theme[c], (lambda n, d: cell(n, max(0.3, d * 1.5), 3.2)) if sec % 2 else (lambda n, d: acid(n, d, 2600)), 0.8)
        if sec in (1, 3):
            s.put("stab", b, 0, everyone(ch[c][:2], 3 * s.step), 0.9)
            s.put("stab", b, 8, everyone(ch[c][1:], 3 * s.step), 0.9)
    for b in (0, 8, 18, 24):
        s.put("drums", b, 0, crash(), 0.6)
    s.save("music_boss_engine", {"lead": 0.32})


def machine_sfx():
    """What only the bionic world needs."""
    # The one that kept the time is gone: a wire snaps, and what hung on it runs down.
    t = tt(0.9)
    wire = sum(np.sin(sweep(f * (1 + 1.4 * np.exp(-t * 40)) * np.exp(-t * 0.5))) * g for f, g in ((620, 1), (934, 0.7), (1511, 0.5), (2380, 0.3))) * np.exp(-t * 8)
    down = saw_bank(np.maximum(40, 330 * np.exp(-t * 3.6)), 0.9, 1500, 0.8) * np.exp(-t * 3.2) * np.minimum(t / 0.05, 1)
    write("sfx_cut", fade(np.tanh(1.3 * (wire + 0.7 * down + 1.2 * band(rng.standard_normal(len(t)), 1500, 9000) * np.exp(-t * 90))), 0.0008, 0.1))
    # The world turns over on the title screen.
    x = np.zeros(int(0.9 * SR))
    for at, clip, g in ((0.0, relay(2400), 0.8), (0.05, press(0.5), 1.0), (0.09, anvil(196, 6, 0.75), 0.6), (0.14, chime(62, 0.7), 0.5)):
        i = int(at * SR)
        x[i:i + len(clip)] += clip[: len(x) - i] * g
    write("sfx_turn", fade(x, 0.001, 0.1))


def wrecks():
    """Machines that burst, in three sizes: plate tears, what was inside falls out and rings, a current looks for a way out."""
    for size, name in enumerate(("wreck_small", "wreck_big", "wreck_boss")):
        d = (0.55, 1.2, 2.6)[size]
        t = tt(d)
        x = np.zeros(len(t))

        def put(at, clip, gain):
            i = int(at * SR)
            n = min(len(clip), len(x) - i)
            if n > 0:
                x[i:i + n] += clip[:n] * gain

        def tear(at, gain):
            u = tt(d - at)
            k = (11, 6, 3.2)[size]
            body = 1.5 * np.sin(sweep((62, 46, 34)[size] * (1 + 3.2 * np.exp(-u * 30)))) * np.exp(-u * k)
            for lo, hi, level, fall in ((120, 700, 1.6, 1.6), (700, 2600, 1.5, 2.6), (2600, 7500, 0.9, 5.0)):
                # Plate does not tear evenly: it sticks and slips.
                rough = 0.55 + 0.45 * np.sign(np.sin(sweep(70 + 90 * np.exp(-u * 6))))
                body = body + level * 2.6 * band(rng.standard_normal(len(u)), lo, hi) * rough * np.exp(-u * k * fall)
            put(at, body, gain)

        for at, gain in ((0.0, 1.0), (0.26, 0.8), (0.62, 0.95))[:3 if size == 2 else 1]:
            tear(at, gain)
            put(at, anvil(rng.uniform(130, 190) / (1 + 0.35 * size), 7 - 1.6 * size, min(0.5 + 0.4 * size, d - at)), 0.75 * gain)
        for _ in range((4, 11, 30)[size]):                          # bolts and wheels hit the ground
            put(0.04 + d * 0.72 * rng.random() ** 1.3, anvil(rng.uniform(700, 2300), rng.uniform(16, 34), 0.16), rng.uniform(0.10, 0.26))
        for _ in range((1, 3, 7)[size]):                            # and sparks jump
            u = tt(rng.uniform(0.03, 0.09))
            put(0.03 + d * 0.5 * rng.random(), band(rng.standard_normal(len(u)), 2200, 8500) * (np.sin(2 * np.pi * 100 * u) > 0.2) * np.exp(-u * 18), 0.8)
        if size == 2:                                               # last of all, everything that turned runs down
            run = saw_bank(np.maximum(24, 170 * np.exp(-t * 1.25)), d, 900, 0.7)
            x += 0.9 * run / np.abs(run).max() * np.exp(-t * 0.9) * np.minimum(t / 0.1, 1)
        write("sfx_" + name, fade(band(np.tanh(x * 0.8), 28, 8000), 0.0008, d * 0.22), 0.8)


def hook():
    """A burr catches: three dry hooks one after the other, and a thread that is pulled tight."""
    d = 0.20
    t = tt(d)
    x = 0.55 * np.sin(sweep(240 + 520 * (t / d) ** 2)) * np.exp(-t * 15) * np.minimum(t / 0.012, 1)
    for at, gain, lo in ((0.0, 1.0, 1400), (0.030, 0.8, 1900), (0.052, 0.65, 2500)):
        u = tt(d - at)
        i = len(t) - len(u)
        x[i:] += 2.6 * gain * band(rng.standard_normal(len(u)), lo, lo * 2.6) * np.exp(-u * 130)
        x[i:] += 0.35 * gain * np.sin(sweep(np.full(len(u), lo * 0.42))) * np.exp(-u * 90)
    write("sfx_hook", fade(np.tanh(x)), 0.7)


ALL = (sfx, jingles, title, jungle, swamp, water, desert, mountain, trench, lava, boss_jungle, boss_swamp, boss_water, boss_desert, boss_mountain, boss_trench, boss_lava, shop,
       machine_sfx, title_bionic, skin, mains, cradle, works, mind, engine, boss_skin, boss_mains, boss_cradle, boss_works, boss_mind, boss_engine, wrecks, hook)
asked = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
for make in ALL:
    if not asked or make.__name__ in asked:
        make()
