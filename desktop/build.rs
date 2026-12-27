//! Puts the icon, the version and the name of the program in the executable of Windows.
//!
//! The linker of Visual Studio, which Rust already needs on Windows, takes the file with them as it is. So there is no
//! compiler of resources to find and no library. On other systems, and with another linker, nothing is done.

#[path = "build/windows_resources.rs"]
mod windows_resources;

use std::error::Error;
use std::path::PathBuf;
use std::{env, fs};

use windows_resources::{ProgramDetails, resource_file};

const ICON: &str = "icon/botbullpen.ico";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=build/windows_resources.rs");
    println!("cargo::rerun-if-changed={ICON}");
    // It is `msvc` only on Windows.
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return Ok(());
    }
    let details = ProgramDetails {
        product_name: "BotBullpen",
        file_name: "BotBullpen.exe",
        description: &env::var("CARGO_PKG_DESCRIPTION")?,
        version: &env::var("CARGO_PKG_VERSION")?,
    };
    let resources = resource_file(&fs::read(ICON)?, &details)?;
    let file = PathBuf::from(env::var("OUT_DIR")?).join("botbullpen.res");
    fs::write(&file, resources)?;
    // The demonstration has the same icon, or it could not be seen without the settings of the user.
    for target in ["bins", "examples"] {
        println!("cargo::rustc-link-arg-{target}={}", file.display());
    }
    Ok(())
}
