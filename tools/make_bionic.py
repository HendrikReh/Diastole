"""Builds the models of the bionic world and writes assets/models/*.glb.

Run:  Blender -b --factory-startup --python-exit-code 1 -P tools/make_bionic.py [-- [groups] [--sheet out.png]]
`groups` are names from ALL at the end of this file, to make only those.

The conventions are those of make_models.py, and so are the tools: this file adds what cuts, turns and bolts. Nothing here is
only a machine. Something alive is caught in every one of them, and "glow_signal" is the light that keeps it in step.
The game gives that light, and the channels in "lumen", the colour of the region.
"""
import math
import os
import random
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector, geometry

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import make_models as M
from make_models import BONE, CREAM, GOLD, LEAF, LIME, PI, TAU, WHITE, Part, Sheet, euler, fbm, lerp, polar, ridge, skull

M.MATS.update({
    "plate": ((0.26, 0.27, 0.28), 0.45, 0), "alloy": ((0.62, 0.63, 0.64), 0.35, 0), "hide": ((0.62, 0.58, 0.54), 0.45, 0),
    "cable": ((0.07, 0.07, 0.075), 0.5, 0), "lumen": ((0.14, 0.22, 0.14), 0.45, 0.15), "glow_signal": ((0.22, 1.0, 0.10), 0.4, 5),
})
M.MATS.update({depth + name: M.MATS[name] for depth in ("deep_", "near_") for name in ("plate", "alloy", "hide", "cable", "lumen", "glow_signal")})
DEPTH = {"now": ""}
HARD = ("plate", "alloy", "lumen", "glow_signal")
DARK, MID, BRASS, COPPER, RUSTY = (0.42, 0.44, 0.48), (0.72, 0.74, 0.77), (1.0, 0.74, 0.38), (1.0, 0.56, 0.38), (0.82, 0.52, 0.36)
PALE, SICK, BRUISE, RAW = (1.0, 0.96, 0.92), (0.80, 0.92, 0.76), (0.62, 0.56, 0.74), (1.0, 0.66, 0.60)
V = lambda x, y, z=0.0: Vector((x, y, z))


# --- tools --------------------------------------------------------------------

def sharpen(p, hard=HARD):
    """Where two faces of metal meet at an angle, the edge stays sharp."""
    bmesh.ops.recalc_face_normals(p.bm, faces=p.bm.faces)
    p.bm.normal_update()
    hard = [m in hard for m in p.slots]
    for e in p.bm.edges:
        if len(e.link_faces) == 2 and all(hard[f.material_index] for f in e.link_faces) and e.calc_face_angle(0) > 0.56:
            e.smooth = False


def export(name, *parts):
    for p in parts:
        if isinstance(p, Part):
            sharpen(p, (*HARD, "petal") if name.startswith("shot_") else HARD)
            # The same plate is dark in the land, brighter in what flies over it, and in between in the walls.
            p.slots = [DEPTH["now"] + m if DEPTH["now"] + m in M.MATS else m for m in p.slots]
    M.export(name, *parts)


def ngon(n, r, phase=0.0, squash=1.0):
    return [(r * math.cos(TAU * (i + phase) / n), r * squash * math.sin(TAU * (i + phase) / n)) for i in range(n)]


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def toothed(n, r0, r1, duty=0.5):
    """The outline of a gear."""
    out = []
    for i in range(n):
        for u, r in ((0.0, r0), (0.5 - duty / 2, r0), (0.5 - duty / 3, r1), (0.5 + duty / 3, r1), (0.5 + duty / 2, r0)):
            a = TAU * (i + u) / n
            out.append((r * math.cos(a), r * math.sin(a)))
    return out


def inset(o, d):
    """Moves an outline that runs anticlockwise inwards."""
    out = []
    for i, q in enumerate(o):
        a, q, b = Vector(o[i - 1]), Vector(q), Vector(o[(i + 1) % len(o)])
        e, f = (q - a).normalized(), (b - q).normalized()
        n = Vector((-e.y - f.y, e.x + f.x))
        out.append(tuple(q + n * (2 * d / max(0.5, n.length_squared))))
    return out


def loft(p, mat, loops, tint=None, foot=0.55, caps=True, at=(0, 0, 0), rot=(0, 0, 0), warp=None):
    """Skins outlines of equal length, given as (points, z). The lowest is darkened to `foot`, since light rarely gets there."""
    n, tint = len(loops[0][0]), tint or WHITE
    zs = [z for _, z in loops]
    lo, hi = min(zs), max(zs)
    shade = lambda z: tuple(c * (foot + (1 - foot) * (z - lo) / max(1e-6, hi - lo)) for c in tint)
    verts = [V(x, y, z) for o, z in loops for x, y in o]
    cols = [shade(z) for o, z in loops for _ in o]
    faces = [(k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i) for k in range(len(loops) - 1) for i in range(n)]
    if caps:
        for k in (0, len(loops) - 1):
            for a, b, c in geometry.tessellate_polygon([[V(x, y) for x, y in loops[k][0]]]):
                faces.append((k * n + a, k * n + b, k * n + c))
    if warp:
        verts = [warp(v) for v in verts]
    p.add(mat, verts, faces, cols, at=at, rot=rot)


def prism(p, mat, outline, z0, z1, cut=0.04, **kw):
    """A plate cut to an outline, its upper edge taken off."""
    loft(p, mat, [(outline, z0), (outline, z1 - cut), (inset(outline, cut), z1)], **kw)


def hoop(p, mat, outer, inner, z0, z1, cut=0.04, **kw):
    """The same with a hole. Both outlines have as many points."""
    loft(p, mat, [(inner, z0), (outer, z0), (outer, z1 - cut), (inset(outer, cut), z1), (inset(inner, -cut), z1), (inner, z1 - cut), (inner, z0)], caps=False, **kw)


def gear(p, mat, n, r0, r1, hole, z0, z1, cut=0.05, **kw):
    outer = toothed(n, r0, r1)
    hoop(p, mat, outer, [tuple(Vector(q).normalized() * hole) for q in outer], z0, z1, cut, **kw)


def box(p, mat, size, at=(0, 0, 0), rot=(0, 0, 0), cut=0.04, tint=None, foot=0.75):
    x, y, z = (s / 2 for s in size)
    cut = min(cut, x * 0.8, y * 0.8, z * 0.8)
    o, i = rect(-x, -y, x, y), rect(-x + cut, -y + cut, x - cut, y - cut)
    loft(p, mat, [(i, -z), (o, -z + cut), (o, z - cut), (i, z)], tint, foot, at=at, rot=rot)


def turn(p, mat, profile, at=(0, 0, 0), rot=(0, 0, 0), n=28, tint=None, tip=None):
    """Turned on a lathe: (radius, z) from the outside to the middle."""
    p.dish(mat, profile, at, rot, n=n, amp=0.0, tint=tint, tip=tip)


def towards(d):
    """The rotation that takes +Z to `d`."""
    return tuple(Vector(d).to_track_quat("Z", "Y").to_euler("XYZ"))


def rod(p, mat, a, b, r, n=10, tint=None, r1=None):
    p.tube(mat, [a, b], [r, r1 or r], n=n, amp=0.0, steps=6, tint=tint)


def hose(p, pts, r, n=9, tint=None, clamps=(), steps=None):
    """Ribbed cable, with metal collars at the given places between 0 and 1."""
    p.tube("cable", pts, [r, r], n=n, amp=0.0, tint=tint, steps=steps)
    path = M.spline(pts, 40)
    for u in clamps:
        k = min(39, max(1, int(u * 40)))
        turn(p, "alloy", [(r * 0.9, -r * 0.55), (r * 1.32, -r * 0.45), (r * 1.32, r * 0.45), (r * 0.9, r * 0.55)], path[k], towards(path[k + 1] - path[k - 1]), n=12, tint=MID)


def port(p, r, at, rot=(0, 0, 0), glow="glow_signal", tint=MID, iris=0):
    """A lamp in a turned collar: the sign to shoot here. Bosses do not wear it on what can be hurt. That has a `gap`."""
    turn(p, "alloy", [(r * 1.95, -r * 0.9), (r * 1.85, -r * 0.05), (r * 1.55, r * 0.30), (r * 1.22, r * 0.34), (r * 1.06, r * 0.05), (r * 0.95, -r * 0.3)], at, rot, n=24, tint=tint)
    d = euler(rot) @ V(0, 0, 1)
    p.blob(glow, r, Vector(at) + d * r * 0.02, (1, 1, 0.62) if rot == (0, 0, 0) else (1, 1, 1), amp=0.0, sub=3)
    for i in range(iris):
        q = polar(r * 1.70, TAU * i / iris, r * 0.22)
        p.blob("plate", r * 0.15, Vector(at) + euler(rot) @ q, amp=0.0, sub=1, tint=DARK)


def muzzle(p, at, r, tilt=0.95, tint=MID, glow="glow_signal"):
    """The open end of a barrel that points along -Y and slightly up."""
    d = euler((tilt, 0, 0)) @ V(0, 0, 1)
    turn(p, "alloy", [(r * 0.9, -r * 0.9), (r * 1.25, -r * 0.7), (r * 1.25, -r * 0.1), (r * 1.42, 0.0), (r * 1.42, r * 0.34), (r * 0.95, r * 0.34), (r * 0.72, -r * 0.4), (r * 0.03, -r * 0.5)], at, (tilt, 0, 0), n=24, tint=tint)
    p.blob(glow, r * 0.60, Vector(at) - d * r * 0.20, amp=0.0, sub=3)


def slot(p, w, h, at, rot=(0, 0, 0), glow="glow_signal", tint=MID, deep=0.10):
    """A lit slit in a frame."""
    k = min(w, h) * 0.45
    hoop(p, "alloy", rect(-w / 2 - k, -h / 2 - k, w / 2 + k, h / 2 + k), rect(-w / 2, -h / 2, w / 2, h / 2), -deep, deep, k * 0.4, at=at, rot=rot, tint=tint)
    box(p, glow, (w, h, deep * 1.2), at, rot, cut=0.01)


def gap(p, pts, r=0.034):
    """A joint that does not quite close, with light behind it: all that shows of the weak point of a boss."""
    p.tube("glow_signal", pts, [0.006, r, r, 0.006], n=5, steps=14, amp=0.0)


def split(x0, y0, x1, y1, least, rnd, keep=0.0):
    """Cuts a rectangle into rectangles, none narrower than `least`."""
    w, h = x1 - x0, y1 - y0
    if max(w, h) < least * 2 or (max(w, h) < least * 4 and rnd.random() < keep):
        return [(x0, y0, x1, y1)]
    k = rnd.uniform(max(0.3, least / max(w, h)), min(0.7, 1 - least / max(w, h)))
    if w > h:
        return split(x0, y0, x0 + w * k, y1, least, rnd, keep) + split(x0 + w * k, y0, x1, y1, least, rnd, keep)
    return split(x0, y0, x1, y0 + h * k, least, rnd, keep) + split(x0, y0 + h * k, x1, y1, least, rnd, keep)


def deck(p, area, least, rnd, height, pick, floor, gap=0.05, cut=0.07, keep=0.25, foot=0.35):
    """Blocks of different heights packed side by side. `height` may leave one out by answering None, `pick` gives material and tint."""
    for x0, y0, x1, y1 in split(*area, least, rnd, keep):
        x, y = (x0 + x1) / 2, (y0 + y1) / 2
        z = height(x, y)
        if z is not None:
            mat, tint = pick(x, y, z)
            prism(p, mat, rect(x0 + gap / 2, y0 + gap / 2, x1 - gap / 2, y1 - gap / 2), floor, z, cut, tint=tint, foot=foot)
            yield x0, y0, x1, y1, z


def bolts(p, r, n, z, size=0.05, at=(0, 0, 0), phase=0.5, mat="alloy", tint=MID):
    for i in range(n):
        p.blob(mat, size, Vector(at) + polar(r, TAU * (i + phase) / n, z), (1, 1, 0.7), amp=0.0, sub=1, tint=tint)


def claw(p, root, knee, foot, r, tint=MID, toe=0.02):
    """A jointed leg that ends in a point."""
    root, knee, foot = Vector(root), Vector(knee), Vector(foot)
    rod(p, "alloy", root, knee, r, n=8, tint=tint)
    p.blob("plate", r * 1.7, knee, amp=0.0, sub=2, tint=MID)
    p.tube("alloy", [knee, (knee + foot) / 2 + (knee - root).normalized() * r, foot], [r * 1.1, r * 0.8, toe], n=8, amp=0.0, steps=6, tint=tint)


# --- player -------------------------------------------------------------------

def splinter():
    """The ship of this world: a winged seed that was counted in, and broke out before it was finished. One half is plated."""
    b = Part()
    b.blob("petal", 0.46, (0, 0.02, 0.05), (0.86, 2.35, 0.78), amp=0.06, freq=1.4, ribs=7, rib=0.07, tint=LIME, tip=CREAM)
    b.blob("chitin", 0.34, (0, -0.52, 0.10), (1.15, 1.5, 0.9), amp=0.08, seed=2)
    for i, (y, w, l) in enumerate(((0.66, 0.22, 0.44), (0.24, 0.34, 0.46), (-0.20, 0.38, 0.48), (-0.62, 0.36, 0.44))):
        for k, tilt in enumerate((0.45, 1.05)):
            q = V(0.02 + w * (0.62 + 0.42 * k) * math.sin(tilt) + 0.05, y, 0.10 + w * 0.92 * math.cos(tilt * 0.92))
            box(b, "alloy" if (i + k) % 3 else "plate", (0.26 - 0.02 * k, l, 0.07), q, (0, tilt, 0), 0.03, tint=(1.0, 0.96, 0.88) if (i + k) % 3 else WHITE)
    b.blob("glow_teal", 0.17, (0, 0.40, 0.36), (0.85, 1.9, 0.5), amp=0.04, sub=3)
    turn(b, "alloy", [(0.27, -0.06), (0.25, 0.05), (0.165, 0.05)], (0, 0.40, 0.31), n=28, tint=BRASS)
    b.tube("bark", [(-0.10, 0.80, 0.04), (-0.24, 1.15, 0.05), (-0.17, 1.52, 0.06)], [0.085, 0.055, 0.035], tint=(1.5, 1.3, 1.0))
    b.tube("alloy", [(0.12, 0.80, 0.05), (0.22, 1.10, 0.06), (0.17, 1.50, 0.06)], [0.08, 0.06, 0.05], n=8, amp=0.0, tint=BRASS)
    b.tube("flesh", [(-0.32, -0.45, 0.0), (-0.42, -0.80, -0.02), (-0.41, -1.06, -0.02)], [0.17, 0.20, 0.17], tint=(1.0, 0.8, 0.7))
    turn(b, "alloy", [(0.14, 0.55), (0.21, 0.40), (0.21, 0.12), (0.17, 0.06), (0.22, -0.06), (0.15, -0.06), (0.12, 0.05)], (0.41, -1.02, -0.02), (-PI / 2, 0, 0), n=18, tint=MID)
    hose(b, [(0.30, -0.30, 0.22), (0.52, -0.55, 0.20), (0.44, -0.86, 0.16)], 0.045, clamps=(0.5,))
    b.tube("petal", [(-0.2, -0.75, 0.02), (-0.55, -1.15, 0.0), (-0.62, -1.55, 0.04)], [0.05, 0.035, 0.01], tint=LEAF, tip=LIME, n=8)
    for s in (-1, 1):
        b.blob("glow_amber", 0.075, (s * 0.17, 1.56, 0.06), amp=0.0, sub=2)
        b.blob("glow_amber", 0.135, (s * 0.41, -1.08, -0.02), (1, 0.6, 1), amp=0.05, sub=2)
    w = Part("flap_-0.55_wing", (-0.26, -0.02, 0.03))               # the wing it was born with
    w.petal("petal", 1.45, 0.46, (0, 0, 0), (0.0, 0, 1.95), curl=0.04, cup=0.10, ruffle=0.03, belly=0.66, tint=GOLD, tip=(0.95, 0.96, 0.62), vein=0.05)
    w.petal("petal", 0.95, 0.26, (0, 0.12, 0.05), (0.0, 0, 1.45), curl=0.10, cup=0.12, ruffle=0.03, tint=LEAF, tip=LIME, vein=0.04)
    w.tube("bark", [(0, 0, 0.04), (-0.55, -0.10, 0.09), (-1.12, -0.38, 0.07)], [0.085, 0.055, 0.02], n=9, tint=(1.6, 1.3, 0.9))
    m = Part("flap_0.55_wing", (0.26, -0.02, 0.03))                 # and the one it was given
    for i, (a, l, k) in enumerate(((-0.16, 1.20, 0.15), (-0.40, 1.42, 0.17), (-0.66, 1.30, 0.16), (-0.94, 1.00, 0.14))):
        blade = [(0.10, -k * 0.5), (l * 0.72, -k), (l, -k * 0.25), (l * 0.82, k * 0.55), (0.10, k * 0.5)]
        prism(m, "alloy" if i % 2 else "plate", blade, -0.03, 0.035, 0.022, at=(0, 0.06 - 0.03 * i, 0.05 - 0.022 * i), rot=(0, 0, a), tint=(1.0, 0.93, 0.80), foot=0.8)
        q = polar(l * 0.80, a, 0.09 - 0.022 * i) + V(0, 0.06 - 0.03 * i)
        m.blob("glow_amber", 0.035, q, amp=0, sub=1)
    turn(m, "alloy", [(0.17, -0.05), (0.17, 0.10), (0.12, 0.14), (0.01, 0.14)], (0.06, 0, 0.02), n=16, tint=BRASS)
    hose(m, [(0.05, 0.02, 0.14), (0.35, -0.04, 0.17), (0.66, -0.26, 0.10)], 0.03, n=7)
    export("splinter", b, w, m)


# --- the other ships ------------------------------------------------------------
# The Unison got to all of them. The left side is as it grew, the right side was replaced.

def plates(b, rows, base=0.10, tilt=(0.45, 1.05)):
    """Hull plates along the right side: (y, half the width there, height there, length)."""
    for i, (y, w, h, l) in enumerate(rows):
        for k, t in enumerate(tilt):
            q = V(w * math.sin(t) * (0.92 + 0.10 * k), y, base + h * math.cos(t * 0.92))
            tone = (i + k) % 3
            box(b, "alloy" if tone else "plate", (w * (0.62 - 0.06 * k), l, 0.07), q, (0, t, 0), 0.03, tint=(1.0, 0.96, 0.88) if tone else WHITE)


def visor(b, z=0.36, y=0.40):
    b.blob("glow_teal", 0.17, (0, y, z), (0.85, 1.9, 0.5), amp=0.04, sub=3)
    turn(b, "alloy", [(0.27, -0.06), (0.25, 0.05), (0.165, 0.05)], (0, y, z - 0.05), n=28, tint=BRASS)


def antenna(b, root=0.80):
    b.tube("alloy", [(0.12, root, 0.05), (0.22, root * 0.5 + 0.70, 0.06), (0.17, 1.50, 0.06)], [0.08, 0.06, 0.05], n=8, amp=0.0, tint=BRASS)


def nozzle(b, at, k=1.0):
    turn(b, "alloy", [(0.14 * k, 0.55 * k), (0.21 * k, 0.40 * k), (0.21 * k, 0.12 * k), (0.17 * k, 0.06 * k), (0.22 * k, -0.06 * k), (0.15 * k, -0.06 * k), (0.12 * k, 0.05 * k)], at, (-PI / 2, 0, 0), n=18, tint=MID)


def halves():
    b = Part()                                                      # Dandelion: the ribs of an umbrella, without its cloth
    M.achene(b, sides=(-1,))
    plates(b, ((0.92, 0.20, 0.16, 0.36), (0.54, 0.27, 0.21, 0.36), (0.14, 0.31, 0.24, 0.40), (-0.28, 0.27, 0.21, 0.40)), 0.05)
    M.feelers(b, sides=(-1,), root=0.95)
    antenna(b, 0.95)
    visor(b, 0.31)
    M.lamps(b, (0.15, -1.02, 0.0), 0.105)
    rod(b, "alloy", (0.12, -0.30, 0.04), (0.60, -0.28, 0.08), 0.06, tint=MID)
    rod(b, "alloy", (0.60, -0.28, 0.08), (1.06, -0.47, 0.06), 0.045, tint=BRASS)
    turn(b, "alloy", [(0.09, -0.08), (0.09, 0.06), (0.01, 0.08)], (0.60, -0.28, 0.06), n=14, tint=MID)
    nozzle(b, (0.15, -0.98, 0.0), 0.62)
    m = Part("flap_0.8_wing", (0.07, -0.34, 0.0))
    n, last = 9, None
    for i in range(n):
        u = i / (n - 1)
        a = -PI / 2 + 0.12 + 1.90 * u
        l = 1.50 - 0.16 * abs(u - 0.45)
        end, mid = polar(l, a, 0.16), polar(l * 0.60, a, 0.13)
        rod(m, "alloy", (0, 0, 0), end, 0.030, n=6, tint=(1.0, 0.94, 0.84), r1=0.016)
        turn(m, "alloy", [(0.045, -0.04), (0.045, 0.05), (0.01, 0.06)], mid, n=10, tint=BRASS)
        m.blob("glow_amber", 0.040, end, amp=0, sub=1)
        if last:                                                    # two hoops hold them apart
            rod(m, "alloy", last[0], mid, 0.016, n=5, tint=MID)
            rod(m, "alloy", last[1], polar(l * 0.90, a, 0.155), 0.011, n=5, tint=DARK)
        last = (mid, polar(l * 0.90, a, 0.155))
    for i in range(0, n - 1, 2):                                    # and between some of them there is still a pane
        a0, a1 = (-PI / 2 + 0.12 + 1.90 * (i + k) / (n - 1) for k in (0, 1))
        prism(m, "plate", [tuple(polar(r, a).xy) for r, a in ((0.34, a0 + 0.02), (0.86, a0 + 0.02), (0.86, a1 - 0.02), (0.34, a1 - 0.02))], 0.095, 0.120, 0.008, foot=0.9)
    turn(m, "alloy", [(0.15, -0.06), (0.15, 0.10), (0.10, 0.14), (0.01, 0.14)], (0.02, 0, 0.0), n=16, tint=BRASS)
    export("half_dandelion", b, M.pappus(-1), m)

    b = Part()                                                      # Burr: half of its hooks were filed to an edge
    M.bur(b)
    plates(b, ((0.42, 0.52, 0.30, 0.30), (0.08, 0.62, 0.36, 0.34), (-0.28, 0.58, 0.33, 0.34)), 0.08)
    M.feelers(b, sides=(-1,))
    antenna(b)
    visor(b, 0.45)
    M.lamps(b, (0.46, -0.74, 0.02), 0.12)
    nozzle(b, (0.46, -0.68, 0.02), 0.72)
    h = Part("spin_0.14_hooks", (0, 0.0, -0.02))
    for ring, (n, r, l, z, rise) in enumerate(((22, 0.42, 0.74, -0.10, -0.02), (17, 0.40, 0.60, 0.06, 0.10))):
        for i in range(n):
            a = TAU * (i + 0.5 * ring) / n
            k = l * (1 + 0.09 * math.sin(i * 2.7))
            if math.cos(a) < 0.02:
                M.hooked(h, "petal", polar(r, a, z), a, k, 0.062, rise=rise, tint=(0.42, 0.56, 0.20), tip=(0.95, 0.42, 0.40))
            else:                                                   # each one is a sickle
                blade = [(0.0, -0.055), (k * 0.80, -0.075), (k + 0.10, 0.02), (k + 0.12, 0.24), (k + 0.02, 0.10), (k * 0.72, 0.03), (0.0, 0.055)]
                prism(h, "alloy" if i % 3 else "plate", blade, -0.03, 0.03, 0.018, at=tuple(polar(r, a, z + rise * 0.6)), rot=(0, 0, a), tint=(1.0, 0.94, 0.82), foot=0.8)
    export("half_burr", b, h)

    b = Part()                                                      # Coconut: a husk that was riveted shut
    M.coir(b, sides=(-1,))
    plates(b, ((0.62, 0.62, 0.42, 0.42), (0.16, 0.84, 0.50, 0.46), (-0.32, 0.86, 0.50, 0.46), (-0.78, 0.66, 0.40, 0.40)), 0.06, tilt=(0.30, 0.80, 1.28))
    for i, y in enumerate((0.40, -0.08, -0.55)):
        for k in range(3):
            b.blob("alloy", 0.035, (0.20 + 0.28 * k, y, 0.60 - 0.12 * k * k), amp=0, sub=1, tint=BRASS)
    M.beard(b, sides=(-1,))
    M.feelers(b, sides=(-1,), root=1.02, tint=(0.8, 1.4, 0.5))
    antenna(b, 1.02)
    visor(b, 0.62)
    M.lamps(b, (0.41, -1.42, -0.02), 0.15)
    nozzle(b, (0.41, -1.34, -0.02), 1.05)
    hose(b, [(0.36, -0.70, 0.46), (0.66, -0.95, 0.34), (0.46, -1.20, 0.16)], 0.05, clamps=(0.5,))
    m = Part("flap_0.4_wing", (0.62, 0.05, -0.04))                  # a leaf made of slats
    stem = lambda u: V(1.20 * u, 0.16 * math.sin(u * 2.2) - 0.42 * u * u, 0.16 * math.sin(u * PI))
    for i in range(4):
        rod(m, "alloy", stem(i / 4), stem((i + 1) / 4), 0.055 - 0.009 * i, n=8, tint=BRASS)
    for i in range(7):
        u = 0.14 + 0.80 * i / 6
        l = 0.62 * math.sin(PI * (0.22 + 0.68 * u)) + 0.10
        for t, lean, k in ((1, 0.62, 0.72), (-1, 2.30, 1.0)):
            slat = [(-0.055, 0.0), (0.055, 0.0), (0.075, l * k * 0.86), (0.0, l * k), (-0.075, l * k * 0.80)]
            prism(m, "alloy" if i % 2 else "plate", slat, -0.018, 0.018, 0.012, at=tuple(stem(u)), rot=(0.10, 0, -lean), tint=(1.0, 0.93, 0.80), foot=0.85)
        m.blob("glow_amber", 0.028, stem(u) + V(0, 0, 0.05), amp=0, sub=1)
    export("half_coconut", b, M.frond(-1), m)

    p = Part()                                                      # what the burr throws out here: a line with a claw
    rod(p, "alloy", (0, 0, 0), (0, 0.94, 0), 0.040, n=8, tint=MID)
    for i in range(6):
        turn(p, "alloy", [(0.060, -0.012), (0.060, 0.012), (0.030, 0.014)], (0, 0.12 + 0.14 * i, 0), (-PI / 2, 0, 0), n=10, tint=BRASS)
    for s in (-1, 1):
        o = [(0.0, 0.86), (s * 0.12, 0.98), (s * 0.24, 0.94), (s * 0.27, 0.80), (s * 0.19, 0.88), (s * 0.11, 0.89), (s * 0.03, 0.80)]
        prism(p, "alloy", o if s < 0 else o[::-1], -0.02, 0.03, 0.012, tint=(1.0, 0.94, 0.82), foot=0.85)
    p.blob("glow_amber", 0.05, (0, 0.92, 0.03), amp=0, sub=2)
    export("half_hook", p)


