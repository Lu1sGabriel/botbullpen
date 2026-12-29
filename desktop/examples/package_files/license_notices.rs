//! The notices of the licenses of everything that is compiled into the program. Most of them ask for it when the
//! program is given to somebody (ADR 0003 and ADR 0004).
//!
//! Cargo tells which packages there are and where their files are, without the internet. The texts are the ones that
//! each package brings. A package that brings none is told by its name, never left out in silence.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// The computer of whoever gets the program. The packages of the other systems are not in it.
const TARGET: &str = "x86_64-pc-windows-msvc";
const PROGRAM: &str = "botbullpen-desktop";

/// How the name of a file with a license starts, in small letters.
const LICENSE_FILES: [&str; 6] = [
    "license",
    "licence",
    "copying",
    "copyright",
    "notice",
    "unlicense",
];
/// The package with the fonts of the window. The licenses of the fonts are in the files `.txt` next to them.
const PACKAGE_OF_THE_FONTS: &str = "epaint_default_fonts";

/// The ones that this repository brings, each one in a folder with its license (ADR 0003).
const FONTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fonts");
const LICENSE_OF_A_FONT: &str = "OFL.txt";

struct Font {
    file: String,
    license: String,
}

struct Package {
    name: String,
    version: String,
    /// As the package itself tells it.
    license: String,
    repository: String,
    folder: PathBuf,
}

pub fn write(folder: &Path) -> Result<(), Box<dyn Error>> {
    let packages = packages_in_the_program(&metadata()?)?;
    let fonts = fonts_in(Path::new(FONTS))?;
    fs::write(folder.join("LICENCAS.txt"), notices(&packages, &fonts)?)?;
    // The standard library has its own list, which comes with the compiler.
    let sysroot = output_of(Command::new("rustc").args(["--print", "sysroot"]))?;
    let of_rust = Path::new(sysroot.trim()).join("share/doc/rust/COPYRIGHT-library.html");
    fs::copy(&of_rust, folder.join("LICENCAS-DO-RUST.html"))
        .map_err(|error| format!("{}: {error}", of_rust.display()))?;
    Ok(())
}

fn metadata() -> Result<Value, Box<dyn Error>> {
    let mut command = Command::new(env!("CARGO"));
    command
        .args(["metadata", "--format-version", "1", "--locked", "--offline"])
        .args(["--filter-platform", TARGET, "--manifest-path"])
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"));
    Ok(serde_json::from_str(&output_of(&mut command)?)?)
}

