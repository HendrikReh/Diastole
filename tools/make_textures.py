"""Generates tileable PBR texture sets for DIASTOLE.

Run:  Blender -b --factory-startup -P tools/make_textures.py

Everything is synthesised from noise with numpy, so there are no third-party
images in the game. FFT-filtered noise is periodic, which makes every map tile.
Each surface gets three maps: *_c (sRGB colour), *_n (normal), *_orm
(occlusion, roughness, metallic).
"""
import os
import bpy
import numpy as np

N = 1024
OUT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "assets", "textures")
os.makedirs(OUT, exist_ok=True)
rng = np.random.default_rng(1729)


def noise(beta=1.6, lo=1, hi=512, stretch=(1.0, 1.0)):
    """Periodic 1/f^beta noise normalised to 0..1."""
    fx = np.fft.fftfreq(N) * N * stretch[0]
    fy = np.fft.fftfreq(N) * N * stretch[1]
    f = np.sqrt(fx[None, :] ** 2 + fy[:, None] ** 2)
    amp = np.where((f >= lo) & (f <= hi), 1.0 / np.maximum(f, 1e-6) ** beta, 0.0)
    spec = np.fft.fft2(rng.standard_normal((N, N))) * amp
    x = np.real(np.fft.ifft2(spec))
    a, b = np.percentile(x, [1, 99])
    return np.clip((x - a) / (b - a), 0, 1)


def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def cells(count):
    """Tileable Worley noise: distance to nearest and second-nearest point."""
    pts = rng.random((count, 2)) * N
    pts = np.concatenate([pts + np.array([dx, dy]) * N for dx in (-1, 0, 1) for dy in (-1, 0, 1)])
    ys, xs = np.mgrid[0:N, 0:N].astype(np.float32)
    d1 = np.full((N, N), 1e9, np.float32)
    d2 = d1.copy()
    for px, py in pts:
        if not (-160 < px < N + 160 and -160 < py < N + 160):
            continue
        d = np.hypot(xs - px, ys - py)
        d2 = np.where(d < d1, d1, np.minimum(d2, d))
        d1 = np.minimum(d1, d)
    return d1, d2


def normal(height, strength):
    dx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) * strength
    dy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) * strength
    inv = 1.0 / np.sqrt(dx * dx + dy * dy + 1)
    # Image row 0 is written as the bottom row, so +V is +row and green is -dy.
    return np.stack([-dx * inv, -dy * inv, inv], -1) * 0.5 + 0.5


def mix(a, b, t):
    a, b = np.asarray(a, float), np.asarray(b, float)
    return a * (1 - t[..., None]) + b * t[..., None]


def save(name, rgb, alpha=None):
    img = bpy.data.images.new(name, N, N, alpha=alpha is not None)
    img.colorspace_settings.name = "Non-Color"  # write bytes untouched
    px = np.ones((N, N, 4), np.float32)
    px[..., :3] = np.clip(rgb, 0, 1)
    if alpha is not None:
        px[..., 3] = np.clip(alpha, 0, 1)
    img.pixels.foreach_set(px.ravel())
    img.filepath_raw = os.path.join(OUT, name + ".png")
    img.file_format = "PNG"
    img.save()
    bpy.data.images.remove(img)


def surface(name, color, height, strength, occlusion, rough, metal):
    save(name + "_c", color)
    save(name + "_n", normal(height, strength))
    orm = np.stack([np.broadcast_to(occlusion, (N, N)), np.broadcast_to(rough, (N, N)),
                    np.broadcast_to(metal, (N, N))], -1)
    save(name + "_orm", orm)
    print("texture", name)


def ridged(beta, lo, hi, stretch=(1.0, 1.0)):
    """Branching crease lines: 1 on the crease, 0 away from it."""
    return 1.0 - np.abs(noise(beta, lo, hi, stretch) * 2 - 1)


fine = noise(0.8, 40, 512)
cloud = noise(1.9, 1, 48)
cloud2 = noise(1.7, 2, 128)
grain = noise(1.2, 16, 400)

