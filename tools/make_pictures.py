"""Renders the pictures of the Grafter's Hollow, of the high score table, of the settings, of the overview of all regions, and of the two worlds on the title screen.

Run:  Blender -b --factory-startup --python-exit-code 1 -P tools/make_pictures.py [-- [--draft] name ...]

Names are the upgrades (thorns, spines, ...), the gifts (bark, bitter, ...), nectar, rings, the worlds (living, bionic), and who minds the hollow (grafter, widow, bonesetter, leech).
For the settings: roots, cap, bead, way, and what each piece of music is about (tune_jungle, tune_boss_jungle, tune_skin, ...).
For the overview of the regions: each of them in a drop (drop_jungle, drop_skin, ...). Without a name all are made.
--draft renders small and rough, to look at the composition. Everything is built with the helpers
of make_models.py and wears the same surfaces as the game, so a picture shows what grows on the ship.
"""
import math
import os
import random
import sys

import bpy
from mathutils import Matrix, Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import make_bionic as B
import make_models as M
from make_models import BONE, CREAM, DUSK, GOLD, ICE, LEAF, LIME, MAGENTA, PI, PLUM, ROSE, RUST, TAU, Part, fbm, graft, lerp, mushroom, polar, spines, spline, whorl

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
    # In the bionic world what flies is brighter than the land below it. Both wear the same textures.
    shade = 1.6 if name.startswith("near_") else 0.7 if name.startswith("deep_") else 1.0
    name = name.removeprefix("near_").removeprefix("deep_")
    m.use_nodes = True
    nt = m.node_tree
    b = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
    link = nt.links.new
    vc = nt.nodes.new("ShaderNodeVertexColor")
    vc.layer_name = "Col"
    if emit and name not in ("lava", "lumen"):
        b.inputs["Base Color"].default_value = (*color, 1)
        b.inputs["Roughness"].default_value = 0.25
        b.inputs["Emission Color"].default_value = (*color, 1)
        # Bright in the middle and darker at the rim, like a lit drop.
        facing = nt.nodes.new("ShaderNodeLayerWeight")
        facing.inputs[0].default_value = 0.35
        glow = nt.nodes.new("ShaderNodeMapRange")
        glow.inputs["To Min"].default_value, glow.inputs["To Max"].default_value = 1.5 * shade, 0.35 * shade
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
    if shade != 1.0:
        lift = nt.nodes.new("ShaderNodeVectorMath")
        lift.operation = "SCALE"
        lift.inputs["Scale"].default_value = shade
        link(mul.outputs[0], lift.inputs[0])
        mul = lift
    link(mul.outputs[0], b.inputs["Base Color"])
    split = nt.nodes.new("ShaderNodeSeparateColor")
    link(texture("orm", True), split.inputs[0])
    link(split.outputs[1], b.inputs["Roughness"])
    if name in B.HARD:
        link(split.outputs[2], b.inputs["Metallic"])
    if name == "lumen":
        lit = nt.nodes.new("ShaderNodeVectorMath")
        lit.operation = "MULTIPLY"
        lit.inputs[1].default_value = B.M.MATS["glow_signal"][0]
        link(texture("e", False), lit.inputs[0])
        link(lit.outputs[0], b.inputs["Emission Color"])
        b.inputs["Emission Strength"].default_value = 2.5
    bump = nt.nodes.new("ShaderNodeNormalMap")
    link(texture("n", True), bump.inputs["Color"])
    link(bump.outputs[0], b.inputs["Normal"])
    if name in ("petal", "flesh", "pith"):
        b.inputs["Subsurface Weight"].default_value = 0.35
        b.inputs["Subsurface Scale"].default_value = 0.08
    return m


M.material = surface


def amber_skin(name, color, rough=0.06, dense=1.0):
    """Clear resin: what a drop of sap or a gourd window is made of."""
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


def living_skin(name, color, cells=1.45):
    """The shield as it is in flight: clear in the middle, bright at the edge and along the walls between its cells."""
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.clear()
    new, link = nt.nodes.new, nt.links.new

    def math_node(op, a, b):
        n = new("ShaderNodeMath")
        n.operation = op
        for i, v in enumerate((a, b)):
            if isinstance(v, (int, float)):
                n.inputs[i].default_value = v
            else:
                link(v, n.inputs[i])
        return n.outputs[0]

    where = new("ShaderNodeTexCoord")
    walls = new("ShaderNodeTexVoronoi")
    walls.feature = "DISTANCE_TO_EDGE"
    walls.inputs["Scale"].default_value = cells
    link(where.outputs["Object"], walls.inputs["Vector"])
    wall = math_node("POWER", 2.718, math_node("MULTIPLY", walls.outputs["Distance"], -26.0))
    look = new("ShaderNodeLayerWeight")
    look.inputs["Blend"].default_value = 0.5
    edge = look.outputs["Facing"]
    rim = math_node("ADD", math_node("MULTIPLY", math_node("POWER", edge, 1.7), 0.5), math_node("MULTIPLY", math_node("POWER", edge, 7.0), 3.0))
    light = new("ShaderNodeEmission")
    light.inputs["Color"].default_value = (*color, 1)
    glow = math_node("ADD", math_node("ADD", rim, 0.05), math_node("MULTIPLY", wall, math_node("ADD", math_node("MULTIPLY", edge, 1.1), 0.30)))
    link(math_node("ADD", math_node("MULTIPLY", glow, 1.1), 0.45), light.inputs["Strength"])
    # The card shows through the picture, so what glows has to cover it.
    clear, both, out = new("ShaderNodeBsdfTransparent"), new("ShaderNodeMixShader"), new("ShaderNodeOutputMaterial")
    link(math_node("MINIMUM", glow, 1.0), both.inputs[0])
    link(clear.outputs[0], both.inputs[1])
    link(light.outputs[0], both.inputs[2])
    link(both.outputs[0], out.inputs["Surface"])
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
    shell.blob("resin", 1.18, amp=0, sub=5)
    return [p, (shell, living_skin("husk", (0.04, 0.42, 1.0)))], (0.1, -0.2, 1)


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


# --- mutations ----------------------------------------------------------------
# Gifts of the healed land. Each is tempting and a little wrong.
M.MATS["glow_violet"] = ((0.62, 0.20, 1.0), 0.4, 5)
M.MATS.setdefault("glow_blood", ((0.62, 0.0, 0.008), 0.2, 4))

def bark():
    """A seed in armour: plates of bark, grown thick and close."""
    p = Part()
    p.blob("bark", 0.80, (0, 0, 0), (0.80, 1.20, 0.75), amp=0.12, freq=2.0, tint=(0.42, 0.32, 0.24))
    for row in range(6):
        y = 0.95 - row * 0.40
        r = 0.80 * math.sqrt(max(0.05, 1 - (y / 1.18) ** 2)) + 0.06
        n = 6 + (row % 2)
        for i in range(n):
            a = (i - (n - 1) / 2) / n * 3.6 + 0.08 * row
            p.petal("bark", 0.62, 0.30, (r * math.sin(a), y + 0.20, r * math.cos(a) * 0.85), (0.62, 0, PI + a * 0.55), curl=-0.30, cup=0.35, belly=0.6, ruffle=0.06, tint=(0.95, 0.72, 0.50), tip=(0.45, 0.32, 0.24), vein=0.10, thick=0.09, nu=16, nv=8, seed=i + row * 9)
    for i in range(7):                       # sap shines through the gaps
        a = i * 2.4
        p.blob("glow_amber", 0.05, (0.55 * math.sin(a), 0.75 - 0.24 * i, 0.72), (1.6, 0.6, 0.6), amp=0.1, sub=2)
    p.petal("petal", 0.75, 0.22, (0.02, 1.10, 0.15), (0.35, 0, -0.55), curl=0.25, tint=LEAF, tip=LIME)
    p.petal("petal", 0.55, 0.17, (-0.02, 1.10, 0.15), (0.35, 0, 0.65), curl=0.25, tint=LEAF, tip=LIME)
    return [p], (0.10, 0.10, 1)


def bitter():
    """Thorns that sweat poison."""
    p = Part()
    p.blob("bark", 0.42, (0, -0.55, 0), (1.2, 0.8, 0.9), amp=0.25, tint=(0.50, 0.38, 0.42))
    for i, (a, l, lean) in enumerate(((0.0, 1.95, 0.10), (0.42, 1.55, 0.25), (-0.40, 1.65, 0.20), (0.88, 1.15, 0.30), (-0.86, 1.20, 0.35), (1.35, 0.85, 0.2), (-1.38, 0.80, 0.25))):
        d = Vector((math.sin(a), math.cos(a), lean)).normalized()
        q = Vector((0.30 * math.sin(a), -0.50 + 0.15 * math.cos(a), 0.12))
        bend = Vector((-0.10 * math.sin(a * 2), 0.05, 0))
        p.tube("chitin", [q, q + d * l * 0.45 + bend, q + d * l * 0.80 + bend * 0.6, q + d * l], [0.19, 0.15, 0.07, 0.006], n=14, amp=0.06, seed=i, tint=(0.55, 0.20, 0.50), tip=(1.6, 0.50, 1.2))
        tip = q + d * l * 0.93
        p.blob("glow_violet", 0.050, tip + Vector((0, -0.05, 0.05)), (0.8, 1.5, 0.8), amp=0, sub=2)
        if i < 5:
            p.blob("glow_violet", 0.034, tip + Vector((0.01, -0.26 - 0.05 * i, 0.06)), (0.8, 1.7, 0.8), amp=0, sub=2)
    spines(p, "chitin", 60, 0.44, 0.22, 0.020, (0, -0.55, 0), tint=(0.5, 0.22, 0.42), tip=(1.6, 0.6, 1.2))
    return [p], (0.10, 0.05, 1)


def lungs():
    """Bladders of kelp, full to bursting."""
    p = Part()
    p.tube("bark", [(0.05, -1.35, -0.1), (-0.05, -0.55, 0.0), (0.05, 0.25, 0.0), (0.0, 1.25, -0.05)], [0.10, 0.13, 0.12, 0.05], tint=(0.75, 0.9, 0.5))
    pods = []
    for i, (x, y, r) in enumerate(((-0.62, 0.42, 0.56), (0.62, 0.28, 0.60), (-0.46, -0.62, 0.42), (0.50, -0.78, 0.36), (0.12, 1.12, 0.30))):
        p.tube("bark", [(0, y - 0.25, 0), (x * 0.45, y - 0.18, 0.06), (x * 0.75, y - 0.05, 0.05)], [0.08, 0.06, 0.07], n=10, tint=(0.75, 0.9, 0.5))
        p.blob("glow_teal", r * 0.30, (x, y, 0.05), (1, 1.15, 1), amp=0.10, sub=3)
        pod = Part("pod")
        pod.blob("resin", r, (x, y, 0.05), (0.95, 1.12, 0.95), amp=0.03, sub=5)
        pods.append((pod, amber_skin(f"lung{i}", (0.10, 0.62, 0.52), dense=1.4)))
    for x, y, a, l in ((-0.10, 0.90, 0.9, 0.95), (0.10, -0.15, -1.1, 0.85), (-0.05, -1.10, 1.2, 0.80), (0.05, -1.15, -0.8, 0.70)):
        p.petal("petal", l, 0.20, (x, y, -0.18), (0.2, 0, a), curl=0.3, ruffle=0.18, waves=6, tint=(0.10, 0.35, 0.22), tip=(0.40, 0.75, 0.45))
    return [p, *pods], (0.0, 0.0, 1)


def blood():
    """One drop, so cold that it grows needles."""
    p = Part()
    for i in range(34):
        a, b = i * 2.399, math.acos(1 - 2 * (i + 0.5) / 34)
        d = Vector((math.sin(b) * math.cos(a), math.cos(b) * 0.9 - 0.15, math.sin(b) * math.sin(a)))
        q, l = Vector((0, -0.38, 0)) + d * 0.62, 0.22 + 0.34 * math.sin(i * 1.7) ** 2
        if d.y < 0.62:
            p.tube("snow", [q - d * 0.10, q + d * l * 0.5, q + d * l], [0.052, 0.038, 0.003], n=6, steps=5, amp=0.0, tint=(0.40, 0.66, 1.0), tip=(0.95, 1.0, 1.0))
    p.blob("glow_moon", 0.22, (0.0, -0.38, 0), amp=0.15, sub=3)
    drop = Part("drop")
    prof = [(max(0.0, q.x), q.y) for q in M.spline([(x, y, 0) for x, y in ((0.0, 0.0), (0.04, 0.10), (0.12, 0.42), (0.34, 0.92), (0.60, 1.36), (0.70, 1.72), (0.56, 2.04), (0.30, 2.20), (0.0, 2.25))], 60)]
    drop.dish("resin", prof, (0.0, 1.35, 0.0), (PI / 2, 0, 0), n=48, amp=0.01)
    return [p, (drop, amber_skin("blood", (0.10, 0.34, 1.0), dense=1.6))], (0.12, 0.10, 1)


