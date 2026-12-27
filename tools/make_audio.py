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


def boss():
    """Guardian and boss loop: alarm stabs, chopped snares, C-sharp minor."""
    s = Song(136, 16, 0.0)
    A = [(0, 37, 1), (2, 37, 1), (3, 49, 1), (6, 38, 1.5), (8, 37, 1), (10, 44, 1), (11, 43, 1), (14, 40, 1.5)]
    for b in range(16):
        s.drums(b, *(FILL if b % 4 == 3 else BREAKS[(b * 3) % 4]))
        s.line("bass", b, [(a, n + (3 if b % 8 >= 6 else 0), l) for a, n, l in A], bass)
        s.put("stab", b, 0, stab((61, 64, 68), 0.4, 4500), 0.9)
        s.put("stab", b, 9 if b % 2 else 6, stab((62, 65, 69), 0.3, 4500), 0.9)
        if b >= 8:
            for i in range(0, 16, 2):
                s.put("lead", b, i, saw_bank(hz(73 + (1 if i % 4 else 0)), s.step, 2600, 0.5, (-8, 8)) * np.exp(-tt(s.step) * 9), 0.5)
        if b % 8 == 5:
            s.put("lead", b, 0, throat(49, 6 * s.step, "oh"), 0.6)
    heartbeat(s, range(0, 16, 4), 0.7)
    s.save("music_boss")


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


ALL = (sfx, jingles, title, jungle, swamp, water, desert, mountain, lava, boss, shop)
asked = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
for make in ALL:
    if not asked or make.__name__ in asked:
        make()
