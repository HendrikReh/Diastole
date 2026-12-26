"""Renders the pictures of the Grafter's Hollow and of the high score table.

Run:  Blender -b --factory-startup --python-exit-code 1 -P tools/make_pictures.py [-- [--draft] name ...]

Names are the upgrades (thorns, spines, ...), nectar, hollow and rings; without a name all are made.
--draft renders small and rough, to look at the composition. Everything is built with the helpers
of make_models.py and wears the same surfaces as the game, so a picture shows what grows on the ship.
"""
import math
import os
import sys

import bpy
from mathutils import Matrix, Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import make_models as M
from make_models import BONE, CREAM, DUSK, GOLD, ICE, LEAF, LIME, MAGENTA, PI, PLUM, ROSE, RUST, TAU, Part, fbm, lerp, mushroom, polar, spines, whorl

OUT = os.path.join(M.ROOT, "assets", "pictures")
os.makedirs(OUT, exist_ok=True)
argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
DRAFT = "--draft" in argv
AMBER, TEAL, RUBY, MOON = (1.0, 0.50, 0.10), (0.10, 0.90, 0.80), (1.0, 0.10, 0.12), (0.60, 0.75, 1.0)


# --- surfaces -----------------------------------------------------------------

def surface(name):
    """The game's own texture set as a Cycles material, tinted by vertex colour."""
    m = bpy.data.materials.get(name)
    if m:
        return m
    color, rough, emit = M.MATS[name]
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    b = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
    link = nt.links.new
    vc = nt.nodes.new("ShaderNodeVertexColor")
    vc.layer_name = "Col"
    if emit and name != "lava":
        b.inputs["Base Color"].default_value = (*color, 1)
        b.inputs["Roughness"].default_value = 0.25
        b.inputs["Emission Color"].default_value = (*color, 1)
        # Bright in the middle and darker at the rim, like a lit drop.
        facing = nt.nodes.new("ShaderNodeLayerWeight")
        facing.inputs[0].default_value = 0.35
        glow = nt.nodes.new("ShaderNodeMapRange")
        glow.inputs["To Min"].default_value, glow.inputs["To Max"].default_value = 1.5, 0.35
        link(facing.outputs["Facing"], glow.inputs["Value"])
        link(glow.outputs[0], b.inputs["Emission Strength"])
        return m

    def texture(kind, data):
        t = nt.nodes.new("ShaderNodeTexImage")
        t.image = bpy.data.images.load(os.path.join(M.ROOT, "assets", "textures", f"{name}_{kind}.png"), check_existing=True)
        if data:
            t.image.colorspace_settings.name = "Non-Color"
        return t.outputs[0]

    mul = nt.nodes.new("ShaderNodeVectorMath")
    mul.operation = "MULTIPLY"
    link(vc.outputs[0], mul.inputs[0])
    link(texture("c", False), mul.inputs[1])
    link(mul.outputs[0], b.inputs["Base Color"])
    split = nt.nodes.new("ShaderNodeSeparateColor")
    link(texture("orm", True), split.inputs[0])
    link(split.outputs[1], b.inputs["Roughness"])
    bump = nt.nodes.new("ShaderNodeNormalMap")
    link(texture("n", True), bump.inputs["Color"])
    link(bump.outputs[0], b.inputs["Normal"])
    if name in ("petal", "flesh", "pith"):
        b.inputs["Subsurface Weight"].default_value = 0.35
        b.inputs["Subsurface Scale"].default_value = 0.08
    return m


M.material = surface


def amber_skin(name, color, rough=0.06, dense=1.0):
    """Clear resin: what a husk, a drop of sap or a gourd window is made of."""
    m = bpy.data.materials.get(name)
    if m:
        return m
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    b.inputs["Base Color"].default_value = (*color, 1)
    b.inputs["Roughness"].default_value = rough
    b.inputs["Transmission Weight"].default_value = 1.0
    b.inputs["IOR"].default_value = 1.18
    b.inputs["Emission Color"].default_value = (*color, 1)
    b.inputs["Emission Strength"].default_value = 0.10 * dense
    return m


# --- upgrades -------------------------------------------------------------------

def thorns():
    p = Part()
    p.tube("bark", [(-0.95, -0.95, 0), (-0.35, -0.35, 0.12), (0.12, 0.10, 0.05), (0.62, 0.78, 0.0)], [0.20, 0.22, 0.19, 0.10], tint=(1.0, 0.95, 0.6), tip=(0.8, 1.2, 0.5))
    for (x, y), a, l in (((-0.52, -0.52), 1.15, 0.95), ((-0.05, -0.08), 0.95, 1.15), ((0.38, 0.45), 0.75, 0.95), ((-0.34, -0.36), -0.55, 0.80), ((0.20, 0.16), -0.40, 0.90)):
        d = Vector((math.cos(a + PI / 4), math.sin(a + PI / 4), 0.35))
        o = Vector((x, y, 0.08))
        p.tube("bone", [o, o + d * l * 0.55 + Vector((0, 0.05, 0)), o + d * l + Vector((0, 0.16, 0))], [0.19, 0.105, 0.012], n=14, amp=0.04, tint=(0.40, 0.19, 0.10), tip=(1.25, 1.02, 0.60))
        p.blob("glow_amber", 0.07, o + d * l * 1.02 + Vector((0, 0.17, 0)), amp=0, sub=2)
    p.petal("petal", 0.7, 0.2, (0.5, 0.55, 0.05), (0.5, 0.2, -1.5), curl=0.25, tint=LEAF, tip=LIME)
    return [p], (0.25, -0.35, 1)


def spines_():
    p = Part()
    p.blob("moss", 0.55, (0, -0.72, 0), (1.35, 0.72, 0.8), amp=0.30, sub=4, tint=(1.2, 1.5, 0.7))
    for i, a in enumerate((-0.95, -0.48, 0.0, 0.48, 0.95)):
        l = 1.75 - 0.42 * abs(a)
        d = Vector((math.sin(a), math.cos(a), 0.12))
        o = Vector((a * 0.30, -0.65, 0.12))
        p.tube("chitin", [o, o + d * l * 0.5 + Vector((0, 0, 0.12)), o + d * l], [0.16, 0.11, 0.03], n=12, tint=(0.7, 1.2, 1.3), tip=(1.8, 3.0, 3.0))
        p.blob("glow_teal", 0.095, o + d * (l + 0.03), (1, 1, 1), amp=0, sub=3)
    whorl(p, "petal", 5, 0.25, 0.62, 0.18, -0.12, 0.15, tint=LEAF, tip=LIME, nu=12, nv=6)
    return [p], (0.0, -0.45, 1)


