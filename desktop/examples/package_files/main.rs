//! Makes the files that go around the program when it is given to somebody: the icon, the pictures of the installer
//! and the notices of the licenses. Nothing of this is in the program.
//!
//! - `cargo run -p botbullpen-desktop --example package_files -- --icon`: draws `desktop/icon/botbullpen.ico` again,
//!   which is in the repository because the program cannot be compiled without it;
//! - `cargo run -p botbullpen-desktop --example package_files -- <folder>`: the others, which `installer/build.ps1`
//!   asks for, so that they always show the office and the libraries of that day.

mod icon_file;
mod installer_pictures;
mod license_notices;
#[path = "../art_sheet/png.rs"]
mod png;
#[path = "../art_sheet/scene_painter.rs"]
mod scene_painter;
#[path = "../art_sheet/stage.rs"]
#[expect(dead_code, reason = "shared with `art_sheet`, which uses all of it")]
mod stage;

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

const ICON: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/icon/botbullpen.ico");

fn main() -> Result<(), Box<dyn Error>> {
    let argument = std::env::args()
        .nth(1)
        .ok_or("give the folder of the files, or --icon")?;
    if argument == "--icon" {
        fs::write(ICON, icon_file::content())?;
        return Ok(());
    }
    let folder = PathBuf::from(argument);
    installer_pictures::write(&folder_in(&folder, "imagens")?)?;
    license_notices::write(&folder_in(&folder, "licencas")?)?;
    Ok(())
}

fn folder_in(folder: &Path, name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let folder = folder.join(name);
    fs::create_dir_all(&folder)?;
    Ok(folder)
}
