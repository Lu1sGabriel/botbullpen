//! The program that the user opens. It starts the log of failures, reads the settings and opens the window.

use bevy::app::{App, AppExit};
use botbullpen_desktop::failure_log::{hide_text_of_panics, start_failure_log};
use botbullpen_desktop::screen::{AgentSource, ScreenPlugin};
use botbullpen_desktop::user_settings::{self, LoadedSettings, UserSettings, data_folder};

fn main() -> AppExit {
    match data_folder().map(|folder| start_failure_log(&folder)) {
        Some(Ok(())) => {}
        Some(Err(error)) => eprintln!("Não deu para iniciar o registro de falhas: {error}"),
        None => {
            hide_text_of_panics();
            eprintln!(
                "Não achei a sua pasta de dados: as falhas do programa não vão para o registro."
            );
        }
    }
    App::new()
        .add_plugins(ScreenPlugin {
            settings: load_settings(),
            agents: AgentSource::Real,
        })
        .run()
}

/// The window opens with the default settings when the file does not serve. Nothing is saved yet, so the file
/// stays as it is, except a broken one, which `load` puts aside.
fn load_settings() -> UserSettings {
    let Some(folder) = data_folder() else {
        return UserSettings::default();
    };
    match user_settings::load(&folder) {
        LoadedSettings::Found(settings) => settings,
        LoadedSettings::Missing => UserSettings::default(),
        LoadedSettings::Broken { .. }
        | LoadedSettings::NewerVersion
        | LoadedSettings::Unreadable(_) => {
            eprintln!("Não deu para usar as suas configurações: a janela abriu com as padrão.");
            UserSettings::default()
        }
    }
}
