"""Grows every DIASTOLE model and writes assets/models/*.glb.

Run:  Blender -b --factory-startup -P tools/make_models.py [-- [groups] [--sheet out.png]]
`groups` are names from ALL at the end of this file, to make only those.

Conventions shared with the game:
  * Models are authored in game space: +X right, +Y up-screen, +Z to camera,
    and exported without the glTF Y-up conversion.
  * Materials carry only a name. The game maps names to shared PBR materials
    (the surfaces from make_textures.py and "glow_*" bioluminescence).
  * Vertex colour tints the shared texture: a base-to-tip gradient, darkened in
    creases, so one petal texture serves every flower.
  * Node names animate: "spin_<turns/s>_*" turns about local Z,
    "flap_<hz>_*" beats about local Y, "sway_<hz>_*" rocks about local Z and
    "pulse_<hz>_*" breathes in scale.
"""
import math
import os
import random
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector, noise
from mathutils.bvhtree import BVHTree

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "assets", "models")
os.makedirs(OUT, exist_ok=True)
TAU, PI = math.tau, math.pi
WHITE = (1, 1, 1)

# Preview colours for the contact sheet: colour, roughness, emission.
MATS = {
    "bark": ((0.30, 0.20, 0.13), 0.8, 0), "moss": ((0.13, 0.26, 0.06), 0.9, 0), "flesh": ((0.62, 0.20, 0.18), 0.3, 0),
    "petal": ((0.92, 0.90, 0.88), 0.5, 0), "chitin": ((0.12, 0.24, 0.30), 0.25, 0), "pith": ((0.82, 0.76, 0.66), 0.6, 0),
    "resin": ((0.85, 0.40, 0.06), 0.12, 0), "sand": ((0.80, 0.58, 0.35), 0.85, 0), "rock": ((0.38, 0.37, 0.36), 0.8, 0),
    "snow": ((0.92, 0.95, 1.0), 0.6, 0), "bone": ((0.90, 0.84, 0.70), 0.6, 0), "lava": ((0.9, 0.16, 0.02), 0.6, 1.5), "glow_amber": ((1.0, 0.50, 0.10), 0.4, 5), "glow_teal": ((0.10, 0.90, 0.80), 0.4, 5),
    "glow_ruby": ((1.0, 0.07, 0.10), 0.4, 5), "glow_moon": ((0.60, 0.75, 1.0), 0.4, 5),
    "glow_violet": ((0.72, 0.20, 1.0), 0.4, 5),
}


def material(name):
    m = bpy.data.materials.get(name)
    if m:
        return m
    color, rough, emit = MATS[name]
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    b = next(n for n in nt.nodes if n.type == "BSDF_PRINCIPLED")
    vc = nt.nodes.new("ShaderNodeVertexColor")
    vc.layer_name = "Col"
    mul = nt.nodes.new("ShaderNodeVectorMath")
    mul.operation = "MULTIPLY"
    mul.inputs[1].default_value = color
    nt.links.new(vc.outputs[0], mul.inputs[0])
    nt.links.new(mul.outputs[0], b.inputs["Base Color"])
    b.inputs["Roughness"].default_value = rough
    if emit:
        b.inputs["Emission Color"].default_value = (*color, 1)
        b.inputs["Emission Strength"].default_value = emit
    return m


def lerp(a, b, t):
    return tuple(x + (y - x) * t for x, y in zip(a, b))


def fbm(p, freq, seed=0.0, octaves=4):
    """Fractal noise in roughly -1..1."""
    return noise.fractal(Vector(p) * freq + Vector((seed * 7.3, seed * 3.1, seed * 5.7)), 1.0, 2.0, octaves)


def polar(r, a, z=0.0):
    return Vector((r * math.cos(a), r * math.sin(a), z))


def spline(pts, n):
    """Catmull-Rom through the points."""
    p = [Vector(q) for q in pts]
    p = [p[0] * 2 - p[1]] + p + [p[-1] * 2 - p[-2]]
    out = []
    for i in range(n + 1):
        u = i / n * (len(p) - 3)
        k = min(int(u), len(p) - 4)
        t = u - k
        a, b, c, d = p[k:k + 4]
        out.append(0.5 * ((2 * b) + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t ** 3))
    return out


def ramp(vals, t):
    x = t * (len(vals) - 1)
    i = min(int(x), len(vals) - 2)
    return vals[i] + (vals[i + 1] - vals[i]) * (x - i)


def euler(r):
    return Matrix.Rotation(r[2], 4, "Z") @ Matrix.Rotation(r[1], 4, "Y") @ Matrix.Rotation(r[0], 4, "X")


class Part:
    """One glTF node. Primitives accumulate into a single multi-material mesh."""

    def __init__(self, name="body", at=(0, 0, 0)):
        self.name, self.at = name, Vector(at)
        self.bm = bmesh.new()
        self.col = self.bm.loops.layers.color.new("Col")
        self.uv = self.bm.loops.layers.uv.new("UVMap")
        self.slots = []
        self.warm = 1.12                                            # creases go warmer as they go darker

    def add(self, mat, verts, faces, tint=None, uvs=None, at=(0, 0, 0), rot=(0, 0, 0)):
        """verts are points; tint is one colour or one per vertex; uvs one per vertex or None."""
        if mat not in self.slots:
            self.slots.append(mat)
        idx, m = self.slots.index(mat), Matrix.Translation(at) @ euler(rot)
        vs = [self.bm.verts.new(m @ Vector(v)) for v in verts]
        for f in faces:
            try:
                face = self.bm.faces.new([vs[i] for i in f])
            except ValueError:
                continue
            face.material_index, face.smooth = idx, True
            for l, i in zip(face.loops, f):
                c = tint[i] if isinstance(tint, list) else (tint or WHITE)
                l[self.col] = (*c, 1)
                # u = -999 marks "project me later".
                l[self.uv].uv = uvs[i] if uvs else (-999, 0)
        return self

    def blob(self, mat, r, at=(0, 0, 0), scale=(1, 1, 1), amp=0.12, freq=1.6, seed=0.0, tint=None, tip=None, ribs=0, rib=0.08,
             rot=(0, 0, 0), sub=4):
        """A sphere sculpted by fractal noise; `ribs` cuts lengthwise furrows about Y."""
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=sub, radius=1)
        verts, cols = [], []
        for v in bm.verts:
            n = v.co.normalized()
            k = 1 + amp * fbm(n, freq, seed)
            if ribs:
                k *= 1 + rib * math.cos(ribs * math.atan2(n.x, n.z)) * (1 - n.y * n.y)
            verts.append(Vector((n.x * scale[0], n.y * scale[1], n.z * scale[2])) * r * k)
            cols.append(lerp(tint or WHITE, tip or tint or WHITE, n.y * 0.5 + 0.5))
        faces = [[v.index for v in f.verts] for f in bm.faces]
        bm.free()
        return self.add(mat, verts, faces, cols, at=at, rot=rot)

    def tube(self, mat, pts, radii, n=12, amp=0.10, freq=1.4, seed=0.0, tint=None, tip=None, at=(0, 0, 0), rot=(0, 0, 0), steps=None):
        """A tendril: rounded, noisy tube swept along a spline."""
        steps = steps or max(8, 7 * (len(pts) - 1))
        path = spline(pts, steps)
        verts, cols, uvs, faces = [], [], [], []
        t0 = (path[1] - path[0]).normalized()
        side = t0.orthogonal().normalized()
        length = 0.0
        for i, p in enumerate(path):
            t = (path[min(i + 1, steps)] - path[max(i - 1, 0)]).normalized()
            side = (side - t * side.dot(t)).normalized()
            up = t.cross(side)
            u = i / steps
            r = ramp(radii, u) * (min(1.0, math.sqrt(max(0.02, 1 - (1 - min(1, u * steps / 1.6)) ** 2))))
            length += (p - path[i - 1]).length if i else 0
            for j in range(n + 1):
                a = TAU * j / n
                d = side * math.cos(a) + up * math.sin(a)
                verts.append(p + d * r * (1 + amp * fbm(p + d * r, freq / max(0.15, ramp(radii, 0)) * 0.4, seed)))
                cols.append(lerp(tint or WHITE, tip or tint or WHITE, u))
                uvs.append((length / 3.0, j / n * max(0.12, r * 2)))
        for i in range(steps):
            for j in range(n):
                a, b = i * (n + 1) + j, (i + 1) * (n + 1) + j
                faces.append((a, a + 1, b + 1, b))
        for i, p, rev in ((0, path[0], True), (steps, path[-1], False)):
            c = len(verts)
            verts.append(p)
            cols.append(cols[i * (n + 1)])
            uvs.append(uvs[i * (n + 1)])
            for j in range(n):
                a = i * (n + 1) + j
                faces.append((c, a + 1, a) if rev else (c, a, a + 1))
        return self.add(mat, verts, faces, cols, uvs, at, rot)

    def petal(self, mat, length, width, at=(0, 0, 0), rot=(0, 0, 0), curl=0.0, cup=0.25, ruffle=0.04, waves=5, belly=0.62,
              thick=0.035, tint=None, tip=None, vein=0.03, nu=20, nv=10, seed=0.0):
        """A leaf, petal or wing growing along +Y from the origin."""
        top, cols, uvs = [], [], []
        for i in range(nu + 1):
            u = i / nu
            w = width * math.sin(PI * min(1.0, 0.04 + 0.96 * u) ** (math.log(0.5) / math.log(belly))) ** 0.75 if 0 < u < 1 else width * 0.10 * (1 - u)
            for j in range(nv + 1):
                v = j / nv * 2 - 1
                rib = vein * (math.exp(-(v * 6) ** 2) + 0.45 * max(0, math.cos((u * 7 - abs(v) * 2.2) * TAU)) ** 6 * (1 - abs(v)))
                z = curl * u * u * length + cup * width * v * v * (1 - 0.4 * u) + rib
                z += ruffle * abs(v) ** 2 * math.sin(u * waves * TAU + seed + v) + 0.02 * fbm((u * 3, v, seed), 1.5, seed)
                top.append(Vector((v * w, u * length, z)))
                edge = 1 - 0.18 * abs(v) ** 3
                c = lerp(tint or WHITE, tip or tint or WHITE, min(1, u * 0.8 + 0.25 * abs(v)))
                cols.append(tuple(x * edge * (1 - 0.16 * rib / max(vein, 1e-6)) for x in c))
                uvs.append((v * w / 3 + 0.5, u * length / 3))
        k = len(top)
        verts = top + [p - Vector((0, 0, thick)) for p in top]
        idx = lambda i, j: i * (nv + 1) + j
        faces = []
        for i in range(nu):
            for j in range(nv):
                q = (idx(i, j), idx(i, j + 1), idx(i + 1, j + 1), idx(i + 1, j))
                faces += [q, tuple(x + k for x in reversed(q))]
        rim = [idx(0, j) for j in range(nv + 1)] + [idx(i, nv) for i in range(1, nu + 1)] + [idx(nu, j) for j in range(nv - 1, -1, -1)] + [idx(i, 0) for i in range(nu - 1, 0, -1)]
        for a, b in zip(rim, rim[1:] + rim[:1]):
            faces.append((b, a, a + k, b + k))
        return self.add(mat, verts, faces, cols + cols, uvs + uvs, at, rot)

    def dish(self, mat, profile, at=(0, 0, 0), rot=(0, 0, 0), n=72, amp=0.05, freq=1.0, seed=0.0, lobes=0, lobe=0.05, tint=None, tip=None):
        """Revolved (radius, z) profile with wobble and optional lobed rim."""
        rmax = max(r for r, _ in profile)
        verts, cols, faces = [], [], []
        for k, (r, z) in enumerate(profile):
            for i in range(n):
                a = TAU * i / n
                q = r * (1 + lobe * math.cos(lobes * a) * (r / rmax) ** 2) if lobes else r
                p = polar(q, a, z)
                d = 1 + amp * fbm(p, freq, seed)
                verts.append(Vector((p.x * d, p.y * d, z + amp * 0.6 * fbm(p, freq * 1.4, seed + 9))))
                cols.append(lerp(tint or WHITE, tip or tint or WHITE, r / rmax))
        for k in range(len(profile) - 1):
            for i in range(n):
                a, b = k * n + i, k * n + (i + 1) % n
                faces.append((a, b, b + n, a + n))
        return self.add(mat, verts, faces, cols, at=at, rot=rot)

    def mass(self, mat, shapes, voxel=0.10, amp=0.05, freq=1.5, seed=0.0, tint=None, tip=None, smooth=4):
        """Fuses balls (x, y, z, r) and tubes (points, radii) into one skin."""
        tmp = Part("tmp")
        for s in shapes:
            if len(s) == 4 and not hasattr(s[0], "__len__"):
                tmp.blob(mat, s[3], s[:3], amp=0.16, freq=1.3, seed=seed + s[0], sub=3)
            else:
                tmp.tube(mat, s[0], s[1], n=10, seed=seed)
        me = bpy.data.meshes.new("mass")
        tmp.bm.to_mesh(me)
        tmp.bm.free()
        o = bpy.data.objects.new("mass", me)
        bpy.context.scene.collection.objects.link(o)
        r = o.modifiers.new("r", "REMESH")
        r.mode, r.voxel_size = "VOXEL", voxel
        sm = o.modifiers.new("s", "SMOOTH")
        sm.iterations, sm.factor = smooth, 0.5
        ev = o.evaluated_get(bpy.context.evaluated_depsgraph_get())
        em = ev.to_mesh()
        zs = [v.co.z for v in em.vertices]
        lo, hi = min(zs), max(zs)
        verts, cols = [], []
        for v in em.vertices:
            verts.append(v.co + v.normal * amp * fbm(v.co, freq, seed))
            cols.append(lerp(tint or WHITE, tip or tint or WHITE, (v.co.z - lo) / max(1e-6, hi - lo)))
        faces = [tuple(p.vertices) for p in em.polygons]
        ev.to_mesh_clear()
        bpy.data.objects.remove(o)
        return self.add(mat, verts, faces, cols)

    def build(self):
        bm = self.bm
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        bm.normal_update()
        # Crease shading: vertices sunk below their neighbours go darker and warmer.
        shade = {}
        for v in bm.verts:
            if not v.link_edges:
                continue
            c = sum((e.other_vert(v).co - v.co).normalized().dot(v.normal) for e in v.link_edges) / len(v.link_edges)
            shade[v] = max(0.42, min(1.16, 1.0 - 2.1 * c))
        for f in bm.faces:
            n = f.normal
            ax = max(range(3), key=lambda i: abs(n[i]))
            for l in f.loops:
                k = shade.get(l.vert, 1.0)
                r, g, b, _ = l[self.col]
                l[self.col] = (min(1, r * k), min(1, g * k ** self.warm), min(1, b * k ** (1 + (self.warm - 1) * 2 / 3)), 1)
                if l[self.uv].uv.x < -900:
                    c = l.vert.co + self.at
                    p = (c.y, c.z) if ax == 0 else (c.x, c.z) if ax == 1 else (c.x, c.y)
                    l[self.uv].uv = (p[0] / 5.0, p[1] / 5.0)
        me = bpy.data.meshes.new(self.name)
        bm.to_mesh(me)
        bm.free()
        for s in self.slots:
            me.materials.append(material(s))
        me.color_attributes.active_color_index = me.color_attributes.render_color_index = 0
        o = bpy.data.objects.new(self.name, me)
        bpy.context.scene.collection.objects.link(o)
        o.location = self.at
        return o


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


# What makes up a region is drawn many times over, and once more for the shadows. So it loses what nobody can ever see, and is then
# simplified until this many triangles are left. A wall block is only 180 pixels wide, and what stands on the ground is far below.
# The first line that fits counts. The mountains need more, because half of their ground is a border between snow and rock.
SPARE = {"wall_": 6000, "gun_": 5000, "edge_": 2300, "bg_pines": 15500, "bg_palm": 15500, "bg_worms": 15500, "bg_graft": 9000, "bg_frill": 7500, "bg_pipes": 7500, "bg_": 5000, "bones_": 16000, "land_mountain": 42000, "land_": 26000}
# From where the camera and the sun look at all that: from above, up to 47 degrees to every side, because the game turns it about Z.
EYES = [Vector((0, 0, 1))] + [polar(math.sin(t), TAU * (i + t) / n, math.cos(t)) for t, n in ((0.28, 6), (0.55, 10), (0.82, 14)) for i in range(n)]


def unseen(o, tree):
    """Removes the faces of `o` that everything in `tree` hides from all `EYES`, such as undersides and what is stuck in a wall."""
    def hidden(q, eye):
        # The game draws no face from behind, so nothing hides behind one either.
        hit = tree.ray_cast(q, eye)
        while hit[0] and hit[1].dot(eye) <= 0:
            hit = tree.ray_cast(hit[0] + eye * 0.001, eye)
        return hit[0]
    me, seen = o.data, set()
    for tri in me.loop_triangles:
        a, b, c = (me.vertices[i].co + o.location for i in tri.vertices)
        n = (b - a).cross(c - a).normalized()
        eyes = [e for e in EYES if n.dot(e) > 0.02]
        if tri.polygon_index in seen or not eyes:
            continue
        # Each is looked at in several places, since only a corner of it may show.
        k = min(24, 1 + math.ceil(max((b - a).length, (c - a).length, (c - b).length) / 0.10))
        spots = (a + (b - a) * ((i + 1 / 3) / k) + (c - a) * ((j + 1 / 3) / k) + n * 0.003 for i in range(k) for j in range(k - i))
        if any(not hidden(q, e) for q in spots for e in eyes):
            seen.add(tri.polygon_index)
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.index not in seen], context="FACES")
    bm.to_mesh(me)
    bm.free()


def count(objs):
    return sum(len(p.vertices) - 2 for o in objs for p in o.data.polygons)


def thin(name, parts, objs):
    """Leaves of a model that belongs to a region only what the player can tell apart."""
    spare = next((n for start, n in SPARE.items() if name.startswith(start)), None)
    if not spare:
        return
    moving = [o.name.split("_")[0] in ("spin", "flap", "sway", "pulse") for o in objs]

    def tree(group):
        verts, faces = [], []
        for o in group:
            o.data.calc_loop_triangles()                            # the same ones as in `unseen`, or a bent face would hide itself
            faces += [[i + len(verts) for i in t.vertices] for t in o.data.loop_triangles]
            verts += [v.co + o.location for v in o.data.vertices]
        return BVHTree.FromPolygons(verts, faces)
    # What moves is only hidden by itself, all else also by its neighbours.
    still = tree([o for o, m in zip(objs, moving) if not m])
    fine = [o.copy() for o in objs]
    for o, f, m in zip(objs, fine, moving):
        f.data = o.data.copy()
        bpy.context.scene.collection.objects.link(f)
        unseen(o, tree([f]) if m else still)
    # In a land only the ground gives way: a plate that lies on it has no triangle to lose.
    ground = [o for p, o in zip(parts, objs) if isinstance(p, Sheet)]
    soft = ground if name.startswith("land_") else objs
    ratio = spare / count(soft) if soft else 1
    for o, f in zip(objs, fine):
        if ratio < 1 and o in soft:
            d = o.modifiers.new("thin", "DECIMATE")
            d.ratio, d.use_collapse_triangulate = ratio, True
            if o in ground:                                         # its strips have to join, and the line between two materials stays smooth
                touched = [set() for _ in o.data.vertices]
                for q in o.data.polygons:
                    for i in q.vertices:
                        touched[i].add(q.material_index)
                g = o.vertex_groups.new(name="inside")
                g.add([v.index for v in o.data.vertices if len(touched[v.index]) < 2 and abs(v.co.y) < Sheet.H / 2 - 0.01], 1.0, "REPLACE")
                d.vertex_group, d.vertex_group_factor = g.name, 1000
        # Light still falls on it as on the fine shape. That hides most of what is gone.
        n = o.modifiers.new("light", "DATA_TRANSFER")
        n.object, n.use_loop_data, n.data_types_loops, n.loop_mapping = f, True, {"CUSTOM_NORMAL"}, "NEAREST_POLYNOR"
        now = bpy.context.evaluated_depsgraph_get()
        me = bpy.data.meshes.new_from_object(o.evaluated_get(now), preserve_all_data_layers=True, depsgraph=now)
        o.modifiers.clear()
        o.data = me
        me.color_attributes.active_color_index = me.color_attributes.render_color_index = 0
        bpy.data.objects.remove(f)
    # Small pieces cannot shrink any further, and then everything large would have to pay for them.
    if count(soft) > spare * 1.05:
        sys.exit(f"{name} has {count(soft)} triangles instead of {spare}: make its small pieces simpler, or spare more")


SHEET = []


def export(name, *parts):
    objs = [p.build() for p in parts]
    thin(name, parts, objs)
    for p, o in zip(parts, objs):
        if isinstance(p, Sheet):
            p.shade(o)
    bpy.context.view_layer.update()
    bpy.ops.object.select_all(action="DESELECT")
    for o in objs:
        o.select_set(True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(OUT, name + ".glb"), export_format="GLB", use_selection=True,
                              export_yup=False, export_tangents=True, export_apply=True, export_animations=False,
                              export_vertex_color="ACTIVE", export_all_vertex_colors=False)  # else COLOR_0 is a white dummy
    print(f"model {name:12} {count(objs):6} tris")
    for o in objs:              # node names must stay free for the next export
        o.name = o.data.name = "done_" + name
    SHEET.append((name, objs))


# Tints, multiplied into the pale petal and pith textures.
ROSE, MAGENTA, CREAM = (0.95, 0.42, 0.50), (0.62, 0.07, 0.30), (1.0, 0.93, 0.78)
LEAF, LIME, PLUM = (0.16, 0.40, 0.14), (0.62, 0.85, 0.28), (0.30, 0.10, 0.36)
GOLD, RUST, ICE = (1.0, 0.70, 0.22), (0.72, 0.24, 0.10), (0.62, 0.84, 1.0)
DUSK, BONE = (0.26, 0.34, 0.62), (0.95, 0.90, 0.80)


def nectary(p, r, at, glow="glow_ruby", lip="flesh", tint=None):
    """A glowing gland in a fleshy collar: the game's 'shoot here' sign. Bosses do not wear it. They have a `seam`."""
    x, y, z = at
    p.dish(lip, [(r * 1.75, -r * 0.7), (r * 1.68, -r * 0.1), (r * 1.42, r * 0.34), (r * 1.12, r * 0.40), (r * 0.90, r * 0.12), (r * 0.7, -r * 0.2)],
           at, n=36, amp=0.09, freq=2.0 / r, seed=x + y, tint=tint)
    p.blob(glow, r, (x, y, z + r * 0.05), (1, 1, 0.72), amp=0.05, sub=3)


def seam(p, pts, glow="glow_ruby", r=0.040):
    """A crack with light behind it. It is all that shows of the weak point of a boss, which otherwise looks like the rest of it."""
    p.tube(glow, pts, [0.006, r, r * 0.55, r * 0.9, 0.006], n=5, steps=16, amp=0.35, freq=3.0)


def whorl(p, mat, count, r, length, width, z=0.0, tilt=0.35, phase=0.0, **kw):
    """Petals arranged round a centre, bases at radius r."""
    for i in range(count):
        a = TAU * (i + phase) / count
        p.petal(mat, length, width, polar(r, a, z), (tilt, 0, a - PI / 2), seed=i * 1.7, **kw)
    return p


def spines(p, mat, count, r, length, base, at=(0, 0, 0), front=False, **kw):
    """Thorns spread evenly over a ball (Fibonacci sphere)."""
    for i in range(count):
        z = 1 - 2 * (i + 0.5) / count
        if front and z < -0.35:
            continue
        s, a = math.sqrt(1 - z * z), i * 2.399963
        d = Vector((s * math.cos(a), s * math.sin(a), z))
        o = Vector(at)
        p.tube(mat, [o + d * r * 0.9, o + d * (r + length * 0.5), o + d * (r + length)], [base, base * 0.55, base * 0.08], n=7, steps=5, **kw)


# --- player -----------------------------------------------------------------

def samara():
    """The player's ship: a winged seed that has learnt to steer."""
    b = Part()
    b.blob("petal", 0.46, (0, 0.02, 0.05), (0.86, 2.35, 0.78), amp=0.06, freq=1.4, ribs=7, rib=0.07, tint=LIME, tip=CREAM)
    b.blob("chitin", 0.34, (0, -0.52, 0.10), (1.15, 1.5, 0.9), amp=0.08, seed=2, tint=(1.0, 1.0, 1.0))
    b.blob("glow_teal", 0.17, (0, 0.40, 0.34), (0.85, 1.9, 0.5), amp=0.04, sub=3)
    b.dish("pith", [(0.24, -0.02), (0.22, 0.05), (0.155, 0.05)], (0, 0.40, 0.30), n=28, tint=BONE)
    for s in (-1, 1):
        b.tube("bark", [(s * 0.10, 0.80, 0.04), (s * 0.24, 1.15, 0.05), (s * 0.17, 1.52, 0.06)], [0.085, 0.055, 0.035], tint=(1.5, 1.3, 1.0))
        b.blob("glow_amber", 0.075, (s * 0.17, 1.56, 0.06), amp=0.0, sub=2)
        b.tube("flesh", [(s * 0.32, -0.45, 0.0), (s * 0.42, -0.80, -0.02), (s * 0.41, -1.06, -0.02)], [0.17, 0.20, 0.17], tint=(1.0, 0.8, 0.7))
        b.blob("glow_amber", 0.135, (s * 0.41, -1.08, -0.02), (1, 0.6, 1), amp=0.05, sub=2)
        b.tube("petal", [(s * 0.2, -0.75, 0.02), (s * 0.55, -1.15, 0.0), (s * 0.62, -1.55, 0.04)], [0.05, 0.035, 0.01], tint=LEAF, tip=LIME, n=8)
    wings = []
    for s in (-1, 1):
        w = Part(f"flap_{'-' if s < 0 else ''}0.55_wing", (s * 0.26, -0.02, 0.03))
        w.petal("petal", 1.45, 0.46, (0, 0, 0), (0.0, 0, -s * 1.95), curl=0.04, cup=0.10, ruffle=0.03, belly=0.66, tint=GOLD, tip=(0.95, 0.96, 0.62), vein=0.05)
        w.petal("petal", 0.95, 0.26, (0, 0.12, 0.05), (0.0, 0, -s * 1.45), curl=0.10, cup=0.12, ruffle=0.03, tint=LEAF, tip=LIME, vein=0.04)
        w.tube("bark", [(0, 0, 0.04), (s * 0.55, -0.10, 0.09), (s * 1.12, -0.38, 0.07)], [0.085, 0.055, 0.02], n=9, tint=(1.6, 1.3, 0.9))
        wings.append(w)
    export("samara", b, *wings)


def mounts():
    """Grafts. Each one grows on the ship once bought."""
    p = Part()                                                      # fan spines
    for s in (-1, 1):
        for i, l in enumerate((0.62, 0.50, 0.38)):
            x, y = s * (0.58 + i * 0.15), -0.22 - i * 0.12
            p.tube("chitin", [(x, y, 0.13), (x + s * 0.05, y + l * 0.6, 0.20), (x + s * 0.13, y + l, 0.18)], [0.075, 0.05, 0.02], n=9)
            p.blob("glow_teal", 0.05, (x + s * 0.13, y + l, 0.18), amp=0, sub=2)
        p.blob("moss", 0.20, (s * 0.72, -0.34, 0.10), (1.4, 0.8, 0.6), amp=0.3, sub=3)
    export("mount_spines", p)
    p = Part()                                                      # back thorn
    p.tube("chitin", [(0, -0.85, 0.12), (0, -1.15, 0.16), (0, -1.50, 0.10)], [0.15, 0.13, 0.05])
    p.blob("glow_amber", 0.075, (0, -1.50, 0.10), amp=0, sub=2)
    for k in range(5):
        p.petal("petal", 0.34, 0.10, (0, -0.92, 0.2), (0.35, 0, PI + (k - 2) * 0.5), curl=0.2, tint=RUST, tip=GOLD, nu=10, nv=6)
    export("mount_tail", p)
    p = Part()                                                      # hornet nests
    for s in (-1, 1):
        p.blob("pith", 0.21, (s * 1.02, -0.46, 0.16), (0.9, 1.35, 0.8), amp=0.16, freq=2.2, tint=(0.85, 0.66, 0.42), ribs=5, sub=3)
        for k in range(3):
            q = (s * 1.02 + (k - 1) * 0.10, -0.24 - 0.05 * abs(k - 1), 0.26)
            p.blob("glow_ruby", 0.045, q, amp=0, sub=2)
    export("mount_hornets", p)
    p = Part()                                                      # sunlance blossom
    whorl(p, "petal", 6, 0.06, 0.36, 0.13, 0.05, 0.9, curl=0.1, ruffle=0.01, vein=0.015, tint=DUSK, tip=ICE, nu=10, nv=6)
    for v in p.bm.verts:                                            # face the bloom up-screen
        v.co = Vector((v.co.x, 1.20 + v.co.z, 0.16 - v.co.y))
    p.blob("glow_moon", 0.105, (0, 1.36, 0.16), amp=0, sub=3)
    export("mount_lance", p)
    p = Part("spin_0.45_burr")                                      # orbiting burr
    p.blob("chitin", 0.28, amp=0.10, freq=2.5, sub=3)
    spines(p, "bark", 30, 0.26, 0.20, 0.05, tint=(1.6, 1.2, 0.7), tip=(2.2, 1.9, 1.2))
    for i in range(3):
        p.blob("glow_teal", 0.085, polar(0.17, TAU * i / 3, 0.22), amp=0, sub=2)
    export("burr", p)


# --- the other ships ------------------------------------------------------------
# What a graft is fixed to is the same on all of them: the window at (0, 0.40), the two lights that shots leave from at
# (0.17, 1.56), and something to sit on at (0.72, -0.34) and (1.02, -0.46). `Seed::joint` in src/seed.rs moves the rest.

def bridge(b, z=0.34, y=0.40):
    """The window that every ship looks out of."""
    b.blob("glow_teal", 0.17, (0, y, z), (0.85, 1.9, 0.5), amp=0.04, sub=3)
    b.dish("pith", [(0.24, -0.02), (0.22, 0.05), (0.155, 0.05)], (0, y, z - 0.04), n=28, tint=BONE)


def feelers(b, sides=(-1, 1), root=0.80, tint=(1.5, 1.3, 1.0)):
    for s in sides:
        b.tube("bark", [(s * 0.10, root, 0.04), (s * 0.24, root * 0.45 + 0.79, 0.05), (s * 0.17, 1.52, 0.06)], [0.085, 0.055, 0.035], tint=tint)


def lamps(b, at=(0.41, -1.08, -0.02), r=0.135):
    for s in (-1, 1):
        b.blob("glow_amber", 0.075, (s * 0.17, 1.56, 0.06), amp=0.0, sub=2)
        b.blob("glow_amber", r, (s * at[0], at[1], at[2]), (1, 0.6, 1), amp=0.05, sub=2)


STRAW = (0.80, 0.52, 0.24)


def achene(b, sides=(-1, 1)):
    """The seed of a dandelion: slim, ribbed, with teeth towards the front."""
    b.blob("petal", 0.44, (0, 0.18, 0.04), (0.66, 2.55, 0.66), amp=0.05, freq=1.6, ribs=9, rib=0.12, tint=STRAW, tip=CREAM)
    for s in sides:
        for i in range(5):
            y = 0.98 - i * 0.17
            x = 0.15 + 0.035 * i
            b.tube("petal", [(s * x, y, 0.10), (s * (x + 0.10), y + 0.09, 0.13), (s * (x + 0.13), y + 0.22, 0.12)], [0.035, 0.022, 0.006], n=6, steps=5, tint=STRAW, tip=CREAM)
        b.tube("bark", [(s * 0.14, -0.30, 0.02), (s * 0.55, -0.30, 0.07), (s * 1.04, -0.47, 0.06)], [0.075, 0.05, 0.03], n=9, tint=(0.9, 1.25, 0.6))
        b.petal("petal", 0.82, 0.15, (s * 0.10, -0.52, 0.03), (0.0, 0, PI - s * 0.42), curl=0.16, cup=0.2, tint=LEAF, tip=LIME, vein=0.03, nu=12, nv=6)
        b.petal("petal", 0.62, 0.13, (s * 0.12, -0.36, 0.05), (0.0, 0, PI - s * 1.02), curl=0.20, cup=0.2, tint=LEAF, tip=LIME, vein=0.03, nu=12, nv=6)


def pappus(s, rate=0.8):
    """One half of the parachute: fine hairs that fan out behind the neck, each with a star of finer ones at its end."""
    w = Part(f"flap_{'-' if s < 0 else ''}{rate}_wing", (s * 0.07, -0.34, 0.0))
    n = 19
    for i in range(n):
        u = i / (n - 1)
        a = -PI / 2 + s * (0.10 + 1.92 * u)                         # from straight back to a little forward
        l = 1.42 - 0.20 * abs(u - 0.45) + 0.09 * math.sin(i * 2.4)
        lift = 0.10 + 0.10 * math.sin(i * 1.7)
        end = polar(l, a, lift)
        w.tube("petal", [(0, 0, 0), polar(l * 0.5, a + s * 0.05, lift * 0.75), end], [0.024, 0.018, 0.012], n=5, steps=7, amp=0, tint=(0.86, 0.80, 0.66), tip=(1.0, 0.99, 0.94))
        for k in range(5):
            q = a + (k - 2) * 0.42
            w.tube("petal", [end, end + polar(0.11, q, 0.03), end + polar(0.24, q + 0.10 * math.sin(i + k), 0.05 + 0.03 * math.sin(k * 2.0))], [0.013, 0.010, 0.004], n=4, steps=3, amp=0, tint=(1.0, 0.98, 0.92))
        for k in range(3):                                          # and on the way there
            at = polar(l * (0.52 + 0.14 * k), a + s * 0.02, lift * (0.7 + 0.1 * k))
            for t in (-1, 1):
                w.tube("petal", [at, at + polar(0.10, a + t * 0.75, 0.03)], [0.010, 0.004], n=4, steps=2, amp=0, tint=(1.0, 0.98, 0.92))
        if i % 3 == 1:
            w.blob("glow_amber", 0.032, end, amp=0, sub=1)
    return w


def hooked(p, mat, root, a, length, r, turn=0.9, rise=0.0, tint=LEAF, tip=RUST, n=7):
    """A spine of the burr: straight out, and at the end a hook."""
    d, side = polar(1, a), polar(1, a + PI / 2)
    root = Vector(root)
    q = root + d * length + Vector((0, 0, rise))
    pts = [root, root + d * length * 0.55 + Vector((0, 0, rise * 0.7)), q, q + d * 0.07 * turn + side * 0.09 * turn, q - d * 0.02 + side * 0.17 * turn]
    p.tube(mat, pts, [r, r * 0.72, r * 0.52, r * 0.42, r * 0.10], n=n, steps=11, amp=0.02, tint=tint, tip=tip)


def bur(b):
    """The body of the burr: a round fruit of overlapping scales, with a purple tuft where it came off its stalk."""
    b.blob("pith", 0.62, (0, 0.0, 0.0), (1.0, 1.22, 0.66), amp=0.05, freq=2.2, tint=(0.20, 0.34, 0.10), tip=(0.36, 0.50, 0.16))
    for ring, (r, n) in enumerate(((0.44, 15), (0.29, 12), (0.14, 8))):
        for i in range(n):
            a = TAU * (i + 0.5 * ring) / n
            z = 0.42 * math.sqrt(1 - (r / 0.64) ** 2) + 0.02
            b.petal("petal", 0.30, 0.115, (r * math.cos(a), r * 1.2 * math.sin(a), z), (-0.55 * r / 0.44, 0, a - PI / 2), curl=0.05, cup=-0.18, tint=(0.24, 0.42, 0.14), tip=(0.74, 0.76, 0.34), vein=0.03, nu=8, nv=4)
    b.tube("bark", [(0, 0.45, 0.10), (0, 0.75, 0.10), (0, 1.05, 0.05)], [0.26, 0.20, 0.10], n=12, tint=(0.9, 1.1, 0.55))
    for i in range(17):
        a = -PI / 2 + (i - 8) * 0.105
        b.tube("petal", [(0.10 * math.cos(a), -0.55, 0.06), polar(0.42, a, 0.10) + Vector((0, -0.50, 0)), polar(0.68 + 0.08 * math.sin(i * 2.1), a, 0.05) + Vector((0, -0.55, 0))], [0.040, 0.030, 0.008], n=6, steps=6, tint=MAGENTA, tip=(0.95, 0.50, 0.90))


def coir(b, sides=(-1, 1)):
    """The husk of the coconut, open at the top, with its fibres combed back."""
    b.blob("bark", 0.92, (0, -0.02, 0.0), (0.98, 1.30, 0.62), amp=0.05, freq=1.8, ribs=3, rib=0.08, tint=(1.35, 0.98, 0.55), tip=(1.75, 1.45, 0.85))
    for i in range(23):
        u = (i + 0.5) / 23 * 2 - 1
        if u > 0.12 and 1 not in sides:
            continue
        top = 0.02 if abs(u) < 0.42 else 1.0                         # below the opening they begin further down
        x, z = 0.86 * u, 0.57 * math.sqrt(1 - (0.92 * u) ** 2)
        k = math.sqrt(1 - u * u * 0.80)
        wob = 0.05 * math.sin(i * 3.1)
        b.tube("bark", [(x * 0.55, 0.98 * k, z * 0.62) if top == 1.0 else (x * 0.9, top, z), (x + wob, 0.35 * k if top == 1.0 else top - 0.12, z + 0.035), (x * 1.02 - wob, -0.45 * k, z + 0.03), (x * 0.72, -1.16 * k - 0.18, z * 0.40)], [0.018, 0.040, 0.034, 0.008], n=6, steps=12,
               tint=(1.9, 1.5, 0.85), tip=(1.2, 0.8, 0.4))
    b.dish("pith", [(0.50, -0.10), (0.47, 0.03), (0.40, 0.08), (0.33, 0.04)], (0, 0.42, 0.50), n=40, amp=0.05, tint=(1.0, 0.98, 0.92))  # the meat
    b.blob("chitin", 0.38, (0, 0.42, 0.44), (1, 1, 0.45), amp=0.04, tint=(0.55, 0.36, 0.22))
    for s in (-1, 1):                                               # its other two eyes
        b.blob("glow_amber", 0.055, (s * 0.20, 0.22, 0.60), (1, 1, 0.5), amp=0, sub=2)


