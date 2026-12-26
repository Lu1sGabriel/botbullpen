//! The program that the user opens. For now it only starts the log of failures.

use botbullpen_desktop::failure_log::{hide_text_of_panics, start_failure_log};
use botbullpen_desktop::user_settings::data_folder;

fn main() {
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
    println!(
        "O BotBullpen ainda não tem janela. Por enquanto, use o exemplo de console (veja o README)."
    );
}