def nerves():
    """A nerve laid bare, with the light still running through it."""
    p = Part()
    p.blob("flesh", 0.36, (0, 0.05, 0), (1.1, 1.0, 0.8), amp=0.25, freq=2.0, tint=(0.85, 0.45, 0.75), tip=(1.2, 0.8, 1.1))
    p.blob("glow_blood", 0.12, (0.0, 0.05, 0.24), amp=0.1, sub=3)

    def branch(q, a, l, r, depth, seed):
        d = Vector((math.cos(a), math.sin(a), 0.25 * math.sin(seed * 2.1)))
        mid = q + d * l * 0.5 + Vector((-d.y, d.x, 0)) * 0.14 * l * math.sin(seed * 1.3)
        end = q + d * l
        p.tube("flesh", [q, mid, end], [r, r * 0.72, r * 0.45], n=9, amp=0.18, seed=seed, tint=(0.75, 0.38, 0.80), tip=(1.3, 0.8, 1.4))
        if depth == 0:
            p.blob("glow_violet", 0.036, end, amp=0, sub=2)
            return
        for k, turn in enumerate((-0.50, 0.42)):
            branch(end, a + turn + 0.15 * math.sin(seed + k), l * 0.66, r * 0.50, depth - 1, seed * 2 + k + 1)
    for i in range(7):
        a = TAU * i / 7 + 0.3
        branch(Vector((0.28 * math.cos(a), 0.05 + 0.26 * math.sin(a), 0.05)), a, 0.56 + 0.10 * math.sin(i * 2.2), 0.105, 2, i + 1)
    return [p], (0.05, 0.05, 1)


def tooth():
    """A flower that smells of honey and has teeth."""
    p = Part()
    for i in range(9):
        a = TAU * i / 9
        p.petal("petal", 1.05, 0.34, (0.42 * math.cos(a), 0.42 * math.sin(a), -0.05), (0.42, 0, a - PI / 2), curl=0.35, cup=0.25, ruffle=0.10, tint=(0.95, 0.45, 0.06), tip=(1.0, 0.86, 0.40), nu=22, nv=10, seed=i)
    p.dish("flesh", [(0.62, 0.02), (0.60, 0.16), (0.48, 0.16), (0.40, 0.0), (0.30, -0.25), (0.02, -0.40)], (0, 0, 0.10), n=60, amp=0.05, lobes=9, lobe=0.05, tint=(0.75, 0.12, 0.14), tip=(1.0, 0.5, 0.4))
    p.blob("glow_amber", 0.20, (0, 0, -0.02), (1, 1, 0.6), amp=0.08, sub=3)
    for i in range(13):
        a = TAU * (i + 0.5) / 13
        q, inward = Vector((0.53 * math.cos(a), 0.53 * math.sin(a), 0.22)), Vector((-math.cos(a), -math.sin(a), 0))
        l = 0.30 + 0.10 * math.sin(i * 2.7) ** 2
        p.tube("pith", [q, q + inward * l * 0.35 + Vector((0, 0, 0.16)), q + inward * l + Vector((0, 0, 0.20))], [0.062, 0.045, 0.004], n=8, steps=7, tint=BONE, tip=(1.1, 1.05, 0.95))
    for x, y, l in ((0.16, -0.72, 0.36), (-0.24, -0.66, 0.26)):
        p.tube("resin", [(x, y + 0.12, 0.30), (x, y - l * 0.4, 0.34), (x, y - l, 0.32)], [0.035, 0.030, 0.055], n=10, tint=(1.0, 0.6, 0.12))
    return [p], (0.05, -0.12, 1)


def bones():
    """A wing with nothing left on it that weighs."""
    p = Part()
    old = dict(tint=(0.92, 0.82, 0.66), tip=(1.1, 1.02, 0.88))
    joints = [Vector(q) for q in ((-1.15, -0.85, 0), (-0.55, 0.10, 0.10), (0.05, 0.62, 0.06), (0.55, 0.88, 0.0))]
    for a, b, r in zip(joints, joints[1:], (0.13, 0.10, 0.075)):
        for off in ((-0.05, 0.05) if r == 0.10 else (0,)):
            o = Vector((off, -off, off * 0.5))
            p.tube("bone", [a + o, (a + b) / 2 + o * 2.0, b + o], [r, r * 0.58, r * 0.95], n=12, amp=0.10, **old)
        p.blob("bone", r * 1.35, b, amp=0.12, sub=3, tint=old["tint"])
    p.blob("bone", 0.19, joints[0], amp=0.15, sub=3, tint=old["tint"])
    for i in range(11):                      # quills, and what is left of the vanes
        k = i / 10
        root = joints[1].lerp(joints[3], k * 1.15) if k > 0.3 else joints[0].lerp(joints[1], 0.35 + k * 2.1)
        a = -2.05 + 2.10 * k
        l = 1.05 + 0.55 * math.sin(k * PI) + 0.25 * k
        d = Vector((math.cos(a), math.sin(a), 0))
        p.tube("bone", [root, root + d * l * 0.5 + Vector((0.05, 0.02, 0.05)), root + d * l], [0.034, 0.024, 0.005], n=7, amp=0.05, **old)
        p.petal("petal", l * 0.62, 0.105, root + d * l * 0.36 + Vector((0, 0, -0.03)), (0.05, 0, a - PI / 2), curl=0.05, ruffle=0.22, waves=9, tint=(0.42, 0.62, 0.66), tip=(0.80, 0.95, 0.98), vein=0.03, thick=0.012, nu=20, nv=6, seed=i)
    return [p], (0.05, 0.0, 1)


def snail():
    """The world in no hurry at all."""
    p = Part()
    p.mass("flesh", [([(-1.15, -0.72, 0), (-0.4, -0.78, 0.05), (0.45, -0.72, 0.05), (0.98, -0.42, 0.08), (1.10, 0.05, 0.10)], [0.10, 0.26, 0.30, 0.24, 0.20])], voxel=0.05, amp=0.05, freq=3.0, tint=(0.40, 0.55, 0.48), tip=(0.85, 0.95, 0.80))
    for s, l in ((-1, 0.48), (1, 0.55)):
        p.tube("flesh", [(1.08, -0.02, 0.10 + s * 0.08), (1.17 + s * 0.05, 0.36, 0.12 + s * 0.12), (1.16 + s * 0.14, 0.15 + l, 0.12 + s * 0.14)], [0.060, 0.042, 0.036], n=9, tint=(0.55, 0.70, 0.60))
        p.blob("glow_teal", 0.060, (1.16 + s * 0.14, 0.17 + l, 0.12 + s * 0.14), amp=0, sub=3)
    turns, c = 3.1, Vector((-0.18, 0.12, 0.0))
    pts, radii = [], []
    for i in range(121):
        k = i / 120
        a = -PI / 2 - 0.35 + k * turns * TAU
        r = 0.80 * (1 - k) ** 1.15
        pts.append(c + Vector((r * math.cos(a), r * math.sin(a), 0.05 + 0.50 * k)))
        radii.append(max(0.035, 0.46 * (1 - k) ** 1.05) * (1.04 if i % 4 < 2 else 0.97))
    p.tube("chitin", pts, radii, n=26, amp=0.03, steps=360, tint=(0.95, 0.62, 0.36), tip=(1.5, 1.15, 0.75))
    for i in range(9):
        a = 0.4 + i * 0.32
        p.blob("moss", 0.13 + 0.05 * math.sin(i * 2.0), c + Vector((0.90 * math.cos(a) + 0.04, 0.94 * math.sin(a), 0.16)), (1.2, 0.8, 1.0), amp=0.3, seed=i, tint=(0.9, 1.3, 0.6))
    return [p], (0.05, 0.05, 1)


def spores():
    """What you kill feeds you."""
    p = Part()
    mush = (((0.0, -0.95), 1.30, 0.62), ((-0.62, -1.00), 0.78, 0.36), ((0.64, -1.02), 0.92, 0.42))
    for i, ((x, y), h, r) in enumerate(mush):
        p.tube("flesh", [(x, y, 0), (x * 1.06, y + h * 0.5, 0.05), (x * 1.12, y + h, 0.02)], [r * 0.30, r * 0.22, r * 0.26], n=16, amp=0.12, seed=i, tint=(0.95, 0.80, 0.72))
        p.dish("flesh", [(0.02, r * 0.72), (r * 0.5, r * 0.62), (r * 0.92, r * 0.25), (r * 1.05, -0.05), (r * 0.94, -0.12), (r * 0.4, 0.0), (0.05, 0.02)], (x * 1.12, y + h, 0.02), (-PI / 2 + 0.25, 0, 0), n=48, amp=0.05, seed=i, tint=(0.62, 0.05, 0.09), tip=(1.0, 0.22, 0.20))
        for k in range(int(11 * r / 0.62)):       # the rim has teeth
            a = -1.45 + 2.9 * k / max(1, int(11 * r / 0.62) - 1)
            q = Vector((x * 1.12 + r * 0.98 * math.sin(a), y + h - 0.06, 0.05 + r * 0.92 * math.cos(a)))
            p.tube("pith", [q, q + Vector((0, -r * 0.16, 0.02)), q + Vector((-0.02 * math.sin(a), -r * 0.36, -0.02))], [0.045 * r / 0.5, 0.032 * r / 0.5, 0.003], n=7, steps=5, tint=BONE, tip=(1.1, 1.0, 0.9))
        for k in range(7):
            a = k * 2.4 + i
            p.blob("glow_blood", r * 0.085, (x * 1.12 + r * 0.62 * math.sin(a) * (0.4 + 0.08 * k), y + h + r * (0.50 - 0.045 * k), 0.10 + r * (0.45 + 0.06 * k)), (1, 0.8, 0.8), amp=0, sub=2)
    for i in range(16):                       # they rise
        a = i * 2.399
        p.blob("glow_blood", 0.020 + 0.014 * (i % 3), (0.95 * math.sin(a) * (0.4 + 0.04 * i), 0.55 + 0.062 * i, 0.3 * math.cos(a)), amp=0, sub=2)
    p.blob("moss", 0.45, (0.0, -1.02, 0.05), (2.1, 0.40, 1.0), amp=0.3, tint=(0.8, 1.1, 0.6))
    return [p], (0.05, -0.05, 1)


GIFTS = {"bark": bark, "bitter": bitter, "lungs": lungs, "blood": blood, "nerves": nerves, "tooth": tooth, "bones": bones, "snail": snail, "spores": spores}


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
    parts, look = {**ITEMS, **GIFTS, "way": way}[name]()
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


# Each keeper stands behind the bench, some 13 units from the camera. The ship on the bench hides everything below the
# shoulders, so what frightens has to be at the top. They speak kindly, which is the joke.

BLACK = (0.035, 0.028, 0.03)
M.MATS["glow_blood"] = ((0.62, 0.0, 0.008), 0.2, 4)                          # the game's ruby turns pink in this light


def stand(o, turn):
    """Where a keeper stands, and how far it is turned to look at you."""
    m = Matrix.Translation(o) @ Matrix.Rotation(turn, 4, "Y")
    return lambda x, y, z: tuple(m @ Vector((x, y, z)))


def fangs(p, pts, length, r, lean=(0, -1, 0), seed=0, tint=BONE, tip=(0.80, 0.52, 0.30)):
    """A row of teeth, none quite like the next."""
    lean = Vector(lean).normalized()
    for i, q in enumerate(pts):
        q, l = Vector(q), length * (0.72 + 0.45 * math.sin(i * 2.3 + seed) ** 2)
        off = Vector((0.10 * math.sin(i * 1.9 + seed), 0, 0.12 * math.cos(i * 1.3 + seed))) * l
        p.tube("pith", [q - lean * l * 0.25, q + lean * l * 0.5 + off, q + lean * l + off * 0.4], [r, r * 0.62, r * 0.03], n=8, steps=9, amp=0.06, seed=i, tint=tint, tip=tip)


def ember(p, at, r, glow, slant=0.0, socket=2.4):
    """An eye far back in its socket, narrowed."""
    x, y, z = at
    p.blob("chitin", r * socket, (x, y, z - r * socket * 0.55), (1.12, 0.92, 0.7), amp=0.06, sub=4, rot=(0, 0, slant), tint=BLACK)
    p.blob(glow, r, (x, y - r * 0.10, z + r * socket * 0.05), (1.45, 0.62, 0.7), amp=0, sub=3, rot=(0, 0, slant))