def frond(s, rate=0.4):
    """A young leaf for a wing."""
    w = Part(f"flap_{'-' if s < 0 else ''}{rate}_wing", (s * 0.62, 0.05, -0.04))
    stem = lambda u: Vector((s * 1.16 * u, 0.16 * math.sin(u * 2.2) - 0.42 * u * u, 0.16 * math.sin(u * PI)))
    w.tube("petal", [stem(0), stem(0.33), stem(0.66), stem(1)], [0.075, 0.06, 0.04, 0.015], n=8, tint=(0.55, 0.62, 0.20), tip=LIME)
    for i in range(10):
        u = 0.10 + 0.88 * i / 9
        l = 0.66 * math.sin(PI * (0.22 + 0.68 * u)) + 0.08
        for t, lean in ((1, 0.62), (-1, 2.30)):
            w.petal("petal", l * (1.0 if t < 0 else 0.72), 0.062, stem(u), (0.10, 0, -s * lean), curl=-0.14, cup=0.35, ruffle=0.01, tint=LEAF, tip=LIME, vein=0.012, nu=10, nv=4, seed=i)
    return w


def beard(b, sides=(-1, 1)):
    """Roots, which push."""
    for s in sides:
        b.tube("flesh", [(s * 0.30, -0.95, 0.0), (s * 0.42, -1.20, -0.02), (s * 0.41, -1.40, -0.02)], [0.20, 0.22, 0.17], tint=(1.0, 0.85, 0.7))
        for i in range(4):
            x = s * (0.10 + 0.17 * i)
            b.tube("petal", [(x, -1.0, 0.03), (x * 1.25, -1.40, 0.0), (x * 1.35 + 0.05 * math.sin(i * 2), -1.80, 0.05)], [0.05, 0.03, 0.008], n=6, tint=CREAM, tip=(0.80, 0.62, 0.38))


def seeds():
    b = Part()                                                      # Dandelion
    achene(b)
    feelers(b, root=0.95)
    bridge(b, 0.29)
    lamps(b, (0.15, -1.02, 0.0), 0.105)
    export("seed_dandelion", b, pappus(-1), pappus(1))

    b = Part()                                                      # Burr
    bur(b)
    feelers(b)
    bridge(b, 0.42)
    lamps(b, (0.46, -0.74, 0.02), 0.12)
    h = Part("spin_0.14_hooks", (0, 0.0, -0.02))
    for ring, (n, r, l, z, rise) in enumerate(((22, 0.42, 0.74, -0.10, -0.02), (17, 0.40, 0.60, 0.06, 0.10))):
        for i in range(n):
            a = TAU * (i + 0.5 * ring) / n
            hooked(h, "petal", polar(r, a, z), a, l * (1 + 0.09 * math.sin(i * 2.7)), 0.062, rise=rise, tint=(0.42, 0.56, 0.20), tip=(0.95, 0.42, 0.40))
    export("seed_burr", b, h)

    b = Part()                                                      # Coconut
    coir(b)
    beard(b)
    feelers(b, root=1.02, tint=(0.8, 1.4, 0.5))
    bridge(b, 0.60)
    lamps(b, (0.41, -1.42, -0.02), 0.15)
    export("seed_coconut", b, frond(-1), frond(1))

    p = Part()                                                      # what the burr throws out, one unit long
    p.tube("petal", [(0, 0, 0), (0.05, 0.35, 0.03), (-0.04, 0.70, 0.02), (0, 0.98, 0)], [0.075, 0.055, 0.045, 0.035], n=8, steps=16, tint=(0.42, 0.56, 0.20), tip=(0.95, 0.42, 0.40))
    for s in (-1, 1):
        p.tube("petal", [(0, 0.93, 0), (s * 0.09, 1.02, 0.03), (s * 0.20, 0.97, 0.05), (s * 0.23, 0.86, 0.04)], [0.036, 0.032, 0.022, 0.005], n=7, steps=9, tint=(0.95, 0.42, 0.40), tip=GOLD)
    export("seed_hook", p)


def nursery():
    """The pod that all of them grow in. It has split along one side, and there is a bed for each."""
    p = Part()
    nu, nv, long = 90, 18, 5.3
    wide = lambda u: 1.12 * max(0.0, 1 - abs(u) ** 3.2) ** 0.62 * (1 + 0.075 * math.cos(u * long / 2.45 * TAU + PI))
    for mat, sink, grow, tint, tip in (("petal", 0.0, 1.0, (0.86, 0.80, 0.52), (0.62, 0.72, 0.30)), ("chitin", -0.10, 1.06, (0.36, 0.52, 0.20), (0.52, 0.62, 0.22))):
        verts, cols, uvs, faces = [], [], [], []
        for i in range(nu + 1):
            u = i / nu * 2 - 1
            w = wide(u) * grow + 0.02
            for j in range(nv + 1):
                v = j / nv * 2 - 1
                z = -0.62 * w * (1 - v * v) + sink + 0.03 * fbm((u * 5, v, sink), 2.0, 3)
                bend = 0.34 * (u * u - 0.4)
                verts.append(Vector((u * long, w * v + bend, z)))
                k = 0.45 + 0.55 * abs(v)
                cols.append(tuple(c * k for c in lerp(tint, tip, abs(v))))
                uvs.append((u * long / 3, v * w / 3))
        for i in range(nu):
            for j in range(nv):
                a = i * (nv + 1) + j
                faces.append((a, a + 1, a + nv + 2, a + nv + 1))
        p.add(mat, verts, faces, cols, uvs)
    for s in (-1, 1):                                               # its two lips
        p.tube("petal", [(u * long, s * (wide(u) + 0.02) + 0.34 * (u * u - 0.4), 0.03) for u in [i / 24 * 2 - 1 for i in range(25)]], [0.05, 0.12, 0.13, 0.12, 0.05], n=9, steps=96, tint=(0.46, 0.60, 0.20), tip=(0.62, 0.74, 0.28))
        p.tube("bark", [(s * long * 0.985, 0.20, -0.02), (s * (long + 0.55), 0.34, 0.02), (s * (long + 0.85), 0.80, 0.05), (s * (long + 0.62), 1.10, 0.05)], [0.11, 0.07, 0.045, 0.012], n=8, tint=(0.8, 1.2, 0.5))
    for i in range(4):
        x = (i - 1.5) * 2.45
        y = 0.34 * ((x / long) ** 2 - 0.4)
        p.dish("flesh", [(0.98, -0.34), (0.96, -0.20), (0.84, -0.14), (0.70, -0.24), (0.40, -0.36), (0.02, -0.40)], (x, y, 0), n=44, amp=0.06, freq=1.6, seed=i, tint=(0.95, 0.80, 0.62), tip=(1.0, 0.72, 0.62))
        for k in range(26):                                         # silk to lie on
            a = TAU * k / 26 + 0.2 * math.sin(k * 3.3)
            p.tube("petal", [(x + 0.55 * math.cos(a), y + 0.55 * math.sin(a), -0.30), (x + 0.80 * math.cos(a + 0.1), y + 0.80 * math.sin(a + 0.1), -0.08), (x + 0.98 * math.cos(a + 0.2), y + 0.92 * math.sin(a + 0.2), -0.05)], [0.016, 0.013, 0.004], n=4, steps=4, amp=0, tint=(1.0, 0.98, 0.92))
    export("nursery", p)


# --- enemies ----------------------------------------------------------------

def enemies():
    p = Part("spin_0.35_spore")                                     # Spore: spiked pollen
    p.blob("resin", 0.52, amp=0.10, freq=2.4, tint=(1.0, 0.92, 0.7))
    spines(p, "petal", 46, 0.50, 0.30, 0.075, tint=RUST, tip=CREAM)
    c = Part()
    nectary(c, 0.17, (0, 0, 0.50), tint=(1.0, 0.7, 0.5))
    export("spore", p, c)

    b = Part()                                                      # Moth: petal-winged
    b.blob("pith", 0.21, (0, 0.22, 0), (0.95, 2.4, 0.95), amp=0.10, freq=3, tint=PLUM, tip=(0.55, 0.32, 0.55), ribs=0)
    for i in range(5):
        b.dish("pith", [(0.20 - i * 0.018, -0.05), (0.235 - i * 0.02, 0), (0.20 - i * 0.018, 0.05)], (0, 0.16 + i * 0.13, 0), (PI / 2, 0, 0), n=24, tint=(0.9, 0.72, 0.62))
    b.blob("pith", 0.25, (0, -0.24, 0.03), (1.1, 1.0, 1.0), amp=0.30, freq=5, tint=(0.95, 0.80, 0.62), sub=4)
    b.blob("pith", 0.16, (0, -0.52, 0.04), amp=0.12, tint=PLUM, sub=3)
    for s in (-1, 1):
        b.blob("glow_ruby", 0.065, (s * 0.105, -0.60, 0.09), amp=0, sub=2)
        b.tube("petal", [(s * 0.05, -0.62, 0.08), (s * 0.18, -0.88, 0.16), (s * 0.40, -1.02, 0.10)], [0.025, 0.03, 0.012], n=7, tint=GOLD)
    wings = []
    for s in (-1, 1):
        w = Part(f"flap_{'-' if s < 0 else ''}2.6_wing", (s * 0.14, -0.10, 0.07))
        w.petal("petal", 1.28, 0.46, (0, 0, 0.02), (0, 0, -s * 1.95), cup=0.05, ruffle=0.03, belly=0.70, tint=PLUM, tip=ROSE, vein=0.04)
        w.petal("petal", 1.02, 0.42, (0, 0.10, -0.02), (0, 0, -s * 0.98), cup=0.05, ruffle=0.05, belly=0.64, tint=MAGENTA, tip=GOLD, vein=0.03)
        w.blob("glow_amber", 0.09, (s * 0.80, -0.30, 0.05), (1, 1, 0.4), amp=0.05, sub=2)
        w.dish("petal", [(0.17, 0.0), (0.145, 0.045), (0.09, 0.03)], (s * 0.80, -0.30, 0.03), n=24, tint=(0.12, 0.05, 0.14))
        wings.append(w)
    export("moth", b, *wings)

    p = Part()                                                      # Dangler: bulb on a vine
    p.tube("bark", [(0, 2.3, 0), (0.10, 1.75, 0.05), (-0.08, 1.2, 0), (0, 0.6, 0)], [0.07, 0.055, 0.06, 0.10], tint=(0.7, 1.1, 0.5))
    p.blob("flesh", 0.72, (0, 0, 0), (0.95, 1.12, 0.85), amp=0.07, ribs=8, rib=0.07, tint=(1.0, 0.55, 0.65), tip=(0.6, 0.85, 0.45))
    for i in range(6):
        a = TAU * i / 6
        p.petal("petal", 0.75, 0.17, (0.12 * math.cos(a), 0.70, 0.12 * math.sin(a)), (0.2, 0, PI + 0.85 * math.cos(a)), curl=0.25, tint=LEAF, tip=LIME)
    for i in range(5):
        x = (i - 2) * 0.17
        p.tube("petal", [(x, -0.62, 0.1), (x * 1.3, -0.95, 0.15), (x * 1.9, -1.18, 0.1)], [0.05, 0.03, 0.01], n=7, tint=ROSE, tip=GOLD)
    nectary(p, 0.23, (0, 0.02, 0.58), "glow_amber")
    export("dangler", p)

    p = Part()                                                      # Dart: lunging thorn seed
    p.tube("chitin", [(0, 0.45, 0), (0, 0.0, 0), (0, -0.55, 0), (0, -1.08, 0)], [0.10, 0.27, 0.20, 0.02], n=16)
    p.blob("glow_ruby", 0.11, (0, -0.22, 0.22), (0.8, 1.7, 0.6), amp=0, sub=2)
    for i in range(3):
        a = TAU * i / 3
        p.petal("petal", 0.55, 0.13, (0.18 * math.cos(a), -0.18, 0.18 * math.sin(a)), (0, a, 0.0), curl=0.1, tint=RUST, tip=GOLD)
    for i in range(13):                                             # feathery parachute
        a = i * 2.4
        d = Vector((math.cos(a), 0, math.sin(a))) * (0.18 + 0.36 * (i % 3) / 2)
        p.tube("petal", [(0, 0.38, 0), d * 0.55 + Vector((0, 0.75, 0)), d + Vector((0, 1.12, 0))], [0.03, 0.02, 0.008], n=6, steps=7, tint=CREAM)
        p.blob("petal", 0.045, d + Vector((0, 1.12, 0)), amp=0.2, sub=1, tint=BONE)
    export("dart", p)

    p = Part()                                                      # Puffball: hopping mushroom
    p.tube("pith", [(0, 0, -0.55), (0.02, 0, -0.2), (0, 0, 0.12)], [0.38, 0.26, 0.32], n=18, tint=BONE)
    p.dish("petal", [(0.30, 0.05), (0.72, 0.02), (0.90, 0.08)], n=60, amp=0.03, lobes=30, lobe=0.05, tint=(0.8, 0.5, 0.4), tip=ROSE)
    p.dish("flesh", [(0.90, 0.07), (0.93, 0.15), (0.80, 0.36), (0.52, 0.54), (0.25, 0.60), (0.02, 0.61)], n=60, amp=0.07, freq=1.8, tint=(1.0, 0.72, 0.62))
    rnd = random.Random(4)
    for i in range(13):
        a, r = i * 2.4, 0.34 + 0.45 * ((i * 0.618) % 1)
        z = 0.64 - 0.42 * r * r
        p.blob("pith", rnd.uniform(0.045, 0.10), polar(r, a, z), (1, 1, 0.5), amp=0.2, sub=2, tint=CREAM)
    nectary(p, 0.18, (0, 0, 0.60))
    export("puffball", p)

    p = Part()                                                      # Gourd: armoured pod
    p.blob("chitin", 0.92, (0, -0.05, 0), (0.92, 1.18, 0.88), amp=0.05, ribs=9, rib=0.10, tint=(1, 1, 1))
    p.tube("bark", [(0, 0.95, 0.05), (0.10, 1.25, 0.12), (-0.05, 1.45, 0.05)], [0.18, 0.11, 0.06], tint=(1.2, 1.1, 0.8))
    whorl(p, "petal", 6, 0.10, 0.62, 0.17, 0.35, 0.1, tint=LEAF, tip=LIME, curl=-0.2)
    for i in range(3):
        y = -0.52 + i * 0.36
        for s in (-1, 1):
            p.blob("glow_amber", 0.10, (s * 0.21, y, 0.76 - 0.18 * abs(i - 1)), (0.7, 1.4, 0.45), amp=0.05, sub=2)
    spines(p, "bark", 34, 0.86, 0.24, 0.07, front=True, tint=(1.3, 1.0, 0.7), tip=(2.0, 1.7, 1.2))
    export("gourd", p)

    p = Part("pulse_0.8_bloom")                                     # Bloom: flower turret
    whorl(p, "petal", 9, 0.22, 0.86, 0.26, 0.02, 0.30, curl=0.12, tint=MAGENTA, tip=ROSE)
    whorl(p, "petal", 7, 0.16, 0.58, 0.20, 0.12, 0.62, phase=0.5, curl=0.10, tint=ROSE, tip=CREAM)
    for i in range(12):
        a = TAU * i / 12
        p.tube("petal", [polar(0.18, a, 0.12), polar(0.30, a, 0.42), polar(0.40, a, 0.58)], [0.03, 0.02, 0.02], n=6, steps=6, tint=GOLD)
        p.blob("resin", 0.05, polar(0.40, a, 0.59), amp=0.1, sub=1)
    nectary(p, 0.17, (0, 0, 0.36), "glow_teal", tint=(0.8, 0.9, 0.5))
    export("bloom", p)


# --- guardians and bosses ---------------------------------------------------

def bosses():
    p = Part("spin_0.2_bud")                                        # its orbiting buds
    p.blob("flesh", 0.55, amp=0.10, freq=2, tint=(0.75, 0.9, 0.45))
    whorl(p, "petal", 6, 0.20, 0.72, 0.24, -0.05, 0.55, tint=LEAF, tip=LIME)
    spines(p, "petal", 20, 0.5, 0.22, 0.05, front=True, tint=RUST, tip=CREAM)
    nectary(p, 0.20, (0, 0, 0.48), "glow_amber")
    export("bud", p)

    # Boss 1: the Sunmaw, a carnivorous bloom.
    disc = Part()
    disc.dish("moss", [(3.35, -0.45), (3.45, -0.1), (3.1, 0.12), (2.5, 0.10), (1.6, 0.02), (0.6, -0.1), (0.05, -0.1)], n=110, amp=0.06, freq=1.0)
    for i in range(150):                                            # seed spiral
        r, a = 1.30 + 1.75 * math.sqrt(i / 150), i * 2.399963
        disc.tube("chitin", [polar(r, a, 0.0), polar(r + 0.06, a, 0.26)], [0.10, 0.03], n=6, steps=3)
    for i in range(6):
        disc.tube("bark", [polar(1.1, TAU * i / 6 + 0.5, 0.05), polar(2.0, TAU * i / 6 + 0.62, 0.22), polar(3.2, TAU * i / 6 + 0.5, 0.05)], [0.16, 0.13, 0.08], tint=(0.9, 1.1, 0.6))
    petals = []
    for i in range(22):
        a = TAU * i / 22
        w = Part(f"sway_{0.25 + 0.05 * (i % 4):.2f}_ray", polar(3.1, a, -0.20 - 0.10 * (i % 2)))
        w.petal("petal", 1.9 if i % 2 else 1.6, 0.52, (0, 0, 0), (0.16 + 0.18 * (i % 2), 0, a - PI / 2), curl=0.10, ruffle=0.07, tint=RUST, tip=GOLD, vein=0.05, seed=i)
        petals.append(w)
    export("sunmaw", disc, *petals)
    p = Part("pulse_1.1_core")                                      # its throat is shut, and overgrown like the disc around it
    high = lambda r: 0.52 * math.sqrt(max(0.0, 1 - (r / 1.62) ** 2)) - 0.10
    p.blob("moss", 1.62, (0, 0, -0.10), (1, 1, 0.33), amp=0.06, freq=1.0, sub=5)
    for i in range(44):                                             # the seed spiral goes on, bent inwards
        r, a = 1.48 * math.sqrt((i + 1) / 44), i * 2.399963
        p.tube("chitin", [polar(r, a, high(r) - 0.05), polar(r * 0.90, a + 0.05, high(r) + 0.25)], [0.10, 0.03], n=6, steps=3)
    for i in range(6):
        p.tube("bark", [polar(1.60, TAU * i / 6 + 0.47, -0.02), polar(0.95, TAU * i / 6 + 0.30, high(0.95) + 0.06), polar(0.22, TAU * i / 6, high(0.2) + 0.03)], [0.15, 0.11, 0.05], tint=(0.9, 1.1, 0.6))
    for i in range(3):
        seam(p, [polar(q, TAU * i / 3 + 0.85 - 0.35 * q, high(q) + 0.04) for q in (0.25, 0.55, 0.85, 1.15)])
    export("mawcore", p)
    p = Part("pulse_1.4_sac")                                       # nectar sacs, which guard it: buds folded shut, of the same petals as its rim
    p.blob("moss", 0.62, (0, 0, -0.05), (1, 1, 0.55), amp=0.10, freq=2)
    whorl(p, "petal", 7, 0.62, 0.80, 0.26, 0.00, 2.45, curl=-0.25, cup=0.4, tint=RUST, tip=GOLD, vein=0.05)
    whorl(p, "petal", 6, 0.40, 0.42, 0.15, -0.05, 0.25, phase=0.5, tint=LEAF, tip=LIME)
    seam(p, [(-0.20, -0.06, 0.50), (-0.05, 0.03, 0.54), (0.08, -0.03, 0.54), (0.22, 0.06, 0.50)])
    export("sac", p)
    p = Part()                                                      # arching tendril with two stingers
    x, y = 5.0 * math.sin(0.95), -5.0 + 5.0 * math.cos(0.95)
    arc = [(5.0 * math.sin(t), -5.0 + 5.0 * math.cos(t) + 0.1 * math.sin(t * 9), 0.15 * math.cos(t * 7)) for t in [-0.95 + 1.9 * i / 8 for i in range(9)]]
    p.tube("bark", arc, [0.16, 0.30, 0.42, 0.30, 0.16], n=16, tint=(0.8, 1.05, 0.6))
    p.tube("moss", [(q[0], q[1] + 0.16, q[2] + 0.18) for q in arc[1:-1]], [0.10, 0.22, 0.24, 0.20, 0.10], n=10, amp=0.5)
    p.tube("bark", [(0, 0, 0), (0.2, 0.9, -0.2), (-0.1, 2.4, -0.4), (0.2, 5.5, -0.8)], [0.42, 0.34, 0.30, 0.34], n=14, tint=(0.8, 1.05, 0.6))
    for s in (-1, 1):
        p.blob("flesh", 0.42, (s * x, y + 0.05, 0), (0.9, 1.1, 0.9), amp=0.14)
        p.tube("glow_ruby", [(s * x, y - 0.25, 0.1), (s * (x + 0.12), y - 0.7, 0.12), (s * (x - 0.02), y - 1.2, 0.1)], [0.17, 0.12, 0.02], n=10)
        for k in range(5):
            p.petal("petal", 0.8, 0.2, (s * x, y + 0.2, 0.1), (0.3, 0, s * 0.4 + (k - 2) * 0.55), curl=0.2, tint=LEAF, tip=LIME)
    nectary(p, 0.24, (0, 0, 0.42), "glow_amber")
    export("stinger", p)

    # Boss 2: the Pale Cap, seen from below its gills.
    p = Part()
    p.dish("pith", [(0.4, -0.5), (3.6, -0.62), (4.5, -0.3), (4.62, 0.0), (4.35, 0.16), (4.1, 0.05)], n=128, amp=0.04, freq=0.8, tint=DUSK, tip=ICE)
    for i in range(66):
        a, short = TAU * i / 66, i % 2
        r0 = 2.9 if short else 2.25
        p.petal("petal", 4.2 - r0, 0.20, polar(r0, a, -0.10), (0, PI / 2, a - PI / 2), cup=0.0, ruffle=0.05, thick=0.05, belly=0.5, vein=0, nu=10, nv=4, tint=DUSK, tip=ICE, seed=i)
    rnd = random.Random(29)
    for i in range(40):
        a, r = rnd.uniform(0, TAU), rnd.uniform(2.5, 4.4)
        p.blob("glow_moon", rnd.uniform(0.035, 0.085), polar(r, a, 0.16), amp=0, sub=1)
    export("palecap", p)
    p = Part("pulse_0.5_core")                                      # the gills run on over it, to a mouth that hardly shows
    high = lambda r: 0.80 * math.sqrt(max(0.0, 1 - (r / 2) ** 2))
    p.blob("pith", 2.0, (0, 0, 0), (1, 1, 0.40), amp=0.06, freq=1.2, tint=DUSK, tip=ICE, sub=5)
    for i in range(46):
        a, r0 = TAU * i / 46, (0.42, 0.95, 0.68, 1.20)[i % 4]
        q = [polar(r0 + (1.98 - r0) * k / 4, a + 0.10 * math.sin(k * 1.3 + i), high(r0 + (1.98 - r0) * k / 4) + 0.03) for k in range(5)]
        p.tube("petal", q, [0.02, 0.055, 0.065, 0.06, 0.03], n=6, steps=12, amp=0.1, tint=DUSK, tip=ICE, seed=i)
    for i in range(16):
        a, r = i * 2.4, 0.70 + 1.10 * ((i * 0.618) % 1)
        p.blob("glow_moon", 0.035 + 0.045 * ((i * 0.37) % 1), polar(r, a, high(r) + 0.05), amp=0, sub=1)
    seam(p, [(-0.30, 0.10, high(0.3) + 0.02), (-0.10, -0.05, high(0.1) + 0.03), (0.08, 0.06, high(0.1) + 0.03), (0.32, -0.08, high(0.3) + 0.02)], "glow_moon")
    export("capcore", p)
    p = Part()                                                      # veiled lids that close over the core
    for k in range(3):
        p.petal("petal", 4.5 - k * 0.5, 0.95 - k * 0.12, (-0.55 - k * 0.38, -2.25 + k * 0.25, k * 0.07), (0, 0.10, 0.0), curl=0.0, cup=0.22, ruffle=0.10, belly=0.5, thick=0.10, tint=DUSK, tip=ICE, vein=0.06, nu=30)
    for i in range(9):
        t = -0.85 + 1.7 * i / 8
        p.tube("petal", [(0.16 - 0.35 * t * t, t * 1.9, 0.12), (0.5 - 0.4 * t * t, t * 2.0, 0.24)], [0.05, 0.01], n=6, steps=5, tint=ICE)
    export("lid", p)
    p = Part("pulse_0.9_puff")                                      # orbiting spore lanterns
    p.dish("pith", [(0.10, 0.25), (0.55, 0.20), (0.86, 0.0), (0.92, -0.12), (0.55, -0.20), (0.05, -0.20)], n=44, amp=0.08, freq=2, lobes=9, lobe=0.06, tint=DUSK, tip=ICE)
    for i in range(9):
        a = TAU * i / 9
        p.tube("petal", [polar(0.8, a, -0.1), polar(1.05, a + 0.2, -0.3), polar(1.1, a + 0.5, -0.6)], [0.04, 0.03, 0.01], n=6, steps=8, tint=ICE)
    for i in range(7):
        p.blob("glow_moon", 0.030 + 0.012 * (i % 3), polar(0.18 + 0.085 * i, i * 2.4, 0.26 - 0.02 * i), amp=0, sub=1)
    export("puff", p)

    # Boss 3: the Overgrown Heart.
    p = Part("pulse_1.2_heart")
    p.mass("flesh", [(0, -0.6, 0, 1.75), (-1.35, 0.55, 0.0, 1.45), (1.35, 0.55, 0.0, 1.45), (0, 0.8, -0.2, 1.35), (0, -1.75, 0, 0.95),
                     ([(-0.9, 1.4, 0), (-1.2, 2.5, 0.1), (-2.3, 3.1, 0), (-3.4, 3.0, -0.4)], [0.75, 0.62, 0.55, 0.50]),
                     ([(0.6, 1.4, 0), (0.75, 2.7, 0), (1.9, 3.5, -0.1), (3.2, 3.8, -0.6)], [0.80, 0.70, 0.60, 0.55]),
                     ([(0, 1.2, 0.3), (-0.1, 2.4, 0.4), (0.2, 3.8, 0.0)], [0.62, 0.52, 0.45])],
           voxel=0.085, amp=0.10, freq=1.4, tint=(0.62, 0.45, 0.5), tip=(1.0, 0.88, 0.84), smooth=8)
    for i in range(11):                                             # coronary vessels
        a = -2.7 + i * 0.40
        q = [Vector((0.3 * math.cos(a), 0.4 + 0.3 * math.sin(a), 1.55))]
        for k in range(1, 5):
            r = 0.55 * k
            q.append(Vector((r * math.cos(a + 0.18 * math.sin(k * 2 + i)), 0.2 + r * 0.92 * math.sin(a + 0.2 * math.sin(k + i)), 1.62 - 0.17 * k * k * 0.55)))
        p.tube("flesh", q, [0.12, 0.09, 0.07, 0.03], n=8, tint=(0.55, 0.10, 0.22), amp=0.2)
    for i in range(9):                                              # strangling roots
        a = TAU * i / 9
        p.tube("bark", [polar(3.4, a, -0.7), polar(2.55, a + 0.25, 0.55), polar(1.75, a + 0.55, 1.05), polar(1.5, a + 1.0, 1.0)], [0.26, 0.20, 0.13, 0.04], n=10, tint=(0.8, 0.8, 0.7))
        p.blob("moss", 0.30, polar(2.5, a + 0.27, 0.72), (1.2, 1.0, 0.6), amp=0.4, freq=3, sub=3)
    export("heart", p)
    p = Part("pulse_1.8_core")                                      # one more swelling of the same flesh, with vessels and a root across it
    p.blob("flesh", 1.12, (0, 0, -0.05), (1.05, 1, 0.50), amp=0.14, freq=1.4, tint=(0.62, 0.45, 0.5), tip=(1.0, 0.88, 0.84), sub=5)
    high = lambda r: 0.56 * math.sqrt(max(0.0, 1 - (r / 1.14) ** 2)) - 0.04
    for i in range(8):
        a = TAU * i / 8 + 0.3
        p.tube("flesh", [polar(0.16 + 0.24 * k, a + 0.22 * math.sin(k * 2 + i), high(0.16 + 0.24 * k) + 0.03) for k in range(5)], [0.05, 0.08, 0.08, 0.07, 0.04], n=8, tint=(0.55, 0.10, 0.22), amp=0.2)
    p.tube("bark", [(-1.25, 0.55, -0.10), (-0.60, 0.42, 0.46), (0.10, 0.50, 0.56), (0.75, 0.30, 0.44), (1.25, 0.45, -0.10)], [0.13, 0.12, 0.10, 0.09, 0.06], n=9, tint=(0.8, 0.8, 0.7))
    p.blob("moss", 0.24, (-0.62, 0.44, 0.50), (1.2, 1, 0.6), amp=0.4, freq=3, sub=3)
    seam(p, [(-0.34, -0.22, high(0.40) + 0.05), (-0.10, -0.10, high(0.14) + 0.06), (0.12, -0.20, high(0.23) + 0.06), (0.38, -0.12, high(0.40) + 0.05)], "glow_amber")
    export("heartcore", p)
    p = Part()                                                      # root club: pivot at origin, knot at -Y
    p.tube("bark", [(0, 1.6, -0.6), (0.15, 0.4, 0), (-0.15, -1.2, 0.05), (0.1, -2.5, 0), (0, -3.6, 0)], [0.55, 0.46, 0.36, 0.36, 0.55], n=16, tint=(1.0, 0.95, 0.85))
    p.tube("bark", [(0.3, 1.2, -0.3), (-0.35, -0.2, 0.25), (0.3, -1.6, 0.25), (-0.2, -3.0, 0.3)], [0.18, 0.16, 0.15, 0.10], n=9, tint=(0.8, 0.9, 0.6))
    p.blob("bark", 1.0, (0, -3.7, 0), (1.1, 1.0, 0.85), amp=0.26, freq=1.8, tint=(1.0, 0.9, 0.8))
    spines(p, "pith", 26, 0.95, 0.42, 0.15, (0, -3.7, 0), tint=RUST, tip=BONE)
    for y in (-0.6, -1.9):
        p.blob("moss", 0.34, (0.1, y, 0.25), (1, 1.5, 0.6), amp=0.4, freq=3, sub=3)
    export("club", p)


# --- pickups, scenery, logo -------------------------------------------------

def mouth(p, at, r, lip="flesh", glow="glow_ruby", tilt=0.95, **kw):
    """The open end of a living barrel that points along -Y and slightly up."""
    p.dish(lip, [(r * 0.86, -r * 0.7), (r * 1.10, -r * 0.15), (r * 1.42, r * 0.22), (r * 1.30, r * 0.36), (r * 0.92, r * 0.16), (r * 0.66, -r * 0.35), (r * 0.05, -r * 0.5)], at, (tilt, 0, 0), n=34, amp=0.08, freq=1.6 / r, **kw)
    d = euler((tilt, 0, 0)) @ Vector((0, 0, 1))
    p.blob(glow, r * 0.62, Vector(at) - d * r * 0.25, (1, 1, 0.8), amp=0.05, sub=3)


def guns():
    """Things that took root on the obstacles and spit. One per region, each aiming along -Y."""
    p = Part()                                                      # jungle: a pitcher plant
    whorl(p, "petal", 7, 0.25, 1.15, 0.34, 0.0, 0.18, curl=0.05, tint=LEAF, tip=LIME)
    p.tube("petal", [(0, 0.75, 0.10), (0, 0.25, 0.55), (0, -0.65, 0.72), (0, -1.45, 0.78)], [0.22, 0.52, 0.46, 0.40], n=20, amp=0.07, tint=(0.42, 0.62, 0.20), tip=MAGENTA)
    for i in range(7):
        a = TAU * i / 7
        p.tube("petal", [(0.50 * math.cos(a), 0.1, 0.6 + 0.50 * math.sin(a)), (0.45 * math.cos(a), -0.7, 0.72 + 0.45 * math.sin(a)), (0.44 * math.cos(a), -1.4, 0.8 + 0.44 * math.sin(a))], [0.03, 0.05, 0.04], n=6, tint=MAGENTA)
    mouth(p, (0, -1.55, 0.82), 0.42, "petal", tint=(0.75, 0.12, 0.25), tip=ROSE)
    p.petal("petal", 0.62, 0.34, (0, -1.02, 1.20), (1.0, 0, PI), curl=0.10, tint=(0.42, 0.62, 0.20), tip=MAGENTA)
    export("gun_jungle", p)

    p = Part()                                                      # swamp: a fungus with a gullet
    for i in range(6):
        q = polar(0.75, i * 1.05 + 0.4)
        mushroom(p, q.x, q.y + 0.3, 0.0, 0.42 + 0.1 * (i % 3), 0.34, (0, 0, 0), i, (0.62, 0.16, 0.08), (0.95, 0.52, 0.22))
    p.tube("pith", [(0, 0.8, 0.05), (0.08, 0.2, 0.62), (-0.05, -0.6, 0.80), (0, -1.4, 0.80)], [0.36, 0.60, 0.42, 0.52], n=20, amp=0.14, freq=2, tint=(0.62, 0.52, 0.30), tip=(0.95, 0.70, 0.40))
    for i in range(12):
        a = i * 2.4
        p.blob("pith", 0.09, (0.5 * math.cos(a), 0.3 - 0.13 * i, 0.72 + 0.46 * abs(math.sin(a))), amp=0.2, sub=2, tint=CREAM)
    mouth(p, (0, -1.50, 0.84), 0.48, "pith", tint=(0.55, 0.12, 0.07), tip=(0.98, 0.55, 0.25), lobes=9, lobe=0.08)
    export("gun_swamp", p)

    p = Part()                                                      # reef: tube sponges
    for x, y, r, k in ((0, 0.0, 0.46, 1.0), (-0.62, 0.30, 0.30, 0.66), (0.62, 0.36, 0.28, 0.56)):
        p.tube("pith", [(x * 0.6, 0.85, 0.05), (x, 0.4, 0.5), (x, y - 0.7 * k, 0.72), (x, y - 1.45 * k, 0.76)], [r * 0.8, r * 1.15, r, r * 1.05], n=18, amp=0.10, freq=3, tint=(0.95, 0.42, 0.20), tip=(1.0, 0.78, 0.40))
        mouth(p, (x, y - 1.55 * k, 0.80), r * 0.95, "pith", "glow_ruby" if x == 0 else "glow_teal", tint=(0.75, 0.22, 0.30), tip=CREAM)
    for i in range(22):
        a, r = i * 2.4, 0.55 + 0.5 * ((i * 0.618) % 1)
        q = polar(r, a, 0.0)
        p.tube("petal", [q, q + polar(0.12, a, 0.30), q + polar(0.32, a + 0.5, 0.46)], [0.07, 0.06, 0.03], n=6, steps=6, tint=(0.20, 0.52, 0.62), tip=(0.95, 0.75, 0.85))
    export("gun_water", p)

    p = Part()                                                      # desert: a skull that something lives in
    skull(p, Vector((0, 0.35, 0.75)), 0.56, 0.0, up=False)
    for s in (-1, 1):
        p.blob("glow_ruby", 0.10, (s * 0.48, 0.60, 1.16), amp=0, sub=2)
        p.tube("bone", [(s * 0.55, 0.95, 0.85), (s * 1.10, 1.15, 1.0), (s * 1.42, 0.65, 1.15)], [0.22, 0.15, 0.02], n=10, amp=0.15)
        p.tube("bark", [(s * 0.9, 1.0, 0.0), (s * 0.7, 0.4, 0.8), (s * 0.35, 0.8, 1.35), (s * 0.7, 1.3, 0.1)], [0.10, 0.09, 0.08, 0.05], n=8, tint=(0.7, 1.0, 0.5))
    mouth(p, (0, -1.62, 0.62), 0.30, "flesh", tint=(0.9, 0.5, 0.4))
    export("gun_desert", p)

    p = Part()                                                      # mountains: a frost thistle
    whorl(p, "petal", 11, 0.30, 1.05, 0.17, 0.0, 0.15, belly=0.4, tint=(0.52, 0.66, 0.74), tip=(1, 1, 1))
    p.tube("petal", [(0, 0.75, 0.10), (0, 0.15, 0.62), (0, -0.7, 0.76), (0, -1.4, 0.80)], [0.30, 0.56, 0.44, 0.36], n=20, amp=0.06, tint=(0.40, 0.52, 0.66), tip=ICE)
    for i in range(54):                                             # scales, each ending in a needle
        u, a = i / 54, i * 2.4
        c, r = Vector((0, 0.55 - 1.85 * u, 0.42 + 0.40 * min(1, u * 2.2))), 0.52 - 0.16 * u
        d = Vector((math.cos(a), 0, math.sin(a)))
        if d.z > -0.5:
            p.tube("petal", [c + d * r * 0.85, c + d * (r + 0.13) + Vector((0, -0.12, 0)), c + d * (r + 0.26) + Vector((0, -0.34, 0))], [0.09, 0.06, 0.01], n=6, steps=4, tint=(0.62, 0.78, 0.90), tip=(1, 1, 1))
    mouth(p, (0, -1.55, 0.84), 0.40, "petal", tint=(0.45, 0.60, 0.80), tip=(1, 1, 1), lobes=11, lobe=0.12)
    export("gun_mountain", p)

    p = Part()                                                      # lava field: a vessel that burst through the crust
    for i in range(8):
        q = polar(0.85, TAU * i / 8, 0.10)
        p.blob("rock", 0.40, q, (1.1, 0.9, 0.8), amp=0.34, freq=1.8, seed=i, sub=3, tint=(0.20, 0.17, 0.18), tip=(0.40, 0.32, 0.32))
    p.tube("flesh", [(0, 0.7, 0.0), (0.06, 0.2, 0.65), (-0.04, -0.6, 0.80), (0, -1.4, 0.82)], [0.40, 0.58, 0.46, 0.44], n=20, amp=0.12, freq=2, tint=(0.75, 0.32, 0.32), tip=(1.0, 0.72, 0.62))
    for s in (-1, 1):
        p.tube("flesh", [(s * 0.35, 0.6, 0.5), (s * 0.50, 0.0, 0.98), (s * 0.30, -0.7, 1.16), (s * 0.36, -1.35, 1.08)], [0.09, 0.08, 0.07, 0.03], n=8, tint=(0.50, 0.08, 0.16))
    mouth(p, (0, -1.52, 0.86), 0.48, "flesh", "glow_amber", tint=(0.85, 0.30, 0.28), tip=(1, 0.8, 0.7))
    export("gun_lava", p)