# Bark and root: long fibrous ridges, damp in the grooves.
fib = ridged(1.9, 2, 70, (1.0, 0.16))
groove = smooth(0.55, 0.98, fib)
surface("bark", mix(mix((0.34, 0.22, 0.14), (0.52, 0.40, 0.27), noise(1.8, 2, 80, (1.0, 0.2))), (0.14, 0.085, 0.06), groove * 0.8),
        0.6 - groove * 0.7 + grain * 0.15, 3.0, 1.0 - groove * 0.45, 0.62 + 0.25 * grain - 0.25 * groove, np.float64(0.0))

# Moss: tufted cushions.
d1, d2 = cells(1500)
tuft = 1.0 - smooth(0, 25, d1 + 8 * grain)
surface("moss", mix(mix((0.07, 0.17, 0.04), (0.30, 0.47, 0.10), tuft), (0.62, 0.66, 0.20), smooth(0.72, 0.98, tuft * 0.5 + fine * 0.5)),
        tuft * 0.8 + fine * 0.25, 3.4, 0.45 + 0.55 * tuft, 0.82 + 0.15 * fine, np.float64(0.0))

# Living tissue: wet, marbled, with branching vessels just under the skin.
vessel = np.maximum(smooth(0.90, 0.985, ridged(1.7, 2, 60)), 0.65 * smooth(0.90, 0.98, ridged(1.4, 8, 160)))
surface("flesh", mix(mix((0.52, 0.13, 0.13), (0.86, 0.42, 0.36), cloud2), (0.30, 0.025, 0.07), vessel * 0.8),
        vessel * 0.55 + cloud2 * 0.5 + fine * 0.12, 3.0, 0.8 + 0.2 * cloud2, 0.24 + 0.22 * grain, np.float64(0.0))

# Petal: pale so the models can tint it; fine parallel fibres.
fibre = noise(1.0, 4, 420, (1.0, 0.07))
surface("petal", mix((0.80, 0.78, 0.76), (1.0, 0.99, 0.97), fibre) * (0.94 + 0.08 * cloud[..., None]),
        fibre * 0.7 + fine * 0.15, 2.0, 0.86 + 0.14 * fibre, 0.42 + 0.18 * fibre, np.float64(0.0))

# Beetle shell: dark structural colour drifting from green to violet.
pit = 1.0 - smooth(2.0, 9.0, cells(900)[0])
surface("chitin", mix(mix((0.10, 0.34, 0.30), (0.26, 0.13, 0.40), smooth(0.3, 0.7, cloud)), (0.55, 0.42, 0.14), smooth(0.72, 0.95, cloud2) * 0.6),
        0.5 - pit * 0.55 + grain * 0.10, 2.8, 1.0 - 0.4 * pit, 0.20 + 0.16 * grain + 0.25 * pit, np.float64(0.72))

# Pith: chalky mushroom flesh with pores and freckles.
pore = 1.0 - smooth(1.5, 7.0, cells(1400)[0])
surface("pith", mix((0.92, 0.88, 0.79), (0.55, 0.42, 0.32), np.clip(pore * 0.55 + smooth(0.6, 0.95, cloud2) * 0.35, 0, 1)),
        0.6 - pore * 0.5 + cloud2 * 0.25 + fine * 0.1, 2.6, 1.0 - 0.45 * pore, 0.55 + 0.25 * grain, np.float64(0.0))

# Resin: amber with trapped bubbles and flow lines.
bub = 1.0 - smooth(3.0, 14.0, cells(160)[0])
flow = noise(1.6, 2, 60, (1.0, 0.35))
surface("resin", mix(mix((0.42, 0.13, 0.02), (0.96, 0.52, 0.08), flow), (1.0, 0.82, 0.42), bub * 0.7),
        flow * 0.5 + bub * 0.4, 1.8, np.float64(1.0), 0.08 + 0.12 * flow, np.float64(0.0))