FLOORS = 6

def mast():
    """After a flight in this world: the frame on which the Unison counts what it has caught, seen from the side. `cog_<n>` and `lamp_<n>`
    are its floors, one for each region, and `clamp` is the hoist that takes the ship up."""
    b = Part()
    rnd = random.Random(9)
    floor = lambda i: 0.95 + 0.80 * i
    top = floor(FLOORS - 1) + 0.55
    b.blob("hide", 1.0, (0, -0.42, -0.15), (1.95, 0.80, 1.05), amp=0.22, freq=1.6, seed=2, sub=5)
    for i in range(26):                                             # a foot of blocks, with skin between them
        x = (i % 13 / 12 - 0.5) * 3.9
        z = 0.55 if i < 13 else 0.05
        h = (0.95 + 0.5 * rnd.random()) * math.sqrt(max(0.06, 1 - (x / 2.25) ** 2))
        box(b, "alloy" if rnd.random() < 0.35 else "plate", (0.27, h, 0.55), (x, -0.42 + 0.18 * rnd.random(), z + 0.10 * rnd.random()), (0, 0, 0), 0.04, tint=DARK if i % 4 == 0 else MID)
    for i in range(15):
        x = (i / 14 - 0.5) * 3.3
        l = 0.8 + 1.0 * rnd.random()
        b.tube("cable", [(x, -0.75, 0.1), (x + 0.05, -0.95 - 0.4 * l, 0.15), (x + rnd.uniform(-0.3, 0.3), -0.95 - l, 0.12)], [0.055, 0.05, 0.035], n=8, amp=0.0, steps=14)
    for s in (-1, 1):
        rod(b, "alloy", (s * 0.30, -0.1, 0.0), (s * 0.22, top, 0.0), 0.062, n=10, tint=MID)
        rod(b, "alloy", (s * 0.22, 0.0, -0.40), (s * 0.18, top, -0.34), 0.045, n=8, tint=DARK)
    y = 0.25
    while y < top - 0.3:                                            # lattice
        for s in (-1, 1):
            rod(b, "alloy", (s * 0.27, y, 0.0), (-s * 0.27, y + 0.40, 0.0), 0.024, n=6, tint=DARK)
        y += 0.40
    hose(b, [(0.75, -0.2, 0.25), (0.48, 0.9, 0.20), (-0.40, 1.9, 0.22), (0.42, 3.1, 0.20), (-0.36, 4.3, 0.18), (0.10, top, 0.1)], 0.055, clamps=(0.2, 0.4, 0.6, 0.8), steps=80)
    turn(b, "alloy", [(0.34, -0.10), (0.38, 0.0), (0.34, 0.12), (0.12, 0.20), (0.02, 0.20)], (0, top, 0.0), (-PI / 2, 0, 0), n=24, tint=BRASS)
    rod(b, "alloy", (0, top + 0.1, 0), (0, top + 0.62, 0), 0.03, n=8, tint=MID, r1=0.012)
    parts = [b]
    for i in range(FLOORS):
        d, y = (-1) ** i, floor(i)
        box(b, "plate", (0.86, 0.10, 0.36), (d * 0.10, y, 0.02), cut=0.03, tint=MID)
        rod(b, "alloy", (d * 0.52, y, -0.16), (d * 0.52, y, 0.12), 0.06, n=10, tint=DARK)
        g = Part(f"cog_{i}", (d * 0.52, y, 0.16))
        gear(g, "alloy" if i % 2 else "plate", 14, 0.33, 0.42, 0.20, -0.05, 0.05, 0.02, tint=BRASS if i % 2 else (1.0, 0.94, 0.86))
        for k in range(5):
            a = TAU * k / 5
            rod(g, "alloy", polar(0.05, a), polar(0.24, a), 0.026, n=6, tint=MID)
        parts.append(g)
        l = Part(f"lamp_{i}", (d * 0.52, y, 0.24))
        l.blob("glow_signal", 0.115, (0, 0, 0), (1, 1, 0.7), amp=0.0, sub=3)
        parts.append(l)
    c = Part("clamp", (0, floor(0), 0.0))
    box(c, "plate", (0.74, 0.34, 0.20), (0, 0, 0.18), cut=0.05, tint=MID)
    gear(c, "alloy", 16, 0.20, 0.26, 0.10, 0.28, 0.36, 0.02, tint=BRASS)
    for s in (-1, 1):
        for h, k in ((0.10, 1.0), (-0.10, 0.92)):
            claw(c, (s * 0.30, h, 0.22), (s * 0.86 * k, h * 2.6, 0.62), (s * 0.30, h * 3.6, 1.28), 0.060)
    parts.append(c)
    export("mast", *parts)


# --- enemies ------------------------------------------------------------------

def drones():
    p = Part("spin_0.35_mite")                                      # Mite: a lens on six legs
    p.blob("hide", 0.44, (0, 0, -0.04), (1, 1, 0.62), amp=0.10, freq=2.5, sub=3, tint=SICK)
    prism(p, "plate", ngon(6, 0.42), 0.04, 0.24, 0.06)
    prism(p, "alloy", ngon(6, 0.30, 0.5), 0.20, 0.33, 0.04, tint=MID)
    for i in range(6):
        a = TAU * (i + 0.5) / 6
        claw(p, polar(0.34, a, 0.06), polar(0.62, a + 0.10, 0.22), polar(0.88, a + 0.42, -0.10), 0.055)
        p.blob("glow_signal", 0.035, polar(0.36, a + 0.52, 0.22), amp=0, sub=1)
    c = Part()
    port(c, 0.155, (0, 0, 0.38))
    export("mite", p, c)

    b = Part()                                                      # Wire moth: its wings were taken, and these were given
    b.blob("hide", 0.21, (0, 0.24, 0), (0.95, 2.3, 0.95), amp=0.10, freq=3, tint=BRUISE, tip=PALE)
    for i in range(5):
        turn(b, "alloy", [(0.19 - i * 0.018, -0.045), (0.245 - i * 0.022, -0.03), (0.245 - i * 0.022, 0.03), (0.19 - i * 0.018, 0.045)], (0, 0.10 + i * 0.14, 0), (PI / 2, 0, 0), n=16, tint=MID)
    prism(b, "plate", ngon(8, 0.27, 0.5, 1.15), -0.12, 0.27, 0.10, at=(0, -0.24, 0))
    prism(b, "plate", [(-0.10, -0.24), (0.10, -0.24), (0.17, 0.02), (0.10, 0.16), (-0.10, 0.16), (-0.17, 0.02)], -0.08, 0.17, 0.05, at=(0, -0.52, 0), tint=MID)
    for s in (-1, 1):
        b.blob("glow_signal", 0.062, (s * 0.10, -0.60, 0.13), amp=0, sub=2)
        rod(b, "alloy", (s * 0.06, -0.72, 0.06), (s * 0.24, -1.02, 0.10), 0.022, 6, tint=MID, r1=0.008)
    wings = []
    for s in (-1, 1):
        w = Part(f"flap_{'-' if s < 0 else ''}2.6_wing", (s * 0.14, -0.10, 0.07))
        side = lambda o: [(s * x, y) for x, y in (o if s > 0 else reversed(o))]
        for o, mat, z in (([(0.05, 0.05), (0.62, -0.06), (1.30, -0.44), (1.18, -0.70), (0.50, -0.40), (0.05, -0.14)], "lumen", 0.0),
                          ([(0.05, 0.10), (0.05, 0.0), (0.72, 0.02), (1.02, 0.38), (0.88, 0.70), (0.40, 0.46)], "lumen", -0.03)):
            prism(w, mat, side(o), z - 0.02, z + 0.03, 0.018, tint=MID)
        for a, z in ((V(1.34, -0.46), 0.03), (V(1.04, 0.42), 0.0)):
            w.tube("alloy", [(0, 0, z), (s * a.x * 0.5, a.y * 0.30, z + 0.03), (s * a.x, a.y, z)], [0.055, 0.04, 0.012], n=7, amp=0.0, tint=MID)
        w.blob("glow_signal", 0.075, (s * 0.80, -0.36, 0.05), (1, 1, 0.5), amp=0, sub=2)
        wings.append(w)
    export("wiremoth", b, *wings)

    p = Part()                                                      # Suture: hangs from its cable, needles down
    hose(p, [(0, 2.3, 0), (0.07, 1.75, 0.05), (-0.06, 1.2, 0), (0, 0.6, 0)], 0.085, clamps=(0.25, 0.6, 0.95))
    p.blob("hide", 0.62, (0, 0, 0), (0.92, 1.12, 0.85), amp=0.09, freq=2, tint=RAW, tip=PALE)
    turn(p, "plate", [(0.24, 0.86), (0.42, 0.72), (0.56, 0.42), (0.52, 0.36)], (0, 0, 0), (-PI / 2, 0, 0), n=20)
    for i in range(5):                                              # a cage that holds it shut
        a = PI * (i + 0.5) / 5
        d = lambda r, y: V(r * math.cos(a), y, r * math.sin(a))
        p.tube("alloy", [d(0.50, 0.42), d(0.66, 0.0), d(0.50, -0.50), d(0.24, -0.78)], [0.05, 0.06, 0.05, 0.04], n=7, amp=0.0, tint=MID)
        p.tube("alloy", [d(0.24, -0.76), d(0.34, -1.02), d(0.10, -1.36)], [0.045, 0.035, 0.005], n=7, amp=0.0)
    port(p, 0.20, (0, 0.02, 0.60), iris=6)
    export("suture", p)

    p = Part()                                                      # Lancet: a needle with somebody in it
    p.tube("alloy", [(0, -0.48, 0.02), (0, -0.80, 0.01), (0, -1.16, 0)], [0.13, 0.05, 0.006], n=12, amp=0.0)
    turn(p, "alloy", [(0.12, -0.50), (0.22, -0.44), (0.22, -0.34), (0.18, -0.32)], (0, 0, 0.02), (PI / 2, 0, PI), n=16, tint=MID)
    p.tube("glow_signal", [(0, -0.34, 0.02), (0, -0.05, 0.02), (0, 0.22, 0.02)], [0.135, 0.15, 0.135], n=12, amp=0.0)
    for i in range(3):
        a = PI * (i + 0.5) / 3
        box(p, "plate", (0.10, 0.66, 0.05), (0.19 * math.cos(a), -0.06, 0.02 + 0.19 * math.sin(a)), (0, PI / 2 - a, 0), 0.02)
    turn(p, "plate", [(0.12, 0.62), (0.20, 0.56), (0.25, 0.24), (0.20, 0.18)], (0, 0, 0.02), (-PI / 2, 0, 0), n=16)
    for i in range(4):
        a = TAU * (i + 0.5) / 4
        d = V(math.cos(a), 0, math.sin(a) * 0.8)
        for k in range(2):
            prism(p, "plate" if k else "alloy", [(0.12, 0.0), (0.36 - 0.06 * k, 0.32), (0.44 - 0.08 * k, 0.72 - 0.10 * k), (0.30, 0.60), (0.12, 0.42)], -0.018, 0.018, 0.012, at=(0, 0.22 + 0.10 * k, 0.02 + 0.03 * k), rot=(0, -math.atan2(d.z, d.x), 0), tint=MID)
    hose(p, [(0, 0.60, 0.05), (0.10, 0.85, 0.08), (-0.06, 1.12, 0.02)], 0.045, n=7)
    export("lancet", p)

    p = Part()                                                      # Node: a hub on legs, hops to where it is needed
    for i in range(4):
        a = TAU * (i + 0.5) / 4
        claw(p, polar(0.40, a, -0.10), polar(0.95, a, 0.05), polar(1.02, a + 0.1, -0.55), 0.075)
    prism(p, "plate", ngon(8, 0.84, 0.5), -0.16, 0.16, 0.07)
    hoop(p, "lumen", ngon(24, 0.70), ngon(24, 0.46), 0.10, 0.24, 0.03)
    for i in range(8):
        a = TAU * i / 8
        box(p, "alloy", (0.16, 0.12, 0.16), polar(0.78, a, 0.14), (0, 0, a), 0.03, tint=MID)
        p.blob("glow_signal", 0.032, polar(0.58, a + 0.39, 0.25), amp=0, sub=1)
    p.blob("hide", 0.44, (0, 0, 0.20), (1, 1, 0.60), amp=0.10, freq=3, sub=3, tint=SICK)
    port(p, 0.17, (0, 0, 0.46), iris=6)
    export("node", p)

    p = Part()                                                      # Hauler: carries what was harvested
    hull = [(-0.52, -1.10), (0.52, -1.10), (0.86, -0.66), (0.86, 0.62), (0.58, 0.98), (-0.58, 0.98), (-0.86, 0.62), (-0.86, -0.66)]
    prism(p, "plate", hull, -0.50, 0.34, 0.12)
    prism(p, "alloy", [(x * 0.70, y * 0.74) for x, y in hull], 0.28, 0.56, 0.08, tint=MID)
    for s in (-1, 1):
        for i in range(4):
            box(p, "plate", (0.26, 0.24, 0.50), (s * 0.88, -0.54 + i * 0.36, 0.0), cut=0.05, tint=MID)
        hose(p, [(s * 0.44, 0.92, 0.30), (s * 0.98, 0.66, 0.42), (s * 0.74, 0.10, 0.58), (s * 0.46, -0.20, 0.60)], 0.07, clamps=(0.3, 0.8))
        prism(p, "plate", [(0, 0), (0.26, 0.10), (0.20, 0.46), (0, 0.40)] if s > 0 else [(0, 0), (0, 0.40), (-0.20, 0.46), (-0.26, 0.10)], -0.2, 0.2, 0.05, at=(s * 0.30, 0.90, 0))
    for i in range(3):
        slot(p, 0.62 - 0.08 * i, 0.10, (0, -0.52 + i * 0.36, 0.60), deep=0.06)
    p.blob("hide", 0.36, (0.10, 0.62, 0.46), (1.15, 0.72, 0.6), amp=0.16, freq=2.4, sub=3, tint=RAW)
    export("hauler", p)

    p = Part("pulse_0.8_emitter")                                   # Emitter: an iris that opens and discharges
    turn(p, "plate", [(1.02, -0.05), (1.02, 0.10), (0.92, 0.18), (0.52, 0.18), (0.40, 0.08), (0.02, 0.08)], n=32, tint=MID)
    for i in range(9):
        a = TAU * i / 9
        prism(p, "alloy" if i % 3 else "plate", [(0.24, -0.10), (0.62, -0.19), (0.98, -0.05), (0.90, 0.10), (0.30, 0.08)], -0.02, 0.05, 0.025, at=(0, 0, 0.20), rot=(0, -0.42, a), tint=MID)
        rod(p, "alloy", polar(0.30, a + 0.35, 0.10), polar(0.52, a + 0.35, 0.62), 0.028, 6, tint=COPPER)
        p.blob("glow_signal", 0.055, polar(0.53, a + 0.35, 0.65), amp=0, sub=2)
    port(p, 0.16, (0, 0, 0.36), iris=6)
    export("emitter", p)

    p = Part("spin_0.2_satellite")                                  # Satellite: circles a warden
    p.blob("plate", 0.46, amp=0.0, sub=3, tint=MID)
    p.blob("hide", 0.34, (0.12, 0.20, 0.18), (1.1, 0.9, 0.8), amp=0.14, freq=3, sub=3, tint=SICK)
    hoop(p, "alloy", ngon(28, 0.72), ngon(28, 0.54), -0.08, 0.08, 0.03, tint=MID)
    for i in range(4):
        a = TAU * (i + 0.5) / 4
        box(p, "alloy", (0.34, 0.10, 0.10), polar(0.52, a), (0, 0, a), 0.02, tint=MID)
        prism(p, "plate", [(0.70, -0.13), (0.98, -0.20), (1.06, 0.0), (0.98, 0.20), (0.70, 0.13)], -0.03, 0.05, 0.02, rot=(0, -0.2, a))
    port(p, 0.18, (0, 0, 0.46), iris=6)
    export("satellite", p)


def guns():
    """What was bolted to the walls to keep things out. One per region, each aiming along -Y."""
    def base(r=0.98, tint=MID, n=8):
        p = Part()
        prism(p, "plate", ngon(n, r, 0.5), -0.05, 0.26, 0.08, at=(0, 0.25, 0), tint=tint)
        bolts(p, r * 0.84, n, 0.27, 0.06, (0, 0.25, 0))
        return p

    p = base()                                                      # skin: a rivet gun in a blister
    p.blob("hide", 0.66, (0, 0.30, 0.42), (1.05, 1.0, 0.72), amp=0.12, freq=2, tint=SICK, tip=PALE)
    box(p, "plate", (0.62, 1.05, 0.50), (0, -0.40, 0.72), (0.10, 0, 0), 0.10)
    for s in (-1, 1):
        box(p, "alloy", (0.13, 1.15, 0.22), (s * 0.40, -0.35, 0.74), (0.10, 0, 0), 0.03, tint=MID)
        hose(p, [(s * 0.62, 0.70, 0.25), (s * 0.70, 0.10, 0.70), (s * 0.42, -0.30, 0.96)], 0.07, clamps=(0.5,))
    muzzle(p, (0, -1.20, 0.86), 0.34)
    slot(p, 0.10, 0.44, (0, -0.40, 0.99), deep=0.05)
    export("gun_skin", p)

    p = base(tint=RUSTY)                                            # mains: a burst valve with two nozzles
    turn(p, "alloy", [(0.62, 0.0), (0.62, 0.44), (0.48, 0.60), (0.20, 0.62), (0.02, 0.62)], (0, 0.30, 0.22), n=24, tint=COPPER)
    hoop(p, "alloy", ngon(20, 0.46), ngon(20, 0.34), 0.0, 0.10, 0.03, at=(0, 0.30, 0.98), tint=(1.0, 0.35, 0.28))
    for i in range(3):
        rod(p, "alloy", V(0, 0.30, 1.0), V(0, 0.30, 1.02) + polar(0.40, TAU * i / 3 + 0.5), 0.045, 6, tint=(1.0, 0.35, 0.28))
    for s in (-1, 1):
        p.tube("alloy", [(s * 0.30, 0.20, 0.50), (s * 0.44, -0.40, 0.72), (s * 0.40, -1.05, 0.80)], [0.26, 0.24, 0.22], n=14, amp=0.0, tint=COPPER)
        muzzle(p, (s * 0.40, -1.22, 0.84), 0.26, tint=COPPER)
        hose(p, [(s * 0.55, 0.95, 0.10), (s * 0.95, 0.40, 0.50), (s * 0.62, -0.20, 0.78)], 0.09, clamps=(0.5,))
    export("gun_mains", p)

    p = base(tint=(0.80, 0.92, 0.95))                               # cradles: it lets out what is not finished
    p.tube("glow_signal", [(0, 0.55, 0.55), (0, 0.10, 0.66), (0, -0.55, 0.76)], [0.30, 0.38, 0.32], n=16, amp=0.0)
    for i in range(5):
        y = 0.62 - 0.30 * i
        turn(p, "alloy", [(0.36, -0.05), (0.50, -0.05), (0.50, 0.05), (0.36, 0.05)], (0, y, 0.55 + 0.06 * i), (PI / 2 - 0.15, 0, 0), n=20, tint=MID)
    for s in (-1, 1):
        p.tube("hide", [(s * 0.80, 0.80, 0.15), (s * 0.70, 0.10, 0.62), (s * 0.44, -0.55, 0.80)], [0.20, 0.24, 0.12], n=12, amp=0.14, tint=RAW, tip=PALE)
        prism(p, "alloy", [(0, 0), (0.16, -0.10), (0.20, -0.62), (0.04, -0.86), (0.02, -0.40)] if s > 0 else [(0, 0), (-0.02, -0.40), (-0.04, -0.86), (-0.20, -0.62), (-0.16, -0.10)], -0.08, 0.08, 0.03, at=(s * 0.36, -0.88, 0.86))
    muzzle(p, (0, -0.95, 0.84), 0.36)
    export("gun_cradle", p)

    p = base(tint=RUSTY, n=6)                                       # works: a ladle that pours outwards
    box(p, "plate", (1.10, 1.00, 0.72), (0, 0.25, 0.52), cut=0.14, tint=RUSTY)
    p.blob("lava", 0.44, (0, 0.28, 0.80), (1, 1, 0.35), amp=0.10, sub=3)
    hoop(p, "alloy", ngon(16, 0.58), ngon(16, 0.42), -0.05, 0.12, 0.04, at=(0, 0.28, 0.88), tint=DARK)
    for s in (-1, 1):
        p.tube("bone", [(s * 0.62, 0.72, 0.40), (s * 1.02, 0.15, 0.80), (s * 0.80, -0.75, 0.86), (s * 0.46, -1.18, 0.80)], [0.20, 0.17, 0.12, 0.03], n=10, amp=0.14, tint=(0.75, 0.66, 0.55))
        box(p, "alloy", (0.18, 0.82, 0.34), (s * 0.34, -0.58, 0.70), (0.12, 0, 0), 0.05, tint=DARK)
    box(p, "plate", (0.52, 0.90, 0.30), (0, -0.55, 0.62), (0.12, 0, 0), 0.06, tint=RUSTY)
    muzzle(p, (0, -1.15, 0.80), 0.38, tint=DARK, glow="glow_amber")
    export("gun_works", p)

    p = base(tint=(0.80, 0.78, 1.0))                                # mind: a knot of nerves with a voice
    p.mass("hide", [(-0.30, 0.30, 0.50, 0.42), (0.30, 0.34, 0.50, 0.42), (0, 0.0, 0.62, 0.40), (0, 0.62, 0.45, 0.36)], voxel=0.06, amp=0.10, freq=4, tint=BRUISE, tip=(0.90, 0.84, 1.0))
    for i in range(3):                                              # the horn
        turn(p, "alloy", [(0.20 + 0.10 * i, -0.02), (0.30 + 0.10 * i, 0.10), (0.34 + 0.10 * i, 0.10), (0.24 + 0.10 * i, -0.06)], (0, -0.62 - 0.26 * i, 0.76 + 0.05 * i), (PI / 2 - 0.35, 0, 0), n=24, tint=MID)
    for i in range(7):
        a = PI * i / 6
        hose(p, [(0.92 * math.cos(a), 0.30 + 0.70 * math.sin(a), 0.15), (0.70 * math.cos(a), 0.28 + 0.45 * math.sin(a), 0.75), (0.24 * math.cos(a), 0.16 + 0.14 * math.sin(a), 0.98)], 0.045, n=7)
    muzzle(p, (0, -1.02, 0.86), 0.30)
    export("gun_mind", p)

    p = base(tint=(1.0, 0.95, 0.85))                                # engine: a piston that throws
    gear(p, "alloy", 14, 0.62, 0.76, 0.26, 0.30, 0.50, at=(0, 0.35, 0), tint=BRASS)
    p.blob("flesh", 0.36, (0, 0.35, 0.60), (1, 1, 0.75), amp=0.12, freq=2.5, sub=3, tint=(1.0, 0.75, 0.70))
    for i, r in enumerate((0.36, 0.30, 0.25)):
        y0 = 0.02 - i * 0.40
        p.tube("alloy", [(0, y0, 0.68 + 0.05 * i), (0, y0 - 0.52, 0.72 + 0.05 * i)], [r, r], n=18, amp=0.0, steps=8, tint=BRASS if i % 2 else WHITE)
    for s in (-1, 1):
        rod(p, "alloy", (s * 0.44, 0.30, 0.60), (s * 0.44, -0.95, 0.76), 0.06, 8)
        box(p, "plate", (0.24, 0.22, 0.26), (s * 0.40, -0.30, 0.70), cut=0.04)
    muzzle(p, (0, -1.22, 0.86), 0.31, tint=BRASS)
    export("gun_engine", p)


