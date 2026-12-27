//! What happens when the window ends by a failure: a line in the log, and a text for the user that promises only what
//! the log has. A panic writes its own line, and an error does not: Bevy only asks the program to close.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use bevy::app::{App, AppExit, PluginGroupBuilder};
use bevy::ecs::resource::Resource;
use bevy::ecs::world::World;
use bevy::render::RenderPlugin;
use bevy::render::error_handler::{RenderError, RenderErrorHandler, RenderErrorPolicy};

use crate::failure_log::FailureLog;
use crate::texts;

/// Opens the window and waits for its end. A window that ends by a failure just disappears, and there is no terminal to
/// tell why, so `tell_failure` receives the text for the user. The text of a panic is never in it, because it may have
/// data of the user.
///
/// `open_window` puts the [`VideoStart`] in its application, before the plugins of the screen.
pub fn run_window(
    log: Option<&FailureLog>,
    open_window: impl FnOnce(VideoStart) -> AppExit,
    tell_failure: impl FnOnce(&str),
) -> AppExit {
    let video = VideoStart::default();
    let video_of_the_window = video.clone();
    // Nothing of the window is used after a panic.
    let end = catch_unwind(AssertUnwindSafe(|| open_window(video_of_the_window)));
    if matches!(end, Ok(AppExit::Success)) {
        return AppExit::Success;
    }
    let log_with_the_failure = log.filter(|log| {
        if end.is_ok() {
            log.tell("window ended by an error, without a panic")
                .is_ok()
        } else {
            log.has_every_panic()
        }
    });
    let what = if video.is_unfinished() {
        texts::NO_VIDEO_CARD_SERVES
    } else {
        texts::PROGRAM_FAILED
    };
    tell_failure(&text_of_failure(what, log_with_the_failure));
    end.unwrap_or_else(|_| AppExit::error())
}

fn text_of_failure(what: &str, log_with_the_failure: Option<&FailureLog>) -> String {
    log_with_the_failure.map_or_else(
        || what.to_owned(),
        |log| {
            let place = texts::WHERE_THE_FAILURE_IS;
            format!("{what}\n\n{place}\n{}", log.file().display())
        },
    )
}

/// On only while Bevy asks the system for a video card. When no card serves, Bevy panics right there and this stays on.
/// It is how the end of the window knows that failure, without the text or the place of the panic.
#[derive(Resource, Clone, Default)]
pub struct VideoStart(Arc<AtomicBool>);

impl VideoStart {
    fn is_unfinished(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Bevy asks for the card while it adds its [`RenderPlugin`], and at no other moment.
pub(crate) fn watch_video_start(plugins: PluginGroupBuilder) -> PluginGroupBuilder {
    plugins
        .add_before::<RenderPlugin>(video_starts)
        .add_after::<RenderPlugin>(video_started)
}

fn video_starts(app: &mut App) {
    mark_video_start(app, true);
}

fn video_started(app: &mut App) {
    mark_video_start(app, false);
}

/// The demonstration has no [`VideoStart`]: it tells its failures only to a developer.
fn mark_video_start(app: &App, is_starting: bool) {
    if let Some(VideoStart(mark)) = app.world().get_resource() {
        mark.store(is_starting, Ordering::Relaxed);
    }
}

/// Where the window tells its failures.
#[derive(Resource)]
pub(crate) struct LogOfTheWindow(pub(crate) Arc<FailureLog>);

/// Gives the log to the window. An error of the video, as a driver that restarted, closes the window as Bevy does by default, and has its type in the
/// log. Its description stays out: it is a text of the driver or of a library.
pub fn log_failures_of_the_window(app: &mut App, log: Arc<FailureLog>) {
    app.insert_resource(LogOfTheWindow(log))
        .insert_resource(RenderErrorHandler(close_after_render_error));
}

fn close_after_render_error(
    error: &RenderError,
    window: &mut World,
    _render: &mut World,
) -> RenderErrorPolicy {
    // Bevy calls this again in each frame until the window closes, and one line is enough. Without the log, nothing
    // else of the window is told, and it is closing anyway.
    if let Some(LogOfTheWindow(log)) = window.remove_resource() {
        // Without this line, the one of the end of the window still tells that there was an error.
        let _ = log.tell(&format!("render error {:?}", error.ty));
    }
    window.write_message(AppExit::error());
    RenderErrorPolicy::StopRendering
}

#[cfg(test)]
mod tests {
    use std::fs;

    use bevy::MinimalPlugins;
    use bevy::app::PluginGroup;
    use bevy::asset::AssetPlugin;
    use bevy::ecs::message::Messages;
    use bevy::render::error_handler::ErrorType;
    use bevy::render::settings::{Backends, RenderCreation, WgpuSettings};

    use super::*;
    use crate::test_folder::TestFolder;

    /// No backend is a computer where no card serves, and `None` does not ask for a card.
    fn video(backends: Option<Backends>) -> RenderPlugin {
        RenderPlugin {
            render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
                backends,
                ..WgpuSettings::default()
            })),
            ..RenderPlugin::default()
        }
    }

    fn text_told_with(plugins: PluginGroupBuilder) -> String {
        let mut told = String::new();
        run_window(
            None,
            |video| {
                App::new()
                    .insert_resource(video)
                    .add_plugins(watch_video_start(plugins));
                AppExit::Success
            },
            |text| text.clone_into(&mut told),
        );
        told
    }

    #[test]
    fn only_a_computer_where_no_card_serves_gets_the_text_about_the_card() {
        let plugins = || MinimalPlugins.build().add(AssetPlugin::default());
        let other_failure = |_: &mut App| panic!("not of the video");

        let no_card = plugins().add(video(Some(Backends::empty())));
        assert_eq!(text_told_with(no_card), texts::NO_VIDEO_CARD_SERVES);

        let before = plugins().add(other_failure).add(video(None));
        assert_eq!(text_told_with(before), texts::PROGRAM_FAILED);
        let after = plugins().add(video(None)).add(other_failure);
        assert_eq!(text_told_with(after), texts::PROGRAM_FAILED);

        assert_eq!(text_told_with(plugins().add(video(None))), "");
    }

    #[test]
    fn a_render_error_has_its_type_once_in_the_log_and_closes_the_window() {
        let folder = TestFolder::new();
        let log = Arc::new(FailureLog::new(folder.path()));
        let mut app = App::new();
        log_failures_of_the_window(&mut app, Arc::clone(&log));
        let error = RenderError {
            ty: ErrorType::DeviceLost,
            description: "a text of the driver".to_owned(),
            source: None,
        };
        let RenderErrorHandler(handler) = *app.world().resource::<RenderErrorHandler>();

        // Bevy calls it again in each frame until the window closes.
        for _ in 0..2 {
            let policy = handler(&error, app.world_mut(), &mut World::new());
            assert!(matches!(policy, RenderErrorPolicy::StopRendering));
        }

        assert!(!app.world().resource::<Messages<AppExit>>().is_empty());
        let text = fs::read_to_string(log.file()).unwrap_or_default();
        assert_eq!(text.lines().count(), 1, "{text}");
        assert!(text.ends_with("Z render error DeviceLost\n"), "{text}");
    }
}