# Desert sand: wind ripples over fine grain.
rip = 0.5 + 0.5 * np.sin((np.arange(N)[:, None] / N * 22 + 1.1 * (noise(2.2, 1, 6) - 0.5) * 2) * 2 * np.pi)
surface("sand", mix(mix((0.62, 0.40, 0.22), (0.93, 0.72, 0.45), rip * 0.6 + cloud * 0.4), (0.45, 0.27, 0.16), smooth(0.8, 1.0, fine) * 0.5),
        rip * 0.7 + fine * 0.12 + cloud2 * 0.3, 2.2, 0.82 + 0.18 * rip, 0.78 + 0.15 * fine, np.float64(0.0))

# Weathered rock with strata and lichen.
strata = noise(1.3, 3, 200, (0.12, 1.0))
crackr = smooth(0.90, 0.99, ridged(1.5, 3, 160))
lichen = smooth(0.66, 0.80, cloud2 * 0.6 + grain * 0.4)
surface("rock", mix(mix(mix((0.24, 0.24, 0.26), (0.50, 0.48, 0.46), strata), (0.10, 0.10, 0.11), crackr * 0.8), (0.50, 0.55, 0.36), lichen * 0.55),
        strata * 0.6 + grain * 0.6 - crackr * 0.6, 4.6, 1.0 - 0.5 * crackr, 0.70 + 0.2 * grain, np.float64(0.0))

# Snow: soft drifts with sparkle grain.
surface("snow", mix((0.74, 0.82, 0.95), (0.98, 0.99, 1.0), cloud2 * 0.5 + rip * 0.2 + 0.3), cloud2 * 0.8 + fine * 0.35, 1.8, 0.9 + 0.1 * cloud2,
        0.50 + 0.25 * fine, np.float64(0.0))

# Old bone: fibrous, stained in the pits.
surface("bone", mix(mix((0.86, 0.78, 0.62), (0.96, 0.92, 0.82), fibre), (0.38, 0.25, 0.15), np.clip(smooth(0.6, 0.95, cloud2) * 0.55 + pore * 0.5 + groove * 0.25, 0, 1)),
        0.6 + fibre * 0.3 - pore * 0.5 - groove * 0.3, 2.8, 1.0 - 0.4 * pore, 0.50 + 0.25 * grain, np.float64(0.0))

# Water: only its ripples matter; the game tints and scrolls it.
swell = noise(2.0, 2, 22) * 0.7 + ridged(2.0, 3, 26) * 0.5
surface("water", mix((0.55, 0.62, 0.62), (1.0, 1.0, 1.0), smooth(0.75, 1.1, swell)), swell, 4.0, np.float64(1.0), 0.20 + 0.10 * noise(1.5, 2, 60), np.float64(0.0))

# Lava: cooled plates with molten seams. *_e drives the glow.
d1, d2 = cells(70)
seam = 1.0 - smooth(2.0, 26.0, (d2 - d1) + 22 * (noise(1.4, 6, 220) - 0.35))
seam = np.clip(seam + 0.8 * smooth(0.72, 0.9, cloud), 0, 1)
surface("lava", mix(mix((0.05, 0.04, 0.045), (0.15, 0.12, 0.12), grain), (0.6, 0.12, 0.02), seam), 0.7 - seam * 0.6 + grain * 0.45, 4.5,
        np.float64(1.0), 0.75 - 0.3 * seam, np.float64(0.0))
save("lava_e", mix(mix((0, 0, 0), (0.95, 0.10, 0.0), smooth(0.05, 0.6, seam)), (1.0, 0.72, 0.18), smooth(0.6, 1.0, seam)))

# Sunlight focused by ripples: a net of bright lines for the reef.
d1, d2 = cells(90)
e1, e2 = cells(55)
net = np.clip(1.0 - (d2 - d1) / 26, 0, 1) ** 3 * 0.7 + np.clip(1.0 - (e2 - e1) / 40, 0, 1) ** 3 * 0.5
save("caustic", mix((0, 0, 0), (0.55, 1.0, 0.92), np.clip(net * (0.35 + 0.9 * cloud2), 0, 1)))