def talons(p, wrist, d, side, mat, tint, reach=1.0, curl=0.35, tip=(0.10, 0.08, 0.07)):
    """A hand of four long fingers with a claw on each."""
    w, d = Vector(wrist), Vector(d).normalized()
    across = d.cross(Vector((0, 0, 1))).normalized() * side
    p.blob(mat, 0.21, w, (1.1, 1, 0.8), amp=0.14, sub=3, tint=tint)
    for k in range(4):
        b = across * (k - 1.5) * 0.15
        l = reach * (1.0 - 0.12 * abs(k - 1.3))
        knee, end = w + b * 1.9 + d * 0.48 * l + Vector((0, 0.24 * l, 0.12)), w + b * 2.5 + d * 0.88 * l + Vector((0, -curl * 0.35, 0.10))
        p.tube(mat, [w + b * 0.8, knee, end], [0.10, 0.085, 0.07], n=9, amp=0.16, seed=k, tint=tint)
        p.tube("chitin", [end - d * 0.05, end + d * 0.20 * l + Vector((0, -curl * 0.35, 0)), end + d * 0.26 * l + Vector((0, -curl, 0))], [0.075, 0.05, 0.006], n=8, tint=(1.2, 0.95, 0.75), tip=tip)


def grafter(p, o):
    """Old root with embers for eyes, a mouth split open by frost, and a crown of dead wood."""
    at = stand(o, 0.3)
    wood, pale = (0.62, 0.50, 0.40), (0.98, 0.80, 0.62)
    for i in range(11):                                                    # a braid of roots, gaunt at the waist
        a, r = TAU * i / 11, 0.85 + 0.15 * math.sin(i * 2.1)
        p.tube("bark", [at(1.6 * r * math.cos(a), -4.4, 1.1 * r * math.sin(a)), at(0.85 * math.cos(a + 0.6), -2.2, 0.65 * math.sin(a + 0.6)),
                        at(1.05 * math.cos(a + 1.2), -0.4, 0.62 * math.sin(a + 1.2) - 0.1), at(0.40 * math.cos(a + 1.6), 0.9, 0.35 * math.sin(a + 1.6) + 0.2)],
               [0.40, 0.30, 0.38, 0.26], n=14, amp=0.2, freq=2.0, seed=i, tint=wood)
    p.mass("bark", [(*at(-1.45, 0.35, -0.2), 0.62), (*at(1.45, 0.30, -0.2), 0.62), ([at(-1.6, 0.3, -0.2), at(0, 0.75, -0.35), at(1.6, 0.25, -0.2)], [0.55, 0.75, 0.55])],
           voxel=0.09, amp=0.10, freq=2.2, tint=wood)
    for i in range(13):                                                    # broken wood along the shoulders
        a = (i - 6) / 6
        x, l = 1.75 * a, 0.65 + 0.45 * math.sin(i * 2.4) ** 2
        p.tube("bark", [at(x, 0.70 - 0.25 * abs(a), -0.35), at(x * 1.12, 1.05 + l * 0.4, -0.45), at(x * 1.32, 0.95 + l, -0.40)], [0.17, 0.10, 0.012], n=8, amp=0.2, seed=i, tint=wood, tip=(0.9, 0.75, 0.6))
    # The head juts forward.
    h = lambda x, y, z: at(x + 0.12, y + 1.75, z + 0.95)
    p.mass("bark", [(*h(0, 0.45, -0.1), 0.92), (*h(-0.62, -0.18, 0.30), 0.36), (*h(0.62, -0.18, 0.30), 0.36),
                    ([h(-1.05, 0.86, 0.40), h(-0.52, 0.52, 0.92), h(-0.06, 0.16, 1.02)], [0.20, 0.27, 0.17]), ([h(1.05, 0.86, 0.40), h(0.52, 0.52, 0.92), h(0.06, 0.16, 1.02)], [0.20, 0.27, 0.17]),
                    ([h(0, 0.75, 0.75), h(0, 0.20, 1.02), h(0, -0.28, 1.02)], [0.18, 0.16, 0.20]),
                    ([h(-0.80, -0.30, 0.25), h(-0.42, -0.42, 0.80), h(0, -0.40, 0.98), h(0.42, -0.42, 0.80), h(0.80, -0.30, 0.25)], [0.20, 0.17, 0.17, 0.17, 0.20]),
                    ([h(-0.86, -0.15, 0.05), h(-0.70, -1.25, 0.36), h(0, -1.86, 0.74), h(0.70, -1.25, 0.36), h(0.86, -0.15, 0.05)], [0.24, 0.23, 0.25, 0.23, 0.24])],
           voxel=0.055, amp=0.06, freq=3.2, seed=3, smooth=3, tint=(0.50, 0.40, 0.32), tip=pale)
    p.blob("chitin", 0.74, h(0, -0.95, 0.02), (0.92, 0.95, 0.55), amp=0.05, tint=BLACK)
    lamp("POINT", h(0, -1.10, 0.62), (1.0, 0.30, 0.06), 30, 0.10)
    fangs(p, [h(0.62 * a, -0.50 + 0.04 * a * a, 0.92 - 0.42 * a * a) for a in (-1.05, -0.84, -0.62, -0.42, -0.2, 0.02, 0.24, 0.46, 0.68, 0.88, 1.08)], 0.50, 0.082, (0, -1, 0.10), 1)
    fangs(p, [h(0.62 * a, -1.66 + 0.42 * a * a, 0.86 - 0.42 * a * a) for a in (-1.0, -0.76, -0.5, -0.26, 0.0, 0.22, 0.46, 0.72, 0.96)], 0.42, 0.080, (0, 1, 0.10), 4)
    for s in (-1, 1):
        ember(p, h(s * 0.43, 0.13, 0.83), 0.075, "glow_amber", s * 0.45, 3.2)
        lamp("POINT", h(s * 0.42, 0.10, 1.02), (1.0, 0.42, 0.10), 2.5, 0.05)
        # Antlers of dead wood.
        beam = [h(s * 0.52, 1.05, -0.1), h(s * 1.15, 1.75, -0.25), h(s * 1.28, 2.45, -0.15), h(s * 1.85, 3.05, 0.1)]
        p.tube("bark", beam, [0.21, 0.16, 0.11, 0.02], n=12, amp=0.2, seed=s, tint=(0.75, 0.62, 0.50), tip=(1.2, 1.0, 0.8))
        for q, e, r in ((beam[1], (0.55, 0.75, 0.35), 0.10), (beam[1], (-0.35, 0.85, 0.25), 0.09), (beam[2], (-0.45, 0.55, 0.30), 0.075), (beam[0], (0.85, 0.15, 0.35), 0.10), (beam[2], (0.55, -0.05, 0.4), 0.06)):
            q, e = Vector(q), Vector((e[0] * s, e[1], e[2]))
            p.tube("bark", [q, q + e * 0.55 + Vector((0, -0.05, 0)), q + e], [r, r * 0.7, 0.008], n=8, amp=0.2, seed=r * 90, tint=(0.75, 0.62, 0.50), tip=(1.2, 1.0, 0.8))
        for i in range(5):                                                 # rags of lichen
            q = Vector(beam[1]).lerp(Vector(beam[2]), i / 5)
            l = 0.5 + 0.35 * math.sin(i * 2.2 + s) ** 2
            p.tube("moss", [q, q + Vector((0.03 * s, -l * 0.5, 0.05)), q + Vector((-0.04 * s, -l, 0.02))], [0.035, 0.03, 0.004], n=6, amp=0.4, seed=i, tint=(0.9, 1.0, 0.7))
    for i in range(11):                                                    # the skull has burst open at the top
        a = (i - 5) / 5
        l = 0.55 + 0.55 * math.sin(i * 2.6) ** 2
        p.tube("bark", [h(0.72 * a, 0.95 - 0.20 * a * a, 0.15 * math.sin(i * 2.1)), h(0.86 * a, 1.25 + l * 0.35, 0.05), h(1.02 * a + 0.08 * math.sin(i * 3), 1.15 + l, -0.05)], [0.19, 0.12, 0.008], n=9, amp=0.22, seed=i, tint=(0.62, 0.50, 0.40), tip=(1.2, 1.0, 0.8))
    for i in range(17):                                                    # a beard of roots
        a = (i - 8) / 8
        l = 1.35 - 0.5 * a * a + 0.3 * math.sin(i * 2.7)
        x, y, z = 0.68 * a, -1.88 + 0.65 * a * a, 0.62 - 0.45 * a * a
        p.tube("bark", [h(x, y, z), h(x * 1.1 + 0.10 * math.sin(i), y - l * 0.5, z + 0.20), h(x * 0.8 + 0.18 * math.sin(i * 1.7), y - l, z + 0.05)], [0.085, 0.05, 0.006], n=8, amp=0.3, seed=i, tint=wood, tip=pale)
    # One hand on the edge of the bench, one with the grafting thorn raised.
    p.tube("bark", [at(1.55, 0.25, -0.1), at(2.15, -1.05, 0.7), at(1.75, -2.35, 1.6)], [0.34, 0.20, 0.16], n=14, amp=0.25, tint=wood)
    talons(p, at(1.72, -2.45, 1.75), (-0.15, -0.35, 0.9), 1, "bark", pale, 1.25, 0.45)
    p.tube("bark", [at(-1.55, 0.30, -0.1), at(-2.55, -0.65, 0.7), at(-2.05, 0.35, 1.7)], [0.34, 0.20, 0.15], n=14, amp=0.25, seed=3, tint=wood)
    talons(p, at(-2.00, 0.45, 1.75), (0.35, 0.95, 0.25), 1, "bark", pale, 1.15, 0.12)
    p.tube("chitin", [at(-2.35, 0.05, 2.05), at(-1.85, 0.95, 2.2), at(-1.75, 1.95, 2.15), at(-2.15, 2.65, 2.0)], [0.10, 0.09, 0.06, 0.006], n=10, tint=(1.6, 1.1, 0.7), tip=(3.0, 2.2, 1.2))
    p.blob("glow_teal", 0.06, at(-2.17, 2.60, 2.02), amp=0, sub=2)