def backthorn():
    p = Part()
    p.tube("bone", [(0.10, 0.95, 0), (-0.06, 0.45, 0.10), (0.05, -0.25, 0.14), (0.38, -1.05, 0.05)], [0.34, 0.33, 0.22, 0.02], n=18, amp=0.05, tint=(0.40, 0.17, 0.10), tip=(1.25, 0.98, 0.52))
    p.blob("glow_amber", 0.10, (0.40, -1.10, 0.05), amp=0, sub=3)
    for k in range(9):
        a = PI + (k - 4) * 0.46
        p.petal("petal", 0.95, 0.24, (0.05, 0.72, 0.10 - 0.02 * abs(k - 4)), (0.42, 0, a), curl=0.28, tint=RUST, tip=GOLD, seed=k)
    for s in (-1, 1):
        p.tube("bark", [(s * 0.10, 0.95, 0), (s * 0.42, 1.12, 0.1), (s * 0.70, 0.98, 0.0)], [0.12, 0.08, 0.02], tint=(1.3, 1.1, 0.7))
    return [p], (0.35, -0.30, 1)


def hornet(p, at, k, a, up=0.3):
    """A small, round, striped rocket with wings."""
    m = Matrix.Translation(at) @ Matrix.Rotation(a, 4, "Z") @ Matrix.Rotation(up, 4, "X") @ Matrix.Scale(k, 4)
    q = Part("tmp")
    for i, (y, r, t) in enumerate(((-0.62, 0.15, (0.3, 0.2, 0.2)), (-0.42, 0.27, (1.1, 0.62, 0.06)), (-0.20, 0.33, (0.25, 0.18, 0.2)), (0.02, 0.33, (1.1, 0.66, 0.08)), (0.24, 0.27, (0.3, 0.2, 0.2)))):
        q.blob("chitin" if i % 2 == 0 else "petal", r, (0, y, 0), (1, 0.62, 0.95), amp=0.03, sub=3, tint=t)
    q.blob("petal", 0.27, (0, 0.42, 0.03), (1, 0.8, 1), amp=0.30, freq=4.0, sub=4, tint=(0.95, 0.55, 0.16))
    q.blob("chitin", 0.20, (0, 0.66, 0.02), (1.1, 0.8, 0.9), amp=0.02, sub=3, tint=(0.5, 0.35, 0.3))
    q.tube("chitin", [(0, -0.68, 0), (0, -0.95, -0.02)], [0.05, 0.005], n=8, steps=4, tint=(3, 2, 1))
    for s in (-1, 1):
        q.blob("glow_ruby", 0.085, (s * 0.13, 0.74, 0.08), (1, 1.2, 1), amp=0, sub=2)
        q.petal("petal", 1.0, 0.24, (s * 0.12, 0.34, 0.22), (0.35, 0, -s * 1.75), cup=0.05, vein=0.05, tint=(0.9, 0.95, 1.0), tip=(1.0, 1.0, 1.0), nu=14, nv=6)
        q.petal("petal", 0.7, 0.17, (s * 0.12, 0.18, 0.20), (0.30, 0, -s * 2.15), cup=0.05, vein=0.05, tint=(0.9, 0.95, 1.0), nu=12, nv=6)
        q.tube("chitin", [(s * 0.07, 0.80, 0.04), (s * 0.20, 1.02, 0.12), (s * 0.34, 1.08, 0.10)], [0.025, 0.02, 0.012], n=6, tint=(0.5, 0.4, 0.4))
    graft(p, q, m)


def graft(p, q, m):
    """Copies everything in part `q`, moved by `m`, into part `p`."""
    for s in q.slots:
        if s not in p.slots:
            p.slots.append(s)
    p.bm.verts.ensure_lookup_table()
    verts = [p.bm.verts.new(m @ v.co) for v in q.bm.verts]
    q.bm.verts.index_update()
    for f in q.bm.faces:
        g = p.bm.faces.new([verts[v.index] for v in f.verts])
        g.material_index, g.smooth = p.slots.index(q.slots[f.material_index]), True
        for a, b in zip(g.loops, f.loops):
            a[p.col], a[p.uv].uv = b[q.col], b[q.uv].uv
    q.bm.free()


def hornets():
    p = Part()
    p.blob("pith", 0.62, (-0.42, 0.42, -0.25), (0.92, 1.15, 0.85), amp=0.10, freq=2.4, ribs=9, rib=0.06, tint=(0.80, 0.58, 0.34), tip=(1.0, 0.82, 0.55))
    p.tube("bark", [(-1.05, 1.10, -0.3), (-0.45, 1.06, -0.25), (0.35, 1.22, -0.3)], [0.10, 0.12, 0.05], tint=(1.2, 1.0, 0.7))
    for x, y in ((-0.60, 0.40), (-0.30, 0.58), (-0.28, 0.18)):
        p.dish("pith", [(0.15, -0.02), (0.13, 0.05), (0.08, 0.02), (0.02, -0.08)], (x, y, 0.27), (0, 0, 0), n=20, amp=0.03, tint=(0.45, 0.26, 0.14))
        p.blob("glow_ruby", 0.05, (x, y, 0.25), amp=0, sub=2)
    hornet(p, (0.62, -0.10, 0.45), 0.66, -0.75)
    hornet(p, (-0.30, -0.78, 0.40), 0.52, 0.35)
    return [p], (0.10, -0.15, 1)


def lance():
    p = Part()
    p.tube("bark", [(-0.75, -1.15, 0), (-0.42, -0.62, 0.04), (-0.06, -0.08, 0.0), (0.06, 0.10, 0.0)], [0.09, 0.10, 0.12, 0.10], tint=(0.7, 1.1, 0.5))
    q = Part("tmp")
    whorl(q, "petal", 8, 0.10, 1.05, 0.27, 0.0, 0.62, curl=0.22, tint=DUSK, tip=ICE)
    whorl(q, "petal", 8, 0.08, 0.72, 0.20, 0.05, 0.95, phase=0.5, curl=0.18, tint=(0.40, 0.52, 0.95), tip=(0.9, 0.97, 1.0))
    q.blob("glow_moon", 0.20, (0, 0, 0.28), (1, 1, 1.3), amp=0, sub=4)
    q.tube("glow_moon", [(0, 0, 0.3), (0, 0, 1.0), (0, 0, 2.6)], [0.10, 0.055, 0.03], n=14, amp=0, steps=10)
    graft(p, q, Matrix.Rotation(-0.55, 4, "Z") @ Matrix.Rotation(-1.05, 4, "X"))
    p.petal("petal", 0.75, 0.2, (-0.50, -0.70, 0.05), (0.4, 0, 1.4), curl=0.25, tint=LEAF, tip=LIME)
    return [p], (0.15, -0.25, 1)


