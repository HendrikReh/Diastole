// Hits and explosions, drawn on flat squares: flowers that open, liquid crowns, clouds of spores, frost, roots, shells that
// crack. One material draws them all. What a square shows is packed into its tag, which `fx.rs` writes every frame.
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_functions::get_tag,
};

const TAU: f32 = 6.2831853;
// The same as in `burst.rs`.
const TINTS: u32 = 29u;
struct Dye {
    hot: vec4<f32>,
    main: vec4<f32>,
    deep: vec4<f32>,
}
struct Dyes {
    rows: array<Dye, TINTS>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> dyes: Dyes;

// Light upon the picture, and how much it hides of what is below.
struct Ink {
    light: vec3<f32>,
    body: f32,
}

struct Spot {
    // From -1 to 1, with +Y pointing back at whoever shot.
    p: vec2<f32>,
    r: f32,
    a: f32,
    // Its age from 0 to 1, and how far it has opened.
    k: f32,
    open: f32,
    seed: f32,
    // From 0 to 1, how strong a hit or how large a burst is. Large ones have more and finer parts, or they would look blown up.
    force: f32,
    // The size of a pixel.
    px: f32,
    hot: vec3<f32>,
    main: vec3<f32>,
    deep: vec3<f32>,
}

// Everything is lit from the upper left, as the models are.
const SUN: vec2<f32> = vec2<f32>(-0.62, 0.78);

// `pow` of anything below zero is not a number, and one such pixel turns black and spreads through the glow.
fn power(x: f32, e: f32) -> f32 {
    return pow(max(x, 0.0), e);
}

fn sq(x: f32) -> f32 {
    return x * x;
}

fn h1(n: f32) -> f32 {
    var q = fract(n * 0.1031);
    q *= q + 33.33;
    q *= q + q;
    return fract(q);
}

fn h2(p: vec2<f32>) -> vec2<f32> {
    var q = fract(vec3<f32>(p.xyx) * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.xx + q.yz) * q.zy);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let low = mix(h2(i).x, h2(i + vec2<f32>(1.0, 0.0)).x, u.x);
    let high = mix(h2(i + vec2<f32>(0.0, 1.0)).x, h2(i + vec2<f32>(1.0, 1.0)).x, u.x);
    return mix(low, high, u.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    let turn = mat2x2<f32>(0.80, 0.60, -0.60, 0.80);
    let q = turn * p * 2.03 + 17.1;
    return 0.54 * noise(p) + 0.29 * noise(q) + 0.17 * noise(turn * q * 2.01 + 5.7);
}

fn dir(a: f32) -> vec2<f32> {
    return vec2<f32>(cos(a), sin(a));
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}

// Along and across a direction.
fn onto(p: vec2<f32>, d: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(dot(p, d), dot(p, vec2<f32>(-d.y, d.x)));
}

// It withers from `start` on: what is left of it, and the glowing edge where it is being eaten.
fn wither(s: Spot, start: f32, grain: f32) -> vec2<f32> {
    let t = max(s.k - start, 0.0) / (1.0 - start) * 1.15;
    let n = clamp((fbm(s.p * grain + s.seed * 1.7) - 0.18) * 1.55, 0.0, 1.0);
    let left = smoothstep(t - 0.10, t - 0.02, n);
    return vec2<f32>(left, left * (1.0 - smoothstep(t - 0.02, t + 0.12, n)) * smoothstep(0.0, 0.08, t));
}

fn flash(s: Spot) -> Ink {
    let rays = 0.55 + 0.45 * noise(vec2<f32>(s.a * 3.2 + s.seed, s.seed * 0.7));
    let core = exp(-s.r * s.r * 11.0 / (0.35 + rays));
    let gone = (1.0 - s.k) * (1.0 - s.k);
    return Ink((s.hot * 3.4 * core + s.main * 1.1 * exp(-s.r * 4.2)) * gone, 0.25 * core * gone);
}

fn bloom(s: Spot) -> Ink {
    let n = 5.0 + floor(h1(s.seed + 3.0) * 4.0 + 3.0 * s.force);
    let left = wither(s, 0.36, 3.6 + 3.4 * s.force);
    let mottled = 0.80 + 0.40 * mix(0.5, fbm(s.p * 9.0 + s.seed), smoothstep(0.2, 0.6, s.force));
    let rows = 2 + i32(s.force * 2.9);
    var ink = Ink(vec3<f32>(0.0), 0.0);
    for (var row = 0; row < rows; row++) {
        let f = f32(row);
        // The rows turn against each other while they open.
        let x = (s.a + (1.0 - s.open) * select(1.3, -1.1, row % 2 == 1)) / TAU * n + 0.5 * f + s.seed;
        let w = (fract(x) - 0.5) * 2.0;
        let id = floor(x) - floor(floor(x) / n) * n;
        let long = s.open * mix(0.97, 0.60 - 0.09 * f32(rows - 2), f / f32(rows - 1)) * (0.84 + 0.16 * h1(id + s.seed * 9.0 + 31.0 * f));
        let u = s.r / max(long, 0.01);
        if u > 1.0 {
            continue;
        }
        // Narrow at the base, broad beyond the middle, and pointed.
        let wide = 0.97 * power(sin(3.1416 * clamp(power(u, 0.80) * 0.94 + 0.06, 0.0, 1.0)), 0.62);
        let soft = s.px * n / (3.1416 * max(s.r, 0.06)) * 1.6 + 0.02;
        let inside = smoothstep(wide, wide - soft, abs(w)) * left.x;
        let vein = exp(-w * w * 110.0) + 0.45 * power(0.5 + 0.5 * cos((u * 6.0 - abs(w) * 1.7) * TAU), 7.0) * (1.0 - abs(w));
        let tilt = dot(vec2<f32>(-s.p.y, s.p.x) / max(s.r, 0.01), SUN) * w;
        var skin = mix(s.deep * 1.4, s.main, smoothstep(0.02, 0.70, u)) * (0.86 + 0.42 * tilt);
        skin += s.hot * (0.42 * vein * u + 0.60 * smoothstep(0.30, 0.0, wide - abs(w)) * u * u);
        skin = skin * mottled + s.hot * 2.6 * left.y;
        let a = inside * 0.92;
        ink.light = ink.light * (1.0 - a) + skin * 1.25 * a;
        ink.body = ink.body * (1.0 - a) + a * 0.90;
    }
    let heart = exp(-s.r * s.r * 46.0) * (1.0 - s.k) * (1.0 - s.k);
    ink.light += s.hot * 3.0 * heart;
    return ink;
}

fn crown(p: vec2<f32>, seed: f32, open: f32, thin: f32, force: f32) -> f32 {
    let r = length(p);
    let n = 9.0 + floor(h1(seed + 5.0) * 5.0 + 9.0 * force);
    let slim = 1.0 - 0.45 * force;
    let at = floor(atan2(p.y, p.x) / TAU * n);
    var d = r - 0.36 * open * (1.0 - 0.95 * thin) * (1.0 + 0.16 * sin(atan2(p.y, p.x) * 5.0 + seed));
    for (var j = -1; j <= 1; j++) {
        let i = at + f32(j);
        let id = i - floor(i / n) * n;
        let h = h2(vec2<f32>(id + 1.0, seed * 3.0 + 1.0));
        let q = onto(p, dir((i + 0.5 + (h.x - 0.5) * 0.7) / n * TAU));
        let long = open * (0.38 + 0.50 * h.y);
        // An arm that thins outwards, with a drop at its end that comes loose.
        let arm = max(abs(q.y) - (0.030 + 0.045 * h.x) * slim * (1.0 - thin) * (1.5 - q.x / max(long, 0.01)), max(q.x - long, -q.x));
        let size = (0.036 + 0.052 * h.y * h.x + 0.02 * h.x) * slim * (1.0 - 0.55 * thin);
        let drop = length((q - vec2<f32>(long * (1.0 + 0.14 * thin), 0.0)) * vec2<f32>(0.78, 1.0)) - size;
        d = smin(d, arm, 0.08);
        d = smin(d, drop, 0.05 * (1.0 - thin) + 0.004);
    }
    return d;
}

fn splash(s: Spot) -> Ink {
    let thin = smoothstep(0.28, 1.0, s.k);
    let d = crown(s.p, s.seed, s.open, thin, s.force);
    // How the surface leans, seen by taking a step towards the light.
    let lean = clamp((crown(s.p + SUN * 0.03, s.seed, s.open, thin, s.force) - d) / 0.03, -1.0, 1.0);
    let inside = smoothstep(s.px, -s.px, d);
    let thick = smoothstep(0.0, -0.10, d);
    var c = mix(s.main * 1.15, mix(s.main, s.deep, 0.62), thick);
    c += s.hot * 1.5 * power(max(lean, 0.0), 3.0) * (1.0 - thick * 0.7) + s.main * 0.9 * max(-lean, 0.0) * (1.0 - thick);
    let fade = 1.0 - smoothstep(0.78, 1.0, s.k);
    let glow = exp(-max(d, 0.0) * 16.0) * (1.0 - inside) * (1.0 - s.k);
    return Ink((c * 1.1 * inside + s.main * 0.45 * glow) * fade, 0.86 * inside * fade);
}

fn puff(s: Spot) -> Ink {
    let q = s.p / (0.42 + 0.56 * s.open);
    let at = q * (2.3 + 2.2 * s.force) + vec2<f32>(s.seed * 3.1, s.seed - 0.7 * s.k);
    let n = fbm(at);
    let lean = clamp((n - fbm(at + SUN * 0.24)) * 3.4 + 0.5, 0.0, 1.0);
    let edge = 0.74 + 0.95 * (n - 0.5) - length(q);
    let t = s.k * 1.05;
    let here = smoothstep(0.0, 0.30, edge) * smoothstep(t - 0.42, t + 0.10, n + 0.12) * (1.0 - smoothstep(0.62, 1.0, s.k));
    var c = mix(s.deep * 1.8, s.main * 0.85 + s.hot * 0.12, lean);
    let young = (1.0 - s.k) * (1.0 - s.k) * (1.0 - s.k);
    c += s.hot * 1.8 * young * exp(-s.r * s.r * 7.0);
    // Spores that catch the light.
    let g = s.p * (10.0 - 4.0 * s.open) * (1.0 + 1.2 * s.force) + s.seed * 11.0;
    let h = h2(floor(g) + 3.0);
    let grain = smoothstep(0.17, 0.05, length(fract(g) - 0.22 - 0.56 * h)) * step(0.52, h.x) * smoothstep(-0.12, 0.15, edge) * (1.0 - s.k);
    return Ink(c * here * 0.85 + s.hot * 1.7 * grain, 0.74 * here + 0.5 * grain);
}

fn crystal(s: Spot) -> Ink {
    let n = 6.0 + 2.0 * floor(h1(s.seed + 2.0) * 1.99);
    let x = s.a / TAU * n + s.seed;
    let id = floor(x) - floor(floor(x) / n) * n;
    let w = (fract(x) - 0.5) * TAU / n;
    let q = s.r * vec2<f32>(cos(w), abs(sin(w)));
    let long = s.open * (0.68 + 0.28 * h1(id + s.seed * 5.0));
    var d = max(q.y - 0.040 * (1.0 - q.x / max(long, 0.01)) - 0.004, q.x - long);
    for (var b = 0; b < 4; b++) {
        let f = f32(b);
        let o = onto(q - vec2<f32>(long * (0.24 + 0.19 * f), 0.0), vec2<f32>(0.52, 0.854));
        let l = long * (0.30 - 0.055 * f) * (0.7 + 0.5 * h1(s.seed + f * 3.0));
        d = min(d, max(abs(o.y) - 0.024 * (1.0 - o.x / max(l, 0.01)) - 0.003, max(o.x - l, -o.x)));
    }
    d = min(d, q.x - 0.17 * s.open);
    let left = wither(s, 0.42, 6.0);
    let inside = smoothstep(s.px, -s.px, d) * left.x;
    let glow = exp(-max(d, 0.0) * 20.0) * (1.0 - s.k) * left.x;
    let facet = 0.75 + 0.35 * sin(id * 2.4 + 9.0 * q.x);
    let c = mix(s.main, s.hot, 0.55 * smoothstep(0.0, -0.03, d) + 0.25) * facet;
    return Ink(c * 1.35 * inside + s.main * 0.42 * glow + s.hot * 2.0 * left.y * smoothstep(s.px, -s.px, d), 0.70 * inside + 0.12 * glow);
}

fn roots(s: Spot) -> Ink {
    let n = 5.0 + floor(h1(s.seed + 7.0) * 4.0 + 4.0 * s.force);
    let bend = (fbm(s.p * 2.6 + s.seed * 4.0) - 0.5) * 1.5 + 0.7 * sin(s.r * 4.0 + s.seed) * (0.5 - h1(s.seed));
    let x = (s.a + bend * sqrt(s.r)) / TAU * n;
    let id = floor(x) - floor(floor(x) / n) * n;
    // Folding the space on both sides of a root splits it in two, twice.
    var c = abs(fract(x) - 0.5);
    c = abs(c - 0.24 * smoothstep(0.20, 0.52, s.r));
    c = abs(c - 0.12 * smoothstep(0.46, 0.86, s.r));
    let d = c / n * TAU * s.r;
    let end = s.open * (0.70 + 0.28 * h1(id + s.seed * 3.0));
    let grown = smoothstep(end, end - 0.14, s.r) * smoothstep(s.k * 1.7 - 0.95, s.k * 1.7 - 0.70, s.r + 0.02);
    let wide = 0.044 * (1.0 - 0.45 * s.force) * (1.0 - 0.72 * s.r) * (1.0 - 0.55 * s.k) + 0.004;
    let line = smoothstep(wide + s.px, wide * 0.35, d) * grown;
    let glow = exp(-d * 22.0) * grown * (1.0 - s.k);
    let beat = exp(-sq((s.r - s.k * 1.5) * 5.5));
    let tone = mix(mix(s.main, s.deep, 0.35), s.hot * 1.9, 0.20 + 0.80 * beat);
    return Ink(tone * 1.35 * line + s.main * 0.50 * glow, 0.72 * line + 0.08 * glow);
}

fn burn(s: Spot) -> Ink {
    let n = fbm(s.p * (2.7 + 1.8 * s.force) + s.seed * 2.0);
    let fine = fbm(s.p * (7.5 + 6.0 * s.force) - s.seed * 3.0);
    let edge = s.open * 0.92 - s.r + (n - 0.5) * 0.62 * s.open;
    let inside = smoothstep(0.0, 0.025, edge);
    let left = wither(s, 0.20, 4.2 + 3.5 * s.force);
    let seam = power(1.0 - abs(2.0 * fine - 1.0), 7.0);
    let cool = 1.0 - s.k;
    var c = mix(s.deep, s.deep * 2.6, fine);
    c += s.hot * 2.6 * exp(-edge * 15.0) * cool + s.main * 2.3 * exp(-edge * 7.0) * cool;
    c += mix(s.main, s.hot, 0.35) * 2.0 * seam * cool + (s.main * 1.8 + s.hot * 0.45) * smoothstep(0.1, 0.7, edge) * power(cool, 4.0);
    c += mix(s.main, s.hot, 0.6) * 3.4 * left.y;
    let halo = s.main * 0.45 * exp(-max(-edge, 0.0) * 10.0) * (1.0 - inside) * cool * cool;
    return Ink(c * inside * left.x + halo, 0.88 * inside * left.x);
}

fn ring(s: Spot) -> Ink {
    // At a steady pace, so that the bomb shows how far it hurts.
    let far = 0.93 * min(s.k * 1.6, 1.0);
    let n = 5.0 + floor(h1(s.seed) * 5.0);
    let wave = 0.020 * sin(s.a * n + s.seed + 4.0 * s.k) + 0.014 * sin(s.a * (n * 2.0 + 1.0) - s.seed * 2.0 - 7.0 * s.k);
    let d = s.r - far * (1.0 + wave);
    let wide = 0.050 * (1.0 - s.k) + 0.008;
    let front = exp(-sq(d / select(wide * 1.6, wide * 0.7, d > 0.0)));
    // The membrane it runs through, stretched thin behind it.
    let web = smoothstep(0.42, 0.62, noise(s.p * 9.0 + s.seed)) * exp(min(d, 0.0) / 0.15) * step(d, 0.0);
    let gone = power(1.0 - s.k, 1.25);
    return Ink((mix(s.main, s.hot, 0.55 * front) * 1.9 * front + s.main * 0.30 * web) * gone, (0.42 * front + 0.05 * web) * gone);
}

fn prick(s: Spot) -> Ink {
    let n = 4 + i32(h1(s.seed + 1.0) * 3.0 + 2.4 * s.force);
    let open = min(s.k * 3.2, 1.0);
    var light = vec3<f32>(0.0);
    var body = 0.0;
    for (var i = 0; i < n; i++) {
        let h = h2(vec2<f32>(f32(i) + 1.0, s.seed * 5.0));
        let b = (f32(i) + 0.5) / f32(n) * 2.0 - 1.0;
        let a = b * (0.85 + 0.30 * s.force) + (h.x - 0.5) * 0.45;
        let q = onto(s.p, vec2<f32>(sin(a), cos(a)));
        let long = (0.36 + 0.58 * h.y) * (1.0 - 0.25 * abs(b)) * open;
        let tail = long * smoothstep(0.30, 1.0, s.k) * 0.92;
        let wide = 0.055 * (1.0 - 0.75 * s.k) * (1.0 - q.x / max(long, 0.01));
        let needle = smoothstep(wide + s.px, wide * 0.2, abs(q.y)) * step(tail, q.x) * step(q.x, long);
        light += mix(s.main, s.hot, needle * (1.0 - s.k)) * needle * 1.9;
        body = max(body, needle * 0.6);
    }
    let cool = (1.0 - s.k) * (1.0 - s.k);
    let core = exp(-s.r * s.r * mix(46.0, 20.0, s.force)) * cool;
    return Ink(light * (1.0 - 0.5 * s.k) + s.hot * 2.6 * core + s.main * 0.7 * exp(-s.r * 6.0) * cool, body * (1.0 - s.k));
}

fn glance(s: Spot) -> Ink {
    let cool = 1.0 - s.k;
    // Two shallow waves along the surface, and slivers that slide off to the sides.
    let q = vec2<f32>(s.p.x, s.p.y * 2.1 + 0.20);
    let d = length(q) - 0.85 * s.open;
    let front = exp(-sq(d / (0.075 * cool + 0.012))) * smoothstep(-0.15, 0.25, q.y);
    let n = noise(vec2<f32>(s.p.x * 9.0, s.seed * 3.0));
    let slide = exp(-abs(s.p.y) * (26.0 + 30.0 * n)) * smoothstep(s.open, s.open * 0.55, abs(s.p.x)) * smoothstep(s.k * 0.9 - 0.2, s.k * 0.9, abs(s.p.x));
    return Ink((mix(s.main, s.hot, front) * 1.5 * front + s.hot * 1.7 * slide + s.hot * 1.4 * exp(-s.r * s.r * 60.0)) * cool, (0.35 * front + 0.4 * slide) * cool);
}

fn sizzle(s: Spot) -> Ink {
    let n = noise(vec2<f32>(s.a * 2.8 + s.seed, s.seed * 5.0 + s.k * 5.0));
    let far = 0.30 + 0.62 * n * n;
    let star = smoothstep(far, 0.0, s.r);
    // Drops of what it melts.
    let g = s.p * 7.0 - normalize(s.p + 0.001) * s.k * 4.0 + s.seed * 7.0;
    let h = h2(floor(g));
    let drops = smoothstep(0.20, 0.08, length(fract(g) - 0.3 - 0.4 * h)) * step(0.62, h.y) * smoothstep(0.85, 0.3, s.r);
    let cool = 1.0 - s.k;
    return Ink((s.hot * 2.6 * star * star + s.main * 1.4 * star + mix(s.main, s.hot, 0.6) * 1.8 * drops) * cool, (0.35 * star + 0.4 * drops) * cool);
}

fn seeds(s: Spot) -> Ink {
    let far = 0.90 * s.open;
    var d = 9.0;
    var which = 0.0;
    var lean = 0.0;
    let n = 36 + i32(30.0 * s.force);
    for (var i = 0; i < n; i++) {
        let f = (f32(i) + 0.5) / f32(n);
        // The golden angle, wound up at first.
        let e = dir(f32(i) * 2.399963 + s.seed + (1.0 - s.open) * (3.2 - 2.4 * f) + 0.5 * s.k);
        let q = onto(s.p - e * far * sqrt(f), e);
        let size = 0.060 * (1.0 - 0.24 * s.force) * (0.50 + 0.65 * f) * (1.0 - 0.80 * smoothstep(0.35, 1.0, s.k)) * min(s.open * 1.6, 1.0);
        // Round towards the middle, pointed outwards.
        let one = length(vec2<f32>(q.x * 0.62, q.y * (1.0 + 7.0 * max(q.x, 0.0)))) - size;
        if one < d {
            d = one;
            which = f;
            lean = dot(s.p - e * far * sqrt(f), SUN) / max(size, 0.001);
        }
    }
    let inside = smoothstep(s.px, -s.px, d);
    let glow = exp(-max(d, 0.0) * 24.0) * (1.0 - s.k);
    let c = mix(mix(s.hot, s.main, smoothstep(0.0, 0.55, which)), s.deep, 0.45 * smoothstep(0.4, -0.8, lean)) + s.hot * 0.6 * smoothstep(0.2, 1.0, lean);
    let heart = exp(-s.r * s.r * 20.0) * power(1.0 - s.k, 4.0);
    return Ink(c * 1.45 * inside + s.main * 0.40 * glow + s.hot * 2.0 * heart, 0.86 * inside + 0.08 * glow);
}

fn wings(s: Spot) -> Ink {
    let beat = 0.62 + 0.38 * cos(s.k * 13.0 + s.seed);
    let q = vec2<f32>(abs(s.p.x) / max(beat * s.open, 0.05), s.p.y / max(s.open, 0.05));
    let up = onto(q - vec2<f32>(0.40, 0.26), dir(0.62)) / vec2<f32>(0.52, 0.30);
    let low = onto(q - vec2<f32>(0.32, -0.32), dir(-0.95)) / vec2<f32>(0.40, 0.25);
    let edge = 0.05 * sin(s.a * 17.0 + s.seed);
    let u = length(up) + edge;
    let l = length(low) + edge;
    let left = wither(s, 0.22, 4.5);
    let above = smoothstep(1.0, 0.94, u);
    let below = smoothstep(1.0, 0.94, l) * (1.0 - above);
    let inside = max(above, below) * left.x;
    let far = select(l, u, above > 0.5);
    let vein = power(0.5 + 0.5 * cos(atan2(q.y, q.x) * 26.0), 6.0);
    var c = mix(s.main * 1.1, mix(s.main, s.deep, 0.7), smoothstep(0.2, 0.9, far)) + s.hot * (0.30 * vein + 0.75 * smoothstep(0.80, 0.98, far));
    // The eye on each wing opens last.
    let eye = length(q - vec2<f32>(0.50, 0.30)) / 0.135;
    c = mix(c, s.deep * 0.5, smoothstep(1.0, 0.9, eye) * above);
    c += s.hot * 2.2 * smoothstep(0.52, 0.42, eye) * above;
    c += s.hot * 2.4 * left.y;
    return Ink(c * 1.15 * inside, 0.84 * inside);
}

fn gills(s: Spot) -> Ink {
    let n = 30.0 + 2.0 * floor(h1(s.seed) * 8.0 + 14.0 * s.force);
    let sway = 0.05 * sin(s.a * 5.0 + s.seed) + 0.03 * sin(s.a * 11.0 - s.seed);
    let far = s.open * (0.90 + sway);
    let near = far * (0.20 + 0.62 * smoothstep(0.15, 1.0, s.k));
    let band = smoothstep(near - 0.03, near + 0.07, s.r) * smoothstep(far, far - s.px * 2.0 - 0.015, s.r);
    let bend = s.a + 0.35 * (s.r - 0.5) * sin(s.seed) + 0.6 * (1.0 - s.open);
    let line = 0.5 + 0.5 * cos(bend * n);
    // Every other gill is shorter.
    let short = 0.5 + 0.5 * cos(bend * n * 0.5);
    let gill = power(line, 1.4) * mix(1.0, short, smoothstep(far * 0.75, far * 0.45, s.r));
    let left = wither(s, 0.50, 5.0);
    var c = mix(s.deep * 1.3, s.main * 1.15, gill) + s.hot * 0.9 * smoothstep(far - 0.12, far, s.r) * (0.5 + 0.5 * gill);
    c += s.hot * 1.6 * power(1.0 - s.k, 4.0);
    c += s.hot * 2.2 * left.y;
    return Ink(c * band * left.x, 0.80 * band * left.x);
}

fn bubbles(s: Spot) -> Ink {
    var light = vec3<f32>(0.0);
    var body = 0.0;
    for (var i = 0; i < 15; i++) {
        let f = f32(i);
        let h = h2(vec2<f32>(f + 1.0, s.seed * 7.0));
        let g = h2(vec2<f32>(f + 40.0, s.seed * 7.0));
        let at = dir(h.x * TAU) * s.open * (0.10 + 0.72 * sqrt(h.y)) + vec2<f32>(0.03 * sin(s.k * 9.0 + f), 0.10 * s.k);
        let q = s.p - at;
        let end = 0.40 + 0.55 * g.y;
        let old = max(s.k - end, 0.0) / 0.12;
        let size = (0.050 + 0.115 * g.x * g.x) * min(s.open * 1.5, 1.0) * (1.0 + 0.5 * min(old, 1.0));
        let d = length(q);
        let rim = smoothstep(size + s.px, size - s.px, d) * smoothstep(size * mix(0.45, 0.88, min(old, 1.0)), size, d);
        let whole = 1.0 - smoothstep(0.0, 0.2, old);
        let glint = smoothstep(0.32, 0.12, length(q / size - SUN * 0.52)) * whole;
        let film = smoothstep(size + s.px, size - s.px, d) * whole;
        let here = 1.0 - min(old, 1.0);
        light += (mix(s.main, s.hot, 0.35) * 1.5 * rim + s.hot * 1.9 * glint + s.main * 0.24 * film) * here;
        body = max(body, (0.55 * rim + 0.30 * film + 0.5 * glint) * here);
    }
    let heart = exp(-s.r * s.r * 16.0) * power(1.0 - s.k, 4.0);
    return Ink(light + s.hot * 1.5 * heart, body);
}

fn crack(s: Spot) -> Ink {
    let grid = 3.1 + 2.4 * s.force;
    let q = s.p / (0.50 + 0.62 * s.open) * grid + s.seed * 5.0;
    let middle = s.seed * 5.0;
    let base = floor(q);
    var near = 9.0;
    var next = 9.0;
    var own = vec2<f32>(0.0);
    var at = vec2<f32>(0.0);
    for (var i = 0; i < 9; i++) {
        let o = base + vec2<f32>(f32(i % 3 - 1), f32(i / 3 - 1));
        let h = h2(o + 0.5);
        let c = o + 0.15 + 0.70 * h;
        let d = length(c - q);
        if d < near {
            next = near;
            near = d;
            own = h;
            at = c;
        } else if d < next {
            next = d;
        }
    }
    let gap = 0.05 + 0.62 * power(s.k, 1.25) * (0.55 + 0.75 * own.x);
    let wall = next - near;
    let whole = step(length(at - middle), grid * (0.80 - 0.18 * own.y));
    let shard = smoothstep(gap, gap + 0.05, wall) * whole;
    let lean = dot(own - 0.5, SUN) + 0.35 * dot(normalize(q - at + 0.001), SUN) * smoothstep(0.5, 0.0, wall);
    let fade = 1.0 - smoothstep(0.72, 1.0, s.k);
    // Lit on one side and dark at the other edge, so that it reads as something solid on light ground too.
    let edge = smoothstep(gap + 0.16, gap + 0.03, wall);
    let c = mix(s.deep * 1.2, mix(s.main, s.hot, 0.35), clamp(0.72 + 1.2 * lean, 0.0, 1.0)) + mix(-0.5 * s.main, s.hot * 0.8, step(0.0, lean)) * edge;
    // Light breaks out between the pieces.
    let shine = (1.0 - shard) * exp(-s.r * s.r * 5.5) * (1.0 - s.k) * (1.0 - s.k);
    return Ink((max(c, vec3<f32>(0.0)) * 1.15 * shard) * fade + (s.hot * 1.5 + s.main) * 1.1 * shine, 0.96 * shard * fade + 0.1 * shine);
}

fn burr(s: Spot) -> Ink {
    let n = 13.0 + floor(h1(s.seed + 4.0) * 9.0);
    var needle = 0.0;
    var tone = 0.0;
    let at = floor(s.a / TAU * n);
    for (var j = -1; j <= 1; j++) {
        let i = at + f32(j);
        let id = i - floor(i / n) * n;
        let h = h2(vec2<f32>(id + 1.0, s.seed * 2.0));
        let q = onto(s.p, dir((i + 0.5 + (h.x - 0.5) * 0.8) / n * TAU));
        let long = s.open * (0.45 + 0.50 * h.y);
        let tail = long * smoothstep(0.18, 1.0, s.k) * 0.90;
        let wide = 0.052 * (1.0 - 0.6 * s.k) * (1.0 - q.x / max(long, 0.01));
        let one = smoothstep(wide + s.px, wide * 0.25, abs(q.y)) * step(tail, q.x) * step(q.x, long);
        if one > needle {
            needle = one;
            tone = q.x / max(long, 0.01);
        }
    }
    let cool = 1.0 - s.k;
    let core = exp(-s.r * s.r * 26.0) * cool * cool;
    let c = mix(s.main, s.hot, tone * 0.8);
    return Ink(c * 1.7 * needle * (0.4 + 0.6 * cool) + s.hot * 2.4 * core + s.main * 0.6 * exp(-s.r * 5.5) * cool * cool, 0.72 * needle * smoothstep(0.0, 0.3, cool));
}

// --- machines ----------------------------------------------------------------------

// How far a bolt strays from its way: straight from one corner to the next, and other corners after every jump.
fn zig(x: f32, seed: f32) -> f32 {
    return mix(h1(floor(x) + seed), h1(floor(x) + 1.0 + seed), fract(x)) - 0.5;
}

fn arc(s: Spot) -> Ink {
    let n = 4 + i32(h1(s.seed + 6.0) * 2.99 + 4.0 * s.force);
    // It stands for a moment and strikes again somewhere else.
    let jump = floor(s.k * 6.0);
    let blink = 1.0 - 0.45 * fract(s.k * 6.0);
    let fine = 5.0 + 5.0 * s.force;
    var light = vec3<f32>(0.0);
    var body = 0.0;
    for (var i = 0; i < n; i++) {
        let own = s.seed * 17.0 + f32(i) * 7.3 + jump * 31.0;
        let h = h2(vec2<f32>(f32(i) + 1.0 + jump * 5.0, s.seed * 3.0));
        if h.y < 0.75 * s.k {
            continue;
        }
        let q = onto(s.p, dir((f32(i) + 0.8 * h.x) / f32(n) * TAU + s.seed));
        let long = (0.45 + 0.48 * h1(own)) * min(s.k * 6.0 + 0.35, 1.0);
        if q.x < 0.0 || q.x > long {
            continue;
        }
        let u = q.x / long;
        let stray = 0.20 * smoothstep(0.0, 0.25, q.x);
        let way = stray * (zig(q.x * fine, own) + 0.45 * zig(q.x * fine * 2.7, own + 3.0));
        var d = abs(q.y - way);
        // Halfway a second bolt leaves the first.
        let side = select(-1.0, 1.0, h1(own + 5.0) > 0.5);
        let from_here = max(q.x - 0.42 * long, 0.0);
        if from_here > 0.0 {
            d = min(d, abs(q.y - way - side * from_here * 0.62 - 0.10 * zig(q.x * fine * 1.8, own + 9.0) * smoothstep(0.0, 0.1, from_here)) + 0.006);
        }
        let wide = 0.022 * (1.0 - 0.7 * u) * (1.0 - 0.4 * s.force) + 0.003;
        let core = smoothstep(wide + s.px, wide * 0.3, d);
        let glow = exp(-d * 24.0) * (1.0 - 0.6 * u);
        light += mix(s.main, s.hot, 0.8) * 2.6 * core + s.main * 0.85 * glow;
        body = max(body, 0.75 * core + 0.12 * glow);
    }
    let cool = 1.0 - s.k * s.k;
    let knot = exp(-s.r * s.r * 60.0);
    return Ink((light + s.hot * 2.4 * knot * (1.0 - s.k)) * cool * blink, max(body, 0.5 * knot) * cool);
}

fn iris(s: Spot) -> Ink {
    let n = 6 + i32(h1(s.seed + 2.0) * 3.99);
    // Shut at first, then open, and then the blades come off.
    let hole = 0.50 * s.open;
    let loose = 0.42 * smoothstep(0.30, 1.0, s.k);
    let turned = s.seed + 1.4 * (1.0 - s.open);
    let step_by = TAU / f32(n);
    let far = 0.42 + 0.34 * s.open;
    var d = -9.0;
    var lean = 0.0;
    var along = 0.0;
    var which = 0.0;
    for (var i = 0; i < n; i++) {
        let here = dir(f32(i) * step_by + turned);
        let next = dir((f32(i) + 1.0) * step_by + turned);
        // Each blade slides off along its own edge.
        let q = s.p - (here * 0.6 + vec2<f32>(-here.y, here.x)) * loose * (0.8 + 0.4 * h1(f32(i) + s.seed));
        let one = min(min(dot(q, here) - hole, hole - dot(q, next)), far - length(q));
        if one > d {
            d = one;
            which = f32(i);
            along = dot(q, vec2<f32>(-here.y, here.x));
            lean = dot(here, SUN);
        }
    }
    let inside = smoothstep(0.0, s.px * 2.0, d);
    let fade = 1.0 - smoothstep(0.70, 1.0, s.k);
    // Ground steel: fine lines along the blade, one bright edge.
    let ground = 0.86 + 0.22 * noise(vec2<f32>(along * 40.0, which * 7.0 + s.seed));
    var c = mix(s.deep * 1.7, mix(s.main, s.hot, 0.25), clamp(0.52 + 0.55 * lean, 0.0, 1.0)) * ground;
    c += s.hot * 1.5 * smoothstep(0.035, 0.0, d) * (0.45 + 0.55 * max(lean, 0.0)) + s.main * 2.0 * exp(-d * 18.0) * (1.0 - s.k);
    // The light that it held back.
    let cool = (1.0 - s.k) * (1.0 - s.k);
    let shine = exp(-s.r * s.r * 9.0) * cool * (1.0 - inside);
    return Ink(c * 1.15 * inside * fade + (s.hot * 2.2 + s.main * 1.2) * shine, 0.90 * inside * fade + 0.15 * shine);
}

fn cells(s: Spot) -> Ink {
    let grid = 5.0 + 3.6 * s.force;
    let size = vec2<f32>(1.0, 1.7320508);
    let q = s.p * grid + vec2<f32>(h1(s.seed), h1(s.seed + 1.0));
    // Two grids of rectangles, half a step apart, make one of hexagons.
    let low = floor(q / size) + 0.5;
    let high = floor((q - vec2<f32>(0.5, 1.0)) / size) + 0.5;
    let a = q - low * size;
    let b = q - (high + 0.5) * size;
    let first = dot(a, a) < dot(b, b);
    let at = select(b, a, first);
    let id = select(high + 0.5, low, first);
    let h = h2(id * 2.0 + s.seed * 3.0);
    let far = length(q - at - vec2<f32>(h1(s.seed), h1(s.seed + 1.0))) / grid;
    // They light up outwards and go out in no order, each with a last flicker.
    let on = step(far, 0.90 * s.open - 0.10 * h.x);
    let end = 0.22 + 0.72 * h.y * (1.0 - 0.45 * far);
    let old = (s.k - end) / 0.14;
    let flicker = select(1.0, step(0.45, fract(old * 3.0 + h.x)) * step(old, 1.0), old > 0.0);
    let shut = 0.47 - 0.10 * clamp(old, 0.0, 1.0);
    let d = shut - max(dot(abs(at), size * 0.5), abs(at).x);
    let soft = s.px * grid;
    let inside = smoothstep(0.0, soft * 1.5, d) * on;
    let rim = smoothstep(0.10, 0.02, d) * inside;
    let young = exp(-max(s.k - far * 0.35, 0.0) * 9.0);
    let lit = flicker * (0.35 + 0.65 * h.x);
    var c = mix(s.deep * 1.4, s.main * 0.75, lit * 0.8) + s.main * 1.5 * rim * flicker + s.hot * 0.9 * rim * lit + s.hot * 1.5 * young;
    let fade = 1.0 - smoothstep(0.80, 1.0, s.k);
    let dead = select(1.0, 0.55, old > 1.0);
    return Ink(c * inside * fade * dead, 0.80 * inside * fade * dead);
}

fn weld(s: Spot) -> Ink {
    let n = 15 + i32(h1(s.seed + 8.0) * 6.0 + 13.0 * s.force);
    let t = 1.0 - power(1.0 - s.k, 2.2);
    var light = vec3<f32>(0.0);
    var body = 0.0;
    for (var i = 0; i < n; i++) {
        let h = h2(vec2<f32>(f32(i) + 1.0, s.seed * 4.0));
        let g = h2(vec2<f32>(f32(i) + 60.0, s.seed * 4.0));
        let q = onto(s.p, dir((f32(i) + 1.4 * h.x) / f32(n) * TAU));
        let head = t * (0.34 + 0.62 * h.y);
        let tail = head - (0.10 + 0.22 * g.x) * (1.0 - 0.8 * s.k) * min(s.k * 6.0, 1.0);
        // They bend a little on their way.
        let y = q.y - (g.y - 0.5) * 0.35 * q.x * q.x;
        let wide = (0.017 - 0.006 * s.force) * (0.6 + 0.8 * g.x) * (1.0 - 0.55 * s.k);
        let on = smoothstep(tail, head, q.x) * step(q.x, head);
        let line = smoothstep(wide + s.px, wide * 0.2, abs(y)) * on;
        // Where one ends, it forks into a few hairs.
        let e = vec2<f32>(q.x - head, y);
        let sr = length(e);
        let when = smoothstep(0.30 + 0.35 * g.y, 0.55 + 0.35 * g.y, s.k);
        let hair = pow(abs(cos(atan2(e.y, e.x + 1e-6) * 2.5 + g.x * 6.0)), 14.0);
        let reach = 0.013 * (1.0 - 0.5 * s.k) + 0.10 * when * hair * (0.6 + 0.4 * h.x);
        let tip = smoothstep(reach + s.px, reach * 0.35, sr);
        let heat = 1.0 - 0.75 * s.k;
        light += mix(s.main, s.hot, heat * on) * (2.3 * line) + mix(s.main, s.hot, heat) * 2.4 * tip * (1.0 - 0.6 * s.k);
        body = max(body, 0.65 * max(line, tip));
    }
    let cool = (1.0 - s.k) * (1.0 - s.k);
    let core = exp(-s.r * s.r * 30.0) * cool;
    let fade = 1.0 - smoothstep(0.82, 1.0, s.k);
    return Ink(light * fade + s.hot * 3.0 * core + s.main * 0.7 * exp(-s.r * 5.0) * cool, body * fade);
}

// A wheel in the flat: outside of it above zero.
fn wheel(p: vec2<f32>, n: f32, size: f32) -> f32 {
    let r = length(p);
    let a = atan2(p.y, p.x + 1e-6);
    let tooth = smoothstep(-0.30, 0.30, cos(a * n));
    let rim = max(r - size * (0.80 + 0.17 * tooth), size * 0.58 - r);
    // Five spokes and a hub.
    let w = (fract(a / TAU * 5.0) - 0.5) * TAU / 5.0;
    let spoke = max(abs(r * sin(w)) - size * 0.060, r - size * 0.62);
    let hub = max(r - size * 0.24, size * 0.10 - r);
    return min(rim, min(max(spoke, size * 0.18 - r), hub));
}

fn cog(s: Spot) -> Ink {
    let n = 9.0 + floor(h1(s.seed + 1.0) * 4.0 + 7.0 * s.force);
    // Two more teeth, each with a jerk, and then it flies apart.
    let teeth = min(s.k * 7.0, 2.0);
    let turned = (floor(teeth) + smoothstep(0.0, 0.35, fract(teeth))) / n * TAU * select(-1.0, 1.0, h1(s.seed) > 0.5) + s.seed;
    let loose = smoothstep(0.24, 1.0, s.k);
    let m = 5.0;
    let part = floor((s.a - s.seed) / TAU * m);
    let out = dir((part + 0.5) / m * TAU + s.seed);
    let h = h1(part + s.seed * 3.0 + 11.0);
    let moved = s.p - out * loose * (0.16 + 0.16 * h);
    let swing = (h - 0.5) * 1.1 * loose + turned;
    let q = vec2<f32>(moved.x * cos(swing) + moved.y * sin(swing), moved.y * cos(swing) - moved.x * sin(swing));
    let size = 0.72 * (0.55 + 0.45 * s.open);
    let d = wheel(q, n, size);
    // The gaps between the pieces, with a rough edge.
    let w = abs(fract((s.a - s.seed) / TAU * m) - 0.5);
    let gap = (0.5 - w) * TAU / m * s.r - loose * 0.10 * (0.6 + 0.8 * noise(s.p * 14.0));
    let hard = max(d, select(-9.0, -gap, loose > 0.0));
    let lean = clamp((wheel(q + SUN * 0.025, n, size) - d) / 0.025, -1.0, 1.0);
    let inside = smoothstep(s.px, -s.px, hard);
    let fade = 1.0 - smoothstep(0.74, 1.0, s.k);
    let cool = (1.0 - s.k) * (1.0 - s.k);
    var c = mix(s.deep * 1.5, s.main, clamp(0.60 + 0.35 * dot(normalize(s.p + 0.001), SUN), 0.0, 1.0));
    c += s.hot * 1.1 * max(lean, 0.0) * smoothstep(-0.05, 0.0, d) + s.hot * 1.8 * cool * smoothstep(-0.08, 0.0, hard);
    let glow = exp(-max(hard, 0.0) * 14.0) * (1.0 - inside) * cool;
    let heart = exp(-s.r * s.r * 26.0) * cool;
    return Ink(c * 1.15 * inside * fade + s.main * 0.75 * glow + s.hot * 1.8 * heart, 0.92 * inside * fade + 0.1 * heart);
}

fn dial(s: Spot) -> Ink {
    let n = 24.0;
    let far = 0.86 * (0.35 + 0.65 * s.open);
    // The hand goes round once, faster and faster, and every mark it has passed comes off.
    let hand = s.k * s.k * 1.5 + 0.18 * s.k;
    let from_top = fract((s.a - s.seed) / TAU);
    let x = from_top * n;
    let mark = floor(x);
    let w = (fract(x) - 0.5) / n * TAU * s.r;
    let since = max(hand - (mark + 0.5) / n, 0.0);
    let long = step(mark - floor(mark / 6.0) * 6.0, 0.5);
    let off = since * (0.5 + 0.8 * h1(mark + s.seed));
    let mid = far * (0.90 - 0.05 * long) + off * 0.5;
    let half_long = 0.045 + 0.050 * long;
    let d = max(abs(w) - 0.013 - 0.010 * long, abs(s.r - mid) - half_long);
    let left = 1.0 - smoothstep(0.10, 0.42, since);
    let ticks = smoothstep(s.px, -s.px, d) * left;
    // The ring they stand on is there as long as the hand has not come by.
    let ring_here = exp(-sq((s.r - far * 0.76) / 0.012)) * step(hand, from_top) * 0.8;
    let inner = exp(-sq((s.r - far * 0.30) / 0.014)) * (1.0 - s.k);
    let q = onto(s.p, dir(min(hand, 1.0) * TAU + s.seed));
    let still = 1.0 - smoothstep(0.80, 0.98, hand);
    let needle = smoothstep(0.022 + s.px, 0.004, abs(q.y) * (0.6 + q.x)) * step(-0.12, q.x) * step(q.x, far * 0.74) * still;
    // What it has just swept over still glows.
    let trail = exp(-fract(hand - from_top + 1.0) * 7.0) * step(from_top, hand) * smoothstep(far * 0.80, far * 0.2, s.r) * still;
    let cool = 1.0 - s.k;
    let fade = 1.0 - smoothstep(0.80, 1.0, s.k);
    let hub = exp(-s.r * s.r * 120.0) * still;
    var c = mix(s.main * 1.3, s.hot * 1.9, exp(-since * 14.0) * step(0.0001, since) + 0.25) * ticks;
    c += s.main * 1.3 * ring_here + s.main * 0.9 * inner + s.hot * 2.3 * (needle + hub) + s.main * 0.55 * trail;
    c += s.hot * 1.6 * exp(-s.r * s.r * 14.0) * cool * cool * cool * cool;
    return Ink(c * fade, (0.80 * ticks + 0.45 * ring_here + 0.70 * needle + 0.16 * trail + 0.5 * hub) * fade);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let tag = get_tag(in.instance_index);
    let row = min((tag >> 5u) & 31u, TINTS - 1u);
    var s: Spot;
    s.p = vec2<f32>(in.uv.x - 0.5, 0.5 - in.uv.y) * 2.0;
    s.px = max(fwidth(in.uv.x), 1e-4) * 2.0;
    s.r = length(s.p);
    s.a = atan2(s.p.y, s.p.x + 1e-6);
    s.seed = f32((tag >> 10u) & 127u) * 0.37 + 0.11;
    s.k = f32((tag >> 17u) & 511u) / 511.0;
    s.force = f32((tag >> 26u) & 63u) / 63.0;
    let late = 1.0 - min(s.k * 1.9, 1.0);
    s.open = 1.0 - late * late * late;
    s.hot = dyes.rows[row].hot.rgb;
    s.main = dyes.rows[row].main.rgb;
    s.deep = dyes.rows[row].deep.rgb;
    if s.r > 1.0 {
        discard;
    }
    var ink = Ink(vec3<f32>(0.0), 0.0);
    // The numbers are those of `Shape` in `burst.rs`.
    switch tag & 31u {
        case 0u: { ink = flash(s); }
        case 1u: { ink = bloom(s); }
        case 2u: { ink = splash(s); }
        case 3u: { ink = puff(s); }
        case 4u: { ink = crystal(s); }
        case 5u: { ink = roots(s); }
        case 6u: { ink = burn(s); }
        case 7u: { ink = ring(s); }
        case 8u: { ink = prick(s); }
        case 9u: { ink = glance(s); }
        case 10u: { ink = sizzle(s); }
        case 11u: { ink = seeds(s); }
        case 12u: { ink = wings(s); }
        case 13u: { ink = gills(s); }
        case 14u: { ink = bubbles(s); }
        case 15u: { ink = crack(s); }
        case 16u: { ink = burr(s); }
        case 17u: { ink = arc(s); }
        case 18u: { ink = iris(s); }
        case 19u: { ink = cells(s); }
        case 20u: { ink = weld(s); }
        case 21u: { ink = cog(s); }
        case 22u: { ink = dial(s); }
        default: {}
    }
    let rim = smoothstep(1.0, 0.94, s.r);
    // Whatever lies above the fight, on a wall or a boss, is fainter, because shots may pass below it.
    let here = rim * select(1.0, 0.82, in.world_position.z > 0.2);
    return vec4<f32>(ink.light * here, saturate(ink.body * here));
}