def widow(p, o):
    """A spider in dark lacquer. She sews."""
    at = stand(o, 0.34)
    shell, edge = (0.62, 0.32, 0.50), (1.5, 0.55, 0.62)
    silk = dict(n=5, amp=0, tint=(1.3, 1.35, 1.4))
    c = Vector((0.2, 1.9, -3.0))                                           # her web, behind her
    rays = [Vector((math.cos(TAU * i / 15 + 0.1), math.sin(TAU * i / 15 + 0.1) * 0.92, 0)) for i in range(15)]
    for d in rays:
        p.tube("pith", [at(*c), at(*(c + d * 2.4)), at(*(c + d * 5.2))], [0.014, 0.014, 0.018], steps=6, **silk)
    for k in range(9):
        r = 0.75 + k * 0.46
        for d, e in zip(rays, rays[1:] + rays[:1]):
            p.tube("pith", [at(*(c + d * r)), at(*(c + (d + e) * 0.5 * r * 0.93)), at(*(c + e * (r + 0.03)))], [0.011, 0.011, 0.011], steps=4, **silk)
    # The abdomen towers behind the head.
    p.blob("chitin", 1.62, at(0.10, 2.55, -1.45), (1.02, 1.12, 0.95), amp=0.05, sub=5, ribs=0, tint=(0.35, 0.18, 0.30), tip=shell)
    for turn, y in ((0, 3.02), (PI, 3.12)):                                 # the hourglass
        p.add("glow_blood", [at(0.10, y, 0.13), at(0.10 - 0.36, y + math.cos(turn) * 0.62, 0.02), at(0.10, y + math.cos(turn) * 0.52, 0.11), at(0.10 + 0.36, y + math.cos(turn) * 0.62, 0.02)], [(0, 1, 2), (0, 2, 3)])
    spines(p, "chitin", 190, 1.66, 0.42, 0.020, at(0.10, 2.60, -1.45), tint=(0.5, 0.3, 0.4), tip=(2.0, 1.2, 1.3))
    # The head: low, broad and far too close.
    h = lambda x, y, z: at(x, y + 0.95, z + 0.95)
    p.mass("chitin", [(*h(0, 0.25, -0.25), 1.05), (*h(-0.55, 0.10, 0.10), 0.62), (*h(0.55, 0.10, 0.10), 0.62), ([h(-0.95, 0.75, 0.15), h(-0.40, 0.52, 0.72), h(-0.05, 0.20, 0.84)], [0.18, 0.22, 0.14]),
                      ([h(0.95, 0.75, 0.15), h(0.40, 0.52, 0.72), h(0.05, 0.20, 0.84)], [0.18, 0.22, 0.14])], voxel=0.06, amp=0.03, freq=2.4, tint=(0.30, 0.16, 0.26), tip=shell)
    spines(p, "chitin", 120, 1.12, 0.26, 0.016, h(0, 0.25, -0.20), tint=(0.5, 0.3, 0.4), tip=(2.0, 1.2, 1.3))
    for s in (-1, 1):
        for x, y, z, r in ((0.30, 0.02, 0.90, 0.215), (0.74, 0.18, 0.66, 0.145), (0.24, 0.66, 0.78, 0.095), (0.58, 0.78, 0.52, 0.085)):
            p.blob("chitin", r * 1.30, h(s * x, y, z - r * 0.55), amp=0.04, sub=3, tint=BLACK)
            p.blob("glow_blood", r, h(s * x, y, z + r * 0.22), (1.02, 0.86, 0.75), amp=0, sub=3)
        # Jaws with a fang each, and what drips from them.
        p.tube("chitin", [h(s * 0.30, -0.25, 0.70), h(s * 0.46, -0.72, 1.02), h(s * 0.42, -1.15, 1.08)], [0.31, 0.34, 0.22], n=16, amp=0.06, tint=shell, tip=(0.7, 0.3, 0.45))
        spines(p, "chitin", 34, 0.30, 0.20, 0.014, h(s * 0.45, -0.72, 0.98), tint=(0.5, 0.3, 0.4), tip=(2.0, 1.2, 1.3))
        p.tube("chitin", [h(s * 0.44, -1.08, 1.12), h(s * 0.42, -1.55, 1.26), h(s * 0.10, -1.98, 1.18)], [0.15, 0.11, 0.008], n=12, amp=0.03, tint=(0.35, 0.16, 0.2), tip=edge)
        p.blob("glow_teal", 0.055, h(s * 0.10, -2.06, 1.18), (0.8, 1.35, 0.8), amp=0, sub=2)
        p.blob("glow_teal", 0.035, h(s * 0.12, -2.36, 1.18), (0.8, 1.5, 0.8), amp=0, sub=2)
        p.tube("chitin", [h(s * 0.78, -0.22, 0.55), h(s * 1.15, -0.85, 1.20), h(s * 0.92, -1.55, 1.55)], [0.13, 0.11, 0.07], n=10, amp=0.08, tint=shell)     # feelers
        # Four legs on each side: high knees, feet like needles.
        for k, (kx, ky, kz, fx, fy, fz) in enumerate(((1.45, 2.05, 1.55, 1.50, -3.35, 2.55), (2.05, 2.75, 0.65, 2.55, -3.6, 1.35), (2.35, 3.55, -0.6, 3.25, -4.0, -0.6), (1.75, 4.15, -1.7, 3.55, -4.0, -2.2))):
            if s > 0:
                kx, fx = kx * 0.95, fx * 0.92
            root, knee, foot = Vector((s * 0.85, 0.75 + 0.12 * k, 0.45 - 0.42 * k)), Vector((s * kx, ky, kz)), Vector((s * fx, fy, fz))
            shin = knee.lerp(foot, 0.42) + Vector((s * 0.42, 0.25, 0.1))
            for a, b, m, r0, r1 in ((root, knee, Vector((s * 0.15, 0.30, 0.1)), 0.19, 0.135), (knee, shin, Vector((s * 0.12, 0.05, 0)), 0.15, 0.10), (shin, foot, Vector((s * 0.05, 0, 0)), 0.105, 0.012)):
                p.tube("chitin", [at(*a), at(*((a + b) / 2 + m)), at(*b)], [r0 * 0.75, r0, r1], n=12, amp=0.05, seed=k, tint=shell, tip=edge if r1 < 0.05 else shell)
                for i in range(11):                                        # bristles
                    q = a.lerp(b, (i + 0.5) / 11) + m * (1 - abs(i - 5) / 5.5)
                    d = Vector((s * math.cos(i * 2.4), 0.55 + 0.4 * math.sin(i * 1.7), math.sin(i * 2.4))).normalized()
                    p.tube("chitin", [at(*q), at(*(q + d * 0.17)), at(*(q + d * 0.32))], [0.018, 0.012, 0.002], n=5, steps=3, tint=(0.6, 0.35, 0.45), tip=(2.0, 1.2, 1.3))
            p.blob("chitin", 0.165, at(*knee), amp=0.06, sub=3, tint=edge)
    for x, z in ((-1.42, 1.62), (1.30, 1.62), (-1.9, 0.7), (1.8, 0.7)):     # threads she works with
        p.tube("pith", [at(x, 2.2, z), at(x * 1.02, 4.2, z), at(x * 1.05, 6.2, z)], [0.011, 0.011, 0.011], steps=5, **silk)


def bonesetter(p, o):
    """A predator's skull on a cloak of black feathers. Something behind the eyes is still awake."""
    at = stand(o, 0.0)
    p.tube("bark", [at(0, -4.4, -0.3), at(0, -1.6, -0.4), at(0, 0.7, -0.35)], [1.5, 1.15, 0.8], n=20, amp=0.1, tint=(0.18, 0.16, 0.16))
    for row, (n, y, r, l) in enumerate(((13, -1.55, 1.55, 1.9), (13, -0.75, 1.50, 1.7), (12, 0.05, 1.42, 1.55), (11, 0.70, 1.15, 1.35), (9, 1.15, 0.80, 1.05))):
        for i in range(n):                                                 # feathers, ragged at the hem
            a = (i - (n - 1) / 2 + 0.25 * (row % 2)) / (n - 1) * 3.0
            q = at(r * math.sin(a) * 1.18, y - 0.10 * abs(a), r * math.cos(a) * 0.62 - 0.45)
            p.petal("petal", l * (0.9 + 0.2 * math.sin(i * 2.9 + row)), 0.30, q, (0.42, 0, PI + a * 0.42), curl=-0.12, cup=0.3, ruffle=0.10, waves=8, belly=0.70, tint=(0.030, 0.034, 0.045), tip=(0.10, 0.16, 0.19), vein=0.05, nu=22, nv=8, seed=i + row * 7)
    for i in range(15):                                                    # collar of quills
        a = (i - 7) / 7
        l = 1.25 + 0.35 * math.sin(i * 2.4)
        p.petal("petal", l, 0.17, at(1.05 * a, 1.10 - 0.25 * abs(a), -0.55), (0.25, 0, -a * 1.15), curl=-0.15, tint=(0.03, 0.034, 0.045), tip=(0.16, 0.24, 0.27), nu=18, nv=6, seed=i)
    # The skull looks at you over its snout.
    h = lambda x, y, z: at(x + 0.05, y + 1.85, z + 0.30)
    old = dict(voxel=0.055, amp=0.05, freq=2.6, smooth=4, tint=(0.62, 0.52, 0.40), tip=(1.0, 0.92, 0.76))
    p.mass("bone", [(*h(0, 0.62, 0.0), 0.92), (*h(-0.62, 0.45, -0.1), 0.62), (*h(0.62, 0.45, -0.1), 0.62),
                    ([h(0, 0.60, 0.55), h(0, 0.10, 1.25), h(0, -0.35, 1.95), h(0, -0.62, 2.35)], [0.62, 0.52, 0.45, 0.33]),
                    ([h(-1.12, 0.62, 0.05), h(-0.98, -0.02, 0.62), h(-0.55, -0.52, 1.55), h(-0.20, -0.78, 2.25)], [0.27, 0.24, 0.22, 0.20]), ([h(1.12, 0.62, 0.05), h(0.98, -0.02, 0.62), h(0.55, -0.52, 1.55), h(0.20, -0.78, 2.25)], [0.27, 0.24, 0.22, 0.20]),
                    ([h(-1.18, 1.12, 0.25), h(-0.72, 0.90, 0.82), h(-0.22, 0.52, 1.10)], [0.20, 0.23, 0.17]), ([h(1.18, 1.12, 0.25), h(0.72, 0.90, 0.82), h(0.22, 0.52, 1.10)], [0.20, 0.23, 0.17])], seed=2, **old)
    p.mass("bone", [([h(-1.00, 0.20, -0.15), h(-0.82, -0.95, 0.75), h(-0.40, -1.62, 1.62), h(0, -1.80, 1.95), h(0.40, -1.62, 1.62), h(0.82, -0.95, 0.75), h(1.00, 0.20, -0.15)], [0.24, 0.21, 0.19, 0.22, 0.19, 0.21, 0.24])], seed=6, **old)
    p.blob("chitin", 0.75, h(0, -0.55, 0.35), (0.95, 0.85, 0.8), amp=0.05, tint=BLACK)
    for s in (-1, 1):
        ember(p, h(s * 0.60, 0.42, 0.98), 0.115, "glow_teal", s * 0.38, 2.7)
        lamp("POINT", h(s * 0.60, 0.40, 1.25), TEAL, 4, 0.06)
        p.blob("chitin", 0.11, h(s * 0.17, -0.42, 2.42), (0.75, 1.3, 0.7), amp=0.1, sub=3, rot=(0, 0, s * 0.5), tint=BLACK)
        side = [Vector(h(s * x, y, z)) for x, y, z in ((0.96, -0.18, 0.72), (0.72, -0.52, 1.28), (0.44, -0.80, 1.90), (0.14, -0.95, 2.38))]
        fangs(p, spline(side, 8), 0.46, 0.085, (0, -1, 0.05), s)
        side = [Vector(h(s * x, y, z)) for x, y, z in ((0.84, -0.80, 0.72), (0.60, -1.18, 1.25), (0.32, -1.48, 1.72), (0.08, -1.62, 1.98))]
        fangs(p, spline(side, 7), 0.36, 0.075, (0, 1, 0.05), s + 3)
        horn = [h(s * 0.72, 1.12, -0.05), h(s * 1.42, 1.72, -0.25), h(s * 1.98, 2.35, 0.15), h(s * 1.92, 3.05, 0.85)]
        p.tube("bone", horn, [0.36 * (1 - 0.95 * (i / 40) ** 1.3) * (1.07 if i % 2 else 0.95) for i in range(41)], n=18, amp=0.05, steps=120, tint=(0.42, 0.33, 0.25), tip=(1.05, 0.95, 0.78))
        p.tube("bone", [h(s * 0.98, 0.80, 0.10), h(s * 1.45, 0.88, 0.35), h(s * 1.78, 0.72, 0.75)], [0.20, 0.12, 0.01], n=12, amp=0.08, tint=(0.55, 0.45, 0.34), tip=(1.05, 0.95, 0.78))
    p.tube("bone", [h(0, 0.15, 1.55), h(0, 0.42, 1.78), h(0, 0.85, 1.90)], [0.22, 0.14, 0.01], n=12, amp=0.08, tint=(0.55, 0.45, 0.34), tip=(1.05, 0.95, 0.78))
    # Hands of bone out of the feathers, one with a needle.
    joint = (0.92, 0.82, 0.66)
    for s, elbow, wrist, d in ((1, (2.15, -1.25, 0.8), (1.72, -2.35, 1.75), (-0.10, -0.35, 0.9)), (-1, (-2.70, -0.85, 0.8), (-2.25, 0.05, 1.8), (0.30, 0.95, 0.25))):
        for k in (-0.07, 0.07):
            p.tube("bone", [at(elbow[0] + k, elbow[1], elbow[2]), at((elbow[0] + wrist[0]) / 2 + k * 1.6, (elbow[1] + wrist[1]) / 2, (elbow[2] + wrist[2]) / 2), at(wrist[0] + k, wrist[1], wrist[2])], [0.10, 0.065, 0.09], n=10, amp=0.1, tint=joint)
        p.tube("bone", [at(s * 1.45, 0.0, -0.1), at((s * 1.45 + elbow[0]) / 2 + s * 0.2, elbow[1] / 2 - 0.1, 0.3), at(*elbow)], [0.14, 0.10, 0.15], n=12, amp=0.1, tint=joint)
        talons(p, at(*wrist), d, 1, "bone", joint, 1.3, 0.40 if s > 0 else 0.10)
    p.tube("bone", [at(-2.55, -0.25, 2.12), at(-2.05, 0.95, 2.25), at(-1.98, 2.35, 2.15)], [0.075, 0.055, 0.006], n=10, tint=(1.3, 1.2, 1.0))
    p.tube("pith", [at(-2.50, -0.15, 2.15), at(-2.85, -0.9, 2.2), at(-2.3, -1.7, 2.3), at(-2.7, -2.6, 2.3)], [0.014] * 4, n=5, amp=0, tint=(1.3, 0.5, 0.45))


