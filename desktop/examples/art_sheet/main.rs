//! Puts the pictures of `pixel_art` together in PNG files, for a person to look at the art without the window, and
//! measures them. The scenes come from `office_life`, as in the program.
//!
//! - `cargo run -p botbullpen-desktop --example art_sheet -- <folder>`: every picture;
//! - `... -- <folder> gamer-folha`: only the ones with that in the name;
//! - `cargo run -p botbullpen-desktop --example art_sheet --release -- --measure`

mod contact_sheets;
mod measures;
mod png;
mod scene_painter;
mod scenes;
mod stage;
mod street_scenes;

use std::error::Error;
use std::path::PathBuf;

use botbullpen_desktop::office_style::OfficeStyle;

fn main() -> Result<(), Box<dyn Error>> {
    let argument = std::env::args()
        .nth(1)
        .ok_or("give the folder of the pictures, or --measure")?;
    if argument == "--measure" {
        measures::print();
        return Ok(());
    }
    let folder = PathBuf::from(argument);
    let wanted = std::env::args().nth(2).unwrap_or_default();
    let write = |name: &str, picture: &dyn Fn() -> stage::Stage, scale| {
        if !name.contains(&wanted) {
            return Ok(());
        }
        let file = folder.join(format!("arte-{name}-{scale}x.png"));
        let picture = picture().on_a_monitor(scale);
        png::write(&file, picture.width, &picture.pixels)
    };
    for (style, name) in [
        (OfficeStyle::Startup, "startup"),
        (OfficeStyle::Corporate, "corporativo"),
        (OfficeStyle::GamerStudio, "gamer"),
    ] {
        type Paint = fn(OfficeStyle) -> stage::Stage;
        let pictures: [(&str, Paint, i32); 22] = [
            ("equipe-1-1-1-dia", scenes::small_team_by_day, 3),
            ("equipe-1-1-1-noite", scenes::small_team_at_night, 3),
            ("equipe-1-3-3-noite", scenes::medium_team_at_night, 2),
            ("equipe-1-5-4-dia", scenes::large_team_by_day, 2),
            ("equipe-1-5-4-entardecer", scenes::large_team_at_dusk, 2),
            ("equipe-1-5-4-pausas", scenes::breaks, 2),
            ("equipe-1-3-3-saida", scenes::going_home, 2),
            ("mesas-ocupadas", scenes::every_seat_taken, 4),
            ("rua-equipe-grande", street_scenes::large_office, 1),
            ("sala-nova-manha", scenes::new_room_in_the_morning, 3),
            ("sala-nova-revisor", scenes::new_reviewer, 3),
            ("sala-do-orquestrador", scenes::room_of_the_orchestrator, 6),
            ("folha-sentados", contact_sheets::seated, 8),
            ("postos-de-trabalho", contact_sheets::work_places, 4),
            ("moveis-comuns-e-do-chefe", contact_sheets::furniture, 4),
            ("folha-pausas", contact_sheets::on_a_break, 4),
            ("folha-de-costas", contact_sheets::everybody_from_behind, 4),
            ("folha-variedade", contact_sheets::varied_people, 4),
            ("folha-poses", contact_sheets::poses, 3),
            ("folha-objetos", contact_sheets::objects, 3),
            ("baloes", contact_sheets::balloons, 5),
            ("digitando", contact_sheets::typing, 6),
        ];
        for (what, paint, scale) in pictures {
            write(&format!("{name}-{what}"), &|| paint(style), scale)?;
        }
    }
    for (name, hour) in [("dia", 12), ("entardecer", 18), ("noite", 22)] {
        let street = || street_scenes::small_office(hour);
        write(&format!("rua-{name}"), &street, 2)?;
        let street = || street_scenes::everybody(hour);
        write(&format!("rua-quem-passa-{name}"), &street, 3)?;
    }
    write("por-do-sol", &scenes::sunset, 1)?;
    write("nascer-do-sol", &scenes::sunrise, 1)?;
    write("barbas", &contact_sheets::beards, 6)?;
    write("folha-pessoas", &contact_sheets::people, 4)?;
    write("amostras", &contact_sheets::samples, 4)?;
    Ok(())
}