def matrons():
    """The guardian of each region: one mother flower, grown from what grows there."""
    def finish(name, petals, core):
        export("matron_" + name, *petals, core)

    def crown(count, length, width, rates, z=-0.15, r=0.65, **kw):
        out = []
        for i in range(count):
            a = TAU * i / count
            w = Part(f"sway_{rates + 0.03 * (i % 3):.2f}_petal", polar(r, a, z))
            w.petal("petal", length * (1 if i % 2 else 0.84), width, (0, 0, 0), (0.18, 0, a - PI / 2), seed=i, **kw)
            out.append(w)
        return out

    c = Part("pulse_0.9_core")                                      # jungle
    c.blob("flesh", 1.0, (0, 0, 0), (1, 1, 0.75), amp=0.12, freq=1.9, tint=(1.0, 0.8, 0.8))
    whorl(c, "petal", 8, 0.45, 0.85, 0.28, 0.45, 0.75, tint=MAGENTA, tip=GOLD)
    nectary(c, 0.40, (0, 0, 0.78))
    finish("jungle", crown(14, 2.3, 0.56, 0.22, curl=0.16, cup=0.2, ruffle=0.08, tint=PLUM, tip=ROSE, vein=0.05), c)

    c = Part("pulse_0.7_core")                                      # swamp: mother of toadstools
    c.dish("pith", [(0.3, -0.4), (1.5, -0.3), (1.95, 0.0), (1.75, 0.35), (1.1, 0.72), (0.05, 0.85)], n=80, amp=0.08, freq=1.2, lobes=11, lobe=0.05, tint=(0.98, 0.50, 0.20), tip=(0.55, 0.12, 0.06))
    for i in range(20):
        r = 0.7 + 0.95 * ((i * 0.618) % 1)
        c.blob("pith", 0.10 + 0.07 * (i % 3), polar(r, i * 2.4, 0.86 - 0.24 * r * r * 0.8), (1, 1, 0.5), amp=0.2, sub=2, tint=CREAM)
    nectary(c, 0.42, (0, 0, 0.86), lip="pith", tint=CREAM)
    legs = []
    for i in range(9):
        a = TAU * i / 9
        w = Part(f"sway_{0.16 + 0.04 * (i % 3):.2f}_cap", polar(1.6, a, -0.25))
        d = polar(1.15, a, 0.1)
        w.tube("pith", [(0, 0, 0), d * 0.5 + Vector((0, 0, -0.1)), d], [0.16, 0.12, 0.10], n=10, tint=CREAM)
        w.dish("pith", [(0.05, 0.34), (0.42, 0.22), (0.60, 0.0), (0.30, -0.08), (0.02, -0.08)], d, n=34, amp=0.08, freq=2, tint=(0.62, 0.16, 0.08), tip=(0.95, 0.52, 0.22))
        w.blob("glow_teal", 0.10, d + Vector((0, 0, 0.36)), amp=0, sub=2)
        legs.append(w)
    finish("swamp", legs, c)

    c = Part("pulse_1.0_core")                                      # reef: an anemone
    c.blob("flesh", 1.0, (0, 0, 0), (1, 1, 0.7), amp=0.10, freq=1.9, tint=(0.55, 0.62, 1.0), tip=(0.95, 0.7, 0.95))
    nectary(c, 0.40, (0, 0, 0.72), tint=(0.6, 0.8, 1.0))
    arms = []
    for i in range(26):
        a, far = TAU * i / 26, i % 2
        w = Part(f"sway_{0.26 + 0.05 * (i % 4):.2f}_arm", polar(0.72, a, 0.12 + 0.2 * far))
        d = lambda r, z: polar(r, a + 0.12 * math.sin(r * 3 + i), z)
        w.tube("petal", [(0, 0, 0), d(0.8, 0.28 + 0.2 * far), d(1.5, 0.12 + 0.2 * far), d(2.2 - 0.35 * far, 0.35)], [0.17, 0.15, 0.12, 0.10], n=10, amp=0.05, tint=(0.16, 0.42, 0.62), tip=(0.98, 0.55, 0.72))
        w.blob("petal", 0.17, d(2.2 - 0.35 * far, 0.36), amp=0.05, sub=2, tint=(1.0, 0.62, 0.78))
        arms.append(w)
    finish("water", arms, c)

    c = Part("pulse_0.8_core")                                      # desert: a cactus in bloom
    c.blob("moss", 1.25, (0, 0, -0.1), (1, 1, 0.78), amp=0.04, freq=1.9, tint=(0.85, 1.0, 0.72))
    for i in range(16):
        a = TAU * i / 16
        for r, z in ((1.22, 0.05), (1.08, 0.48), (0.82, 0.78)):
            for e in (-0.28, 0.0, 0.28):
                c.tube("bone", [polar(r, a, z), polar(r + 0.62, a + e, z + 0.35)], [0.035, 0.006], n=5, steps=3, amp=0)
    whorl(c, "petal", 12, 0.35, 0.95, 0.24, 0.70, 0.45, tint=RUST, tip=GOLD)
    whorl(c, "petal", 9, 0.30, 0.70, 0.20, 0.78, 0.85, phase=0.5, tint=(0.95, 0.35, 0.15), tip=CREAM)
    nectary(c, 0.36, (0, 0, 0.98))
    horns = []
    for i in range(8):
        a = TAU * (i + 0.5) / 8
        w = Part(f"sway_{0.10 + 0.03 * (i % 3):.2f}_rib", polar(0.9, a, -0.2))
        w.tube("bone", [(0, 0, 0), polar(1.0, a - 0.25, 0.25), polar(1.9, a, 0.15), polar(2.5, a + 0.35, -0.1)], [0.24, 0.20, 0.13, 0.02], n=11, amp=0.12)
        horns.append(w)
    finish("desert", horns, c)

    c = Part("pulse_0.8_core")                                      # mountains: a snow rose
    c.blob("petal", 0.95, (0, 0, 0), (1, 1, 0.75), amp=0.10, freq=1.9, tint=(0.45, 0.58, 0.80), tip=(0.85, 0.94, 1.0))
    whorl(c, "petal", 10, 0.42, 0.95, 0.26, 0.42, 0.70, cup=0.35, tint=(0.70, 0.84, 1.0), tip=(1, 1, 1))
    nectary(c, 0.38, (0, 0, 0.78), lip="petal", tint=ICE)
    needles = crown(11, 2.2, 0.54, 0.14, curl=0.05, cup=0.32, ruffle=0.03, belly=0.5, tint=(0.45, 0.60, 0.82), tip=(1, 1, 1), vein=0.05)
    for i, w in enumerate(needles):
        a = TAU * (i + 0.5) / 11
        w.tube("petal", [polar(0.9, a, -0.1), polar(1.8, a, 0.1), polar(2.6, a, 0.0)], [0.12, 0.10, 0.01], n=6, steps=5, tint=ICE, tip=(1, 1, 1))
    finish("mountain", needles, c)

    c = Part("pulse_1.3_core")                                      # lava field: an ember in a burst crust
    c.blob("lava", 1.15, (0, 0, 0), (1, 1, 0.75), amp=0.14, freq=1.6)
    for i in range(15):
        z = 0.95 - 0.06 * i
        q = polar(1.12 * math.sqrt(max(0.0, 1 - z * z)), i * 2.4, 0.86 * z)
        c.blob("rock", 0.36, q, (1.2, 1.0, 0.55), amp=0.3, freq=1.8, sub=3, seed=i, tint=(0.18, 0.15, 0.16), tip=(0.42, 0.34, 0.33)) if i > 2 else None
    nectary(c, 0.42, (0, 0, 0.84), tint=(0.8, 0.3, 0.3))
    flames = crown(12, 2.1, 0.44, 0.30, curl=0.20, cup=0.25, ruffle=0.14, tint=(0.25, 0.04, 0.05), tip=(1.0, 0.42, 0.10), vein=0.05)
    for i in range(6):
        a = TAU * (i + 0.5) / 6
        flames[i * 2].tube("flesh", [(0, 0, 0), polar(0.9, a, 0.3), polar(1.7, a + 0.3, 0.1), polar(2.3, a + 0.1, -0.2)], [0.17, 0.15, 0.10, 0.03], n=9, tint=(0.55, 0.12, 0.18))
    finish("lava", flames, c)


def limbs():
    """Links of the bosses' arms, 1.7 long and centred, plus what grows at the ends."""
    p = Part()                                                      # the Sunmaw's thorny vine
    p.tube("bark", [(0, -0.95, 0), (0.08, 0, 0.06), (0, 0.95, 0)], [0.34, 0.40, 0.34], n=14, tint=(0.70, 0.95, 0.50))
    p.tube("moss", [(0.05, -0.7, 0.34), (-0.05, 0.1, 0.40), (0.04, 0.7, 0.34)], [0.06, 0.13, 0.06], n=8, amp=0.5)
    for i in range(6):
        s, y = (-1 if i % 2 else 1), -0.7 + i * 0.28
        p.tube("pith", [(s * 0.32, y, 0.08), (s * 0.58, y + 0.08, 0.20), (s * 0.80, y + 0.26, 0.24)], [0.10, 0.06, 0.01], n=6, steps=4, tint=RUST, tip=BONE)
    p.petal("petal", 1.0, 0.26, (0.2, 0.1, 0.25), (0.35, 0, -0.9), curl=-0.15, tint=LEAF, tip=LIME, nu=12, nv=6)
    export("limb_vine", p)
    p = Part()                                                      # its snapping traps
    for s in (-1, 1):
        p.petal("petal", 1.9, 0.72, (s * 0.10, 0.1, 0.05), (0.10, s * 0.75, -s * 0.30), cup=0.5, ruffle=0.05, belly=0.55, tint=(0.75, 0.10, 0.16), tip=(0.55, 0.72, 0.25), vein=0.05)
        for i in range(8):
            u = 0.25 + i * 0.21
            x = 0.42 + 0.62 * math.sin(PI * (i + 1) / 9)
            p.tube("pith", [(s * x, u, 0.55), (s * (x - 0.10), u + 0.08, 0.95)], [0.055, 0.008], n=5, steps=3, amp=0, tint=BONE)
    p.blob("glow_ruby", 0.22, (0, 0.7, 0.15), (0.8, 1.5, 0.6), amp=0.05, sub=2)
    export("limb_trap", p)
    p = Part()                                                      # the Pale Cap's threads
    p.tube("pith", [(0, -0.95, 0), (0.10, -0.2, 0.05), (-0.08, 0.4, 0.05), (0, 0.95, 0)], [0.20, 0.24, 0.22, 0.20], n=10, tint=(0.55, 0.60, 0.90), tip=ICE)
    for i in range(4):
        s, y = (-1 if i % 2 else 1), -0.6 + i * 0.4
        p.tube("pith", [(0, y, 0.1), (s * 0.35, y + 0.2, 0.18), (s * 0.55, y + 0.55, 0.10)], [0.09, 0.06, 0.02], n=6, steps=5, tint=ICE)
        p.blob("glow_moon", 0.07, (s * 0.56, y + 0.56, 0.12), amp=0, sub=1)
    export("limb_thread", p)
    p = Part("pulse_0.6_cap")
    p.dish("pith", [(0.05, 0.42), (0.50, 0.32), (0.85, 0.05), (0.90, -0.10), (0.45, -0.15), (0.02, -0.15)], (0, 0.4, 0.1), n=40, amp=0.07, freq=2, lobes=8, lobe=0.05, tint=DUSK, tip=ICE)
    for i in range(7):
        p.blob("glow_moon", 0.07, polar(0.25 + 0.07 * i, i * 2.4, 0.42 - 0.03 * i) + Vector((0, 0.4, 0.1)), amp=0, sub=1)
    export("limb_cap", p)
    p = Part()                                                      # the Drowned Lotus's tentacles
    p.tube("flesh", [(0, -0.98, 0), (0, 0, 0.03), (0, 0.98, 0)], [0.44, 0.47, 0.44], n=18, amp=0.05, tint=(0.18, 0.42, 0.72), tip=(0.22, 0.46, 0.76))
    for i in range(5):
        for s in (-1, 1):
            p.dish("petal", [(0.17, -0.05), (0.19, 0.05), (0.12, 0.08), (0.05, 0.0), (0.01, 0.0)], (s * 0.20, -0.78 + i * 0.39, 0.42), (0, s * 0.45, 0), n=18, amp=0.03, tint=(0.95, 0.62, 0.78), tip=CREAM)
    export("limb_tentacle", p)
    p = Part()                                                      # Old Bones: a vertebra with its ribs
    p.blob("bone", 0.62, (0, 0, 0), (1.05, 1.15, 0.9), amp=0.16, freq=2, sub=3)
    p.tube("bone", [(0, 0.1, 0.4), (0, -0.15, 1.15)], [0.24, 0.12], n=9, steps=5)
    for s in (-1, 1):
        p.tube("bone", [(s * 0.3, 0.05, 0.25), (s * 1.5, 0.05, 0.75), (s * 2.7, -0.25, 0.35), (s * 3.2, -0.75, -0.7), (s * 2.7, -1.2, -1.9)], [0.22, 0.24, 0.20, 0.15, 0.04], n=10, amp=0.12)
    export("limb_ribs", p)
    p = Part()
    p.blob("bone", 0.60, (0, 0, 0), (1.05, 1.25, 0.9), amp=0.16, freq=2, sub=3)
    p.tube("bone", [(0, 0.1, 0.4), (0, -0.25, 1.05)], [0.22, 0.05], n=8, steps=4)
    for s in (-1, 1):
        p.tube("bone", [(s * 0.3, 0.0, 0.1), (s * 1.15, -0.25, 0.2)], [0.20, 0.06], n=8, steps=4)
    export("limb_tail", p)
    p = Part()                                                      # the Frost Bloom's frozen petals
    p.petal("petal", 3.0, 0.62, (0, -1.4, 0), (0, 0, 0), cup=0.5, ruffle=0.02, belly=0.45, thick=0.10, vein=0.08, tint=(0.14, 0.34, 0.72), tip=(0.55, 0.82, 1.0))
    for s in (-1, 0, 1):
        p.tube("petal", [(s * 0.25, -1.2, 0.1), (s * 0.40, 0.4, 0.2), (s * 0.55, 1.9 - abs(s) * 0.5, 0.1)], [0.10, 0.14, 0.01], n=6, steps=6, amp=0.05, tint=(0.30, 0.62, 1.0), tip=(0.88, 0.98, 1.0))
    for i in range(5):
        p.blob("glow_moon", 0.05, (0.12 * (-1) ** i, -0.8 + 0.5 * i, 0.24), amp=0, sub=1)
    export("limb_frost", p)
    p = Part()                                                      # the Heart's great vessels
    p.tube("flesh", [(0, -1.0, 0), (0.05, 0, 0.04), (0, 1.0, 0)], [0.52, 0.56, 0.52], n=18, amp=0.09, tint=(0.62, 0.20, 0.24))
    for i in range(3):
        a = 0.7 + i * 0.85
        p.tube("flesh", [(0.52 * math.cos(a), -0.95, 0.52 * math.sin(a)), (0.58 * math.cos(a + 0.35), 0, 0.58 * math.sin(a + 0.35)), (0.52 * math.cos(a), 0.95, 0.52 * math.sin(a))], [0.05, 0.08, 0.05], n=7, tint=(0.45, 0.05, 0.14))
    p.tube("glow_ruby", [(0, -0.6, 0.55), (0.05, 0, 0.60), (0, 0.6, 0.55)], [0.015, 0.05, 0.015], n=6, steps=6, amp=0)
    export("limb_vessel", p)


# --- shots ---------------------------------------------------------------------

NIGHT, TOOTH = (0.02, 0.0, 0.01), (1.0, 0.95, 0.82)
V = lambda x, y, z=0.0: Vector((x, y, z))
AHEAD = V(0, 0.34, 0.94).normalized()


def wet(p, dim=0.20, gleam=0.50):
    """Shots are drawn without light, so it has to be in their vertex colours: dark towards the edges, bright on top, and a wet gleam.
    Greys stay grey, because the bionic world lends them the light of a region (`relight` in src/art.rs). They are lamps, so edges hardly dim them."""
    p.bm.normal_update()
    p.warm = 1.0
    for f in p.bm.faces:
        for l in f.loops:
            n, c = l.vert.normal, l[p.col][:3]
            k, g = 1.15 * (dim + (1 - dim) * max(0.0, n.z) ** 0.8), gleam * max(0.0, n.dot(AHEAD)) ** 22 * max(c)
            if max(c) - min(c) < 1e-4 < min(c):
                k, g = 0.6 + 0.4 * k, 0.0
            l[p.col] = (*(min(1.0, x * k + g) for x in c), 1)


def shot(name, p):
    wet(p)
    export("shot_" + name, p)


def hook(p, pts, r, tint, tip=TOOTH, n=6, steps=8):
    """A claw, a thorn, a stinger: thick where it grows, and ends in a point."""
    p.tube("petal", pts, [r, r * 0.86, r * 0.52, 0.004], n=n, steps=steps, amp=0.03, tint=tint, tip=tip)


def glare(p, at, r, iris, tip=None, lid=NIGHT, turn=0.0, frown=None):
    """An eye with a slit in it. It looks at the player and shines. With the colour of a lid, `frown`, it is half of an angry pair."""
    x, y, z = at
    p.blob("petal", r * 1.42, (x, y, z - r * 0.42), (1, 1, 0.62), amp=0.10, freq=3, sub=2, tint=lid)
    p.blob("petal", r, at, (1, 1, 0.62), amp=0, sub=2, tint=iris, tip=tip)
    p.blob("petal", r, (x, y, z + r * 0.33), (0.25, 0.84, 0.44), amp=0, sub=1, tint=(0.0, 0.0, 0.0), rot=(0, 0, turn))
    p.blob("petal", r * 0.19, (x - r * 0.34, y + r * 0.36, z + r * 0.56), amp=0, sub=1, tint=(1.0, 0.98, 0.96))
    if frown:
        k = 1 if x > 0 else -1
        p.tube("petal", [V(x - k * r * 1.25, y + r * 0.02, z + r * 0.40), V(x, y - r * 0.62, z + r * 0.56), V(x + k * r * 1.35, y - r * 1.02, z + r * 0.20)], [r * 0.30, r * 0.50, r * 0.22], n=6, steps=5, amp=0.08, tint=frown)


def maw(p, at, r, lip, tip=None, throat=(1.0, 0.10, 0.06), teeth=9, bite=0.62, tooth=TOOTH, squash=1.0, phase=0.0):
    """A round mouth, wide open, with a light down in the throat and teeth all round, none as long as the next."""
    at = Vector(at)
    p.blob("petal", r * 0.98, at - V(0, 0, r * 0.30), (1, squash, 0.30), amp=0, sub=2, tint=NIGHT)
    p.blob("petal", r * 0.46, at - V(0, 0, r * 0.12), (1, squash, 0.42), amp=0.08, sub=2, tint=throat)
    around = lambda q, a, z: at + V(q * math.cos(a), q * math.sin(a) * squash, z)
    p.tube("petal", [around(r, TAU * i / 12, r * 0.05) for i in range(14)], [r * 0.25] * 14, n=7, steps=28, amp=0.14, freq=2.4, tint=lip, tip=tip)
    for i in range(teeth):
        a, long = TAU * (i + phase) / teeth, bite * (1.0 if i % 2 else 0.72)
        p.tube("petal", [around(r * 1.04, a, r * 0.22), around(r * (1.0 - long * 0.5), a + 0.10, r * 0.34), around(r * (1.0 - long), a + 0.16, r * 0.16)], [r * 0.17, r * 0.12, 0.004], n=5, steps=3, amp=0, tint=tooth)


def jaws(p, at, reach, gape, r, tint, tip=TOOTH, teeth=3):
    """Two hooks that close ahead of it, with teeth on the inside."""
    at = Vector(at)
    for k in (-1, 1):
        q = [at + V(k * gape * 0.30, -0.05), at + V(k * gape, reach * 0.34, 0.03), at + V(k * gape * 0.84, reach * 0.74, 0.03), at + V(k * gape * 0.10, reach)]
        hook(p, q, r, tint, tip, n=7, steps=10)
        path = spline(q, 20)
        for j in range(teeth):
            c = path[int(20 * (0.34 + 0.48 * j / max(1, teeth - 1)))]
            p.tube("petal", [c, c + V(-k * gape * 0.44, reach * 0.10)], [r * 0.52, 0.004], n=5, steps=2, amp=0, tint=TOOTH)


