//! The program that the user opens. It starts the log of failures, reads the settings and opens the window.

// For Windows, the final program has no terminal: a double click would open one, and closing it would end the window
// without waiting for the agents. A developer keeps it, for the text of a panic.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

use bevy::app::{App, AppExit};
use botbullpen_desktop::failure_log::{self, hide_text_of_panics, start_failure_log};
use botbullpen_desktop::screen::{AgentSource, CheckSource, ScreenPlugin};
use botbullpen_desktop::texts;
use botbullpen_desktop::user_settings::{self, LoadedSettings, data_folder};
use rfd::{MessageDialog, MessageLevel};

fn main() -> AppExit {
    let folder = data_folder();
    let mut log_file = None;
    if let Some(folder) = &folder {
        match start_failure_log(folder) {
            Ok(()) => log_file = Some(folder.join(failure_log::FILE_NAME)),
            Err(error) => {
                let text = format!("{}\n\n{error}", texts::FAILURE_LOG_DID_NOT_START);
                show(MessageLevel::Warning, &text);
            }
        }
    } else {
        // The window tells that there is no folder.
        hide_text_of_panics();
    }
    exit_of(
        || open_window(folder),
        || {
            let text = log_file.as_ref().map_or_else(
                || texts::PROGRAM_FAILED.to_owned(),
                |file| {
                    let (what, place) = (texts::PROGRAM_FAILED, texts::WHERE_THE_FAILURE_IS);
                    format!("{what}\n\n{place}\n{}", file.display())
                },
            );
            show(MessageLevel::Error, &text);
        },
    )
}

fn open_window(data_folder: Option<PathBuf>) -> AppExit {
    App::new()
        .add_plugins(ScreenPlugin {
            settings: data_folder
                .as_deref()
                .map_or(LoadedSettings::Missing, user_settings::load),
            data_folder,
            agents: AgentSource::Real,
            checks: CheckSource::real(),
        })
        .run()
}

/// A window that ends by a failure just disappears, and there is no terminal to tell why. The text of a panic is never
/// shown, because it may have data of the user.
fn exit_of(open_window: impl FnOnce() -> AppExit, tell_failure: impl FnOnce()) -> AppExit {
    // Nothing of the window is used after a panic.
    let exit = catch_unwind(AssertUnwindSafe(open_window)).unwrap_or_else(|_| AppExit::error());
    if exit.is_error() {
        tell_failure();
    }
    exit
}

/// In a small window of the system, which needs nothing of ours. It waits for the user.
fn show(level: MessageLevel, text: &str) {
    MessageDialog::new()
        .set_level(level)
        .set_title("BotBullpen")
        .set_description(text)
        .show();
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    fn end_of(open_window: impl FnOnce() -> AppExit) -> (AppExit, bool) {
        let is_told = Cell::new(false);
        let exit = exit_of(open_window, || is_told.set(true));
        (exit, is_told.get())
    }

    #[test]
    fn a_window_that_ends_by_a_failure_is_told() {
        assert_eq!(end_of(AppExit::error), (AppExit::error(), true));
        assert_eq!(end_of(|| panic!("no display")), (AppExit::error(), true));
    }

    #[test]
    fn a_window_that_the_user_closed_is_not() {
        assert_eq!(end_of(|| AppExit::Success), (AppExit::Success, false));
    }
}
