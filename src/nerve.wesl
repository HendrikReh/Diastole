// The corona around a ship whose pilot takes risks: tongues of violet light, like the petals of a night flower. The
// bolder, the longer they are, and each near miss makes them flare.
import bevy_pbr::render::forward_io::VertexOutput;

// The same as in `nerve.rs`.
const REACH: f32 = 4.4;
struct Light {
    glow: f32,
    kick: f32,
    time: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> light: Light;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = (in.uv - 0.5) * 2.0 * REACH;
    let r = length(p);
    let a = atan2(p.y, p.x);
    let t = light.time;

    // Two rows of petals that sway against each other.
    let wide = 0.5 + 0.5 * cos(9.0 * a + 1.4 * sin(0.9 * t) + 0.5 * r);
    let fine = 0.5 + 0.5 * cos(16.0 * a - 1.5 * t + 1.6 * sin(3.0 * a + 0.7 * t));
    let petal = wide * wide * (0.45 + 0.55 * fine);

    // The light starts at the wings and leaves the ship itself as it is.
    let far = max(r - 1.20, 0.0);
    let long = mix(0.45, 1.55, light.glow) * (0.35 + 0.85 * petal) + 0.35 * light.kick;
    let tongue = exp(-1.5 * far * far / (long * long));
    let hollow = smoothstep(0.80, 1.50, r);
    let rim = 1.0 - smoothstep(0.75 * REACH, REACH, r);
    let veins = 0.55 + 0.45 * smoothstep(0.55, 0.95, petal);

    let shine = tongue * (0.30 + 0.70 * petal) * veins * hollow * rim;
    let strength = (0.55 + 1.35 * light.glow + 0.80 * light.kick) * smoothstep(0.0, 0.10, light.glow);
    let hue = mix(vec3<f32>(0.34, 0.03, 1.0), vec3<f32>(1.0, 0.30, 0.95), saturate(tongue * petal * (0.45 + 0.75 * light.glow)));
    // It shades the ground a little, or bright sand would swallow it.
    let shade = saturate(0.75 * shine * strength + 0.22 * exp(-1.1 * far) * hollow * rim * light.glow);
    return vec4<f32>(hue * shine * strength, shade);
}