def wardens():
    """The guardian of each region: something large that used to live here, and what was built round it."""
    def ring(count, r, z, rate, make, phase=0.0):
        out = []
        for i in range(count):
            a = TAU * (i + phase) / count
            w = Part(f"sway_{rate + 0.03 * (i % 3):.2f}_part", polar(r, a, z))
            make(w, i, a)
            out.append(w)
        return out

    c = Part("pulse_0.9_core")                                      # skin: shut in armour
    c.blob("hide", 1.15, (0, 0, 0), (1, 1, 0.66), amp=0.12, freq=1.9, tint=SICK, tip=PALE)
    prism(c, "plate", ngon(8, 0.86, 0.5), 0.50, 0.86, 0.12)
    port(c, 0.38, (0, 0, 0.92), iris=10)
    def shield(w, i, a):
        for k, (r, z, mat) in enumerate(((0.0, 0.10, "plate"), (0.62, 0.0, "alloy"), (1.16, -0.10, "plate"))):
            l, h = 0.84 - 0.06 * k, 0.40 + 0.13 * k
            prism(w, mat, [(r, -h * 0.72), (r + l * 0.8, -h), (r + l, 0), (r + l * 0.8, h), (r, h * 0.72)], z - 0.06, z + 0.10, 0.05, rot=(0, 0.12, a), tint=MID if k == 1 else WHITE)
        slot(w, 0.34, 0.08, polar(1.52, a, -0.12), (0, 0.12, a), deep=0.12)
    export("warden_skin", *ring(8, 0.78, 0.15, 0.10, shield), c)

    c = Part("pulse_0.7_core")                                      # mains: a valve with a pulse
    turn(c, "alloy", [(1.30, -0.40), (1.30, 0.30), (1.12, 0.52), (0.80, 0.56), (0.60, 0.40)], n=36, tint=COPPER)
    c.blob("flesh", 0.86, (0, 0, 0.18), (1, 1, 0.66), amp=0.12, freq=2, tint=(1.0, 0.72, 0.70))
    bolts(c, 0.96, 12, 0.58, 0.085, tint=BRASS)
    port(c, 0.36, (0, 0, 0.74), tint=COPPER)
    wheel = Part("spin_0.12_wheel", (0, 0, 0.1))
    hoop(wheel, "alloy", ngon(36, 2.55), ngon(36, 2.25), -0.14, 0.14, 0.06, tint=(1.0, 0.34, 0.26))
    for i in range(6):
        a = TAU * i / 6
        box(wheel, "alloy", (1.15, 0.24, 0.18), polar(1.78, a), (0, 0, a), 0.05, tint=(1.0, 0.34, 0.26))
        wheel.blob("glow_signal", 0.10, polar(2.40, a + 0.52, 0.14), amp=0, sub=2)
    def pipe(w, i, a):
        d = lambda r, b, z: polar(r, a + b, z)
        hose(w, [(0, 0, 0), d(0.7, 0.2, 0.25), d(1.3, 0.35, 0.05), d(1.9, 0.25, -0.35)], 0.17, n=11, clamps=(0.2, 0.75))
        turn(w, "alloy", [(0.16, -0.20), (0.27, -0.16), (0.27, 0.12), (0.17, 0.16), (0.02, 0.10)], d(1.95, 0.24, -0.38), towards(d(1, 0.1, -0.5)), n=14, tint=COPPER)
    export("warden_mains", *ring(7, 1.15, -0.25, 0.16, pipe), wheel, c)

    c = Part("pulse_1.0_core")                                      # cradles: the first one it ever grew
    turn(c, "alloy", [(1.18, -0.35), (1.18, 0.05), (1.00, 0.20), (0.86, 0.10)], n=36, tint=MID)
    c.blob("glow_signal", 0.92, (0, 0, 0.05), (1, 1, 0.50), amp=0.0, sub=4)
    c.tube("hide", [(0.42, 0.35, 0.36), (0.02, 0.56, 0.44), (-0.44, 0.18, 0.46), (-0.32, -0.36, 0.44), (0.10, -0.44, 0.40)], [0.17, 0.25, 0.27, 0.20, 0.06], n=14, amp=0.12, tint=RAW, tip=PALE)
    for i in range(3):
        hoop(c, "alloy", ngon(24, 0.98), ngon(24, 0.90), -0.05, 0.05, 0.02, at=(0, 0, 0.30), rot=(PI / 2, 0, TAU * i / 6), tint=MID)
    port(c, 0.24, (0, 0, 0.94))
    def hand(w, i, a):
        r = lambda x, b, z: polar(x, a + b, z)
        w.tube("alloy", [(0, 0, 0), r(0.75, -0.14, 0.42), r(1.45, 0.0, 0.20)], [0.17, 0.13, 0.12], n=10, amp=0.0, tint=MID)
        w.blob("plate", 0.20, r(1.45, 0, 0.20), amp=0, sub=2)
        for s in (-1, 1):
            w.tube("alloy", [r(1.45, 0, 0.20), r(1.95, 0.20 * s, 0.26), r(2.25, 0.05 * s, 0.05)], [0.09, 0.075, 0.01], n=8, amp=0.0)
        hose(w, [(0, 0, 0.12), r(0.7, 0.20, 0.55), r(1.4, 0.08, 0.36)], 0.05, n=7)
    export("warden_cradle", *ring(9, 0.95, -0.10, 0.20, hand), c)

    c = Part("pulse_0.8_core")                                      # works: bones that were not thrown away
    c.blob("bone", 1.10, (0, 0, -0.10), (1, 1, 0.70), amp=0.12, freq=1.6, tint=(0.80, 0.70, 0.58))
    gear(c, "plate", 18, 1.12, 1.36, 0.72, 0.28, 0.62, 0.07, tint=RUSTY)
    c.blob("lava", 0.74, (0, 0, 0.42), (1, 1, 0.40), amp=0.10, sub=3)
    for i in range(8):
        a = TAU * i / 8
        prism(c, "alloy", [(0.36, 0.0), (0.78, -0.16), (0.78, 0.16)], -0.05, 0.10, 0.04, at=(0, 0, 0.66), rot=(0, 0.18, a), tint=MID)
    port(c, 0.30, (0, 0, 0.78), glow="glow_signal", tint=DARK)
    def jaw(w, i, a):
        r = lambda x, b, z: polar(x, a + b, z)
        w.tube("bone", [(0, 0, 0), r(0.9, -0.22, 0.30), r(1.7, 0.0, 0.18), r(2.2, 0.32, -0.12)], [0.30, 0.24, 0.17, 0.03], n=11, amp=0.12, tint=(0.80, 0.70, 0.58))
        for k in range(3):
            q, z = r(0.55 + 0.45 * k, -0.12 + 0.05 * k, 0.26), a + 0.1
            turn(w, "plate", [(0.24 - 0.03 * k, -0.08), (0.33 - 0.03 * k, -0.07), (0.33 - 0.03 * k, 0.07), (0.24 - 0.03 * k, 0.08)], q, towards(polar(1, z, 0.1)), n=14, tint=RUSTY)
    export("warden_works", *ring(8, 0.95, -0.15, 0.10, jaw, 0.5), c)

    c = Part("pulse_0.6_core")                                      # mind: one thought, kept
    c.mass("hide", [(polar(0.62, TAU * i / 7).x, polar(0.62, TAU * i / 7).y, 0.12 * (i % 2), 0.52) for i in range(7)] + [(0, 0, 0.36, 0.62)], voxel=0.07, amp=0.16, freq=3.2, tint=BRUISE, tip=(0.94, 0.88, 1.0), smooth=3)
    hoop(c, "alloy", ngon(32, 1.42), ngon(32, 1.24), -0.16, 0.16, 0.05, tint=MID)
    for i in range(10):
        a = TAU * i / 10
        rod(c, "alloy", polar(1.30, a, 0.10), polar(0.72, a + 0.1, 0.66), 0.05, 7, tint=MID, r1=0.015)
    port(c, 0.30, (0, 0, 0.98), iris=8)
    def nerve(w, i, a):
        r = lambda x, b, z: polar(x, a + b, z)
        far = 2.2 - 0.5 * (i % 2)
        w.tube("hide", [(0, 0, 0), r(far * 0.35, 0.25, 0.25), r(far * 0.7, -0.10, 0.12), r(far, 0.12, 0.0)], [0.10, 0.075, 0.055, 0.04], n=8, amp=0.12, tint=BRUISE, tip=PALE)
        prism(w, "alloy", ngon(6, 0.17), -0.10, 0.16, 0.05, at=r(far, 0.12, 0.0), tint=MID)
        w.blob("glow_signal", 0.075, r(far, 0.12, 0.17), amp=0, sub=2)
    export("warden_mind", *ring(16, 1.25, 0.0, 0.18, nerve), c)

    c = Part("pulse_1.3_core")                                      # engine: a heart that is not asked
    c.blob("flesh", 1.05, (0, 0, 0.05), (1.0, 1.05, 0.72), amp=0.16, freq=1.7, tint=(0.9, 0.60, 0.60), tip=(1.0, 0.85, 0.80))
    for s in (0, 1):
        hoop(c, "alloy", ngon(28, 1.16), ngon(28, 1.02), -0.07, 0.07, 0.03, at=(0, 0, 0.05), rot=(PI / 2, 0, 0.6 + s * PI / 2), tint=BRASS)
    port(c, 0.36, (0, 0, 0.84), tint=BRASS, iris=10)
    big = Part("spin_0.10_gear", (0, 0, -0.35))
    gear(big, "alloy", 26, 1.86, 2.12, 1.36, -0.14, 0.14, 0.05, tint=BRASS)
    back = Part("spin_-0.10_gear", (0, 0, -0.62))
    gear(back, "plate", 32, 2.35, 2.62, 1.7, -0.12, 0.12, 0.05)
    def piston(w, i, a):
        rod(w, "alloy", (0, 0, 0), polar(0.95, a), 0.20, 14, tint=WHITE)
        rod(w, "alloy", polar(0.80, a), polar(1.55, a), 0.11, 10, tint=BRASS)
        box(w, "plate", (0.26, 0.46, 0.34), polar(1.62, a), (0, 0, a), 0.06)
        w.blob("glow_signal", 0.07, polar(1.62, a, 0.19), amp=0, sub=2)
    export("warden_engine", *ring(6, 0.95, 0.05, 0.05, piston, 0.5), back, big, c)


# --- bosses -------------------------------------------------------------------

def lid(name, mat, tint, make):
    """Half of a shutter. It comes in from -X, and its straight edge is at the middle."""
    p = Part()
    half = [(0.12, -2.05), (0.12, 2.05)] + [(-1.85 * math.cos(b), 2.12 * math.sin(b)) for b in (1.25, 0.95, 0.6, 0.2, -0.2, -0.6, -0.95, -1.25)]
    prism(p, mat, half, -0.10, 0.12, 0.07, tint=tint)
    make(p)
    export(name, p)


def unblinking():
    p = Part()                                                      # The Unblinking: the socket
    turn(p, "plate", [(4.55, -0.60), (4.62, -0.10), (4.30, 0.20), (3.60, 0.30), (3.40, 0.10), (2.50, -0.05), (2.20, -0.35), (0.10, -0.55)], n=64)
    p.dish("hide", [(3.45, 0.02), (3.20, 0.32), (2.70, 0.36), (2.25, 0.10), (2.05, -0.20)], n=96, amp=0.05, freq=1.6, lobes=17, lobe=0.03, tint=SICK, tip=PALE)
    for i in range(18):
        a = TAU * i / 18
        prism(p, "alloy" if i % 3 == 0 else "plate", [(3.55, -0.50), (4.40, -0.62), (4.95, -0.30), (4.95, 0.30), (4.40, 0.62), (3.55, 0.50)], -0.05, 0.16, 0.07, at=(0, 0, 0.24), rot=(0, 0.10, a), tint=MID)
        if i % 3 == 0:
            slot(p, 0.60, 0.12, polar(4.30, a, 0.40), (0, 0.10, a), deep=0.08)
    for i in range(12):                                             # lashes
        a = TAU * (i + 0.5) / 12
        p.tube("alloy", [polar(4.4, a, 0.1), polar(5.3, a + 0.05, 0.5), polar(6.0 + 0.3 * (i % 2), a + 0.13, 0.2)], [0.17, 0.12, 0.01], n=8, amp=0.0, tint=MID)
        hose(p, [polar(2.35, a, 0.05), polar(2.9, a + 0.12, 0.62), polar(3.7, a + 0.05, 0.42)], 0.10, clamps=(0.7,))
    export("unblinking", p)
    p = Part("pulse_0.5_core")                                      # and the eye behind it, shut: the same grown hide, with plates let in
    high = lambda q: 0.80 * math.sqrt(max(0.0, 1 - (q / 2) ** 2))
    p.dish("hide", [(2.02, -0.10), (1.90, 0.24), (1.55, 0.50), (1.10, 0.66), (0.55, 0.76), (0.05, 0.79)], n=96, amp=0.05, freq=1.6, lobes=17, lobe=0.03, tint=SICK, tip=PALE)
    for k, (y, bow) in enumerate(((0.62, 0.30), (0.22, 0.16), (-0.42, -0.14), (-0.80, -0.26))):                             # folds above and below
        q = [V(1.45 * u, y + bow * (1 - u * u) - 0.12 * u * u, high(V(1.45 * u, y).length) + 0.03) for u in (-1, -0.5, 0, 0.5, 1)]
        p.tube("hide", q, [0.02, 0.09, 0.11, 0.09, 0.02], n=8, steps=16, amp=0.12, tint=SICK, tip=PALE, seed=k)
    for i in range(9):
        a = TAU * i / 9 + 0.2
        prism(p, "alloy" if i % 3 == 0 else "plate", [(1.10, -0.22), (1.62, -0.30), (1.80, 0.0), (1.62, 0.30), (1.10, 0.22)], -0.06, 0.06, 0.04, at=(0, 0, 0.56), rot=(0, 0.42, a), tint=MID)
    gap(p, [(-1.0, -0.06, high(1.0) + 0.02), (-0.35, -0.14, high(0.4) + 0.03), (0.35, -0.14, high(0.4) + 0.03), (1.0, -0.06, high(1.0) + 0.02)])
    export("eyecore", p)
    def ribs(p):
        for i in range(6):
            y = -1.50 + 0.60 * i
            box(p, "alloy", (1.30 - 0.10 * abs(i - 2.5), 0.16, 0.12), (-0.70, y, 0.16), cut=0.03, tint=MID)
        for y in (-1.2, 0.0, 1.2):
            slot(p, 0.10, 0.50, (-0.10, y, 0.14), deep=0.06)
        hose(p, [(-1.5, -1.2, 0.1), (-1.25, 0.0, 0.42), (-1.5, 1.2, 0.1)], 0.12, clamps=(0.5,))
    lid("lid_iris", "plate", WHITE, ribs)
    p = Part("pulse_0.9_relay")
    turn(p, "plate", [(0.30, -0.30), (0.88, 0.02), (0.96, 0.18), (0.88, 0.20), (0.40, -0.04)], n=28, tint=MID)
    for i in range(3):
        a = TAU * i / 3
        rod(p, "alloy", polar(0.80, a, 0.16), polar(0.20, a, 0.52), 0.045, 7, tint=MID)
        claw(p, polar(0.7, a + 0.5, -0.05), polar(1.05, a + 0.5, 0.05), polar(1.25, a + 0.8, -0.35), 0.06)
    turn(p, "plate", [(0.42, 0.06), (0.42, 0.22), (0.30, 0.32), (0.02, 0.34)], n=20, tint=MID)
    gap(p, [(-0.22, 0.0, 0.34), (-0.08, 0.0, 0.36), (0.08, 0.0, 0.36), (0.22, 0.0, 0.34)])
    export("relay", p)


def siphon():
    p = Part()                                                      # The Siphon: a pump the size of a village
    hoop(p, "plate", ngon(60, 3.50), ngon(60, 1.30), -0.45, 0.02, 0.10)
    gear(p, "alloy", 36, 3.42, 3.66, 3.05, -0.10, 0.20, 0.06, tint=COPPER)
    for i in range(6):
        a = TAU * i / 6
        turn(p, "alloy", [(0.96, -0.1), (0.96, 0.16), (0.84, 0.24), (0.72, 0.10)], polar(2.45, a), n=28, tint=COPPER)
        p.blob("flesh", 0.80, polar(2.45, a, -0.05), (1, 1, 0.32), amp=0.14, freq=2, tint=(0.85, 0.42, 0.42), seed=i)      # under each canister, and like the one in the middle
        b = a + TAU / 12
        p.tube("flesh", [polar(1.35, b, 0.10), polar(2.1, b + 0.05, 0.40), polar(3.0, b - 0.05, 0.22)], [0.30, 0.36, 0.26], n=14, amp=0.14, tint=(0.85, 0.42, 0.42))
        for r in (1.75, 2.55):
            turn(p, "alloy", [(0.34, -0.08), (0.46, -0.07), (0.46, 0.07), (0.34, 0.08)], polar(r, b, 0.28), towards(polar(1, b)), n=16, tint=MID)
    export_parts = [p]
    for i in range(12):
        a = TAU * (i + 0.5) / 12
        w = Part(f"sway_{0.16 + 0.04 * (i % 3):.2f}_hose", polar(3.35, a, -0.25))
        r = lambda x, b, z: polar(x, a + b, z)
        hose(w, [(0, 0, 0), r(0.8, 0.15, 0.30), r(1.5, 0.0, 0.10), r(2.0, 0.22, -0.40)], 0.20, n=11, clamps=(0.25, 0.7))
        turn(w, "alloy", [(0.18, -0.30), (0.34, -0.22), (0.34, 0.12), (0.22, 0.20), (0.02, 0.05)], r(2.02, 0.22, -0.42), towards(r(1, 0.3, -0.6)), n=14, tint=COPPER)
        export_parts.append(w)
    export("siphon", *export_parts)
    p = Part("pulse_1.1_core")
    turn(p, "alloy", [(1.12, -0.40), (1.12, 0.16), (0.98, 0.26), (0.84, 0.12)], n=32, tint=COPPER)              # one more socket like the six around it
    p.blob("flesh", 0.96, (0, 0, -0.04), (1, 1, 0.42), amp=0.14, freq=2, tint=(0.85, 0.42, 0.42))
    for i in range(3):
        a = TAU * i / 3 + 0.4
        hose(p, [polar(1.30, a, 0.05), polar(0.75, a + 0.5, 0.42), polar(0.70, a + 1.4, 0.42), polar(1.28, a + 1.9, 0.05)], 0.075, clamps=(0.25, 0.75))
    gap(p, [(-0.28, 0.05, 0.36), (-0.10, -0.03, 0.39), (0.10, 0.04, 0.39), (0.28, -0.04, 0.36)])
    export("siphoncore", p)
    p = Part("pulse_1.4_canister")                                  # what it has drunk so far
    turn(p, "alloy", [(0.70, -0.2), (0.70, 0.12), (0.58, 0.22), (0.50, 0.12)], n=26, tint=MID)
    p.blob("plate", 0.52, (0, 0, 0.12), (1, 1, 0.62), amp=0.0, sub=3, tint=MID)
    for i in range(3):
        a = PI * (i + 0.5) / 3
        gap(p, [polar(q, a, 0.12 + 0.335 * math.sqrt(1 - (q / 0.56) ** 2)) for q in (0.24, 0.32, 0.40, 0.48)], 0.026)
        hoop(p, "alloy", ngon(20, 0.60), ngon(20, 0.52), -0.05, 0.05, 0.015, at=(0, 0, 0.10), rot=(PI / 2, 0, PI * i / 3), tint=COPPER)
    turn(p, "alloy", [(0.20, 0.40), (0.20, 0.54), (0.12, 0.60), (0.01, 0.60)], n=14, tint=MID)
    export("canister", p)
    p = Part()                                                      # the bracket above it, with two needles
    frame(p, COPPER)
    x, y = 5.0 * math.sin(0.95), -5.0 + 5.0 * math.cos(0.95)
    for s in (-1, 1):
        turn(p, "alloy", [(0.30, 0.55), (0.46, 0.40), (0.46, -0.20), (0.34, -0.40), (0.20, -0.45)], (s * x, y, 0), (-PI / 2, 0, 0), n=18, tint=COPPER)
        p.tube("glow_signal", [(s * x, y - 0.30, 0.05), (s * x, y - 0.95, 0.05)], [0.22, 0.22], n=12, amp=0.0)
        for k in range(4):
            q = polar(0.27, TAU * (k + 0.5) / 4)
            rod(p, "alloy", (s * x + q.x, y - 0.30, 0.05 + q.y), (s * x + q.x, y - 1.0, 0.05 + q.y), 0.035, 6, tint=MID)
        p.tube("alloy", [(s * x, y - 0.95, 0.05), (s * x, y - 1.35, 0.05), (s * x, y - 2.0, 0.05)], [0.24, 0.08, 0.008], n=12, amp=0.0)
    port(p, 0.22, (0, 0, 0.46), glow="glow_amber", tint=COPPER)
    export("needle", p)


def frame(p, tint):
    """The rocking bracket over a wheel, hung from above. Its ends lie on a circle round the hub."""
    arc = [(5.0 * math.sin(t), -5.0 + 5.0 * math.cos(t)) for t in [-0.98 + 1.96 * i / 10 for i in range(11)]]
    for i, (a, b) in enumerate(zip(arc, arc[1:])):
        a, b = Vector(a), Vector(b)
        k = 0.34 + 0.22 * (1 - abs(i - 4.5) / 4.5)
        box(p, "plate" if i % 2 else "alloy", ((b - a).length + 0.10, k * 1.3, k), ((a + b) / 2).to_3d(), (0, 0, math.atan2(b.y - a.y, b.x - a.x)), 0.06, tint=WHITE if i % 2 else tint)
    for s in (-1, 1):
        hose(p, [(s * 0.3, 0.6, 0.30), (s * 1.5, 0.05, 0.46), (s * 2.9, -0.70, 0.40), (s * 3.9, -1.75, 0.30)], 0.10, clamps=(0.35, 0.75))
    box(p, "plate", (0.62, 5.6, 0.50), (0, 2.8, -0.45), cut=0.08)
    for i in range(6):
        box(p, "alloy", (0.86, 0.18, 0.56), (0, 0.8 + i * 0.85, -0.45), cut=0.04, tint=tint)


def midwife():
    p = Part("pulse_0.4_body")                                      # The Midwife: it has had thousands, all the same
    p.mass("hide", [(0, -0.3, 0, 1.70), (-1.25, 0.70, 0, 1.35), (1.25, 0.70, 0, 1.35), (0, 1.55, -0.2, 1.20), (0, -1.60, 0, 1.05), (0, 2.7, -0.3, 0.85)], voxel=0.09, amp=0.09, freq=1.5, tint=BRUISE, tip=PALE, smooth=8)
    for i in range(7):                                              # rows of ports along its flanks
        for s in (-1, 1):
            a = 0.35 + 0.42 * i
            port(p, 0.13, (s * (1.45 + 0.62 * math.sin(a)), -1.55 + 0.62 * i, 1.12 - 0.05 * abs(i - 3)), tint=MID)
    f = Part()
    for i in range(5):                                              # straps that hold it
        y = 2.35 - i * 1.05
        w = (1.7, 2.75, 2.85, 2.15, 1.3)[i]
        arc = [(w * math.cos(b), y + 0.22 * math.sin(b), 1.75 * math.sin(b) - 0.25) for b in [PI * k / 8 for k in range(9)]]
        for a, b in zip(arc, arc[1:]):
            a, b = Vector(a), Vector(b)
            if abs((a + b).x) < 1.6 and i in (1, 2, 3):
                continue                                            # open in front, for the core
            d = b - a
            box(f, "plate" if i % 2 else "alloy", (d.length + 0.06, 0.34, 0.16), (a + b) / 2, (0, -math.atan2(d.z, d.x), 0), 0.04, tint=MID)
    for s in (-1, 1):
        prism(f, "plate", [(0, -0.9), (0.9, -0.7), (1.25, 0.2), (0.8, 1.1), (0, 0.9)] if s > 0 else [(0, -0.9), (0, 0.9), (-0.8, 1.1), (-1.25, 0.2), (-0.9, -0.7)], -0.35, 0.35, 0.12, at=(s * 2.2, 1.0, 0.1))
        for k in range(3):
            hose(f, [(s * (0.5 + 0.4 * k), 2.4, 0.6), (s * (1.4 + 0.5 * k), 3.6 + 0.2 * k, 0.3), (s * (3.0 + 0.6 * k), 4.6 + 0.4 * k, -0.6)], 0.17, clamps=(0.3, 0.7))
        for k in range(4):
            claw(f, (s * 1.5, -1.0 - 0.3 * k, -0.2), (s * (2.6 + 0.25 * k), -1.0 - 0.75 * k, 0.4), (s * (2.1 + 0.1 * k), -2.3 - 0.75 * k, 0.1), 0.10)
    export("midwife", p, f)
    p = Part("pulse_1.8_core")
    p.blob("hide", 1.22, (0, 0, -0.06), (1.05, 1, 0.50), amp=0.09, freq=1.5, tint=BRUISE, tip=PALE, sub=5)      # skin over something that turns in its sleep
    p.tube("hide", [(0.42, 0.34, 0.36), (0.0, 0.56, 0.46), (-0.46, 0.16, 0.48), (-0.30, -0.40, 0.46), (0.14, -0.46, 0.40)], [0.12, 0.18, 0.20, 0.15, 0.04], n=14, amp=0.12, tint=BRUISE, tip=PALE)
    for i, y in enumerate((0.78, -0.72)):                           # and the straps close over it, like everywhere else
        for k in range(5):
            x = -1.12 + 0.56 * k
            box(p, "plate" if i else "alloy", (0.60, 0.26, 0.14), (x, y + 0.05 * (2 - abs(k - 2)), 0.54 - 0.24 * abs(x) ** 2 * 0.6), (0, 0.42 * x, 0), 0.04, tint=MID)
    gap(p, [(0.10, 0.22, 0.53), (0.16, 0.06, 0.55), (0.12, -0.10, 0.55), (0.18, -0.26, 0.51)])
    export("wombcore", p)
    p = Part("pulse_1.4_knuckle")
    prism(p, "plate", ngon(8, 0.74, 0.5), -0.35, 0.14, 0.10)
    prism(p, "plate", ngon(8, 0.46, 0.5), 0.05, 0.28, 0.08, tint=MID)
    for i in range(8):
        p.blob("alloy", 0.055, polar(0.58, TAU * i / 8, 0.15), amp=0, sub=1, tint=MID)
    gap(p, [(0.0, -0.26, 0.285), (0.0, -0.09, 0.30), (0.0, 0.09, 0.30), (0.0, 0.26, 0.285)])
    export("knuckle", p)
    p = Part()                                                      # forceps: pivot at the origin, wrist at -3.7, jaws beyond
    for s in (-1, 1):
        rod(p, "alloy", (s * 0.24, 1.2, -0.5), (s * 0.24, -1.7, 0.0), 0.15, 12, tint=MID)
        rod(p, "alloy", (s * 0.15, -1.7, 0.05), (s * 0.20, -3.3, 0.05), 0.12, 12)
        p.tube("alloy", [(s * 0.45, -3.8, 0.1), (s * 1.10, -4.7, 0.2), (s * 0.85, -5.7, 0.25), (s * 0.16, -6.2, 0.1)], [0.30, 0.24, 0.17, 0.03], n=12, amp=0.0, tint=MID)
        for k in range(4):
            box(p, "plate", (0.20, 0.12, 0.26), (s * (0.92 - 0.10 * k * k * 0.3), -4.75 - 0.32 * k, 0.24), (0, 0, s * 0.3), 0.03)
    p.blob("hide", 0.52, (0, -0.4, 0.05), (0.9, 2.0, 0.8), amp=0.14, freq=2, tint=BRUISE, tip=PALE)
    turn(p, "plate", [(0.62, -0.35), (0.62, 0.30), (0.46, 0.42), (0.02, 0.42)], (0, -1.75, 0), n=24)
    prism(p, "plate", ngon(8, 0.86, 0.5), -0.35, 0.30, 0.10, at=(0, -3.7, 0))
    hose(p, [(0.1, 0.9, 0.0), (0.7, -0.6, 0.35), (0.35, -2.0, 0.50), (0.45, -3.2, 0.35)], 0.13, clamps=(0.3, 0.8))
    export("forceps", p)