fn output_of(command: &mut Command) -> Result<String, Box<dyn Error>> {
    let output = command.output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

/// Everything that the program needs to run, from one package to the next. What is only for the tests or for the
/// compilation is not in the program.
fn packages_in_the_program(metadata: &Value) -> Result<Vec<Package>, Box<dyn Error>> {
    let details: BTreeMap<&str, &Value> = by_id(&metadata["packages"]);
    let needs: BTreeMap<&str, &Value> = by_id(&metadata["resolve"]["nodes"]);
    let program = details
        .iter()
        .find(|(_, package)| package["name"] == PROGRAM)
        .map(|(id, _)| *id)
        .ok_or("the program is not in the metadata")?;

    let mut found = BTreeSet::new();
    let mut to_visit = vec![program];
    while let Some(id) = to_visit.pop() {
        if !found.insert(id) {
            continue;
        }
        let node = needs.get(id).ok_or("a package without its needs")?;
        to_visit.extend(
            list(&node["deps"])
                .filter(|need| list(&need["dep_kinds"]).any(|kind| kind["kind"].is_null()))
                .filter_map(|need| need["pkg"].as_str()),
        );
    }
    let mut packages = Vec::new();
    for id in found {
        let package = details.get(id).ok_or("a package without details")?;
        // Without a source, it is one of ours.
        if !package["source"].is_null() {
            packages.push(package_of(package)?);
        }
    }
    packages.sort_by(|one, other| (&one.name, &one.version).cmp(&(&other.name, &other.version)));
    Ok(packages)
}

fn by_id(packages: &Value) -> BTreeMap<&str, &Value> {
    list(packages)
        .filter_map(|package| Some((package["id"].as_str()?, package)))
        .collect()
}

fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn package_of(details: &Value) -> Result<Package, Box<dyn Error>> {
    let text = |field: &str| details[field].as_str().unwrap_or_default().to_owned();
    let manifest = PathBuf::from(text("manifest_path"));
    Ok(Package {
        name: text("name"),
        version: text("version"),
        license: text("license"),
        repository: text("repository"),
        folder: manifest
            .parent()
            .ok_or("a package without a folder")?
            .into(),
    })
}

fn fonts_in(folder: &Path) -> Result<Vec<Font>, Box<dyn Error>> {
    let mut fonts = Vec::new();
    for of_a_font in fs::read_dir(folder)? {
        let of_a_font = of_a_font?.path();
        let license = of_a_font.join(LICENSE_OF_A_FONT);
        let license =
            text_of(&license).map_err(|error| format!("{}: {error}", license.display()))?;
        for file in fs::read_dir(&of_a_font)? {
            let file = file?;
            if file.file_name() != LICENSE_OF_A_FONT {
                fonts.push(Font {
                    file: file.file_name().to_string_lossy().into_owned(),
                    license: license.clone(),
                });
            }
        }
    }
    fonts.sort_by(|one, other| one.file.cmp(&other.file));
    Ok(fonts)
}

/// Many packages bring the same text, so each one is written once, after the names of who uses it.
fn notices(packages: &[Package], fonts: &[Font]) -> io::Result<String> {
    let mut users_of_text: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut without_text = Vec::new();
    let mut all = Vec::new();
    for package in packages {
        let name = format!("{} {}", package.name, package.version);
        all.push(format!("{name}: {}", package.license));
        let mut texts = texts_of(package)?;
        if texts.is_empty() {
            without_text.push(format!(
                "{name}: {} ({})",
                package.license, package.repository
            ));
        }
        texts.sort();
        texts.dedup();
        for text in texts {
            users_of_text.entry(text).or_default().push(name.clone());
        }
    }
    let mut of_fonts = Vec::new();
    for font in fonts {
        of_fonts.push(format!("{}: SIL Open Font License 1.1", font.file));
        let users = users_of_text.entry(font.license.clone()).or_default();
        users.push(font.file.clone());
    }
    let count = packages.len();
    let lists = format!(
        "BotBullpen: avisos de licença\n\n\
         O programa usa {count} pacotes de outras pessoas, as fontes que vêm com um deles e as fontes abaixo. Este arquivo\n\
         traz o nome, a licença e os avisos de cada um. O da biblioteca padrão do Rust está em LICENCAS-DO-RUST.html.\n\n\
         == Fontes ==\n\n{}\n\n\
         == Pacotes ==\n\n{}\n\n\
         == Pacotes que não trazem o texto da licença ==\n\n\
         A licença é a que o próprio pacote declara. O texto das mais comuns está mais abaixo, em outros pacotes.\n\n{}\n\n\
         == Textos ==\n",
        of_fonts.join("\n"),
        all.join("\n"),
        without_text.join("\n"),
    );
    let line = "-".repeat(80);
    let texts: Vec<_> = users_of_text
        .into_iter()
        .map(|(text, users)| format!("\n{line}\n{}\n{line}\n\n{text}\n", users.join(", ")))
        .collect();
    // The Notepad of an older Windows only knows these ends of line.
    Ok((lists + &texts.concat()).replace('\n', "\r\n"))
}

fn texts_of(package: &Package) -> io::Result<Vec<String>> {
    let mut texts = Vec::new();
    for entry in fs::read_dir(&package.folder)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if LICENSE_FILES.iter().any(|start| name.starts_with(start)) && entry.path().is_file() {
            texts.push(text_of(&entry.path())?);
        }
    }
    if package.name == PACKAGE_OF_THE_FONTS {
        for entry in fs::read_dir(package.folder.join("fonts"))? {
            let path = entry?.path();
            if path.extension().is_some_and(|extension| extension == "txt") {
                texts.push(text_of(&path)?);
            }
        }
    }
    Ok(texts)
}

/// With the same ends of line, so that equal texts are equal.
fn text_of(file: &Path) -> io::Result<String> {
    let bytes = fs::read(file)?;
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<_> = text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim_end)
        .collect();
    Ok(lines.join("\n").trim_matches('\n').to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The license of a font asks for its text, with who made it, to go wherever the font goes.
    #[test]
    fn whoever_gets_the_program_gets_the_license_of_each_font() {
        let fonts = fonts_in(Path::new(FONTS)).unwrap();
        let notices = notices(&[], &fonts).unwrap();
        for words in [
            "Jersey10-Regular.ttf: SIL Open Font License 1.1",
            "Copyright 2023 The Soft Type Project Authors",
            "AtkinsonHyperlegibleNext.ttf: SIL Open Font License 1.1",
            "Copyright 2020-2024 The Atkinson Hyperlegible Next Project Authors",
        ] {
            assert!(notices.contains(words), "{words}");
        }
        assert_eq!(notices.matches("PERMISSION & CONDITIONS").count(), 2);
    }

    #[test]
    fn a_font_without_its_license_stops_everything() {
        let folder = std::env::temp_dir().join(format!("botbullpen fonts {}", std::process::id()));
        let of_the_font = folder.join("a font");
        fs::create_dir_all(&of_the_font).unwrap();
        fs::write(of_the_font.join("font.ttf"), "").unwrap();
        let found = fonts_in(&folder);
        fs::remove_dir_all(&folder).unwrap();
        assert!(found.is_err());
    }
}
