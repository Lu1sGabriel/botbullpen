//! What a project is made of, by the names of its files. It only chooses the decoration of the office: it never changes an
//! agent, a model, a request or a permission.
//!
//! Only names are read, of the folder and of the first level inside of it. No file is opened, no link is followed, and the
//! folders of dependencies, the hidden ones and the ones that seem to keep secrets are never entered.

use std::fs::{self, DirEntry};
use std::path::Path;

use botbullpen::agents::CancelToken;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Technology {
    Java,
    CSharp,
    Python,
    Rust,
    /// Also TypeScript.
    JavaScript,
    Go,
    BackEnd,
    FrontEnd,
}

impl Technology {
    /// The two sides come last.
    pub const ALL: [Self; 8] = [
        Self::Java,
        Self::CSharp,
        Self::Python,
        Self::Rust,
        Self::JavaScript,
        Self::Go,
        Self::BackEnd,
        Self::FrontEnd,
    ];

    /// The languages, without the two sides of a project.
    pub const LANGUAGES: [Self; 6] = [
        Self::Java,
        Self::CSharp,
        Self::Python,
        Self::Rust,
        Self::JavaScript,
        Self::Go,
    ];

    fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// Some of them, without order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Technologies(u8);

impl Technologies {
    #[must_use]
    pub fn has(self, technology: Technology) -> bool {
        self.0 & technology.bit() != 0
    }

    #[must_use]
    pub fn with(self, technology: Technology) -> Self {
        Self(self.0 | technology.bit())
    }

    #[must_use]
    pub fn without(self, technology: Technology) -> Self {
        Self(self.0 & !technology.bit())
    }

    #[must_use]
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// In the order of [`Technology::ALL`].
    pub fn iter(self) -> impl Iterator<Item = Technology> {
        Technology::ALL
            .into_iter()
            .filter(move |technology| self.has(*technology))
    }
}

impl FromIterator<Technology> for Technologies {
    fn from_iter<T: IntoIterator<Item = Technology>>(technologies: T) -> Self {
        technologies.into_iter().fold(Self::default(), Self::with)
    }
}

/// A folder may have more files than anybody would ever read. What is after the limit is not seen, and then the office only
/// has less decoration.
const MOST_ENTRIES: usize = 2_000;
const MOST_FOLDERS: usize = 60;

/// Never entered: what others wrote, and what the tools made.
const FOLDERS_OF_OTHERS: [&str; 12] = [
    "node_modules",
    "bower_components",
    "vendor",
    "target",
    "build",
    "dist",
    "out",
    "bin",
    "obj",
    "venv",
    "env",
    "__pycache__",
];
/// Never entered when the name has one of these: not even the names of what is inside are looked at.
const WORDS_OF_SECRETS: [&str; 9] = [
    "secret",
    "segredo",
    "credential",
    "credenciais",
    "password",
    "senha",
    "private",
    "cert",
    "key",
];

/// Whatever goes wrong, also a folder that cannot be read, only means less decoration.
#[must_use]
pub fn technologies_of(project: &Path, cancel: &CancelToken) -> Technologies {
    let mut found = Technologies::default();
    let mut left = MOST_ENTRIES;
    let mut folders = Vec::new();
    for entry in entries(project, &mut left, cancel) {
        let Some(name) = lower_name(&entry) else {
            continue;
        };
        // The kind of a link is the one of the link, so none is a folder here.
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if can_be_entered(&name) {
                found = told_by_a_folder(&name)
                    .into_iter()
                    .fold(found, Technologies::with);
                folders.push(entry.path());
            }
        } else if kind.is_file() {
            found = told_by_a_file(&name)
                .iter()
                .copied()
                .fold(found, Technologies::with);
        }
    }
    folders.sort();
    for folder in folders.iter().take(MOST_FOLDERS) {
        for entry in entries(folder, &mut left, cancel) {
            let is_file = entry.file_type().is_ok_and(|kind| kind.is_file());
            if let Some(name) = lower_name(&entry).filter(|_| is_file) {
                found = told_by_a_file(&name)
                    .iter()
                    .copied()
                    .fold(found, Technologies::with);
            }
        }
    }
    found
}

/// The limit is one for the whole project.
fn entries(folder: &Path, left: &mut usize, cancel: &CancelToken) -> Vec<DirEntry> {
    let Ok(all) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let some: Vec<DirEntry> = all
        .take(*left)
        .take_while(|_| !cancel.is_cancelled())
        .filter_map(Result::ok)
        .collect();
    *left -= some.len();
    some
}

/// `None` for a name that is not text, which is none of the known ones.
fn lower_name(entry: &DirEntry) -> Option<String> {
    Some(entry.file_name().to_str()?.to_lowercase())
}

fn can_be_entered(name: &str) -> bool {
    !name.starts_with('.')
        && !FOLDERS_OF_OTHERS.contains(&name)
        && !WORDS_OF_SECRETS.iter().any(|word| name.contains(word))
}

fn told_by_a_folder(name: &str) -> Option<Technology> {
    match name {
        "frontend" | "front-end" | "front" => Some(Technology::FrontEnd),
        "backend" | "back-end" | "back" => Some(Technology::BackEnd),
        _ => None,
    }
}

