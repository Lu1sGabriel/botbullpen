//! Only for tests: the real renderer of Bevy without a window, which draws in an image.

use std::ops::{Deref, DerefMut};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use bevy::app::{PanicHandlerPlugin, TerminalCtrlCHandlerPlugin};
use bevy::camera::RenderTarget;
use bevy::log::LogPlugin;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::pipelined_rendering::PipelinedRenderingPlugin;
use bevy::render::render_resource::TextureFormat;
use bevy::render::settings::{Backends, WgpuSettings};
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;

/// Only stops a test that would never end.
pub(super) const DEADLINE: Duration = Duration::from_secs(120);

/// An app that is alone with the video driver until it is dropped. The test program sometimes fell inside of the drivers
/// when one test opened a device while another one used its own or closed it. The program itself has only one.
pub(super) struct AppAloneWithTheDriver {
    // Dropped first: the next test starts after this one closed the device.
    app: App,
    _turn: MutexGuard<'static, ()>,
}

impl Deref for AppAloneWithTheDriver {
    type Target = App;

    fn deref(&self) -> &App {
        &self.app
    }
}

impl DerefMut for AppAloneWithTheDriver {
    fn deref_mut(&mut self) -> &mut App {
        &mut self.app
    }
}

/// It draws with the processor, which every Windows can do. The caller finishes the app before the first frame.
pub(super) fn app_that_draws_in_an_image() -> AppAloneWithTheDriver {
    static TURN: Mutex<()> = Mutex::new(());
    // A test that failed does not stop the others.
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .build()
            .disable::<PanicHandlerPlugin>()
            .disable::<TerminalCtrlCHandlerPlugin>()
            .disable::<LogPlugin>()
            .disable::<WinitPlugin>()
            // The tests look at what the renderer has between two frames.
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
    AppAloneWithTheDriver { app, _turn: turn }
}