def shots():
    """What the enemies throw, one for each kind of enemy. Each is a small living thing that takes after whoever throws it, and none of them is
    harmless: eyes, teeth, claws, stingers. Those that point somewhere fly along +Y, mouth first, so that a face stands upright on its way down.
    One material each, and `wet` paints the light on. Eyes and teeth are the brightest, because they have to be seen on any ground."""
    under = lambda p, r, tint, scale=(1, 1, 0.35), at=(0, 0, -0.17): p.blob("petal", r, at, scale, amp=0.05, sub=2, tint=tint)

    p = Part()                                                      # puffball: a small one, all spikes round an open mouth. It rolls along
    under(p, 0.42, (0.10, 0.0, 0.03))
    p.blob("petal", 0.36, (0, 0, -0.02), (1, 1, 0.55), amp=0.16, freq=2.6, ribs=9, rib=0.08, sub=3, tint=(0.80, 0.07, 0.10), tip=(1.0, 0.26, 0.16))
    for i in range(12):
        a, l = TAU * i / 12, (0.66, 0.52, 0.58)[i % 3]
        hook(p, [polar(0.28, a, -0.02), polar(0.40, a + 0.06, 0.02), polar(0.50, a + 0.18, 0.0), polar(l, a + 0.36, -0.03)], 0.068, (0.62, 0.05, 0.08), (1.0, 0.86, 0.66), steps=6)
        p.blob("petal", 0.034 + 0.014 * (i % 3), polar(0.285 + 0.03 * (i % 2), a + 0.25, 0.13), (1, 1, 0.7), amp=0.1, sub=1, tint=(1.0, 0.88, 0.62))
    maw(p, (0, 0, 0.14), 0.185, (0.95, 0.24, 0.32), throat=(1.0, 0.62, 0.20), teeth=9)
    shot("spore", p)

    p = Part()                                                      # jungle cannon: a young pitcher that has pulled itself out and bites
    p.tube("petal", [V(0, -0.34, 0.0), V(0.02, -0.12, 0.02), V(-0.01, 0.14, 0.03), V(0, 0.30, 0.02)], [0.085, 0.165, 0.150, 0.185], n=12, steps=12, amp=0.10, freq=2.2, tint=(0.26, 0.50, 0.05), tip=(0.90, 0.07, 0.30))
    for x in (-0.6, 0.0, 0.6):
        p.tube("petal", [V(x * 0.10, -0.26, 0.11), V(x * 0.21, 0.0, 0.165), V(x * 0.24, 0.24, 0.17)], [0.008, 0.024, 0.012], n=5, steps=8, amp=0.2, tint=(1.0, 0.16, 0.42))
    maw(p, (0, 0.36, 0.06), 0.205, (1.0, 0.20, 0.42), throat=(1.0, 0.72, 0.24), teeth=10, squash=0.72)
    for k in (-1, 1):
        glare(p, (k * 0.115, 0.02, 0.15), 0.074, (1.0, 0.86, 0.10), turn=k * 0.5, frown=(0.56, 0.04, 0.18))
    for i in range(6):                                              # its leaves are legs now
        a, s = -PI / 2 + (i - 2.5) * 0.46, 1 if i > 2 else -1
        hook(p, [polar(0.10, a, 0) + V(0, -0.20), polar(0.30, a, 0.05) + V(0, -0.16), polar(0.44, a - s * 0.10, 0.0) + V(0, -0.22), polar(0.52, a - s * 0.34, -0.04) + V(0, -0.24)], 0.070, (0.16, 0.42, 0.03), (0.86, 1.0, 0.30))
    shot("thorn", p)

    p = Part()                                                      # Frost Bloom: an urchin of ice with a cold eye
    under(p, 0.36, (0.01, 0.03, 0.16))
    for i in range(15):
        a, l = TAU * i / 15, (0.70, 0.46, 0.60, 0.50)[i % 4]
        hook(p, [polar(0.12, a, 0.02), polar(0.28, a - 0.03, 0.05), polar(0.44, a + 0.05, 0.02), polar(l, a + 0.16, -0.03)], 0.060, (0.05, 0.20, 0.62), (0.92, 0.99, 1.0), n=4, steps=6)
    whorl(p, "petal", 7, 0.10, 0.28, 0.085, 0.05, 0.42, phase=0.5, cup=0.4, ruffle=0.0, belly=0.5, vein=0.0, thick=0.03, tint=(0.08, 0.30, 0.80), tip=(0.70, 0.92, 1.0), nu=7, nv=4)
    glare(p, (0, 0, 0.17), 0.140, (0.30, 0.80, 1.0), (0.85, 1.0, 1.0), lid=(0.02, 0.08, 0.28))
    shot("frost", p)

    p = Part()                                                      # a heavy seed. What is in it is awake, and about to come out
    p.blob("petal", 0.45, (0, 0, -0.05), (1, 1, 0.75), amp=0.16, freq=2.4, ribs=8, rib=0.07, sub=3, tint=(0.34, 0.04, 0.50), tip=(0.62, 0.10, 0.78))
    for i in range(9):
        a = TAU * i / 9
        p.tube("petal", [polar(0.15, a, 0.30), polar(0.27, a + 0.22, 0.27), polar(0.43, a + 0.30, 0.06)], [0.044, 0.032, 0.008], n=5, steps=8, amp=0.25, tint=(1.0, 0.80, 1.0), tip=(1.0, 0.20, 1.0))
        hook(p, [polar(0.36, a + 0.10, 0.0), polar(0.50, a + 0.06, 0.04), polar(0.62, a - 0.08, 0.02), polar(0.74 - 0.10 * (i % 2), a - 0.34, -0.02)], 0.085, (0.42, 0.05, 0.60), (1.0, 0.80, 1.0))
    glare(p, (0, 0, 0.33), 0.165, (1.0, 0.36, 0.95), (1.0, 0.86, 1.0), lid=(0.10, 0.0, 0.16))
    shot("seed", p)

    p = Part()                                                      # moth: a small one, with the eyes on its wings and jaws it should not have
    under(p, 0.24, (0.08, 0.0, 0.07), (1.2, 1.7, 0.35), (0, 0, -0.14))
    for k in (-1, 1):
        p.petal("petal", 0.66, 0.215, V(k * 0.04, 0.06, -0.02), (0, 0, -k * 1.22), curl=0.05, cup=0.15, ruffle=0.07, belly=0.68, vein=0.02, thick=0.04, tint=(0.58, 0.05, 0.40), tip=(1.0, 0.48, 0.10), nu=12, nv=6)
        p.petal("petal", 0.50, 0.165, V(k * 0.04, -0.06, -0.05), (0, 0, -k * 2.15), curl=0.05, cup=0.15, ruffle=0.07, belly=0.66, vein=0.02, thick=0.04, tint=(0.80, 0.18, 0.10), tip=(1.0, 0.60, 0.14), nu=10, nv=6, seed=2)
        for j in range(3):                                          # torn edges, each with a claw
            a = PI / 2 - k * (0.92 + 0.32 * j)
            hook(p, [polar(0.52, a) + V(0, 0.06), polar(0.60, a) + V(0, 0.07), polar(0.66, a - k * 0.04) + V(0, 0.05), polar(0.70, a - k * 0.14)], 0.040, (0.90, 0.32, 0.08), steps=5)
        glare(p, (k * 0.36, 0.20, 0.10), 0.088, (1.0, 0.92, 0.34))
        glare(p, (k * 0.062, 0.235, 0.12), 0.040, (1.0, 0.10, 0.10))
    for i in range(6):
        p.blob("petal", 0.105 - 0.013 * i, V(0, 0.12 - 0.105 * i, 0.04), (1, 0.75, 0.9), amp=0.12, freq=3, sub=2, tint=(0.95, 0.62, 0.34) if i % 2 else (0.30, 0.05, 0.28))
    p.blob("petal", 0.100, V(0, 0.23, 0.05), amp=0.1, sub=2, tint=(0.36, 0.04, 0.26))
    jaws(p, (0, 0.27, 0.05), 0.28, 0.12, 0.038, (0.62, 0.05, 0.14), teeth=2)
    hook(p, [V(0, -0.42, 0.03), V(0, -0.54, 0.05), V(0.03, -0.64, 0.03), V(0.10, -0.70)], 0.045, (0.50, 0.04, 0.10))
    shot("scale", p)

    p = Part()                                                      # dangler: a small one that has let go, and reaches for whoever is below
    under(p, 0.30, (0.09, 0.02, 0.01), (0.95, 1.25, 0.4), (0, 0.02, -0.12))
    p.tube("petal", [V(0, -0.30), V(0, -0.12, 0.02), V(0, 0.10, 0.02), V(0, 0.28)], [0.07, 0.215, 0.250, 0.165], n=12, steps=12, amp=0.12, freq=2.0, tint=(0.30, 0.46, 0.05), tip=(1.0, 0.18, 0.20))
    for i in range(7):
        x = (i - 3) / 3
        hook(p, [V(x * 0.15, 0.22), V(x * 0.36, 0.38, 0.03), V(x * 0.40, 0.56, 0.02), V(x * 0.17, 0.72 - 0.05 * (i % 2))], 0.046, (0.90, 0.16, 0.20), (1.0, 0.92, 0.70), n=5)
    p.tube("petal", [V(0, -0.26), V(0.09, -0.42), V(-0.08, -0.58), V(0.06, -0.74), V(0.0, -0.86)], [0.060, 0.040, 0.030, 0.020, 0.005], n=6, steps=16, amp=0.05, tint=(0.40, 0.70, 0.08), tip=(0.80, 1.0, 0.34))
    for k in (-1, 1):
        for y in (-0.10, 0.04):
            hook(p, [V(k * 0.18, y), V(k * 0.28, y - 0.02, 0.02), V(k * 0.34, y - 0.07), V(k * 0.36, y - 0.15)], 0.034, (0.36, 0.56, 0.06), (0.90, 1.0, 0.40), n=5, steps=5)
    glare(p, (0, 0.05, 0.20), 0.130, (1.0, 0.62, 0.10), (1.0, 0.94, 0.50), lid=(0.24, 0.02, 0.03))
    shot("drop", p)

    p = Part()                                                      # gourd: a small one with a face, and the face is not friendly
    under(p, 0.40, (0.01, 0.02, 0.09), (0.95, 1.0, 0.4), (0, 0.0, -0.15))
    p.blob("petal", 0.37, V(0, 0.02, 0.0), (0.95, 0.98, 0.55), amp=0.06, freq=2.4, ribs=9, rib=0.12, sub=3, tint=(0.03, 0.15, 0.40), tip=(0.12, 0.46, 0.80))
    p.tube("petal", [V(0, -0.30), V(0.03, -0.44), V(0.13, -0.56), V(0.10, -0.66)], [0.090, 0.055, 0.042, 0.010], n=7, steps=8, amp=0.1, tint=(0.60, 0.34, 0.10))
    for k in (-1, 1):
        glare(p, (k * 0.140, -0.05, 0.195), 0.098, (1.0, 0.66, 0.06), (1.0, 0.92, 0.30), turn=k * 0.6, frown=(0.05, 0.22, 0.50))
        for y, l in ((-0.20, 0.24), (0.0, 0.29), (0.20, 0.24)):
            hook(p, [V(k * 0.27, y), V(k * (0.29 + l * 0.4), y + 0.01, 0.02), V(k * (0.29 + l * 0.8), y + 0.05), V(k * (0.30 + l), y + 0.13)], 0.052, (0.16, 0.34, 0.60), (1.0, 0.88, 0.56), n=5, steps=5)
    p.tube("petal", [V(-0.225, 0.10, 0.155), V(-0.12, 0.225, 0.145), V(0, 0.265, 0.14), V(0.12, 0.225, 0.145), V(0.225, 0.10, 0.155)], [0.020, 0.080, 0.092, 0.080, 0.020], n=7, steps=14, amp=0, tint=(1.0, 0.34, 0.03))
    for i in range(7):                                              # its teeth stand against each other
        x, up = (i - 3) * 0.062, 1 if i % 2 else -1
        y = 0.265 - x * x * 3.6
        p.tube("petal", [V(x, y + up * 0.090, 0.215), V(x * 0.96, y - up * 0.045, 0.250)], [0.034, 0.004], n=5, steps=2, amp=0, tint=(0.04, 0.17, 0.42))
    shot("pip", p)

    p = Part()                                                      # bloom: three of its petals, hooked like claws, round its eye. It spins
    under(p, 0.26, (0.10, 0.0, 0.04))
    for i in range(3):
        a = TAU * i / 3
        p.petal("petal", 0.50, 0.185, polar(0.08, a, 0.0), (0.10, 0, a - PI / 2 + 0.10), curl=0.05, cup=0.35, ruffle=0.07, belly=0.52, vein=0.03, thick=0.05, tint=(0.62, 0.01, 0.16), tip=(1.0, 0.16, 0.36), nu=12, nv=6, seed=i)
        hook(p, [polar(0.36, a + 0.14, 0.05), polar(0.52, a + 0.16, 0.06), polar(0.64, a + 0.34, 0.03), polar(0.66, a + 0.66, -0.01)], 0.062, (0.90, 0.10, 0.28), (1.0, 0.90, 0.74))
        for j in range(3):                                          # teeth along the edge that comes first
            hook(p, [polar(0.24 + 0.10 * j, a + 0.42 - 0.07 * j, 0.03), polar(0.27 + 0.10 * j, a + 0.62 - 0.09 * j, 0.04), polar(0.29 + 0.10 * j, a + 0.76 - 0.11 * j, 0.03), polar(0.32 + 0.10 * j, a + 0.86 - 0.12 * j)], 0.032, (0.90, 0.20, 0.30), n=5, steps=4)
        q = [polar(0.10, a + 1.05, 0.08), polar(0.24, a + 1.12, 0.14), polar(0.35, a + 1.34, 0.10)]
        p.tube("petal", q, [0.022, 0.018, 0.014], n=5, steps=6, amp=0, tint=(1.0, 0.64, 0.10))
        p.blob("petal", 0.044, q[2], amp=0.1, sub=1, tint=(1.0, 0.86, 0.30))
    glare(p, (0, 0, 0.16), 0.135, (0.10, 0.90, 0.86), (0.70, 1.0, 0.96), lid=(0.40, 0.02, 0.10))
    shot("petal", p)

    p = Part()                                                      # swamp cannon: one of its toadstools, running on its roots
    under(p, 0.36, (0.10, 0.02, 0.0), (1.15, 0.85, 0.4), (0, 0.14, -0.13))
    p.tube("petal", [V(0, 0.08), V(0.02, -0.16), V(-0.01, -0.34)], [0.12, 0.095, 0.13], n=8, steps=8, amp=0.16, freq=2.4, tint=(1.0, 0.82, 0.52), tip=(0.60, 0.36, 0.12))
    for i in range(7):
        x = (i - 3) / 3
        hook(p, [V(x * 0.08, -0.30), V(x * 0.27, -0.42, 0.03), V(x * 0.36 + 0.04 * (-1) ** i, -0.56), V(x * 0.30, -0.72 + 0.07 * abs(x))], 0.044, (0.72, 0.44, 0.16), (1.0, 0.86, 0.50), n=5)
    p.blob("petal", 0.34, V(0, 0.18, 0.0), (1.12, 0.80, 0.70), amp=0.10, freq=2.2, sub=3, tint=(0.72, 0.10, 0.01), tip=(1.0, 0.44, 0.06))
    for i in range(7):                                              # fangs under the brim
        x = (i - 3) * 0.092
        hook(p, [V(x, 0.36 - x * x * 1.2, 0.05), V(x * 1.02, 0.45 - x * x * 1.5, 0.07), V(x, 0.52 - x * x * 1.8, 0.05), V(x * 0.94, 0.62 - x * x * 2.4 - 0.05 * (i % 2))], 0.042, (1.0, 0.80, 0.50), n=5, steps=4)
    for k in (-1, 1):
        glare(p, (k * 0.140, 0.20, 0.215), 0.080, (0.86, 1.0, 0.10), (1.0, 1.0, 0.60), lid=(0.24, 0.03, 0.0), turn=k * 0.6, frown=(0.74, 0.12, 0.01))
    for x, y, r in ((0, 0.06, 0.055), (-0.25, 0.08, 0.045), (0.24, 0.07, 0.050), (0.09, -0.01, 0.034), (-0.11, 0.0, 0.040), (0.0, 0.33, 0.036)):
        p.blob("petal", r, V(x, y, 0.20 - abs(x) * 0.35), (1, 0.9, 0.7), amp=0.12, sub=1, tint=(1.0, 0.90, 0.66))
    shot("toadstool", p)

    p = Part()                                                      # reef cannon: a polyp off the same coral, two more on its sides, all mouth
    p.tube("petal", [V(0, -0.34), V(0.02, -0.10, 0.02), V(-0.01, 0.16, 0.02), V(0, 0.32)], [0.10, 0.165, 0.150, 0.180], n=12, steps=10, amp=0.14, freq=2.4, tint=(0.46, 0.16, 0.01), tip=(1.0, 0.54, 0.08))
    for k, l in ((-1, 0.10), (1, 0.0)):
        p.tube("petal", [V(k * 0.10, -0.20), V(k * 0.25, -0.12, 0.02), V(k * 0.29, 0.06 + l, 0.02)], [0.08, 0.085, 0.075], n=8, steps=8, amp=0.12, tint=(0.50, 0.18, 0.02), tip=(1.0, 0.50, 0.08))
        maw(p, (k * 0.29, 0.10 + l, 0.05), 0.085, (1.0, 0.86, 0.62), throat=(0.16, 0.90, 1.0), teeth=6, squash=0.8)
    maw(p, (0, 0.38, 0.06), 0.195, (1.0, 0.88, 0.66), throat=(0.20, 0.95, 1.0), teeth=9, squash=0.78)
    glare(p, (0, 0.02, 0.165), 0.085, (0.20, 0.86, 1.0), (0.80, 1.0, 1.0), lid=(0.20, 0.05, 0.0))
    for i in range(7):
        x = (i - 3) / 3
        hook(p, [V(x * 0.10, -0.30), V(x * 0.26 + 0.05, -0.46, 0.02), V(x * 0.30 - 0.05, -0.62), V(x * 0.42 + 0.03, -0.78 + 0.08 * (i % 2))], 0.042, (0.80, 0.32, 0.05), (0.80, 0.80, 1.0), n=5, steps=9)
    shot("jelly", p)

    p = Part()                                                      # desert cannon: a small skull of the same beast, horns first
    under(p, 0.27, (0.10, 0.02, 0.0), (1.0, 1.4, 0.4), (0, 0.08, -0.14))
    p.blob("petal", 0.245, V(0, -0.06, 0.02), (1.05, 0.92, 0.72), amp=0.10, freq=2.6, sub=3, tint=(0.95, 0.80, 0.54), tip=(1.0, 0.94, 0.78))
    p.tube("petal", [V(0, 0.0, 0.04), V(0, 0.22, 0.05), V(0, 0.42, 0.02)], [0.175, 0.115, 0.125], n=9, steps=8, amp=0.10, freq=2.4, tint=(1.0, 0.86, 0.62), tip=(1.0, 0.95, 0.82))
    for k in (-1, 1):
        q = [V(k * 0.17, -0.14, 0.03), V(k * 0.42, -0.20, 0.05), V(k * 0.58, 0.04, 0.04), V(k * 0.50, 0.40)]
        hook(p, [v - V(0, 0, 0.09) for v in q], 0.115, (0.12, 0.03, 0.0), (0.12, 0.03, 0.0), n=6)
        hook(p, q, 0.088, (0.80, 0.52, 0.24), (1.0, 0.98, 0.90), n=8, steps=12)
        glare(p, (k * 0.125, 0.045, 0.165), 0.070, (1.0, 0.10, 0.04), (1.0, 0.50, 0.12), turn=k * 0.6, frown=(0.95, 0.80, 0.54))
        p.blob("petal", 0.030, V(k * 0.045, 0.37, 0.125), (0.8, 1.5, 0.6), amp=0, sub=1, tint=NIGHT)
        p.tube("petal", [V(k * 0.10, 0.14, 0.13), V(k * 0.085, 0.36, 0.10)], [0.012, 0.010], n=5, steps=4, amp=0.3, tint=(0.36, 0.05, 0.02))
    for i in range(6):
        x = (i - 2.5) * 0.050
        hook(p, [V(x, 0.42, 0.03), V(x * 1.2, 0.49, 0.05), V(x * 1.2, 0.54, 0.04), V(x * 1.05, 0.62 - 0.05 * (i % 2))], 0.030, (1.0, 0.84, 0.56), n=5, steps=4)
    for i in range(3):
        p.blob("petal", 0.080 - 0.014 * i, V(0.02 * (-1) ** i, -0.34 - 0.125 * i), (1.25, 0.7, 0.8), amp=0.16, freq=3, sub=2, tint=(0.95, 0.78, 0.52))
    shot("fang", p)

    p = Part()                                                      # mountain cannon: a splinter of ice that is alive, barbed so that it stays in
    under(p, 0.22, (0.01, 0.05, 0.20), (0.95, 2.1, 0.45), (0, 0.04, -0.12))
    p.tube("petal", [V(0, -0.40), V(0, -0.16, 0.03), V(0, 0.18, 0.04), V(0, 0.78)], [0.05, 0.165, 0.125, 0.004], n=5, steps=8, amp=0.06, tint=(0.10, 0.34, 0.85), tip=(0.94, 1.0, 1.0))
    for k in (-1, 1):
        for y, l in ((0.30, 0.17), (0.12, 0.25), (-0.08, 0.33), (-0.26, 0.30)):
            hook(p, [V(k * 0.05, y + 0.05), V(k * (0.05 + l * 0.55), y - 0.01, 0.03), V(k * (0.05 + l * 0.95), y - 0.10), V(k * (0.05 + l * 1.05), y - 0.27)], 0.052, (0.16, 0.46, 0.92), (0.96, 1.0, 1.0), n=4, steps=6)
    glare(p, (0, -0.06, 0.155), 0.090, (0.56, 1.0, 0.94), (1.0, 1.0, 1.0), lid=(0.02, 0.10, 0.34))
    for x in (-0.10, 0.02, 0.12):
        hook(p, [V(x * 0.5, -0.34), V(x, -0.46), V(x * 1.3, -0.58), V(x * 1.2, -0.72 + abs(x))], 0.040, (0.10, 0.34, 0.85), (0.80, 0.95, 1.0), n=4, steps=5)
    shot("icicle", p)

    p = Part()                                                      # lava cannon: a coal with a face, and it burns behind
    for i in range(7):
        x = (i - 3) / 3
        hook(p, [V(x * 0.22, -0.12, -0.06), V(x * 0.34, -0.34, -0.04), V(x * 0.22 + 0.06 * (-1) ** i, -0.52, -0.04), V(x * 0.20 - 0.05 * (-1) ** i, -0.80 + 0.22 * abs(x))], 0.110, (1.0, 0.66, 0.10), (0.85, 0.06, 0.0), n=6, steps=9)
    p.blob("petal", 0.31, V(0, 0.08, -0.05), (1, 1, 0.60), amp=0.10, sub=2, tint=(1.0, 0.36, 0.02), tip=(1.0, 0.60, 0.08))
    for i in range(9):                                              # its crust has cracked
        a = TAU * i / 9 + 0.2
        p.blob("petal", 0.105 + 0.030 * ((i * 0.618) % 1), polar(0.27, a, 0.04) + V(0, 0.08), (1.15, 1.0, 0.95), amp=0.30, freq=3.4, seed=i, sub=2, tint=(0.075, 0.020, 0.018), tip=(0.15, 0.04, 0.03))
    p.blob("petal", 0.150, V(0, -0.02, 0.10), (1.3, 0.75, 0.8), amp=0.26, freq=3.4, sub=2, tint=(0.09, 0.022, 0.018))
    for k in (-1, 1):
        glare(p, (k * 0.115, 0.09, 0.170), 0.078, (1.0, 0.72, 0.08), (1.0, 0.96, 0.50), turn=k * 0.7, frown=(0.10, 0.025, 0.02))
    jaws(p, (0, 0.24, 0.04), 0.40, 0.21, 0.072, (0.12, 0.025, 0.02), (1.0, 0.62, 0.10), teeth=3)
    shot("cinder", p)

    # The guardians of the seven regions.
    p = Part()                                                      # Canopy Matron: three of its long leaves, shut like a trap
    p.petal("petal", 0.86, 0.205, V(0, -0.44, -0.10), (0, 0, 0), curl=0.0, cup=0.3, ruffle=0.05, belly=0.5, vein=0.03, thick=0.05, tint=(0.24, 0.01, 0.16), tip=(0.62, 0.04, 0.30), nu=10, nv=5)
    for k in (-1, 1):
        q = [V(k * 0.05, -0.36, 0.04), V(k * 0.30, -0.06, 0.06), V(k * 0.31, 0.28, 0.05), V(k * 0.07, 0.68)]
        p.tube("petal", q, [0.075, 0.150, 0.120, 0.005], n=8, steps=14, amp=0.10, freq=2.2, tint=(0.52, 0.02, 0.28), tip=(1.0, 0.36, 0.58))
        path = spline(q, 24)
        for j in range(5):
            c = path[7 + 3 * j]
            hook(p, [c + V(-k * 0.06, 0, 0.04), c + V(-k * 0.13, 0.02, 0.07), c + V(-k * 0.19, 0.05, 0.06), c + V(-k * (0.25 - 0.02 * j), 0.11, 0.03)], 0.030, (1.0, 0.62, 0.34), n=5, steps=5)
        for j in range(3):
            a = -PI / 2 + k * (0.35 + 0.42 * j)
            hook(p, [polar(0.05, a) + V(0, -0.36), polar(0.18, a, 0.03) + V(0, -0.36), polar(0.28, a + k * 0.10) + V(0, -0.36), polar(0.36, a + k * 0.34) + V(0, -0.36)], 0.050, (1.0, 0.48, 0.06), (1.0, 0.84, 0.30), n=5, steps=5)
    glare(p, (0, -0.24, 0.13), 0.118, (1.0, 0.40, 0.58), (1.0, 0.90, 0.92), lid=(0.62, 0.20, 0.02))
    shot("stamen_jungle", p)

    p = Part()                                                      # Bog Matron: its red cap, with lanterns that look round for you
    under(p, 0.42, (0.08, 0.01, 0.0))
    for i in range(6):
        a, l = TAU * i / 6, (0.60, 0.52)[i % 2]
        p.tube("petal", [polar(0.26, a, -0.04), polar(0.42, a + 0.16, 0.02), polar(l, a + 0.05, 0.02)], [0.050, 0.030, 0.034], n=6, steps=7, amp=0.12, tint=(0.95, 0.76, 0.46))
        glare(p, polar(l + 0.02, a + 0.05, 0.05), 0.078, (1.0, 0.44, 0.04), (1.0, 0.80, 0.24), lid=(0.20, 0.03, 0.0), turn=a)
    p.blob("petal", 0.38, V(0, 0, -0.03), (1, 1, 0.50), amp=0.09, freq=2.2, ribs=9, rib=0.12, sub=3, tint=(0.62, 0.02, 0.01), tip=(1.0, 0.13, 0.04))
    for i in range(9):
        p.blob("petal", 0.030 + 0.020 * ((i * 0.618) % 1), polar(0.25 + 0.07 * ((i * 0.38) % 1), i * 2.4, 0.13), (1, 1, 0.8), amp=0.12, sub=1, tint=(1.0, 0.90, 0.64))
    maw(p, (0, 0, 0.14), 0.165, (1.0, 0.84, 0.58), throat=(1.0, 0.26, 0.34), teeth=9)
    shot("stamen_swamp", p)

    p = Part()                                                      # Reef Matron: arms of an anemone that swim by themselves and grasp
    p.blob("petal", 0.215, V(0, -0.24, 0.0), (0.95, 1.15, 0.70), amp=0.12, freq=2.2, sub=3, tint=(0.04, 0.10, 0.62), tip=(0.16, 0.46, 1.0))
    for i, (x, top) in enumerate(((-0.40, 0.30), (-0.20, 0.60), (0.0, 0.46), (0.22, 0.66), (0.40, 0.34))):
        q = [V(x * 0.36, -0.16, 0.0), V(x * 1.15, 0.04, 0.03 + 0.02 * (i % 2)), V(x * 1.25 + 0.05 * (-1) ** i, top * 0.62, 0.02), V(x * 0.75, top, 0.0)]
        p.tube("petal", q, [0.078, 0.070, 0.054, 0.034], n=8, steps=12, amp=0.06, tint=(0.08, 0.26, 0.92), tip=(1.0, 0.42, 0.84))
        path, s = spline(q, 16), 1 if x < 0.1 else -1
        for j in range(3):                                          # suckers
            p.blob("petal", 0.028, path[5 + 3 * j] + V(0, 0, 0.055), (1, 1, 0.6), amp=0, sub=1, tint=(0.90, 0.80, 1.0))
        hook(p, [q[3] - V(0, 0.03), q[3] + V(-s * 0.02, 0.07), q[3] + V(s * 0.03, 0.13), q[3] + V(s * 0.12, 0.13)], 0.040, (1.0, 0.44, 0.80), n=5, steps=6)
    for k in (-1, 1):
        glare(p, (k * 0.095, -0.21, 0.145), 0.070, (1.0, 0.36, 0.72), (1.0, 0.92, 0.98), turn=k * 0.4, frown=(0.05, 0.14, 0.70))
    for x in (-0.12, 0.0, 0.12):
        hook(p, [V(x * 0.6, -0.42), V(x * 1.2, -0.52), V(x, -0.62), V(x * 1.6, -0.74 + abs(x))], 0.045, (0.06, 0.16, 0.74), (0.50, 0.60, 1.0), n=5, steps=6)
    shot("stamen_water", p)

    p = Part()                                                      # Dune Matron: its white horns, turning round a mouth
    under(p, 0.30, (0.10, 0.02, 0.0))
    for i in range(5):
        a = TAU * i / 5
        q = [polar(0.12, a), polar(0.32, a + 0.18, 0.03), polar(0.54, a + 0.56, 0.02), polar(0.68 - 0.08 * (i % 2), a + 1.06, -0.02)]
        hook(p, [v - V(0, 0, 0.10) for v in q], 0.125, (0.10, 0.02, 0.0), (0.10, 0.02, 0.0), steps=7)
        hook(p, q, 0.090, (0.86, 0.56, 0.28), (1.0, 0.99, 0.94), n=7, steps=12)
        for j in (0.40, 0.50):
            c = polar(j, a + 0.18 + (j - 0.30) * 1.75, 0.03)
            hook(p, [c, c * 1.10, c * 1.18, polar(j * 1.32, a + 0.34 + (j - 0.30) * 1.75, 0)], 0.030, (0.95, 0.74, 0.46), n=5, steps=4)
    whorl(p, "petal", 8, 0.12, 0.15, 0.062, 0.05, 0.30, cup=0.3, ruffle=0.0, belly=0.5, vein=0.0, thick=0.03, tint=(0.95, 0.24, 0.01), tip=(1.0, 0.60, 0.10), nu=6, nv=4)
    maw(p, (0, 0, 0.12), 0.150, (0.95, 0.30, 0.03), throat=(1.0, 0.30, 0.44), teeth=8)
    shot("stamen_desert", p)

    p = Part()                                                      # Ridge Matron: leaves of snow, and two scythes of ice ahead
    for a, l in ((0.0, 0.52), (0.62, 0.50), (-0.62, 0.50), (1.2, 0.42), (-1.2, 0.42)):
        p.petal("petal", l, 0.135, V(0, -0.10, -0.06), (0, 0, PI + a), curl=0.0, cup=0.45, ruffle=0.04, belly=0.45, vein=0.03, thick=0.04, tint=(0.30, 0.52, 0.88), tip=(0.95, 0.99, 1.0), nu=9, nv=5, seed=a)
    p.blob("petal", 0.190, V(0, -0.06, 0.02), (1, 1.2, 0.75), amp=0.12, freq=2.6, sub=3, tint=(0.40, 0.62, 0.94), tip=(0.92, 0.98, 1.0))
    jaws(p, (0, 0.06, 0.04), 0.64, 0.31, 0.092, (0.24, 0.54, 0.95), (1.0, 1.0, 1.0), teeth=4)
    for k in (-1, 1):
        hook(p, [V(k * 0.12, -0.02), V(k * 0.36, 0.0, 0.03), V(k * 0.54, 0.08), V(k * 0.66, 0.26)], 0.050, (0.36, 0.64, 0.98), (1, 1, 1), n=4)
    glare(p, (0, 0.0, 0.165), 0.105, (0.14, 0.95, 0.86), (0.80, 1.0, 1.0), lid=(0.03, 0.12, 0.34))
    shot("stamen_mountain", p)

    p = Part()                                                      # Lantern Jaw: a small jaw, and all of it teeth
    under(p, 0.46, (0.04, 0.01, 0.13), (1, 1, 0.30))
    for i in range(9):
        a = TAU * i / 9
        hook(p, [polar(0.40, a, -0.04), polar(0.52, a + 0.05, 0.0), polar(0.60, a + 0.16, -0.02), polar(0.66 - 0.07 * (i % 2), a + 0.34, -0.04)], 0.072, (0.22, 0.08, 0.60), (0.66, 0.50, 1.0), n=5, steps=6)
    maw(p, (0, 0, 0.05), 0.375, (0.34, 0.14, 0.92), (0.46, 0.22, 1.0), throat=(1.0, 0.10, 0.50), teeth=15, bite=0.74, tooth=(0.80, 0.97, 1.0))
    for i in range(4):
        glare(p, polar(0.41, TAU * (i + 0.4) / 4, 0.12), 0.056, (1.0, 0.30, 0.44), (1.0, 0.86, 0.80), turn=TAU * (i + 0.4) / 4)
    shot("stamen_trench", p)

    p = Part()                                                      # Ember Matron: leaves that burn, and an eye in the crust
    under(p, 0.32, (0.10, 0.01, 0.0))
    for i in range(8):
        a, l = TAU * i / 8, (0.70, 0.54)[i % 2]
        hook(p, [polar(0.16, a, 0.0), polar(0.34, a + 0.05, 0.03), polar(0.50, a + 0.20, 0.0), polar(l, a + 0.42, -0.04)], 0.105, (0.62, 0.03, 0.0), (1.0, 0.70, 0.12), steps=9)
    p.blob("petal", 0.250, V(0, 0, 0.0), (1, 1, 0.6), amp=0.06, sub=2, tint=(1.0, 0.44, 0.04))
    for i in range(7):
        p.blob("petal", 0.085 + 0.014 * (i % 3), polar(0.215, TAU * (i + 0.5) / 7, 0.09), (1.15, 1.0, 0.9), amp=0.30, freq=3.6, sub=2, seed=i, tint=(0.080, 0.016, 0.012))
    glare(p, (0, 0, 0.16), 0.120, (1.0, 0.56, 0.05), (1.0, 0.95, 0.46), lid=(0.10, 0.015, 0.01))
    shot("stamen_lava", p)

    p = Part()                                                      # the buds of a guardian: one that opens, and looks, and has claws
    under(p, 0.30, (0.02, 0.06, 0.0), (1, 1.2, 0.4), (0, -0.04, -0.14))
    for a, l, w in ((2.2, 0.38, 0.12), (-2.2, 0.38, 0.12), (1.2, 0.46, 0.15), (-1.2, 0.46, 0.15), (0.42, 0.60, 0.16), (-0.42, 0.60, 0.16)):
        p.petal("petal", l, w, V(0.05 * (1 if a < 0 else -1), -0.12, -0.02), (0, 0, a), curl=0.05, cup=0.5, ruffle=0.04, belly=0.45, vein=0.04, thick=0.05, tint=(0.06, 0.26, 0.02), tip=(0.36, 0.72, 0.07), nu=10, nv=5, seed=a)
        d = Vector((-math.sin(a), math.cos(a), 0))
        s = V(-0.10 if a > 0 else 0.10, 0.06)
        q = V(0.05 * (1 if a < 0 else -1), -0.12) + d * l * 0.84
        hook(p, [q, q + d * 0.09 + V(0, 0, 0.03), q + d * 0.17 - s * 0.3, q + d * 0.22 - s], 0.038, (0.50, 0.85, 0.12), (1.0, 0.98, 0.70), n=5, steps=5)
    p.blob("petal", 0.200, V(0, -0.08, 0.05), (1, 1.05, 0.75), amp=0.16, freq=2.8, sub=3, tint=(0.44, 0.22, 0.03), tip=(0.72, 0.52, 0.08))
    glare(p, (0, -0.06, 0.200), 0.125, (1.0, 0.56, 0.05), (1.0, 0.95, 0.42), lid=(0.36, 0.04, 0.05))
    p.tube("petal", [V(0, -0.26), V(0.05, -0.40), V(-0.04, -0.52), V(0.05, -0.64)], [0.060, 0.045, 0.030, 0.006], n=6, steps=9, amp=0.1, tint=(0.24, 0.40, 0.05), tip=(0.70, 0.90, 0.22))
    shot("bud", p)

    # What is left are the bosses.
    p = Part()                                                      # Sunmaw: a small sunflower with its throat open
    under(p, 0.38, (0.10, 0.02, 0.0))
    for i in range(13):
        a, l = TAU * i / 13, (0.70, 0.56)[i % 2]
        p.petal("petal", l - 0.24, 0.090, polar(0.24, a, -0.02), (0, 0, a - PI / 2 + 0.22), curl=0.05, cup=0.4, ruffle=0.04, belly=0.42, vein=0.04, thick=0.04, tint=(0.80, 0.14, 0.01), tip=(1.0, 0.62, 0.05), nu=8, nv=4, seed=i)
    p.blob("petal", 0.300, V(0, 0, 0.0), (1, 1, 0.5), amp=0.12, freq=3.2, sub=3, tint=(0.05, 0.20, 0.02), tip=(0.18, 0.42, 0.04))
    for i in range(10):
        p.blob("petal", 0.026, polar(0.265, TAU * i / 10, 0.09), amp=0, sub=1, tint=(1.0, 0.80, 0.24))
    maw(p, (0, 0, 0.13), 0.190, (0.50, 0.32, 0.06), throat=(1.0, 0.08, 0.05), teeth=11, bite=0.68)
    shot("trap", p)

    p = Part()                                                      # Pale Cap: a pale thing with an eye among its gills, and threads that feel for you
    under(p, 0.40, (0.02, 0.03, 0.15), (1, 1, 0.3))
    for i in range(9):
        a = TAU * i / 9
        p.tube("petal", [polar(0.36, a, -0.04), polar(0.50, a + 0.12, 0.0), polar(0.60, a - 0.04, -0.02), polar(0.70 - 0.08 * (i % 2), a + 0.12, -0.04)], [0.050, 0.036, 0.024, 0.004], n=5, steps=9, amp=0.06, tint=(0.30, 0.44, 0.92), tip=(0.84, 0.92, 1.0))
    p.tube("petal", [polar(0.40 + 0.035 * math.sin((i % 14) * 2.4), TAU * i / 14, 0.0) for i in range(16)], [0.075] * 16, n=7, steps=40, amp=0.14, freq=2.6, tint=(0.34, 0.50, 1.0))
    for i in range(14):                                             # gills like blades
        a = TAU * i / 14
        hook(p, [polar(0.40, a, 0.03), polar(0.31, a + 0.10, 0.07), polar(0.24, a + 0.16, 0.06), polar(0.15, a + 0.20, 0.02)], 0.036, (0.42, 0.56, 1.0), (0.96, 0.98, 1.0), n=4, steps=5)
    glare(p, (0, 0, 0.10), 0.140, (0.66, 0.56, 1.0), (1.0, 0.94, 1.0), lid=(0.05, 0.05, 0.26))
    shot("gill", p)

    p = Part()                                                      # Drowned Lotus: a small lotus that swallows. Mostly rose, for nectar is blue
    under(p, 0.40, (0.0, 0.04, 0.10), (1, 1, 0.32))
    for i in range(7):
        a = TAU * i / 7
        p.petal("petal", 0.36, 0.125, polar(0.20, a, -0.03), (0, 0, a - PI / 2 + 0.15), curl=0.05, cup=0.4, ruffle=0.03, belly=0.45, vein=0.04, thick=0.04, tint=(0.05, 0.08, 0.50), tip=(0.26, 0.40, 1.0), nu=8, nv=5, seed=i)
        hook(p, [polar(0.46, a + 0.05, 0.02), polar(0.56, a + 0.08, 0.03), polar(0.63, a + 0.18, 0.0), polar(0.67, a + 0.36, -0.03)], 0.034, (0.36, 0.46, 1.0), (1.0, 0.90, 1.0), n=5, steps=5)
    for i in range(8):                                              # rose tongues, curled over the edge of the mouth
        a = TAU * (i + 0.5) / 8
        p.petal("petal", 0.27, 0.105, polar(0.17, a, 0.06), (0.25, 0, a - PI / 2), curl=0.0, cup=0.45, ruffle=0.03, belly=0.55, vein=0.03, thick=0.04, tint=(0.80, 0.03, 0.34), tip=(1.0, 0.44, 0.72), nu=8, nv=5, seed=i)
    maw(p, (0, 0, 0.15), 0.155, (1.0, 0.20, 0.54), throat=(1.0, 0.72, 0.30), teeth=9)
    shot("pearl", p)

    p = Part()                                                      # Old Bones: a piece of its spine that crawls on its ribs
    for i in range(6):
        y, k = 0.30 - 0.155 * i, 1.0 - 0.09 * i
        p.blob("petal", 0.105 * k, V(0.02 * (-1) ** i, y, 0.05), (1.15, 0.72, 0.85), amp=0.16, freq=3, seed=i, sub=2, tint=(0.95, 0.80, 0.54), tip=(1.0, 0.95, 0.80))
        if i:
            for s in (-1, 1):
                q = [V(s * 0.07 * k, y, 0.05), V(s * 0.30 * k, y + 0.02, 0.09), V(s * 0.43 * k, y + 0.13 * k, 0.04), V(s * 0.36 * k, y + 0.30 * k, -0.02)]
                hook(p, [v - V(0, 0, 0.08) for v in q], 0.070 * k, (0.12, 0.03, 0.0), (0.12, 0.03, 0.0), n=5, steps=6)
                hook(p, q, 0.046 * k, (0.90, 0.68, 0.40), (1.0, 0.98, 0.90), n=6, steps=8)
        p.blob("petal", 0.040, V(0, y - 0.078, 0.03), amp=0, sub=1, tint=(1.0, 0.06, 0.04))
    p.blob("petal", 0.135, V(0, 0.42, 0.05), (1.05, 1.0, 0.78), amp=0.12, freq=2.8, sub=2, tint=(1.0, 0.88, 0.64), tip=(1.0, 0.96, 0.84))
    for k in (-1, 1):
        glare(p, (k * 0.060, 0.40, 0.145), 0.040, (1.0, 0.12, 0.04), (1.0, 0.50, 0.12))
    jaws(p, (0, 0.48, 0.04), 0.26, 0.13, 0.042, (0.90, 0.70, 0.42), (1.0, 0.99, 0.94), teeth=2)
    hook(p, [V(0.02, -0.50, 0.04), V(0.0, -0.60, 0.05), V(0.05, -0.70, 0.03), V(0.16, -0.74)], 0.045, (0.90, 0.68, 0.40))
    shot("bone", p)

    p = Part()                                                      # the Overgrown Heart: a clot that beats, with vessels torn off all round
    under(p, 0.36, (0.10, 0.0, 0.0))
    for i in range(7):
        a, l = TAU * i / 7 + 0.2, (0.66, 0.50, 0.58)[i % 3]
        q = [polar(0.20, a, 0.0), polar(0.36, a + 0.14, 0.04), polar(0.48, a - 0.02, 0.0), polar(l, a + 0.20, -0.03)]
        p.tube("petal", q, [0.095, 0.070, 0.048, 0.036 if i % 2 else 0.004], n=7, steps=9, amp=0.12, freq=2.6, tint=(0.62, 0.01, 0.02), tip=(1.0, 0.20, 0.12))
        if i % 2:
            p.blob("petal", 0.026, q[3], amp=0, sub=1, tint=NIGHT)
    for x, y, r, s in ((-0.10, 0.09, 0.225, 1), (0.13, 0.07, 0.195, 2), (0.01, -0.13, 0.215, 3)):
        p.blob("petal", r, V(x, y, 0.02), (1, 1, 0.80), amp=0.18, freq=2.8, seed=s, sub=3, tint=(0.80, 0.02, 0.02), tip=(1.0, 0.13, 0.08))
    for a in (0.5, 1.9, 3.3, 4.4, 5.6):
        p.tube("petal", [polar(0.06, a, 0.21), polar(0.18, a + 0.35, 0.205), polar(0.30, a + 0.10, 0.12)], [0.020, 0.026, 0.008], n=5, steps=8, amp=0.3, tint=(0.24, 0.0, 0.05), tip=(1.0, 0.30, 0.20))
    maw(p, (0, 0.01, 0.17), 0.125, (1.0, 0.20, 0.16), throat=(1.0, 0.70, 0.20), teeth=8, squash=0.62)
    shot("clot", p)


def bits():
    """What flies off when something is struck or bursts. The game throws them by the hundred, so they are light: one part
    and one material each, about half a unit long. `BITS` in src/art.rs says what each is made of."""
    def leafy(name, length, width, tint, tip, curl=0.35, cup=0.35, **kw):
        p = Part()
        p.petal("petal", length, width, (0, -length / 2, -0.08), curl=curl, cup=cup, ruffle=0.05, waves=2, tint=tint, tip=tip, nu=9, nv=4, thick=0.03, **kw)
        export("bit_" + name, p)

    leafy("petal", 0.66, 0.24, MAGENTA, ROSE)
    leafy("sunpetal", 0.70, 0.20, RUST, GOLD, curl=0.20)
    leafy("bluepetal", 0.68, 0.23, (0.16, 0.36, 0.78), ICE)
    leafy("leaf", 0.66, 0.17, LEAF, LIME, curl=0.45, vein=0.05)
    leafy("ember", 0.60, 0.20, (0.30, 0.03, 0.02), (1.0, 0.34, 0.08), curl=0.55, cup=0.6)
    leafy("frost", 0.72, 0.15, (0.30, 0.55, 0.92), (0.88, 0.97, 1.0), curl=0.10)
    leafy("gill", 0.52, 0.26, DUSK, ICE, curl=0.15, cup=0.8, vein=0.07)

    p = Part()                                                      # a moth's wing, torn, with the eye still on it
    p.petal("petal", 0.86, 0.36, (0, -0.43, 0), cup=0.10, ruffle=0.06, belly=0.68, waves=3, tint=PLUM, tip=ROSE, vein=0.04, nu=10, nv=6)
    p.dish("petal", [(0.0, 0.06), (0.10, 0.06), (0.15, 0.03)], (0, 0.12, 0.03), n=12, tint=(0.12, 0.05, 0.14))
    p.blob("petal", 0.07, (0, 0.12, 0.08), (1, 1, 0.5), amp=0, sub=1, tint=GOLD)
    export("bit_wing", p)

    p = Part()                                                      # a wing of the ship: gold, with its rib
    p.petal("petal", 1.45, 0.46, (0, -0.72, 0), curl=0.04, cup=0.12, ruffle=0.03, belly=0.66, tint=GOLD, tip=(0.95, 0.96, 0.62), vein=0.05, nu=16, nv=7)
    p.tube("petal", [(0, -0.72, 0.04), (0.03, -0.1, 0.07), (0, 0.5, 0.05)], [0.085, 0.055, 0.02], n=6, steps=8, tint=(0.45, 0.28, 0.12))
    export("bit_samara", p)

    p = Part()                                                      # a spine
    p.tube("petal", [(0, -0.24, 0), (0.02, 0.0, 0.02), (-0.03, 0.30, 0)], [0.085, 0.055, 0.006], n=6, steps=6, tint=RUST, tip=CREAM)
    export("bit_spine", p)
    p = Part()                                                      # a seed
    p.blob("petal", 0.15, (0, 0, 0), (0.72, 1.35, 0.5), amp=0.05, sub=2, tint=(0.34, 0.16, 0.07), tip=(1.0, 0.84, 0.55))
    export("bit_pip", p)
    p = Part()                                                      # a seed on its parachute
    p.tube("petal", [(0, -0.34, 0), (0, -0.10, 0), (0, 0.10, 0)], [0.05, 0.022, 0.014], n=5, steps=5, tint=RUST, tip=CREAM)
    for i in range(7):
        a = TAU * i / 7
        d = Vector((math.cos(a), 0, math.sin(a))) * 0.24
        p.tube("petal", [(0, 0.08, 0), d * 0.6 + Vector((0, 0.22, 0)), d + Vector((0, 0.36, 0))], [0.012, 0.010, 0.004], n=4, steps=3, amp=0, tint=CREAM)
        p.blob("petal", 0.03, d + Vector((0, 0.36, 0)), amp=0, sub=1, tint=BONE)
    export("bit_tuft", p)

    p = Part()                                                      # a piece of a gourd's shell
    p.petal("chitin", 0.56, 0.32, (0, -0.28, -0.1), curl=-0.15, cup=0.55, ruffle=0.10, waves=3, belly=0.5, thick=0.08, vein=0.05, nu=8, nv=5)
    export("bit_rind", p)
    p = Part()                                                      # a splinter of wood
    p.tube("bark", [(0, -0.36, 0), (0.03, -0.05, 0.02), (-0.02, 0.38, 0)], [0.03, 0.075, 0.008], n=5, steps=5, amp=0.35, freq=3, tint=(1.5, 1.2, 0.8), tip=(2.2, 1.8, 1.2))
    export("bit_splinter", p)
    p = Part()                                                      # a forked twig
    p.tube("bark", [(0, -0.34, 0), (0.03, 0, 0.02), (0.14, 0.34, 0)], [0.06, 0.045, 0.012], n=5, steps=5, amp=0.2, tint=(1.4, 1.1, 0.8))
    p.tube("bark", [(0.02, -0.04, 0), (-0.10, 0.12, 0.03), (-0.17, 0.30, 0)], [0.04, 0.03, 0.008], n=5, steps=4, amp=0.2, tint=(1.4, 1.1, 0.8))
    export("bit_twig", p)

    p = Part()                                                      # a small toadstool
    p.tube("petal", [(0, -0.30, 0), (0.02, -0.1, 0), (0, 0.08, 0)], [0.075, 0.05, 0.06], n=6, steps=4, tint=BONE)
    p.blob("petal", 0.22, (0, 0.10, 0), (1.1, 0.75, 1.1), amp=0.05, sub=2, tint=(0.80, 0.30, 0.10), tip=(1.0, 0.36, 0.10))
    for x, z in ((0.09, 0.12), (-0.11, 0.08), (0.02, -0.14), (0.0, 0.17)):
        p.blob("petal", 0.04, (x, 0.22, z), amp=0, sub=1, tint=CREAM)
    export("bit_cap", p)
    p = Part()                                                      # a crumb of mushroom
    p.blob("pith", 0.19, (0, 0, 0), (1, 1.2, 0.8), amp=0.55, freq=2.4, sub=2, tint=(1.0, 0.86, 0.72))
    export("bit_crumb", p)

    p = Part()                                                      # a drop; the game picks what it is filled with
    p.blob("glow_teal", 0.15, (0, 0.06, 0), (0.9, 1.0, 0.9), amp=0.05, sub=2)
    p.tube("glow_teal", [(0, 0.02, 0), (0.01, -0.16, 0), (-0.01, -0.34, 0)], [0.115, 0.05, 0.008], n=6, steps=5, amp=0.05)
    export("bit_drop", p)
    p = Part()                                                      # a feeler of an anemone
    p.tube("petal", [(-0.05, -0.38, 0), (0.08, -0.12, 0.05), (-0.04, 0.14, 0.02), (0.10, 0.34, 0)], [0.075, 0.06, 0.045, 0.04], n=6, steps=9, tint=(0.24, 0.42, 0.86), tip=(0.88, 0.56, 0.95))
    p.blob("petal", 0.075, (0.10, 0.36, 0), amp=0.05, sub=1, tint=(1.0, 0.72, 0.95))
    export("bit_feeler", p)
    p = Part()                                                      # a broken branch of coral
    p.tube("pith", [(0, -0.30, 0), (0.02, 0, 0), (0.12, 0.28, 0)], [0.075, 0.06, 0.04], n=6, steps=4, amp=0.25, tint=(1.0, 0.50, 0.55), tip=(1.0, 0.80, 0.62))
    p.tube("pith", [(0.01, -0.06, 0), (-0.12, 0.08, 0.03), (-0.16, 0.24, 0)], [0.05, 0.045, 0.03], n=6, steps=3, amp=0.25, tint=(1.0, 0.50, 0.55), tip=(1.0, 0.80, 0.62))
    export("bit_coral", p)

    p = Part()                                                      # a finger bone
    p.tube("bone", [(0, -0.26, 0), (0.02, 0, 0), (0, 0.26, 0)], [0.075, 0.05, 0.075], n=6, steps=5, amp=0.12)
    for y in (-0.28, 0.28):
        for s in (-1, 1):
            p.blob("bone", 0.075, (s * 0.055, y, 0), amp=0.15, sub=1)
    export("bit_bone", p)
    p = Part()                                                      # a splinter of bone, sharp at both ends
    p.tube("bone", [(0.02, -0.36, 0), (0.0, -0.05, 0.03), (0.04, 0.36, 0)], [0.012, 0.085, 0.006], n=4, steps=4, amp=0.3, freq=3)
    export("bit_sliver", p)
    p = Part()                                                      # a curved tooth
    p.tube("bone", [(-0.08, -0.26, 0), (0.05, 0.0, 0), (0.0, 0.30, 0)], [0.10, 0.075, 0.006], n=7, steps=6, amp=0.06, tint=(1.0, 0.86, 0.66), tip=(1.1, 1.05, 0.95))
    export("bit_tooth", p)

    def crystal(name, mat, long, wide, sides, tint, tip, seed):
        """Faces that do not share corners, so that the light finds every edge."""
        rnd = random.Random(seed)
        ring = lambda y, k: [Vector((wide * k * rnd.uniform(0.8, 1.2) * math.cos(TAU * i / sides), y, wide * k * rnd.uniform(0.8, 1.2) * math.sin(TAU * i / sides))) for i in range(sides)]
        ends, low, high = (Vector((0, -long * 0.8, 0)), Vector((wide * 0.2, long, 0))), ring(-long * 0.35, 0.9), ring(long * 0.30, 0.8)
        verts, faces, cols = [], [], []
        for i in range(sides):
            j = (i + 1) % sides
            for f, c in (((ends[0], low[j], low[i]), 0.0), ((low[i], low[j], high[j], high[i]), 0.5), ((high[i], high[j], ends[1]), 1.0)):
                faces.append(tuple(range(len(verts), len(verts) + len(f))))
                verts += f
                cols += [lerp(tint, tip, c)] * len(f)
        p = Part()
        p.add(mat, verts, faces, cols)
        export("bit_" + name, p)

    crystal("ice", "snow", 0.36, 0.13, 6, (0.24, 0.52, 0.95), (0.86, 0.96, 1.0), 1)
    crystal("amber", "resin", 0.22, 0.17, 5, (0.9, 0.8, 0.6), (1.0, 1.0, 0.9), 2)
    crystal("flint", "rock", 0.20, 0.18, 5, (0.8, 0.8, 0.85), (1.1, 1.1, 1.15), 3)
    p = Part()                                                      # a lump of snow, one of sandstone, and one of crust that still glows
    p.blob("snow", 0.17, amp=0.35, freq=2.2, sub=2)
    export("bit_snow", p)
    p = Part()
    p.blob("sand", 0.18, (0, 0, 0), (1, 1.25, 0.8), amp=0.55, freq=2.0, sub=2, tint=(1.0, 0.72, 0.52))
    export("bit_clod", p)
    p = Part()
    p.blob("lava", 0.20, (0, 0, 0), (1, 1.2, 0.8), amp=0.55, freq=2.0, sub=2)
    export("bit_coal", p)
    p = Part()                                                      # a gob of flesh, and a piece of a vessel
    p.blob("flesh", 0.18, (0, 0, 0), (0.9, 1.35, 0.9), amp=0.50, freq=2.0, sub=2, tint=(1.0, 0.42, 0.40), tip=(0.8, 0.2, 0.24))
    export("bit_gob", p)
    p = Part()
    p.tube("flesh", [(-0.10, -0.34, 0), (0.08, -0.10, 0.04), (-0.05, 0.14, 0), (0.09, 0.34, 0)], [0.07, 0.085, 0.075, 0.05], n=6, steps=9, amp=0.12, tint=(0.95, 0.24, 0.22), tip=(0.6, 0.10, 0.14))
    export("bit_vessel", p)


