// The sea above the reef, on a phone: a flat sheet of tinted glass with a net of light on it. It covers the whole picture, so it asks
// for the light of the sun and leaves out all that a flat sheet does not show.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{view, lights, fog};
import bevy_pbr::render::fog::linear_fog;

// What the sky adds to the sun. Chosen so that it looks like the sea that Bevy lights, in fast graphics.
const SKY: f32 = 400.0;

// The same as in `sea.rs`.
struct Swell {
    tint: vec4<f32>,
    shift: vec2<f32>,
    scale: f32,
    glint: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> swell: Swell;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var net: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var net_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let sun = lights.directional_lights[0];
    let light = (sun.color.rgb * saturate(sun.direction_to_light.z) / 3.14159265 + SKY) * view.exposure;
    let glints = textureSample(net, net_sampler, in.uv * swell.scale + swell.shift).rgb * swell.glint;
    let color = swell.tint.rgb * light + glints * swell.tint.a;
    return linear_fog(fog, vec4<f32>(color, swell.tint.a), distance(in.world_position.xyz, view.world_position), vec3<f32>(0.0));
}