def leech(p, o):
    """No eyes, no hurry, and three rings of teeth."""
    at = stand(o, 0.34)
    skin, belly = (0.20, 0.13, 0.19), (0.62, 0.46, 0.50)
    rings = lambda lo, hi, n: [lerp((lo,), (hi,), i / n)[0] * (1.05 if i % 2 else 0.93) for i in range(n + 1)]
    p.tube("petal", [at(1.3, -4.8, -0.6), at(0.9, -2.6, -0.5), at(0.1, -0.6, -1.0), at(-0.10, 1.3, -1.25), at(0.0, 2.75, -0.75), at(0.0, 2.55, 0.35), at(0.0, 1.95, 1.15)],
           rings(1.45, 1.10, 56), n=40, amp=0.05, freq=1.2, steps=230, tint=skin, tip=belly)
    m = Matrix.Translation(at(0.0, 1.62, 1.55)) @ Matrix.Rotation(0.34, 4, "Y") @ Matrix.Rotation(0.20, 4, "X")                            # the mouth, turned to you
    P = lambda r, a, z: tuple(m @ Vector((r * math.cos(a), r * math.sin(a), z)))
    tmp = Part("tmp")
    tmp.dish("flesh", [(1.02, -0.75), (1.28, -0.30), (1.36, 0.05), (1.24, 0.26), (1.02, 0.24), (0.86, 0.02), (0.70, -0.30), (0.52, -0.70), (0.34, -1.10), (0.02, -1.35)], n=84, amp=0.05, freq=2.2, lobes=14, lobe=0.035, tint=(0.55, 0.06, 0.08), tip=(0.95, 0.42, 0.45))
    graft(p, tmp, m)
    p.blob("glow_ruby", 0.26, P(0, 0, -1.12), (1, 1, 0.5), amp=0.1, sub=3)
    lamp("POINT", P(0, 0, -0.55), (1.0, 0.10, 0.08), 46, 0.12)
    for r, z, n, l, w, phase in ((1.08, 0.16, 26, 0.56, 0.070, 0), (0.82, -0.12, 20, 0.50, 0.062, 0.4), (0.58, -0.52, 14, 0.42, 0.055, 0.8)):
        for i in range(n):                                                 # they point inwards
            a = TAU * (i + phase) / n
            k = l * (0.80 + 0.35 * math.sin(i * 2.6 + r * 9) ** 2)
            p.tube("pith", [P(r + 0.04, a, z - 0.10), P(r - k * 0.12, a + 0.02, z + k * 0.48), P(r - k * 0.58, a + 0.05, z + k * 0.86)], [w * 1.15, w * 0.72, 0.003], n=8, steps=9, amp=0.05, seed=i, tint=(0.70, 0.42, 0.30), tip=(1.15, 1.08, 0.92))
    for i in range(22):                                                    # feelers hang from the lip
        a = TAU * (i + 0.5) / 22
        l = 0.55 + 0.75 * math.sin(i * 2.1) ** 2
        q = Vector(P(1.22, a, 0.0))
        out = Vector((math.cos(a), math.sin(a) * 0.6, 0.25))
        p.tube("petal", [q, q + out * l * 0.55 + Vector((0.06 * math.sin(i * 3), 0.05 - 0.10 * l, 0.12)), q + out * l * 0.78 + Vector((0.12 * math.sin(i * 1.7), -0.55 * l, 0.16)), q + out * l * 0.70 + Vector((0.2 * math.sin(i * 1.3), -1.05 * l, 0.12))],
               [0.085, 0.050, 0.030, 0.004], n=9, amp=0.10, seed=i, tint=skin, tip=(0.95, 0.55, 0.58))
    for s in (-1, 1):
        for i in range(5):                                                 # gills with a cold light inside
            y, z = 0.55 - i * 0.50, -0.35 - 0.10 * i
            p.blob("glow_teal", 0.13, at(s * (0.93 - 0.02 * i) + 0.02 * i, y, z), (0.35, 1.25, 0.8), amp=0.05, sub=3, rot=(0, 0, s * 0.35))
            p.tube("flesh", [at(s * 0.88, y + 0.22, z + 0.12), at(s * 1.12, y + 0.02, z + 0.16), at(s * 0.96, y - 0.22, z + 0.12)], [0.05, 0.075, 0.04], n=8, tint=(0.95, 0.55, 0.60))
        # Two arms without bones do the work.
        way = [(s * 0.85, -0.4, -0.4), (s * 2.05, -0.2, 0.5), (s * 2.45, -1.45, 1.2), (s * 1.75, -2.75, 2.0), (s * 1.15, -3.05, 2.9)] if s > 0 else [(-0.85, -0.4, -0.4), (-2.10, -0.9, 0.5), (-2.95, 0.1, 1.2), (-2.60, 1.35, 1.7), (-1.95, 1.75, 1.9)]
        p.tube("petal", [at(*q) for q in way], [0.34, 0.26, 0.20, 0.13, 0.03], n=16, amp=0.08, seed=s, steps=44, tint=skin, tip=belly)
        path = spline(way, 26)
        for i, q in enumerate(path[8:25]):                                 # suckers
            p.dish("flesh", [(0.02, 0.02), (0.045, 0.02), (0.075, 0.07), (0.095, 0.05), (0.08, 0.0)], at(q.x, q.y, q.z + 0.20 - 0.007 * i), (0.2, 0, 0), n=14, amp=0.02, tint=(1.2, 0.80, 0.80))
    p.tube("chitin", [at(-2.20, 1.10, 2.05), at(-1.85, 1.95, 2.10), at(-2.05, 2.95, 2.05)], [0.075, 0.055, 0.005], n=10, tint=(1.6, 1.1, 0.7), tip=(3.0, 2.2, 1.2))


# Who minds the hollow, and the light they like: from the front, from behind, and from below.
KEEPERS = {
    "grafter": (grafter, ((1.0, 0.74, 0.48), 460), ((0.30, 0.95, 0.85), 620), ((1.0, 0.45, 0.12), 34)),
    "widow": (widow, ((0.80, 0.78, 1.0), 420), ((1.0, 0.22, 0.30), 900), ((1.0, 0.16, 0.20), 40)),
    "bonesetter": (bonesetter, ((1.0, 0.84, 0.62), 260), ((0.30, 0.95, 0.85), 800), ((0.20, 0.95, 0.70), 30)),
    "leech": (leech, ((0.90, 0.86, 1.0), 330), ((0.62, 0.35, 1.0), 900), ((1.0, 0.20, 0.25), 26)),
}


def hollow(who):
    """Inside an old tree. The left is the bench with one of the keepers, the right stays calm for the cards."""
    keeper, front, behind, below = KEEPERS[who]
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
    keeper(p, (-5.45, 0.95, 0.1))
    for args in ((-8.6, 7, 3.6, -1.0, 0.40, 1.3), (-2.4, 7, 3.6, 0.0, 0.36, 1.5), (0.8, 7, 4.3, -4.5, 0.34, 1.2), (4.6, 7, 3.7, -6.5, 0.36, 1.2), (8.2, 7, 3.3, -3.0, 0.40, 1.0), (2.6, 7, 2.4, -10.5, 0.34, 1.6), (-4.6, 7, 4.4, -6.0, 0.30, 1.2)):
        x, top, y, z, r, k = args
        lantern(p, x, top, y, z, r, k)
    p.build()
    sky((0.10, 0.16, 0.15), 0.25)
    lamp("AREA", (-2.2, 5.6, 6.5), *front, 1.6, (-5.3, 1.6, 0.5))
    lamp("AREA", (-10.0, 3.6, -2.6), *behind, 1.6, (-5.4, 2.2, 0))
    lamp("AREA", (-1.2, 3.6, -3.2), behind[0], behind[1] * 0.5, 1.6, (-5.4, 2.2, 0))
    lamp("POINT", (-5.9, -1.2, 3.4), *below, 0.5)
    lamp("AREA", (3.5, 5.5, -13.5), (0.95, 0.75, 0.40), 700, 3.5, (2, -3, -6))         # light at the end of the hollow
    haze = s.world.node_tree
    v = haze.nodes.new("ShaderNodeVolumeScatter")
    v.inputs["Color"].default_value, v.inputs["Density"].default_value, v.inputs["Anisotropy"].default_value = (0.9, 0.95, 0.85, 1), 0.012, 0.4
    haze.links.new(v.outputs[0], next(n for n in haze.nodes if n.type == "OUTPUT_WORLD").inputs["Volume"])
    cam = camera((0, 0.2, 14.5), (0, 0.0, 0))
    cam.data.sensor_fit, cam.data.angle = "VERTICAL", math.radians(42)
    cam.data.dof.use_dof, cam.data.dof.focus_distance, cam.data.dof.aperture_fstop = True, 14.0, 0.20
    shoot("hollow_" + who)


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


# --- the two worlds --------------------------------------------------------------------