def millwheel():
    BURNT = (0.70, 0.60, 0.48)
    p = Part()                                                      # The Millwheel
    gear(p, "plate", 20, 3.95, 4.75, 3.10, -0.42, 0.06, 0.12, tint=RUSTY)
    hoop(p, "alloy", ngon(48, 3.25), ngon(48, 2.95), -0.30, 0.24, 0.07, tint=DARK)
    turn(p, "plate", [(1.75, -0.40), (1.75, 0.10), (1.55, 0.24), (1.30, 0.10)], n=36, tint=DARK)
    p.dish("lava", [(3.0, -0.30), (2.4, -0.22), (1.6, -0.30)], n=72, amp=0.05, freq=2)
    for i in range(6):
        a = TAU * i / 6
        prism(p, "alloy", ngon(6, 0.92), -0.30, 0.20, 0.08, at=polar(2.45, a), rot=(0, 0, a), tint=DARK)
        b = a + TAU / 12                                            # the spokes are ribs
        for s in (-1, 1):
            p.tube("bone", [polar(1.5, b + 0.10 * s, 0.05), polar(2.3, b + 0.17 * s, 0.42), polar(3.2, b + 0.05 * s, 0.10)], [0.17, 0.15, 0.13], n=9, amp=0.14, tint=BURNT)
    for i in range(20):
        p.blob("alloy", 0.10, polar(3.60, TAU * i / 20, 0.10), amp=0, sub=1, tint=MID)
    export("millwheel", p)
    p = Part("pulse_1.1_core")
    p.dish("lava", [(1.42, -0.12), (1.20, 0.02), (0.60, 0.05), (0.05, 0.05)], n=60, amp=0.05, freq=2)
    prism(p, "alloy", ngon(6, 0.96), -0.05, 0.30, 0.08, tint=DARK)                                                       # a seventh plate, and ribs across it like the spokes
    for i in range(3):
        b = TAU * i / 3 + 0.35
        for k in (-1, 1):
            p.tube("bone", [polar(1.45, b + 0.12 * k, 0.05), polar(0.72, b + 0.26 * k, 0.40), polar(0.20, b + 0.9 * k, 0.36)], [0.13, 0.12, 0.07], n=9, amp=0.14, tint=BURNT)
    gap(p, [polar(0.62, 1.60, 0.31), polar(0.44, 1.45, 0.32), polar(0.30, 1.70, 0.32), polar(0.12, 1.40, 0.31)])
    export("millcore", p)
    p = Part("pulse_1.4_ingot")
    prism(p, "plate", ngon(6, 0.74), -0.22, 0.16, 0.08, tint=RUSTY)
    prism(p, "alloy", ngon(6, 0.42), 0.05, 0.28, 0.08, tint=DARK)
    gap(p, [polar(0.30, 0.4, 0.285), polar(0.10, 0.6, 0.29), polar(0.10, 3.6, 0.29), polar(0.30, 3.4, 0.285)])
    for i in range(6):
        box(p, "alloy", (0.22, 0.12, 0.16), polar(0.56, TAU * (i + 0.5) / 6, 0.20), (0, 0, TAU * (i + 0.5) / 6), 0.03, tint=MID)
    export("ingot", p)
    p = Part()                                                      # two hammers
    frame(p, RUSTY)
    x, y = 5.0 * math.sin(0.95), -5.0 + 5.0 * math.cos(0.95)
    for s in (-1, 1):
        rod(p, "alloy", (s * x, y + 0.2, 0), (s * x, y - 0.7, 0), 0.20, 12)
        box(p, "plate", (1.15, 0.80, 0.90), (s * x, y - 1.0, 0.05), cut=0.12, tint=RUSTY)
        box(p, "alloy", (1.25, 0.24, 0.98), (s * x, y - 1.44, 0.05), cut=0.06, tint=MID)
        slot(p, 0.60, 0.13, (s * x, y - 0.98, 0.50), deep=0.06)
    port(p, 0.22, (0, 0, 0.46), glow="glow_amber", tint=DARK)
    export("hammer", p)


def mask(p, at, k, turned=0.0, tint=PALE, lit=True):
    """A face without features, except for what it has to say."""
    m = Matrix.Translation(at) @ Matrix.Rotation(turned, 4, "Z") @ Matrix.Scale(k, 4)
    prism(p, "alloy", [(0, -0.62), (0.26, -0.46), (0.42, 0.0), (0.36, 0.42), (0.16, 0.58), (-0.16, 0.58), (-0.36, 0.42), (-0.42, 0.0), (-0.26, -0.46)], -0.10, 0.12, 0.07, tint=tint, warp=lambda v: m @ V(v.x, v.y, v.z + 0.10 - 0.5 * v.x * v.x))
    for s in (-1, 1):
        prism(p, "plate", rect(s * 0.19 - 0.09, 0.09, s * 0.19 + 0.09, 0.14), 0.0, 0.225, 0.01, tint=(0.05, 0.05, 0.06), warp=lambda v: m @ v)
    prism(p, "glow_signal" if lit else "plate", ngon(10, 0.12, 0, 1.35), 0.0, 0.25, 0.02, tint=WHITE if lit else (0.05, 0.05, 0.06), warp=lambda v: m @ (v + V(0, -0.24)))


def choir():
    COLD = (0.84, 0.84, 1.0)
    p = Part()                                                      # The Choir: everyone who ever thought here
    turn(p, "plate", [(4.40, -0.60), (4.50, -0.20), (4.20, 0.02), (2.30, 0.10), (2.05, -0.20), (0.10, -0.50)], n=64, tint=COLD)
    for ring, (n, r, k) in enumerate(((11, 2.75, 0.86), (16, 3.75, 0.96))):
        for i in range(n):
            a = TAU * (i + 0.5 * ring) / n
            mask(p, polar(r, a, 0.14 + 0.05 * ring), k, a + PI / 2, COLD, (i * 3 + ring) % 4 != 0)
    for i in range(22):
        a = TAU * i / 22
        p.tube("hide", [polar(4.2, a, -0.1), polar(4.9, a + 0.08, 0.25), polar(5.5 + 0.35 * (i % 3), a - 0.04, -0.1)], [0.17, 0.11, 0.02], n=8, amp=0.14, tint=BRUISE, tip=PALE)
        hose(p, [polar(2.2, a, 0.0), polar(3.2, a + 0.14, 0.36), polar(4.35, a + 0.14, 0.05)], 0.05, n=6)
    export("choir", p)
    p = Part("pulse_0.5_core")
    p.mass("hide", [(polar(1.15, TAU * i / 9).x, polar(1.15, TAU * i / 9).y, 0, 0.62) for i in range(9)] + [(0, 0, 0.05, 1.15)], voxel=0.09, amp=0.17, freq=2.6, tint=BRUISE, tip=(0.94, 0.88, 1.0), smooth=3)
    for i in range(7):                                              # one face among many
        a = TAU * i / 7 + 0.25
        mask(p, polar(1.28, a, 0.52), 0.84, a + PI / 2, COLD, i % 3 != 0)
    mask(p, V(0.04, 0.02, 0.98), 0.92, 0.35, COLD, True)
    for i in range(9):
        a = TAU * i / 9
        hose(p, [polar(1.95, a, 0.05), polar(1.30, a + 0.2, 0.86), polar(0.55, a + 0.45, 0.92)], 0.045, n=6)
    export("choircore", p)
    def face(p):
        prism(p, "alloy", [(0.12, -1.20), (0.12, 1.45), (-0.50, 1.40), (-1.05, 0.95), (-1.20, 0.10), (-0.85, -0.80)], 0.05, 0.30, 0.10, tint=PALE)
        prism(p, "plate", rect(-0.90, 0.30, -0.36, 0.42), 0.2, 0.33, 0.02, tint=(0.05, 0.05, 0.06))
        for i in range(4):
            box(p, "plate", (0.50 - 0.06 * i, 0.07, 0.10), (-0.18, -0.42 - 0.17 * i, 0.31), cut=0.02, tint=DARK)
        slot(p, 0.09, 0.80, (-0.02, 0.62, 0.30), deep=0.05)
    lid("lid_mask", "plate", COLD, face)
    p = Part("pulse_0.9_mouth")
    for i in range(3):
        turn(p, "alloy", [(0.42 + 0.20 * i, -0.24 + 0.10 * i), (0.60 + 0.20 * i, -0.02 + 0.10 * i), (0.54 + 0.20 * i, 0.03 + 0.10 * i), (0.36 + 0.20 * i, -0.14 + 0.10 * i)], (0, 0, -0.1), n=26, tint=COLD)
    mask(p, V(0, 0, 0.10), 0.72, 0.0, COLD, True)
    export("mouthpiece", p)


def metronome():
    IVORY = (1.0, 0.96, 0.88)
    p = Part("pulse_1.2_heart")                                     # The Metronome: a heart, and what tells it when
    p.mass("flesh", [(0, -0.6, 0, 1.65), (-1.20, 0.55, 0, 1.35), (1.20, 0.55, 0, 1.35), (0, 0.8, -0.2, 1.30), (0, -1.65, 0, 0.90)], voxel=0.09, amp=0.10, freq=1.4, tint=(0.62, 0.42, 0.45), tip=(1.0, 0.84, 0.80), smooth=8)
    for i in range(12):
        a = TAU * i / 12
        p.tube("flesh", [polar(0.5, a, 1.55), polar(1.3, a + 0.2, 1.42), polar(2.2, a + 0.1, 0.85)], [0.09, 0.07, 0.02], n=7, amp=0.2, tint=(0.55, 0.10, 0.18))
    f = Part()                                                      # the case, open in front
    case = [(-2.5, -3.2), (2.5, -3.2), (1.7, 3.6), (-1.7, 3.6)]
    hoop(f, "plate", case, [(-2.0, -2.75), (2.0, -2.75), (1.35, 3.15), (-1.35, 3.15)], -1.0, 0.75, 0.12, tint=IVORY)
    prism(f, "plate", [(-1.75, 3.5), (1.75, 3.5), (1.2, 4.4), (0.5, 4.9), (-0.5, 4.9), (-1.2, 4.4)], -0.9, 0.7, 0.14, tint=IVORY)
    for i in range(9):                                              # the scale
        w = 0.26 if i % 4 else 0.42
        for s in (-1, 1):
            y = -2.4 + 0.65 * i
            box(f, "glow_signal" if i % 4 == 0 else "alloy", (w, 0.08, 0.08), (s * (2.42 - 0.115 * (y + 3.2) - w / 2), y, 0.78), cut=0.01, tint=WHITE if i % 4 == 0 else BRASS)
    for s in (-1, 1):
        for k, (y, z) in enumerate(((1.6, 0.5), (-1.7, 0.4))):
            f.tube("flesh", [(s * 1.4, y * 0.6, 0.4), (s * 2.6, y, z + 0.5), (s * 3.8, y * 1.3, 0.0), (s * 5.0, y * 1.5, -1.2)], [0.42, 0.38, 0.34, 0.30], n=16, amp=0.1, tint=(0.62, 0.20, 0.24))
            turn(f, "alloy", [(0.36, -0.14), (0.52, -0.12), (0.52, 0.12), (0.36, 0.14)], (s * 2.6, y, z + 0.5), towards((s, 0.1, 0.1)), n=18, tint=BRASS)
    gears = []
    for i, (x, y, n, r, rate) in enumerate(((-2.7, 2.9, 22, 1.25, 0.10), (2.75, 2.7, 18, 1.05, -0.12), (3.1, -2.4, 26, 1.45, 0.085), (-3.0, -2.6, 20, 1.15, -0.11), (0.0, 4.1, 12, 0.62, 0.2))):
        g = Part(f"spin_{rate}_gear", (x, y, 0.55 if i == 4 else -0.75))
        gear(g, "alloy", n, r, r * 1.14, r * 0.62, -0.13, 0.13, 0.05, tint=BRASS if i % 2 == 0 else IVORY)
        for k in range(4):
            box(g, "alloy", (r * 1.3, 0.16, 0.14), (0, 0, 0), (0, 0, PI * k / 4), 0.03, tint=BRASS)
        gears.append(g)
    export("metronome", p, f, *gears)
    p = Part("pulse_1.8_core")
    p.blob("flesh", 1.12, (0, 0, -0.05), (1.05, 1, 0.50), amp=0.14, freq=1.4, tint=(0.62, 0.42, 0.45), tip=(1.0, 0.84, 0.80), sub=5)      # the same flesh, with the same vessels
    high = lambda q: 0.56 * math.sqrt(max(0.0, 1 - (q / 1.14) ** 2)) - 0.04
    for i in range(9):
        a = TAU * i / 9 + 0.2
        p.tube("flesh", [polar(0.14 + 0.24 * k, a + 0.22 * math.sin(k * 2 + i), high(0.14 + 0.24 * k) + 0.03) for k in range(5)], [0.05, 0.08, 0.08, 0.07, 0.04], n=8, amp=0.2, tint=(0.55, 0.10, 0.18))
    for k in range(5):                                              # a band of brass, half grown over
        b = 0.5 + 0.42 * k
        box(p, "alloy", (0.40, 0.17, 0.12), polar(0.86, b, high(0.86) + 0.04), (0, 0.5, b), 0.03, tint=BRASS)
    gap(p, [(-0.32, -0.20, high(0.38) + 0.05), (-0.10, -0.12, high(0.15) + 0.06), (0.12, -0.22, high(0.25) + 0.06), (0.36, -0.14, high(0.38) + 0.05)])
    export("enginecore", p)
    p = Part("pulse_1.4_bob")
    turn(p, "alloy", [(0.80, -0.30), (0.86, 0.0), (0.74, 0.18), (0.50, 0.24)], n=32, tint=BRASS)
    turn(p, "alloy", [(0.50, 0.10), (0.50, 0.28), (0.36, 0.38), (0.02, 0.40)], n=28, tint=BRASS)
    gap(p, [(-0.28, 0.0, 0.40), (-0.10, 0.0, 0.415), (0.10, 0.0, 0.415), (0.28, 0.0, 0.40)])
    export("bob", p)
    p = Part()                                                      # a pendulum with a blade
    for s in (-1, 1):
        rod(p, "alloy", (s * 0.16, 1.4, -0.3), (s * 0.16, -3.2, 0.05), 0.085, 10, tint=BRASS)
    for i in range(6):
        box(p, "alloy", (0.52, 0.12, 0.18), (0, 0.9 - 0.75 * i, -0.02), cut=0.03, tint=IVORY)
    turn(p, "plate", [(0.70, -0.4), (0.70, 0.30), (0.54, 0.42), (0.02, 0.42)], (0, 0, -0.1), n=26, tint=IVORY)
    turn(p, "alloy", [(1.20, -0.16), (1.24, 0.0), (1.05, 0.22), (0.80, 0.28), (0.02, 0.28)], (0, -3.7, 0), n=40, tint=BRASS)
    blade = [polar(1.12, b) for b in [PI + 0.35 + (PI - 0.70) * k / 10 for k in range(11)]] + [polar(1.85, b) for b in [TAU - 0.55 - (PI - 1.10) * k / 10 for k in range(11)]]
    prism(p, "alloy", [(q.x, q.y) for q in reversed(blade)], -0.06, 0.12, 0.05, at=(0, -3.7, 0))
    export("pendulum", p)


def limbs():
    """Links of the bosses' arms, 1.7 long and centred, and what sits at their ends."""
    p = Part()                                                      # The Unblinking: a bundle of cables
    for i in range(4):
        a = TAU * i / 4 + 0.4
        hose(p, [(0.19 * math.cos(a), -0.98, 0.19 * math.sin(a)), (0.21 * math.cos(a + 0.6), 0, 0.21 * math.sin(a + 0.6)), (0.19 * math.cos(a), 0.98, 0.19 * math.sin(a))], 0.17, n=9)
    turn(p, "alloy", [(0.34, -0.20), (0.46, -0.16), (0.46, 0.16), (0.34, 0.20)], (0, 0, 0), (PI / 2, 0, 0), n=16, tint=MID)
    prism(p, "plate", [(-0.26, -0.55), (0.26, -0.55), (0.20, 0.55), (-0.20, 0.55)], 0.30, 0.46, 0.05)
    p.blob("glow_signal", 0.07, (0, 0, 0.48), amp=0, sub=2)
    export("limb_cable", p)
    p = Part()
    turn(p, "plate", [(0.20, -0.30), (0.62, 0.30), (0.80, 0.90), (0.72, 1.05), (0.55, 0.95)], (0, 0, 0), (-PI / 2, 0, 0), n=20, tint=MID)
    for i in range(3):
        a = PI * (0.5 + i) / 3
        p.tube("alloy", [(0.7 * math.cos(a), 0.9, 0.7 * math.sin(a)), (0.95 * math.cos(a), 1.5, 0.95 * math.sin(a)), (0.35 * math.cos(a), 2.0, 0.35 * math.sin(a))], [0.09, 0.075, 0.01], n=7, amp=0.0)
    port(p, 0.34, (0, 0.75, 0.62), (-0.6, 0, 0))
    export("limb_lens", p)
    p = Part()                                                      # The Siphon: a hose as thick as a tree
    p.tube("cable", [(0, -1.0, 0), (0, 1.0, 0)], [0.50, 0.50], n=18, amp=0.0, steps=8, tint=WHITE)
    for y in (-0.62, 0.62):
        turn(p, "alloy", [(0.48, -0.16), (0.60, -0.13), (0.60, 0.13), (0.48, 0.16)], (0, y, 0), (PI / 2, 0, 0), n=22, tint=COPPER)
    p.tube("glow_signal", [(0, -0.45, 0.50), (0, 0.45, 0.50)], [0.055, 0.055], n=8, amp=0.0)
    p.tube("flesh", [(0.40, -0.98, 0.34), (0.52, 0, 0.36), (0.38, 0.98, 0.34)], [0.09, 0.13, 0.09], n=8, amp=0.2, tint=(0.75, 0.25, 0.28))
    export("limb_hose", p)
    p = Part()                                                      # The Midwife: legs of scaffolding
    for s in (-1, 1):
        rod(p, "alloy", (s * 0.24, -0.95, 0.0), (s * 0.24, 0.95, 0.0), 0.10, 9, tint=MID)
        for y in (-0.55, 0.15):
            rod(p, "alloy", (-0.22 * s, y - 0.25, 0.04), (0.22 * s, y + 0.45, 0.04), 0.05, 6)
    turn(p, "plate", [(0.36, -0.22), (0.36, 0.20), (0.26, 0.28), (0.02, 0.28)], (0, -0.92, 0.05), n=18)
    p.tube("hide", [(0, -0.8, 0.16), (0.04, 0, 0.26), (0, 0.8, 0.16)], [0.09, 0.17, 0.08], n=9, amp=0.16, tint=RAW, tip=PALE)
    export("limb_strut", p)
    p = Part()
    turn(p, "plate", [(0.42, -0.25), (0.42, 0.22), (0.30, 0.32), (0.02, 0.32)], n=18)
    for s in (-1, 0, 1):
        p.tube("alloy", [(s * 0.2, 0.1, 0), (s * 0.75, 0.9, 0.20), (s * 0.65, 1.6, 0.1), (s * 0.2, 2.1, -0.2)], [0.17, 0.14, 0.10, 0.01], n=9, amp=0.0)
    p.blob("glow_signal", 0.12, (0, 0, 0.33), amp=0, sub=2)
    export("limb_hook", p)
    p = Part()                                                      # The Millwheel: the teeth of the ring round it
    prism(p, "plate", [(-0.95, -1.4), (0.95, -1.4), (0.70, 0.3), (0.42, 1.5), (-0.42, 1.5), (-0.70, 0.3)], -0.35, 0.22, 0.12, tint=RUSTY)
    prism(p, "alloy", [(-0.40, 0.5), (0.40, 0.5), (0.24, 1.62), (-0.24, 1.62)], 0.10, 0.36, 0.08, tint=MID)
    for s in (-1, 1):
        p.blob("alloy", 0.13, (s * 0.55, -0.95, 0.22), amp=0, sub=2, tint=DARK)
    slot(p, 0.70, 0.16, (0, -0.40, 0.22), deep=0.08)
    export("limb_tooth", p)
    p = Part()                                                      # The Choir: bare nerves, stapled
    p.tube("hide", [(0, -0.95, 0), (0.09, -0.2, 0.05), (-0.07, 0.4, 0.05), (0, 0.95, 0)], [0.19, 0.23, 0.21, 0.19], n=10, amp=0.12, tint=BRUISE, tip=PALE)
    for i in range(3):
        box(p, "alloy", (0.56, 0.10, 0.12), (0, -0.6 + 0.6 * i, 0.20), cut=0.03, tint=MID)
    hose(p, [(0.16, -0.95, 0.10), (0.30, 0, 0.14), (0.16, 0.95, 0.10)], 0.06, n=7)
    p.blob("glow_signal", 0.055, (0, 0.3, 0.24), amp=0, sub=1)
    export("limb_nerve", p)
    p = Part()
    prism(p, "plate", ngon(6, 0.50, 0.5), -0.25, 0.25, 0.10, at=(0, 0.3, 0), tint=(0.84, 0.84, 1.0))
    for i in range(3):
        rod(p, "alloy", ((i - 1) * 0.24, 0.65, 0.05), ((i - 1) * 0.24, 1.35 - 0.15 * abs(i - 1), 0.05), 0.065, 8, r1=0.03)
    port(p, 0.17, (0, 0.3, 0.32))
    export("limb_plug", p)
    p = Part()                                                      # The Metronome: pistons between vessels
    p.tube("alloy", [(0, -1.0, 0), (0, 0.15, 0)], [0.48, 0.48], n=20, amp=0.0, steps=8, tint=(1.0, 0.96, 0.88))
    p.tube("alloy", [(0, 0.0, 0), (0, 1.0, 0)], [0.30, 0.30], n=16, amp=0.0, steps=8, tint=BRASS)
    for y in (-0.80, 0.12, 0.90):
        turn(p, "plate", [(0.30, -0.12), (0.58, -0.10), (0.58, 0.10), (0.30, 0.12)], (0, y, 0), (PI / 2, 0, 0), n=20)
    for s in (-1, 1):
        p.tube("flesh", [(s * 0.46, -0.98, 0.18), (s * 0.60, 0, 0.22), (s * 0.46, 0.98, 0.18)], [0.10, 0.15, 0.10], n=9, amp=0.16, tint=(0.70, 0.22, 0.26))
    p.tube("glow_signal", [(0, -0.60, 0.46), (0, -0.10, 0.46)], [0.05, 0.05], n=7, amp=0.0)
    export("limb_piston", p)


