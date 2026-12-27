//! The program that the user opens. It starts the log of failures, reads the settings and opens the window.

// For Windows, the final program has no terminal: a double click would open one, and closing it would end the window
// without waiting for the agents. A developer keeps it, for the text of a panic.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::Arc;

use bevy::app::{App, AppExit};
use botbullpen_desktop::failure_log::{FailureLog, hide_text_of_panics, start_failure_log};
use botbullpen_desktop::screen::{AgentSource, CheckSource, ScreenPlugin, SetupSource};
use botbullpen_desktop::texts;
use botbullpen_desktop::user_settings::{self, LoadedSettings, data_folder};
use botbullpen_desktop::window_end::{VideoStart, log_failures_of_the_window, run_window};
use rfd::{MessageDialog, MessageLevel};

fn main() -> AppExit {
    let folder = data_folder();
    let log = folder
        .as_deref()
        .map(|folder| Arc::new(FailureLog::new(folder)));
    if let Some(log) = &log {
        if let Err(error) = start_failure_log(log) {
            let text = format!("{}\n\n{error}", texts::FAILURE_LOG_DID_NOT_START);
            show(MessageLevel::Warning, &text);
        }
    } else {
        // The window tells that there is no folder.
        hide_text_of_panics();
    }
    run_window(
        log.as_deref(),
        |video| open_window(folder, log.clone(), video),
        |text| show(MessageLevel::Error, text),
    )
}

fn open_window(
    data_folder: Option<PathBuf>,
    log: Option<Arc<FailureLog>>,
    video: VideoStart,
) -> AppExit {
    let mut app = App::new();
    app.insert_resource(video);
    app.add_plugins(ScreenPlugin {
        settings: data_folder
            .as_deref()
            .map_or(LoadedSettings::Missing, user_settings::load),
        data_folder,
        agents: AgentSource::Real,
        checks: CheckSource::real(),
        setup: SetupSource::real(),
    });
    if let Some(log) = log {
        log_failures_of_the_window(&mut app, log);
    }
    app.run()
}

/// In a small window of the system, which needs nothing of ours. It waits for the user.
fn show(level: MessageLevel, text: &str) {
    MessageDialog::new()
        .set_level(level)
        .set_title("BotBullpen")
        .set_description(text)
        .show();
}