def world(name):
    """The same heart in the same place twice: once as it grew, once as the machine keeps it."""
    s = scene(960, 480, 320, False)
    shine("skin")
    living = name == "living"
    rnd = random.Random(12)
    p, bed = Part(), Part()
    p.mass("flesh", [(0, -0.6, 0, 1.75), (-1.35, 0.55, 0.0, 1.45), (1.35, 0.55, 0.0, 1.45), (0, 0.8, -0.2, 1.35), (0, -1.75, 0, 0.95),
                     ([(-0.9, 1.4, 0), (-1.2, 2.5, 0.1), (-2.3, 3.1, 0), (-3.8, 3.2, -0.6)], [0.75, 0.62, 0.55, 0.50]),
                     ([(0.6, 1.4, 0), (0.75, 2.5, 0), (1.9, 3.1, -0.1), (3.6, 3.3, -0.8)], [0.80, 0.70, 0.60, 0.55])],
           voxel=0.06, amp=0.10, freq=1.4, tint=(0.62, 0.45, 0.5) if living else (0.50, 0.42, 0.46), tip=(1.0, 0.88, 0.84) if living else (0.86, 0.76, 0.74), smooth=8)
    for i in range(11):
        a = -2.7 + i * 0.40
        q = [Vector((0.3 * math.cos(a), 0.4 + 0.3 * math.sin(a), 1.55))]
        for k in range(1, 5):
            r = 0.55 * k
            q.append(Vector((r * math.cos(a + 0.18 * math.sin(k * 2 + i)), 0.2 + r * 0.92 * math.sin(a + 0.2 * math.sin(k + i)), 1.62 - 0.17 * k * k * 0.55)))
        p.tube("flesh", q, [0.12, 0.09, 0.07, 0.03], n=8, tint=(0.55, 0.10, 0.22), amp=0.2)
    verts, faces = [], []
    if living:
        n, m = 180, 90
        for j in range(m + 1):
            for i in range(n + 1):
                x, y = -9 + 18 * i / n, -5 + 13 * j / m
                verts.append(Vector((x, y, -2.0 + 0.7 * fbm((x, y, 0), 0.5, 3) + 0.25 * fbm((x, y, 0), 1.7, 5) + 0.05 * x * x * 0.5)))
        faces = [(j * (n + 1) + i, j * (n + 1) + i + 1, (j + 1) * (n + 1) + i + 1, (j + 1) * (n + 1) + i) for j in range(m) for i in range(n)]
        bed.add("moss", verts, faces, (0.95, 1.1, 0.7))
        for i in range(16):
            a = TAU * i / 16 + 0.1
            p.tube("bark", [polar(9.0, a, -0.4), polar(5.0, a + 0.12, -0.6), polar(2.9, a + 0.30, 0.45), polar(2.0, a + 0.62, 1.10), polar(1.7, a + 1.0, 1.05)], [0.55, 0.42, 0.26, 0.15, 0.04], n=14, amp=0.18, seed=i, steps=40, tint=(0.95, 0.90, 0.72))
            p.blob("moss", 0.36, polar(3.6, a + 0.24, 0.30), (1.3, 1.0, 0.6), amp=0.4, freq=3, sub=4, seed=i)
        for i, (x, y, k, tint, tip) in enumerate(((-4.6, -1.0, 1.25, MAGENTA, ROSE), (4.9, 0.9, 1.35, RUST, GOLD), (-5.9, 2.0, 0.85, ROSE, CREAM), (3.6, -2.5, 0.85, MAGENTA, GOLD), (6.6, -1.6, 0.95, ROSE, CREAM), (-2.9, -2.9, 0.65, RUST, GOLD), (-7.2, -2.3, 0.9, MAGENTA, ROSE))):
            q = Part("tmp")
            whorl(q, "petal", 9, 0.22 * k, 1.05 * k, 0.33 * k, 0.0, 0.30, curl=0.12, tint=tint, tip=tip)
            whorl(q, "petal", 7, 0.16 * k, 0.66 * k, 0.24 * k, 0.12, 0.66, phase=0.5, curl=0.10, tint=tip, tip=CREAM)
            q.blob("glow_amber", 0.17 * k, (0, 0, 0.28 * k), amp=0.05, sub=3)
            graft(p, q, Matrix.Translation((x, y, 0.45)) @ Matrix.Rotation(-x * 0.05, 4, "Y"))
        for i in range(44):
            a, r = i * 2.4, 3.4 + 4.6 * ((i * 0.618) % 1)
            q = polar(r, a, -0.7)
            p.petal("petal", rnd.uniform(1.0, 1.9), rnd.uniform(0.24, 0.40), q, (0.45, 0, a - PI / 2 + rnd.uniform(-.6, .6)), curl=-0.2, tint=LEAF, tip=LIME, seed=i)
        for i in range(26):
            p.blob("glow_amber" if i % 3 else "glow_teal", rnd.uniform(0.05, 0.10), polar(3.0 + 4.5 * ((i * 0.618) % 1), i * 2.4, 0.5), amp=0, sub=2)
    else:
        pick = lambda x, y, z: ("lumen", (1, 1, 1)) if rnd.random() < 0.30 else ("alloy", B.MID) if rnd.random() < 0.15 else ("plate", rnd.choice(((1, 1, 1), B.MID)))
        list(B.deck(bed, (-9, -4.8, 9, 8), 0.62, rnd, lambda x, y: -1.9 + 0.022 * x * x + rnd.uniform(0, 0.7), pick, -3.5, 0.05, 0.07))
        for i in range(16):
            a = TAU * i / 16 + 0.1
            B.hose(p, [polar(9.0, a, -0.4), polar(5.0, a + 0.12, -0.5), polar(3.1, a + 0.30, 0.55), polar(2.2, a + 0.52, 1.15), polar(1.9, a + 0.70, 0.95)], 0.24 if i % 2 else 0.15, n=16, clamps=(0.3, 0.55, 0.85), steps=60)
        for k, (z, r) in enumerate(((1.45, 1.62), (0.45, 2.62))):       # it is held
            B.gear(p, "alloy" if k else "plate", 28 + 12 * k, r * 0.98, r * 1.10, r * 0.86, z - 0.12, z + 0.12, 0.05, at=(0, -0.05, 0), tint=B.MID)
        for i in range(8):
            a = TAU * (i + 0.5) / 8
            B.box(p, "alloy", (1.15, 0.22, 0.18), polar(2.05, a, 1.02) - Vector((0, 0.05, 0)), (0, 0.78, a), 0.04, tint=B.MID)
            B.port(p, 0.13, polar(2.62, a, 0.66) - Vector((0, 0.05, 0)))
        B.port(p, 0.50, (0, -0.05, 1.72), iris=12)
        for i, (x, y, k) in enumerate(((-4.9, -1.2, 1.25), (5.1, 1.0, 1.35), (-6.5, 1.9, 0.95), (3.9, -2.6, 0.80), (7.0, -1.5, 1.05), (-7.4, -2.4, 0.9))):
            q = Part("tmp")
            B.gear(q, "alloy", 22, k * 0.90, k * 1.05, k * 0.55, -0.14, 0.14, 0.05, tint=B.MID if i % 2 else (1, 1, 1))
            for j in range(3):
                B.box(q, "alloy", (k * 1.2, 0.16, 0.14), (0, 0, 0), (0, 0, PI * j / 3 + i), 0.03, tint=B.MID)
            B.port(q, k * 0.17, (0, 0, 0.20))
            graft(p, q, Matrix.Translation((x, y, 0.30)))
        B.sharpen(p)
        B.sharpen(bed)
    p.build()
    bed.build()
    if living:
        sky((0.36, 0.46, 0.34), 0.45)
        lamp("AREA", (-5, 7, 8), (1.0, 0.88, 0.62), 1500, 4.0)
        lamp("AREA", (8, -1, 5), (0.45, 1.0, 0.72), 520, 4.0)
        lamp("POINT", (0, -3.2, 2.4), (1.0, 0.45, 0.16), 90, 0.5)
    else:
        sky((0.20, 0.26, 0.28), 0.40)
        lamp("AREA", (-5, 7, 8), (0.80, 0.94, 1.0), 1300, 2.0)
        lamp("AREA", (8, -2, 5), (0.30, 1.0, 0.35), 420, 3.0)
        lamp("POINT", (0, 0, 3.0), B.M.MATS["glow_signal"][0], 45, 0.4)
    cam = camera((0, -2.2, 13.0), (0, 0.1, 0))
    cam.data.sensor_fit, cam.data.angle = "VERTICAL", math.radians(32)
    cam.data.dof.use_dof, cam.data.dof.focus_distance, cam.data.dof.aperture_fstop = True, 11.8, 0.18
    shoot("world_" + name)


# --- the settings ----------------------------------------------------------------------

def roots():
    """Under the oldest tree: roots come together round a place in the middle, where something stands or beats. The sides stay calm."""
    s = scene(1920, 1080, 320, False)
    p = Part()
    verts, cols, faces = [], [], []
    nu, nv = 280, 100
    for i in range(nu + 1):                                                # an earthen tunnel that narrows towards a light
        a = TAU * i / nu
        for j in range(nv + 1):
            t = j / nv
            z = 9 - 30 * t
            fold = 0.7 * math.sin(a * 7 + 1.3 * math.sin(z * 0.4)) + 0.4 * math.sin(a * 19 + z * 0.6)
            r = 1.0 - 0.62 * max(0, t - 0.30) * 1.25
            q = Vector((12.2 * r * math.cos(a), 7.2 * r * math.sin(a), z))
            k = 1 + 0.05 * fold + 0.20 * fbm(q, 0.24, 4) + 0.06 * fbm(q, 1.0, 5)
            verts.append(Vector((q.x * k, q.y * k, z)))
            shade = 0.62 + 0.30 * fbm(q, 0.5, 9)
            cols.append((0.74 * shade, 0.68 * shade, 0.60 * shade))
    for i in range(nu):
        for j in range(nv):
            a, b = i * (nv + 1) + j, (i + 1) * (nv + 1) + j
            faces.append((a, b, b + 1, a + 1))
    p.add("bark", verts, faces, cols)
    # Great roots from all sides. They end in a ring round the middle and leave it open.
    for i in range(30):
        a = TAU * i / 30 + 0.20 * math.sin(i * 2.7)
        z = -1.0 - 7.5 * ((i * 0.618) % 1)
        r1 = 0.30 + 0.34 * ((i * 0.377) % 1)
        far, near = 1.35, 0.42 + 0.10 * math.sin(i * 1.9)
        way = [(11.8 * k * math.cos(a + w), 7.2 * k * math.sin(a + w), z + d) for k, w, d in ((far, 0, 1.5), (1.0, 0.05, 0.6), (0.78, 0.16 * math.sin(i), 0.0), (near + 0.08, 0.30 * math.sin(i), -0.8), (near, 0.55 * math.sin(i), -2.2))]
        p.tube("bark", way, [r1 * 2.2, r1 * 1.7, r1 * 1.2, r1 * 0.7, r1 * 0.12], n=20, amp=0.16, seed=i, steps=64, tint=(0.86, 0.74, 0.56), tip=(1.0, 0.86, 0.60))
        # Threads of light in them, brighter towards the middle.
        glow = ("glow_teal", "glow_amber", "glow_teal", "glow_moon")[i % 4]
        thread = [Vector(q) + Vector((0.2 * math.sin(k * 3 + i), 0.2 * math.cos(k * 2 + i), r1 * (1.55, 1.12, 0.66, 0.2)[k])) for k, q in enumerate(way[1:])]
        p.tube(glow, thread, [0.004, 0.012, 0.022, 0.006], n=6, amp=0.2, steps=50)
        for k in range(5):
            q = spline(way, 40)[12 + 5 * k]
            p.blob(glow, 0.035 + 0.02 * ((i * 0.7 + k * 0.4) % 1), Vector(q) + Vector((0.25 * math.sin(k * 5 + i), 0.25 * math.cos(k * 4 + i), r1 * 0.9)), amp=0, sub=2)
    for i in range(40):                                                    # rootlets that hang from above
        x, z, l = -11 + 22 * ((i * 0.618) % 1), -9 + 11 * ((i * 0.377) % 1), 0.8 + 2.4 * ((i * 0.731) % 1) * (0.35 + abs(-11 + 22 * ((i * 0.618) % 1)) / 11)
        p.tube("bark", [(x, 7.2, z), (x + 0.2 * math.sin(i), 6.4 - l * 0.6, z + 0.1), (x + 0.4 * math.sin(i * 2), 5.6 - l, z)], [0.07, 0.045, 0.008], n=6, tint=(1.0, 0.85, 0.6))
    for i in range(60):                                                    # moss and small mushrooms below
        x, z = -12 + 24 * ((i * 0.618 + 0.3) % 1), -8 + 12 * ((i * 0.443) % 1)
        y = -5.9 + 0.016 * x * x + 0.12 * z
        p.blob("moss", 0.9 + 0.5 * math.sin(i * 1.7), (x, y, z), (1.6, 0.55, 1.2), amp=0.32, freq=2.4, seed=i, sub=4, tint=(0.75, 1.05, 0.5))
        if i % 5 == 0 and abs(x) > 2.5:
            q = Part("tmp")
            h, r = 0.7 + 0.5 * math.sin(i) ** 2, 0.34 + 0.2 * math.cos(i) ** 2
            mushroom(q, 0, 0, 0, h, r, (0, 0, 0), i, (0.25, 0.75, 0.70) if i % 2 else (0.95, 0.34, 0.16), CREAM)
            q.blob("glow_teal" if i % 2 else "glow_amber", r * 0.22, (0, 0, h - 0.20 * r), (1.6, 1.6, 0.5), amp=0, sub=2)
            graft(p, q, Matrix.Translation((x, y + 0.4, z + 0.6)) @ Matrix.Rotation(-PI / 2, 4, "X"))
            lamp("POINT", (x, y + 0.4 + h * 0.75, z + 1.0), TEAL if i % 2 else AMBER, 7, 0.15)
    p.build()
    sky((0.08, 0.13, 0.12), 0.22)
    end = lamp("POINT", (0, 0.2, -11.5), (0.40, 0.92, 0.66), 1700, 1.6)        # the light at the end, behind whatever stands there
    end.visible_camera = False
    lamp("AREA", (-3, 6.4, -3), (1.0, 0.72, 0.36), 520, 3.0, (0, -4, -4))
    lamp("AREA", (-8.5, 4.5, 6), (1.0, 0.66, 0.36), 420, 2.5, (-7, -1, -3))
    lamp("AREA", (8.5, 4.5, 6), (0.62, 0.80, 1.0), 330, 2.5, (7, -1, -3))
    haze = s.world.node_tree
    v = haze.nodes.new("ShaderNodeVolumeScatter")
    v.inputs["Color"].default_value, v.inputs["Density"].default_value, v.inputs["Anisotropy"].default_value = (0.85, 0.95, 0.88, 1), 0.0075, 0.5
    haze.links.new(v.outputs[0], next(n for n in haze.nodes if n.type == "OUTPUT_WORLD").inputs["Volume"])
    cam = camera((0, 0, 14.5), (0, 0, 0))
    cam.data.sensor_fit, cam.data.angle = "VERTICAL", math.radians(44)
    cam.data.dof.use_dof, cam.data.dof.focus_distance, cam.data.dof.aperture_fstop = True, 15.0, 0.22
    shoot("hollow_roots")


