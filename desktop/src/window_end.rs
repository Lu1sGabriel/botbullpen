//! What happens when the window ends by a failure: a line in the log, and a text for the user that promises only what
//! the log has. A panic writes its own line, and an error does not: Bevy only asks the program to close.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use bevy::app::{App, AppExit};
use bevy::ecs::resource::Resource;
use bevy::ecs::world::World;
use bevy::render::error_handler::{RenderError, RenderErrorHandler, RenderErrorPolicy};

use crate::failure_log::FailureLog;
use crate::texts;

/// Opens the window and waits for its end. A window that ends by a failure just disappears, and there is no terminal to
/// tell why, so `tell_failure` receives the text for the user. The text of a panic is never in it, because it may have
/// data of the user.
pub fn run_window(
    log: Option<&FailureLog>,
    open_window: impl FnOnce() -> AppExit,
    tell_failure: impl FnOnce(&str),
) -> AppExit {
    // Nothing of the window is used after a panic.
    let end = catch_unwind(AssertUnwindSafe(open_window));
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
    tell_failure(&text_of_failure(log_with_the_failure));
    end.unwrap_or_else(|_| AppExit::error())
}

fn text_of_failure(log_with_the_failure: Option<&FailureLog>) -> String {
    log_with_the_failure.map_or_else(
        || texts::PROGRAM_FAILED.to_owned(),
        |log| {
            let (what, place) = (texts::PROGRAM_FAILED, texts::WHERE_THE_FAILURE_IS);
            format!("{what}\n\n{place}\n{}", log.file().display())
        },
    )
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

    use bevy::ecs::message::Messages;
    use bevy::render::error_handler::ErrorType;

    use super::*;
    use crate::test_folder::TestFolder;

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
