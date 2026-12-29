"""Draws the small signs that say what a gift changes or what a setting is about: a heart for life, a wing for speed, an eye for the screen.

Run:  Blender -b --factory-startup --python-exit-code 1 -P tools/make_signs.py [-- --sheet file.png]

They are plain white shapes, because the game gives them their colour: teal for a gain, ruby for a price, and one for each group of settings.
Every shape is a formula, negative inside. --sheet also saves all of them side by side.
"""
import os
import sys

import bpy
import numpy as np

OUT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "assets", "pictures")
N = 96
# Points in a pixel, each way, for smooth edges.
FINE = 6
PI = np.pi
# From -1 to 1, y up.
X, Y = np.meshgrid(*[(np.arange(N * FINE) + 0.5) / (N * FINE) * 2 - 1] * 2)


def turned(x, y, a):
    c, s = np.cos(a), np.sin(a)
    return x * c + y * s, -x * s + y * c


def ball(x, y, r, at=(0, 0)):
    return np.hypot(x - at[0], y - at[1]) - r


def stroke(x, y, a, b, r0, r1=None):
    """From a to b, as thick as r0 at one end and r1 at the other."""
    r1 = r0 if r1 is None else r1
    d = (b[0] - a[0], b[1] - a[1])
    t = np.clip(((x - a[0]) * d[0] + (y - a[1]) * d[1]) / (d[0] ** 2 + d[1] ** 2), 0, 1)
    return np.hypot(x - a[0] - t * d[0], y - a[1] - t * d[1]) - (r0 + (r1 - r0) * t)


def leaf(x, y, at, a, length, width, belly=0.5):
    """A petal that grows from `at` in the direction a, pointed at both ends."""
    u, v = turned(x - at[0], y - at[1], a)
    t = np.clip(u / length, 0, 1)
    half = width * np.sin(PI * t ** (np.log(0.5) / np.log(belly))) ** 0.8
    return np.where((u < 0) | (u > length), np.hypot(u - np.clip(u, 0, length), v), (np.abs(v) - half) * 0.85)


def arc(x, y, r, thick, a0, a1):
    """Part of a ring, from a0 counterclockwise to a1."""
    mid, half = (a0 + a1) / 2, (a1 - a0) / 2
    u, v = turned(x, y, mid)
    inside = np.abs(np.arctan2(v, u)) <= half
    ends = np.minimum(np.hypot(u - r * np.cos(half), v - r * np.sin(half)), np.hypot(u - r * np.cos(half), v + r * np.sin(half)))
    return np.where(inside, np.abs(np.hypot(x, y) - r), ends) - thick


def any_of(*d):
    return np.minimum.reduce(d)


def without(d, *holes):
    return np.maximum(d, -np.minimum.reduce(holes))


def round_(n, f, phase=0.0):
    return any_of(*(f(*turned(X, Y, 2 * PI * i / n + phase)) for i in range(n)))


def heart():
    x, y = X * 1.28, (Y + 0.06) * 1.28 + 0.10
    return (x * x + y * y - 1) ** 3 - x * x * y ** 3


def hurt():
    """A heart with a crack."""
    zigzag = [(0.10, 0.95), (-0.16, 0.36), (0.16, 0.10), (-0.12, -0.24), (0.06, -0.62)]
    return without(heart(), *(stroke(X, Y, a, b, 0.075 - 0.012 * i, 0.063 - 0.012 * i) for i, (a, b) in enumerate(zip(zigzag, zigzag[1:]))))


def wing():
    feathers = [leaf(X, Y, (-0.72 + 0.20 * i, 0.26 + 0.06 * i), -1.85 + 0.25 * i, 0.92 - 0.01 * i, 0.165, 0.60) for i in range(6)]
    return any_of(stroke(X, Y, (-0.78, 0.28), (0.44, 0.64), 0.15, 0.08), *feathers)


def thorn():
    """Three barbs that point up the screen."""
    side = [leaf(X, Y, (s * 0.10, -0.72), PI / 2 - s * 0.52, 1.22, 0.17, 0.32) for s in (-1, 1)]
    return any_of(leaf(X, Y, (0, -0.84), PI / 2, 1.76, 0.23, 0.32), *side)


