//! Puts the pictures of `pixel_art` together in PNG files, for a person to look at the art without the window, and
//! measures them. The scenes come from `office_life`, as in the program.
//!
//! - `cargo run -p botbullpen-desktop --example art_sheet -- <folder>`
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

fn main() -> Result<(), Box<dyn Error>> {
    let argument = std::env::args()
        .nth(1)
        .ok_or("give the folder of the pictures, or --measure")?;
    if argument == "--measure" {
        measures::print();
        return Ok(());
    }
    let folder = PathBuf::from(argument);
    let pictures = [
        ("equipe-1-1-1-dia", scenes::small_team_by_day(), 3),
        ("equipe-1-3-3-noite", scenes::medium_team_at_night(), 2),
        ("equipe-1-5-4-entardecer", scenes::large_team_at_dusk(), 1),
        ("equipe-1-5-4-entardecer", scenes::large_team_at_dusk(), 2),
        ("sala-nova-manha", scenes::new_room_in_the_morning(), 3),
        ("sala-nova-revisor", scenes::new_reviewer(), 3),
        ("por-do-sol", scenes::sunset(), 1),
        ("nascer-do-sol", scenes::sunrise(), 1),
        ("barbas", contact_sheets::beards(), 6),
        ("folha-poses", contact_sheets::poses(), 3),
        ("folha-pessoas", contact_sheets::people(), 4),
        ("folha-objetos", contact_sheets::objects(), 3),
        ("digitando", contact_sheets::typing(), 6),
        ("rua-dia", street_scenes::small_office(12), 2),
        ("rua-entardecer", street_scenes::small_office(18), 2),
        ("rua-noite", street_scenes::small_office(22), 2),
        ("rua-equipe-grande", street_scenes::large_office(), 1),
        ("rua-quem-passa-dia", street_scenes::everybody(12), 3),
        ("rua-quem-passa-noite", street_scenes::everybody(21), 3),
    ];
    for (name, picture, scale) in pictures {
        let file = folder.join(format!("arte-{name}-{scale}x.png"));
        png::write(&file, &picture.enlarged(scale))?;
    }
    Ok(())
}