def burrs():
    p = Part()
    for at, r in (((-0.42, 0.34, 0), 0.52), ((0.55, -0.42, 0.25), 0.40)):
        p.blob("chitin", r, at, amp=0.10, freq=2.5, sub=4, tint=(1.1, 0.9, 1.4))
        spines(p, "bark", 64, r * 0.92, r * 0.75, r * 0.16, at, tint=(1.6, 1.2, 0.7), tip=(2.6, 2.2, 1.4))
        for i in range(3):
            a = TAU * i / 3 + 0.4
            p.blob("glow_teal", r * 0.27, (at[0] + r * 0.58 * math.cos(a), at[1] + r * 0.58 * math.sin(a), at[2] + r * 0.80), amp=0, sub=3)
    return [p], (0.0, -0.2, 1)


def bomb():
    p = Part()
    p.blob("flesh", 0.80, (0, 0.0, 0), (0.92, 1.05, 0.92), amp=0.04, ribs=8, rib=0.10, sub=5, tint=(1.0, 0.42, 0.20), tip=(1.6, 0.95, 0.35))
    q = Part("tmp")                                                # a crown of leaves round the stalk
    whorl(q, "petal", 7, 0.05, 0.72, 0.20, 0.0, -0.35, curl=-0.25, tint=LEAF, tip=LIME, nu=14, nv=6)
    graft(p, q, Matrix.Translation((0, 0.84, 0)) @ Matrix.Rotation(-PI / 2, 4, "X"))
    for i in range(22):
        z = 1 - 1.9 * (i + 0.5) / 22
        s = math.sqrt(max(0, 1 - z * z))
        a = i * 2.399963
        p.blob("glow_amber", 0.085, (0.70 * s * math.cos(a), 0.05 + 0.88 * z, 0.70 * s * math.sin(a)), amp=0, sub=2)
    p.tube("bark", [(0, 0.85, 0), (0.06, 1.10, 0.02), (0.24, 1.28, 0.05)], [0.10, 0.07, 0.05], tint=(1.2, 1.0, 0.6))
    p.blob("glow_ruby", 0.09, (0.28, 1.32, 0.06), amp=0, sub=3)
    return [p], (0.2, 0.15, 1)


def seedling(p, m, k=1.0):
    """The ship as a plain winged seed."""
    q = Part("tmp")
    q.blob("petal", 0.46, (0, 0.02, 0.05), (0.86, 2.0, 0.78), amp=0.06, ribs=7, rib=0.07, tint=LIME, tip=CREAM)
    q.blob("chitin", 0.34, (0, -0.52, 0.10), (1.15, 1.4, 0.9), amp=0.08, seed=2)
    q.blob("glow_teal", 0.17, (0, 0.36, 0.34), (0.85, 1.9, 0.5), amp=0.04, sub=3)
    for s in (-1, 1):
        q.petal("petal", 1.45, 0.46, (s * 0.26, -0.02, 0.03), (0, 0, -s * 1.95), curl=0.04, cup=0.10, ruffle=0.03, belly=0.66, tint=GOLD, tip=(0.95, 0.96, 0.62), vein=0.05)
        q.petal("petal", 0.95, 0.26, (s * 0.26, 0.10, 0.08), (0, 0, -s * 1.45), curl=0.10, cup=0.12, ruffle=0.03, tint=LEAF, tip=LIME, vein=0.04)
        q.tube("bark", [(s * 0.26, -0.02, 0.07), (s * 0.81, -0.12, 0.12), (s * 1.38, -0.40, 0.10)], [0.085, 0.055, 0.02], n=9, tint=(1.6, 1.3, 0.9))
        q.tube("bark", [(s * 0.10, 0.76, 0.04), (s * 0.24, 1.10, 0.05), (s * 0.17, 1.42, 0.06)], [0.085, 0.055, 0.035], tint=(1.5, 1.3, 1.0))
        q.blob("glow_amber", 0.075, (s * 0.17, 1.46, 0.06), amp=0.0, sub=2)
    graft(p, q, m @ Matrix.Scale(k, 4))


def husk():
    p = Part()
    seedling(p, Matrix.Rotation(-0.35, 4, "Z"), 0.62)
    shell = Part("shell")
    shell.blob("resin", 1.18, amp=0.035, freq=1.6, sub=5)
    return [p, (shell, amber_skin("husk", (1.0, 0.62, 0.20)))], (0.1, -0.2, 1)


def sap():
    p = Part()
    p.tube("bark", [(-1.0, 0.95, -0.05), (-0.35, 0.80, 0.02), (0.30, 0.92, 0.0), (0.95, 0.72, -0.05)], [0.16, 0.21, 0.19, 0.09], tint=(1.1, 0.95, 0.7))
    p.petal("petal", 0.8, 0.22, (0.55, 0.82, 0.10), (0.4, 0, -0.9), curl=0.25, tint=LEAF, tip=LIME)
    p.petal("petal", 0.6, 0.18, (-0.70, 0.92, 0.10), (0.4, 0, 0.5), curl=0.25, tint=LEAF, tip=LIME)
    p.blob("glow_amber", 0.27, (0.0, -0.42, 0), (1, 1.1, 1), amp=0.05, sub=3)
    drop = Part("drop")
    prof = [(max(0.0, q.x), q.y) for q in M.spline([(x, y, 0) for x, y in ((0.0, 0.0), (0.05, 0.06), (0.10, 0.22), (0.20, 0.50), (0.36, 0.84), (0.52, 1.14), (0.55, 1.36), (0.44, 1.56), (0.24, 1.68), (0.0, 1.72))], 60)]
    drop.dish("resin", prof, (0.0, 0.72, 0.0), (PI / 2, 0, 0), n=48, amp=0.01)
    small = Part("small")
    small.dish("resin", [(r * 0.42, z * 0.42) for r, z in prof], (-0.62, 0.70, 0.05), (PI / 2, 0, 0), n=36, amp=0.01)
    skin = amber_skin("sap", (1.0, 0.55, 0.10), dense=2.0)
    return [p, (drop, skin), (small, skin)], (0.15, 0.05, 1)


