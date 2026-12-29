//! What runs in the channels of the bionic world: blood and the like, with waves of its own in high graphics, too.
//!
//! For the contact shadows Bevy keeps which way the ground faces, and then lights whatever is see-through above it as if it faced the
//! same way. So blood showed the joints of the bricks below. The waters of the living world still do that, because there it looks good.

use bevy::{
    mesh::MeshVertexBufferLayoutRef,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError},
};

pub type Serum = ExtendedMaterial<StandardMaterial, OwnWaves>;

/// Leaves the look to the material below and only takes the ground out of its light.
#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
pub struct OwnWaves {}

impl MaterialExtension for OwnWaves {
    fn specialize(_: &MaterialExtensionPipeline, pipeline: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialExtensionKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(fragment) = &mut pipeline.fragment {
            // Bevy does the same for glass that bends light.
            fragment.shader_defs.retain(|d| *d != "LOAD_PREPASS_NORMALS".into());
        }
        Ok(())
    }
}

pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Serum>::default());
}