# --- shots --------------------------------------------------------------------

def shot(name, p):
    for v in p.bm.verts:                                            # their grounds are full of edges and lamps, so they are a little larger than living ones
        v.co *= 1.16
    sharpen(p, (*HARD, "petal"))
    M.wet(p)
    M.export("shot_" + name, p)


def shots():
    """What the machines throw. Each looks like whoever throws it, and like something that was once alive: dead skin and raw flesh, with metal grown
    through it, needles, saws, hooks and cables, and a lens that has found you. Nothing is even, and nothing is whole.
    As in make_models.py the vertex colours are all the light there is. What is grey glows: the game gives it the light of the region."""
    BLACK, IRON, STEEL, EDGE = (0.010, 0.012, 0.018), (0.050, 0.058, 0.074), (0.17, 0.20, 0.25), (0.60, 0.70, 0.82)
    SKIN, WELT, MEAT, BLOOD = (0.44, 0.35, 0.28), (0.26, 0.13, 0.13), (0.42, 0.030, 0.035), (0.80, 0.03, 0.03)
    TUSK, LAMP, GLOW, EMBER = (0.80, 0.66, 0.44), (1.0, 1.0, 1.0), (0.80, 0.80, 0.80), (0.52, 0.52, 0.52)

    def ahead(o):
        """Outlines run anticlockwise."""
        return o if sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(o, o[1:] + o[:1])) > 0 else o[::-1]

    def plate(p, o, face=IRON, rim=GLOW, edge=0.030, z=0.0, at=(0, 0, 0), rot=(0, 0, 0)):
        """Black metal with an edge that glows. The skin below it keeps it apart from the ground."""
        o, n, edge = ahead(o), len(o), edge * 1.35
        loops = [(inset(o, -0.060), z - 0.15, BLACK), (inset(o, -0.060), z - 0.08, BLACK), (o, z - 0.05, rim), (o, z, rim), (inset(o, edge * 0.8), z + 0.012, rim), (inset(o, edge * 1.7), z + 0.022, face), (inset(o, edge * 2.0), z + 0.026, face)]
        verts = [V(x, y, h) for q, h, _ in loops for x, y in q]
        faces = [(k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i) for k in range(len(loops) - 1) for i in range(n)]
        faces += [tuple((len(loops) - 1) * n + i for i in f) for f in geometry.tessellate_polygon([[V(x, y) for x, y in loops[-1][0]]])]
        p.add("petal", verts, faces, [c for _, _, c in loops for _ in range(n)], at=at, rot=rot)

    def sting(p, q, r, n=6, steps=8, tint=EMBER, tip=LAMP):
        """A needle, a hook or a thorn, with black iron under it. Its point glows."""
        p.tube("petal", [v - V(0, 0, r * 0.9) for v in q], [r * 1.9, r * 1.8, r * 1.5, r * 0.8], n=5, steps=steps, amp=0, tint=BLACK)
        p.tube("petal", q, [r, r * 0.86, r * 0.54, 0.004], n=n, steps=steps, amp=0, tint=tint, tip=tip)

    def needle(p, a, b, r, tint=STEEL, tip=EDGE):
        p.tube("petal", [a - V(0, 0, r), b - V(0, 0, r)], [r * 1.7, r * 0.8], n=5, steps=2, amp=0, tint=BLACK)
        p.tube("petal", [a, b], [r, r * 0.8, 0.003], n=6, steps=5, amp=0, tint=tint, tip=tip)

    def cable(p, q, r, steps=14, every=3, bead=False):
        """Ribbed, black, and torn off at the end. With beads there is still current in it."""
        p.tube("petal", q, [r * 1.05, r, r * 0.85], n=6, steps=steps, amp=0, tint=STEEL, tip=IRON)
        path = M.spline(q, steps)
        for i in range(1, steps, every):
            p.blob("petal", r * 1.32, path[i], (1, 1, 0.9), amp=0, sub=1, tint=GLOW if bead else IRON)
        for k in (-1, 0, 1):
            d = (path[-1] - path[-2]).normalized()
            p.tube("petal", [path[-1], path[-1] + d * 0.05 + V(k * 0.035, 0)], [r * 0.30, 0.003], n=4, steps=2, amp=0, tint=GLOW)

    def lens(p, at, r, turned=0.0, lid=True):
        """An eye put in where there was one before: a turned ring, screws, a light with a slit, and half a lid of iron over it."""
        x, y, z = at
        turn(p, "petal", [(r * 1.62, -r * 0.7), (r * 1.58, r * 0.05), (r * 1.36, r * 0.26), (r * 1.12, r * 0.20), (r * 1.00, -r * 0.1)], at, n=14, tint=IRON, tip=STEEL)
        p.blob("petal", r * 1.02, at, (1, 1, 0.60), amp=0, sub=2, tint=GLOW, tip=LAMP)
        p.blob("petal", r, (x, y, z + r * 0.33), (0.22, 0.80, 0.42), amp=0, sub=1, tint=(0, 0, 0), rot=(0, 0, turned))
        p.blob("petal", r * 0.17, (x - r * 0.36, y + r * 0.34, z + r * 0.56), amp=0, sub=1, tint=(1.0, 0.97, 0.94))
        for i in range(3):
            p.blob("petal", r * 0.17, (x + r * 1.34 * math.cos(turned + 0.4 + TAU * i / 3), y + r * 1.34 * math.sin(turned + 0.4 + TAU * i / 3), z + r * 0.24), amp=0, sub=1, tint=EDGE)
        if lid:
            c, s = math.cos(turned * 0.5 + 0.22), math.sin(turned * 0.5 + 0.22)
            q = [V(x + c * u * r * 1.45 + s * r * w, y + s * u * r * 1.45 - c * r * w, z + r * h) for u, w, h in ((-1, 0.45, 0.30), (0, 0.72, 0.60), (1, 0.45, 0.30))]
            p.tube("petal", q, [r * 0.24, r * 0.46, r * 0.24], n=5, steps=6, amp=0, tint=STEEL, tip=IRON)

    def flesh(p, r, at, scale=(1, 1, 0.7), seed=0.0, tint=SKIN, tip=None, sub=3):
        """Skin that died some time ago."""
        p.blob("petal", r * 1.12, V(*at) - V(0, 0, r * 0.45), (scale[0], scale[1], scale[2] * 0.6), amp=0.10, freq=2, sub=2, seed=seed, tint=BLACK)
        p.blob("petal", r, at, scale, amp=0.26, freq=2.8, sub=sub, seed=seed, tint=tint, tip=tip or tint)

    def vein(p, q, r=0.016, tint=BLOOD, tip=MEAT):
        p.tube("petal", q, [r * 0.6, r, r * 0.8, 0.003], n=5, steps=9, amp=0.35, tint=tint, tip=tip)

    def staples(p, q, w=0.055):
        """What holds skin and metal together."""
        path = M.spline(q, 24)
        p.tube("petal", q, [0.006, 0.018, 0.006], n=5, steps=10, amp=0.3, tint=BLOOD)
        for i in range(3, 24, 6):
            d = (path[i + 1] - path[i - 1]).normalized()
            s = V(d.y, -d.x)
            p.tube("petal", [path[i] - s * w, path[i] + V(0, 0, 0.022), path[i] + s * w], [0.012, 0.014, 0.012], n=5, steps=4, amp=0, tint=EDGE)

    def saw(a, b, n, deep, lean=0.5):
        """Teeth from a to b, pointing to the right of the way."""
        a, b = Vector(a), Vector(b)
        d = (b - a) / n
        s = Vector((d.y, -d.x)).normalized()
        return [tuple(q) for i in range(n) for q in (a + d * i, a + d * (i + lean) + s * deep * (1.0 if i % 2 else 0.70))]

    around = lambda r, a, z=0.0: V(r * math.cos(a), r * math.sin(a), z)

    # The waves.
    p = Part()                                                      # wire moth: what is left of one, all blades, and it still comes at you
    for k, l in ((-1, 0.90), (1, 1.06)):
        o = [(k * 0.03, 0.26), (k * 0.03, -0.04)] + saw((k * 0.12, -0.12), (k * 0.52 * l, -0.50 * l), 4, 0.075 * k) + [(k * 0.68 * l, -0.52 * l), (k * 0.55 * l, -0.12), (k * 0.30, 0.14)]
        plate(p, o, z=0.0, edge=0.034)
        vein(p, [V(k * 0.06, 0.12, 0.04), V(k * 0.24, -0.02, 0.045), V(k * 0.36 * l, -0.20, 0.04), V(k * 0.54 * l, -0.38, 0.035)], 0.013, GLOW, EMBER)
        sting(p, [V(k * 0.05, 0.20, 0.03), V(k * 0.14, 0.36, 0.05), V(k * 0.13, 0.52, 0.04), V(k * 0.03, 0.70 * l)], 0.034)
    flesh(p, 0.115, (0.01, -0.02, 0.06), (0.95, 2.3, 0.8), 1)
    staples(p, [V(-0.02, -0.20, 0.15), V(0.03, -0.10, 0.16), V(-0.01, 0.02, 0.16)], 0.05)
    lens(p, (0, 0.17, 0.13), 0.092)
    cable(p, [V(0, -0.24, 0.02), V(0.07, -0.42), V(-0.05, -0.56), V(0.04, -0.70)], 0.034)
    shot("filing", p)

    p = Part()                                                      # suture: a hand of curved needles that sews flesh shut, whoever's it is
    flesh(p, 0.190, (0, -0.12, 0.02), (1, 1.1, 0.75), 2)
    for i, (x, top) in enumerate(((-1.0, 0.44), (-0.45, 0.66), (0.10, 0.54), (0.52, 0.72), (1.05, 0.40))):
        sting(p, [V(x * 0.12, -0.04, 0.03), V(x * 0.36, 0.14, 0.06), V(x * 0.38, top * 0.66, 0.04), V(x * 0.10, top)], 0.040, steps=10)
    lens(p, (0.03, -0.10, 0.165), 0.090, 0.3)
    staples(p, [V(-0.14, -0.22, 0.11), V(-0.03, -0.265, 0.12), V(0.12, -0.22, 0.10)], 0.045)
    for x, w in ((-0.11, 0.62), (0.02, 0.86), (0.12, 0.70)):
        cable(p, [V(x, -0.26), V(x * 2.2 + 0.05, -0.42, 0.02), V(x * 0.6 - 0.05, -0.56), V(x * 2.0, -w)], 0.032, bead=x == 0.02)
    shot("stitch", p)

    p = Part()                                                      # node: a mine. Skin has grown over half of it
    plate(p, ngon(14, 0.34), z=0.0, edge=0.05)
    for i in range(11):
        a, l = TAU * i / 11, (0.70, 0.52, 0.62, 0.48)[i % 4]
        sting(p, [around(0.26, a, 0.0), around(0.38, a + 0.03, 0.03), around(0.48, a + 0.08, 0.02), around(l, a + 0.18, -0.02)], 0.044, steps=5)
    flesh(p, 0.225, (-0.12, -0.10, 0.03), (1.15, 1.0, 0.62), 4)
    vein(p, [V(-0.30, -0.12, 0.13), V(-0.18, -0.22, 0.17), V(-0.02, -0.24, 0.13), V(0.10, -0.22, 0.06)])
    staples(p, [V(-0.24, 0.10, 0.09), V(-0.04, 0.045, 0.13), V(0.08, -0.16, 0.10)], 0.05)
    lens(p, (0.06, 0.06, 0.13), 0.135, 0.5)
    shot("pulse", p)

    p = Part()                                                      # hauler: a ram with tusks. Meat bulges between its ribs
    plate(p, [(-0.20, -0.44), (0.16, -0.46), (0.30, -0.30), (0.34, 0.10), (0.22, 0.34), (-0.20, 0.32), (-0.35, 0.08), (-0.31, -0.32)], z=-0.02, edge=0.045)
    flesh(p, 0.225, (0, -0.12, 0.03), (0.98, 1.25, 0.60), 5, MEAT, (0.62, 0.06, 0.06))
    for i, y in enumerate((-0.33, -0.19, -0.05)):                   # ribs of iron, lit from inside
        p.tube("petal", [V(-0.27, y - 0.03, 0.04), V(-0.12, y + 0.02, 0.185), V(0.12, y + 0.03, 0.185), V(0.27, y - 0.02, 0.04)], [0.030, 0.036, 0.030], n=6, steps=9, amp=0, tint=IRON, tip=STEEL)
        p.tube("petal", [V(-0.19, y + 0.075, 0.12), V(0, y + 0.10, 0.175), V(0.19, y + 0.08, 0.12)], [0.006, 0.024, 0.006], n=5, steps=7, amp=0.2, tint=LAMP)
    for k, l in ((-1, 0.70), (1, 0.60)):
        q = [V(k * 0.20, 0.14, 0.02), V(k * 0.40, 0.26, 0.05), V(k * 0.38, 0.48, 0.03), V(k * 0.15, l)]
        p.tube("petal", [v - V(0, 0, 0.07) for v in q], [0.10, 0.09, 0.07, 0.02], n=5, steps=9, amp=0, tint=BLACK)
        p.tube("petal", q, [0.070, 0.062, 0.042, 0.004], n=7, steps=11, amp=0.04, tint=STEEL, tip=LAMP)
        for y in (-0.30, -0.12, 0.06):
            sting(p, [V(k * 0.30, y), V(k * 0.40, y + 0.01, 0.02), V(k * 0.47, y - 0.03), V(k * 0.52, y - 0.12)], 0.032, n=5, steps=5)
    for x, y, r in ((-0.09, 0.17, 0.070), (0.08, 0.20, 0.052), (0.02, 0.06, 0.036)):
        lens(p, (x, y, 0.12), r, x * 5, lid=r > 0.05)
    for i in range(4):
        x = (i - 1.5) * 0.085
        needle(p, V(x, 0.30, 0.02), V(x * 0.9, 0.46 - 0.05 * (i % 2), 0.02), 0.030, TUSK, (1.0, 0.95, 0.80))
    cable(p, [V(-0.10, -0.42), V(-0.20, -0.56), V(-0.08, -0.72)], 0.036)
    shot("slug", p)

    p = Part()                                                      # emitter: its fan, broken, and used as a saw
    o = []
    for i in range(9):
        a, r = TAU * i / 9, (0.70, 0.58, 0.66, 0.50)[i % 4]
        o += [tuple(around(q, a + b)[:2]) for q, b in ((0.36, 0.00), (0.50, 0.10), (r, 0.42), (0.52, 0.44), (0.39, 0.54))]
    plate(p, o, z=0.0, edge=0.030)
    for i in range(3):
        a = TAU * i / 3
        cable(p, [around(0.12, a, 0.05), around(0.26, a + 0.5, 0.06), around(0.36, a + 1.1, 0.04)], 0.028, steps=8)
        vein(p, [around(0.15, a + 1, 0.08), around(0.24, a + 1.2, 0.06), around(0.33, a + 1.1, 0.04), around(0.42, a + 1.3, 0.03)])
    flesh(p, 0.185, (0.01, -0.01, 0.03), (1, 1, 0.7), 6, SKIN, WELT)
    lens(p, (0, 0, 0.15), 0.108)
    shot("arc", p)

    # The guns, one in each region.
    p = Part()                                                      # Plated Skin: a harpoon, still in the skin it was driven through
    plate(p, [(0, 0.74), (-0.10, 0.44), (-0.27, 0.28), (-0.25, 0.20), (-0.10, 0.27), (-0.07, -0.02), (-0.22, -0.18), (-0.20, -0.25), (-0.06, -0.18), (-0.05, -0.50), (0.05, -0.50), (0.06, -0.12), (0.19, -0.20), (0.22, -0.13), (0.07, 0.03), (0.10, 0.30), (0.23, 0.18), (0.27, 0.25), (0.10, 0.46)], z=0.02, edge=0.026)
    p.tube("petal", [V(0, -0.36, 0.05), V(0.012, 0.0, 0.06), V(-0.01, 0.30, 0.055), V(0, 0.56, 0.05)], [0.010, 0.030, 0.026, 0.006], n=5, steps=9, amp=0.2, tint=GLOW, tip=LAMP)
    flesh(p, 0.150, (0.02, 0.10, 0.04), (1.50, 0.62, 0.62), 7, SKIN, WELT)
    for x, y, l in ((-0.20, 0.10, 0.22), (0.23, 0.12, 0.28), (0.10, 0.04, 0.17), (-0.09, 0.03, 0.20)):       # shreds of it
        p.tube("petal", [V(x, y, 0.03), V(x * 1.25, y - l * 0.5, 0.05), V(x * 1.10, y - l, 0.0)], [0.055, 0.034, 0.004], n=5, steps=6, amp=0.25, tint=WELT, tip=MEAT)
    lens(p, (0.0, 0.10, 0.145), 0.066)
    cable(p, [V(0, -0.48), V(0.07, -0.58), V(-0.04, -0.68), V(0.04, -0.80)], 0.034)
    shot("rivet", p)

    p = Part()                                                      # Red Mains: a tick made of a pump. It is full, and still thirsty
    for i in range(6):
        k, j = 1 if i > 2 else -1, i % 3
        y = 0.06 - 0.15 * j
        sting(p, [V(k * 0.15, y, 0.02), V(k * 0.36, y + 0.12 - 0.08 * j, 0.07), V(k * 0.50, y + 0.05 - 0.10 * j, 0.03), V(k * (0.54 + 0.04 * j), y - 0.16 - 0.05 * j, -0.03)], 0.034, steps=8)
    p.blob("petal", 0.300, V(0, -0.18, -0.12), (1.02, 1.15, 0.4), amp=0.05, sub=2, tint=BLACK)
    p.blob("petal", 0.265, V(0, -0.18, 0.02), (1.0, 1.16, 0.72), amp=0.10, freq=2.2, sub=3, tint=(0.55, 0.55, 0.55), tip=(0.95, 0.95, 0.95))
    for k in (-0.75, 0.0, 0.75):                                    # hoops that hold it in
        p.tube("petal", [V(k * 0.12, 0.10, 0.10), V(k * 0.27, -0.10, 0.20 - 0.06 * abs(k)), V(k * 0.26, -0.30, 0.17 - 0.05 * abs(k)), V(k * 0.08, -0.48, 0.03)], [0.020, 0.028, 0.026, 0.018], n=5, steps=10, amp=0, tint=IRON, tip=STEEL)
    p.tube("petal", [V(-0.265, -0.20, 0.03), V(-0.13, -0.20, 0.17), V(0.0, -0.20, 0.215), V(0.13, -0.20, 0.17), V(0.265, -0.20, 0.03)], [0.030] * 2, n=5, steps=10, amp=0, tint=IRON)
    flesh(p, 0.150, (0, 0.17, 0.04), (1.05, 0.95, 0.75), 8, SKIN, WELT)
    for k in (-1, 1):
        lens(p, (k * 0.075, 0.17, 0.140), 0.052, k * 0.7, lid=False)
        sting(p, [V(k * 0.10, 0.24, 0.03), V(k * 0.19, 0.34, 0.05), V(k * 0.17, 0.46, 0.03), V(k * 0.06, 0.54)], 0.034)
    needle(p, V(0, 0.26, 0.05), V(0, 0.82, 0.03), 0.032)
    shot("coolant", p)

    p = Part()                                                      # Cradles: a maggot with a drill for a mouth
    q = [V(0, 0.30, 0.02), V(-0.07, 0.12, 0.03), V(0.06, -0.14, 0.03), V(-0.04, -0.40, 0.02), V(0.06, -0.62)]
    path = M.spline(q, 7)
    for i in range(7):
        r = 0.185 - 0.016 * i
        p.blob("petal", r * 1.22, path[i] - V(0, 0, 0.12), (1, 0.8, 0.4), amp=0, sub=1, tint=BLACK)
        p.blob("petal", r, path[i], (1, 0.70, 0.85), amp=0.14, freq=3, seed=i, sub=2, tint=SKIN, tip=(0.62, 0.52, 0.44))
        if i < 6:
            c, d = (path[i] + path[i + 1]) / 2, (path[i + 1] - path[i]).normalized()
            s = V(d.y, -d.x)
            p.tube("petal", [c + s * r * 0.98 * math.cos(b) + V(0, 0, r * 0.90 * math.sin(b)) for b in (0.0, PI / 4, PI / 2, 3 * PI / 4, PI)], [0.022, 0.030, 0.030, 0.030, 0.022], n=5, steps=8, amp=0, tint=GLOW if i % 2 else IRON)
            for k in (-1, 1):
                b = c + s * k * r * 0.86
                sting(p, [b, b + s * k * 0.10 - d * 0.02 + V(0, 0, 0.04), b + s * k * 0.17, b + s * k * 0.19 + d * 0.11], 0.024, n=5, steps=5)
    turn(p, "petal", [(0.160, 0.0), (0.150, 0.10), (0.115, 0.13), (0.090, 0.05)], (0, 0.33, 0.02), n=14, tint=IRON, tip=STEEL)
    lens(p, (0.0, 0.31, 0.135), 0.090, lid=False)
    for k, l in ((-1, 0.70), (1, 0.64)):
        sting(p, [V(k * 0.10, 0.40, 0.02), V(k * 0.24, 0.48, 0.04), V(k * 0.20, 0.60, 0.03), V(k * 0.03, l)], 0.042)
    needle(p, V(0, 0.42, 0.02), V(0, 0.62, 0.02), 0.045, STEEL, LAMP)
    shot("larva", p)

    p = Part()                                                      # Bone Works: a jaw that fell into the melt, and came out of it
    plate(p, [(0.02, 0.56), (-0.13, 0.36), (-0.32, 0.30), (-0.28, 0.06), (-0.40, -0.14), (-0.20, -0.24), (-0.16, -0.50), (0.02, -0.36), (0.20, -0.46), (0.24, -0.20), (0.40, -0.06), (0.28, 0.10), (0.30, 0.34), (0.14, 0.34)], face=(0.065, 0.045, 0.040), z=0.0, edge=0.055)
    for q in (((-0.18, 0.24), (-0.04, 0.10), (-0.10, -0.08), (0.04, -0.28)), ((0.22, 0.22), (0.10, 0.06), (-0.06, 0.02), (-0.24, -0.10)), ((0.10, 0.04), (0.18, -0.10), (0.12, -0.22), (0.16, -0.34))):
        p.tube("petal", [V(x, y, 0.035) for x, y in q], [0.008, 0.032, 0.022, 0.006], n=5, steps=10, amp=0.4, freq=3, tint=LAMP, tip=GLOW)
    for i, (x, l) in enumerate(((-0.24, 0.24), (-0.12, 0.34), (0.0, 0.22), (0.12, 0.38), (0.24, 0.27))):      # its teeth lead
        b = V(x, 0.34 - abs(x) * 0.35, 0.04)
        hook = [b, b + V(x * 0.20, l * 0.4, 0.03), b + V(x * 0.10, l * 0.75, 0.02), b + V(-x * 0.25, l)]
        p.tube("petal", [v - V(0, 0, 0.06) for v in hook], [0.075, 0.066, 0.045, 0.012], n=5, steps=6, amp=0, tint=BLACK)
        p.tube("petal", hook, [0.055, 0.050, 0.032, 0.004], n=6, steps=8, amp=0.06, tint=TUSK, tip=(1.0, 0.95, 0.80))
    for k in (-1, 1):
        sting(p, [V(k * 0.26, -0.04, 0.02), V(k * 0.42, 0.02, 0.05), V(k * 0.54, -0.06, 0.02), V(k * 0.60, -0.24)], 0.044)
    lens(p, (-0.02, 0.10, 0.075), 0.092, 0.3)
    shot("slag", p)

    p = Part()                                                      # Quiet Mind: a brain in a clamp, with its nerves out
    for i in range(7):
        a, l = TAU * i / 7, (0.72, 0.54, 0.64)[i % 3]
        sting(p, [around(0.14, a), around(0.32, a + 0.18, 0.03), around(0.48, a - 0.08, 0.02), around(l, a + 0.22, -0.02)], 0.044, steps=11)
    flesh(p, 0.260, (0, 0, 0.0), (1, 1.06, 0.72), 9, (0.30, 0.17, 0.33), (0.46, 0.29, 0.46))
    for i in range(6):                                              # its folds
        a = TAU * i / 6
        p.tube("petal", [around(0.05, a, 0.185), around(0.14, a + 0.5, 0.18), around(0.20, a - 0.05, 0.135), around(0.26, a + 0.25, 0.05)], [0.036, 0.044, 0.040, 0.020], n=6, steps=10, amp=0.16, freq=3, tint=(0.52, 0.32, 0.50), tip=(0.28, 0.15, 0.32))
    for a in (0.5, 2.6, 4.7):                                       # the clamp
        p.tube("petal", [around(0.33, a, -0.02), around(0.29, a, 0.14), around(0.15, a, 0.225), around(0.10, a, 0.19)], [0.038, 0.042, 0.034, 0.010], n=5, steps=7, amp=0, tint=IRON, tip=STEEL)
    lens(p, (0.0, 0.0, 0.200), 0.095, 0.8)
    shot("glyph", p)

    p = Part()                                                      # Engine Heart: a piece of its gear with the muscle still on it
    arc = lambda r, bs: [(r * math.cos(PI / 2 + b), r * math.sin(PI / 2 + b) - 0.40) for b in bs]
    o = []
    for i, r in enumerate((0.90, 1.02, 0.84, 1.00, 0.88)):
        b = 0.86 - 0.40 * i
        o += arc(0.68, (b,)) + arc(r, (b - 0.26,)) + arc(0.70, (b - 0.30,))
    plate(p, o + arc(0.40, (-0.88, -0.50, -0.10, 0.30, 0.70)), face=(0.20, 0.115, 0.030), z=0.0, edge=0.036)
    p.tube("petal", [V(-0.36, -0.04, 0.05), V(-0.14, 0.13, 0.12), V(0.12, 0.14, 0.12), V(0.35, -0.02, 0.05)], [0.050, 0.095, 0.080, 0.030], n=8, steps=12, amp=0.24, freq=2.6, tint=MEAT, tip=(0.66, 0.05, 0.05))
    for x in (-0.24, -0.04, 0.17, 0.30):
        p.tube("petal", [V(x, 0.06, 0.04), V(x * 1.1 + 0.03, -0.12, 0.05), V(x * 0.9, -0.28 - 0.08 * (x > 0), 0.0)], [0.050, 0.030, 0.004], n=5, steps=7, amp=0.25, tint=MEAT, tip=BLOOD)
    lens(p, (-0.02, 0.10, 0.185), 0.090, 0.2)
    shot("tooth", p)

    # The wardens of the six regions.
    p = Part()                                                      # Plate Warden: one of its shields that has learned to crawl
    for i in range(8):
        k, j = 1 if i > 3 else -1, i % 4
        y = 0.24 - 0.19 * j
        sting(p, [V(k * 0.18, y, 0.0), V(k * 0.38, y + 0.08, 0.05), V(k * 0.50, y + 0.02, 0.02), V(k * (0.55 + 0.02 * (j % 2)), y - 0.16, -0.03)], 0.034, steps=7)
    plate(p, [(-0.13, -0.50), (0.15, -0.46), (0.20, -0.28), (0.33, 0.14), (0.27, 0.42), (0.10, 0.36), (0.0, 0.48), (-0.12, 0.36), (-0.28, 0.44), (-0.34, 0.16), (-0.20, -0.30)], z=0.03, edge=0.042)
    flesh(p, 0.150, (0.10, -0.20, 0.05), (0.78, 1.25, 0.5), 11)
    staples(p, [V(0.0, -0.36, 0.07), V(0.0, -0.18, 0.085), V(0.09, -0.01, 0.075)], 0.045)
    p.tube("petal", [V(0, -0.16, 0.05), V(0, 0.02, 0.095), V(0, 0.14, 0.095), V(0, 0.32, 0.05)], [0.020, 0.105, 0.105, 0.020], n=8, steps=10, amp=0, tint=LAMP)
    p.tube("petal", [V(0, -0.10, 0.12), V(0, 0.08, 0.185), V(0, 0.26, 0.12)], [0.006, 0.030, 0.006], n=5, steps=6, amp=0, tint=(0, 0, 0))
    for k in (-1, 1):
        p.tube("petal", [V(k * 0.02, -0.20, 0.09), V(k * 0.115, 0.0, 0.12), V(k * 0.115, 0.16, 0.12), V(k * 0.02, 0.37, 0.09)], [0.026, 0.040, 0.040, 0.022], n=5, steps=8, amp=0, tint=STEEL, tip=IRON)
    shot("lens_skin", p)

    p = Part()                                                      # Valve Warden: its wheel, with thorns on it for whoever wants to turn it off
    for i in range(12):
        a, l = TAU * i / 12, (0.72, 0.60, 0.66)[i % 3]
        sting(p, [around(0.44, a, 0.0), around(0.53, a + 0.04, 0.03), around(0.59, a + 0.12, 0.02), around(l, a + 0.28, -0.02)], 0.040, n=5, steps=5)
    p.tube("petal", [around(0.43, TAU * i / 14, -0.08) for i in range(16)], [0.105] * 16, n=6, steps=30, amp=0, tint=BLACK)
    p.tube("petal", [around(0.43, TAU * i / 14, 0.02) for i in range(16)], [0.066] * 16, n=7, steps=36, amp=0.05, tint=(0.24, 0.085, 0.060))
    p.tube("petal", [around(0.375, TAU * i / 14, 0.045) for i in range(16)], [0.022] * 16, n=5, steps=30, amp=0, tint=GLOW)
    for i in range(4):
        a = TAU * i / 4 + 0.3
        vein(p, [around(0.10, a, 0.04), around(0.20, a + 0.24, 0.06), around(0.30, a - 0.06, 0.05), around(0.42, a + 0.10, 0.07)], 0.060, MEAT, BLOOD)
    cable(p, [around(0.40, 0.9, 0.09), around(0.46, 1.5, 0.10), around(0.36, 2.1, 0.10), around(0.45, 2.6, 0.08)], 0.034)
    flesh(p, 0.185, (0, 0, 0.0), (1, 1, 0.75), 12, WELT, SKIN)
    lens(p, (0, 0, 0.135), 0.112, 0.4)
    shot("lens_mains", p)

    p = Part()                                                      # Cradle Warden: a hand, and it wants to hold something
    flesh(p, 0.185, (0, -0.14, 0.02), (1.10, 1.0, 0.66), 13)
    for i, (x, l) in enumerate(((-1.25, 0.34), (-0.62, 0.64), (-0.08, 0.74), (0.48, 0.66), (1.15, 0.44))):
        q = [V(x * 0.13, -0.06, 0.03), V(x * 0.30, 0.14, 0.07), V(x * 0.37, l * 0.60, 0.06), V(x * 0.22, l, 0.0)]
        p.tube("petal", [v - V(0, 0, 0.07) for v in q], [0.075, 0.068, 0.055, 0.02], n=5, steps=8, amp=0, tint=BLACK)
        p.tube("petal", q[:3], [0.050, 0.044, 0.036], n=6, steps=8, amp=0, tint=EMBER, tip=GLOW)
        sting(p, [q[2] - V(0, 0.02), q[2] * 0.6 + q[3] * 0.4 + V(x * 0.03, 0), q[2] * 0.3 + q[3] * 0.7 + V(x * 0.01, 0), q[3]], 0.040, n=5, steps=5)
        for c in q[1:3]:
            p.blob("petal", 0.056, c + V(0, 0, 0.02), amp=0, sub=1, tint=STEEL)
    lens(p, (0.0, -0.12, 0.150), 0.098, 0.2)
    staples(p, [V(-0.15, -0.24, 0.10), V(-0.02, -0.285, 0.115), V(0.13, -0.25, 0.10)], 0.042)
    for x, w in ((-0.08, 0.66), (0.05, 0.80), (0.13, 0.60)):
        cable(p, [V(x, -0.28), V(x * 1.8 + 0.04, -0.42), V(x * 0.8 - 0.04, -0.54), V(x * 1.6, -w)], 0.034, bead=x == 0.05)
    shot("lens_cradle", p)

    p = Part()                                                      # Bone Warden: two jaws on one hub. It spins, and it bites with both
    for k in (0, 1):
        a = PI * k
        q = [around(0.05, a), around(0.28, a + 0.06, 0.03), around(0.50, a + 0.40, 0.03), around(0.72 - 0.06 * k, a + 0.94)]
        p.tube("petal", [v - V(0, 0, 0.10) for v in q], [0.15, 0.17, 0.14, 0.05], n=6, steps=10, amp=0, tint=BLACK)
        p.tube("petal", q, [0.100, 0.112, 0.082, 0.005], n=8, steps=14, amp=0.10, freq=2.4, tint=(0.62, 0.46, 0.28), tip=(1.0, 0.93, 0.76))
        path = M.spline(q, 24)
        for j in range(6):
            c, d = path[5 + 3 * j], (path[6 + 3 * j] - path[4 + 3 * j]).normalized()
            s = V(-d.y, d.x)
            sting(p, [c + s * 0.06, c + s * 0.13 + V(0, 0, 0.02), c + s * 0.18 + d * 0.02, c + s * (0.25 - 0.02 * (j % 2)) + d * 0.07], 0.032, n=5, steps=4)
        plate(p, [(0.10, -0.07), (0.34, -0.12), (0.42, -0.02), (0.30, 0.06), (0.12, 0.06)], z=0.105, edge=0.020, rot=(0, 0, a + 0.10))
        vein(p, [around(0.12, a + 1.2, 0.05), around(0.22, a + 0.8, 0.10), around(0.34, a + 0.55, 0.12), around(0.46, a + 0.62, 0.09)], 0.022)
    flesh(p, 0.165, (0, 0, 0.03), (1, 1, 0.75), 14, MEAT, WELT)
    lens(p, (0, 0, 0.150), 0.105, 0.5)
    shot("lens_works", p)

    p = Part()                                                      # Mind Warden: three of its threads, and each of them has seen you
    for i, (x, top, r) in enumerate(((-0.33, 0.30, 0.080), (0.31, 0.38, 0.072), (-0.02, 0.60, 0.092))):
        q = [V(x * 0.15, -0.34, 0.02), V(x * 0.7 + 0.09, -0.12, 0.04), V(x * 1.1 - 0.06, top * 0.45, 0.03), V(x, top, 0.02)]
        p.tube("petal", [v - V(0, 0, 0.07) for v in q], [0.075, 0.07, 0.065], n=5, steps=12, amp=0, tint=BLACK)
        cable(p, q, 0.040, steps=15, bead=True)
        path = M.spline(q, 20)
        for j in range(3):
            c, s = path[5 + 4 * j], 1 if (i + j) % 2 else -1
            sting(p, [c, c + V(s * 0.07, 0.0, 0.02), c + V(s * 0.12, -0.03), c + V(s * 0.15, -0.11)], 0.026, n=5, steps=4)
        for b in (-0.5, 0.5):
            sting(p, [q[3] + V(b * r, r), q[3] + V(b * r * 2.4, r * 1.6), q[3] + V(b * r * 2.0, r * 2.4), q[3] + V(b * r * 0.5, r * 3.0)], 0.024, n=5, steps=5)
        lens(p, (x, top, 0.08), r, x)
    flesh(p, 0.175, (0, -0.38, 0.03), (1, 1.05, 0.75), 15, (0.30, 0.17, 0.33), (0.48, 0.30, 0.48))
    for a in (0.4, 1.7, 2.9, 4.2, 5.3):
        p.tube("petal", [around(0.03, a, 0.155) + V(0, -0.38), around(0.10, a + 0.6, 0.15) + V(0, -0.38), around(0.17, a, 0.05) + V(0, -0.38)], [0.030, 0.036, 0.016], n=5, steps=7, amp=0.2, tint=(0.54, 0.34, 0.52), tip=(0.28, 0.15, 0.32))
    for x in (-0.09, 0.09):
        sting(p, [V(x, -0.48), V(x * 2.2, -0.56), V(x * 1.8, -0.64), V(x * 2.4, -0.76)], 0.032)
    shot("lens_mind", p)

    p = Part()                                                      # Engine Warden: a saw round a heart that it does not let go
    o = []
    for i in range(13):
        a = TAU * i / 13
        o += [tuple(around(q, a + b)[:2]) for q, b in ((0.46, 0.0), ((0.70, 0.60, 0.66)[i % 3], 0.30), (0.48, 0.36))]
    plate(p, o, face=(0.17, 0.10, 0.030), z=-0.02, edge=0.034)
    for i in range(3):                                              # pistons, driven into it
        a = TAU * i / 3 + 0.5
        rod(p, "petal", around(0.24, a, 0.09), around(0.47, a, 0.03), 0.062, 7, tint=IRON)
        rod(p, "petal", around(0.12, a, 0.13), around(0.30, a, 0.08), 0.034, 6, tint=EDGE)
        p.blob("petal", 0.040, around(0.40, a + 1.05, 0.03), amp=0, sub=1, tint=GLOW)
        vein(p, [around(0.18, a + 0.5, 0.12), around(0.28, a + 0.8, 0.07), around(0.36, a + 0.55, 0.04), around(0.45, a + 0.75, 0.03)], 0.026)
    flesh(p, 0.235, (0, 0, 0.04), (1, 1.04, 0.70), 16, MEAT, (0.70, 0.06, 0.05))
    lens(p, (0.01, 0.0, 0.190), 0.110, 0.6)
    shot("lens_engine", p)

    p = Part()                                                      # satellite: four scalpels round a lens
    for i, l in enumerate((0.74, 0.60, 0.70, 0.56)):
        a = TAU * (i + 0.5) / 4
        plate(p, [(0.14, -0.05), (0.34, -0.12), (l - 0.10, -0.10), (l, 0.10), (0.42, 0.03), (0.30, 0.07), (0.14, 0.06)], z=0.0, edge=0.026, rot=(0, 0, a))
        sting(p, [around(0.20, a + 0.78, 0.0), around(0.30, a + 0.82, 0.03), around(0.37, a + 0.94, 0.02), around(0.43, a + 1.16)], 0.032, n=5, steps=5)
    flesh(p, 0.200, (0.0, 0.0, 0.01), (1, 1, 0.66), 17, SKIN, WELT)
    vein(p, [around(0.10, 0.2, 0.13), around(0.18, 0.7, 0.12), around(0.21, 1.3, 0.09), around(0.30, 1.6, 0.03)])
    lens(p, (0, 0, 0.130), 0.112, 0.5)
    shot("mote", p)

    # What is left are the bosses.
    p = Part()                                                      # Unblinking: one of its eyes, torn out, lashes and all
    for i in range(9):                                              # it cannot shut them any more
        k = 1 if i > 4 else -1
        a = PI / 2 + (i - 4) * 0.40
        l = 0.70 - 0.05 * (i % 2)
        sting(p, [around(0.24, a, 0.0), around(0.38, a + 0.02 * k, 0.05), around(0.50, a - 0.03 * k, 0.03), around(l, a - 0.12 * k, -0.02)], 0.032, n=5, steps=6)
    p.blob("petal", 0.33, V(0, 0, -0.14), (1, 1, 0.35), amp=0, sub=2, tint=BLACK)
    p.blob("petal", 0.270, V(0, 0, 0.0), (1, 1, 0.72), amp=0.03, sub=3, tint=(0.80, 0.70, 0.62), tip=(0.95, 0.88, 0.80))
    for i in range(8):
        a = TAU * i / 8 + 0.2
        vein(p, [around(0.27, a, 0.02), around(0.225, a + 0.16, 0.11), around(0.19, a - 0.06, 0.145), around(0.145, a + 0.10, 0.170)], 0.015)
    p.blob("petal", 0.150, V(0, 0.02, 0.115), (1, 1, 0.62), amp=0, sub=2, tint=GLOW, tip=LAMP)
    p.blob("petal", 0.150, V(0, 0.02, 0.165), (0.22, 0.86, 0.40), amp=0, sub=1, tint=(0, 0, 0))
    p.blob("petal", 0.026, V(-0.055, 0.08, 0.20), amp=0, sub=1, tint=(1.0, 0.97, 0.94))
    for k in (-1, 1):                                               # the clamp that holds the lids open
        p.tube("petal", [V(k * 0.10, -0.27, 0.06), V(k * 0.25, -0.13, 0.13), V(k * 0.27, 0.08, 0.12), V(k * 0.16, 0.24, 0.07)], [0.030, 0.044, 0.040, 0.012], n=5, steps=9, amp=0, tint=IRON, tip=STEEL)
    cable(p, [V(0, -0.26, 0.0), V(0.08, -0.42), V(-0.06, -0.58), V(0.05, -0.78)], 0.050, bead=True)
    vein(p, [V(-0.05, -0.24, 0.0), V(-0.10, -0.40), V(0.03, -0.54), V(-0.10, -0.70)], 0.028)
    shot("glance", p)

    p = Part()                                                      # Siphon: a syringe with something in it, and the needle first
    plate(p, [(-0.16, -0.30), (0.16, -0.30), (0.18, 0.20), (0.07, 0.34), (-0.07, 0.34), (-0.18, 0.20)], z=-0.03, edge=0.03)
    p.tube("petal", [V(0, -0.28, 0.04), V(0, -0.02, 0.05), V(0, 0.24, 0.04)], [0.125, 0.135, 0.075], n=10, steps=10, amp=0.05, tint=(0.95, 0.03, 0.02), tip=(1.0, 0.12, 0.05))
    for y in (-0.24, -0.09, 0.06):
        p.tube("petal", [V(-0.165, y, 0.02), V(-0.09, y, 0.150), V(0.09, y, 0.150), V(0.165, y, 0.02)], [0.022, 0.026, 0.022], n=5, steps=8, amp=0, tint=STEEL, tip=EDGE)
    lens(p, (0.0, -0.01, 0.170), 0.062, lid=False)
    needle(p, V(0, 0.28, 0.02), V(0.0, 0.84, 0.0), 0.042, STEEL, LAMP)
    for k, l in ((-1, 0.52), (1, 0.60)):
        sting(p, [V(k * 0.12, 0.18, 0.02), V(k * 0.28, 0.28, 0.05), V(k * 0.28, 0.42, 0.03), V(k * 0.10, l)], 0.036)
        sting(p, [V(k * 0.10, -0.34, 0.02), V(k * 0.26, -0.34, 0.04), V(k * 0.36, -0.42, 0.02), V(k * 0.38, -0.58)], 0.038)
    rod(p, "petal", V(0, -0.30, 0.02), V(0, -0.56, 0.02), 0.045, 7, tint=STEEL)
    p.blob("petal", 0.085, V(0, -0.58, 0.02), (1.5, 0.5, 0.8), amp=0, sub=2, tint=IRON)
    cable(p, [V(0.10, -0.24, 0.05), V(0.28, -0.20, 0.06), V(0.30, -0.02, 0.05), V(0.14, 0.12, 0.08)], 0.028, steps=9)
    shot("dose", p)

    p = Part()                                                      # Midwife: her forceps. There are teeth in them
    for k, l in ((-1, 0.72), (1, 0.66)):
        q = [V(k * 0.04, -0.20, 0.02), V(k * 0.36, 0.02, 0.05), V(k * 0.38, 0.38, 0.04), V(k * 0.08, l)]
        p.tube("petal", [v - V(0, 0, 0.09) for v in q], [0.12, 0.13, 0.11, 0.04], n=5, steps=10, amp=0, tint=BLACK)
        p.tube("petal", q, [0.078, 0.086, 0.066, 0.005], n=7, steps=14, amp=0, tint=EMBER, tip=LAMP)
        path = M.spline(q, 24)
        for j in range(6):
            c, d = path[6 + 3 * j], (path[7 + 3 * j] - path[5 + 3 * j]).normalized()
            s = V(-d.y, d.x) * (1 if k > 0 else -1)
            sting(p, [c + s * 0.04, c + s * 0.10 + V(0, 0, 0.02), c + s * 0.15, c + s * (0.24 - 0.05 * (j % 2)) + d * 0.03], 0.034, n=5, steps=4)
        p.tube("petal", [path[3] + V(0, 0, 0.07), path[9] + V(k * 0.03, 0, 0.07), path[15] + V(k * 0.02, 0, 0.06)], [0.016, 0.044, 0.010], n=5, steps=9, amp=0.2, tint=IRON)
        q = [V(k * 0.06, -0.26, 0.02), V(k * 0.20, -0.40, 0.03), V(k * 0.12, -0.54), V(k * 0.24, -0.72)]
        cable(p, q, 0.044, bead=k > 0)
    for y, w in ((0.02, 0.26), (0.13, 0.30)):                       # what hangs between them
        p.tube("petal", [V(-w, y + 0.06, 0.03), V(-0.05, y - 0.05, 0.05), V(w, y + 0.03, 0.03)], [0.036, 0.012, 0.030], n=5, steps=10, amp=0.3, tint=MEAT, tip=BLOOD)
    flesh(p, 0.170, (0, -0.20, 0.03), (1.05, 1.0, 0.70), 18)
    lens(p, (0, -0.19, 0.155), 0.098, 0.3)
    shot("clamp", p)

    p = Part()                                                      # Millwheel: a wheel of bone and iron with a furnace for a mouth
    for i in range(9):
        a, l = TAU * i / 9, (0.74, 0.60, 0.68)[i % 3]
        q = [around(0.32, a, 0.0), around(0.44, a + 0.03, 0.04), around(0.55, a + 0.14, 0.02), around(l, a + 0.36, -0.02)]
        p.tube("petal", [v - V(0, 0, 0.09) for v in q], [0.12, 0.11, 0.08, 0.02], n=5, steps=6, amp=0, tint=BLACK)
        p.tube("petal", q, [0.082, 0.074, 0.050, 0.004], n=6, steps=8, amp=0.06, tint=(0.52, 0.34, 0.18), tip=(1.0, 0.92, 0.72))
    p.blob("petal", 0.300, V(0, 0, -0.06), (1, 1, 0.30), amp=0, sub=2, tint=BLACK)
    p.blob("petal", 0.195, V(0, 0, -0.02), (1, 1, 0.40), amp=0.12, sub=2, tint=GLOW, tip=LAMP)
    p.tube("petal", [around(0.315, TAU * i / 14, 0.03) for i in range(16)], [0.074] * 16, n=6, steps=32, amp=0, tint=IRON)
    for i in range(9):
        a = TAU * i / 9
        p.blob("petal", 0.028, around(0.325, a, 0.105), amp=0, sub=1, tint=EDGE)
        needle(p, around(0.29, a + 0.2, 0.08), around(0.10 + 0.06 * (i % 2), a + 0.42, 0.10), 0.036, STEEL, (1.0, 0.92, 0.72))
    shot("cog", p)

    p = Part()                                                      # Choir: one of its faces. Half of it is iron, and it screams
    for i in range(6):
        x = (i - 2.5) / 2.5
        cable(p, [V(x * 0.20, -0.32, 0.0), V(x * 0.36 + 0.04, -0.46, 0.02), V(x * 0.30 - 0.05, -0.60), V(x * 0.46, -0.78 + 0.12 * abs(x))], 0.030, steps=10, bead=i % 2 == 0)
    p.blob("petal", 0.40, V(0, 0.0, -0.14), (0.86, 1.18, 0.35), amp=0, sub=2, tint=BLACK)
    p.blob("petal", 0.345, V(0, -0.02, 0.0), (0.86, 1.14, 0.60), amp=0.12, freq=2.4, sub=3, seed=3, tint=(0.50, 0.42, 0.52), tip=(0.66, 0.56, 0.60))
    plate(p, [(0.02, -0.42), (0.20, -0.36), (0.33, -0.12), (0.31, 0.16), (0.20, 0.34), (0.13, 0.12), (0.04, 0.04), (0.06, -0.14)], z=0.185, edge=0.028)
    staples(p, [V(0.02, -0.38, 0.17), V(0.03, -0.18, 0.21), V(0.02, 0.0, 0.215)], 0.050)
    p.blob("petal", 0.088, V(-0.150, -0.10, 0.165), (1.0, 1.15, 0.6), amp=0.1, sub=2, tint=(0.0, 0.0, 0.0))        # one socket is empty
    vein(p, [V(-0.15, -0.04, 0.205), V(-0.18, 0.06, 0.205), V(-0.15, 0.15, 0.185), V(-0.19, 0.26, 0.13)], 0.022)
    lens(p, (0.165, -0.10, 0.225), 0.078, 0.4)
    p.blob("petal", 0.150, V(-0.01, 0.23, 0.120), (0.95, 1.25, 0.6), amp=0, sub=2, tint=(0, 0, 0))
    p.blob("petal", 0.080, V(-0.01, 0.24, 0.165), (0.9, 1.3, 0.6), amp=0.1, sub=2, tint=GLOW, tip=LAMP)
    for i in range(10):
        a = TAU * i / 10
        c = V(-0.01 + 0.150 * math.cos(a), 0.23 + 0.195 * math.sin(a), 0.175)
        needle(p, c, V(-0.01, 0.23, 0.215) + (c - V(-0.01, 0.23, 0.175)) * (0.42 + 0.12 * (i % 2)), 0.030, TUSK, (1.0, 0.95, 0.82))
    for k in (-1, 1):
        sting(p, [V(k * 0.22, 0.24, 0.02), V(k * 0.34, 0.34, 0.04), V(k * 0.32, 0.48, 0.02), V(k * 0.16, 0.64)], 0.040)
    shot("word", p)

    p = Part()                                                      # Metronome: its pendulum, ground to an axe, on a spine
    o = [(-0.40, 0.10), (-0.50, 0.32)]
    for i in range(7):
        x = -0.42 + 0.14 * i
        o += [(x, 0.50 - x * x * 0.9), (x + 0.07, (0.70, 0.62)[i % 2] - (x + 0.07) ** 2 * 1.0)]
    o += [(0.52, 0.30), (0.42, 0.08), (0.16, 0.22), (0.0, 0.16), (-0.16, 0.22)]
    plate(p, o, z=-0.01, edge=0.036)
    for i in range(6):
        y = -0.06 - 0.115 * i
        p.blob("petal", 0.074 - 0.006 * i, V(0.012 * (-1) ** i, y, 0.02), (1.25, 0.66, 0.9), amp=0.12, freq=3, sub=2, tint=TUSK if i % 2 else STEEL, tip=EDGE)
        if i < 5:
            p.blob("petal", 0.030, V(0, y - 0.058, 0.05), amp=0, sub=1, tint=LAMP)
            for k in (-1, 1):
                sting(p, [V(k * 0.05, y, 0.0), V(k * 0.17, y + 0.02, 0.03), V(k * 0.24, y - 0.02, 0.01), V(k * (0.29 - 0.02 * i), y - 0.12, -0.02)], 0.026, n=5, steps=5)
    p.blob("petal", 0.225, V(0, 0.13, 0.0), (1, 1, 0.62), amp=0.0, sub=3, tint=(0.26, 0.15, 0.040), tip=(0.40, 0.24, 0.07))
    flesh(p, 0.150, (-0.07, 0.07, 0.07), (1.1, 0.9, 0.62), 20, MEAT, (0.66, 0.05, 0.05))
    vein(p, [V(-0.16, 0.14, 0.15), V(-0.24, 0.24, 0.06), V(-0.20, 0.36, 0.03), V(-0.30, 0.44, 0.03)], 0.024)
    lens(p, (0.03, 0.14, 0.165), 0.100, 0.4)
    shot("tick", p)

    p = Part()                                                      # echo: brackets round the place where the ship was
    for i in range(4):
        m = Matrix.Rotation(PI / 2 * i, 2)
        for grow, z, tint in ((0.05, -0.12, (0.02, 0.05, 0.12)), (0.0, 0.0, (0.80, 0.90, 1.0))):
            o = [tuple(m @ Vector(q)) for q in ((0.12, 0.44), (0.44, 0.44), (0.44, 0.12), (0.52, 0.12), (0.52, 0.52), (0.12, 0.52))]
            o = o[::-1]
            prism(p, "petal", inset(o, -grow), z - 0.05, z + 0.03, 0.015, tint=tint)
    p.blob("petal", 0.05, V(0, 0, 0), amp=0, sub=1, tint=WHITE)
    export("shot_echo", p)


