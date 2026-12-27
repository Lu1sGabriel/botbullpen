//! Asks for frames while the graphics card still cannot draw everything, as when the window opens.
//!
//! Bevy compiles the shaders in other threads and leaves out of the frame what is not ready. It draws again only in the
//! next frame, and tells nobody that one is needed. The window sleeps when nothing happens, so it would stay black.

use bevy::prelude::*;
use bevy::render::render_resource::PipelineCache;
use bevy::render::{Render, RenderApp, RenderSystems};

use super::window_rules::Wake;

/// It calls `wake` after each frame in which something was not ready, and never after a complete one.
pub(super) fn add_frames_until_drawn(app: &mut App, wake: Wake) {
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    let ask_for_another_frame = move |pipelines: Res<PipelineCache>| {
        if pipelines.waiting_pipelines().next().is_some() {
            wake();
        }
    };
    // The cache looks at what is ready in `Render`, right before it draws.
    render_app.add_systems(Render, ask_for_another_frame.in_set(RenderSystems::Cleanup));
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::mpsc::{Receiver, channel};
    use std::time::{Duration, Instant};

    use bevy::app::{PanicHandlerPlugin, TerminalCtrlCHandlerPlugin};
    use bevy::camera::RenderTarget;
    use bevy::log::LogPlugin;
    use bevy::render::RenderPlugin;
    use bevy::render::pipelined_rendering::PipelinedRenderingPlugin;
    use bevy::render::render_resource::TextureFormat;
    use bevy::render::settings::{Backends, WgpuSettings};
    use bevy::window::ExitCondition;
    use bevy::winit::WinitPlugin;

    use super::*;

    /// Without a wake for this long, the window is asleep.
    const QUIET: Duration = Duration::from_millis(500);
    /// Only stops a test that would never end.
    const DEADLINE: Duration = Duration::from_secs(120);

    /// The real renderer without a window. It draws with the processor, which every Windows can do.
    fn app_that_draws_in_an_image() -> App {
        let mut app = App::new();
        app.add_plugins(
            DefaultPlugins
                .build()
                .disable::<PanicHandlerPlugin>()
                .disable::<TerminalCtrlCHandlerPlugin>()
                .disable::<LogPlugin>()
                .disable::<WinitPlugin>()
                // The test looks at what the renderer has between two frames.
                .disable::<PipelinedRenderingPlugin>()
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..default()
                })
                .set(RenderPlugin {
                    render_creation: WgpuSettings {
                        backends: Some(Backends::DX12),
                        force_fallback_adapter: true,
                        ..default()
                    }
                    .into(),
                    ..default()
                }),
        );
        let image = Image::new_target_texture(64, 64, TextureFormat::Rgba8UnormSrgb, None);
        let image = app.world_mut().resource_mut::<Assets<Image>>().add(image);
        app.world_mut()
            .spawn((Camera2d, Msaa::Off, RenderTarget::Image(image.into())));
        app.world_mut()
            .spawn(Sprite::from_color(Color::WHITE, Vec2::splat(32.0)));
        app
    }

    /// As the window does: the first frame comes by itself, and each other one only after a wake.
    fn draw_until_it_sleeps(app: &mut App, wakes: &Receiver<()>) {
        let start = Instant::now();
        app.update();
        while wakes.recv_timeout(QUIET).is_ok() {
            assert!(start.elapsed() < DEADLINE, "it never sleeps");
            app.update();
        }
    }

    /// The app after its first sleep, and what it hears when it is awakened.
    fn app_asleep() -> (App, Receiver<()>) {
        let mut app = app_that_draws_in_an_image();
        let (sender, wakes) = channel();
        let wake: Wake = Arc::new(move || {
            // The test ended when nobody listens.
            let _ = sender.send(());
        });
        add_frames_until_drawn(&mut app, wake);
        app.finish();
        app.cleanup();
        draw_until_it_sleeps(&mut app, &wakes);
        (app, wakes)
    }

    /// How many pipelines there are, and how many of them cannot draw yet.
    fn pipelines_and_waiting(app: &App) -> (usize, usize) {
        let pipelines = app.sub_app(RenderApp).world().resource::<PipelineCache>();
        (
            pipelines.pipelines().count(),
            pipelines.waiting_pipelines().count(),
        )
    }

    #[test]
    fn it_sleeps_only_after_everything_can_be_drawn() {
        let (app, _wakes) = app_asleep();

        let (pipelines, waiting) = pipelines_and_waiting(&app);

        assert!(pipelines > 0);
        assert_eq!(waiting, 0);
    }

    #[test]
    fn what_needs_a_new_pipeline_later_is_also_waited_for() {
        let (mut app, wakes) = app_asleep();
        let (before, _) = pipelines_and_waiting(&app);
        let mut cameras = app.world_mut().query_filtered::<Entity, With<Camera2d>>();
        let camera = cameras.single(app.world()).unwrap();

        app.world_mut().entity_mut(camera).insert(Msaa::Sample4);
        draw_until_it_sleeps(&mut app, &wakes);

        let (after, waiting) = pipelines_and_waiting(&app);
        assert!(after > before);
        assert_eq!(waiting, 0);
    }
}