def volley():
    """One barb after the other."""
    return any_of(*(leaf(X, Y, (0, 0.10 + 0.56 * i), PI / 2 + s * 2.25, 0.88, 0.13, 0.42) for i in (-1, 0, 1) for s in (-1, 1)))


def lungs():
    def lobe(x):
        top = leaf(x, Y, (0.20, 0.50), -1.12, 1.42, 0.40, 0.62)
        return without(top, stroke(x, Y, (0.26, 0.18), (0.50, -0.34), 0.045, 0.02))
    return any_of(lobe(X), lobe(-X), stroke(X, Y, (0, 0.88), (0, 0.42), 0.085), stroke(X, Y, (0, 0.44), (0.24, 0.24), 0.07), stroke(X, Y, (0, 0.44), (-0.24, 0.24), 0.07))


def again():
    """It comes back: a turn that bites its tail."""
    ring = arc(X, Y, 0.60, 0.115, -0.75 * PI, 0.72 * PI)
    u, v = turned(X - 0.60 * np.cos(0.72 * PI), Y - 0.60 * np.sin(0.72 * PI), 0.72 * PI + PI / 2 + 0.25)
    return any_of(ring, np.maximum(np.abs(v) * 0.80 + u * 0.60 - 0.24, -u - 0.14))


def frost():
    def arm(x, y):
        return any_of(stroke(x, y, (0, 0), (0.86, 0), 0.075), *(stroke(x, y, (0.46, 0), (0.70, s * 0.25), 0.06) for s in (-1, 1)))
    return round_(6, arm, PI / 6)


def flame():
    body = any_of(ball(X, Y, 0.50, (0, -0.36)), leaf(X, Y, (0.06, -0.62), PI / 2 + 0.10, 1.52, 0.44, 0.34), leaf(X, Y, (-0.28, -0.50), PI / 2 + 0.34, 0.98, 0.24, 0.40), leaf(X, Y, (0.32, -0.52), PI / 2 - 0.26, 0.86, 0.22, 0.40))
    return without(body, any_of(ball(X, Y, 0.20, (0, -0.48)), leaf(X, Y, (0, -0.62), PI / 2, 0.74, 0.17, 0.32)))


def comet():
    """A shot that has just passed."""
    tails = [stroke(X, Y, (0.36, 0.34), (x, y), r, 0.01) for x, y, r in ((-0.86, -0.42, 0.17), (-0.42, -0.86, 0.17), (-0.86, -0.86, 0.22))]
    return any_of(ball(X, Y, 0.42, (0.40, 0.40)), *tails)


def flower():
    petals = round_(6, lambda x, y: leaf(x, y, (0.12, 0), 0, 0.82, 0.27, 0.60), PI / 6)
    return any_of(without(petals, ball(X, Y, 0.31)), ball(X, Y, 0.20))


def drop():
    """A healing drop, with a cross cut out."""
    body = any_of(ball(X, Y, 0.56, (0, -0.32)), leaf(X, Y, (0, -0.80), PI / 2, 1.72, 0.52, 0.30))
    return without(body, stroke(X, Y, (0, -0.62), (0, -0.04), 0.085), stroke(X, Y, (-0.29, -0.33), (0.29, -0.33), 0.085))


def seed():
    """The ship itself."""
    wings = [leaf(X, Y, (s * 0.12, 0.10), PI / 2 - s * a, l, w, 0.62) for s in (-1, 1) for a, l, w in ((1.95, 0.88, 0.22), (1.30, 0.62, 0.13))]
    return any_of(leaf(X, Y, (0, -0.80), PI / 2, 1.66, 0.27, 0.46), *wings)


def spike():
    """An enemy's shot."""
    return without(any_of(ball(X, Y, 0.44), round_(8, lambda x, y: stroke(x, y, (0.30, 0), (0.90, 0), 0.16, 0.01))), ball(X, Y, 0.17))