def bits():
    """What flies off when a machine is struck or bursts. As in make_models.py: one part and one material each, about half a unit
    long and light, since the game throws them by the hundred. `BITS` in src/art.rs says what each is made of."""
    def bent(k):
        return lambda v: V(v.x, v.y, v.z + k * (v.x * 0.6 + v.y) ** 2)

    p = Part()                                                      # hull plate, torn along one side, with the holes of its bolts
    o = [(-0.26, -0.22), (0.24, -0.26), (0.28, 0.12), (0.12, 0.08), (0.10, 0.27), (-0.04, 0.16), (-0.24, 0.24)]
    prism(p, "plate", o, -0.03, 0.035, 0.03, warp=bent(0.9), tint=(1.25, 1.27, 1.3), foot=0.8)
    for x, y in ((-0.18, -0.14), (0.17, -0.17), (-0.16, 0.14)):
        p.blob("plate", 0.040, bent(0.9)(V(x, y, 0.04)), (1, 1, 0.6), amp=0, sub=1, tint=(1.9, 1.9, 1.95))
    export("bit_plating", p)
    p = Part()                                                      # a crumpled lump
    p.blob("plate", 0.21, (0, 0, 0), (1.1, 1.3, 0.7), amp=0.9, freq=2.6, sub=2, tint=(1.3, 1.15, 1.05))
    export("bit_scrap", p)
    p = Part()                                                      # a rivet with its head
    turn(p, "alloy", [(0.055, -0.26), (0.055, 0.06), (0.14, 0.07), (0.13, 0.15), (0.07, 0.20), (0.0, 0.21)], rot=(-PI / 2, 0, 0), n=10, tint=BRASS)
    export("bit_rivet", p)
    p = Part()
    gear(p, "alloy", 8, 0.18, 0.27, 0.09, -0.05, 0.05, 0.02, tint=BRASS)
    export("bit_cog", p)
    p = Part()
    hoop(p, "alloy", ngon(16, 0.19), ngon(16, 0.10), -0.03, 0.03, 0.015, tint=MID)
    export("bit_washer", p)
    p = Part()                                                      # a spring that has let go at one end
    coil = [V(0.12 * math.cos(b), -0.30 + 0.021 * b * (1 + 0.03 * b), 0.12 * math.sin(b)) for b in (i * TAU / 7 for i in range(26))]
    p.tube("alloy", coil, [0.026, 0.026], n=5, amp=0.0, steps=52, tint=COPPER)
    export("bit_spring", p)
    p = Part()                                                      # a blade of a shutter, or a leg
    prism(p, "alloy", [(-0.02, -0.36), (0.10, -0.16), (0.12, 0.10), (0.02, 0.38), (-0.07, 0.12), (-0.08, -0.14)], -0.02, 0.02, 0.018, warp=bent(0.35), tint=(1.1, 1.1, 1.12), foot=0.85)
    export("bit_blade", p)
    p = Part()                                                      # a curved needle with its eye
    arc = [V(0.26 * math.cos(b) - 0.14, 0.34 * math.sin(b), 0) for b in (-1.35, -0.7, 0.0, 0.7, 1.45)]
    p.tube("alloy", arc, [0.045, 0.045, 0.04, 0.03, 0.004], n=6, steps=12, amp=0.0)
    export("bit_needle", p)
    p = Part()                                                      # a girder, twisted off
    for s in (-1, 1):
        box(p, "alloy", (0.045, 0.62, 0.15), (s * 0.075, 0, 0), (0, 0, s * 0.03), 0.012, tint=MID)
    for y in (-0.20, 0.0, 0.20):
        box(p, "alloy", (0.15, 0.04, 0.04), (0, y, 0), (0, 0, 0.75), 0.01, tint=RUSTY)
    export("bit_strut", p)
    p = Part()                                                      # the metal wing of the ship
    for i, (a, l, k) in enumerate(((1.40, 1.20, 0.15), (1.16, 1.38, 0.16), (0.92, 1.10, 0.15))):
        prism(p, "alloy", [(0.10, -k * 0.5), (l * 0.72, -k), (l, -k * 0.25), (l * 0.82, k * 0.55), (0.10, k * 0.5)], -0.03, 0.03, 0.02, at=(-0.18, -0.62, -0.03 * i), rot=(0, 0, a), tint=(1.0, 0.93, 0.80), foot=0.8)
    turn(p, "alloy", [(0.15, -0.05), (0.15, 0.08), (0.10, 0.12), (0.01, 0.12)], (-0.18, -0.62, 0), n=12, tint=BRASS)
    export("bit_vane", p)
    p = Part()                                                      # a torn cable, its strands apart
    p.tube("cable", [(-0.12, -0.36, 0), (0.10, -0.14, 0.05), (-0.06, 0.08, 0), (0.05, 0.22, 0)], [0.050, 0.050], n=6, steps=12, amp=0.0, tint=(2.6, 2.6, 2.7))
    for i in range(4):
        d = polar(0.12, TAU * i / 4 + 0.4)
        p.tube("cable", [(0.05, 0.20, 0), (0.05 + d.x * 0.5, 0.30, d.y * 0.5), (0.05 + d.x, 0.42, d.y)], [0.018, 0.006], n=4, steps=3, amp=0.0, tint=(12.0, 7.5, 4.0))
    export("bit_wire", p)
    p = Part()                                                      # a broken board; the light in it goes on for a while
    prism(p, "lumen", [(-0.21, -0.25), (0.19, -0.25), (0.19, 0.05), (0.08, 0.12), (0.11, 0.24), (-0.07, 0.19), (-0.21, 0.27)], -0.025, 0.025, 0.02, tint=(1.3, 1.3, 1.3), foot=0.9)
    export("bit_chip", p)
    p = Part()                                                      # a lamp without its collar
    p.blob("glow_signal", 0.105, (0, 0, 0), (1, 1, 0.8), amp=0.0, sub=2)
    export("bit_lamp", p)
    p = Part()                                                      # what grew over it
    p.petal("hide", 0.56, 0.24, (0, -0.28, -0.06), curl=0.5, cup=0.45, ruffle=0.12, waves=3, belly=0.5, thick=0.05, nu=9, nv=5, tint=RAW, tip=PALE)
    export("bit_skin", p)

    p = Part()                                                      # a shard of a lens or a vat. The game picks its colour
    for k, o in enumerate(([(-0.10, -0.30), (0.14, -0.12), (0.02, 0.36)], [(0.10, -0.24), (0.22, -0.20), (0.17, 0.02)])):
        prism(p, "glow_teal", o, -0.022, 0.022, 0.018, foot=0.7)
    export("bit_glass", p)