def pickups():
    p = Part("pulse_1.2_drop")                                      # nectar bead in a leaf cup
    p.blob("glow_amber", 0.20, (0, 0, 0.08), amp=0.04, sub=3)
    whorl(p, "petal", 4, 0.08, 0.34, 0.12, -0.02, 0.35, tint=LEAF, tip=LIME, nu=10, nv=6)
    export("nectar", p)
    p = Part("pulse_0.9_drop")
    p.blob("glow_teal", 0.27, (0, 0, 0.12), amp=0.04, sub=3)
    whorl(p, "petal", 6, 0.12, 0.52, 0.18, -0.02, 0.35, tint=DUSK, tip=ICE, nu=12, nv=6)
    export("bignectar", p)
    p = Part("spin_0.12_pod")                                       # gift pod
    whorl(p, "petal", 5, 0.12, 0.74, 0.25, -0.10, 0.45, curl=0.25, tint=LEAF, tip=LIME)
    for i in range(3):
        a = TAU * i / 3
        p.tube("bark", [polar(0.40, a, 0.1), polar(0.52, a + 0.9, 0.18), polar(0.42, a + 1.9, 0.1)], [0.04, 0.05, 0.02], n=7, tint=(1.6, 1.4, 0.9))
    q = Part("pulse_1.5_seed")
    q.blob("glow_teal", 0.33, (0, 0, 0.18), amp=0.05, sub=3)
    export("capsule", p, q)
    p = Part("pulse_1.0_salve")                                     # salve: four-petalled amber
    whorl(p, "petal", 4, 0.06, 0.66, 0.26, 0.0, 0.25, tint=CREAM, tip=ROSE)
    p.blob("glow_amber", 0.24, (0, 0, 0.14), amp=0.05, sub=3)
    whorl(p, "petal", 4, 0.10, 0.80, 0.14, -0.08, 0.1, phase=0.5, tint=LEAF, tip=LIME)
    export("salve", p)


def slab(p, mat, seed, half=2.06, depth=1.5, amp=0.20, freq=0.55, n=26, **kw):
    """A rounded cushion that fills one 4x4 map cell and laps over its neighbours."""
    verts, cols, faces = [], [], []
    for i in range(n + 1):
        for j in range(n + 1):
            u, v = i / n * 2 - 1, j / n * 2 - 1
            edge = max(abs(u), abs(v))
            z = depth * (1 - edge ** 7) ** 0.55 - 0.55 * depth
            q = Vector((u * half, v * half, 0))
            wob = Vector((fbm(q, freq * 2, seed), fbm(q, freq * 2, seed + 4), 0)) * amp * 0.8
            z += amp * 2.2 * fbm(q, freq, seed + 8) * (1 - edge ** 4) + amp * 0.7 * fbm(q, freq * 3.2, seed + 2)
            verts.append(q + wob + Vector((0, 0, z)))
            cols.append(lerp(kw.get("tint", WHITE), kw.get("tip", WHITE), max(0, min(1, z / depth + 0.4))))
    m = n + 1
    for i in range(n):
        for j in range(n):
            a = i * m + j
            faces.append((a, a + m, a + m + 1, a + 1))
    rim = [i * m for i in range(m)] + [n * m + j for j in range(1, m)] + [i * m + n for i in range(n - 1, -1, -1)] + [j for j in range(n - 1, 0, -1)]
    k = len(verts)
    for r in rim:
        verts.append(verts[r] * 0.94 + Vector((0, 0, -2.6)))
        cols.append(tuple(c * 0.35 for c in cols[r]))
    for i in range(len(rim)):
        j = (i + 1) % len(rim)
        faces.append((rim[i], k + i, k + j, rim[j]))
    p.add(mat, verts, faces, cols)


def branching(p, mat, start, heading, length, r, depth, seed, rise=0.0, spread=(0.35, 0.85), **kw):
    """A tapering, forking root, vessel or coral."""
    g = random.Random(seed)
    pts, at, h = [Vector(start)], Vector(start), heading
    for _ in range(4):
        h += g.uniform(-0.4, 0.4)
        at = at + Vector((math.cos(h), math.sin(h), g.uniform(-0.1, 0.1) + rise)) * length / 4
        pts.append(at.copy())
    p.tube(mat, pts, [r, r * 0.85, r * 0.62], n=12 if r > 0.25 else 8, amp=0.18, seed=seed, **kw)
    if depth:
        for s in (-1, 1):
            branching(p, mat, at, h + s * g.uniform(*spread), length * g.uniform(0.62, 0.82), r * 0.62, depth - 1, seed * 2 + s + 7, rise, spread, **kw)


def mushroom(p, x, y, z, h, r, tilt, seed, tint, tip, stalk=BONE):
    p.tube("pith", [(x, y, z), (x, y, h)], [r * 0.32, r * 0.24], n=10, steps=6, tint=stalk)
    p.dish("pith", [(0.02, 0.30 * r), (0.45 * r, 0.26 * r), (0.85 * r, 0.06 * r), (r, -0.10 * r), (0.8 * r, -0.13 * r), (0.2 * r, -0.05 * r)],
           (x, y, h), tilt, n=36, amp=0.07, freq=2.5, seed=seed, tint=tint, tip=tip)


def pine(p, x, y, z, h, r, seed):
    """A snow-dusted conifer seen from above and a little to the side."""
    g = random.Random(seed)
    p.tube("bark", [(x, y, z), (x, y, z + h * 0.9)], [r * 0.12, r * 0.03], n=7, steps=5)
    for t in range(5):
        k = 1 - t / 5.6
        for i in range(8):
            a = TAU * i / 8 + t * 0.4 + g.uniform(-.1, .1)
            p.petal("petal", r * k, r * 0.20 * k + 0.04, (x, y, z + h * (0.18 + 0.17 * t)), (-0.42, 0, a), cup=-0.3, ruffle=0.03, vein=0.0,
                    tint=(0.06, 0.20, 0.15), tip=(0.62, 0.78, 0.80), nu=3, nv=2, thick=0.05, seed=i)


def walls():
    """Two 4x4 wall blocks per region."""
    for v in range(2):
        rnd = random.Random(70 + v)
        spot = lambda k=1.6: (rnd.uniform(-k, k), rnd.uniform(-k, k))

        p = Part()                                                  # jungle: roots, moss, epiphytes
        slab(p, "bark", v * 11 + 1, tint=(0.75, 0.75, 0.7), tip=(1.15, 1.1, 1.0))
        for i in range(6):
            y = -1.7 + i * 0.68
            pts = [(-2.3, y + rnd.uniform(-.4, .4), 0.45), (-0.9, y + rnd.uniform(-.8, .8), 1.05), (0.6, y + rnd.uniform(-.8, .8), 1.0), (2.3, y + rnd.uniform(-.4, .4), 0.4)]
            if (i + v) % 2:
                pts = [(a[1], a[0], a[2]) for a in pts]
            r = rnd.uniform(0.17, 0.34)
            p.tube("bark", pts, [r * 0.8, r, r * 0.9, r * 0.6], n=12, amp=0.22, seed=i + v * 9)
        for i in range(8):
            p.blob("moss", rnd.uniform(0.35, 0.72), (*spot(), 0.82), (1, 1, 0.42), amp=0.35, freq=2.4, seed=i, sub=3)
        for i in range(6):
            x, y = spot()
            for k in range(5):
                p.petal("petal", rnd.uniform(0.6, 1.1), 0.18, (x, y, 1.0), (0.55, 0, k * 1.3 + i), curl=-0.35, tint=LEAF, tip=LIME, nu=10, nv=6)
            if i % 2:
                whorl(p, "petal", 5, 0.03, 0.30, 0.12, 1.2 , 0.5, tint=MAGENTA, tip=GOLD, nu=8, nv=4) if i == 1 else p.blob("glow_teal", 0.055, (x, y, 1.25), amp=0, sub=1)
        export(f"wall_jungle_{v}", p)

        p = Part()                                                  # swamp: peat, rotten wood, toadstools
        slab(p, "moss", v * 13 + 3, amp=0.26, tint=(0.42, 0.36, 0.26), tip=(0.95, 1.0, 0.7))
        for i in range(3):
            a = rnd.uniform(0, TAU)
            p.tube("bark", [polar(2.4, a, 0.3), polar(0.9, a + 0.5, 1.0), polar(0.8, a + 2.4, 1.0), polar(2.4, a + 2.9, 0.3)], [0.30, 0.36, 0.30, 0.2], n=12, amp=0.3, tint=(0.55, 0.55, 0.45))
        for i in range(10):
            r = rnd.uniform(0.24, 0.72)
            mushroom(p, *spot(1.5), 0.2, rnd.uniform(0.85, 1.3), r, (rnd.uniform(-.4, .4), rnd.uniform(-.4, .4), 0), i, *(((0.62, 0.16, 0.08), (0.95, 0.52, 0.22)) if i % 3 else ((0.70, 0.66, 0.42), CREAM)))
        for i in range(6):
            p.blob("glow_teal", rnd.uniform(0.04, 0.09), (*spot(), 1.15), amp=0, sub=1)
        export(f"wall_swamp_{v}", p)

        p = Part()                                                  # water: living reef
        slab(p, "rock", v * 19 + 2, amp=0.28, tint=(0.35, 0.55, 0.58), tip=(0.95, 0.90, 0.85))
        for i in range(5):
            branching(p, "pith", (*spot(1.2), 0.7), rnd.uniform(0, TAU), 0.75, 0.12, 2, 300 + i + v * 31, 0.55, (0.5, 1.1), tint=(ROSE, (1.0, 0.55, 0.20), (0.62, 0.35, 0.85))[i % 3], tip=CREAM)
        for i in range(4):
            p.blob("pith", rnd.uniform(0.40, 0.70), (*spot(1.4), 0.85), (1, 1, 0.6), amp=0.16, freq=5, ribs=0, seed=i, tint=((0.95, 0.72, 0.30), (0.45, 0.85, 0.65))[i % 2])
        for i in range(5):
            x, y = spot()
            for k in range(11):                                     # soft waving polyps
                a = k * 2.4
                p.tube("petal", [(x, y, 0.8), (x + 0.16 * math.cos(a), y + 0.16 * math.sin(a), 1.1), (x + 0.34 * math.cos(a + 0.4), y + 0.34 * math.sin(a + 0.4), 1.30)], [0.05, 0.045, 0.03], n=6, steps=6, tint=(0.25, 0.60, 0.55), tip=(0.95, 0.75, 0.85))
        export(f"wall_water_{v}", p)

        p = Part()                                                  # desert: sandstone with fossils and cacti
        slab(p, "sand", v * 23 + 4, amp=0.22, tint=(0.70, 0.52, 0.45), tip=(1.0, 0.95, 0.9))
        for i in range(4):
            p.blob("sand", rnd.uniform(0.7, 1.1), (*spot(1.3), 0.6), (1.3, 0.8, 0.5), amp=0.25, freq=1.4, seed=i + v, tint=(0.85, 0.55, 0.42), tip=(1, 0.85, 0.7))
        y0 = -1.0 + 1.2 * v
        for i in range(6):
            p.tube("bone", [(-1.5 + i * 0.5, y0, 0.95), (-1.42 + i * 0.5, y0 + 0.55, 1.22), (-1.5 + i * 0.5, y0 + 1.15, 0.85)], [0.07, 0.06, 0.03], n=8)
        p.tube("bone", [(-1.8, y0, 0.95), (0, y0 - 0.1, 1.08), (1.4, y0 + 0.1, 0.9)], [0.12, 0.14, 0.08], n=10, amp=0.4)
        for i in range(3):
            x, y = spot(1.3)
            p.blob("moss", 0.42, (x, y, 1.15), (0.85, 0.85, 1.15), amp=0.04, ribs=0, tint=(0.9, 1.0, 0.8))
            spines(p, "bone", 40, 0.40, 0.13, 0.018, (x, y, 1.15))
            whorl_at = [(x + 0.1 * math.cos(k), y + 0.1 * math.sin(k)) for k in range(6)]
            for k, (qx, qy) in enumerate(whorl_at):
                p.petal("petal", 0.24, 0.08, (qx, qy, 1.58), (0.6, 0, k), tint=MAGENTA, tip=ROSE, nu=6, nv=4)
        export(f"wall_desert_{v}", p)

        p = Part()                                                  # and what else is in that stone: a skull or spiral shells
        slab(p, "sand", v * 37 + 9, amp=0.24, tint=(0.70, 0.50, 0.42), tip=(1.0, 0.93, 0.86))
        for i in range(5):
            p.blob("sand", rnd.uniform(0.5, 0.9), (*spot(1.5), 0.6), (1.2, 0.9, 0.5), amp=0.25, freq=1.6, seed=i + v * 5, tint=(0.80, 0.52, 0.40), tip=(1, 0.85, 0.7))
        if v == 0:
            skull(p, Vector((-0.1, -0.35, 1.0)), 0.52, 0.5, tint=(0.95, 0.86, 0.72), tip=(1, 0.95, 0.86))
            for i in range(5):
                p.blob("bone", 0.20 - 0.015 * i, (1.05 + 0.22 * i, -1.25 + 0.42 * i, 1.0), (1.3, 0.8, 0.9), amp=0.2, sub=2, seed=i, rot=(0, 0, -0.5))
        else:
            shell(p, (-0.3, 0.1, 0.95), 1.0)
            shell(p, (1.2, -1.2, 0.95), 0.5, 2.0)
            for i in range(3):
                p.blob("bone", 0.30, (-1.35 + 0.42 * i, -1.35 + 0.2 * (i % 2), 0.95), (0.8, 1.1, 0.8), amp=0.04, sub=3, seed=i, tint=(0.9, 0.8, 0.66), tip=(1, 0.95, 0.84))
        export(f"wall_desert_{v + 2}", p)

        p = Part()                                                  # mountains: crag, snow, pines
        slab(p, "snow", v * 29 + 6, amp=0.30, freq=0.7, tint=(0.52, 0.64, 0.82), tip=(1.0, 1.0, 1.0))
        for i in range(6):
            x, y = spot(1.4)
            r = rnd.uniform(0.45, 0.85)
            p.blob("rock", r, (x, y, 0.80), (1, 0.85, 0.9), amp=0.42, freq=1.5, seed=i + v * 7, tint=(0.62, 0.60, 0.66))
            p.blob("snow", r * 0.72, (x - 0.08, y + 0.14, 0.82 + r * 0.38), (1, 0.8, 0.6), amp=0.30, freq=1.5, seed=i + v * 7)
        for i in range(4):
            pine(p, *spot(1.5), 0.7, rnd.uniform(0.9, 1.3), rnd.uniform(0.5, 0.75), i + v * 5)
        export(f"wall_mountain_{v}", p)

        p = Part()                                                  # lava field: basalt split by fire and vessels
        slab(p, "lava", v * 31 + 7, amp=0.24, freq=0.7)
        for i in range(8):
            p.blob("rock", rnd.uniform(0.40, 0.95), (*spot(1.5), 0.72), (1.1, 0.95, 0.65), amp=0.34, freq=1.8, seed=i + v * 3, sub=3, tint=(0.20, 0.17, 0.18), tip=(0.36, 0.30, 0.30))
        for i in range(4):
            a, r = rnd.uniform(0, TAU), rnd.uniform(0.08, 0.17)
            p.tube("flesh", [polar(2.3, a, 0.4), polar(1.2, a + 0.4, 1.1), polar(0.5, a + 1.2, 1.25), polar(1.4, a + 2.4, 1.1), polar(2.3, a + 2.8, 0.35)], [r, r * 1.1, r, r * 0.8], n=9, amp=0.2, seed=i, tint=(0.62, 0.22, 0.26))
        for i in range(4):
            nectary(p, rnd.uniform(0.09, 0.17), (*spot(1.4), 1.12), "glow_ruby" if i % 2 else "glow_amber")
        export(f"wall_lava_{v}", p)


class Sheet:
    """Landscape strip that tiles in Y.

    `height(q, x)` shapes it, `field(z, slope, n)` picks the first material where
    positive and the second where negative, and `tint(z)` colours it. The border
    between the materials is cut along field = 0, so it is a smooth line."""
    W, H, NX, NY = 96.0, 32.0, 216, 72

    def __init__(self, name, mats, height, field, tint):
        self.name, self.mats, self.height, self.field, self.tint = name, mats, height, field, tint

    def z(self, x, y):
        a = TAU * y / self.H
        # Walking a circle in noise space makes the strip repeat without a seam.
        return self.height(Vector((x * 0.16, 0.815 * math.cos(a), 0.815 * math.sin(a))), x)

    def normal(self, x, y, e=0.12):
        return Vector((self.z(x - e, y) - self.z(x + e, y), self.z(x, y - e) - self.z(x, y + e), 2 * e)).normalized()

    def shade(self, o):
        """Light falls on it as on the exact shape, however few triangles are left, and does not break where two strips join."""
        o.data.normals_split_custom_set_from_vertices([self.normal(v.co.x, v.co.y) for v in o.data.vertices])

    def build(self):
        verts, cols, faces, slots, cut = [], [], [], [], {}

        def vertex(x, y):
            z, n = self.z(x, y), self.normal(x, y)
            verts.append(Vector((x, y, z)))
            shade = 0.62 + 0.38 * n.z ** 2
            cols.append(tuple(min(1.0, c * shade) for c in self.tint(z)) + (1.0,))
            a = TAU * y / self.H
            return self.field(z, n.z, noise.noise(Vector((x * 0.6, 3.05 * math.cos(a), 3.05 * math.sin(a)))))

        f = [vertex(-self.W / 2 + self.W * i / self.NX, -self.H / 2 + self.H * j / self.NY) for j in range(self.NY + 1) for i in range(self.NX + 1)]

        def crossing(a, b):
            k = (min(a, b), max(a, b))
            if k not in cut:
                u = f[a] / (f[a] - f[b])
                cut[k] = len(verts)
                verts.append(verts[a].lerp(verts[b], u))
                cols.append(tuple(p + (q - p) * u for p, q in zip(cols[a], cols[b])))
            return cut[k]
        for j in range(self.NY):
            for i in range(self.NX):
                a = j * (self.NX + 1) + i
                for tri in ((a, a + 1, a + self.NX + 2), (a, a + self.NX + 2, a + self.NX + 1)):
                    for slot, sign in ((0, 1), (1, -1)):
                        poly = []
                        for k in range(3):
                            p, q = tri[k], tri[(k + 1) % 3]
                            if f[p] * sign >= 0:
                                poly.append(p)
                            if f[p] * f[q] < 0:
                                poly.append(crossing(p, q))
                        if len(poly) > 2:
                            faces.append(poly)
                            slots.append(slot)
        me = bpy.data.meshes.new(self.name)
        me.from_pydata(verts, [], faces)
        for m in self.mats:
            me.materials.append(material(m))
        me.polygons.foreach_set("material_index", slots)
        me.polygons.foreach_set("use_smooth", [True] * len(faces))
        uv, col = me.uv_layers.new(name="uv"), me.color_attributes.new("tint", "FLOAT_COLOR", "CORNER")
        for l in me.loops:
            v = verts[l.vertex_index]
            uv.data[l.index].uv = (v.x / 8, v.y / 8)
            col.data[l.index].color = cols[l.vertex_index]
        me.color_attributes.active_color_index = me.color_attributes.render_color_index = 0
        o = bpy.data.objects.new(self.name, me)
        bpy.context.scene.collection.objects.link(o)
        return o


def ridge(q, f, s=0.0):
    return 1 - abs(fbm(q, f, s)) * 2


def landscapes():
    def ramp2(lo, hi, a, b):
        return lambda z: lerp(lo, hi, max(0.0, min(1.0, (z - a) / (b - a))))

    def land(name, *args):
        export(f"land_{name}", Sheet(name, *args))
    # Height zero is the liquid level in regions that have one.
    land("jungle", ("moss", "bark"), lambda q, x: 1.7 * fbm(q, 1.0, 3) + 0.9 * ridge(q, 1.9, 5) + 0.4 * fbm(q, 5, 1),
         lambda z, s, n: z + 0.5 + 0.9 * n, ramp2((0.60, 0.62, 0.45), (1.0, 1.0, 0.80), -1.8, 1.8))
    land("swamp", ("moss", "bark"), lambda q, x: 1.35 * fbm(q, 1.5, 7) + 0.40 * fbm(q, 5, 2) - 0.10,
         lambda z, s, n: z - 0.15 + 0.6 * n, ramp2((0.26, 0.24, 0.16), (0.85, 0.80, 0.55), -0.8, 1.3))
    land("water", ("rock", "sand"), lambda q, x: 1.8 * fbm(q, 1.2, 11) + 0.4 * fbm(q, 5, 2) - 1.9,
         lambda z, s, n: z + 1.0 + 0.8 * n, ramp2((0.45, 0.80, 0.82), (1.05, 1.0, 0.85), -4.0, 0.2))
    land("desert", ("sand", "rock"), lambda q, x: 2.0 * abs(fbm(q, 0.8, 13)) ** 0.8 + 1.0 * ridge(q, 0.7, 4) + 0.10 * fbm(q, 6, 2),
         lambda z, s, n: s - 0.52 + 0.1 * n, ramp2((0.62, 0.42, 0.36), (1.0, 0.95, 0.88), -0.6, 2.4))
    land("mountain", ("snow", "rock"), lambda q, x: 7.5 * max(0, ridge(q, 1.0, 17)) ** 1.6 + 1.6 * fbm(q, 2.4, 3) + 0.5 * fbm(q, 7, 5) - 1.0,
         lambda z, s, n: min(z + 0.9 + 1.6 * n, (s - 0.34) * 6), ramp2((0.62, 0.72, 0.80), (1.0, 1.0, 1.0), -1.5, 4.0))
    land("lava", ("rock", "lava"), lambda q, x: 1.9 * fbm(q, 1.5, 19) + 0.8 * ridge(q, 2.6, 5) + 0.35 * fbm(q, 7, 5) + 0.55,
         lambda z, s, n: z + 0.1 + 0.3 * n, ramp2((0.16, 0.11, 0.11), (0.42, 0.35, 0.35), -0.5, 1.8))


OLD = (0.60, 0.50, 0.40)


def backbone(p, spine, count, radii, spikes, cage=None, reach=3.6, drop=3.2, every=2):
    """Vertebrae along a spline. `cage` is the stretch that carries ribs, `reach` how far they arch out."""
    path = spline(spine, count)
    for i, q in enumerate(path):
        u = i / count
        r = ramp(radii, u)
        d = (path[min(i + 1, count)] - path[max(i - 1, 0)]).normalized()
        n = Vector((-d.y, d.x, 0)).normalized()
        p.blob("bone", r, q, (1.0, 0.72, 0.9), amp=0.16, freq=2, seed=i, sub=2, rot=(0, 0, math.atan2(d.y, d.x) - PI / 2), tint=OLD, tip=OLD)
        tall = r * ramp(spikes, u)
        p.tube("bone", [q + Vector((0, 0, r * 0.5)), q + Vector((0, 0, r * 0.6 + tall)) - d * 0.12], [r * 0.32, r * 0.20], n=7, steps=4, seed=i, tint=OLD, tip=OLD)
        if r > 0.2:
            for s in (-1, 1):
                p.tube("bone", [q, q + n * s * r * 1.75 + Vector((0, 0, 0.1))], [r * 0.30, r * 0.16], n=6, steps=4, seed=i, tint=OLD, tip=OLD)
        if cage and cage[0] < u < cage[1] and i % every == 0:       # ribs arching over the dunes
            k = math.sin(PI * (u - cage[0] + 0.03) / (cage[1] - cage[0] + 0.06))
            w, z = reach / 3.5 * k, drop / 3.2
            for s in (-1, 1):
                broken = (i * 7 + s) % 11 == 0
                rib = [q + Vector((0, 0, 0.1)), q + n * s * 1.9 * w + Vector((0, 0, 0.75 * k)), q + n * s * 3.5 * w - d * 0.5 + Vector((0, 0, -0.1)), q + n * s * 3.7 * w - d * 1.1 + Vector((0, 0, -1.9 * z)), q + n * s * 2.6 * w - d * 1.5 + Vector((0, 0, -drop))]
                p.tube("bone", rib[:3] if broken else rib, [0.20, 0.24, 0.20, 0.10], n=9, amp=0.14, seed=i + s, tint=OLD, tip=OLD)
    return path


def limb(p, joints, radii, toes=3, toe=1.7, way=None, spread=0.45):
    """Long bones with knobbly joints, ending in splayed toes that point `way`."""
    q = [Vector(j) for j in joints]
    for a, b, r in zip(q, q[1:], radii):
        p.tube("bone", [a, a.lerp(b, 0.5) + Vector((0.12, 0, 0.12)), b], [r * 1.25, r * 0.8, r * 1.2], n=11, amp=0.12, tint=OLD, tip=OLD)
        p.blob("bone", r * 1.45, b, amp=0.22, sub=2, tint=OLD, tip=OLD)
    way = math.atan2(*reversed((q[-1] - q[-2]).to_2d())) if way is None else way
    r = radii[-1]
    for k in range(toes):
        a = way + (k - (toes - 1) / 2) * spread
        p.tube("bone", [q[-1], q[-1] + polar(toe * 0.55, a, 0.15), q[-1] + polar(toe, a, -0.25)], [r * 0.85, r * 0.7, r * 0.15], n=8, tint=OLD, tip=OLD)


def frill_skull(p, at, k, turn, **kw):
    """A horned head with a bony shield behind it, pointing along +Y."""
    m = Matrix.Translation(at) @ Matrix.Rotation(turn, 4, "Z") @ Matrix.Scale(k, 4)
    P = lambda x, y, z: tuple(m @ Vector((x, y, z)))
    shield = Part("tmp")                                            # ruffled shield, scalloped at the rim
    n = 60
    verts, faces, cols = [], [], []
    for f in (0.12, 0.4, 0.7, 0.92, 1.0):
        for i in range(n + 1):
            a = PI * (0.92 + 1.16 * i / n)
            r = 3.3 * f * (1 + 0.07 * f * math.cos(i / n * 22 * PI))
            verts.append(Vector(P(r * math.cos(a) * 1.06, -0.5 + r * math.sin(a) * 0.95, 0.5 + 0.75 * f + 0.16 * math.sin(i * 0.9) * f)))
            cols.append(tuple(c * (0.86 + 0.24 * f) for c in OLD))
    for j in range(4):
        for i in range(n):
            a = j * (n + 1) + i
            faces.append((a, a + 1, a + n + 2, a + n + 1))
    low = len(verts)
    verts += [v - Vector((0, 0, 0.22 * k)) for v in verts]
    faces += [tuple(x + low for x in reversed(f)) for f in faces]
    rim = [4 * (n + 1) + i for i in range(n + 1)]
    faces += [(x, y, y + low, x + low) for x, y in zip(rim, rim[1:])]
    shield.bm.free()
    p.add("bone", verts, faces, cols + cols)
    p.mass("bone", [(*P(0, 0, 0.2), 1.35 * k), (*P(-0.75, -0.3, 0), 0.8 * k), (*P(0.75, -0.3, 0), 0.8 * k),
                    ([P(0, 0.6, 0.35), P(0, 1.9, 0.2), P(0, 2.9, -0.15)], [1.05 * k, 0.72 * k, 0.28 * k])], voxel=0.10 * k, amp=0.07 * k, freq=1.6 / k, smooth=5, **kw)
    for s in (-1, 1):
        p.blob("chitin", 0.34 * k, P(s * 0.92, 0.55, 0.62), (0.9, 1.1, 0.6), amp=0.1, sub=3, tint=(0.05, 0.04, 0.05))
        p.tube("bone", [P(s * 0.78, 0.1, 0.9), P(s * 1.25, 1.3, 1.65), P(s * 1.15, 3.2, 1.9)], [0.40 * k, 0.28 * k, 0.03 * k], n=12, amp=0.12, tint=OLD, tip=BONE)
    p.tube("bone", [P(0, 1.9, 0.7), P(0, 2.2, 1.15), P(0, 2.7, 1.45)], [0.30 * k, 0.18 * k, 0.03 * k], n=10, amp=0.12, tint=OLD, tip=BONE)


def crest_skull(p, at, k, turn, **kw):
    """A flyer's head: toothless spear of a beak, with a long crest behind."""
    m = Matrix.Translation(at) @ Matrix.Rotation(turn, 4, "Z") @ Matrix.Scale(k, 4)
    P = lambda x, y, z: tuple(m @ Vector((x, y, z)))
    p.mass("bone", [(*P(0, 0, 0.1), 0.75 * k), ([P(0, 0.3, 0.15), P(0, 2.2, 0.1), P(0, 4.6, -0.1)], [0.62 * k, 0.36 * k, 0.07 * k]),
                    ([P(0, -0.2, 0.3), P(0.25, -1.8, 0.55), P(0.75, -3.6, 0.5)], [0.52 * k, 0.40 * k, 0.09 * k])], voxel=0.08 * k, amp=0.05 * k, freq=1.6 / k, smooth=4, **kw)
    for s in (-1, 1):
        p.blob("chitin", 0.27 * k, P(s * 0.46, 0.15, 0.45), (0.9, 1.2, 0.6), amp=0.1, sub=3, tint=(0.05, 0.04, 0.05))
        p.blob("chitin", 0.14 * k, P(s * 0.26, 1.35, 0.36), (0.7, 2.6, 0.5), amp=0.1, sub=2, tint=(0.05, 0.04, 0.05))


def skeletons():
    """What the desert wind uncovers. Every creature is half sunk in the sand and lies in a pose of its own."""
    p = Part()                                                      # the hunter: 34 units nose to tail
    backbone(p, [(0.5, 10.5, 1.1), (-0.6, 8.0, 1.8), (0.2, 5.0, 2.3), (0.8, 1.5, 2.4), (0.2, -2.0, 1.9), (-1.2, -6.0, 1.2), (-0.6, -10.5, 0.7), (1.8, -14.5, 0.3), (4.8, -17.0, -0.1)], 58,
             [0.34, 0.52, 0.62, 0.60, 0.46, 0.30, 0.18, 0.07], [1.3, 2.0, 2.3, 1.6, 0.8, 0.3], (0.16, 0.52))
    for s in (-1, 1):
        hip = Vector((0.5 + s * 0.9, -1.6, 1.6))
        p.blob("bone", 0.95, hip, (0.75, 1.5, 0.5), amp=0.3, freq=1.5, seed=s, tint=OLD, tip=OLD)
        limb(p, [hip, hip + Vector((s * 3.0, 2.2, -0.5)), hip + Vector((s * 4.6, -1.4, -1.0)), hip + Vector((s * 5.6, 0.6, -1.5))], [0.36, 0.27, 0.20], way=PI / 2 - s * 0.35)
        arm = Vector((-0.2 + s * 1.5, 7.0, 1.5))
        limb(p, [arm, arm + Vector((s * 1.1, 0.2, -0.3)), arm + Vector((s * 1.3, 1.3, -0.6))], [0.15, 0.11], 2, 0.6)
    skull(p, Vector((0.8, 12.5, 1.2)), 0.86, -0.25, tint=OLD, tip=OLD)
    export("bones_hunter", p)

    p = Part()                                                      # the long neck: its neck curls back over the dunes
    backbone(p, [(-9.6, 9.6, 0.2), (-9.4, 13.6, 0.9), (-5.6, 16.0, 1.4), (-1.6, 13.6, 1.8), (-0.2, 9.6, 2.2), (0.2, 5.0, 2.9), (0.0, 0.0, 3.0), (0.4, -4.5, 2.2), (2.6, -9.0, 1.2), (7.0, -12.0, 0.6), (12.0, -11.4, 0.2), (15.4, -8.0, -0.2)], 84,
             [0.24, 0.32, 0.40, 0.50, 0.66, 0.84, 0.86, 0.62, 0.38, 0.22, 0.13, 0.05], [0.6, 0.7, 0.9, 1.3, 1.6, 1.5, 1.0, 0.6, 0.3], (0.42, 0.62), 5.0, 4.2)
    for s in (-1, 1):
        for y, k in ((6.4, 0.9), (-3.2, 1.05)):
            hip = Vector((s * 1.3, y, 2.0))
            p.blob("bone", 1.15 * k, hip, (0.8, 1.4, 0.5), amp=0.3, freq=1.5, seed=s + y, tint=OLD, tip=OLD)
            limb(p, [hip, hip + Vector((s * 3.6 * k, 0.6, -0.4)), hip + Vector((s * 6.4 * k, -0.9 * k, -1.2))], [0.52 * k, 0.40 * k], 5, 1.1, way=PI / 2 - s * 1.2, spread=0.4)
    skull(p, Vector((-9.8, 7.8, 0.3)), 0.52, PI - 0.15, tint=OLD, tip=OLD)
    export("bones_longneck", p)

    p = Part()                                                      # the horned one: short, broad and all shield
    backbone(p, [(0.0, 5.4, 1.7), (0.3, 3.0, 2.3), (0.3, 0.0, 2.6), (-0.1, -3.2, 2.2), (-1.0, -6.4, 1.3), (-3.2, -9.0, 0.5), (-6.0, -9.8, 0.0)], 34,
             [0.52, 0.66, 0.72, 0.58, 0.36, 0.20, 0.07], [1.4, 1.9, 1.8, 1.0, 0.4], (0.10, 0.56), 4.6, 3.8)
    for s in (-1, 1):
        for y, k, w in ((3.0, 0.85, 0.5), (-3.0, 1.0, 1.0)):
            hip = Vector((s * 1.2, y, 1.8))
            p.blob("bone", 1.0 * k, hip, (0.8, 1.4, 0.5), amp=0.3, freq=1.5, seed=s + y, tint=OLD, tip=OLD)
            limb(p, [hip, hip + Vector((s * 3.0 * k, 1.5 * w, -0.4)), hip + Vector((s * 4.8 * k, -0.9 * w, -1.1))], [0.46 * k, 0.34 * k], 4, 1.2, way=PI / 2 - s * 0.9, spread=0.42)
    frill_skull(p, Vector((-0.2, 8.6, 1.5)), 1.25, 0.18, tint=OLD, tip=OLD)
    export("bones_horned", p)

    p = Part()                                                      # the plated one: fallen on its side, its fan of plates spread out
    spine = [(3.2, 9.6, 0.4), (0.8, 8.4, 0.9), (-1.6, 5.6, 1.3), (-2.8, 1.8, 1.5), (-2.4, -2.4, 1.4), (-0.6, -6.2, 1.0), (2.6, -9.0, 0.6), (6.6, -10.2, 0.2)]
    path = backbone(p, spine, 46, [0.26, 0.40, 0.56, 0.62, 0.54, 0.36, 0.22, 0.09], [0.4, 0.5, 0.5, 0.3])
    for i in range(3, 41, 3):
        d = (path[i + 1] - path[i - 1]).normalized()
        out = math.atan2(-d.x, d.y)                                 # away from the belly
        k = math.sin(PI * (i + 1) / 46) ** 0.8
        p.petal("bone", 1.0 + 3.0 * k, 0.45 + 0.95 * k, path[i] + polar(0.4, out, 0.1), (0.10, 0, out - PI / 2), curl=-0.06, cup=0.05, ruffle=0.04, belly=0.42, thick=0.16, vein=0.10, nu=16, nv=8, seed=i, tint=OLD, tip=tuple(c * 1.2 for c in OLD))
        if 8 < i < 30:
            for e in (0, 1):
                q = path[i + e]
                b = 3.9 * math.sin(PI * (i - 5) / 28)
                p.tube("bone", [q, q + polar(b * 0.55, out + PI + 0.12, 0.65), q + polar(b, out + PI + 0.35, 0.25), q + polar(b * 1.12, out + PI + 0.6, -0.9)], [0.18, 0.21, 0.17, 0.08], n=8, amp=0.14, seed=i + e, tint=OLD, tip=OLD)
    for i, a in ((44, 0.9), (44, -0.7), (41, 1.1), (41, -0.9)):     # spikes at the end of the tail
        p.tube("bone", [path[i], path[i] + polar(1.3, a - 0.2, 0.4), path[i] + polar(2.7, a, 0.5)], [0.24, 0.17, 0.02], n=9, tint=OLD, tip=BONE)
    for y, k in ((4.4, 0.8), (-3.4, 1.15)):
        hip = Vector((-1.2 if y > 0 else -0.8, y, 0.9))
        for e in (0, 1):
            limb(p, [hip, hip + Vector((2.8 * k, 1.0 - 1.9 * e, 0.3)), hip + Vector((5.2 * k, 0.2 - 2.2 * e, -0.5))], [0.42 * k, 0.32 * k], 3, 1.0)
    skull(p, Vector((4.9, 9.3, 0.4)), 0.46, -1.75, tint=OLD, tip=OLD)
    export("bones_plated", p)

    p = Part()                                                      # the flyer: 30 units from wing to wing
    backbone(p, [(0.4, 5.2, 0.9), (0.0, 3.4, 1.3), (0.0, 1.0, 1.5), (0.0, -1.6, 1.1), (0.3, -3.6, 0.5)], 20, [0.26, 0.40, 0.46, 0.34, 0.12], [0.8, 1.0, 0.6], (0.22, 0.72), 1.9, 1.5, 1)
    for s in (-1, 1):
        limb(p, [(s * 0.7, 2.2, 1.2), (s * 3.9, 3.9, 1.2), (s * 7.2, 1.6, 1.0), (s * 8.4, 2.4, 0.9)], [0.34, 0.28, 0.24], 3, 0.9, way=PI / 2 - s * 0.1)
        finger = [(s * 8.4, 2.4, 0.9), (s * 11.4, 1.5, 0.7), (s * 13.8, -1.4, 0.4), (s * 15.0, -5.2, 0.0)]
        p.tube("bone", finger, [0.24, 0.19, 0.14, 0.03], n=10, amp=0.1, tint=OLD, tip=OLD)
        for q in finger[1:3]:
            p.blob("bone", 0.29, q, amp=0.2, sub=2, tint=OLD, tip=OLD)
        for i in range(7):                                          # what is left of the skin
            u = i / 6
            a = Vector((s * (2.4 + 11.2 * u), 2.9 - 3.4 * u ** 2, 0.75 - 0.5 * u))
            b = Vector((s * (1.0 + 9.6 * u), -3.6 - 0.4 * math.sin(PI * u), -0.5))
            p.petal("petal", (b - a).length * (0.86 if i % 2 else 0.64), 0.95, a, (-0.10, 0, math.atan2((b - a).y, (b - a).x) - PI / 2), cup=0.1, ruffle=0.14, thick=0.03, vein=0.08, nu=14, nv=6, seed=i, tint=(0.46, 0.32, 0.20), tip=(0.30, 0.20, 0.13))
        limb(p, [(s * 0.4, -2.0, 0.8), (s * 1.8, -3.6, 0.6), (s * 1.5, -5.6, 0.1)], [0.20, 0.15], 4, 0.8, spread=0.3)
    crest_skull(p, Vector((0.9, 6.9, 1.0)), 1.15, -0.5, tint=OLD, tip=OLD)
    export("bones_flyer", p)

    p = Part()                                                      # the swimmer: the desert was a sea once
    backbone(p, [(-4.2, 14.4, 0.2), (-2.0, 12.0, 0.9), (0.6, 9.4, 1.2), (0.9, 6.2, 1.6), (0.0, 2.4, 2.1), (0.0, -1.8, 1.9), (0.8, -5.6, 1.0), (2.8, -8.8, 0.2)], 56,
             [0.20, 0.27, 0.34, 0.46, 0.62, 0.60, 0.40, 0.09], [0.6, 0.8, 1.2, 1.4, 1.0, 0.4], (0.46, 0.84), 4.3, 3.0)
    for s in (-1, 1):
        for y, k in ((4.6, 1.0), (-3.2, 0.8)):                      # paddles: five rows of finger bones
            root = Vector((s * 1.9, y, 1.2))
            limb(p, [Vector((s * 0.8, y, 1.6)), root + Vector((s * 1.1 * k, -0.3, -0.2))], [0.46 * k], 0)
            for f in range(5):
                for j in range(9 - abs(f - 2)):
                    a = (0 if s > 0 else PI) - s * (0.62 + (f - 2) * (0.20 - 0.013 * j))
                    q = root + polar((1.75 + j * 0.62) * k, a, -0.25 - 0.11 * j)
                    p.blob("bone", (0.44 - 0.03 * j) * k, q, (1.35, 0.8, 0.7), amp=0.2, sub=2, rot=(0, 0, a), seed=f * 9 + j, tint=OLD, tip=OLD)
    skull(p, Vector((-5.4, 15.5, 0.2)), 0.55, 0.85, tint=OLD, tip=OLD)
    export("bones_swimmer", p)


