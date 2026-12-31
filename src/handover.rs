//! Hands a frame to the display as late as possible on phones and in uncapped Mac flights.
//!
//! iOS lends a game three images of the screen and no more. Bevy asks for one before it prepares a frame, and keeps it until the chip
//! is done. On a phone that takes longer than one refresh, so all three were taken, and the game waited for the display while the chip had
//! nothing to do: 40 frames per second, whatever the chip needed. Here the frame is drawn first, and the image is only borrowed for the copy.
use bevy::{
    camera::{CameraOutputMode, NormalizedRenderTarget},
    core_pipeline::blit::{BlitPipeline, BlitPipelineKey},
    ecs::system::SystemState,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        camera::ExtractedCamera,
        render_resource::{CommandEncoderDescriptor, LoadOp, Operations, PipelineCache, RenderPassColorAttachment, RenderPassDescriptor, SpecializedRenderPipelines, StoreOp},
        renderer::{RenderDevice, RenderQueue, render_system},
        view::{ExtractedWindow, ResolvedCompositingSpace, ViewTarget, prepare_windows},
    },
};

type Pictures<'w, 's> = Query<'w, 's, (&'static ExtractedCamera, &'static ViewTarget, Option<&'static ResolvedCompositingSpace>)>;
type Copying<'w, 's> = (Query<'w, 's, &'static mut ExtractedWindow>, Res<'w, BlitPipeline>, ResMut<'w, SpecializedRenderPipelines<BlitPipeline>>, ResMut<'w, PipelineCache>, Res<'w, RenderDevice>, Res<'w, RenderQueue>);

pub fn plugin(app: &mut App) {
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.add_systems(Render, hand_over.in_set(RenderSystems::Render).after(render_system));
    }
}

/// A camera for the window that keeps its picture until `hand_over` fetches it. As long as no camera writes into the window, Bevy does not
/// borrow an image for it. Such a camera cannot clear, so something has to fill its whole picture.
pub fn keeps_its_picture(order: isize) -> Camera {
    Camera { order, output_mode: CameraOutputMode::Skip, clear_color: ClearColorConfig::None, ..default() }
}

/// Runs when the whole frame is on its way to the chip. Does nothing unless a camera has kept its picture.
fn hand_over(world: &mut World, pictures: &mut SystemState<(Pictures, Query<&mut ExtractedWindow>)>, copying: &mut SystemState<Copying>) {
    let Ok((cameras, mut windows)) = pictures.get_mut(world) else { return };
    let kept = cameras.iter().find(|(c, ..)| matches!(c.output_mode, CameraOutputMode::Skip) && matches!(c.target, Some(NormalizedRenderTarget::Window(_))));
    let Some((picture, source_space)) = kept.map(|(_, view, space)| (view.main_texture_view().clone(), ResolvedCompositingSpace::space(space))) else { return };
    // Bevy borrows an image without a camera for one reason only, and this is it.
    windows.iter_mut().for_each(|mut w| w.needs_initial_present = true);
    let borrowed = world.run_system_cached(prepare_windows).is_ok();
    let Ok((mut windows, blit, mut pipelines, mut cache, device, queue)) = copying.get_mut(world) else { return };
    for mut window in &mut windows {
        window.needs_initial_present = false;
        let (true, Some(view), Some(target_format)) = (borrowed, window.swap_chain_texture_view.clone(), window.swap_chain_texture_view_format) else { continue };
        let id = pipelines.specialize(&cache, &blit, BlitPipelineKey { target_format, blend_state: None, samples: 1, source_space });
        cache.block_on_render_pipeline(id);
        let group = blit.create_bind_group(&device, &picture, &cache);
        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("hand over") });
        {
            let ops = Operations { load: LoadOp::Clear(default()), store: StoreOp::Store };
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("hand over"),
                color_attachments: &[Some(RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops })],
                ..default()
            });
            if let Some(pipeline) = cache.get_render_pipeline(id) {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &group, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        queue.submit([encoder.finish()]);
        window.present(&queue);
    }
}