# --- scenery ------------------------------------------------------------------

def bulkhead(rnd, tints, lit=0.16, least=0.72, low=0.30, high=0.92):
    """A 4x4 wall block: plates of different heights on a dark core that laps over to its neighbours."""
    p = Part()
    prism(p, "plate", rect(-2.06, -2.06, 2.06, 2.06), -2.6, 0.34, 0.12, tint=DARK, foot=0.25)
    pick = lambda x, y, z: ("lumen", WHITE) if rnd.random() < lit else ("alloy", rnd.choice(tints)) if rnd.random() < 0.22 else ("plate", rnd.choice(tints))
    tops = list(deck(p, (-1.98, -1.98, 1.98, 1.98), least, rnd, lambda x, y: None if rnd.random() < 0.10 else rnd.uniform(low, high), pick, 0.1, 0.07, 0.08, 0.3, 0.45))
    for x0, y0, x1, y1, z in tops:
        w, h, x, y = x1 - x0, y1 - y0, (x0 + x1) / 2, (y0 + y1) / 2
        k = rnd.random()
        if min(w, h) > 0.62 and k < 0.35:
            for q in rect(x0 + 0.17, y0 + 0.17, x1 - 0.17, y1 - 0.17):
                p.blob("alloy", 0.05, (*q, z), (1, 1, 0.6), amp=0, sub=1, tint=MID)
        elif k < 0.55:
            n = max(2, int(max(w, h) / 0.22))
            for i in range(n):
                u = (i + 0.5) / n - 0.5
                box(p, "plate", (0.10, h * 0.66, 0.12) if w > h else (w * 0.66, 0.10, 0.12), (x + u * w * 0.8, y, z) if w > h else (x, y + u * h * 0.8, z), cut=0.03, tint=MID)
    return p, tops


def walls():
    """Two 4x4 wall blocks per region."""
    for v in range(2):
        rnd = random.Random(270 + v)
        spot = lambda k=1.3: (rnd.uniform(-k, k), rnd.uniform(-k, k))

        p, _ = bulkhead(rnd, (WHITE, WHITE, MID))                   # skin: hull that something grows through
        for i in range(2):
            x, y = spot(1.1)
            p.blob("hide", rnd.uniform(0.60, 0.85), (x, y, 0.55), (1.15, 0.9, 0.55), amp=0.18, freq=2, seed=i + v, tint=SICK, tip=PALE)
            for k in range(3):
                port(p, 0.075, (x + rnd.uniform(-.35, .35), y + rnd.uniform(-.3, .3), 0.95))
        a = rnd.uniform(0, PI)
        for i in range(3):
            hose(p, [polar(2.0, a + i * 0.14, 0.35), polar(1.0, a + 0.4 + i * 0.12, 1.12), polar(0.7, a + 2.2 + i * 0.1, 1.15), polar(2.0, a + 2.9 + i * 0.1, 0.35)], 0.11, clamps=(0.35, 0.7))
        export(f"wall_skin_{v}", p)

        p, _ = bulkhead(rnd, (RUSTY, WHITE, (0.95, 0.75, 0.66)))    # mains: pipes, one of them warm
        for i in range(4):
            y = -1.45 + i * 0.95 + rnd.uniform(-.12, .12)
            r = rnd.uniform(0.17, 0.30)
            pts = [(-2.06, y, 0.62), (-0.7, y, 0.98), (0.7, y, 0.98), (2.06, y, 0.62)]
            if v:
                pts = [(b, a, c) for a, b, c in pts]
            if i == 1:
                p.tube("flesh", pts, [r, r * 1.2, r, r * 1.15], n=14, amp=0.16, tint=(0.80, 0.32, 0.34))
            else:
                p.tube("alloy", pts, [r, r], n=14, amp=0.0, tint=COPPER)
            for u in (0.28, 0.72):
                q = M.spline(pts, 40)[int(u * 40)]
                turn(p, "alloy", [(r * 0.95, -0.09), (r * 1.4, -0.08), (r * 1.4, 0.08), (r * 0.95, 0.09)], q, towards((0, 1, 0) if v else (1, 0, 0)), n=16, tint=MID)
        x, y = spot(0.9)
        hoop(p, "alloy", ngon(20, 0.50), ngon(20, 0.37), 0, 0.12, 0.03, at=(x, y, 1.28), tint=(1.0, 0.34, 0.26))
        for i in range(2):
            box(p, "alloy", (0.86, 0.09, 0.08), (x, y, 1.32), (0, 0, PI * i / 2 + 0.4), 0.02, tint=(1.0, 0.34, 0.26))
        export(f"wall_mains_{v}", p)

        p, _ = bulkhead(rnd, ((0.86, 0.96, 1.0), WHITE, MID), lit=0.10)    # cradles: racks of what is still asleep
        for i in range(3):
            for j in range(3):
                if (i * 2 + j + v) % 4 == 0:
                    continue
                x, y = -1.30 + 1.30 * i, -1.30 + 1.30 * j
                turn(p, "alloy", [(0.60, 0.35), (0.60, 0.95), (0.50, 1.04), (0.42, 0.92)], (x, y, 0), n=24, tint=MID)
                p.blob("glow_signal", 0.43, (x, y, 0.84), (1, 1, 0.40), amp=0, sub=3)
                a = rnd.uniform(0, TAU)
                p.tube("hide", [V(x, y, 0.99) + polar(0.22 - 0.03 * k, a + 1.15 * k, 0.05 * math.sin(k)) for k in range(5)], [0.05, 0.12, 0.15, 0.13, 0.05], n=9, amp=0.1, tint=RAW, tip=PALE)
        export(f"wall_cradle_{v}", p)

        p, _ = bulkhead(rnd, (RUSTY, RUSTY, DARK), lit=0.06, low=0.2, high=1.0)    # works: slag, bones and grates
        for i in range(2):
            x, y = spot(1.2)
            hoop(p, "plate", ngon(6, 0.78), ngon(6, 0.56), 0.3, 1.08, 0.07, at=(x, y, 0), tint=DARK)
            p.blob("lava", 0.58, (x, y, 0.86), (1, 1, 0.22), amp=0.06, sub=3)
            for k in range(3):
                box(p, "alloy", (1.16, 0.08, 0.08), (x, y + (k - 1) * 0.30, 1.05), cut=0.02, tint=DARK)
        for i in range(5):
            x, y = spot(1.6)
            a = rnd.uniform(0, TAU)
            p.tube("bone", [V(x, y, 0.95) - polar(0.45, a), V(x, y, 1.12), V(x, y, 0.95) + polar(0.45, a + 0.3)], [0.13, 0.08, 0.14], n=9, amp=0.2, seed=i, tint=(0.70, 0.60, 0.48))
        export(f"wall_works_{v}", p)

        p, tops = bulkhead(rnd, ((0.82, 0.82, 1.0), (0.70, 0.70, 0.90), WHITE), lit=0.26, least=0.6)    # mind: folds pressed into racks
        for i in range(2):
            x, y = spot(0.9)
            p.mass("hide", [(x + rnd.uniform(-.5, .5), y + rnd.uniform(-.5, .5), 0.62, rnd.uniform(0.32, 0.46)) for _ in range(5)], voxel=0.07, amp=0.13, freq=4, tint=BRUISE, tip=(0.92, 0.86, 1.0), smooth=3, seed=i)
        for i in range(6):
            x, y = spot(1.7)
            prism(p, "alloy", ngon(6, 0.13), 0.5, rnd.uniform(1.1, 1.5), 0.04, at=(x, y, 0), tint=(0.82, 0.82, 1.0))
            p.blob("glow_signal", 0.06, (x, y, 1.5), amp=0, sub=1) if i % 2 else None
        export(f"wall_mind_{v}", p)

        p, _ = bulkhead(rnd, ((1.0, 0.95, 0.86), WHITE, BRASS), lit=0.08)    # engine: part of the works, all of it moving
        for i in range(2):
            x, y = (-0.75, 0.70) if i == v else (0.85, -0.75)
            r = 0.98 - 0.22 * i
            g = Part(f"spin_{(0.10, -0.13)[i]}_gear", (x, y, 1.0 + 0.1 * i))
            gear(g, "alloy", 18 - 4 * i, r, r * 1.15, r * 0.55, -0.12, 0.12, 0.05, tint=BRASS if i else (1.0, 0.96, 0.88))
            for k in range(3):
                box(g, "alloy", (r * 1.2, 0.13, 0.12), (0, 0, 0), (0, 0, PI * k / 3), 0.03, tint=BRASS)
            p2 = g if i == 0 else [p2, g]
            port(p, 0.13, (x, y, 1.16 + 0.1 * i), tint=BRASS)
        p.tube("flesh", [(-2.0, -1.5, 0.5), (-1.0, -1.3, 0.95), (0.0, -1.7, 0.9), (0.9, -1.6, 0.5)], [0.16, 0.20, 0.17, 0.12], n=10, amp=0.16, tint=(0.75, 0.28, 0.30))
        export(f"wall_engine_{v}", p, *p2)


def wave(x, y, f, seed):
    """Noise that repeats after a strip of land."""
    a = TAU * y / Sheet.H
    return fbm((x * f, f * Sheet.H / TAU * math.cos(a), f * Sheet.H / TAU * math.sin(a)), 1.0, seed)


def lands():
    """Strips of ground, 96 by 32, that join in Y. Height zero is the liquid level in regions that have one."""
    W, H = Sheet.W / 2, Sheet.H / 2
    ramp2 = lambda lo, hi, a, b: lambda z: lerp(lo, hi, max(0.0, min(1.0, (z - a) / (b - a))))
    along = lambda pts: [(x, -H + 2 * H * i / (len(pts) - 1), z) for i, (x, z) in enumerate(pts)]

    rnd = random.Random(301)                                        # skin: hull, and where it is open, what it covers
    under = Sheet("land_skin", ("hide", "flesh"), lambda q, x: 1.5 * fbm(q, 1.6, 3) + 0.7 * ridge(q, 2.2, 5) + 0.25 * fbm(q, 6, 1) - 0.9,
                  lambda z, s, n: z + 1.1 + 0.7 * n, ramp2((0.36, 0.38, 0.32), (0.86, 0.92, 0.78), -2.0, 0.8))
    p = Part("hull")
    level = lambda x, y: None if wave(x, y, 0.16, 7) > 0.10 else 0.35 + 0.9 * wave(x, y, 0.10, 4) + rnd.uniform(-0.25, 0.45)
    pick = lambda x, y, z: ("lumen", WHITE) if rnd.random() < 0.10 else ("alloy", DARK) if rnd.random() < 0.08 else ("plate", rnd.choice((WHITE, MID, MID)))
    for x0, y0, x1, y1, z in deck(p, (-W, -H, W, H), 1.5, rnd, level, pick, -2.6, 0.10, 0.12):
        if rnd.random() < 0.22 and min(x1 - x0, y1 - y0) > 1.7:
            list(deck(p, (x0 + 0.3, y0 + 0.3, x1 - 0.3, y1 - 0.3), 0.55, rnd, lambda x, y: z + rnd.uniform(0.1, 0.55), pick, z - 0.1, 0.08, 0.06))
    for i in range(7):
        x = -36 + 12 * i + rnd.uniform(-3, 3)
        hose(p, along([(x, 1.2), (x + rnd.uniform(-3, 3), 0.9), (x + rnd.uniform(-3, 3), 1.3), (x + rnd.uniform(-3, 3), 1.0), (x, 1.2)]), 0.30, clamps=[k / 12 for k in range(1, 12)], steps=40)
    export("land_skin", under, p)

    rnd = random.Random(302)                                        # mains: canals between banks of plate
    canal = lambda x, y: min(abs(x - c - 1.6 * math.sin(TAU * y / 32 + c)) - w for c, w in ((-33, 3.0), (-15, 2.6), (1.5, 3.6), (18, 2.4), (35, 3.2)))
    p = Part("banks")
    level = lambda x, y: None if canal(x, y) < 0.4 else 0.5 + 0.13 * min(canal(x, y), 7) + rnd.uniform(-0.2, 0.4)
    pick = lambda x, y, z: ("lumen", WHITE) if canal(x, y) < 1.6 and rnd.random() < 0.35 else ("alloy", (0.62, 0.40, 0.32)) if rnd.random() < 0.10 else ("plate", rnd.choice((RUSTY, MID, (0.70, 0.56, 0.52))))
    list(deck(p, (-W, -H, W, H), 1.3, rnd, level, pick, -2.4, 0.08, 0.10))
    prism(p, "plate", rect(-W, -H, W, H), -3.0, -1.6, 0.01, tint=(0.30, 0.20, 0.20))
    for c, r in ((-24, 0.55), (-7, 0.7), (10, 0.5), (27, 0.65)):
        for k in range(2):
            x = c + k * 1.7
            if k:
                p.tube("flesh", along([(x, 1.35), (x + 0.5, 1.6), (x - 0.4, 1.4), (x + 0.3, 1.6), (x, 1.35)]), [r * 0.8] * 3, n=14, amp=0.12, steps=40, tint=(0.60, 0.20, 0.22))
            else:
                p.tube("alloy", along([(x, 1.5), (x, 1.5)]), [r, r], n=16, amp=0.0, steps=8, tint=(0.72, 0.42, 0.32))
                for i in range(8):
                    turn(p, "alloy", [(r, -0.22), (r * 1.25, -0.2), (r * 1.25, 0.2), (r, 0.22)], (x, -14 + 4 * i, 1.5), (PI / 2, 0, 0), n=18, tint=(0.62, 0.40, 0.34))
    export("land_mains", p)

    rnd = random.Random(303)                                        # cradles: a comb, each cell a bath
    p = Part("comb")
    R = 32 / (10 * math.sqrt(3))
    for i in range(-18, 19):
        for j in range(10):
            x, y = i * 1.5 * R, -H + (j + 0.25 + 0.5 * (i % 2)) * math.sqrt(3) * R
            z = 0.55 + 0.55 * wave(x, y, 0.09, 2) + rnd.uniform(-0.08, 0.10)
            k = rnd.random()
            tint = rnd.choice((MID, (0.62, 0.72, 0.76), (0.80, 0.90, 0.94)))
            if k < 0.62:
                hoop(p, "plate", ngon(6, R * 0.985), ngon(6, R * 0.78), -2.0, z, 0.12, at=(x, y, 0), tint=tint, foot=0.3)
                if k < 0.40:                                        # someone is in there
                    a = rnd.uniform(0, TAU)
                    q = V(x, y, -0.10)
                    p.tube("hide", [q + polar(0.62, a), q + polar(0.55, a + 1.4, 0.12), q + polar(0.60, a + 2.8), q + polar(0.42, a + 4.0)], [0.10, 0.30, 0.26, 0.08], n=8, amp=0.12, steps=10, tint=RAW, tip=PALE)
            else:
                prism(p, "lumen" if k > 0.90 else "plate", ngon(6, R * 0.985), -2.0, z + 0.12, 0.16, at=(x, y, 0), tint=WHITE if k > 0.90 else tint, foot=0.3)
                if k < 0.80:
                    turn(p, "alloy", [(0.80, z), (0.80, z + 0.30), (0.62, z + 0.38), (0.02, z + 0.38)], (x, y, 0), n=16, tint=DARK)
    prism(p, "plate", rect(-W, -H, W, H), -2.4, -1.5, 0.01, tint=(0.16, 0.24, 0.26))
    export("land_cradle", p)

    rnd = random.Random(304)                                        # works: broken floors over the melt
    p = Part("floors")
    level = lambda x, y: None if wave(x, y, 0.13, 9) > 0.16 or rnd.random() < 0.06 else 0.35 + 1.5 * max(0, -wave(x, y, 0.11, 9)) + rnd.uniform(-0.25, 0.5)
    pick = lambda x, y, z: ("alloy", (0.34, 0.28, 0.26)) if rnd.random() < 0.10 else ("plate", rnd.choice(((0.62, 0.44, 0.34), (0.44, 0.36, 0.32), (0.36, 0.34, 0.34))))
    for x0, y0, x1, y1, z in deck(p, (-W, -H, W, H), 1.4, rnd, level, pick, -2.5, 0.12, 0.12):
        if rnd.random() < 0.10:
            for k in range(int((x1 - x0 - 0.4) / 0.4)):
                box(p, "alloy", (0.14, (y1 - y0) * 0.75, 0.18), (x0 + 0.4 + 0.4 * k, (y0 + y1) / 2, z + 0.05), cut=0.03, tint=(0.40, 0.32, 0.28))
    rubble = Sheet("land_works", ("rock", "lava"), lambda q, x: 1.6 * fbm(q, 1.5, 19) + 0.35 * fbm(q, 7, 5) - 0.35,
                   lambda z, s, n: z + 0.2 + 0.3 * n, ramp2((0.14, 0.10, 0.09), (0.34, 0.27, 0.25), -0.8, 1.0))
    export("land_works", rubble, p)

    rnd = random.Random(305)                                        # mind: folds without end, wired
    folds = Sheet("land_mind", ("hide", "lumen"), lambda q, x: 1.9 * abs(math.sin(5.0 * fbm(q, 0.9, 23) + 0.6)) ** 0.55 + 0.9 * fbm(q, 0.8, 3) + 0.12 * fbm(q, 7, 2) - 0.6,
                  lambda z, s, n: z - 0.05 + 0.25 * n, ramp2((0.20, 0.17, 0.30), (0.74, 0.68, 0.94), -0.6, 1.9))
    p = Part("sockets")
    for i in range(46):
        x, y = rnd.uniform(-W, W), rnd.uniform(-H + 1.5, H - 1.5)
        r, z = rnd.uniform(0.6, 1.3), rnd.uniform(1.5, 2.1)
        prism(p, "plate", ngon(6, r, rnd.random()), -1.5, z, 0.12, at=(x, y, 0), tint=(0.56, 0.54, 0.76))
        prism(p, "alloy", ngon(6, r * 0.55), z - 0.1, z + 0.22, 0.08, at=(x, y, 0), tint=DARK)
        p.blob("glow_signal", r * 0.16, (x, y, z + 0.22), amp=0, sub=1)
        for k in range(3):
            a = rnd.uniform(0, TAU)
            q = V(x, y, z)
            hose(p, [q + polar(r * 0.7, a, 0.1), q + polar(r * 1.6, a + 0.2, 0.35), q + polar(r * 2.6, a - 0.1, -1.6)], 0.10, n=6, steps=8)
    export("land_mind", folds, p)

    rnd = random.Random(306)                                        # engine: the floor of a clock
    p = Part("floor")
    wells = [(x, y, r) for x, y, r in ((-40, 6, 5.0), (-28, -7, 4.2), (-13, 4, 5.6), (4, -8, 4.4), (15, 6, 5.2), (31, -5, 5.4), (42, 9, 4.0))]
    inside = lambda x, y: min(math.hypot(x - a, y - b) - r for a, b, r in wells)
    level = lambda x, y: -0.9 + rnd.uniform(-0.1, 0.1) if inside(x, y) < 0.2 else 0.4 + 0.5 * wave(x, y, 0.10, 6) + rnd.uniform(-0.2, 0.4)
    pick = lambda x, y, z: ("lumen", WHITE) if rnd.random() < 0.10 else ("alloy", (0.62, 0.50, 0.30)) if rnd.random() < 0.10 else ("plate", rnd.choice((WHITE, MID, (0.86, 0.80, 0.70))))
    list(deck(p, (-W, -H, W, H), 1.2, rnd, level, pick, -2.4, 0.08, 0.10))
    parts = [p]
    for i, (x, y, r) in enumerate(wells):
        for k, (s, z) in enumerate(((1.0, 0.15), (0.62, 0.62))):
            g = Part(f"spin_{(0.03, -0.05)[k] * (-1) ** i}_gear", (x, y, z))
            gear(g, "alloy", 34 - 10 * k, r * s * 0.92, r * s, r * s * 0.66, -0.20, 0.20, 0.08, tint=((0.80, 0.62, 0.34), (0.74, 0.72, 0.68))[k])
            for j in range(3):
                box(g, "alloy", (r * s * 1.4, 0.40, 0.26), (0, 0, 0), (0, 0, PI * j / 3), 0.06, tint=(0.70, 0.56, 0.34))
            parts.append(g)
        turn(p, "plate", [(1.0, -0.8), (1.0, 0.9), (0.8, 1.05), (0.02, 1.05)], (x, y, 0), n=20, tint=MID)
        p.blob("glow_signal", 0.30, (x, y, 1.05), (1, 1, 0.5), amp=0, sub=2)
    export("land_engine", *parts)


