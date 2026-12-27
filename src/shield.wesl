// The shield's skin: a ball of living cells around the ship. Its edge glows into the air, a heartbeat runs down it, a
// hit sends a wave through it, and the colour is its temperature.
//
// The mesh is a ball `HALO` times as large as the skin, to have room for the glow. The skin itself is worked out for
// each pixel, which keeps its edge smooth. Front faces draw the near side and the glow, back faces the far side, so
// that the ship is in between.
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_functions::get_local_from_world,
    mesh_view_bindings::view,
};

// The same as in `shield.rs`.
const HALO: f32 = 1.5;
struct Skin {
    // Colours from cold to bursting.
    tints: array<vec4<f32>, 5>,
    // Where it was struck, and how many seconds ago.
    hits: array<vec4<f32>, 4>,
    heat: f32,
    // From 0 to 1, how much of the ship it covers.
    grown: f32,
    time: f32,
    // Heartbeats so far.
    beat: f32,
    // 1 while it flies to pieces.
    torn: f32,
    // How closely the cells sit.
    weave: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> skin: Skin;

fn tint(heat: f32) -> vec3<f32> {
    let at = clamp(heat, 0.0, 1.0) * 4.0;
    let i = min(u32(at), 3u);
    return mix(skin.tints[i].rgb, skin.tints[i + 1u].rgb, at - f32(i));
}

fn hash(p: vec3<f32>) -> vec3<f32> {
    var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.xxy + q.yxx) * q.zyx);
}

// How far it is to the middle of the nearest cell and to its wall, and a number that belongs to the cell.
fn cell(p: vec3<f32>) -> vec3<f32> {
    let base = floor(p);
    let f = p - base;
    var near = 8.0;
    var next = 8.0;
    var own = 0.0;
    for (var i = 0; i < 27; i++) {
        let o = vec3<f32>(f32(i % 3 - 1), f32((i / 3) % 3 - 1), f32(i / 9 - 1));
        let h = hash(base + o);
        let d = length(o + 0.5 + 0.36 * sin(skin.time * 0.9 + 6.2832 * h) - f);
        if d < near {
            next = near;
            near = d;
            own = h.x;
        } else if d < next {
            next = d;
        }
    }
    return vec3<f32>(near, next - near, own);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // The line of sight, where the skin is a ball of radius 1.
    let to_skin = get_local_from_world(in.instance_index);
    let eye = HALO * (to_skin * vec4<f32>(view.world_position, 1.0)).xyz;
    let ray = normalize(HALO * (to_skin * vec4<f32>(in.world_position.xyz, 1.0)).xyz - eye);
    let along = -dot(eye, ray);
    let miss = length(eye + along * ray);
    let pixel = max(fwidth(miss), 1e-4);

    // Warm light for a hot shield, or red would turn pink.
    let hot = smoothstep(0.15, 0.55, skin.heat);
    let spark = mix(vec3<f32>(0.70, 0.90, 1.0), vec3<f32>(1.0, 0.50, 0.12), hot);
    let beat = fract(skin.beat);
    let glowing = 1.0 + 0.9 * skin.heat + 0.8 * skin.heat * exp(-7.0 * beat);

    // The glow in the air around it.
    var light = vec3<f32>(0.0);
    var body = 0.0;
    let far = max(miss - 1.0, 0.0);
    if front && skin.torn < 0.5 {
        let fade = 1.0 - smoothstep(0.15, HALO - 1.0, far);
        light = tint(skin.heat) * (0.30 * exp(-13.0 * far) + 0.10 * exp(-4.0 * far)) * fade * glowing * skin.grown * smoothstep(0.80, 1.0, miss);
    }

    let inside = clamp((1.0 - miss) / pixel + 0.5, 0.0, 1.0);
    if inside > 0.0 {
        let facing = sqrt(max(1.0 - miss * miss, 0.0));
        let p = normalize(eye + (along - select(-facing, facing, front)) * ray);
        // It turns about the ship's long axis, so the two sides move against each other.
        let a = skin.time * 0.4;
        let c = cell(skin.weave * vec3<f32>(p.x * cos(a) + p.z * sin(a), p.y, p.z * cos(a) - p.x * sin(a)));
        let wall = exp(-30.0 * c.y) + 0.30 * exp(-7.0 * c.y);

        // It closes from the tail to the nose, and opens the same way back. A burst one loses cell after cell.
        let gone = 1.0 - skin.grown;
        let open = skin.grown * 2.7 - 1.35 - p.y - 0.2 * (c.z - 0.5);
        let torn = skin.torn > 0.5;
        let here = select(step(0.0, open), step(gone, c.z), torn);
        let seam = select(exp(-9.0 * max(open, 0.0)) * smoothstep(0.0, 0.1, gone), 0.5 * wall + 0.12, torn);

        var wave = 0.0;
        var struck = 0.0;
        for (var i = 0; i < 4; i++) {
            let hit = skin.hits[i];
            let d = acos(clamp(dot(p, hit.xyz), -1.0, 1.0));
            let behind = (d - 4.4 * hit.w) / 0.17;
            wave += exp(-behind * behind - 2.4 * hit.w);
            struck += exp(-4.5 * d * d - 3.2 * hit.w);
        }
        // Two waves close to each other, from the nose to the tail, as a heart beats.
        let run = 1.25 - 4.2 * beat - p.y;
        let pulse = (exp(-30.0 * run * run) + 0.6 * exp(-30.0 * (run - 0.55) * (run - 0.55))) * (1.0 - beat);

        // Some cells run hotter than others, most of all where it was struck.
        let hue = tint(skin.heat * (1.0 + 0.30 * (c.z - 0.5)) + 0.28 * min(struck, 1.0));
        let edge = 1.0 - facing;
        // Lit from the upper left like everything else, and the light gathers again on the other side, as in a drop.
        let sun = normalize(vec3<f32>(-0.50, 0.62, 0.60));
        let lit = 0.70 + 0.55 * dot(p, sun);
        let rim = (0.55 * pow(edge, 1.7) + 2.2 * pow(edge, 7.0)) * lit;
        var skin_light = hue * (0.03 + rim + wall * (0.34 + 0.9 * edge + 0.6 * skin.heat) + (0.05 + 0.20 * skin.heat) * (1.0 - smoothstep(0.0, 0.45, c.x)));
        skin_light += hue * pulse * (0.10 + 0.9 * wall + 0.5 * edge);
        skin_light *= glowing;
        skin_light += mix(hue, spark, 0.5) * (1.3 * wave + 0.7 * struck + 2.2 * seam);
        if front {
            let glint = saturate(dot(p, sun));
            skin_light += vec3<f32>(1.0, 0.98, 0.94) * (0.9 * pow(glint, 260.0) + 0.10 * pow(glint, 18.0));
        } else {
            skin_light += mix(hue, spark, 0.4) * 0.8 * pow(saturate(-dot(p, sun)), 7.0) * (0.3 + edge);
        }
        let depth = select(0.55, 1.0, front) * here * inside;
        light += skin_light * depth;
        // It takes some of the light behind it, or it would be lost before snow and sand.
        body = saturate(0.03 + 0.62 * pow(edge, 2.0) + 0.16 * wall + 0.25 * wave) * depth;
    }
    return vec4<f32>(light, body);
}