def breath():
    """Two leaves that breathe like lungs."""
    p = Part()
    p.tube("bark", [(0, 1.15, 0), (0, 0.80, 0.03), (0, 0.42, 0.05)], [0.13, 0.12, 0.11], tint=(1.0, 1.1, 0.7))
    for s in (-1, 1):
        p.petal("petal", 1.75, 0.60, (s * 0.16, 0.66, -0.05), (0.0, s * 0.10, PI + s * 0.42), curl=0.0, cup=-0.35, belly=0.58, ruffle=0.03, tint=(0.10, 0.42, 0.38), tip=(0.35, 0.85, 0.70), vein=0.02, nu=26, nv=14, thick=0.12)
        trunk = [(0, 0.45, 0.14), (s * 0.26, 0.16, 0.24), (s * 0.50, -0.30, 0.27), (s * 0.62, -0.78, 0.20)]
        p.tube("glow_teal", trunk, [0.055, 0.05, 0.035, 0.012], n=8, amp=0)
        for a, b in (((s * 0.26, 0.16, 0.24), (s * 0.62, 0.10, 0.20)), ((s * 0.38, -0.08, 0.26), (s * 0.16, -0.42, 0.22)), ((s * 0.44, -0.18, 0.27), (s * 0.82, -0.28, 0.18)), ((s * 0.52, -0.40, 0.27), (s * 0.32, -0.74, 0.21))):
            mid = tuple((x + y) / 2 + d for x, y, d in zip(a, b, (0, 0.04, 0.03)))
            p.tube("glow_teal", [a, mid, b], [0.032, 0.022, 0.008], n=6, amp=0, steps=6)
            p.blob("glow_teal", 0.045, b, amp=0, sub=2)
    return [p], (0.0, -0.1, 1)


def repair():
    p = Part()
    p.tube("bark", [(0, -1.10, 0), (0, -0.75, 0), (0, -0.40, 0)], [0.60, 0.50, 0.46], n=24, amp=0.18, freq=2.2, steps=12, tint=(1.0, 0.9, 0.7))
    p.dish("pith", [(0.0, 0.03), (0.15, 0.02), (0.30, 0.03), (0.42, 0.0), (0.46, -0.08)], (0, -0.36, 0), (-PI / 2, 0, 0), n=40, amp=0.03, tint=(1.0, 0.82, 0.55), tip=(0.7, 0.45, 0.25))
    p.tube("petal", [(0.02, -0.40, 0.10), (-0.05, 0.05, 0.14), (0.04, 0.42, 0.10)], [0.075, 0.06, 0.045], tint=LIME, tip=LIME)
    for s, l, r in ((-1, 1.05, 0.95), (1, 0.90, 0.80)):
        p.petal("petal", l, 0.34, (0.02, 0.38, 0.10), (0.45, 0, s * r), curl=0.28, cup=0.2, tint=(0.24, 0.62, 0.16), tip=(0.70, 0.98, 0.34), nu=24, nv=12)
    p.petal("petal", 0.42, 0.13, (0.03, 0.42, 0.12), (0.25, 0, -0.1), curl=0.1, tint=LIME, tip=CREAM)
    for x, y in ((-0.30, -0.34), (0.26, -0.33), (0.05, -0.30)):
        p.blob("glow_amber", 0.065, (x, y, 0.30), amp=0, sub=2)
    p.blob("moss", 0.36, (0.38, -1.0, 0.30), (1.3, 0.5, 0.9), amp=0.3, tint=(1.2, 1.5, 0.7))
    return [p], (0.12, 0.35, 1)


def life():
    p = Part()
    seedling(p, Matrix.Rotation(-0.45, 4, "Z") @ Matrix.Rotation(-0.35, 4, "X") @ Matrix.Rotation(0.25, 4, "Y"), 0.85)
    return [p], (0.0, 0.0, 1)


def nectar():
    p = Part()
    p.blob("glow_amber", 0.55, (0, 0, 0.16), amp=0.03, sub=4)
    whorl(p, "petal", 6, 0.22, 1.0, 0.34, -0.05, 0.35, tint=LEAF, tip=LIME)
    whorl(p, "petal", 6, 0.22, 0.70, 0.24, 0.02, 0.55, phase=0.5, tint=GOLD, tip=CREAM)
    return [p], (0.0, -0.25, 1)


ITEMS = {"thorns": thorns, "spines": spines_, "backthorn": backthorn, "hornets": hornets, "lance": lance, "burrs": burrs, "bomb": bomb,
         "husk": husk, "sap": sap, "breath": breath, "repair": repair, "life": life, "nectar": nectar}


# --- studio -----------------------------------------------------------------------

def scene(w, h, samples, clear):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "METAL"
    prefs.get_devices()
    for d in prefs.devices:
        d.use = True
    s.cycles.device = "GPU"
    s.cycles.samples = samples // 8 if DRAFT else samples
    s.cycles.use_denoising = True
    s.cycles.caustics_reflective = s.cycles.caustics_refractive = False
    k = 50 if DRAFT else 100
    s.render.resolution_x, s.render.resolution_y, s.render.resolution_percentage = w, h, k
    s.render.film_transparent = clear
    s.render.image_settings.file_format = "PNG"
    s.render.image_settings.color_mode = "RGBA" if clear else "RGB"
    s.render.image_settings.color_depth = "8"
    s.render.image_settings.compression = 90
    s.view_settings.view_transform = "Standard"        # keeps amber amber
    s.world = bpy.data.worlds.new("w")
    s.world.use_nodes = True
    return s


def sky(color, strength):
    b = next(n for n in bpy.context.scene.world.node_tree.nodes if n.type == "BACKGROUND")
    b.inputs[0].default_value, b.inputs[1].default_value = (*color, 1), strength


def lamp(kind, at, color, power, size=1.0, to=(0, 0, 0)):
    d = bpy.data.lights.new("l", kind)
    d.color, d.energy = color, power
    if kind == "AREA":
        d.size = size
    else:
        d.shadow_soft_size = size
    o = bpy.data.objects.new("l", d)
    o.location = at
    o.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.collection.objects.link(o)
    return o