def props():
    """What stands on the ground, far below."""
    rnd = random.Random(401)
    p = Part()                                                      # a trunk of cables as thick as a river
    for i in range(9):
        a = TAU * i / 9
        r = 0.55 + 0.25 * (i % 3)
        q = polar(1.0 + 0.3 * (i % 2), a)
        hose(p, [(-9, q.x * 0.8, 0.2 + q.y * 0.5), (-4, q.x * 1.2, 1.4 + q.y * 0.7), (0, q.x * 0.8, 1.9 + q.y * 0.7), (4, q.x * 1.2, 1.4 + q.y * 0.7), (9, q.x * 0.8, 0.2 + q.y * 0.5)], r, n=12, steps=30)
    for x in (-5.5, -2.0, 2.0, 5.5):
        turn(p, "plate", [(1.9, -0.45), (2.45, -0.40), (2.45, 0.40), (1.9, 0.45)], (x, 0, 1.75 - 0.03 * x * x), (0, PI / 2, 0), n=24, tint=MID)
        p.blob("glow_signal", 0.20, (x, 0, 4.2 - 0.03 * x * x), amp=0, sub=2)
    export("bg_trunk", p)

    p = Part()                                                      # vents
    prism(p, "plate", ngon(8, 2.8, 0.5), -2.0, 0.9, 0.2, tint=MID)
    for i in range(7):
        q = polar(1.65 if i else 0, TAU * i / 6)
        turn(p, "alloy", [(0.78, 0.5), (0.78, 1.7), (0.66, 1.85), (0.52, 1.7), (0.50, 1.0), (0.02, 1.0)], (q.x, q.y, 0.3 * (i == 0)), n=20, tint=DARK)
        for k in range(3):
            box(p, "plate", (1.10, 0.13, 0.10), (q.x, q.y + (k - 1) * 0.32, 1.62 + 0.3 * (i == 0)), (0.5, 0, 0), 0.02, tint=MID)
        p.blob("glow_signal", 0.42, (q.x, q.y, 1.05 + 0.3 * (i == 0)), (1, 1, 0.3), amp=0, sub=2)
    export("bg_vents", p)

    p = Part("pulse_0.2_bg")                                        # a swelling that was plated before it was full grown
    p.mass("hide", [(polar(1.9, TAU * i / 6).x, polar(1.9, TAU * i / 6).y, rnd.uniform(-.3, .3), rnd.uniform(1.1, 1.6)) for i in range(6)] + [(0, 0, 0.4, 1.9)], voxel=0.16, amp=0.16, freq=1.2, smooth=7, tint=(0.42, 0.48, 0.38), tip=SICK)
    for i in range(9):
        a, r = i * 2.4, 0.7 + 0.75 * math.sqrt(i)
        z = 2.35 - 0.20 * r * r
        prism(p, "plate", ngon(6, rnd.uniform(0.55, 0.85), rnd.random(), 0.8), -0.12, 0.12, 0.05, at=polar(r, a, z), rot=towards(polar(r * 0.35, a, 1.0)), tint=MID)
    for i in range(8):
        a = TAU * i / 8
        hose(p, [polar(1.2, a, 2.0), polar(2.6, a + 0.2, 1.9), polar(4.0, a + 0.05, -0.8)], 0.17, clamps=(0.3, 0.7))
        port(p, 0.17, polar(2.0, a + 0.4, 1.62))
    export("bg_graft", p)

    p = Part()                                                      # pipes that go nowhere in particular
    for i in range(6):
        y, r, z = -2.6 + i * 1.05, rnd.uniform(0.32, 0.55), rnd.uniform(0.6, 1.6)
        x = rnd.uniform(1.5, 4.5)
        p.tube("alloy", [(-x, y, -2.0), (-x, y, z), (-x + 0.6, y, z + 0.5), (x - 0.6, y, z + 0.5), (x, y, z), (x, y, -2.0)], [r, r], n=14, amp=0.0, steps=34, tint=(0.80, 0.48, 0.36) if i % 3 else MID)
        for k in (-0.5, 0.5):
            turn(p, "alloy", [(r, -0.16), (r * 1.35, -0.14), (r * 1.35, 0.14), (r, 0.16)], (k * x, y, z + 0.52), (0, PI / 2, 0), n=16, tint=DARK)
        if i % 2:
            port(p, 0.20, (0, y, z + 0.5 + r))
    export("bg_pipes", p)

    p = Part()                                                      # a sluice
    for s in (-1, 1):
        box(p, "plate", (1.2, 4.6, 3.0), (s * 2.6, 0, 0.2), cut=0.2, tint=RUSTY)
        for k in range(3):
            slot(p, 0.16, 0.9, (s * 2.6, -1.4 + 1.4 * k, 1.72), deep=0.08)
    for k in range(4):
        box(p, "alloy", (4.2, 0.34, 0.5), (0, -1.5 + k, 1.0 + 0.1 * k), cut=0.08, tint=DARK)
    gear(p, "alloy", 20, 0.95, 1.12, 0.6, 1.5, 1.8, 0.06, at=(0, 0.2, 0), tint=(1.0, 0.34, 0.26))
    for i in range(3):
        box(p, "alloy", (1.4, 0.16, 0.16), (0, 0.2, 1.65), (0, 0, PI * i / 3), 0.03, tint=(1.0, 0.34, 0.26))
    export("bg_sluice", p)

    p = Part()                                                      # a vat with a sleeper
    turn(p, "plate", [(2.4, -2.0), (2.4, 0.6), (2.15, 0.85), (1.90, 0.70), (1.85, 0.2)], n=36, tint=MID)
    p.blob("glow_signal", 1.86, (0, 0, 0.1), (1, 1, 0.28), amp=0, sub=4)
    p.tube("hide", [(0.95, 0.6, 0.62), (0.1, 1.15, 0.75), (-0.95, 0.5, 0.80), (-0.75, -0.7, 0.75), (0.2, -1.0, 0.66)], [0.34, 0.52, 0.56, 0.42, 0.14], n=16, amp=0.10, tint=RAW, tip=PALE)
    for i in range(6):
        a = TAU * i / 6
        box(p, "alloy", (0.5, 0.42, 0.9), polar(2.35, a, 0.35), (0, 0, a), 0.08, tint=DARK)
        if i % 2:
            hose(p, [polar(2.3, a, 0.8), polar(1.6, a + 0.3, 1.5), polar(0.6, a + 0.5, 1.15)], 0.10, clamps=(0.4,))
    export("bg_vat", p)

    p = Part()                                                      # racks of small ones
    for i in range(3):
        for j in range(4):
            x, y = -2.6 + 2.6 * i, -2.7 + 1.8 * j
            box(p, "plate", (2.2, 1.45, 2.8), (x, y, -0.2 + 0.25 * ((i + j) % 2)), cut=0.14, tint=MID)
            z = 1.24 + 0.25 * ((i + j) % 2)
            for k in range(3):
                p.blob("glow_signal", 0.24, (x - 0.62 + 0.62 * k, y, z), (1, 1.5, 0.35), amp=0, sub=2)
    export("bg_racks", p)

    p = Part()                                                      # a crucible
    turn(p, "plate", [(1.5, -2.0), (2.3, -0.4), (2.5, 1.0), (2.3, 1.25), (2.0, 1.1), (1.9, 0.6)], n=32, tint=RUSTY)
    p.dish("lava", [(1.95, 0.75), (1.2, 0.82), (0.02, 0.80)], n=40, amp=0.05, freq=2)
    for i in range(5):
        a = TAU * i / 5
        box(p, "alloy", (1.3, 0.7, 0.8), polar(2.9, a, 0.3), (0, 0, a), 0.12, tint=DARK)
    p.tube("lava", [polar(2.0, 0.6, 1.0), polar(2.8, 0.6, 0.6), polar(3.4, 0.55, -1.0)], [0.4, 0.35, 0.5], n=12, amp=0.2)
    export("bg_crucible", p)

    p = Part()                                                      # a press
    for s in (-1, 1):
        rod(p, "alloy", (s * 2.2, 0, -2), (s * 2.2, 0, 2.8), 0.42, 16, tint=MID)
    box(p, "plate", (5.8, 2.8, 1.0), (0, 0, -0.6), cut=0.18, tint=RUSTY)
    h = Part("sway_0.0_head")
    box(h, "plate", (5.6, 2.4, 1.1), (0, 0, 2.2), cut=0.2, tint=RUSTY)
    for k in range(3):
        slot(h, 0.9, 0.2, (-1.6 + 1.6 * k, 0, 2.78), deep=0.08)
    for k in range(5):
        p.tube("bone", [(-2.0 + k, -1.2, 0.0), (-1.9 + k, 0, 0.4), (-2.1 + k, 1.3, 0.0)], [0.16, 0.13, 0.15], n=9, amp=0.2, tint=(0.62, 0.52, 0.42))
    export("bg_press", p, h)

    p = Part("pulse_0.15_bg")                                       # a ganglion
    p.mass("hide", [(polar(1.3, i * 2.4).x * (0.5 + 0.12 * i), polar(1.3, i * 2.4).y * (0.5 + 0.12 * i), rnd.uniform(-.2, .7), rnd.uniform(0.7, 1.1)) for i in range(9)], voxel=0.14, amp=0.22, freq=2.2, smooth=4, tint=(0.36, 0.30, 0.52), tip=(0.86, 0.80, 1.0))
    for i in range(9):
        a = TAU * i / 9
        p.tube("hide", [polar(1.4, a, 0.5), polar(2.8, a + 0.25, 0.9), polar(4.2, a + 0.05, 0.1), polar(5.2, a + 0.3, -1.4)], [0.30, 0.22, 0.16, 0.10], n=9, amp=0.16, tint=(0.60, 0.52, 0.80), tip=(0.40, 0.34, 0.56))
        prism(p, "alloy", ngon(6, 0.30), -0.10, 0.24, 0.06, at=polar(2.8, a + 0.25, 1.05), tint=MID)
        p.blob("glow_signal", 0.12, polar(2.8, a + 0.25, 1.30), amp=0, sub=1)
    export("bg_ganglion", p)

    p = Part()                                                      # spires: what is left of a library
    for i in range(12):
        a, r = i * 2.4, 0.95 * math.sqrt(i)
        h, k = rnd.uniform(1.0, 4.2) - 0.25 * r, rnd.uniform(0.45, 0.75)
        q = polar(r, a)
        prism(p, "lumen" if i % 3 == 0 else "plate", ngon(6, k, 0.5), -2.0, h, 0.14, at=(q.x, q.y, 0), tint=(0.80, 0.80, 1.0), foot=0.3)
        p.blob("glow_signal", 0.10, (q.x, q.y, h + 0.05), amp=0, sub=1)
    export("bg_spire", p)

    p = Part()                                                      # gears lying on each other
    parts = [p]
    turn(p, "plate", [(1.2, -2.0), (1.2, 1.2), (1.0, 1.4), (0.02, 1.4)], n=24, tint=MID)
    p.blob("glow_signal", 0.42, (0, 0, 1.4), (1, 1, 0.5), amp=0, sub=3)
    for i, (x, y, z, r, n, rate) in enumerate(((0, 0, 0.8, 2.6, 30, 0.05), (3.4, 1.4, 0.4, 1.5, 18, -0.083), (-2.6, -2.6, 0.2, 1.7, 20, -0.075))):
        g = Part(f"spin_{rate}_gear", (x, y, z))
        gear(g, "alloy", n, r * 0.90, r, r * 0.62, -0.18, 0.18, 0.07, tint=BRASS if i % 2 == 0 else (0.9, 0.86, 0.78))
        for k in range(3):
            box(g, "alloy", (r * 1.35, 0.28, 0.24), (0, 0, 0), (0, 0, PI * k / 3), 0.05, tint=(0.80, 0.62, 0.36))
        parts.append(g)
    export("bg_gears", *parts)

    p = Part()                                                      # pistons in a row, and a vessel that feeds them
    parts = [p]
    box(p, "plate", (6.6, 2.6, 2.4), (0, 0, -0.6), cut=0.2, tint=(0.95, 0.90, 0.82))
    p.tube("flesh", [(-3.4, 1.4, 0.4), (-1.2, 1.7, 1.0), (1.2, 1.5, 0.9), (3.4, 1.8, 0.2)], [0.40, 0.46, 0.40, 0.44], n=14, amp=0.16, tint=(0.60, 0.20, 0.22))
    for i in range(4):
        x = -2.4 + 1.6 * i
        turn(p, "alloy", [(0.70, 0.4), (0.70, 1.1), (0.55, 1.25), (0.48, 1.1)], (x, -0.1, 0), n=22, tint=BRASS)
        q = Part(f"pulse_{0.5 + 0.1 * (i % 2):.1f}_piston", (x, -0.1, 1.2))
        rod(q, "alloy", (0, 0, -0.8), (0, 0, 0.9), 0.42, 16)
        turn(q, "plate", [(0.56, 0.7), (0.56, 1.0), (0.44, 1.12), (0.02, 1.12)], n=18, tint=MID)
        q.blob("glow_signal", 0.13, (0, 0, 1.12), amp=0, sub=2)
        parts.append(q)
    export("bg_pistons", *parts)


def barriers():
    p = Part("pulse_0.7_plug")                                      # a weld that can be shot away
    for i in range(6):
        x = -1.60 + 0.64 * i
        k = 0.12 * math.sin(i * 2.3)
        box(p, "plate" if i % 2 else "alloy", (0.72, 1.35 + 0.2 * (i % 3), 0.70), (x, k, 0.05), (0, 0, 0.16 * math.sin(i * 1.7)), 0.09, tint=RUSTY if i % 2 else MID)
    p.tube("resin", [(-1.95, -0.1, 0.42), (-0.9, 0.2, 0.52), (0.1, -0.22, 0.52), (1.0, 0.18, 0.52), (1.95, -0.05, 0.42)], [0.16, 0.24, 0.20, 0.24, 0.15], n=12, amp=0.25)
    for i in range(7):
        p.blob("glow_amber", 0.06 + 0.03 * (i % 3), (-1.5 + i * 0.5, 0.22 * math.sin(i * 1.9), 0.70), (1, 1, 0.5), amp=0, sub=2)
    export("plug", p)
    p = Part()                                                      # a shutter
    teeth = lambda s: [(-2.05, s * 0.52), (-2.05, s * 0.02)] + [(-2.05 + 4.10 * (i + 0.5) / 12, s * 0.02 + (0.10 if i % 2 else -0.10)) for i in range(12)] + [(2.05, s * 0.02), (2.05, s * 0.52)]
    prism(p, "plate", teeth(1), -0.30, 0.42, 0.06, tint=WHITE)
    prism(p, "plate", teeth(-1)[::-1], -0.30, 0.42, 0.06, tint=MID)
    for s in (-1, 1):
        for i in range(5):
            box(p, "alloy", (0.42, 0.20, 0.10), (-1.52 + 0.76 * i, s * 0.33, 0.46), cut=0.03, tint=BRASS if i % 2 else MID)
        box(p, "alloy", (0.30, 1.16, 0.70), (s * 1.90, 0, 0.18), cut=0.07, tint=MID)
    for i in range(6):
        box(p, "glow_signal", (0.34, 0.07, 0.10), (-1.45 + 0.58 * i, 0.10 * (-1) ** i * 0.3, 0.46), cut=0.02)
    export("shutter", p)


def gantry():
    """What the glasses with the regions of the bionic world hang from: a spine, kept straight by a rail. The game hangs one on each `hook_<number>`."""
    n, rnd = 6, random.Random(9)
    b = Part()
    line = lambda x: V(x, 0.34 * math.sin(x * 0.27 + 0.4), 0.0)
    for y, z, h in ((0.98, -0.30, 0.34), (-0.86, -0.25, 0.26)):     # the rails
        for i in range(12):
            x = -24.2 + 4.4 * i
            box(b, "plate", (4.28, h, 0.46), (x, y, z), cut=0.07, tint=MID if i % 2 else WHITE)
            for k in (-1.6, 0, 1.6):
                b.blob("alloy", 0.07, (x + k, y, z + 0.25), (1, 1, 0.6), amp=0, sub=2, tint=MID)
    for i in range(41):                                             # vertebrae, old bone in new sockets
        x = -25 + 1.25 * i
        c = line(x)
        b.blob("hide", 0.50, c + V(0, 0, 0.12), (0.88, 1.0, 0.95), amp=0.14, freq=1.8, seed=i, sub=4, tint=PALE if i % 3 else RAW, tip=SICK)
        turn(b, "alloy", [(0.36, -0.10), (0.58, -0.08), (0.58, 0.08), (0.36, 0.10)], c + V(0.62, 0, 0.12), (0, PI / 2, 0), n=22, tint=MID)
        for s in (-1, 1):
            b.tube("hide", [c + V(0, s * 0.35, 0.25), c + V(0.10, s * 0.72, 0.42), c + V(0.22, s * (1.02 + 0.10 * math.sin(i * 1.7)), 0.18)], [0.20, 0.13, 0.05], n=9, amp=0.12, seed=i, steps=12, tint=PALE, tip=(0.72, 0.62, 0.52))
        if i % 2:
            port(b, 0.095, c + V(0, 0, 0.62), tint=MID)
    for k in range(4):                                              # wired along its whole length
        q = [line(-26 + 52 * i / 30) + V(0, (0.62 + 0.10 * (k % 2)) * math.sin(i * 0.9 + k * 1.6), 0.58 * math.cos(i * 0.9 + k * 1.6) + 0.18) for i in range(31)]
        hose(b, q, 0.085 + 0.02 * (k % 2), n=8, clamps=[(j + 0.5 + 0.2 * k) / 14 for j in range(13)], steps=210)
    for i in range(18):                                             # what has torn loose
        x = -24 + 48 * ((i * 0.618) % 1)
        if abs((x + 17.75 + 3.55) % 7.1 - 3.55) < 1.7:
            continue
        l = rnd.uniform(1.0, 2.6)
        q = [(x, -0.95, 0.0), (x + 0.15, -0.95 - l * 0.5, 0.15), (x + rnd.uniform(-0.4, 0.4), -0.95 - l, 0.1)]
        hose(b, q, 0.065, n=7, clamps=(0.94,), steps=20)
        b.blob("glow_signal", 0.07, q[-1], amp=0, sub=2)
    parts = []
    for i in range(n):
        x = (i - (n - 1) / 2) * 7.1
        h = Part(f"hook_{i}", (x, -1.05, 0.30))
        box(h, "alloy", (1.75, 0.62, 0.70), (0, 0.16, -0.10), cut=0.09, tint=WHITE)
        box(h, "plate", (2.35, 0.34, 0.50), (0, 0.42, -0.12), cut=0.08, tint=MID)
        for s in (-1, 1):
            box(h, "alloy", (0.26, 1.10, 0.46), (s * 0.62, -0.30, 0.02), (0, 0, s * 0.10), 0.06, tint=MID)
            port(h, 0.10, (s * 0.90, 0.40, 0.16), tint=BRASS)
        box(h, "glow_signal", (0.60, 0.10, 0.10), (0, 0.20, 0.27), cut=0.02)
        parts.append(h)
    export("gantry", b, *parts)


def logo():
    """The name again, cut from plate instead of grown."""
    c = bpy.data.curves.new("t", "FONT")
    c.body = "DIASTOLE"
    c.align_x, c.align_y = "CENTER", "CENTER"
    c.extrude, c.bevel_depth, c.bevel_resolution, c.offset = 0.26, 0.055, 0, 0.0
    c.size, c.space_character, c.resolution_u = 3.3, 1.12, 5
    o = bpy.data.objects.new("t", c)
    bpy.context.scene.collection.objects.link(o)
    bpy.context.view_layer.update()
    me = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    bpy.data.objects.remove(o)
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-4)
    bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 4])
    verts, faces = [v.co.copy() for v in bm.verts], [[v.index for v in f.verts] for f in bm.faces]
    p = Part()
    p.add("alloy", verts, faces, [(1.0, 0.98, 0.94)] * len(verts))
    ys, xs = [v.y for v in verts], [v.x for v in verts]
    x0, x1, lo, hi = min(xs), max(xs), min(ys), max(ys)
    for i in range(9):                                              # it is held together behind
        x = x0 + (x1 - x0) * (i + 0.5) / 9
        box(p, "plate", ((x1 - x0) / 9 * 0.92, 0.62, 0.24), (x, lo + 0.62, -0.34), cut=0.06, tint=MID)
        box(p, "plate", ((x1 - x0) / 9 * 0.92, 0.36, 0.24), (x, hi - 0.55, -0.34), cut=0.06, tint=DARK)
    for k in range(2):                                              # and wired from below
        q = [(x0 - 0.5 + (x1 - x0 + 1) * i / 16, lo - 0.05 + 0.24 * math.sin(i * 1.25 + k * 2.4), 0.22 * math.cos(i * 1.25 + k * 2.4) + 0.05) for i in range(17)]
        hose(p, q, 0.095, clamps=[(j + 0.5) / 9 for j in range(9)], steps=80)
    for i in range(1, 16, 3):
        port(p, 0.10, (x0 + (x1 - x0) * i / 16, lo - 0.02, 0.36), tint=BRASS)
    q = [(x1 - 2.6, lo + 0.1, 0.42), (x1 - 1.7, lo + 0.62, 0.50), (x1 - 0.9, lo + 0.42, 0.46), (x1 - 0.1, lo + 1.0, 0.40)]    # one shoot has found its way through
    p.tube("bark", q, [0.05, 0.07, 0.05, 0.02], n=8, tint=(0.7, 1.05, 0.5))
    for i, v in enumerate(M.spline(q, 7)[1:]):
        p.petal("petal", 0.46, 0.13, v, (0.4, 0, i * 2.1), curl=0.2, tint=LEAF, tip=LIME, nu=10, nv=6, seed=i)
    p.blob("glow_amber", 0.09, (x1 - 0.1, lo + 1.05, 0.46), amp=0, sub=2)
    export("logo_bionic", p)


NEAR = (splinter, halves, mast, drones, guns, wardens, unblinking, siphon, midwife, millwheel, choir, metronome, limbs, bits, gantry, logo)
DEEP = (lands, props)
ALL = (splinter, halves, mast, drones, guns, wardens, unblinking, siphon, midwife, millwheel, choir, metronome, limbs, shots, bits, walls, lands, props, barriers, gantry, logo)

if __name__ == "__main__":
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o)
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    sheet = argv.index("--sheet") if "--sheet" in argv else len(argv)
    asked = argv[:sheet] + argv[sheet + 2:]
    for make in ALL:
        if not asked or make.__name__ in asked:
            DEPTH["now"] = "near_" if make in NEAR else "deep_" if make in DEEP else ""
            make()
    if sheet < len(argv):
        M.contact_sheet(os.path.abspath(argv[sheet + 1]))