def shell(p, at, r, turn=0.0, tint=(0.72, 0.58, 0.46), tip=(0.98, 0.90, 0.78)):
    """A ribbed spiral shell, turned to stone."""
    x, y, z = at
    q = [(x + r * math.exp(-0.16 * a) * math.cos(a + turn), y + r * math.exp(-0.16 * a) * math.sin(a + turn), z + 0.10 * r * (1 - math.exp(-0.16 * a))) for a in [i * TAU / 26 for i in range(26 * 3)]]
    p.tube("bone", q, [0.46 * r * math.exp(-0.16 * i * TAU / 26) for i in range(0, 78, 6)], n=14, steps=150, amp=0.05, tint=tint, tip=tip)
    for i in range(5, 58):
        a = i * TAU / 26
        w = r * math.exp(-0.16 * a)
        c, h = Vector((x + w * math.cos(a + turn), y + w * math.sin(a + turn), z)), 0.47 * w
        d = polar(1, a + turn)
        p.tube("bone", [c + d * h * 0.95, c + d * h * 0.66 + Vector((0, 0, h * 0.72)), c + Vector((0, 0, h * 1.04)), c - d * h * 0.66 + Vector((0, 0, h * 0.72))], [0.055 * w, 0.075 * w, 0.07 * w, 0.04 * w], n=5, steps=7, amp=0, tint=tint, tip=tip)


def remains():
    """Smaller finds between the great skeletons."""
    rnd = random.Random(17)
    p = Part()
    skull(p, Vector((0, 0, 0)), 1.5, 0.0, tint=OLD, tip=OLD)
    export("bg_skull", p)
    p = Part()
    frill_skull(p, Vector((0, -0.6, 0)), 1.6, 0.0, tint=OLD, tip=OLD)
    export("bg_frill", p)
    p = Part()                                                      # a rib cage the wind has just reached
    backbone(p, [(-0.4, 6.0, -0.6), (0.2, 3.0, 0.9), (0.2, -0.6, 1.2), (-0.5, -4.4, 0.3), (-0.8, -6.4, -0.8)], 26, [0.36, 0.52, 0.56, 0.42, 0.26], [1.2, 1.8, 1.4, 0.6], (0.10, 0.92), 4.4, 3.2)
    export("bg_ribs", p)
    p = Part()                                                      # a nest, some of it hatched
    for i in range(3):
        p.dish("sand", [(4.3 - i * 0.5, -0.7), (3.7 - i * 0.4, 0.2 + i * 0.12), (3.0 - i * 0.3, 0.05), (1.6, -0.35), (0.02, -0.45)] if i == 0 else [(3.6, 0.1), (3.4, 0.35), (3.0, 0.1)], n=64, amp=0.16, freq=0.9, seed=i, tint=(0.62, 0.45, 0.36), tip=(1.0, 0.86, 0.72))
    for i in range(11):
        q = polar(0.55 + 0.72 * math.sqrt(i) * 0.95, i * 2.4, 0.1)
        if i % 4 == 2:                                              # an empty half, open to the sky
            p.dish("bone", [(0.72, 0.34), (0.68, 0.0), (0.42, -0.35), (0.02, -0.45)], q, (rnd.uniform(-.3, .3), rnd.uniform(-.3, .3), 0), n=30, amp=0.05, lobes=7, lobe=0.10, tint=(0.80, 0.70, 0.58), tip=(1, 0.95, 0.85))
        else:
            p.blob("bone", 0.72, q, (0.78, 1.05, 0.8), amp=0.04, rot=(0, 0, i * 1.9), sub=3, seed=i, tint=(0.86, 0.76, 0.62), tip=(1, 0.95, 0.84))
    export("bg_nest", p)
    p = Part()                                                      # spiral shells from the time of the sea
    shell(p, (0, 0, 0), 2.6)
    shell(p, (3.6, 2.6, -0.3), 1.3, 2.0, (0.60, 0.44, 0.40), (0.95, 0.78, 0.66))
    shell(p, (-3.0, -2.9, -0.3), 1.0, 4.0)
    shell(p, (2.6, -3.0, -0.4), 0.75, 1.0, (0.60, 0.44, 0.40), (0.95, 0.78, 0.66))
    export("bg_shell", p)


def skull(p, at, k, turn, up=True, **kw):
    """Generic long-snouted dinosaur skull from above. Points along +Y when `up`."""
    f = 1 if up else -1
    m = Matrix.Translation(at) @ Matrix.Rotation(turn, 4, "Z") @ Matrix.Scale(k, 4)
    P = lambda x, y, z: tuple(m @ Vector((x, y * f, z)))
    R = lambda r: r * k
    p.mass("bone", [(*P(0, -0.9, 0.1), R(1.25)), (*P(-0.8, -1.1, 0.0), R(0.85)), (*P(0.8, -1.1, 0.0), R(0.85)),
                    ([P(0, -0.4, 0.3), P(0, 1.2, 0.35), P(0, 2.7, 0.15), P(0, 3.7, -0.1)], [R(1.0), R(0.78), R(0.62), R(0.42)]),
                    ([P(-1.45, -1.2, -0.1), P(-1.25, 0.6, -0.2), P(-0.72, 2.8, -0.3), P(-0.25, 3.8, -0.35)], [R(0.42), R(0.36), R(0.32), R(0.25)]),
                    ([P(1.45, -1.2, -0.1), P(1.25, 0.6, -0.2), P(0.72, 2.8, -0.3), P(0.25, 3.8, -0.35)], [R(0.42), R(0.36), R(0.32), R(0.25)]),
                    ([P(-1.2, -0.1, 0.55), P(0, 0.1, 1.05), P(1.2, -0.1, 0.55)], [R(0.28), R(0.36), R(0.28)])],
           voxel=0.09 * k, amp=0.07 * k, freq=1.6 / k, smooth=5, **kw)
    for s in (-1, 1):
        p.blob("chitin", R(0.44), P(s * 0.86, -0.42, 0.62), (0.9, 1.15, 0.6), amp=0.1, sub=3, tint=(0.05, 0.04, 0.05))   # sockets
        p.blob("chitin", R(0.26), P(s * 0.52, 1.35, 0.62), (0.75, 1.7, 0.5), amp=0.1, sub=3, tint=(0.05, 0.04, 0.05))
        p.blob("chitin", R(0.12), P(s * 0.22, 3.25, 0.42), (0.8, 1.5, 0.5), amp=0.1, sub=2, tint=(0.05, 0.04, 0.05))
        for i in range(9):                                          # teeth
            y = 0.5 + i * 0.38
            x = 1.42 - 0.27 * (y - 0.2) * 0.98
            p.tube("pith", [P(s * x, y, -0.35), P(s * (x + 0.20), y + 0.05, -0.45), P(s * (x + 0.30), y + 0.16, -0.75)], [R(0.12), R(0.09), R(0.015)], n=7, steps=5, tint=BONE)


def props():
    """Large growths standing on each landscape."""
    rnd = random.Random(7)
    p = Part("sway_0.05_bg")
    for i in range(5):
        branching(p, "bark", (0, 0, 0), TAU * i / 5, 4.2, 0.75, 3, 31 + i, tint=(1.0, 1.0, 0.95))
    p.blob("bark", 1.5, (0, 0, 0), (1, 1, 0.7), amp=0.3, freq=1.4)
    for i in range(16):
        p.blob("moss", rnd.uniform(0.5, 1.1), polar(rnd.uniform(1.0, 6.0), rnd.uniform(0, TAU), 0.4), (1, 1, 0.5), amp=0.4, freq=2, seed=i, sub=3)
    export("bg_root", p)
    p = Part("sway_0.06_bg")
    for i in range(7):
        p.petal("petal", 6.2, 1.55, (0, 0, 0), (0.25, 0, TAU * i / 7), curl=-0.10, ruffle=0.28, waves=4, tint=LEAF, tip=(0.42, 0.66, 0.24), vein=0.16, thick=0.12, seed=i, nu=26, nv=12)
    p.blob("moss", 1.0, (0, 0, 0.3), amp=0.35, freq=2)
    export("bg_fern", p)
    p = Part("sway_0.08_bg")                                        # palm crown over a leaning trunk
    p.tube("bark", [(2.4, -3.2, -9), (1.6, -2.2, -5), (0.4, -0.6, -1.5), (0, 0, 0)], [0.75, 0.55, 0.46, 0.42], n=14, amp=0.2)
    for i in range(11):
        a, L = TAU * i / 11 + rnd.uniform(-.1, .1), rnd.uniform(4.6, 5.8)
        rot = euler((0, 0, a))
        rib = [rot @ Vector((0, L * u, 1.5 * math.sin(u * 2.3) - 2.0 * u * u)) for u in (0, .25, .5, .75, 1)]
        p.tube("bark", rib, [0.13, 0.09, 0.03], n=6, tint=(0.8, 1.2, 0.5))
        for k, q in enumerate(spline(rib, 15)[2:]):
            for s in (-1, 1):
                p.petal("petal", 1.55 * math.sin(PI * (k + 2.5) / 17) + 0.25, 0.13, q, (-0.25, 0, a - s * 1.0), curl=-0.22, ruffle=0.0, vein=0.0, tint=LEAF, tip=LIME, nu=3, nv=2, thick=0.03)
    for i in range(5):
        p.blob("bark", 0.42, polar(0.55, TAU * i / 5, -0.3), amp=0.1, sub=3, tint=(1.4, 1.1, 0.6))
    export("bg_palm", p)
    p = Part("sway_0.07_vine")
    p.tube("bark", [(0.3 * math.sin(i * 1.3), -9 + i * 2.25, 0.4 * math.cos(i * 1.7)) for i in range(9)], [0.42, 0.55, 0.40, 0.50, 0.42], n=14, amp=0.2, tint=(0.8, 1.0, 0.65))
    for i in range(20):
        y, a = -8.4 + i * 0.88, i * 2.2
        p.petal("petal", rnd.uniform(1.1, 1.9), 0.36, (0.4 * math.cos(a), y, 0.4 * math.sin(a)), (0.4, 0, a), curl=-0.3, tint=LEAF, tip=LIME, nu=12, nv=6, seed=i)
        if i % 4 == 0:
            whorl(p, "petal", 6, 0.05, 0.55, 0.20, 0.0, 0.5, tint=MAGENTA, tip=GOLD, nu=8, nv=4) if i == 8 else p.blob("glow_amber", 0.13, (0.6 * math.cos(a + 1), y, 0.6), amp=0.05, sub=2)
    export("bg_vine", p)

    p = Part("sway_0.05_bg")                                        # swamp: lily pads and a flower
    for i, (x, y, r) in enumerate([(0, 0, 2.3), (3.3, 1.6, 1.6), (-2.9, 2.2, 1.8), (-2.3, -2.8, 1.5), (2.5, -2.9, 1.9), (5.2, -0.8, 1.0), (-5.0, -0.4, 1.1)]):
        n, verts, cols, faces = 40, [(x, y, 0.05)], [(0.4, 0.62, 0.22)], []
        for k in range(n + 1):
            a = i * 1.3 + 0.16 + (TAU - 0.32) * k / n
            for f in (0.55, 1.0):
                verts.append((x + r * f * math.cos(a), y + r * f * math.sin(a), 0.05 + (0.20 if f == 1 else 0) + 0.04 * math.sin(k)))
                cols.append((0.20, 0.44, 0.14) if f == 1 else (0.34, 0.58, 0.20))
        for k in range(n):
            a = 1 + 2 * k
            faces += [(0, a, a + 2), (a, a + 1, a + 3, a + 2)]
        p.add("petal", verts, faces, cols)
    for v, (cnt, L, tl) in enumerate(((9, 1.5, 0.35), (8, 1.15, 0.75), (6, 0.8, 1.1))):
        whorl(p, "petal", cnt, 0.15, L, 0.36, 0.25 + 0.05 * v, tl, phase=v * 0.5, tint=ROSE, tip=CREAM)
    p.blob("glow_amber", 0.28, (0, 0, 0.6), amp=0.1, sub=3)
    export("bg_lily", p)
    p = Part("pulse_0.12_bg")
    for i, (x, y, r, h) in enumerate([(0, 0, 3.0, 1.2), (3.8, 2.2, 1.9, 0.2), (-3.4, 2.6, 2.2, -0.4), (-2.8, -3.1, 1.8, 0.5), (3.0, -3.2, 2.3, -0.7), (0.4, 4.6, 1.3, 0)]):
        mushroom(p, x, y, h - 4, h, r, (rnd.uniform(-.2, .2), rnd.uniform(-.2, .2), 0), i, *(((0.16, 0.09, 0.07), (0.42, 0.25, 0.15)) if i % 2 == 0 else ((0.22, 0.22, 0.13), (0.46, 0.44, 0.30))))
        for k in range(9):
            q = polar(r * rnd.uniform(0.15, 0.75), rnd.uniform(0, TAU))
            p.blob("pith", rnd.uniform(0.10, 0.24), (x + q.x, y + q.y, h + 0.29 * r * (1 - (q.length / r) ** 3)), (1, 1, 0.5), amp=0.2, sub=2, tint=(0.55, 0.50, 0.38))
    export("bg_caps", p)

    p = Part("sway_0.09_bg")                                        # water: coral thicket and weed
    for i in range(7):
        branching(p, "pith", polar(0.6, i, -1.5), TAU * i / 7, 2.6, 0.42, 3, 131 + i, 0.32, (0.35, 0.8), tint=((1.0, 0.36, 0.30), (0.98, 0.62, 0.22))[i % 2], tip=CREAM)
    export("bg_coral", p)
    p = Part("sway_0.12_bg")
    for i in range(16):
        a, r = i * 2.4, 0.4 + 0.22 * i
        p.petal("petal", rnd.uniform(4.0, 7.0), 0.42, polar(r, a, -1.0), (0.32, 0, a + 1.2 * math.sin(i)), curl=rnd.uniform(-.05, .08), ruffle=0.24, waves=7, belly=0.4, tint=(0.10, 0.30, 0.16), tip=(0.66, 0.70, 0.20), nu=28, nv=6, seed=i)
    export("bg_weed", p)

    p = Part()                                                      # desert: cactus grove
    for i in range(6):
        x, y, h = *polar(1.0 + 0.75 * i, i * 2.3).to_2d(), rnd.uniform(3.0, 5.5)
        p.tube("moss", [(x, y, -1), (x + 0.2, y + 0.5, h * 0.5), (x, y + 1.0, h)], [0.58, 0.66, 0.50], n=18, amp=0.08, tint=(0.85, 1.0, 0.72))
        for s in (-1, 1):
            if (i + s) % 3:
                p.tube("moss", [(x, y + 0.5, h * 0.45), (x + s * 1.4, y + 0.6, h * 0.5), (x + s * 1.6, y + 1.0, h * 0.85)], [0.34, 0.38, 0.30], n=14, amp=0.08, tint=(0.85, 1.0, 0.72))
        for k in range(7):
            p.petal("petal", 0.55, 0.18, (x, y + 1.0, h + 0.4), (0.5, 0, k * 0.9), tint=ROSE, tip=GOLD, nu=8, nv=4)
    export("bg_cactus", p)

    p = Part("sway_0.03_bg")                                        # mountains: pine stand on a crag
    for i in range(5):
        q = polar(1.5 + 0.5 * i, i * 1.35, -1.6)
        p.blob("rock", 1.9 - 0.15 * i, q, (1.2, 1, 0.8), amp=0.42, freq=1.4, seed=i, sub=3, tint=(0.75, 0.76, 0.82))
        p.blob("snow", 1.7 - 0.15 * i, q + Vector((-0.1, 0.15, 0.45)), (1.15, 0.95, 0.72), amp=0.38, freq=1.4, seed=i, sub=3)
    for i in range(13):
        q = polar(0.6 + 0.33 * i, i * 2.4, -0.5)
        pine(p, q.x, q.y, q.z, rnd.uniform(2.4, 4.0), rnd.uniform(1.1, 1.7), i)
    export("bg_pines", p)

    p = Part("pulse_0.2_bg")                                        # lava field: the heart's outer lobes and vessels
    p.mass("flesh", [(polar(2.6, TAU * i / 7).x, polar(2.6, TAU * i / 7).y, rnd.uniform(-.4, .4), rnd.uniform(1.3, 1.9)) for i in range(7)] + [(0, 0, 0.2, 2.0)], voxel=0.2, amp=0.22, freq=0.8, smooth=8, tint=(0.16, 0.08, 0.10), tip=(0.42, 0.24, 0.22))
    for i in range(6):
        branching(p, "flesh", polar(1.6, TAU * i / 6, 1.7), TAU * i / 6 + 0.3, 2.6, 0.26, 2, 71 + i, tint=(0.22, 0.06, 0.09))
    export("bg_lobe", p)
    p = Part()
    for i in range(19):                                             # basalt columns round a vent
        a, r = i * 2.4, 1.6 + 0.95 * math.sqrt(i)
        h = rnd.uniform(0.6, 3.4)
        k = rnd.uniform(0.55, 0.85)
        ring = [polar(k, TAU * j / 6 + i, 0) for j in range(6)]
        c = polar(r, a)
        verts = [c + v + Vector((0, 0, -3)) for v in ring] + [c + v * 0.94 + Vector((0, 0, h)) for v in ring] + [c + Vector((0, 0, h + 0.12))]
        p.add("rock", verts, [(j, (j + 1) % 6, 6 + (j + 1) % 6, 6 + j) for j in range(6)] + [(12, 6 + j, 6 + (j + 1) % 6) for j in range(6)], [(0.10, 0.08, 0.08)] * 6 + [(0.32, 0.27, 0.27)] * 7)
    p.dish("lava", [(2.1, 0.3), (1.6, 0.6), (1.2, 0.2), (0.02, 0.1)], n=48, amp=0.12, freq=1.5)
    p.blob("glow_amber", 0.95, (0, 0, 0.0), (1, 1, 0.35), amp=0.2, freq=2, sub=3)
    export("bg_vent", p)


def trench():
    """Everything that lives in the Midnight Trench. Down there most of it is only seen by its own light, so all of it
    carries some, and the walls carry theirs along the edges, where the ship has to know about them."""
    DEEP, VIOLET, GHOST = (0.10, 0.09, 0.20), (0.34, 0.20, 0.62), (0.42, 0.66, 0.92)
    V = lambda x, y, z=0.0: Vector((x, y, z))
    rnd = random.Random(606)

    p = Part("pulse_0.45_bait")                                     # false nectar: it beats at half the speed of the real one
    p.blob("glow_teal", 0.27, (0, 0, 0.12), amp=0.05, sub=3)
    whorl(p, "petal", 5, 0.12, 0.50, 0.15, -0.02, 0.30, tint=DUSK, tip=ICE, nu=12, nv=6, ruffle=0.10)
    q = Part()
    line = [V(0, 0.05, -0.05), V(0.10, 0.45, -0.5), V(-0.12, 0.95, -1.2), V(0.05, 1.15, -2.4), V(0, 1.1, -3.2)]
    q.tube("petal", line, [0.035, 0.045, 0.06, 0.09], n=7, tint=GHOST, tip=DEEP)
    for i, c in enumerate(spline(line, 9)[2:7]):
        q.blob("glow_moon", 0.035, c, amp=0, sub=1)
    export("lure", p, q)

    for name, s in (("left", -1), ("right", 1)):                    # one half of a head, hinge at the origin, teeth towards -Y
        p = Part()
        bow = [V(0, 0.15, 0), V(s * 0.72, -0.35, 0.05), V(s * 0.98, -1.15, 0.08), V(s * 0.62, -1.95, 0.05), V(s * 0.10, -2.35, 0)]
        p.tube("chitin", bow, [0.42, 0.36, 0.27, 0.20, 0.07], n=14, amp=0.14, tint=(0.62, 0.50, 1.0), tip=(0.90, 0.80, 1.2))
        p.blob("chitin", 0.66, (s * 0.34, 0.62, -0.10), (0.85, 1.35, 0.8), amp=0.16, tint=(0.50, 0.42, 0.85))
        p.petal("petal", 1.35, 0.42, (s * 0.52, 0.75, 0.0), (0.05, 0, -s * 0.95), curl=0.10, ruffle=0.12, tint=DEEP, tip=VIOLET, vein=0.06)
        p.petal("petal", 1.10, 0.34, (s * 0.10, 1.25, 0.0), (0.05, 0, -s * 0.25), curl=0.10, ruffle=0.12, tint=DEEP, tip=VIOLET, vein=0.06)
        for i, c in enumerate(spline(bow, 13)[3:13]):               # glassy needles, long and short in turn
            l = (0.80, 0.42)[i % 2] * (1 - 0.045 * i)
            p.tube("petal", [c + V(0, 0, 0.08), c + V(-s * l * 0.55, -0.10, 0.20), c + V(-s * l, -0.02 - 0.03 * i, 0.10)], [0.075, 0.048, 0.006], n=6, steps=5, amp=0, tint=(0.62, 0.80, 0.95), tip=(1, 1, 1))
        for i, c in enumerate(spline(bow, 8)[1:8]):
            p.blob("glow_moon", 0.050, c + V(s * 0.10, 0, 0.30 - 0.025 * i), amp=0, sub=1)
        p.blob("glow_ruby", 0.13, (s * 0.52, 0.16, 0.36), (1, 1, 0.7), amp=0, sub=2)
        export(f"lurejaw_{name}", p)

    p = Part()                                                      # the spitter: a worm in its tube, plumes around its foot
    for i in range(15):
        a = TAU * i / 15
        q = [polar(0.42, a, 0.0) + V(0, 0.35), polar(0.92, a + 0.10, 0.45) + V(0, 0.35), polar(1.18 + 0.12 * (i % 2), a + 0.24, 0.32) + V(0, 0.35)]
        p.tube("petal", q, [0.09, 0.075, 0.02], n=7, tint=(0.42, 0.03, 0.10), tip=(1.0, 0.22, 0.26))
        for k in (0.45, 0.7, 0.95):
            c = q[0].lerp(q[2], k) + V(0, 0, 0.10)
            for s in (-1, 1):
                p.tube("petal", [c, c + polar(0.17, a + s * 1.2, 0.05)], [0.030, 0.006], n=5, steps=2, amp=0, tint=(0.95, 0.20, 0.25), tip=(1.0, 0.55, 0.50))
    p.tube("pith", [(0, 0.8, 0.05), (0, 0.25, 0.60), (0, -0.6, 0.78), (0, -1.4, 0.80)], [0.30, 0.52, 0.42, 0.44], n=20, amp=0.05, tint=(0.40, 0.48, 0.62), tip=(0.95, 0.92, 0.90))
    for y, r in ((-0.05, 0.53), (-0.42, 0.48), (-0.80, 0.46), (-1.14, 0.46)):
        p.dish("pith", [(r, -0.06), (r + 0.07, 0), (r, 0.06)], (0, y, 0.74), (PI / 2, 0, 0), n=30, amp=0.03, tint=(0.55, 0.60, 0.72))
        for k in range(5):
            a = PI * (0.14 + 0.18 * k)
            p.blob("glow_teal", 0.042, (r * 1.08 * math.cos(a), y - 0.17, 0.74 + r * 1.06 * math.sin(a)), amp=0, sub=1)
    mouth(p, (0, -1.55, 0.84), 0.42, "petal", tint=(0.55, 0.06, 0.14), tip=(1.0, 0.45, 0.42), lobes=10, lobe=0.10)
    export("gun_trench", p)

    c = Part("pulse_0.6_core")                                      # the guardian: a round maw, and all of it teeth
    c.dish("chitin", [(0.5, -0.75), (1.75, -0.55), (2.05, -0.05), (1.86, 0.34), (1.48, 0.50), (1.16, 0.26), (0.92, -0.20), (0.05, -0.55)], n=84, amp=0.09, freq=1.3, lobes=9, lobe=0.05, tint=(0.40, 0.10, 0.22), tip=(0.66, 0.58, 1.0))
    for i in range(20):
        a = TAU * i / 20
        l = 0.92 if i % 2 else 0.58
        c.tube("petal", [polar(1.50, a, 0.42), polar(1.42 - l * 0.45, a + 0.05, 0.86), polar(1.40 - l, a + 0.02, 0.80)], [0.115, 0.075, 0.008], n=7, steps=7, amp=0, tint=(0.52, 0.70, 0.90), tip=(1, 1, 1))
    for i in range(8):                                              # eyes on the rim: they stay when the lantern goes out
        c.blob("glow_ruby", 0.10 + 0.03 * (i % 2), polar(1.82, TAU * (i + 0.5) / 8, 0.42), (1, 1, 0.7), amp=0, sub=2)
    fins = []
    for i in range(10):
        a = TAU * i / 10
        w = Part(f"sway_{0.20 + 0.04 * (i % 3):.2f}_fin", polar(1.65, a, -0.30))
        w.petal("petal", 1.55 if i % 2 else 1.15, 0.50, (0, 0, 0), (0.12, 0, a - PI / 2), curl=0.12, cup=0.25, ruffle=0.16, waves=4, tint=DEEP, tip=VIOLET, vein=0.07, seed=i)
        for k in range(4):
            w.blob("glow_moon", 0.045, polar(0.35 + 0.27 * k, a, 0.14 + 0.04 * k), amp=0, sub=1)
        fins.append(w)
    export("matron_trench", *fins, c)
    p = Part("pulse_1.1_lantern")
    p.blob("glow_moon", 0.46, (0, 0, 0.05), (1, 1, 0.85), amp=0.06, sub=4)
    whorl(p, "petal", 7, 0.34, 0.52, 0.16, -0.12, 0.75, curl=0.1, tint=VIOLET, tip=GHOST, nu=12, nv=6)
    p.tube("petal", [(0, 0.30, -0.1), (0.25, 1.20, 0.35), (0.10, 2.10, 0.10), (0, 2.6, -0.8)], [0.10, 0.09, 0.12, 0.20], n=9, tint=GHOST, tip=DEEP)
    export("lantern", p)

    p = Part()                                                      # stem and threads of the Long Chain
    p.tube("petal", [(0, -0.95, 0), (0.05, 0, 0.03), (0, 0.95, 0)], [0.26, 0.31, 0.26], n=12, amp=0.06, tint=(0.24, 0.40, 0.78))
    p.tube("glow_moon", [(0, -0.92, 0.25), (0.05, 0, 0.32), (0, 0.92, 0.25)], [0.045, 0.060, 0.045], n=6, steps=8, amp=0)
    for i in range(4):
        s, y = (-1 if i % 2 else 1), -0.65 + i * 0.42
        p.tube("petal", [(s * 0.22, y, 0.10), (s * 0.48, y - 0.18, 0.18), (s * 0.62, y - 0.48, 0.06)], [0.10, 0.08, 0.02], n=7, steps=6, tint=(0.62, 0.20, 0.34), tip=(1.0, 0.62, 0.55))
    export("limb_stem", p)

    p = Part("pulse_0.8_bell")                                      # one link: a swimming bell with a thread of light in its gut, mouth ahead at +Y
    p.tube("petal", [(0, -1.05, 0), (0, -0.55, 0), (0, 0.10, 0), (0, 0.62, 0), (0, 0.98, 0)], [0.30, 0.72, 0.84, 0.66, 0.46], n=26, steps=18, amp=0.07, tint=(0.14, 0.20, 0.66), tip=(0.60, 0.88, 1.0))
    for i in range(11):                                             # muscles run along it in long bows, each a little different
        a = PI * (0.04 + 0.092 * i)
        b = a + 0.30 * math.sin(i * 1.9)
        q = [(k * math.cos(c), y, k * math.sin(c)) for k, y, c in ((0.42, -0.98, b), (0.76, -0.50, a), (0.87, 0.10, a), (0.70, 0.62, b), (0.52, 0.94, b))]
        p.tube("petal", q, [0.020, 0.050, 0.060, 0.045, 0.030], n=6, steps=14, amp=0.05, tint=(0.36, 0.52, 0.95), tip=(0.86, 0.96, 1.0))
    p.dish("petal", [(0.42, -0.10), (0.58, 0.08), (0.52, 0.20), (0.34, 0.02), (0.05, -0.14)], (0, 0.96, 0.0), (-PI / 2, 0, 0), n=48, amp=0.10, freq=2.2, lobes=6, lobe=0.16, tint=(0.30, 0.10, 0.42), tip=(1.0, 0.70, 0.82))
    for s in (-1, 1):
        p.petal("petal", 1.05, 0.30, (s * 0.52, -0.25, -0.10), (0.15, 0, PI - s * 0.75), curl=0.12, cup=0.3, ruffle=0.10, tint=(0.24, 0.36, 0.80), tip=(0.80, 0.90, 1.0), vein=0.05)
        for k in range(3):
            p.blob("glow_teal", 0.05, (s * 0.60, -0.40 + 0.36 * k, 0.40), amp=0, sub=1)
    seam(p, [(-0.10, -0.62, 0.72), (0.06, -0.25, 0.88), (-0.05, 0.15, 0.90), (0.08, 0.55, 0.72)], "glow_teal")
    export("bell", p)

    p = Part("pulse_0.9_head")                                      # what they follow
    p.blob("petal", 1.22, (0, -0.15, 0), (0.96, 1.20, 0.72), amp=0.07, ribs=11, rib=0.07, tint=(0.20, 0.10, 0.46), tip=(0.62, 0.40, 0.95))
    p.dish("petal", [(0.72, -0.25), (0.98, -0.05), (1.02, 0.20), (0.80, 0.30), (0.56, 0.02), (0.05, -0.35)], (0, 1.12, 0.05), (-PI / 2 + 0.35, 0, 0), n=60, amp=0.06, lobes=10, lobe=0.07, tint=(0.45, 0.04, 0.14), tip=(1.0, 0.60, 0.66))
    for i in range(14):                                             # needles all round the mouth
        a = TAU * i / 14
        o = euler((-PI / 2 + 0.35, 0, 0))
        r = lambda k, z: V(0, 1.12, 0.05) + o @ polar(k, a, z)
        p.tube("petal", [r(0.86, 0.22), r(0.74, 0.62), r(0.48, 0.80)], [0.085, 0.055, 0.006], n=6, steps=6, amp=0, tint=(0.60, 0.78, 0.95), tip=(1, 1, 1))
    for s in (-1, 1):
        for k in range(2):
            p.blob("glow_ruby", 0.14 - 0.03 * k, (s * (0.66 + 0.20 * k), 0.52 - 0.42 * k, 0.56 - 0.16 * k), (1, 1, 0.7), amp=0, sub=2)
        for k in range(3):                                          # feelers, each with a lamp
            a = PI / 2 - s * (0.45 + 0.42 * k)
            q = [V(s * 0.62, 0.72 - 0.4 * k, 0.1), V(s * 0.62, 0.72 - 0.4 * k, 0.1) + polar(0.9, a, 0.28), V(s * 0.62, 0.72 - 0.4 * k, 0.1) + polar(1.75 - 0.2 * k, a - s * 0.35, 0.05)]
            p.tube("petal", q, [0.10, 0.065, 0.03], n=7, tint=VIOLET, tip=GHOST)
            p.blob("glow_teal", 0.085, q[2], amp=0, sub=2)
        p.petal("petal", 1.9, 0.55, (s * 0.65, -0.55, -0.10), (0.10, 0, PI - s * 0.85), curl=0.10, cup=0.3, ruffle=0.16, waves=4, tint=(0.16, 0.10, 0.42), tip=(0.72, 0.55, 1.0), vein=0.07)
    whorl(p, "petal", 7, 0.10, 0.85, 0.24, 0.84, -0.18, phase=0.2, cup=0.3, ruffle=0.12, tint=(0.20, 0.10, 0.46), tip=(0.62, 0.40, 0.95))
    seam(p, [(-0.05, -0.95, 0.72), (0.08, -0.60, 0.92), (-0.06, -0.20, 0.98), (0.05, 0.20, 0.90)], "glow_violet")
    export("chainhead", p)

    p = Part("pulse_2.4_light")                                     # the light that runs along them
    p.blob("glow_moon", 0.34, (0, 0, 0), amp=0.05, sub=3)
    for i in range(7):
        a = TAU * i / 7
        p.tube("glow_moon", [polar(0.30, a, 0), polar(0.62 + 0.14 * (i % 2), a + 0.25, 0.05)], [0.055, 0.008], n=5, steps=4, amp=0)
    export("chainlight", p)

    p = Part()                                                      # the spitter's shot: a young tube worm, swimming. It would like to hold on to you
    q = [V(0, 0.36, 0.02), V(-0.10, 0.14, 0.03), V(0.10, -0.16, 0.02), V(-0.07, -0.46), V(0.05, -0.80)]
    p.tube("petal", [v - V(0, 0, 0.09) for v in q], [0.19, 0.19, 0.16, 0.11, 0.02], n=7, steps=16, amp=0, tint=(0.02, 0.02, 0.12))
    p.tube("petal", q, [0.150, 0.150, 0.120, 0.070, 0.004], n=10, steps=22, amp=0.10, freq=2.4, tint=(0.44, 0.58, 0.95), tip=(0.14, 0.18, 0.56))
    path = spline(q, 40)
    for j in range(6):                                              # rings, a lamp on each, and bristles to push itself along
        i = 5 + 5 * j
        c, d = path[i], (path[i + 1] - path[i - 1]).normalized()
        s, r = Vector((d.y, -d.x, 0)), 0.150 - 0.014 * j
        p.tube("petal", [c + s * r * 1.05 * math.cos(b) + V(0, 0, r * 1.05 * math.sin(b)) for b in (0.0, PI / 4, PI / 2, 3 * PI / 4, PI)], [0.018, 0.028, 0.030, 0.028, 0.018], n=5, steps=8, amp=0, tint=(0.08, 0.10, 0.40))
        p.blob("petal", 0.034, c + V(0, 0, r * 1.12), amp=0, sub=1, tint=(0.30, 1.0, 0.92))
        for k in (-1, 1):
            b = c + s * k * r * 0.8
            hook(p, [b, b + s * k * 0.08 + d * 0.01, b + s * k * 0.13 + d * 0.05, b + s * k * 0.15 + d * 0.12], 0.028, (0.90, 0.08, 0.10), (1.0, 0.66, 0.54), n=5, steps=5)
    for i in range(8):                                              # the red plume
        a = PI / 2 + (i - 3.5) * 0.52
        hook(p, [polar(0.12, a) + V(0, 0.40), polar(0.24, a, 0.02) + V(0, 0.38), polar(0.32, a) + V(0, 0.32), polar(0.38, a) + V(0, 0.22)], 0.036, (0.85, 0.03, 0.05), (1.0, 0.44, 0.34), n=5, steps=6)
    maw(p, (0, 0.44, 0.08), 0.165, (1.0, 0.26, 0.26), throat=(0.30, 1.0, 0.92), teeth=10, bite=0.66, tooth=(0.94, 1.0, 1.0))
    shot("fry", p)

    p = Part()                                                      # Long Chain: a small bell that has come off it, hungry, its stingers behind it
    under = V(0, 0.0, -0.12)
    p.blob("petal", 0.31, under, (1.0, 1.35, 0.4), amp=0.04, sub=2, tint=(0.02, 0.02, 0.18))
    p.tube("petal", [V(0, -0.38), V(0, -0.20), V(0, 0.06), V(0, 0.28), V(0, 0.36)], [0.10, 0.230, 0.260, 0.200, 0.185], n=14, steps=12, amp=0.08, freq=2.2, tint=(0.05, 0.12, 0.66), tip=(0.20, 0.60, 1.0))
    for i in range(5):                                              # its muscles run along it in bows
        a = PI * (0.14 + 0.18 * i)
        p.tube("petal", [V(k * math.cos(a), y, k * math.sin(a)) for k, y in ((0.10, -0.36), (0.24, -0.18), (0.285, 0.06), (0.215, 0.28))], [0.008, 0.026, 0.028, 0.012], n=5, steps=8, amp=0.1, tint=(0.40, 0.78, 1.0))
    for k in (-1, 1):
        glare(p, (k * 0.120, 0.05, 0.225), 0.064, (1.0, 0.40, 0.80), (1.0, 0.92, 1.0), lid=(0.02, 0.03, 0.26), turn=k * 0.6, frown=(0.06, 0.18, 0.76))
        hook(p, [V(k * 0.22, 0.12), V(k * 0.36, 0.20, 0.03), V(k * 0.42, 0.36), V(k * 0.32, 0.56)], 0.050, (0.16, 0.44, 1.0), (0.90, 0.98, 1.0), n=5)
    maw(p, (0, 0.40, 0.07), 0.195, (1.0, 0.34, 0.74), throat=(0.70, 0.96, 1.0), teeth=10, squash=0.74, tooth=(0.96, 1.0, 1.0))
    for i in range(6):
        x = (i - 2.5) / 2.5
        p.tube("petal", [V(x * 0.10, -0.32), V(x * 0.30 + 0.05, -0.48), V(x * 0.24 - 0.06, -0.64), V(x * 0.40, -0.84 + 0.10 * (i % 2))], [0.038, 0.028, 0.020, 0.004], n=5, steps=12, amp=0.05, tint=(0.18, 0.34, 1.0), tip=(1.0, 0.60, 0.92))
        p.blob("petal", 0.030, V(x * 0.27, -0.55, 0.02), amp=0, sub=1, tint=(0.86, 1.0, 1.0))
    shot("hoop", p)

    for v in range(2):                                              # walls: rock from below, with lamps along the edge
        p = Part()
        slab(p, "rock", v * 41 + 5, amp=0.30, freq=0.7, tint=(0.24, 0.28, 0.40), tip=(0.52, 0.58, 0.74))
        for i in range(6):
            p.blob("rock", rnd.uniform(0.5, 0.95), (rnd.uniform(-1.3, 1.3), rnd.uniform(-1.3, 1.3), 0.7), (1.1, 0.95, 0.7), amp=0.36, freq=1.6, seed=i + v * 6, sub=3, tint=(0.22, 0.26, 0.38), tip=(0.46, 0.52, 0.68))
        for i in range(1 + v):                                      # tube worms in bundles
            x, y = rnd.uniform(-1.35, 1.35), rnd.uniform(-1.35, 1.35)
            for k in range(6):
                a, h = k * 2.4, rnd.uniform(1.25, 1.75)
                q = V(x, y) + polar(0.20 + 0.03 * k, a)
                top = q + polar(0.16, a, h)
                p.tube("pith", [q + V(0, 0, 0.6), top], [0.075, 0.085], n=7, steps=5, tint=(0.52, 0.55, 0.62), tip=(1.0, 0.96, 0.92))
                for j in range(5):
                    b = TAU * j / 5 + k
                    p.tube("petal", [top, top + polar(0.10, b, 0.14), top + polar(0.20, b + 0.3, 0.12)], [0.05, 0.04, 0.01], n=5, steps=4, amp=0, tint=(0.42, 0.04, 0.08), tip=(0.80, 0.24, 0.22))
        for i in range(1):                                          # and a flower that opens in the dark
            x, y = rnd.uniform(-1.2, 1.2), rnd.uniform(-1.2, 1.2)
            for k in range(8):
                a = TAU * k / 8
                p.tube("petal", [(x, y, 1.0), (x + 0.22 * math.cos(a), y + 0.22 * math.sin(a), 1.32), (x + 0.44 * math.cos(a + 0.3), y + 0.44 * math.sin(a + 0.3), 1.30)], [0.06, 0.05, 0.02], n=6, steps=6, tint=VIOLET, tip=GHOST)
            p.blob("glow_moon", 0.085, (x, y, 1.22), amp=0, sub=2)
        export(f"wall_trench_{v}", p)

    for v in range(3):                                              # what grows where a block ends in the open, here on its right side
        p = Part()
        for i in range(15):                                         # polyps in clumps, none like the next
            y = -1.95 + 3.9 * (i + rnd.uniform(0.0, 1.0)) / 15 + 0.12 * math.sin(i * 1.3 + v)
            x, h = rnd.uniform(1.62, 2.12), rnd.uniform(0.62, 1.10)
            r = rnd.uniform(0.045, 0.085) * (1.7 if i % 5 == v else 1.0)
            p.tube("petal", [(x - 0.35, y, 0.25), (x - 0.10 + rnd.uniform(-.08, .08), y, h * 0.65), (x, y, h)], [0.085, 0.060, r * 0.6], n=6, steps=5, tint=VIOLET, tip=GHOST)
            p.blob("glow_teal" if (i * 5 + v) % 7 < 5 else "glow_moon", r, (x, y, h + r * 0.4), (1, 1, 0.8), amp=0.12, sub=2)
        export(f"edge_trench_{v}", p)

    export("land_trench", Sheet("trench", ("rock", "sand"), lambda q, x: 2.6 * max(0.0, ridge(q, 1.1, 23)) ** 1.4 + 1.1 * fbm(q, 2.2, 8) + 0.35 * fbm(q, 6, 5) - 0.9,
           lambda z, s, n: z + 0.35 + 0.8 * n, lambda z: lerp((0.20, 0.25, 0.36), (0.56, 0.62, 0.76), max(0.0, min(1.0, (z + 1.4) / 3.6)))))

    p = Part()                                                      # chimneys over a hot spring
    for i in range(8):
        c, h = polar(0.9 + 0.62 * i ** 0.8, i * 2.4), rnd.uniform(2.2, 6.0) * (1 - 0.05 * i)
        k = rnd.uniform(0.5, 0.85)
        p.tube("rock", [c + V(0, 0, -1.5), c + V(0.2, 0.1, h * 0.4), c + V(-0.1, 0.25, h * 0.75), c + V(0.1, 0.1, h)], [k * 1.7, k * 1.1, k * 0.9, k * 0.6], n=14, amp=0.42, seed=i, tint=(0.16, 0.17, 0.22), tip=(0.52, 0.46, 0.44))
        p.dish("rock", [(k * 0.62, -0.1), (k * 0.54, 0.14), (k * 0.36, 0.02), (0.02, -0.35)], c + V(0.1, 0.1, h), n=20, amp=0.14, tint=(0.05, 0.04, 0.05), tip=(0.60, 0.40, 0.34))
        for j in range(3):
            a = j * 2.4 + i
            p.blob("glow_teal", rnd.uniform(0.05, 0.11), c + polar(k * 1.5, a, h * rnd.uniform(0.15, 0.5)), amp=0, sub=1)
    export("bg_smoker", p)

    p = Part("sway_0.05_bg")                                        # a meadow of tube worms
    for i in range(46):
        c, h = polar(0.55 * math.sqrt(i) * 1.05, i * 2.4), rnd.uniform(1.2, 3.6)
        lean = polar(0.5, i * 1.7, h)
        p.tube("pith", [c + V(0, 0, -0.8), c + lean * 0.6, c + lean], [0.17, 0.15, 0.18], n=8, steps=7, tint=(0.40, 0.44, 0.52), tip=(1.0, 0.95, 0.90))
        for j in range(7):
            b = TAU * j / 7 + i
            p.tube("petal", [c + lean, c + lean + polar(0.24, b, 0.36), c + lean + polar(0.50, b + 0.3, 0.32)], [0.10, 0.09, 0.02], n=4, steps=3, amp=0, tint=(0.30, 0.03, 0.06), tip=(0.62, 0.20, 0.18))
        if i % 6 == 0:
            p.blob("glow_moon", 0.12, c + lean + V(0, 0, 0.30), amp=0, sub=2)
    export("bg_worms", p)

    p = Part()                                                      # something enormous came down here once, and feeds them all
    backbone(p, [(-1.5, 13.5, -0.8), (0.8, 9.0, 0.7), (0.6, 2.5, 1.3), (-0.8, -4.5, 0.8), (0.8, -10.5, 0.0), (3.2, -14.5, -0.6)], 40, [0.62, 0.80, 0.86, 0.66, 0.44, 0.20], [1.2, 1.5, 1.3, 0.9, 0.5], (0.12, 0.62), 5.6, 3.8)
    for s in (-1, 1):                                               # jaws as long as a boat
        p.tube("bone", [(-1.5 + s * 1.2, 13.8, -0.3), (-1.7 + s * 2.6, 17.0, 0.5), (-2.4 + s * 1.7, 20.5, 0.6), (-3.0 + s * 0.2, 22.6, 0.0)], [0.55, 0.50, 0.40, 0.18], n=12, amp=0.14, tint=OLD, tip=OLD)
    p.mass("bone", [(-1.6, 14.4, 0.4, 1.7), (-2.4, 13.8, 0.1, 1.1), (-0.8, 13.8, 0.1, 1.1), ([(-1.7, 15.2, 0.7), (-2.3, 18.5, 0.9), (-2.8, 21.5, 0.4)], [0.95, 0.55, 0.25])], voxel=0.14, amp=0.10, freq=1.2, smooth=5, tint=OLD, tip=OLD)
    for i in range(60):                                             # what eats the bones glows
        y = 13.0 - i * 0.44
        x = rnd.uniform(-1.0, 1.0) * (4.4 if 9 < i < 40 else 1.0)
        p.blob("glow_teal" if i % 3 else "glow_moon", rnd.uniform(0.08, 0.19), (x + 0.3, y, rnd.uniform(0.9, 1.5)), (1, 1, 0.6), amp=0.2, sub=2)
    export("bg_sunken", p)