def camera(at, to):
    """Looks from `at` to `to` with +Y up, as in the game."""
    c = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    back = (Vector(at) - Vector(to)).normalized()
    right = Vector((0, 1, 0)).cross(back).normalized()
    c.matrix_world = Matrix.Translation(at) @ Matrix((right, back.cross(right), back)).transposed().to_4x4()
    bpy.context.scene.collection.objects.link(c)
    bpy.context.scene.camera = c
    return c


def shoot(name):
    bpy.context.scene.render.filepath = os.path.join(OUT, name + ".png")
    bpy.ops.render.render(write_still=True)
    print("picture", name)


def item(name):
    scene(416, 416, 256, True)
    parts, look = ITEMS[name]()
    objs = []
    for p in parts:
        if isinstance(p, tuple):
            o = p[0].build()
            o.data.materials.clear()
            o.data.materials.append(p[1])
        else:
            o = p.build()
        objs.append(o)
    bpy.context.view_layer.update()
    pts = [o.matrix_world @ v.co for o in objs for v in o.data.vertices]
    d = Vector(look).normalized()
    right = Vector((0, 1, 0)).cross(d).normalized()
    up = d.cross(right)
    us, vs = [p.dot(right) for p in pts], [p.dot(up) for p in pts]
    mid = right * (min(us) + max(us)) / 2 + up * (min(vs) + max(vs)) / 2
    r = max(max(us) - min(us), max(vs) - min(vs)) / 2 * 1.06
    if name == "lance":                       # the beam may run out of the picture
        mid, r = right * 0.30 + up * 0.25, 1.45
    cam = camera(mid + d * 12, mid)
    cam.data.type, cam.data.ortho_scale = "ORTHO", 2 * r
    sky((0.35, 0.45, 0.42), 0.35)
    k = r * r
    lamp("AREA", mid + Vector((-2.2, 3.0, 3.5)) * r, (1.0, 0.86, 0.66), 270 * k, 2.0 * r, mid)
    lamp("AREA", mid + Vector((3.2, 0.8, -1.6)) * r, (0.35, 0.95, 0.90), 190 * k, 1.6 * r, mid)
    lamp("AREA", mid + Vector((-2.4, -2.6, -1.2)) * r, (1.0, 0.45, 0.16), 130 * k, 1.6 * r, mid)
    shoot(name)


# --- the hollow ----------------------------------------------------------------------

def lantern(p, x, top, y, z, r=0.34, k=1.0):
    """A fruit that glows, hanging on its vine."""
    p.tube("bark", [(x + 0.2, top, z), (x - 0.05, (top + y) / 2, z), (x, y + r, z)], [0.05, 0.035, 0.03], n=7, tint=(0.9, 1.0, 0.5))
    p.blob("glow_amber", r * 0.86, (x, y, z), (0.9, 1.15, 0.9), amp=0.04, sub=3)
    for i in range(6):
        a = TAU * i / 6
        p.petal("petal", r * 2.0, r * 0.52, (x + r * 0.2 * math.cos(a), y + r * 1.05, z + r * 0.2 * math.sin(a)), (PI - 0.50, 0, 0), curl=-0.12, tint=RUST, tip=GOLD, nu=10, nv=6, seed=i)
        # Turn the leaf just added round the fruit.
        n = 2 * 11 * 7
        p.bm.verts.ensure_lookup_table()
        m = Matrix.Translation((x, 0, z)) @ Matrix.Rotation(a, 4, "Y") @ Matrix.Translation((-x, 0, -z))
        for v in p.bm.verts[-n:]:
            v.co = m @ v.co
    lamp("POINT", (x, y - r * 0.4, z + r * 1.6), (1.0, 0.58, 0.22), 55 * k, 0.3)


