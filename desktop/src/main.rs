//! The program that the user opens. It starts the log of failures, reads the settings and opens the window.

use bevy::app::{App, AppExit};
use botbullpen_desktop::failure_log::{hide_text_of_panics, start_failure_log};
use botbullpen_desktop::screen::{AgentSource, CheckSource, ScreenPlugin, SetupSource};
use botbullpen_desktop::user_settings::{self, LoadedSettings, data_folder};

fn main() -> AppExit {
    let folder = data_folder();
    match folder.as_deref().map(start_failure_log) {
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
            settings: folder
                .as_deref()
                .map_or(LoadedSettings::Missing, user_settings::load),
            data_folder: folder,
            agents: AgentSource::Real,
            checks: CheckSource::real(),
            setup: SetupSource::real(),
        })
        .run()
}
