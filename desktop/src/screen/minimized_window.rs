//! Lets go of the images of the window while it is minimized.
//!
//! A minimized window has no size, so Bevy 0.20 stops drawing its camera. But it leaves with the camera the image of the
//! window and the textures of the whole screen. DirectX 12 refuses to change the size of a window whose image somebody
//! holds, and Bevy closes the program after that error. In Vulkan the old textures stay beside the new ones when the window
//! comes back.
//!
//! It is <https://github.com/bevyengine/bevy/issues/23399>. This file can go when the Bevy in use has the correction
//! (<https://github.com/bevyengine/bevy/pull/27230>) and step 1.4 of the script passes on DirectX 12 without it.

use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::view::{ViewDepthStencilTexture, ViewTarget, create_surfaces};
use bevy::render::{Render, RenderApp, RenderSystems};

pub(super) fn add_minimized_window(app: &mut App) {
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render_app.add_systems(
        Render,
        release_the_images_of_a_camera_that_does_not_draw
            .in_set(RenderSystems::PrepareViews)
            // The image of the window has to be free before the window changes its size.
            .before(create_surfaces),
    );
}

/// Bevy makes both again in the next frame in which the camera draws.
fn release_the_images_of_a_camera_that_does_not_draw(
    mut commands: Commands,
    cameras: Query<Entity, (With<ViewTarget>, Without<ExtractedCamera>)>,
) {
    for camera in &cameras {
        commands
            .entity(camera)
            .remove::<(ViewTarget, ViewDepthStencilTexture)>();
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use bevy::render::render_resource::PipelineCache;

    use super::*;
    use crate::screen::renderer_without_a_window::{
        AppAloneWithTheDriver, DEADLINE, app_that_draws_in_an_image,
    };

    fn app_with_a_camera_that_draws() -> AppAloneWithTheDriver {
        let mut app = app_that_draws_in_an_image();
        add_minimized_window(&mut app);
        app.finish();
        app.cleanup();
        app.update();
        // The shaders are compiled in other threads, and none may be at it when the test closes the device.
        let start = Instant::now();
        while is_waiting_for_shaders(&app) {
            assert!(start.elapsed() < DEADLINE, "the shaders are never ready");
            app.update();
        }
        app
    }

    fn is_waiting_for_shaders(app: &App) -> bool {
        let pipelines = app.sub_app(RenderApp).world().resource::<PipelineCache>();
        pipelines.waiting_pipelines().next().is_some()
    }

    /// How many cameras hold the image where they draw, and how many the texture of the depth.
    fn holders(app: &mut App) -> (usize, usize) {
        let world = app.sub_app_mut(RenderApp).world_mut();
        let mut images = world.query_filtered::<(), With<ViewTarget>>();
        let mut depths = world.query_filtered::<(), With<ViewDepthStencilTexture>>();
        (images.iter(world).count(), depths.iter(world).count())
    }

    /// Bevy treats a camera that is off as the one of a window without a size, and an image cannot have none.
    #[test]
    fn a_camera_that_does_not_draw_holds_no_image() {
        let mut app = app_with_a_camera_that_draws();
        assert_eq!(holders(&mut app), (1, 1));
        let mut cameras = app.world_mut().query::<&mut Camera>();

        cameras.single_mut(app.world_mut()).unwrap().is_active = false;
        app.update();
        assert_eq!(holders(&mut app), (0, 0));

        cameras.single_mut(app.world_mut()).unwrap().is_active = true;
        app.update();
        assert_eq!(holders(&mut app), (1, 1));
    }

    /// Without the order it could run too late and nobody would see it here. So this asks for the wrong one: Bevy has to
    /// refuse it.
    #[test]
    fn the_images_are_free_before_the_window_changes_its_size() {
        #[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
        struct WrongOrder;

        let mut app = app_with_a_camera_that_draws();
        let world = app.sub_app_mut(RenderApp).world_mut();
        world.schedule_scope(Render, |world, frame| {
            frame
                .initialize(world)
                .expect("the frame has an order without the wrong one");

            frame.configure_sets(
                WrongOrder
                    .after(create_surfaces)
                    .before(release_the_images_of_a_camera_that_does_not_draw),
            );
            assert!(frame.initialize(world).is_err());
        });
    }
}