def star():
    r, a = np.hypot(X, Y), np.arctan2(Y, X) - PI / 2
    k = np.abs((a / (2 * PI) * 5) % 1 - 0.5) * 2
    return (r - (0.40 + 0.52 * k ** 1.25)) * 0.72 - 0.02


def eye():
    lid = np.maximum(ball(X, Y, 1.02, (0, -0.52)), ball(X, Y, 1.02, (0, 0.52)))
    return any_of(without(lid, ball(X, Y, 0.40)), without(ball(X, Y, 0.29), ball(X, Y, 0.10, (0.09, 0.10))), *(stroke(X, Y, (0.98 * np.cos(a), 0.86 * np.sin(a)), (0.76 * np.cos(a), 0.66 * np.sin(a)), 0.05) for a in (PI / 2 - 0.62, PI / 2, PI / 2 + 0.62)))


def fern():
    """All its small leaves are what costs time to draw."""
    blades = [leaf(X, Y, (0.05 * np.sin(i), -0.62 + 0.22 * i), PI / 2 - s * (1.12 - 0.05 * i), 0.78 - 0.095 * i, 0.105, 0.55) for i in range(7) for s in (-1, 1)]
    return any_of(stroke(X, Y, (0, -0.95), (0, 0.72), 0.06, 0.025), leaf(X, Y, (0, 0.62), PI / 2, 0.36, 0.08), *blades)


def beat():
    """What a heart draws when it beats once, and the seed that draws it."""
    line = [(-0.94, -0.10), (-0.50, -0.10), (-0.26, 0.74), (0.12, -0.74), (0.34, 0.14), (0.48, -0.10), (0.70, -0.10)]
    return any_of(*(stroke(X, Y, a, b, 0.085) for a, b in zip(line, line[1:])), ball(X, Y, 0.20, (0.76, -0.10)))


def note():
    """Two seeds on a stalk, and the stalk has leaves."""
    seeds = [ball((X - x) * 0.82, (Y - y) * 1.15, 0.23) for x, y in ((-0.60, -0.66), (0.32, -0.48))]
    return any_of(*seeds, stroke(X, Y, (-0.37, -0.62), (-0.37, 0.42), 0.065), stroke(X, Y, (0.55, -0.44), (0.55, 0.62), 0.065), stroke(X, Y, (-0.37, 0.42), (0.55, 0.62), 0.125), leaf(X, Y, (0.50, 0.58), 0.70, 0.46, 0.13))


def call():
    """A seed that speaks."""
    waves = [arc(X + 0.50, Y, r, 0.075, -0.80 + 0.06 * i, 0.80 - 0.06 * i) for i, r in enumerate((0.62, 0.94, 1.26))]
    return any_of(leaf(X, Y, (-0.74, -0.50), PI / 2 + 0.05, 1.0, 0.24, 0.5), *waves)


def record():
    """The rings of a tree."""
    r = np.hypot(X, Y) * (1 + 0.025 * np.sin(3 * np.arctan2(Y, X) + 0.6))
    return any_of(np.abs(r - 0.86) - 0.065, np.abs(r - 0.60) - 0.05, np.abs(r - 0.37) - 0.045, r - 0.15)


def shell():
    """A seed that nothing can reach."""
    return any_of(without(ball(X, Y, 0.94), ball(X, Y, 0.80)), leaf(X, Y, (0, -0.56), PI / 2, 1.12, 0.24, 0.42), *(leaf(X, Y, (s * 0.10, -0.02), PI / 2 - s * 1.75, 0.52, 0.13, 0.6) for s in (-1, 1)))


def mouse():
    """The animal."""
    body = np.hypot((X + 0.02) * 0.92, (Y + 0.26) * 1.34) - 0.56
    head = leaf(X, Y, (0.10, -0.12), -0.16, 0.86, 0.33, 0.36)
    tail = [stroke(X, Y, a, b, 0.05, 0.045) for a, b in (((-0.48, -0.52), (-0.78, -0.50)), ((-0.78, -0.50), (-0.93, -0.28)), ((-0.93, -0.28), (-0.82, -0.02)))]
    return without(any_of(np.maximum(body, -Y - 0.66), head, ball(X, Y, 0.25, (0.20, 0.24)), stroke(X, Y, (0.18, -0.64), (0.40, -0.64), 0.055), stroke(X, Y, (-0.30, -0.64), (-0.08, -0.64), 0.055), *tail), ball(X, Y, 0.13, (0.20, 0.25)), ball(X, Y, 0.055, (0.62, -0.12)))