def clear_resin(name, rough=0.10):
    """A drop without a colour of its own, which the game tints. Light gathers at its foot, and its rim is dark."""
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    b = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
    b.inputs["Base Color"].default_value, b.inputs["Roughness"].default_value = (0.10, 0.10, 0.10, 1), rough
    b.inputs["Coat Weight"].default_value, b.inputs["Coat Roughness"].default_value = 1.0, 0.04
    b.inputs["Emission Color"].default_value = (1, 1, 1, 1)
    where, axis, foot, facing, rim, both = (nt.nodes.new("ShaderNode" + kind) for kind in ("TexCoord", "SeparateXYZ", "MapRange", "LayerWeight", "MapRange", "Math"))
    foot.inputs["From Min"].default_value, foot.inputs["From Max"].default_value = -1.0, 1.0
    foot.inputs["To Min"].default_value, foot.inputs["To Max"].default_value = 0.95, 0.10
    facing.inputs["Blend"].default_value = 0.42
    rim.inputs["To Min"].default_value, rim.inputs["To Max"].default_value = 1.0, 0.07
    both.operation = "MULTIPLY"
    for a, z in ((where.outputs["Object"], axis.inputs[0]), (axis.outputs["Y"], foot.inputs["Value"]), (facing.outputs["Facing"], rim.inputs["Value"]), (foot.outputs[0], both.inputs[0]), (rim.outputs[0], both.inputs[1]), (both.outputs[0], b.inputs["Emission Strength"])):
        nt.links.new(a, z)
    return m


def small(name, objs, size, half):
    """A small picture on nothing, seen from straight ahead."""
    cam = camera((0, 0, 12), (0, 0, 0))
    cam.data.type, cam.data.ortho_scale = "ORTHO", 2 * half
    sky((0.50, 0.52, 0.52), 0.22)
    lamp("AREA", (-2.2, 4.2, 5.0), (1.0, 0.97, 0.92), 420, 1.6)
    lamp("AREA", (3.0, -3.0, 0.6), (0.9, 0.96, 1.0), 110, 1.8)
    shoot(name)


def cap():
    """A key: a drop of resin with a flat top. Grey, so that the game can tint it, and with corners that stay as they are when it is made wider."""
    scene(160, 160, 256, True)
    verts, cols, faces = [], [], []
    n, rings_ = 200, [(1.0, -0.30), (0.995, -0.08), (0.965, 0.09), (0.91, 0.20), (0.83, 0.265), (0.74, 0.27), (0.66, 0.245), (0.40, 0.225), (0.0, 0.22)]
    for k, (r, z) in enumerate(rings_):
        for i in range(n):
            a = TAU * i / n
            c, s = math.cos(a), math.sin(a)
            soft = 1 / (abs(c) ** 4.2 + abs(s) ** 4.2) ** (1 / 4.2)          # between a circle and a square
            q = Vector((r * soft * c, r * soft * s, z))
            verts.append(q * (1 + 0.012 * fbm(q, 1.3, 4)))
            cols.append((1, 1, 1))
    for k in range(len(rings_) - 1):
        for i in range(n):
            a, b = k * n + i, k * n + (i + 1) % n
            faces.append((a, b, b + n, a + n))
    p = Part()
    p.add("resin", verts, faces, cols)
    o = p.build()
    o.data.materials.clear()
    o.data.materials.append(clear_resin("cap"))
    small("cap", [o], 160, 1.06)


def bead():
    """A drop of resin on a string, for whatever goes from 0 to 10."""
    scene(128, 128, 256, True)
    p = Part()
    p.blob("resin", 1.0, amp=0.03, freq=1.2, sub=5)
    o = p.build()
    o.data.materials.clear()
    o.data.materials.append(clear_resin("bead", 0.05))
    small("bead", [o], 128, 1.08)


def way():
    """A leaf that points up the screen. The game turns it for the other three ways."""
    p = Part()
    for s in (-1, 1):
        p.petal("petal", 1.25, 0.42, (0, 0.05, 0.06), (0.10, 0, s * 2.25), curl=0.12, cup=0.30, tint=LEAF, tip=LIME, seed=s)
    p.petal("petal", 1.85, 0.50, (0, -0.55, 0.12), (0.12, 0, 0), curl=0.05, cup=0.25, belly=0.52, tint=LEAF, tip=GOLD, seed=5, vein=0.05)
    p.tube("bark", [(0.02, -1.25, 0.0), (-0.02, -0.7, 0.12), (0, -0.3, 0.14)], [0.05, 0.07, 0.05], n=9, tint=(1.0, 1.1, 0.5))
    p.blob("glow_amber", 0.10, (0, 0.05, 0.26), amp=0, sub=3)
    return [p], (0.0, -0.25, 1)


# What a piece of music is about, seen from above as in flight: a region, or the boss that waits there.
# The boss's models with their places, then what lies around: model, how many, how large, and how far from the middle.
LANDS = {
    "jungle": ([("sunmaw", (0, 0, 0), 1.0), ("mawcore", (0, 0, 0.6), 1.0)], [("bg_palm", 5, 1.0, 4.6), ("bg_fern", 6, 1.0, 5.2)], None),
    "swamp": ([("palecap", (0, 0, 0), 1.0), ("capcore", (0, 0, 1.2), 1.0)], [("bg_lily", 6, 1.0, 4.4), ("bg_caps", 5, 1.0, 5.0)], (0.10, 0.13, 0.05)),
    "water": ([("lotus", (0, 0, 0), 1.0), ("lotuscore", (0, 0, 0.8), 1.0)], [("bg_coral", 7, 1.0, 4.8), ("bg_weed", 5, 1.0, 4.6)], (0.02, 0.36, 0.46)),
    "desert": ([("oldbones", (0, 0, 0), 1.0), ("bonecrown", (0, 0, 0.5), 1.0)], [("bg_cactus", 5, 1.0, 4.8), ("bg_skull", 2, 1.0, 4.0)], None),
    "mountain": ([("frostbloom", (0, 0, 0), 1.0), ("frostcore", (0, 0, 0.8), 1.0)], [("bg_pines", 7, 1.0, 4.8)], None),
    # The head, and its links behind it in a bend.
    "trench": ([("chainhead", (1.35, 1.75, 0.6), 1.05, -0.75)] + [("bell", at, 0.98 - 0.03 * i, turn) for i, (at, turn) in enumerate((
        ((-0.35, 0.45, 0.3), -1.05), ((-2.00, -0.75, 0.2), -0.70), ((-2.25, -2.70, 0.1), 0.35), ((-0.65, -3.55, 0.0), 1.45), ((1.25, -3.10, 0.0), 1.95)))],
        [("bg_worms", 5, 0.8, 4.6), ("bg_smoker", 4, 0.7, 5.4)], None),
    "lava": ([("heart", (0, 0, 0), 1.0), ("heartcore", (0, 0, 1.5), 1.0)], [("bg_vent", 8, 1.0, 4.6), ("bg_lobe", 3, 0.8, 5.6)], None),
    # The bionic world.
    "skin": ([("unblinking", (0, 0, 0), 0.72), ("eyecore", (0, 0, 0.4), 0.9)], [("bg_graft", 4, 0.9, 5.0), ("bg_vents", 6, 0.9, 4.8)], None),
    "mains": ([("siphon", (0, 0, 0), 1.0), ("siphoncore", (0, 0, 0.8), 1.0)], [("bg_pipes", 5, 1.0, 4.8), ("bg_sluice", 5, 0.9, 5.0)], (0.30, 0.02, 0.02)),
    "cradle": ([("midwife", (0, -0.3, 0), 0.92), ("wombcore", (0, -0.3, 1.7), 1.0)], [("bg_vat", 7, 1.0, 4.8), ("bg_racks", 4, 0.8, 5.4)], (0.02, 0.20, 0.20)),
    "works": ([("millwheel", (0, 0, 0), 0.88), ("millcore", (0, 0, 0.7), 1.0)], [("bg_crucible", 6, 1.0, 4.8), ("bg_press", 4, 0.9, 5.0)], None),
    "mind": ([("choir", (0, 0, 0), 0.74), ("choircore", (0, 0, 0.6), 0.9)], [("bg_ganglion", 4, 1.0, 5.2), ("bg_spire", 5, 0.9, 4.6)], None),
    "engine": ([("metronome", (0, -0.5, 0), 0.90), ("enginecore", (0, -0.5, 1.6), 1.1)], [("bg_gears", 7, 1.0, 4.6), ("bg_pistons", 4, 0.9, 5.2)], None),
}
# The light of its regions, as in `accent` in src/world.rs.
ACCENTS = {"skin": (0.22, 1.0, 0.10), "mains": (1.0, 0.07, 0.05), "cradle": (0.04, 0.86, 0.74), "works": (1.0, 0.30, 0.03), "mind": (0.38, 0.22, 1.0), "engine": (0.72, 0.88, 1.0)}