# One soft puff of mist, faded to nothing well inside the square.
ys, xs = np.mgrid[0:N, 0:N] / (N / 2) - 1
fall = 1.0 - smooth(0.15, 0.95, np.hypot(xs, ys) + 0.55 * (noise(1.9, 1, 40) - 0.5))
save("mist", np.ones((N, N, 3)), fall ** 1.4 * (0.35 + 0.65 * smooth(0.25, 0.8, noise(1.8, 2, 90))))


# --- the bionic world ---------------------------------------------------------

def panels(cuts, least, keep=0.0):
    """Cuts the square into plates. Per pixel: how bright its plate is, how far the nearest edge, and how large the plate."""
    todo, done = [(0, 0, N, N)], []
    while todo:
        x, y, w, h = todo.pop()
        if max(w, h) > least * 2 and (min(w, h) > N / cuts or rng.random() > keep):
            k = rng.uniform(0.34, 0.66)
            if w > h:
                c = int(w * k)
                todo += [(x, y, c, h), (x + c, y, w - c, h)]
            else:
                c = int(h * k)
                todo += [(x, y, w, c), (x, y + c, w, h - c)]
        else:
            done.append((x, y, w, h))
    tone, edge, size = (np.zeros((N, N)) for _ in range(3))
    for x, y, w, h in done:
        xs, ys = np.arange(w), np.arange(h)
        tone[y:y + h, x:x + w] = rng.random()
        edge[y:y + h, x:x + w] = np.minimum(np.minimum(xs, w - 1 - xs)[None, :], np.minimum(ys, h - 1 - ys)[:, None])
        size[y:y + h, x:x + w] = min(w, h)
    return tone, edge, size, done


def soften(x, r):
    """Periodic Gaussian blur."""
    f = np.fft.fftfreq(N)
    return np.real(np.fft.ifft2(np.fft.fft2(x) * np.exp(-2 * (np.pi * r) ** 2 * (f[None, :] ** 2 + f[:, None] ** 2))))


def traces(count, width, steps):
    """Channels that run straight, turn at right angles or halfway, and end in a round pad."""
    out = np.zeros((N, N))
    yy, xx = np.mgrid[-12:13, -12:13]
    dot = lambda r: np.hypot(xx, yy) <= r
    def stamp(x, y, r):
        out[np.ix_((np.arange(-12, 13) + int(y)) % N, (np.arange(-12, 13) + int(x)) % N)] = np.maximum(
            out[np.ix_((np.arange(-12, 13) + int(y)) % N, (np.arange(-12, 13) + int(x)) % N)], dot(r))
    for _ in range(count):
        x, y, d, r = rng.uniform(0, N), rng.uniform(0, N), int(rng.integers(0, 4)) * 2, rng.uniform(*width)
        stamp(x, y, r * 2.2)
        for _ in range(int(rng.integers(*steps))):
            for _ in range(int(rng.uniform(20, 110))):
                x, y = x + (1, 1, 0, -1, -1, -1, 0, 1)[d], y + (0, 1, 1, 1, 0, -1, -1, -1)[d]
                stamp(x, y, r)
            d = (d + int(rng.choice([-1, 1]))) % 8
        stamp(x, y, r * 2.2)
    return out