/// Only what is usual enough to tell something. A `package.json` alone does not tell on which side the project is.
fn told_by_a_file(name: &str) -> &'static [Technology] {
    use Technology::{BackEnd, CSharp, FrontEnd, Go, Java, JavaScript, Python, Rust};
    match name {
        "pom.xml"
        | "build.gradle"
        | "build.gradle.kts"
        | "settings.gradle"
        | "settings.gradle.kts" => return &[Java, BackEnd],
        "go.mod" => return &[Go, BackEnd],
        "cargo.toml" => return &[Rust],
        "pyproject.toml" | "requirements.txt" | "setup.py" | "pipfile" => return &[Python],
        "package.json" | "tsconfig.json" => return &[JavaScript],
        "angular.json" => return &[JavaScript, FrontEnd],
        "index.html" => return &[FrontEnd],
        _ => {}
    }
    if [".csproj", ".sln", ".slnx"]
        .iter()
        .any(|end| name.ends_with(end))
    {
        return &[CSharp, BackEnd];
    }
    let tools_of_the_front = [
        "vite.config.",
        "next.config.",
        "nuxt.config.",
        "svelte.config.",
        "astro.config.",
    ];
    if tools_of_the_front
        .iter()
        .any(|start| name.starts_with(start))
    {
        return &[JavaScript, FrontEnd];
    }
    &[]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_folder::{TestFolder, link_folder};

    fn project(files: &[&str]) -> TestFolder {
        let folder = TestFolder::new();
        for file in files {
            let path = folder.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
        folder
    }

    fn found_in(folder: &TestFolder) -> Vec<Technology> {
        technologies_of(folder.path(), &CancelToken::new())
            .iter()
            .collect()
    }

    #[test]
    fn each_known_file_tells_what_the_project_is_made_of() {
        use Technology::{BackEnd, CSharp, FrontEnd, Go, Java, JavaScript, Python, Rust};
        for (file, expected) in [
            ("pom.xml", vec![Java, BackEnd]),
            ("build.gradle.kts", vec![Java, BackEnd]),
            ("Loja.csproj", vec![CSharp, BackEnd]),
            ("Loja.sln", vec![CSharp, BackEnd]),
            ("pyproject.toml", vec![Python]),
            ("Cargo.toml", vec![Rust]),
            ("go.mod", vec![Go, BackEnd]),
            ("package.json", vec![JavaScript]),
            ("angular.json", vec![JavaScript, FrontEnd]),
            ("vite.config.ts", vec![JavaScript, FrontEnd]),
            ("README.md", vec![]),
            ("meu-pom.xml", vec![]),
        ] {
            assert_eq!(found_in(&project(&[file])), expected, "{file}");
        }
    }

    #[test]
    fn a_project_with_both_sides_is_recognized_in_the_first_level_of_folders() {
        use Technology::{BackEnd, FrontEnd, Java, JavaScript};
        let folder = project(&["servidor/pom.xml", "tela/angular.json"]);

        assert_eq!(found_in(&folder), [Java, JavaScript, BackEnd, FrontEnd]);
    }

    #[test]
    fn only_the_first_level_counts() {
        assert_eq!(found_in(&project(&["one/two/pom.xml"])), []);
    }

    #[test]
    fn folders_of_others_and_of_secrets_are_never_entered() {
        for folder in [
            "node_modules",
            "Vendor",
            "target",
            ".git",
            ".ssh",
            "secrets",
            "my-credentials",
            "keys",
            "certs",
            "Senhas",
        ] {
            let file = format!("{folder}/pom.xml");
            assert_eq!(found_in(&project(&[&file])), [], "{folder}");
        }
    }

    /// A name can be of a folder too.
    #[test]
    fn a_folder_is_not_taken_for_a_file() {
        assert_eq!(found_in(&project(&["pom.xml/other.txt"])), []);
    }

    #[test]
    fn no_link_is_followed() {
        let other = project(&["pom.xml"]);
        let folder = project(&["README.md"]);
        link_folder(&folder.path().join("linked"), other.path());
        assert!(folder.path().join("linked").join("pom.xml").exists());

        assert_eq!(found_in(&folder), []);
    }

    #[test]
    fn a_huge_folder_is_read_only_up_to_the_limit() {
        let folder = project(&[]);
        for number in 0..30 {
            fs::write(folder.path().join(format!("{number}.txt")), "").unwrap();
        }
        let mut left = 20;

        let some = entries(folder.path(), &mut left, &CancelToken::new());

        assert_eq!((some.len(), left), (20, 0));
        assert!(entries(folder.path(), &mut left, &CancelToken::new()).is_empty());
    }

    #[test]
    fn a_cancelled_reading_ends_at_once() {
        let folder = project(&["pom.xml"]);
        let cancel = CancelToken::new();
        cancel.cancel();

        assert!(technologies_of(folder.path(), &cancel).is_empty());
    }

    #[test]
    fn a_folder_that_does_not_exist_has_nothing() {
        let folder = TestFolder::new();

        let found = technologies_of(&folder.path().join("gone"), &CancelToken::new());

        assert!(found.is_empty());
    }

    #[test]
    fn every_technology_has_a_place_of_its_own_in_the_set() {
        let all: Technologies = Technology::ALL.into_iter().collect();

        assert_eq!(all.iter().collect::<Vec<_>>(), Technology::ALL);
        for one in Technology::ALL {
            let others = all.without(one);
            assert!(!others.has(one));
            assert_eq!(others.iter().count(), 7);
        }
    }
}