def place(model, at, k, turn=0.0):
    """Puts one of the game's own models into the picture, in the surfaces of the game."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=os.path.join(M.OUT, model + ".glb"))
    new = [o for o in bpy.data.objects if o not in before]
    # The importer stands models up, but these are made lying down.
    m = Matrix.Translation(at) @ Matrix.Rotation(turn, 4, "Z") @ Matrix.Scale(k, 4) @ Matrix.Rotation(-PI / 2, 4, "X")
    for o in new:
        if o.parent is None:
            o.matrix_world = m @ o.matrix_world
        if o.type != "MESH":
            continue
        if len(o.data.color_attributes):
            o.data.color_attributes[0].name = "Col"
        for slot in o.material_slots:
            name = slot.material.name.split(".")[0].removeprefix("raw_")
            slot.material.name = "raw_" + name
            slot.material = surface(name)
    return new


def shine(region):
    """Everything that glows in the bionic world takes the light of its region."""
    for depth in ("", "near_", "deep_"):
        M.MATS[depth + "glow_signal"] = (ACCENTS.get(region, ACCENTS["skin"]), 0.4, 5)


def flood(color, z):
    """What stands in the valleys of a region."""
    m = bpy.data.materials.new("pool")
    m.use_nodes = True
    b = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    b.inputs["Base Color"].default_value, b.inputs["Roughness"].default_value, b.inputs["Alpha"].default_value = (*color, 1), 0.12, 0.62
    bpy.ops.mesh.primitive_plane_add(size=60, location=(0, 0, z))
    bpy.context.object.data.materials.append(m)


def kindle():
    """Molten rock glows where its texture says so."""
    molten = bpy.data.materials.get("lava")
    if molten:
        nt = molten.node_tree
        b = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
        t = nt.nodes.new("ShaderNodeTexImage")
        t.image = bpy.data.images.load(os.path.join(M.ROOT, "assets", "textures", "lava_e.png"), check_existing=True)
        nt.links.new(t.outputs[0], b.inputs["Emission Color"])
        b.inputs["Emission Strength"].default_value = 5.0


def tune(name):
    region = name.split("_")[-1]
    boss, around, pool = LANDS[region]
    s = scene(320, 320, 192, False)
    shine(region)
    place("land_" + region, (0, 0, -6.0), 1.0)
    if pool:
        flood(pool, -5.6)
    fight = "boss" in name
    for model, count, k, far in around:
        for i in range(count):
            a = TAU * i / count + 0.7 * math.sin(i * 2.3 + len(model))
            # Without a boss the land itself has to be seen.
            if not fight and i % 2:
                continue
            r = far * (1.25 if fight else 0.62 + 0.95 * ((i * 0.618) % 1))
            place(model, (r * math.cos(a), r * math.sin(a), -5.0 + 0.3 * (i % 3)), k, a * 2.1)
    if fight:
        for part in boss:
            place(*part)
    kindle()
    if region == "trench":                                          # no daylight, only what somebody brought along
        sky((0.05, 0.16, 0.30), 0.10)
        lamp("AREA", (-3, 4, 7), (1.0, 0.72, 0.42), 520, 2.0)
        lamp("AREA", (5, -3, 5), (0.30, 0.75, 1.0), 420, 3.0)
    else:
        sky((0.42, 0.52, 0.50), 0.40)
        lamp("AREA", (-7, 9, 12), (1.0, 0.86, 0.66), 2600, 5.0)
        lamp("AREA", (9, 1, 5), (0.35, 0.95, 0.90), 700, 4.0)
    cam = camera((0, 0, 30), (0, 0, 0))
    cam.data.angle = math.radians(17.5 if fight else 26)
    shoot(name)


# --- the overview of all regions ---------------------------------------------------------

def bulge(living):
    """The outline of a drop from its tip to its foot, as (distance from the axis, height). The glass of the machine is a ball."""
    out = []
    for i in range(97):
        a = PI * i / 96
        tip = ((1 + math.cos(a)) / 2) ** 8 if living else 0.0
        out.append((math.sin(a) * (1 - tip), math.cos(a) + 0.45 * tip))
    return out


def turned(name, outline, r, mat, back=False):
    """The outline turned around the axis that points up the picture, whole or only its back half."""
    n, verts, faces = 160, [], []
    for i in range(n + 1):
        a = (PI + PI * i / n) if back else TAU * i / n
        verts += [(r * x * math.cos(a), r * y, r * x * math.sin(a)) for x, y in outline]
    m = len(outline)
    faces = [(i * m + j, i * m + j + 1, (i + 1) * m + j + 1, (i + 1) * m + j) for i in range(n) for j in range(m - 1)]
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts, [], faces)
    o = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(o)
    import bmesh
    b = bmesh.new()
    b.from_mesh(me)
    bmesh.ops.remove_doubles(b, verts=b.verts, dist=1e-4)
    bmesh.ops.recalc_face_normals(b, faces=b.faces)
    b.to_mesh(me)
    b.free()
    me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
    me.materials.append(mat)
    return o


def pane(tint, glow):
    """Glass that bends what lies behind it a little, takes on colour towards its rim and lets the light in."""
    m = bpy.data.materials.new("pane")
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.clear()
    new, link = nt.nodes.new, nt.links.new
    out, front, inside, shine_, clear, path, bright, rim, bend, color, lit, both, much = (new("ShaderNode" + k) for k in ("OutputMaterial", "MixShader", "MixShader", "BsdfGlossy", "BsdfTransparent", "LightPath", "Fresnel", "LayerWeight", "BsdfRefraction", "ValToRGB", "Emission", "AddShader", "MapRange"))
    shine_.inputs["Roughness"].default_value, bright.inputs["IOR"].default_value = 0.03, 1.55
    rim.inputs["Blend"].default_value = 0.50
    color.color_ramp.elements[0].color, color.color_ramp.elements[0].position = (1, 1, 1, 1), 0.35
    color.color_ramp.elements[1].color, color.color_ramp.elements[1].position = (*tint, 1), 1.0
    link(rim.outputs["Facing"], color.inputs[0])
    link(color.outputs[0], bend.inputs["Color"])
    bend.inputs["IOR"].default_value, bend.inputs["Roughness"].default_value = 1.13, 0.0
    link(bright.outputs[0], front.inputs[0])
    link(bend.outputs[0], front.inputs[1])
    link(shine_.outputs[0], front.inputs[2])
    link(path.outputs["Is Shadow Ray"], inside.inputs[0])
    lit.inputs["Color"].default_value = (*tint, 1)                  # light that was caught in it comes out at the rim
    much.interpolation_type = "SMOOTHERSTEP"
    much.inputs["From Min"].default_value, much.inputs["From Max"].default_value, much.inputs["To Max"].default_value = 0.42, 1.0, glow
    link(rim.outputs["Facing"], much.inputs["Value"])
    link(much.outputs[0], lit.inputs["Strength"])
    link(front.outputs[0], both.inputs[0])
    link(lit.outputs[0], both.inputs[1])
    link(both.outputs[0], inside.inputs[1])
    link(clear.outputs[0], inside.inputs[2])
    link(inside.outputs[0], out.inputs["Surface"])
    return m


def keep_inside(outline, r):
    """The land goes on for ever, and the glass does not: whatever is outside of it becomes invisible."""
    lo, hi = min(y for _, y in outline), max(y for _, y in outline)
    for m in {s.material for o in bpy.context.scene.objects if o.type == "MESH" for s in o.material_slots if s.material}:
        nt = m.node_tree
        new, link = nt.nodes.new, nt.links.new
        out = next(n for n in nt.nodes if n.type == "OUTPUT_MATERIAL")
        was = out.inputs["Surface"].links[0].from_socket
        def calc(op, a, b=0.0):
            n = new("ShaderNodeMath")
            n.operation = op
            for i, v in enumerate((a, b)):
                if isinstance(v, (int, float)):
                    n.inputs[i].default_value = v
                else:
                    link(v, n.inputs[i])
            return n.outputs[0]
        where, axes, limit, clear, cut = (new("ShaderNode" + k) for k in ("NewGeometry", "SeparateXYZ", "FloatCurve", "BsdfTransparent", "MixShader"))
        link(where.outputs["Position"], axes.inputs[0])
        x, y, z = axes.outputs
        curve = limit.mapping.curves[0]
        pts = sorted(((h - lo) / (hi - lo), w) for w, h in outline[::6])
        while len(curve.points) < len(pts):
            curve.points.new(0.5, 0.5)
        for p, (h, w) in zip(curve.points, pts):
            p.location = (h, w)
        limit.mapping.update()
        link(calc("DIVIDE", calc("SUBTRACT", calc("DIVIDE", y, r), lo), hi - lo), limit.inputs["Value"])
        away = calc("SQRT", calc("ADD", calc("MULTIPLY", x, x), calc("MULTIPLY", z, z)))
        link(calc("LESS_THAN", away, calc("MULTIPLY", limit.outputs[0], r)), cut.inputs[0])
        link(clear.outputs[0], cut.inputs[1])
        link(was, cut.inputs[2])
        link(cut.outputs[0], out.inputs["Surface"])
        m.name = "inside_" + m.name                                 # what holds the glass wears the same surfaces, uncut


# What the air inside looks like in the distance, and the glass at its rim.
AIR = {"jungle": (0.05, 0.12, 0.03), "swamp": (0.07, 0.09, 0.04), "water": (0.01, 0.20, 0.28), "desert": (0.42, 0.22, 0.09), "mountain": (0.26, 0.40, 0.60), "trench": (0.004, 0.02, 0.05), "lava": (0.16, 0.02, 0.005)}


def drop(name):
    """A region and its boss in a drop of resin that hangs from the bough, or in a glass that the machine holds. `src/regions.rs` hangs them up."""
    region = name.split("_")[-1]
    boss, around, pool = LANDS[region]
    living = region in AIR
    s = scene(480, 600, 320, True)
    s.cycles.transparent_max_bounces, s.cycles.max_bounces, s.cycles.transmission_bounces = 160, 16, 12       # needles lie in many layers
    shine(region)
    light = ACCENTS.get(region, (1.0, 0.62, 0.22))
    r, outline = (5.3 if living else 4.75), bulge(living)
    place("land_" + region, (0, 0, -4.6), 0.62)
    if pool:
        flood(pool, -4.25)
    for model, count, k, far in around:
        for i in range(count):
            a = TAU * i / count + 0.7 * math.sin(i * 2.3 + len(model))
            d = far * 0.80
            place(model, (d * math.cos(a), d * math.sin(a), -3.5 + 0.2 * (i % 3)), k * 0.62, a * 2.1)
    small_ = 0.80 if living else 0.74
    for part in boss:
        model, at, k, *turn_ = part
        place(model, Vector(at) * small_ + Vector((0, 0, -0.9)), k * small_, *turn_)
    kindle()
    keep_inside(outline, r * 0.975)
    air = bpy.data.materials.new("air")
    air.use_nodes = True
    b = next(n for n in air.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    c = AIR.get(region, tuple(0.05 * v + 0.006 for v in light))
    b.inputs["Base Color"].default_value, b.inputs["Roughness"].default_value = (*c, 1), 0.9
    b.inputs["Emission Color"].default_value, b.inputs["Emission Strength"].default_value = (*c, 1), 0.35
    turned("air", outline, r * 0.985, air, back=True)
    turned("glass", outline, r, pane((1.0, 0.46, 0.09) if living else tuple(0.35 + 0.5 * v for v in light), 0.95 if living else 0.35))
    p = Part()
    if living:                                                      # it hangs like a fruit
        p.tube("bark", [(0.14, 8.3, 0.1), (-0.05, 7.8, 0.2), (0.04, 7.3, 0.1), (0.0, 6.7, 0.0)], [0.24, 0.22, 0.30, 0.52], n=18, amp=0.20, steps=30, tint=(1.0, 0.92, 0.55), tip=(1.0, 0.92, 0.6))
        for i in range(9):                                          # sepals lie on its shoulders
            turn_ = -1.15 + 2.3 * i / 8 + 0.10 * math.sin(i * 2.3)
            p.petal("petal", 2.75 + 0.5 * math.sin(i * 1.7), 0.50, (0.10 * math.sin(turn_), 7.15, 0.15 + 0.30 * math.cos(turn_)), (-0.30, 0.0, PI + turn_), curl=0.16, cup=0.30, ruffle=0.06, belly=0.45, tint=LEAF, tip=LIME, seed=i)
        for i in range(5):
            turn_ = -0.8 + 0.4 * i
            p.petal("petal", 1.55, 0.36, (0, 7.30, 0.50), (-0.10, 0.0, PI + turn_), curl=0.22, cup=0.30, tint=LIME, tip=GOLD, seed=i + 20)
    else:                                                           # it is held
        ring = lambda q, n=48: [(q * math.cos(TAU * i / n), q * math.sin(TAU * i / n)) for i in range(n)]
        B.hoop(p, "plate", ring(5.38), ring(4.70), -0.55, 0.30, 0.10, tint=B.MID)
        B.gear(p, "alloy", 30, 5.12, 5.38, 4.92, 0.28, 0.52, 0.05, tint=(1, 1, 1))
        for i in range(6):
            a = TAU * i / 6 + PI / 6
            B.box(p, "alloy", (1.15, 0.52, 0.42), polar(4.86, a, 0.72), (0, 0.42, a), 0.08, tint=(1, 1, 1))
            B.box(p, "plate", (0.62, 0.70, 0.30), polar(5.06, a, 0.50), (0, 0.0, a), 0.06, tint=B.MID)
            B.port(p, 0.13, polar(5.02, a + PI / 6, 0.60))
        B.bolts(p, 5.02, 36, 0.52, 0.055)
        B.turn(p, "alloy", [(1.25, -1.0), (1.35, -0.7), (1.05, -0.5), (1.05, 0.3), (1.30, 0.45), (1.30, 0.95), (0.95, 1.10), (0.95, 2.1), (0.2, 2.2)], (0, 5.75, -0.1), (-PI / 2, 0, 0), n=40, tint=B.MID)
        for x in (-0.55, 0.0, 0.55):
            B.box(p, "glow_signal", (0.16, 0.44, 0.10), (x, 6.0, 0.95), cut=0.02)
        for s_ in (-1, 1):
            B.hose(p, [(s_ * 3.6, 3.9, 0.35), (s_ * 3.3, 5.6, 0.6), (s_ * 1.9, 6.7, 0.5), (s_ * 0.7, 7.0, 0.2)], 0.21, n=16, clamps=(0.12, 0.5, 0.86), steps=50)
        B.sharpen(p)
    p.build()
    if region == "trench":
        sky((0.05, 0.16, 0.30), 0.16)
        lamp("AREA", (-3, 4, 9), (1.0, 0.72, 0.42), 700, 2.0)
        lamp("AREA", (6, -4, 7), (0.30, 0.75, 1.0), 620, 3.0)
    else:
        sky((0.42, 0.52, 0.50), 0.42)
        lamp("AREA", (-8, 10, 13), (1.0, 0.88, 0.70), 3000, 4.0)
        lamp("AREA", (10, -2, 6), (0.35, 0.95, 0.90) if living else light, 800, 3.0)
    for o in [o for o in bpy.context.scene.objects if o.type == "LIGHT"]:
        o.visible_glossy = False
    for at, color, power, long, wide in (((-11, 10, 4.5), (1.0, 0.97, 0.92), 330, 9.0, 2.6), ((9, -11, 1.5), light, 420, 8.0, 3.0)):        # these are seen in the glass, at its shoulder and at its foot
        o = lamp("AREA", at, color, power, long)
        o.data.shape, o.data.size_y = "ELLIPSE", wide
        o.matrix_world = Matrix.Translation(at) @ Matrix((Vector((-at[1], at[0], 0)).normalized(), Vector(at).normalized().cross(Vector((-at[1], at[0], 0)).normalized()), Vector(at).normalized())).transposed().to_4x4()
    cam = camera((0, 1.2, 60), (0, 1.2, 0))
    cam.data.sensor_fit, cam.data.angle = "VERTICAL", 2 * math.atan(6.8 / 60)
    shoot(name)


WORLDS = ("living", "bionic")
PLAIN = {"rings": rings, "roots": roots, "cap": cap, "bead": bead}
TUNES = [f"tune_{kind}{region}" for region in LANDS for kind in ("", "boss_")]
DROPS = [f"drop_{region}" for region in LANDS]
asked = [a for a in argv if not a.startswith("--")] or [*ITEMS, *GIFTS, *KEEPERS, *PLAIN, "way", *TUNES, *DROPS, *WORLDS]
for name in asked:
    if name in PLAIN:
        PLAIN[name]()
    elif name in KEEPERS:
        hollow(name)
    elif name in WORLDS:
        world(name)
    elif name in TUNES:
        tune(name)
    elif name in DROPS:
        drop(name)
    else:
        item(name)