def finger():
    """A fingertip that touches something, with the rings it makes."""
    tip = stroke(X, Y, (0.0, -0.02), (0.0, -1.2), 0.25, 0.30)
    nail = stroke(X, Y, (0.0, -0.02), (0.0, -0.12), 0.12)
    return any_of(without(tip, nail), *(arc(X, Y + 0.02, r, 0.055, PI * 0.12, PI * 0.88) for r in (0.50, 0.78)))


def pebble(x0, y0, x1, y1, r):
    """A flat stone between two corners."""
    dx, dy = np.abs(X - (x0 + x1) / 2) - (x1 - x0) / 2 + r, np.abs(Y - (y0 + y1) / 2) - (y1 - y0) / 2 + r
    return np.hypot(np.maximum(dx, 0), np.maximum(dy, 0)) + np.minimum(np.maximum(dx, dy), 0) - r


def keys():
    """Pebbles in three rows."""
    top = [pebble(-0.96 + 0.48 * i, 0.20, -0.58 + 0.48 * i, 0.58, 0.13) for i in range(4)]
    middle = [pebble(-0.90 + 0.48 * i, -0.24, -0.52 + 0.48 * i, 0.12, 0.13) for i in range(4)]
    return any_of(*top, *middle, pebble(-0.60, -0.68, 0.52, -0.32, 0.15))


def pad():
    """A gourd with two handles."""
    grips = [stroke(X, Y, (s * 0.52, 0.14), (s * 0.76, -0.50), 0.32, 0.17) for s in (-1, 1)]
    body = any_of(pebble(-0.62, -0.14, 0.62, 0.50, 0.28), *grips)
    cross = any_of(stroke(X, Y, (-0.60, 0.16), (-0.32, 0.16), 0.05), stroke(X, Y, (-0.46, 0.02), (-0.46, 0.30), 0.05))
    return without(body, cross, *(ball(X, Y, 0.065, (0.46 + 0.15 * np.cos(a), 0.16 + 0.15 * np.sin(a))) for a in (0, PI / 2, PI, 1.5 * PI)))


def go():
    """Two leaves that meet in a tip: there is more behind this."""
    return any_of(*(leaf(X, Y, (0.62, 0), PI - s * 0.80, 1.18, 0.21, 0.42) for s in (-1, 1)), ball(X, Y, 0.10, (0.58, 0)))


SIGNS = {"heart": heart, "hurt": hurt, "wing": wing, "thorn": thorn, "volley": volley, "lungs": lungs, "again": again, "frost": frost, "flame": flame,
         "comet": comet, "flower": flower, "drop": drop, "seed": seed, "spike": spike, "star": star,
         "eye": eye, "fern": fern, "beat": beat, "note": note, "call": call, "record": record, "shell": shell, "mouse": mouse, "finger": finger,
         "keys": keys, "pad": pad, "go": go}


def save(path, alpha):
    h, w = alpha.shape
    img = bpy.data.images.new("sign", w, h, alpha=True)
    img.alpha_mode = "STRAIGHT"
    rgba = np.ones((h, w, 4), dtype=np.float32)
    rgba[..., 3] = alpha
    img.pixels.foreach_set(rgba.ravel())
    img.filepath_raw, img.file_format = path, "PNG"
    img.save()


argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
drawn = {name: (f() < 0).reshape(N, FINE, N, FINE).mean((1, 3)) for name, f in SIGNS.items()}
for name, alpha in drawn.items():
    save(os.path.join(OUT, f"sign_{name}.png"), alpha)
print("signs", len(drawn))
if "--sheet" in argv:
    save(os.path.abspath(argv[argv.index("--sheet") + 1]), np.concatenate(list(drawn.values()), axis=1))