# Hull plates: dark metal, patched many times, with rivets along the seams.
tone, edge, size, rects = panels(5, 74, 0.35)
seam = 1.0 - smooth(1.0, 5.0, edge)
rivet = np.zeros((N, N))
for x, y, w, h in rects:
    if min(w, h) > 90:
        for px, py in [(x + 13, y + 13), (x + w - 14, y + 13), (x + 13, y + h - 14), (x + w - 14, y + h - 14)] + [(x + w // 2, y + 13), (x + w // 2, y + h - 14)] * (w > 180):
            yy, xx = np.mgrid[-6:7, -6:7]
            rivet[py - 6:py + 7, px - 6:px + 7] = np.clip(1.25 - np.hypot(xx, yy) / 5, 0, 1)
brush = noise(0.9, 6, 500, (0.05, 1.0))
scratch = smooth(0.955, 0.995, ridged(1.1, 6, 220, (0.5, 1.0))) * smooth(0.45, 0.8, cloud2)
stain = smooth(0.52, 0.95, cloud2 * 0.55 + grain * 0.45)
metalwork = mix((0.17, 0.18, 0.19), (0.40, 0.42, 0.43), tone * 0.75 + brush * 0.25)
metalwork = mix(mix(metalwork, (0.10, 0.075, 0.055), stain * 0.62), (0.66, 0.67, 0.66), np.clip(scratch * 0.7 + rivet * 0.35, 0, 1))
surface("plate", mix(metalwork, (0.025, 0.028, 0.03), seam * 0.9), 0.4 + tone * 0.35 - seam * 0.8 + rivet * 0.6 + grain * 0.05, 3.4,
        1.0 - 0.65 * seam, np.clip(0.36 + 0.22 * grain + 0.28 * stain - 0.12 * tone, 0, 1), np.clip(0.92 - 0.5 * stain, 0, 1))

# Raw alloy: brushed one way, bright on the wear.
surface("alloy", mix(mix((0.44, 0.45, 0.46), (0.74, 0.75, 0.75), brush), (0.22, 0.18, 0.15), smooth(0.70, 1.0, cloud2 * 0.6 + grain * 0.4) * 0.6),
        brush * 0.35 + fine * 0.08, 1.6, np.float64(1.0), 0.24 + 0.22 * brush + 0.12 * cloud2, np.float64(1.0))

# Hide: skin that has not seen the sun, with dark lines spreading under it from where it was opened.
under = np.maximum(smooth(0.93, 0.992, ridged(1.6, 2, 70)), 0.6 * smooth(0.93, 0.99, ridged(1.4, 9, 170)))
wart = 1.0 - smooth(2.0, 9.0, cells(1100)[0])
surface("hide", mix(mix(mix((0.50, 0.49, 0.47), (0.74, 0.70, 0.64), cloud2), (0.60, 0.42, 0.40), smooth(0.6, 0.95, cloud) * 0.5), (0.11, 0.14, 0.17), under * 0.85),
        cloud2 * 0.45 + under * 0.30 + wart * 0.22 + fine * 0.14, 2.8, 0.78 + 0.22 * cloud2, 0.36 + 0.24 * grain - 0.12 * under, np.float64(0.0))

# Cable: ribbed all along, black where hands never reach.
ribs = 0.5 + 0.5 * np.cos(np.arange(N)[None, :] / N * 28 * 2 * np.pi)
ribs = np.broadcast_to(smooth(0.12, 0.62, ribs), (N, N))
surface("cable", mix(mix((0.020, 0.022, 0.025), (0.13, 0.135, 0.14), ribs), (0.24, 0.20, 0.16), stain * ribs * 0.5),
        ribs * 1.1 + grain * 0.08, 5.0, 0.35 + 0.65 * ribs, 0.44 + 0.22 * grain, np.float64(0.25))

# Lumen: plates with light running in their channels. *_e drives the glow, and the game gives it the colour of the region.
tone, edge, size, _ = panels(4, 110, 0.4)
seam = 1.0 - smooth(1.0, 5.0, edge)
lines = np.maximum(traces(34, (1.6, 3.2), (3, 8)), traces(9, (4.0, 6.0), (3, 7)))
lit = np.clip(soften(lines, 1.2), 0, 1)
bed = np.clip(soften(lines, 4.0) * 2.2, 0, 1)
surface("lumen", mix(mix(mix((0.09, 0.095, 0.10), (0.20, 0.21, 0.22), tone), (0.02, 0.02, 0.022), np.maximum(seam, bed) * 0.85), (0.9, 0.9, 0.9), lit),
        0.6 + tone * 0.2 - seam * 0.6 - bed * 0.7 + grain * 0.05, 3.2, 1.0 - 0.5 * np.maximum(seam, bed), 0.40 + 0.20 * grain, np.clip(0.85 - bed, 0, 1))
save("lumen_e", mix((0, 0, 0), (1.0, 1.0, 1.0), np.clip(lit * (0.45 + 0.55 * smooth(0.2, 0.7, cloud2)) + 0.10 * soften(lines, 12.0) * 3, 0, 1)))