def plugs():
    p = Part("pulse_0.7_scab")                                      # smashable resin plug
    p.mass("resin", [(-1.35, 0.1, 0, 0.78), (-0.45, -0.15, 0.1, 0.90), (0.50, 0.12, 0.05, 0.92), (1.35, -0.08, 0, 0.78), (0, 0.45, 0.1, 0.55), (-0.9, -0.5, 0.2, 0.45), (0.95, 0.5, 0.2, 0.45)], voxel=0.07, amp=0.08, freq=2, smooth=5)
    for i in range(7):
        p.blob("glow_amber", 0.05 + 0.035 * (i % 3), (-1.45 + i * 0.48, 0.28 * math.sin(i * 2.1), 0.83 + 0.05 * math.sin(i)), (1, 1, 0.5), amp=0, sub=2)
    export("scab", p)
    p = Part()                                                      # heart valve
    for s in (-1, 1):
        p.petal("flesh", 4.1, 0.48, (2.05, s * 0.27, 0.15), (s * 0.12, 0, PI / 2), cup=0.35, ruffle=0.06, belly=0.5, thick=0.35, nu=30, tint=(1.0, 0.7, 0.68), vein=0.06, seed=s)
    p.tube("flesh", [(-2.0, 0, 0.45), (-0.7, 0.05, 0.62), (0.7, -0.05, 0.62), (2.0, 0, 0.45)], [0.16, 0.22, 0.22, 0.16], n=12, tint=(0.75, 0.3, 0.4))
    for i in range(6):
        p.blob("glow_ruby", 0.075, (-1.45 + i * 0.58, 0.05 * math.sin(i * 3), 0.84), (1.5, 0.8, 0.5), amp=0, sub=2)
    export("valve", p)


def bomb():
    p = Part("pulse_2.2_pod")                                       # a seed pod about to burst
    p.blob("chitin", 0.52, (0, 0, 0), (0.85, 1.15, 0.85), amp=0.05, ribs=7, tint=(0.95, 0.42, 0.12))
    for i in range(7):
        a = TAU * i / 7
        p.petal("petal", 0.55, 0.16, (0, -0.45, 0), (0.9 * math.sin(a), 0.9 * math.cos(a), PI), curl=0.3, tint=LEAF, tip=LIME, nu=8, nv=4)
    for i in range(9):
        q = polar(0.36, i * 2.4)
        p.blob("glow_amber", 0.085, (q.x, q.y * 1.1, 0.32), amp=0, sub=2)
    export("pod", p)


def region_bosses():
    parts = [Part()]                                                # water: the Drowned Lotus
    parts[0].dish("petal", [(4.3, 0.10), (4.1, -0.1), (2.5, -0.15), (1.2, -0.1), (0.05, -0.1)], n=100, amp=0.03, lobes=11, lobe=0.03, tint=(0.05, 0.22, 0.20), tip=(0.22, 0.56, 0.36))
    for ring, (count, r, L, W, tilt) in enumerate(((14, 2.9, 1.9, 0.62, 0.30), (12, 2.0, 1.5, 0.52, 0.62))):
        for i in range(count):
            a = TAU * (i + ring * 0.5) / count
            w = Part(f"sway_{0.18 + 0.04 * (i % 3):.2f}_ray", polar(r, a, -0.10 + 0.05 * ring))
            w.petal("petal", L if ring == 0 else L * 0.62, W, (0, 0, 0), (tilt, 0, a - PI / 2), curl=0.12, cup=0.35, ruffle=0.03, tint=((0.16, 0.36, 0.78), (0.86, 0.36, 0.66))[ring], tip=(ICE, CREAM)[ring], vein=0.05, seed=i)
            parts.append(w)
    export("lotus", *parts)

    # Desert: Old Bones, skull pointing at the player. Its targets are its own marrow, seen where the bone is cracked.
    DARK = (0.05, 0.03, 0.03)
    p = Part()
    skull(p, Vector((0, 0.8, 0)), 1.45, 0.0, up=False)
    for s in (-1, 1):
        p.blob("glow_ruby", 0.25, (s * 1.50, 1.45, 1.30), (0.9, 1.1, 0.6), amp=0.05, sub=3)                             # embers for eyes
        p.tube("bone", [(s * 1.5, 2.6, 0.3), (s * 2.9, 3.6, 0.5), (s * 3.7, 5.2, 0.2)], [0.52, 0.36, 0.05], n=14, amp=0.18)  # horns
    for i in range(7):                                              # cracks running out from the broken crown
        a = TAU * (i + 0.3) / 7
        if math.sin(a) > -0.75:
            q = [Vector((0, 2.15, 0)) + polar(0.95 + 0.30 * k, a + 0.16 * (-1) ** k, 1.90 - 0.10 * k * k) for k in range(4)]
            p.tube("chitin", q, [0.07, 0.055, 0.04, 0.01], n=5, steps=8, amp=0.2, tint=DARK)
    for i in range(7):
        p.blob("bone", 0.62 - i * 0.03, (0.15 * math.sin(i), 3.4 + i * 0.75, 0.1), (1.2, 0.72, 0.9), amp=0.2, sub=3, seed=i)
    export("oldbones", p)

    p = Part("pulse_1.6_core")                                      # dried marrow in its skull, in a hole with splintered edges
    p.dish("bone", [(1.62, -0.42), (1.46, -0.06), (1.22, 0.10), (1.04, 0.06), (0.98, -0.20)], n=64, amp=0.09, freq=1.8, lobes=5, lobe=0.05)
    p.dish("chitin", [(1.12, 0.02), (0.98, 0.04), (0.62, -0.10), (0.05, -0.14)], n=48, amp=0.06, tint=DARK)
    p.blob("flesh", 0.60, (0, 0, -0.16), (1.0, 0.95, 0.55), amp=0.18, freq=2.4, tint=(0.42, 0.20, 0.16), sub=4)
    seam(p, [(-0.30, 0.16, 0.14), (-0.08, -0.02, 0.20), (0.10, 0.08, 0.20), (0.30, -0.14, 0.13)])
    for a, l, w in ((0.35, 0.52, 0.17), (1.35, 0.24, 0.22), (2.35, 0.60, 0.15), (3.55, 0.34, 0.20), (4.75, 0.56, 0.16), (5.55, 0.26, 0.21)):
        p.tube("bone", [polar(1.20, a, 0.00), polar(1.10 - l * 0.45, a + 0.06, 0.13), polar(1.06 - l, a + 0.02, 0.12)], [w, w * 0.66, 0.015], n=5, steps=5, amp=0.18, seed=a)
    for i in range(5):                                              # veins of it creep out over the edge
        a = TAU * i / 5 + 0.75
        p.tube("chitin", [polar(0.45, a, 0.10), polar(0.95, a + 0.12, 0.17), polar(1.32, a - 0.05, 0.11), polar(1.62, a + 0.10, -0.12)], [0.07, 0.055, 0.04, 0.01], n=5, steps=10, amp=0.25, tint=DARK)
    export("bonecore", p)

    p = Part()                                                      # the crown that covers it: cracked, with light behind
    p.blob("bone", 1.52, (0, 0, -0.10), (1.0, 0.96, 0.36), amp=0.10, freq=1.6, sub=4)
    for i in range(5):
        a = TAU * i / 5 + 0.5
        q = [polar(0.05 + 0.34 * k, a + 0.30 * (-1) ** k * (k > 0), 0.47 - 0.028 * k * k) for k in range(5)]
        p.tube("chitin", [v - Vector((0, 0, 0.05)) for v in q], [0.17, 0.15, 0.12, 0.09, 0.03], n=6, steps=12, amp=0.25, tint=DARK)
        p.tube("glow_ruby", q, [0.030, 0.034, 0.024, 0.016, 0.004], n=5, steps=12, amp=0.25)
    export("bonecrown", p)

    p = Part("pulse_1.6_core")                                      # the wrist: small bones round a hollow full of marrow
    p.blob("chitin", 0.84, (0, 0, -0.06), (1, 1, 0.80), amp=0.08, sub=3, tint=DARK)
    p.blob("flesh", 0.50, (0, 0, 0.40), (1, 1, 0.62), amp=0.16, freq=2.4, tint=(0.42, 0.20, 0.16), sub=3)
    seam(p, [(-0.22, -0.10, 0.70), (-0.05, 0.02, 0.73), (0.08, -0.05, 0.73), (0.24, 0.09, 0.69)])
    for a, bow in ((0.5, 0.16), (1.75, -0.14)):                     # slivers of bone across it
        d, n = polar(1, a), polar(1, a + PI / 2)
        p.tube("bone", [d * 0.80 + Vector((0, 0, 0.42)), d * 0.30 + n * bow + Vector((0, 0, 0.80)), d * -0.34 + n * bow * 0.4 + Vector((0, 0, 0.79)), d * -0.80 + Vector((0, 0, 0.42))], [0.17, 0.085, 0.075, 0.15], n=7, steps=10, amp=0.25)
    for ring, (n, r, z, k) in enumerate(((7, 0.86, 0.34, 0.33), (8, 0.98, -0.18, 0.38))):
        for i in range(n):
            a = TAU * (i + 0.5 * ring) / n
            p.blob("bone", k * (1 + 0.16 * math.sin(i * 2.6 + ring)), polar(r, a, z), (1.05, 1.05, 0.85), amp=0.20, freq=2.0, sub=3, seed=i + 9 * ring)
    export("bonewrist", p)

    p = Part()                                                      # upper arm: along Y, shoulder up, elbow down
    p.tube("bone", [(0, 2.2, 0), (0.12, 0.7, 0.06), (-0.10, -0.8, 0.06), (0, -2.2, 0)], [0.50, 0.33, 0.31, 0.46], n=14, amp=0.14)
    for y in (-2.25, 2.25):
        for s in (-1, 1):
            p.blob("bone", 0.44, (s * 0.30, y, 0), amp=0.20, sub=3, seed=y + s)
    export("bonearm", p)

    p = Part()                                                      # forearm and claw: elbow at the origin, wrist at -3.7, claws beyond
    for s in (-1, 1):
        p.tube("bone", [(s * 0.20, 0.45 if s > 0 else 0.1, -0.05), (s * 0.44, -1.4, 0.05), (s * 0.36, -2.95, 0)], [0.32, 0.21, 0.32], n=12, amp=0.14)
        p.blob("bone", 0.40, (s * 0.38, -2.95, 0), amp=0.22, sub=3, seed=s)
    p.blob("bone", 0.46, (0, 0.15, -0.05), (1.3, 1, 0.9), amp=0.22, sub=3)
    for k in (-1.5, -0.5, 0.5, 1.5):                                # three bones to a finger, then the claw
        x = lambda t: k * (0.36 + 0.26 * t - 0.16 * t * t)
        for i, (y0, y1, r) in enumerate(((-4.45, -5.25, 0.20), (-5.32, -5.95, 0.17))):
            p.tube("bone", [(x(i), y0, 0.05 + 0.18 * i), (x(i + 0.5), (y0 + y1) / 2, 0.14 + 0.16 * i), (x(i + 1), y1, 0.2 + 0.1 * i)], [r * 1.25, r * 0.8, r * 1.2], n=9, steps=8, amp=0.12)
        p.tube("chitin", [(x(2), -5.98, 0.30), (x(2) * 1.03, -6.45, 0.30), (x(2) * 0.92, -6.95, -0.05)], [0.19, 0.14, 0.012], n=9, steps=8, tint=(0.30, 0.20, 0.14))
    export("boneclaw", p)

    p = Part()                                                      # mountains: the Frost Bloom
    p.dish("rock", [(0.4, -0.6), (3.9, -0.6), (4.3, -0.25), (3.6, 0.02), (2.3, 0.0)], n=90, amp=0.12, freq=1.1, tint=(0.6, 0.64, 0.75))
    whorl(p, "petal", 13, 2.1, 2.7, 0.50, -0.05, 0.10, curl=0.05, cup=0.3, ruffle=0.03, belly=0.5, tint=(0.16, 0.36, 0.72), tip=(0.58, 0.84, 1.0))
    whorl(p, "petal", 13, 2.0, 1.7, 0.40, 0.12, 0.32, phase=0.5, cup=0.3, ruffle=0.03, belly=0.5, tint=(0.30, 0.55, 0.92), tip=(0.80, 0.95, 1.0))
    for i in range(26):
        a = TAU * i / 26
        p.tube("petal", [polar(3.6, a, 0), polar(4.6, a, 0.25), polar(5.2 + 0.5 * (i % 3), a, 0.1)], [0.22, 0.14, 0.01], n=6, steps=5, tint=(0.30, 0.60, 1.0), tip=(0.85, 0.97, 1.0))
    for i in range(24):
        p.blob("glow_moon", 0.06, polar(2.3 + 0.1 * (i % 4), i * 2.4, 0.25), amp=0, sub=1)
    export("frostbloom", p)
    p = Part("pulse_0.5_core")                                      # its core and lids are ice as well
    p.blob("petal", 2.0, (0, 0, 0), (1, 1, 0.40), amp=0.06, freq=1.2, tint=(0.14, 0.34, 0.74), tip=(0.42, 0.72, 1.0), sub=5)
    whorl(p, "petal", 12, 0.75, 1.05, 0.30, 0.50, 0.30, cup=0.35, belly=0.5, tint=(0.34, 0.62, 1.0), tip=(0.85, 0.97, 1.0))
    for i in range(18):
        r = 1.2 + 0.6 * ((i * 0.618) % 1)
        p.blob("glow_moon", 0.05, polar(r, i * 2.4, 0.80 * math.sqrt(max(0, 1 - (r / 2) ** 2)) + 0.03), amp=0, sub=1)
    # Nothing but more leaves of ice, folded over what they hide.
    whorl(p, "petal", 9, 0.92, 0.95, 0.30, 0.62, 2.62, phase=0.5, curl=-0.15, cup=0.35, belly=0.5, tint=(0.30, 0.55, 0.92), tip=(0.80, 0.95, 1.0))
    whorl(p, "petal", 6, 0.55, 0.60, 0.22, 0.80, 2.45, curl=-0.15, cup=0.35, belly=0.5, tint=(0.40, 0.66, 1.0), tip=(0.85, 0.97, 1.0))
    seam(p, [polar(0.75, 0.3, 0.90), polar(0.55, 0.5, 1.02), polar(0.40, 0.3, 1.10), polar(0.15, 0.6, 1.16)], "glow_moon")
    export("frostcore", p)
    p = Part()
    for k in range(3):
        p.petal("petal", 4.5 - k * 0.5, 0.95 - k * 0.12, (-0.55 - k * 0.38, -2.25 + k * 0.25, k * 0.07), (0, 0.10, 0.0), curl=0.0, cup=0.22, ruffle=0.05, belly=0.5, thick=0.10, tint=(0.10, 0.28, 0.66), tip=(0.52, 0.80, 1.0), vein=0.06, nu=30)
    for i in range(11):
        t = -0.88 + 1.76 * i / 10
        p.tube("petal", [(0.12 - 0.35 * t * t, t * 1.9, 0.12), (0.45 - 0.4 * t * t, t * 2.0, 0.26), (0.72 - 0.45 * t * t, t * 2.08, 0.20)], [0.10, 0.07, 0.01], n=6, steps=5, tint=(0.40, 0.70, 1.0), tip=(0.9, 0.98, 1.0))
    export("lid_frost", p)

    p = Part("pulse_1.0_core")                                      # the lotus has folded its innermost petals, among feelers
    p.blob("flesh", 1.35, (0, 0, -0.1), (1, 1, 0.5), amp=0.08, freq=1.5, tint=(0.25, 0.42, 0.95), tip=(0.55, 0.62, 1.0))
    for i in range(22):
        a = TAU * i / 22
        p.tube("petal", [polar(1.15, a, 0.25), polar(1.05, a + 0.15, 0.62), polar(1.30, a + 0.34, 0.86), polar(1.52 + 0.1 * (i % 2), a + 0.40, 0.70)], [0.12, 0.10, 0.08, 0.05], n=8, steps=10, tint=(0.20, 0.42, 0.78), tip=(1.0, 0.62, 0.82))
        p.blob("petal", 0.09, polar(1.52 + 0.1 * (i % 2), a + 0.40, 0.70), amp=0.05, sub=2, tint=(1.0, 0.72, 0.86))
    whorl(p, "petal", 9, 1.02, 0.98, 0.30, 0.34, 2.50, curl=-0.20, cup=0.4, tint=(0.20, 0.42, 0.78), tip=(1.0, 0.62, 0.78))
    whorl(p, "petal", 6, 0.62, 0.58, 0.20, 0.62, 2.30, phase=0.5, curl=-0.20, cup=0.4, tint=(0.25, 0.42, 0.95), tip=(1.0, 0.72, 0.86))
    seam(p, [polar(0.80, 1.4, 0.72), polar(0.60, 1.6, 0.86), polar(0.40, 1.4, 0.95), polar(0.15, 1.7, 1.00)], "glow_violet")
    export("lotuscore", p)


def logo():
    c = bpy.data.curves.new("t", "FONT")
    c.body = "DIASTOLE"
    c.align_x, c.align_y = "CENTER", "CENTER"
    c.extrude, c.bevel_depth, c.bevel_resolution, c.offset = 0.16, 0.10, 4, 0.02
    c.size, c.space_character, c.resolution_u = 3.3, 1.12, 16
    o = bpy.data.objects.new("t", c)
    bpy.context.scene.collection.objects.link(o)
    r = o.modifiers.new("r", "REMESH")
    r.mode, r.voxel_size = "VOXEL", 0.045
    s = o.modifiers.new("s", "SMOOTH")
    s.iterations, s.factor = 10, 0.5
    bpy.context.view_layer.update()
    me = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    bpy.data.objects.remove(o)
    p = Part()
    verts = [v.co + v.normal * 0.05 * fbm(v.co, 1.5, 2) for v in me.vertices]
    ys = [v.y for v in verts]
    lo, hi = min(ys), max(ys)
    p.add("petal", verts, [tuple(f.vertices) for f in me.polygons], [lerp((0.86, 0.36, 0.22), (1.0, 0.94, 0.74), (v.y - lo) / (hi - lo)) for v in verts])
    x0, x1 = min(v.x for v in verts), max(v.x for v in verts)
    for k in range(2):                                              # vines threading the letters
        q = [(x0 - 0.5 + (x1 - x0 + 1) * i / 16, -1.25 + 0.42 * math.sin(i * 1.25 + k * 2.4), 0.30 * math.cos(i * 1.25 + k * 2.4) + 0.1) for i in range(17)]
        p.tube("bark", q, [0.04, 0.12, 0.10, 0.12, 0.04], n=10, tint=(0.7, 1.05, 0.5))
        for i in range(1, 16, 1):
            a = i * 2.1 + k
            p.petal("petal", 0.55, 0.14, q[i], (0.4, 0, a), curl=0.2, tint=LEAF, tip=LIME, nu=10, nv=6, seed=i)
            if i % 4 == k + 1:
                p.blob("glow_amber" if k else "glow_teal", 0.09, (q[i][0], q[i][1], q[i][2] + 0.2), amp=0, sub=2)
    export("logo", p)


# --- the settings ---------------------------------------------------------------

def on(c, r, x, y, lift=1.02):
    """A point on the front of a ball stretched to the radii `r`, `x` and `y` from -1 to 1 across it."""
    z = math.sqrt(max(0.0, 1 - x * x - y * y))
    return Vector((c[0] + x * r[0] * lift, c[1] + y * r[1] * lift, c[2] + z * r[2] * lift))


def chambers():
    """A heart that is a fruit. Each of its four chambers beats by itself, has veins that light up, and feeds one group of settings."""
    # Centre, radii, turn and where the vessel ends that leads to the group beside it.
    rooms = [((-0.80, 0.80, 0.05), (0.78, 0.66, 0.66), 0.35, (-4.6, 1.75), "glow_teal"), ((-0.52, -0.62, 0.0), (0.96, 1.42, 0.92), 0.26, (-4.6, -1.05), "glow_violet"),
             ((0.84, 0.76, 0.0), (0.82, 0.62, 0.64), -0.35, (4.6, 1.75), "glow_ruby"), ((0.58, -0.56, -0.12), (0.92, 1.34, 0.86), -0.30, (4.6, -1.05), "glow_amber")]
    parts = []
    b = Part()
    for i, (c, r, turn, end, glow) in enumerate(rooms):
        s = -1 if c[0] < 0 else 1
        low = i % 2
        p = Part(f"chamber_{i}", c)
        p.blob("flesh", 1.0, (0, 0, 0), r, amp=0.10, freq=1.7, seed=i * 3.1, ribs=9 if low else 6, rib=0.035 if low else 0.07, rot=(0, 0, turn), sub=5,
               tint=(0.62, 0.20, 0.30) if low else (0.80, 0.34, 0.36), tip=(1.0, 0.62, 0.52) if low else (1.0, 0.74, 0.58))
        parts.append(p)
        # Veins that fork over the front of the chamber, on a node of their own.
        v = Part(f"light_{i}", c)
        turned = lambda x, y: euler((0, 0, turn)) @ on((0, 0, 0), [k * (1.065 if low else 1.045) for k in r], x, y)
        trunk = [(-s * 0.10, 0.86), (-s * 0.04, 0.52), (s * 0.05, 0.16), (-s * 0.02, -0.22), (s * 0.04, -0.60)] if low else [(-s * 0.55, -0.38), (-s * 0.20, -0.10), (s * 0.18, 0.10), (s * 0.55, 0.16)]
        v.tube(glow, [turned(*q) for q in trunk], [0.052, 0.044, 0.034, 0.012], n=8, amp=0.12, steps=26)
        for k, q in enumerate(trunk[1:]):
            for side in (-1, 1):
                a = (side * 0.95 - PI / 2) if low else (side * 1.0 + (0 if s > 0 else PI))
                l = (0.52 - 0.08 * k) if low else 0.34
                w = [q, (q[0] + l * 0.45 * math.cos(a), q[1] + l * 0.40 * math.sin(a)), (q[0] + l * math.cos(a + side * 0.25), q[1] + l * 0.70 * math.sin(a + side * 0.25))]
                v.tube(glow, [turned(*x) for x in w], [0.030, 0.022, 0.006], n=6, amp=0.1, steps=12)
                v.blob(glow, 0.034, turned(*w[-1]), amp=0, sub=2)
        parts.append(v)
        # The vessel to the group beside it, half root and half artery, with lights that run along it.
        y1 = end[1]
        way = [(c[0] + s * r[0] * 0.45, c[1] + 0.05, -0.20), (s * 1.75, c[1] * 0.65 + y1 * 0.35 + 0.10, -0.12), (s * 2.6, y1 + (0.20 if low else -0.10), -0.30), (s * 3.6, y1 - 0.06, -0.42), (end[0], y1, -0.55)]
        b.tube("flesh", way, [0.34, 0.24, 0.17, 0.15, 0.15], n=16, amp=0.10, seed=i, steps=44, tint=(0.72, 0.28, 0.30), tip=(0.62, 0.34, 0.24))
        twine = [Vector(q) + Vector((0, 0.24 * math.sin(k * 2.2 + i), 0.24 * math.cos(k * 2.2 + i))) * (1 - 0.12 * k) for k, q in enumerate(spline(way, 9))]
        b.tube("bark", twine, [0.075, 0.07, 0.05, 0.05], n=8, seed=i + 4, steps=60, tint=(1.0, 0.95, 0.6))
        for k, q in enumerate(twine[2:9]):
            b.petal("petal", 0.42 - 0.02 * k, 0.13, q, (0.55, 0, -s * (1.0 + 0.9 * (-1) ** k)), curl=0.20, tint=LEAF, tip=LIME, nu=10, nv=6, seed=k + i)
        path = spline([Vector(q) + Vector((0, 0.02, r)) for q, r in zip(way, (0.36, 0.27, 0.19, 0.16, 0.16))], 40)
        for k in range(12):
            q = path[7 + int(k * 2.75)]
            d = Part(f"vein_{i}_{k}", q)
            d.blob(glow, 0.070 - 0.002 * k, (0, 0, 0), (1.35, 0.85, 0.8), amp=0.05, sub=2)
            parts.append(d)
    # The groove between the chambers: a root with leaves and buds holds the fruit together.
    seam = [(-0.10, 1.05, 0.62), (0.04, 0.55, 0.80), (0.10, 0.02, 0.92), (0.05, -0.60, 0.90), (0.02, -1.25, 0.66), (-0.02, -1.90, 0.18)]
    b.tube("bark", seam, [0.12, 0.11, 0.09, 0.08, 0.06, 0.03], n=10, amp=0.16, steps=40, tint=(1.05, 0.90, 0.58))
    for s in (-1, 1):
        b.tube("bark", [(0.02, 0.42, 0.84), (s * 0.45, 0.24, 0.88), (s * 0.95, 0.16, 0.66), (s * 1.42, 0.22, 0.18)], [0.09, 0.075, 0.06, 0.03], n=9, amp=0.16, seed=s, steps=26, tint=(1.05, 0.90, 0.58))
    for k, (x, y, z, a) in enumerate(((0.06, 0.40, 0.92, 0.9), (0.06, 0.42, 0.92, -0.9), (0.08, -0.50, 0.98, 1.9), (0.06, -0.52, 0.98, -2.1), (-0.05, 1.0, 0.72, 0.5), (-0.05, 1.0, 0.72, -0.6), (0.0, -1.30, 0.70, 2.4), (0.0, -1.30, 0.70, -2.4))):
        b.petal("petal", 0.50 - 0.03 * k, 0.17, (x, y, z), (0.35, 0, a), curl=0.10, cup=0.35, tint=LEAF, tip=LIME, nu=12, nv=8, seed=k)
    b.blob("petal", 0.11, (0.04, 0.42, 0.98), amp=0.10, sub=3, tint=GOLD, tip=CREAM)
    b.blob("flesh", 0.95, (0, 0.05, -0.35), (1.25, 1.35, 0.7), amp=0.10, tint=(0.40, 0.13, 0.18))
    # Great vessels: cut stems that have sprouted again.
    for k, (q, r) in enumerate((([(-0.30, 0.95, 0.0), (-0.42, 1.55, 0.10), (-0.95, 2.05, 0.05), (-1.45, 2.02, -0.15)], [0.34, 0.31, 0.27, 0.25]),
                                ([(0.16, 0.95, 0.15), (0.20, 1.65, 0.22), (0.02, 2.30, 0.08)], [0.36, 0.33, 0.29]),
                                ([(0.62, 0.90, -0.10), (0.78, 1.55, -0.05), (1.22, 1.98, -0.12)], [0.29, 0.26, 0.23]))):
        b.tube("flesh", q, r, n=22, amp=0.09, seed=k + 9, steps=26, tint=(0.80, 0.34, 0.34), tip=(1.0, 0.66, 0.50))
        end, d = Vector(q[-1]), (Vector(q[-1]) - Vector(q[-2])).normalized()
        side = d.cross(Vector((0, 0, 1))).normalized()
        b.blob("pith", r[-1] * 1.04, end, (1, 1, 1), amp=0.08, sub=3, tint=(1.0, 0.72, 0.50))
        for i in range(7):
            t = (i - 3) / 3
            a = math.atan2(d.y, d.x) - PI / 2 + t * 1.15
            b.petal("petal", 0.62 - 0.14 * abs(t), 0.17, end + side * t * r[-1] * 0.6 + Vector((0, 0, 0.10 - 0.06 * abs(t))), (0.30, 0, a), curl=0.16, cup=0.3, tint=LEAF, tip=LIME if i % 2 else GOLD, nu=12, nv=8, seed=i + k * 5)
    # Fine roots at the tip.
    for i in range(7):
        a = -PI / 2 + (i - 3) * 0.24
        b.tube("bark", [(0.02 * i - 0.06, -1.78, 0.05), (0.40 * math.cos(a), -1.95 + 0.42 * math.sin(a), 0.08), (0.85 * math.cos(a) + 0.08 * math.sin(i * 2), -1.95 + (0.75 + 0.2 * (i % 2)) * math.sin(a), 0.0)], [0.075, 0.045, 0.008], n=7, seed=i, tint=(1.0, 0.88, 0.62))
    export("chambers", b, *parts)