def grafter(p, o):
    """The keeper of the hollow: old root, older eyes, a hood of leaves and a very steady hand."""
    o = Vector(o)
    at = lambda x, y, z: tuple(o + Vector((x, y, z)))
    wood, pale = (0.95, 0.80, 0.62), (1.5, 1.25, 0.95)
    # Body: a braid of roots rising into a hunched back.
    for i in range(9):
        a = TAU * i / 9
        r = 0.85 + 0.15 * math.sin(i * 2.1)
        p.tube("bark", [at(1.45 * r * math.cos(a), -4.2, 1.0 * r * math.sin(a)), at(1.05 * math.cos(a + 0.5), -2.2, 0.8 * math.sin(a + 0.5)),
                        at(0.80 * math.cos(a + 1.0), -0.7, 0.62 * math.sin(a + 1.0) - 0.1), at(0.35 * math.cos(a + 1.3) + 0.12, 0.45, 0.3 * math.sin(a + 1.3) + 0.15)],
               [0.42, 0.46, 0.40, 0.24], n=14, amp=0.16, freq=1.8, seed=i, tint=wood)
    p.blob("bark", 1.02, at(-0.08, -0.55, -0.15), (1.25, 0.95, 0.9), amp=0.16, seed=4, tint=wood)
    # A mantle of moss with mushrooms on the shoulder.
    p.blob("moss", 1.05, at(-0.10, -0.25, -0.25), (1.42, 0.62, 0.98), amp=0.28, freq=2.0, sub=5, seed=8, tint=(1.1, 1.35, 0.7))
    for x, z, h, r in ((-1.15, 0.45, 0.62, 0.30), (-0.86, 0.72, 0.40, 0.20), (-1.38, 0.15, 0.40, 0.19)):
        q = Part("tmp")
        mushroom(q, 0, 0, 0, h, r, (0, 0, 0), x, (0.95, 0.34, 0.16), CREAM)
        graft(p, q, Matrix.Translation(at(x, 0.12, z)) @ Matrix.Rotation(-PI / 2, 4, "X"))
    # Head, leaning towards the visitor.
    h = lambda x, y, z: at(x + 0.28, y + 1.22, z + 0.62)
    p.blob("bark", 0.78, h(0, 0, 0), (0.98, 1.12, 0.92), amp=0.10, freq=1.8, sub=5, seed=11, tint=pale)
    p.tube("bark", [h(0, 0.10, 0.62), h(0.02, -0.12, 0.92), h(0.04, -0.34, 0.90)], [0.17, 0.19, 0.12], n=14, tint=pale)   # nose
    for s in (-1, 1):
        p.blob("chitin", 0.29, h(s * 0.33, 0.16, 0.52), amp=0.03, sub=4, tint=(0.35, 0.28, 0.25))
        p.blob("glow_amber", 0.225, h(s * 0.33, 0.15, 0.66), amp=0, sub=4)
        p.blob("chitin", 0.095, h(s * 0.31, 0.13, 0.855), (0.75, 1.25, 0.6), amp=0, sub=3, tint=(0.05, 0.04, 0.04))
        # Heavy lids and mossy brows make it look kind and a little tired.
        p.blob("bark", 0.27, h(s * 0.33, 0.29, 0.60), (1.18, 0.52, 1.12), amp=0.08, freq=2.5, sub=4, rot=(0.30, 0, -s * 0.16), tint=pale)
        p.tube("moss", [h(s * 0.08, 0.46, 0.78), h(s * 0.36, 0.56, 0.80), h(s * 0.72, 0.36, 0.52)], [0.09, 0.13, 0.05], n=10, amp=0.5, freq=3.0, tint=(1.7, 1.8, 1.1))
        p.tube("bark", [h(s * 0.52, -0.22, 0.50), h(s * 0.28, -0.42, 0.74), h(0, -0.46, 0.80)], [0.05, 0.065, 0.055], n=8, tint=(0.8, 0.6, 0.45))           # smile
    for i in range(24):                                                    # beard of lichen
        a = (i - 11.5) / 11.5
        l = 1.25 - 0.55 * a * a + 0.22 * math.sin(i * 2.7)
        x, z = 0.60 * a, 0.62 - 0.35 * a * a
        p.tube("moss", [h(x, -0.52, z), h(x * 1.05 + 0.05 * math.sin(i), -0.52 - l * 0.5, z + 0.18), h(x * 0.8 + 0.10 * math.sin(i * 1.7), -0.52 - l, z + 0.08)],
               [0.10, 0.075, 0.015], n=8, amp=0.4, freq=3.0, seed=i, tint=(1.6, 1.8, 1.2), tip=(2.3, 2.5, 1.8))
    for i in range(12):                                                    # hood of leaves, parted over the face
        a = (i - 5.5) / 5.5
        p.petal("petal", 1.55 - 0.25 * abs(a), 0.42, h(0.08 * a, 0.72 - 0.10 * abs(a), -0.18 + 0.25 * (i % 2)), (0.75 + 0.2 * (i % 2), 0, a * 2.15), curl=-0.40, cup=0.25, tint=(0.13, 0.34, 0.10), tip=(0.58, 0.80, 0.24), seed=i, nu=22, nv=10)
    p.tube("bark", [h(0, 0.70, 0), h(0.10, 1.10, -0.02), h(0.36, 1.36, 0.06)], [0.13, 0.08, 0.03], tint=(0.8, 1.1, 0.5))
    p.blob("glow_teal", 0.10, h(0.40, 1.40, 0.07), amp=0, sub=3)
    # Arms: one hand on the bench, the other holding a grafting thorn up to the light.
    def hand(w, d, side, curl):
        w, d = Vector(w), Vector(d).normalized()
        across = d.cross(Vector((0, 0, 1))).normalized()
        p.blob("bark", 0.20, w, (1, 1, 0.8), amp=0.12, sub=3, tint=pale)
        for k in range(4):
            b = across * (k - 1.5) * 0.11
            p.tube("bark", [w + b, w + b * 1.7 + d * 0.32 + Vector((0, 0.05, 0.06)), w + b * 1.9 + d * 0.62 + Vector((0, -curl, 0.02))], [0.085, 0.065, 0.025], n=8, amp=0.15, seed=k, tint=pale)
    p.tube("bark", [at(0.95, -0.25, 0.2), at(1.72, -1.15, 0.8), at(1.75, -1.95, 1.55)], [0.30, 0.23, 0.17], n=14, amp=0.2, tint=wood)
    hand(at(1.78, -2.02, 1.65), (0.6, -0.15, 0.7), 1, 0.12)
    p.tube("bark", [at(-1.10, -0.35, 0.3), at(-1.62, -1.45, 1.15), at(-0.72, -1.05, 1.95)], [0.30, 0.23, 0.16], n=14, amp=0.2, seed=3, tint=wood)
    hand(at(-0.66, -1.00, 2.0), (0.8, 0.5, 0.3), -1, 0.1)
    p.tube("chitin", [at(-0.45, -1.10, 2.12), at(-0.05, -0.62, 2.22), at(0.26, -0.16, 2.26)], [0.07, 0.05, 0.012], n=10, tint=(1.8, 1.3, 0.7), tip=(3, 2.4, 1.2))
    p.blob("glow_teal", 0.055, at(0.28, -0.13, 2.27), amp=0, sub=2)


