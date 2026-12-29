//! The sea above the reef, on a phone. It lies over the whole picture, and with the full light of a solid thing it took the chip up
//! to a tenth of a frame.

use bevy::{asset::embedded_asset, prelude::*, render::render_resource::{AsBindGroup, ShaderType}, shader::ShaderRef};

/// What `sea.wesl` draws.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct Sea {
    #[uniform(0)]
    pub swell: Swell,
    #[texture(1)]
    #[sampler(2)]
    pub net: Handle<Image>,
}

/// The same as in `sea.wesl`.
#[derive(ShaderType, Clone)]
pub struct Swell {
    pub tint: LinearRgba,
    /// Moves the net of light along with the land.
    pub shift: Vec2,
    /// How often the net repeats across the sheet.
    pub scale: f32,
    /// How bright the net is.
    pub glint: f32,
}

impl Material for Sea {
    fn fragment_shader() -> ShaderRef {
        "embedded://diastole/sea.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "sea.wesl");
    app.add_plugins(MaterialPlugin::<Sea>::default());
}