def bough():
    """The branch that all regions of the living world hang from. Each `hook_<number>` is a node where the game hangs a drop."""
    n, rnd = 7, random.Random(5)
    line = lambda x: Vector((x, 0.75 * math.sin(x * 0.24 + 0.9) + 0.22 * math.sin(x * 0.71), 0.35 * math.sin(x * 0.33)))
    thick = lambda x: 0.92 - 0.011 * (x + 26)
    b = Part()
    way = [line(-26 + 52 * i / 26) for i in range(27)]
    b.tube("bark", way, [thick(q.x) for q in way], n=26, amp=0.20, freq=1.3, seed=2, steps=230, tint=(0.98, 0.84, 0.58), tip=(1.0, 0.92, 0.66))
    for k in range(3):                                              # thinner ones have wound themselves around it
        q = [p + Vector((0, math.cos(i * 0.80 + k * 2.1), math.sin(i * 0.80 + k * 2.1))) * (thick(p.x) * 1.12) for i, p in enumerate(way)]
        b.tube("bark", q, [0.20 - 0.03 * k, 0.24 - 0.03 * k, 0.17, 0.21 - 0.03 * k, 0.14], n=11, amp=0.18, seed=k + 6, steps=200, tint=((0.80, 1.05, 0.46), (1.0, 0.78, 0.5), (0.72, 0.98, 0.42))[k])
    parts = []
    for i in range(n):
        x = (i - (n - 1) / 2) * 6.1
        c = line(x)
        h = Part(f"hook_{i}", c + Vector((0, -thick(x) * 0.62, 0.42)))
        h.blob("bark", 0.42, (0, 0.10, -0.05), (1.25, 0.95, 0.9), amp=0.26, seed=i, sub=3, tint=(1.0, 0.86, 0.6))
        h.tube("bark", [(-0.75, 0.50, -0.10), (-0.34, 0.12, 0.12), (0.0, -0.12, 0.16), (0.05, -0.42, 0.05)], [0.10, 0.17, 0.20, 0.17], n=11, amp=0.16, seed=i, tint=(0.98, 0.90, 0.56))
        for j in range(5):
            a = -PI / 2 + (j - 2) * 0.62
            h.petal("petal", 1.45 - 0.16 * abs(j - 2), 0.36, (0.10 * (j - 2), 0.22, 0.16), (0.30, 0, a + PI / 2 + PI), curl=-0.14, cup=0.30, tint=LEAF, tip=LIME, nu=14, nv=8, seed=i * 5 + j)
        parts.append(h)
    for i in range(46):                                             # moss on its back, and leaves along it
        x = -25 + 50 * ((i * 0.618) % 1)
        c, r = line(x), thick(x)
        b.blob("moss", 0.42 + 0.30 * rnd.random(), c + Vector((0, r * 0.78, 0.25 * rnd.uniform(-1, 1))), (1.7, 0.55, 1.0), amp=0.42, freq=3, sub=3, seed=i, tint=(0.95, 1.1, 0.62))
    for i in range(64):
        x = -25 + 50 * (i + 0.6 * rnd.random()) / 64
        c, r, up = line(x), thick(x), i % 3 != 0
        a = rnd.uniform(-0.95, 0.95) + (0 if up else PI)
        if not up and abs((x + 18.3 + 3.05) % 6.1 - 3.05) < 1.6:    # not over a drop
            continue
        b.petal("petal", rnd.uniform(0.95, 1.85), rnd.uniform(0.24, 0.42), c + Vector((0, r * (0.6 if up else -0.6), 0.35)), (rnd.uniform(0.15, 0.7), 0, a), curl=rnd.uniform(-0.22, 0.05), cup=0.30, tint=LEAF, tip=LIME if i % 4 else GOLD, nu=12, nv=7, seed=i)
    for i, (x, k, tint, tip) in enumerate(((-21.4, 1.05, MAGENTA, ROSE), (-15.0, 0.72, ROSE, CREAM), (-8.7, 0.90, RUST, GOLD), (-3.0, 0.66, MAGENTA, ROSE), (3.4, 0.95, ROSE, CREAM), (9.0, 0.70, RUST, GOLD), (15.4, 0.86, MAGENTA, ROSE), (21.2, 1.0, ROSE, CREAM))):
        q = Part("tmp")
        whorl(q, "petal", 8, 0.18 * k, 0.95 * k, 0.32 * k, 0.0, 0.30, curl=0.12, tint=tint, tip=tip, nu=12, nv=6)
        whorl(q, "petal", 6, 0.14 * k, 0.60 * k, 0.24 * k, 0.12, 0.70, phase=0.5, curl=0.10, tint=tip, tip=CREAM, nu=12, nv=6)
        q.blob("glow_amber", 0.15 * k, (0, 0, 0.26 * k), amp=0.05, sub=3)
        graft(b, q, Matrix.Translation(line(x) + Vector((0, 0.62 * thick(x), 0.62))) @ Matrix.Rotation(-0.35, 4, "X"))
    for i in range(20):                                             # tendrils that found nothing to hold
        x = -24 + 48 * ((i * 0.618 + 0.2) % 1)
        if abs((x + 18.3 + 3.05) % 6.1 - 3.05) < 1.5:
            continue
        c, l = line(x) - Vector((0, thick(x) * 0.7, -0.2)), rnd.uniform(1.2, 2.9)
        b.tube("bark", [c, c + Vector((0.2, -l * 0.5, 0.1)), c + Vector((-0.1, -l * 0.9, 0.2)), c + Vector((0.24, -l * 1.05, 0.25)), c + Vector((0.30, -l * 0.82, 0.3))], [0.07, 0.05, 0.035, 0.03, 0.012], n=7, amp=0.1, steps=34, tint=(0.70, 1.0, 0.42), tip=LIME)
        b.blob("glow_teal" if i % 2 else "glow_amber", 0.075, c + Vector((0.30, -l * 0.82, 0.3)), amp=0, sub=2)
    export("bough", b, *parts)


def cradles():
    """Three flowers of the healed land, each with a gift inside. They face the camera on a stem that comes up from below the picture.
    The game folds the petals up around the gift, so they are made wide open: `fold_<ring>_<number>`. `wick_` are the stamens, `kernel` the light."""
    kinds = (
        # rings: how many petals, how far out they start, length, width, how much they stand up, colour at the base and at the tip
        dict(rings=((13, 0.52, 1.42, 0.30, 0.16, (0.92, 0.20, 0.08), GOLD), (11, 0.44, 1.05, 0.25, 0.52, (0.98, 0.42, 0.08), CREAM)), glow="glow_amber", wicks=16, reach=0.62, belly=0.52, cup=0.40, heart=(0.55, 0.22, 0.10), stem=(0.85, 1.05, 0.45)),
        dict(rings=((8, 0.50, 1.50, 0.62, 0.10, MAGENTA, ROSE), (8, 0.46, 1.22, 0.50, 0.40, (0.86, 0.22, 0.46), CREAM), (5, 0.40, 0.72, 0.32, 0.86, ROSE, CREAM)), glow="glow_violet", wicks=9, reach=0.74, belly=0.66, cup=0.34, heart=PLUM, stem=(0.70, 0.85, 0.50)),
        dict(rings=((10, 0.52, 1.48, 0.40, 0.12, (0.05, 0.42, 0.44), (0.70, 1.0, 0.92)), (5, 0.42, 0.92, 0.34, 0.58, DUSK, ICE)), glow="glow_teal", wicks=34, reach=1.02, belly=0.56, cup=0.28, heart=DUSK, stem=(0.55, 0.95, 0.70)),
    )
    for k, f in enumerate(kinds):
        s = (-1, 1, 1)[k]
        b = Part()
        # Stem, leaves and calyx.
        stem = [(0, 0, -0.42), (s * 0.10, -1.10, -0.62), (s * 0.42, -2.70, -0.72), (s * 0.16, -4.60, -0.90), (s * 0.30, -8.2, -1.10)]
        b.tube("bark", stem, [0.24, 0.17, 0.16, 0.20, 0.26], n=14, amp=0.12, seed=k, steps=50, tint=f["stem"], tip=(1.0, 0.95, 0.6))
        way = spline(stem, 12)
        b.tube("bark", [Vector(q) + Vector((0.20 * math.cos(j * 1.5), 0, 0.20 * math.sin(j * 1.5))) for j, q in enumerate(way[1:])], [0.05, 0.055, 0.05, 0.02], n=7, seed=k + 3, steps=70, tint=(0.8, 1.0, 0.45))
        for j, q in enumerate(way[3:11]):
            side = (-1) ** j
            b.petal("petal", 1.55 - 0.10 * j, 0.36, q, (0.42, side * 0.25, -side * (0.95 + 0.12 * (j % 3))), curl=-0.16, cup=0.32, ruffle=0.05, belly=0.55, tint=LEAF, tip=LIME, seed=j + k)
        for j in range(9):
            a = TAU * (j + 0.5) / 9
            b.petal("petal", 1.30, 0.26, polar(0.36, a, -0.34), (-0.12, 0, a - PI / 2), curl=-0.10, cup=0.35, belly=0.45, tint=LEAF, tip=LIME, nu=14, nv=8, seed=j)
        # The hollow that holds the gift.
        b.dish("petal", [(0.05, 0.02), (0.30, 0.00), (0.52, 0.06), (0.60, 0.16), (0.56, 0.02), (0.36, -0.36), (0.05, -0.44)], n=48, amp=0.06, lobes=13, lobe=0.05, tint=f["heart"], tip=(1.0, 0.86, 0.62))
        for j in range(60):                                         # seeds in the spiral of a sunflower
            r = 0.055 * math.sqrt(j + 0.5)
            b.blob("petal", 0.026 + 0.0022 * math.sqrt(j), polar(r, j * 2.39996, 0.07), (1, 1, 0.8), amp=0, sub=1, tint=f["heart"], tip=GOLD)
        parts = []
        for ring, (n, r, long, wide, up, lo, hi) in enumerate(f["rings"]):
            for i in range(n):
                a = TAU * (i + 0.5 * ring) / n + 0.05 * math.sin(i * 2.7 + k)
                p = Part(f"fold_{ring}_{i}", polar(r, a, -0.10 + 0.07 * ring))
                p.petal("petal", long * (1 + 0.06 * math.sin(i * 1.9 + k)), wide, (0, 0, 0), (up, 0.10 * math.sin(i * 1.3), a - PI / 2), curl=0.10, cup=f["cup"], ruffle=0.05, belly=f["belly"], tint=lo, tip=hi, vein=0.045, nu=24, nv=12, seed=i + 7 * ring)
                parts.append(p)
        for i in range(f["wicks"]):                                 # stamens, with light at their ends
            a = TAU * i / f["wicks"] + 0.08 * math.sin(i * 3.1)
            l = f["reach"] * (1 + 0.14 * math.sin(i * 2.3))
            w = Part(f"wick_{i}", polar(0.50, a, 0.05))
            d = lambda u, z: polar(l * u, a + 0.10 * math.sin(i) * u, z)
            w.tube("petal", [d(0, 0), d(0.35, 0.34), d(0.75, 0.50), d(1.0, 0.44)], [0.020, 0.016, 0.013, 0.012], n=5, steps=12, amp=0.05, tint=lerp(f["heart"], CREAM, 0.4), tip=CREAM)
            w.blob(f["glow"], 0.050 if f["wicks"] < 20 else 0.034, d(1.0, 0.45), (1, 1, 1.3), amp=0.05, sub=2)
            parts.append(w)
        c = Part("kernel", (0, 0, 0.10))
        c.dish(f["glow"], [(0.44, 0.00), (0.50, 0.035), (0.54, 0.00)], n=48, amp=0.03, lobes=13, lobe=0.05)
        parts.append(c)
        export(f"cradle_{k}", b, *parts)


STEPS = 7

def joint(i):
    """Where the stalk of `regrowth` has a knot. It winds a little, like everything that looks for light."""
    return Vector((0.34 * math.sin(i * 1.25 + 0.3) * min(1, i / 2), 0.42 + 0.735 * i, 0.16 * math.cos(i * 1.7)))


def regrowth():
    """After a flight: a clod of earth, and what grows on it, seen from the side. The game lets it grow as far as the flight got, a knot for
    every region: `stem_<n>` grows out of the end of the one before, `leaf_<n>_<side>` and `berry_<n>` sit at its upper end, `tip` rides
    on top, and at the very end `cup`, `fold_<ring>_<number>` and `kernel` are the flower."""
    b = Part()
    rnd = random.Random(5)
    b.blob("bark", 1.0, (0, -0.42, -0.1), (2.15, 0.86, 1.25), amp=0.30, freq=1.7, seed=2, tint=(0.42, 0.30, 0.20), tip=(0.62, 0.44, 0.28), sub=5)
    b.blob("moss", 1.0, (0, -0.10, -0.05), (2.30, 0.52, 1.38), amp=0.22, freq=2.2, seed=4, tint=(0.80, 1.10, 0.45), tip=(1.1, 1.35, 0.6), sub=5)
    for i in range(17):                                             # what holds it together, and now hangs in the air
        x = (i / 16 - 0.5) * 3.5
        l = (1.0 + 0.9 * rnd.random()) * (1 - 0.30 * abs(x) / 1.75)
        z, s = rnd.uniform(-0.4, 0.75), rnd.uniform(-0.35, 0.35)
        y = -0.80 * math.sqrt(max(0.1, 1 - (x / 2.3) ** 2))
        b.tube("bark", [(x * 0.92, y + 0.25, z), (x, y - 0.25 * l, z + 0.05), (x + s, y - 0.65 * l, z), (x + s * 0.4, y - l, z + 0.1)], [0.10, 0.065, 0.035, 0.008], n=8, amp=0.18, seed=i, steps=20, tint=(0.9, 0.7, 0.5))
    top = lambda x, z: -0.12 + 0.50 * math.sqrt(max(0.0, 1 - (x / 2.35) ** 2 - ((z + 0.05) / 1.45) ** 2))
    for i in range(150):                                            # grass
        x, z = rnd.uniform(-2.15, 2.15), rnd.uniform(-0.7, 1.05)
        if (x / 2.2) ** 2 + (z / 1.3) ** 2 < 0.95:
            b.petal("petal", rnd.uniform(0.22, 0.52), 0.032, (x, top(x, z) - 0.06, z), (rnd.uniform(-0.1, 0.5), 0, rnd.uniform(-0.6, 0.6)), curl=0.3, cup=0.4, ruffle=0.0, vein=0.0, nu=6, nv=2, tint=LEAF, tip=LIME, seed=i)
    for x, z, h, r in ((-1.55, 0.72, 0.50, 0.25), (-1.86, 0.52, 0.32, 0.17), (1.42, 0.85, 0.40, 0.22), (1.70, 0.60, 0.62, 0.27), (1.20, 0.98, 0.22, 0.13)):
        y = top(x, z) - 0.08
        b.tube("pith", [(x, y, z), (x + 0.04, y + h * 0.5, z), (x, y + h, z)], [r * 0.34, r * 0.24, r * 0.26], n=10, steps=8, tint=BONE)
        b.dish("pith", [(0.02, 0.55 * r), (0.45 * r, 0.48 * r), (0.85 * r, 0.16 * r), (r, -0.10 * r), (0.8 * r, -0.13 * r), (0.2 * r, -0.05 * r)], (x, y + h, z), (-PI / 2 + 0.25, 0, 0.1), n=32, amp=0.07, freq=2.5, seed=r * 9, tint=(0.80, 0.26, 0.12), tip=(1.0, 0.72, 0.40))
    for i, (x, z) in enumerate(((-0.95, 1.0), (0.72, 1.12), (0.10, 1.22), (2.0, 0.2), (-2.05, 0.1))):
        whorl_at = Vector((x, top(x, z) + 0.12, z))
        for k in range(6):
            b.petal("petal", 0.17, 0.065, whorl_at, (0.35, 0, TAU * k / 6 + i), curl=0.2, tint=(1.0, 0.92, 0.70) if i % 2 else (0.95, 0.52, 0.72), tip=WHITE, vein=0.0, nu=6, nv=4)
        b.blob("glow_amber", 0.036, whorl_at + Vector((0, 0, 0.03)), amp=0, sub=1)
    export("clod", b)

    parts = [Part()]
    for i in range(STEPS):
        a, z = joint(i), joint(i + 1)
        thick = lambda k: 0.155 - 0.011 * k
        s = Part(f"stem_{i}", a)
        mid = (z - a) / 2 + Vector((0.07 * (-1) ** i, 0, 0.05))
        s.tube("petal", [(0, -0.05, 0), mid, z - a], [thick(i), thick(i) * 0.86, thick(i + 1)], n=14, amp=0.10, seed=i, steps=16, tint=(0.46, 0.60, 0.20), tip=(0.66, 0.80, 0.30))
        s.blob("petal", thick(i + 1) * 1.18, z - a, (1, 0.8, 1), amp=0.10, sub=3, tint=(0.62, 0.70, 0.28), seed=i)
        s.tube("bark", [(z - a) * k / 5 + Vector((0.10 * math.cos(k * 1.6 + i), 0, 0.10 * math.sin(k * 1.6 + i))) for k in range(6)], [0.028] * 6, n=6, steps=26, amp=0.1, tint=(0.9, 1.0, 0.5))
        parts.append(s)
        for side in (0, 1):
            d = -1 if side else 1
            l = Part(f"leaf_{i}_{side}", z + Vector((d * 0.05, 0, 0.03)))
            long = 1.18 - 0.075 * i + 0.10 * math.sin(i * 2.1 + side)
            l.petal("petal", long, 0.30 - 0.014 * i, (0, 0, 0), (0.26, 0, -d * (1.12 - 0.05 * i + 0.10 * math.sin(i + side))), curl=-0.16, cup=0.22, ruffle=0.05, belly=0.5, tint=LEAF, tip=LIME, vein=0.05, nu=22, nv=10, seed=i + 9 * side)
            parts.append(l)
        f = Part(f"berry_{i}", z + Vector((0.0, -0.02, 0.19)))
        f.blob("glow_amber", 0.125, (0, 0, 0), (1, 1.1, 1), amp=0.05, sub=3, seed=i)
        for k in range(5):
            f.petal("petal", 0.21, 0.065, (0, 0, -0.08), (0.55, 0, TAU * k / 5), curl=0.5, tint=(0.95, 0.42, 0.12), tip=GOLD, vein=0.0, nu=8, nv=4)
        parts.append(f)
    t = Part("tip", joint(0))                                       # two first leaves and something between them that wants to go on
    for d in (-1, 1):
        t.petal("petal", 0.46, 0.15, (0, 0.02, 0.02), (0.30, 0, -d * 0.72), curl=0.25, cup=0.35, tint=LIME, tip=(0.92, 1.0, 0.55), vein=0.03, nu=12, nv=6)
    t.blob("glow_teal", 0.085, (0, 0.17, 0.05), (0.8, 1.6, 0.8), amp=0.05, sub=3)
    parts.append(t)
    top = joint(STEPS) + Vector((0, 0.42, 0.10))
    c = Part("cup", joint(STEPS))
    c.tube("petal", [(0, -0.05, 0), (0.02, 0.2, 0.0), (0, 0.42, 0.02)], [0.09, 0.10, 0.16], n=12, tint=(0.60, 0.72, 0.28))
    for k in range(9):
        a = TAU * (k + 0.5) / 9
        c.petal("petal", 0.92, 0.17, Vector((0, 0.42, 0.0)) + polar(0.18, a, -0.06), (-0.08, 0, a - PI / 2), curl=-0.10, cup=0.35, belly=0.45, tint=LEAF, tip=LIME, nu=12, nv=6, seed=k)
    c.dish("petal", [(0.05, 0.0), (0.26, 0.0), (0.38, 0.06), (0.42, 0.02), (0.30, -0.18), (0.05, -0.24)], (0, 0.42, 0.10), n=36, amp=0.06, lobes=9, lobe=0.05, tint=(0.62, 0.10, 0.10), tip=(1.0, 0.80, 0.55))
    parts.append(c)
    for ring, (n, r, long, wide, up, lo, hi) in enumerate(((11, 0.34, 1.22, 0.33, 0.10, (0.90, 0.12, 0.10), (1.0, 0.62, 0.30)), (9, 0.30, 0.95, 0.29, 0.40, (0.98, 0.30, 0.14), GOLD), (6, 0.24, 0.58, 0.20, 0.80, (1.0, 0.55, 0.24), CREAM))):
        for i in range(n):
            a = TAU * (i + 0.5 * ring) / n + 0.05 * math.sin(i * 2.7)
            p = Part(f"fold_{ring}_{i}", top + polar(r, a, 0.05 * ring))
            p.petal("petal", long * (1 + 0.06 * math.sin(i * 1.9)), wide, (0, 0, 0), (up, 0.10 * math.sin(i * 1.3), a - PI / 2), curl=0.10, cup=0.34, ruffle=0.06, belly=0.6, tint=lo, tip=hi, vein=0.045, nu=20, nv=10, seed=i + 7 * ring)
            parts.append(p)
    k = Part("kernel", top + Vector((0, 0, 0.16)))                  # a small heart, with two vessels
    k.blob("flesh", 0.24, (-0.06, 0.03, 0.02), (0.95, 1.15, 0.9), amp=0.10, seed=3, tint=(1.0, 0.45, 0.42))
    k.blob("flesh", 0.20, (0.11, 0.07, 0.02), (0.9, 1.05, 0.9), amp=0.10, seed=7, tint=(1.0, 0.55, 0.48))
    k.blob("glow_ruby", 0.085, (0.02, -0.02, 0.21), (1, 1.2, 0.6), amp=0.05, sub=3)
    for d in (-1, 1):
        k.tube("flesh", [(d * 0.05, 0.18, 0), (d * 0.10, 0.34, 0.03), (d * 0.22, 0.40, 0.05)], [0.07, 0.055, 0.045], n=9, tint=(0.95, 0.60, 0.55))
    parts.append(k)
    export("regrowth", *parts)


def handful():
    """A controller that has grown: a gourd with two handles, mushrooms for sticks, berries for buttons and pods for triggers.
    Every button is a node called key_<name>, with the name it has in the settings file."""
    b = Part()
    b.mass("petal", [(-1.75, 0.35, 0, 0.95), (1.75, 0.35, 0, 0.95), (0, 0.55, -0.05, 0.80), (-0.9, 0.5, -0.02, 0.86), (0.9, 0.5, -0.02, 0.86), (0, -0.05, -0.05, 0.62), (-0.85, -0.30, 0.02, 0.66), (0.85, -0.30, 0.02, 0.66),
                     ([(-1.95, 0.2, 0), (-2.35, -0.8, 0.02), (-2.42, -1.75, 0.0), (-2.15, -2.25, -0.05)], [0.86, 0.70, 0.52, 0.40]),
                     ([(1.95, 0.2, 0), (2.35, -0.8, 0.02), (2.42, -1.75, 0.0), (2.15, -2.25, -0.05)], [0.86, 0.70, 0.52, 0.40])],
           voxel=0.075, amp=0.045, freq=1.5, tint=(0.40, 0.46, 0.20), tip=(0.86, 0.86, 0.50), smooth=12)
    # Stripes of a gourd: thin roots that run over the handles.
    for s in (-1, 1):
        for k in range(3):
            x = 2.02 + 0.30 * (k - 1)
            b.tube("bark", [(s * (x - 0.35), 0.10 - 0.1 * k, 0.86 - 0.10 * abs(k - 1)), (s * (x + 0.12), -0.85, 0.72 - 0.12 * abs(k - 1)), (s * (x * 0.55 + 1.08), -1.75, 0.52 - 0.08 * abs(k - 1)), (s * 2.14, -2.36, 0.05)], [0.012, 0.05, 0.045, 0.02], n=7, amp=0.2, steps=26, seed=k, tint=(0.75, 0.85, 0.35))
        b.tube("bark", [(s * 2.12, -2.30, -0.02), (s * 2.02, -2.62, 0.04), (s * 2.25, -2.95, 0.02)], [0.13, 0.08, 0.02], n=9, tint=(1.0, 0.9, 0.55))
        for k in range(3):
            b.petal("petal", 0.62, 0.20, (s * 2.10, -2.40, 0.06), (0.35, 0, PI + s * (0.2 + 0.75 * (k - 1))), curl=0.2, tint=LEAF, tip=LIME, nu=12, nv=8, seed=k)
        # A mossy bed for the buttons and one for the cross.
        b.dish("moss", [(0.02, 0.10), (0.55, 0.08), (0.84, -0.04), (0.92, -0.22)], (s * 1.72, 0.42, 0.84), (0, s * 0.10, 0), n=44, amp=0.10, freq=2.2, seed=s, tint=(0.95, 1.2, 0.6))
        b.dish("bark", [(0.40, -0.10), (0.44, 0.06), (0.52, 0.12), (0.62, 0.02), (0.66, -0.16)], (s * 0.86, -0.42, 0.62), (0.05, s * 0.05, 0), n=40, amp=0.07, freq=2.5, seed=s + 3, tint=(1.0, 0.85, 0.6))
    # A leaf in the middle, where others have a touch pad, and the heart of the thing.
    b.petal("petal", 1.10, 0.56, (0, 0.20, 0.90), (-0.10, 0, 0), curl=-0.02, cup=-0.05, belly=0.5, tint=LEAF, tip=LIME, seed=3, vein=0.05)
    h = Part("key_heart", (0, 0.02, 0.74))
    h.blob("glow_amber", 0.15, (0, 0, 0), (1.1, 1, 0.6), amp=0.06, sub=3)
    parts = [h]
    x, y, z = 1.72, 0.42, 1.02
    for name, dx, dy in (("north", 0, 0.46), ("south", 0, -0.46), ("east", 0.46, 0), ("west", -0.46, 0)):
        k = Part("key_" + name, (x + dx, y + dy, z - 0.03 + 0.02 * dx))
        k.blob("glow_amber", 0.225, (0, 0, 0), (1, 1, 0.78), amp=0.03, sub=4)
        parts.append(k)
        b.dish("chitin", [(0.31, -0.14), (0.30, 0.02), (0.255, 0.05), (0.22, -0.04)], (x + dx, y + dy, z - 0.06), n=28, amp=0.05, tint=(0.7, 0.6, 0.5))
    # The cross: four leaves round a bud. It always flies, so it is no key.
    for k in range(4):
        b.petal("petal", 0.60, 0.24, (-1.72, 0.42, 0.98), (0.16, 0, k * PI / 2), curl=0.12, cup=0.35, belly=0.66, tint=(0.36, 0.62, 0.16), tip=(0.95, 0.95, 0.45), nu=14, nv=8, seed=k)
    b.blob("petal", 0.13, (-1.72, 0.42, 1.04), (1, 1, 0.7), amp=0.05, sub=3, tint=GOLD)
    for s, name in ((-1, "l3"), (1, "r3")):
        k = Part("key_" + name, (s * 0.86, -0.42, 0.60))
        k.tube("pith", [(0, 0, -0.1), (0, 0, 0.28)], [0.16, 0.13], n=14, steps=6, tint=BONE)
        k.dish("pith", [(0.02, 0.44), (0.16, 0.40), (0.26, 0.44), (0.36, 0.38), (0.42, 0.24), (0.34, 0.20), (0.10, 0.24)], n=40, amp=0.05, freq=2.5, seed=s, tint=(0.95, 0.62, 0.34), tip=(0.80, 0.30, 0.16))
        for i in range(7):
            q = polar(0.33, TAU * i / 7, 0.415)
            k.blob("pith", 0.045, q, (1, 1, 0.5), amp=0.1, sub=2, tint=CREAM)
        parts.append(k)
        # Lit when it is a button: a ring of light round the stalk.
        k = Part(f"key_{name}_ring", (s * 0.86, -0.42, 0.72))
        k.dish("glow_amber", [(0.44, -0.02), (0.47, 0.03), (0.51, 0.0), (0.47, -0.04)], n=40, amp=0.02)
        parts.append(k)
    for s, near, far in ((-1, "l1", "l2"), (1, "r1", "r2")):
        k = Part("key_" + near, (s * 1.72, 1.30, 0.28))
        k.tube("glow_amber", [(-0.55, -0.04 + s * 0.10, 0), (-0.2, 0.06, 0.08), (0.2, 0.06, 0.08), (0.55, -0.04 - s * 0.10, 0)], [0.13, 0.19, 0.19, 0.13], n=18, amp=0.05, steps=22)
        parts.append(k)
        k = Part("key_" + far, (s * 1.78, 1.72, -0.10))
        k.tube("glow_amber", [(-0.44, -0.06 + s * 0.14, 0), (-0.18, 0.14, 0.06), (0.18, 0.14, 0.06), (0.44, -0.06 - s * 0.14, 0)], [0.15, 0.25, 0.25, 0.15], n=18, amp=0.05, steps=22)
        parts.append(k)
        for q, r in (((s * 1.72, 1.24, 0.10), 0.34), ((s * 1.78, 1.58, -0.24), 0.32)):
            b.tube("bark", [(q[0] - 0.72, q[1] - 0.08 + s * 0.12, q[2]), (q[0], q[1] + 0.02, q[2] - 0.05), (q[0] + 0.72, q[1] - 0.08 - s * 0.12, q[2])], [r * 0.5, r, r * 0.5], n=14, amp=0.10, steps=18, tint=(1.0, 0.86, 0.56))
    k = Part("key_select", (-0.74, 0.92, 0.72))
    k.blob("glow_amber", 0.085, (0, 0, 0), (0.8, 1.5, 0.7), amp=0.03, sub=3, rot=(0, 0, 0.25))
    parts.append(k)
    b.blob("pith", 0.085, (0.74, 0.92, 0.72), (0.8, 1.5, 0.7), amp=0.03, sub=3, rot=(0, 0, -0.25), tint=(0.8, 0.6, 0.4))
    export("handful", b, *parts)


def trumpet():
    """What plays the music: a slice of wood turns on a stump, a thorn reads it, and a flower sings."""
    b = Part()
    b.tube("bark", [(0, -2.3, 0), (0, -1.7, 0), (0, -1.05, 0)], [2.15, 1.68, 1.58], n=44, amp=0.10, freq=2.4, steps=18, tint=(1.0, 0.86, 0.62))
    b.dish("pith", [(0.0, 0.0), (0.7, 0.02), (1.3, 0.0), (1.55, -0.08), (1.60, -0.22)], (0, -1.02, 0), (-PI / 2, 0, 0), n=60, amp=0.03, tint=(0.86, 0.60, 0.36), tip=(0.55, 0.34, 0.20))
    for i in range(13):
        a = i * 2.399963
        r = 1.62 + 0.18 * math.sin(i * 1.7)
        b.blob("moss", 0.30 + 0.12 * math.sin(i * 2.3), (r * math.cos(a), -1.55 - 0.25 * math.sin(i * 1.3), r * math.sin(a)), (1.2, 0.9, 1.0), amp=0.35, freq=2.4, seed=i, tint=(1.0, 1.3, 0.6))
    for x, z, h, r, tint in ((-1.75, 0.9, 0.5, 0.34, (0.25, 0.75, 0.70)), (-2.05, 0.5, 0.35, 0.22, (0.25, 0.75, 0.70)), (1.5, 1.35, 0.4, 0.26, (0.95, 0.34, 0.16))):
        q = Part("tmp")
        mushroom(q, 0, 0, 0, h, r, (0, 0, 0), x, tint, CREAM)
        m = Matrix.Translation((x, -1.95, z)) @ Matrix.Rotation(-PI / 2, 4, "X")
        graft(b, q, m)
    # The record: rings of a tree, as grooves.
    d = Part("disc", (0, -0.86, 0))
    n, radii = 180, 150
    verts, cols, faces = [], [], []
    for j in range(radii + 1):
        t = j / radii
        for i in range(n):
            a = TAU * i / n
            r = 1.40 * t * (1 + 0.012 * math.sin(3 * a + 1) * t + 0.008 * math.sin(7 * a) * t)
            wob = t + 0.010 * math.sin(3 * a + 1) + 0.006 * math.sin(5 * a + 2)
            groove = abs(math.sin(wob * 60)) ** 0.5
            crack = max(0.0, 1 - abs(math.sin((a - 0.9) * 0.5)) * 30 / (0.25 + t)) * (t > 0.32)
            verts.append(Vector((r * math.cos(a), 0.035 * groove - 0.05 * crack + (0.03 if t < 0.3 else 0), r * math.sin(a))))
            c = (1.0, 0.76, 0.40) if t < 0.30 else lerp((0.22, 0.10, 0.05), lerp((0.86, 0.46, 0.20), (0.62, 0.28, 0.12), t), groove)
            cols.append(tuple(x * (1 - 0.8 * crack) for x in c))
    for j in range(radii):
        for i in range(n):
            q, w = j * n + i, j * n + (i + 1) % n
            faces.append((q, q + n, w + n, w))
    d.add("pith", verts, faces, cols)
    d.tube("bark", [(1.41 * math.cos(TAU * i / 40), -0.03, 1.41 * math.sin(TAU * i / 40)) for i in range(41)], [0.075, 0.08, 0.07, 0.08, 0.075], n=9, amp=0.18, steps=120, tint=(0.9, 0.75, 0.55))
    d.blob("glow_amber", 0.13, (0, 0.06, 0), (1, 0.7, 1), amp=0.05, sub=3)
    for i in range(5):                                              # a flower for a label, so that one sees it turn
        a = TAU * i / 5
        d.blob("petal", 0.13, (0.24 * math.cos(a), 0.06, 0.24 * math.sin(a)), (1, 0.35, 1), amp=0.08, sub=3, tint=ROSE if i else CREAM)
    # The arm: a tendril with a thorn. It swings about its foot.
    a = Part("arm", (1.45, -0.95, -0.95))
    a.tube("bark", [(0, 0, 0), (0.02, 0.35, 0), (-0.05, 0.56, 0.10), (-0.30, 0.52, 0.65), (-0.52, 0.34, 1.20), (-0.60, 0.20, 1.36)], [0.13, 0.10, 0.08, 0.065, 0.06, 0.05], n=10, steps=34, tint=(0.8, 1.15, 0.5), tip=(1.1, 1.0, 0.6))
    a.tube("bone", [(-0.60, 0.26, 1.34), (-0.62, 0.16, 1.44), (-0.63, 0.06, 1.48)], [0.085, 0.05, 0.008], n=9, tint=(0.6, 0.3, 0.16), tip=(1.2, 1.0, 0.6))
    a.blob("glow_teal", 0.075, (-0.60, 0.30, 1.38), amp=0, sub=3)
    a.petal("petal", 0.50, 0.15, (0.0, 0.42, 0.02), (1.0, 0, -0.9), curl=0.2, tint=LEAF, tip=LIME, nu=12, nv=8)
    # The flower on its stem, out of the back of the stump.
    b.tube("bark", [(0.95, -1.3, -1.15), (1.35, -0.3, -1.50), (1.24, 0.90, -1.50), (0.66, 1.62, -1.15), (0.30, 1.78, -0.78)], [0.24, 0.20, 0.17, 0.17, 0.20], n=14, amp=0.10, steps=40, tint=(0.62, 1.0, 0.40), tip=(0.8, 1.2, 0.5))
    for k, (q, t) in enumerate((((1.32, -0.35, -1.48), -1.2), ((1.32, 0.35, -1.50), -0.5), ((0.95, 1.10, -1.30), 0.3), ((1.36, 0.0, -1.50), -2.0))):
        b.petal("petal", 0.95 - 0.08 * k, 0.32, q, (0.4, 0, t), curl=0.22, cup=0.3, tint=LEAF, tip=LIME, seed=k)
    f = Part("horn", (0.30, 1.78, -0.78))
    lie = (0.24, -0.50, 0.0)                                        # it leans to the left and looks over the record at you
    f.dish("petal", [(0.20, -0.05), (0.23, 0.30), (0.30, 0.65), (0.44, 0.98), (0.72, 1.24), (1.12, 1.40), (1.55, 1.44), (1.86, 1.34), (1.80, 1.29), (1.50, 1.38), (1.10, 1.33), (0.68, 1.16), (0.38, 0.92), (0.24, 0.60), (0.16, 0.2), (0.02, 0.1)],
           (0, 0, 0), lie, n=110, amp=0.035, freq=1.6, lobes=5, lobe=0.075, tint=(1.0, 0.84, 0.46), tip=(0.60, 0.13, 0.62))
    m = euler(lie)
    for i in range(5):
        a0 = TAU * i / 5
        # Pale stripes lead into the throat, and sepals hold it from behind.
        f.tube("petal", [m @ polar(r, a0, z) for r, z in ((0.24, 0.72), (0.42, 1.03), (0.72, 1.275), (1.12, 1.43), (1.62, 1.47))], [0.02, 0.04, 0.055, 0.05, 0.012], n=7, amp=0.05, steps=24, tint=CREAM, tip=(1.0, 0.60, 0.86))
        q = Part("tmp")
        q.petal("petal", 0.95, 0.24, (0, 0, 0), (1.18, 0, a0 - PI / 2), curl=0.25, cup=0.2, tint=LEAF, tip=LIME, seed=i)
        graft(f, q, m)
        f.tube("petal", [m @ polar(0.05, a0, 0.35), m @ polar(0.12, a0 + 0.2, 0.95), m @ polar(0.20, a0 + 0.3, 1.36)], [0.03, 0.025, 0.02], n=7, tint=CREAM)
        f.blob("glow_amber", 0.075, m @ polar(0.21, a0 + 0.3, 1.40), amp=0, sub=3)
    f.blob("glow_teal", 0.15, m @ Vector((0, 0, 0.62)), amp=0.05, sub=3)
    export("trumpet", b, d, a, f)


def contact_sheet(path):
    """Renders every model on one page so the art can be checked by eye."""
    scn = bpy.context.scene
    cols, cell = 9, 5.0
    for i, (_, objs) in enumerate(SHEET):
        lo, hi = Vector((1e9,) * 3), Vector((-1e9,) * 3)
        for o in objs:
            for c in o.bound_box:
                w = o.matrix_world @ Vector(c)
                lo, hi = Vector(map(min, lo, w)), Vector(map(max, hi, w))
        k = 4.4 / max(hi.x - lo.x, hi.y - lo.y)
        m = Matrix.Translation(((i % cols) * cell, -(i // cols) * cell, 0)) @ Matrix.Scale(k, 4) @ Matrix.Translation(-(lo + hi) / 2)
        for o in objs:
            o.matrix_world = m @ o.matrix_world
    rows = (len(SHEET) + cols - 1) // cols
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    cam.data.type, cam.data.ortho_scale = "ORTHO", max(cols, rows) * cell
    cam.location = ((cols - 1) * cell / 2, -(rows - 1) * cell / 2, 60)
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy, sun.rotation_euler = 4, (0.7, 0.5, 0)
    scn.collection.objects.link(cam)
    scn.collection.objects.link(sun)
    scn.camera = cam
    w = bpy.data.worlds.new("w")
    w.use_nodes = True
    next(n for n in w.node_tree.nodes if n.type == "BACKGROUND").inputs[0].default_value = (0.22, 0.27, 0.32, 1)
    scn.world = w
    scn.render.engine = "BLENDER_EEVEE"
    scn.render.resolution_x, scn.render.resolution_y = 1920, 1920 * rows // cols
    scn.render.filepath = path
    bpy.ops.render.render(write_still=True)


ALL = (samara, seeds, nursery, mounts, enemies, bosses, bomb, region_bosses, matrons, limbs, guns, shots, bits, pickups, plugs, walls, landscapes, skeletons, remains, props, trench, logo, chambers, cradles, bough, regrowth, handful, trumpet)

if __name__ == "__main__":             # make_pictures.py borrows the tools above
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o)
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    sheet = argv.index("--sheet") if "--sheet" in argv else len(argv)
    asked = argv[:sheet] + argv[sheet + 2:]
    for make in ALL:
        if not asked or make.__name__ in asked:
            make()
    if sheet < len(argv):
        contact_sheet(os.path.abspath(argv[sheet + 1]))