def hollow():
    """Inside an old tree. The left is the Grafter's bench, the right stays calm for the cards."""
    s = scene(1920, 1080, 320, False)
    p = Part()
    # The walls: a long hollow seen from inside, folded like bark.
    verts, cols, faces = [], [], []
    nu, nv = 260, 90
    for i in range(nu + 1):
        a = TAU * i / nu
        for j in range(nv + 1):
            t = j / nv
            z = 9 - 24 * t
            fold = 0.75 * math.sin(a * 9 + 1.7 * math.sin(z * 0.35)) + 0.45 * math.sin(a * 23 + z * 0.5)
            r = 1.0 - 0.42 * max(0, t - 0.45) * 1.8
            q = Vector((11.2 * r * math.cos(a), 6.9 * r * math.sin(a) + 0.4, z))
            k = 1 + (0.055 * fold + 0.16 * fbm(q, 0.28, 3) + 0.05 * fbm(q, 1.1, 5))
            verts.append(Vector((q.x * k, q.y * k, z)))
            shade = 0.75 + 0.35 * fbm(q, 0.5, 9)
            cols.append((0.85 * shade, 0.74 * shade, 0.60 * shade))
    for i in range(nu):
        for j in range(nv):
            a, b = i * (nv + 1) + j, (i + 1) * (nv + 1) + j
            faces.append((a, b, b + 1, a + 1))
    p.add("bark", verts, faces, cols)
    p.blob("bark", 7.0, (0, 0, -17), (1.4, 1, 0.3), amp=0.3, freq=2, tint=(0.5, 0.42, 0.34))
    # Roots that arch through the room.
    for i, (x0, x1, z, r) in enumerate(((-11.0, -9.9, 1.0, 0.75), (9.6, 8.2, 0.5, 0.85), (-3.2, -1.4, -7.0, 0.55), (6.6, 4.2, -8.5, 0.6), (1.0, 3.0, -11, 0.5), (10.2, 7.4, 4.0, 0.42))):
        p.tube("bark", [(x0, 7.2, z), (x1, 3.6, z + 0.8), (x1 + 0.4, 0.2, z + 0.5), (x0, -3.6, z + 0.2), (x0 + 0.5, -6.5, z + 1.2)], [r * 1.4, r, r * 0.8, r, r * 1.7], n=18, amp=0.16, seed=i, steps=60, tint=(0.9, 0.78, 0.6))
    for i in range(26):                                                    # rootlets from the ceiling
        x, z, l = -8 + 16.5 * ((i * 0.618) % 1), -9 + 11 * ((i * 0.377) % 1), 1.0 + 2.2 * ((i * 0.731) % 1)
        p.tube("bark", [(x, 6.6, z), (x + 0.2 * math.sin(i), 6.2 - l * 0.6, z + 0.1), (x + 0.4 * math.sin(i * 2), 5.6 - l, z)], [0.07, 0.045, 0.008], n=6, tint=(1.0, 0.85, 0.6))
    # Moss, ferns and mushrooms on the floor.
    verts, cols, faces = [], [], []
    for i in range(121):
        for j in range(81):
            x, z = -13 + 26 * i / 120, 8 - 22 * j / 80
            y = -4.75 + 0.55 * fbm((x, 0, z), 0.35, 2) + 0.18 * fbm((x, 0, z), 1.6, 4) + 0.012 * x * x
            verts.append(Vector((x, y, z)))
            cols.append(lerp((0.65, 0.85, 0.45), (1.2, 1.4, 0.7), 0.5 + 0.5 * fbm((x, 0, z), 0.8, 6)))
    for i in range(120):
        for j in range(80):
            a = i * 81 + j
            faces.append((a, a + 81, a + 82, a + 1))
    p.add("moss", verts, faces, cols)
    for i, (x, z, h, r) in enumerate(((-8.6, 3.2, 1.3, 0.75), (-7.7, 3.8, 0.8, 0.46), (-9.1, 4.2, 0.6, 0.36), (8.6, 2.4, 1.5, 0.85), (7.6, 3.2, 0.9, 0.5), (9.3, 3.7, 0.7, 0.42), (0.9, -3.5, 1.1, 0.6), (1.8, -3.0, 0.7, 0.4), (5.4, -5.0, 1.4, 0.8), (4.4, -4.2, 0.8, 0.44))):
        q = Part("tmp")
        mushroom(q, 0, 0, 0, h, r, (0, 0, 0), i, (0.25, 0.75, 0.70) if i % 3 else (0.95, 0.34, 0.16), CREAM)
        q.blob("glow_teal" if i % 3 else "glow_amber", r * 0.22, (0, 0, h - 0.20 * r), (1.6, 1.6, 0.5), amp=0, sub=2)
        graft(p, q, Matrix.Translation((x, -4.6 + 0.012 * x * x, z)) @ Matrix.Rotation(-PI / 2, 4, "X"))
        lamp("POINT", (x, -4.7 + 0.012 * x * x + h * 0.75, z + 0.4), TEAL if i % 3 else AMBER, 7, 0.15)
    # Shelves of bracket fungus with gourds on them, far back on the right.
    for i, (x, y, z, r) in enumerate(((5.6, 1.6, -7.5, 1.3), (7.0, -0.6, -6.5, 1.5), (3.6, -0.1, -10.0, 1.3), (-6.9, 0.9, -5.5, 1.2))):
        p.dish("pith", [(0.02, 0.10), (r * 0.6, 0.12), (r, 0.0), (r * 0.8, -0.16), (0.02, -0.24)], (x, y, z), (-PI / 2, 0, 0), n=40, amp=0.10, lobes=5, lobe=0.10, tint=(0.75, 0.52, 0.34), tip=(1.0, 0.86, 0.62))
        for k in range(3):
            q = (x + (k - 1) * 0.62, y + 0.42, z + 0.35)
            p.blob("glow_ruby" if (i + k) % 3 == 0 else "glow_teal" if (i + k) % 3 == 1 else "glow_amber", 0.17, (q[0], q[1] - 0.05, q[2] + 0.12), amp=0.05, sub=3)
            p.blob("chitin", 0.30, q, (0.85, 1.2, 0.75), amp=0.05, ribs=6, tint=(1.5, 1.1, 0.7))
    # The bench: a cut trunk, its rings worn smooth.
    bx, bz = -5.35, 2.2
    p.tube("bark", [(bx, -6.0, bz), (bx, -4.2, bz), (bx, -2.72, bz)], [2.6, 2.15, 2.05], n=48, amp=0.10, freq=2.6, steps=22, tint=(0.95, 0.82, 0.62))
    p.dish("pith", [(0.0, 0.0), (0.4, 0.02), (0.8, -0.01), (1.2, 0.03), (1.6, 0.0), (1.95, 0.02), (2.05, -0.10)], (bx, -2.52, bz), (-PI / 2, 0, 0), n=72, amp=0.02, tint=(0.95, 0.74, 0.46), tip=(0.62, 0.40, 0.22))
    grafter(p, (-5.45, 0.95, 0.1))
    for args in ((-8.6, 7, 3.6, -1.0, 0.40, 1.3), (-2.4, 7, 3.6, 0.0, 0.36, 1.5), (0.8, 7, 4.3, -4.5, 0.34, 1.2), (4.6, 7, 3.7, -6.5, 0.36, 1.2), (8.2, 7, 3.3, -3.0, 0.40, 1.0), (2.6, 7, 2.4, -10.5, 0.34, 1.6), (-4.6, 7, 4.4, -6.0, 0.30, 1.2)):
        x, top, y, z, r, k = args
        lantern(p, x, top, y, z, r, k)
    p.build()
    sky((0.10, 0.16, 0.15), 0.25)
    lamp("AREA", (-1.6, 4.4, 7.5), (1.0, 0.80, 0.55), 640, 2.5, (-5.2, 0.6, 0))        # on the Grafter
    lamp("AREA", (-10.0, 3.0, -3.0), (0.35, 0.95, 0.85), 520, 2.0, (-5.4, 1.4, 0))         # its rim
    lamp("AREA", (3.5, 5.5, -13.5), (0.95, 0.75, 0.40), 700, 3.5, (2, -3, -6))         # light at the end of the hollow
    haze = s.world.node_tree
    v = haze.nodes.new("ShaderNodeVolumeScatter")
    v.inputs["Color"].default_value, v.inputs["Density"].default_value, v.inputs["Anisotropy"].default_value = (0.9, 0.95, 0.85, 1), 0.012, 0.4
    haze.links.new(v.outputs[0], next(n for n in haze.nodes if n.type == "OUTPUT_WORLD").inputs["Volume"])
    cam = camera((0, 0.2, 14.5), (0, 0.0, 0))
    cam.data.sensor_fit, cam.data.angle = "VERTICAL", math.radians(42)
    cam.data.dof.use_dof, cam.data.dof.focus_distance, cam.data.dof.aperture_fstop = True, 14.0, 0.20
    shoot("hollow")


# --- the old tree's rings ---------------------------------------------------------------

def rings():
    """A slice of the oldest tree. The high score table turns it slowly, so it is a round picture on nothing."""
    s = scene(1600, 1600, 200, True)
    p = Part()
    n, radii = 720, 330
    verts, cols, faces, glow = [], [], [], []
    edge = lambda a: 1 + 0.035 * math.sin(3 * a + 0.6) + 0.022 * math.sin(7 * a) + 0.012 * math.sin(17 * a + 1.1)
    for j in range(radii + 1):
        t = j / radii
        for i in range(n):
            a = TAU * i / n
            q = polar(4.55 * t * (1 + (edge(a) - 1) * t), a)
            wob = t + 0.010 * fbm((q.x, q.y, 0), 0.9, 1) + 0.004 * fbm((q.x, q.y, 0), 3.5, 4)
            year = wob * 34 + 1.4 * math.sin(wob * 21)
            ring = abs(math.sin(year * PI)) ** 0.45                                  # soft summers, hard winters
            crack = max(0.0, 1 - abs(math.sin((a - 0.9) * 0.5)) * 34 / (0.25 + t)) + 0.8 * max(0.0, 1 - abs(math.sin((a - 3.6) * 0.5)) * 46 / (0.2 + t)) * (t > 0.3)
            verts.append(Vector((q.x, q.y, 0.06 * ring - 0.34 * crack + 0.02 * fbm((q.x, q.y, 0), 2.2, 7))))
            c = lerp((0.30, 0.13, 0.05), lerp((1.05, 0.66, 0.32), (0.80, 0.42, 0.18), t), ring)
            cols.append(tuple(x * (1 - 0.85 * crack) for x in c))
    for j in range(radii):
        for i in range(n):
            a, b = j * n + i, j * n + (i + 1) % n
            faces.append((a, b, b + n, a + n))
    p.add("pith", verts, faces, cols)
    # Bark all round, with moss, sap that glows in the cracks, and a few small mushrooms.
    m = 260
    verts, cols, faces = [], [], []
    for i in range(m):
        a = TAU * i / m
        for k in range(13):
            u = k / 12
            r = 4.50 * edge(a) + 0.56 * math.sin(u * PI / 2) ** 0.6
            r *= 1 + 0.022 * math.sin(a * 41 + 2 * math.sin(a * 5)) * u + 0.035 * fbm(polar(4.5, a, u * 2), 1.7, 3) * u
            verts.append(polar(r, a, 0.20 * math.sin(u * PI) + 0.05 - 1.1 * max(0, u - 0.55)))
            cols.append((0.95, 0.80, 0.62))
    for i in range(m):
        for k in range(12):
            a, b = i * 13 + k, ((i + 1) % m) * 13 + k
            faces.append((a, a + 1, b + 1, b))
    p.add("bark", verts, faces, cols)
    for i in range(46):
        a = i * 2.399963
        if math.sin(a * 2 + 0.5) < -0.15:
            continue
        p.blob("moss", 0.30 + 0.16 * math.sin(i * 1.3), polar(4.86 * edge(a), a, 0.12), (1.3, 1.0, 0.55), amp=0.35, freq=2.4, sub=4, seed=i, tint=(1.1, 1.4, 0.65), rot=(0, 0, a))
    for a, r in ((0.55, 0.42), (0.68, 0.28), (2.45, 0.46), (2.60, 0.30), (2.32, 0.24), (4.35, 0.40), (4.48, 0.26), (5.6, 0.34)):
        q = Part("tmp")
        mushroom(q, 0, 0, 0, 0.45 + r * 0.5, r, (0, 0, 0), a, (0.22, 0.72, 0.68), CREAM)
        q.blob("glow_teal", r * 0.3, (0, 0, 0.45 + r * 0.42), (1.8, 1.8, 0.4), amp=0, sub=2)
        d = polar(1, a)
        graft(p, q, Matrix.Translation(d * 4.85) @ Vector((0, 0, 1)).rotation_difference(d + Vector((0, 0, 0.9))).to_matrix().to_4x4())
    for k, (a, r0, r1) in enumerate(((0.9, 0.5, 4.5), (3.6, 1.7, 4.4))):
        p.tube("glow_amber", [polar(r0 + (r1 - r0) * i / 8, a + 0.006 * math.sin(i * 2 + k), -0.16) for i in range(9)], [0.012, 0.030, 0.040, 0.050], n=8, amp=0.3)
    p.blob("glow_amber", 0.14, (0, 0, 0.0), (1, 1, 0.5), amp=0.1, sub=3)
    p.build()
    sky((0.30, 0.38, 0.36), 0.35)
    # Lit from all round: the slice turns, and light that turns along would look wrong.
    lamp("AREA", (0, 0, 9), (1.0, 0.84, 0.62), 520, 5.0)
    for i in range(3):
        a = TAU * i / 3 + 0.4
        lamp("AREA", polar(8, a, 3.0), ((1.0, 0.55, 0.22), (0.35, 0.95, 0.88), (1.0, 0.80, 0.50))[i], 300, 3.0)
    cam = camera((0, 0, 20), (0, 0, 0))
    cam.data.type, cam.data.ortho_scale = "ORTHO", 10.9
    shoot("rings")


asked = [a for a in argv if not a.startswith("--")] or [*ITEMS, "hollow", "rings"]
for name in asked:
    if name in ITEMS:
        item(name)
    else:
        {"hollow": hollow, "rings": rings}[name]()
