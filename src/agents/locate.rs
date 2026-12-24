//! Finds the program of each agent on this computer.

use std::env;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use super::AgentKind;

/// The full path of the agent's program, or `None` when it is not installed.
///
/// A path configured by the user is the only place searched. When it does not point to a program,
/// the answer is `None`: running another copy in silence would hide the mistake. Without it, the
/// order is `PATH` and then the folder where the agent's installer puts the program.
///
/// Relative paths never count, so the folder of a project cannot provide the program. On Windows
/// only `.exe` files count, because a batch file would run through `cmd.exe`, where arguments are
/// not safe.
#[must_use]
pub fn locate_program(kind: AgentKind, configured: Option<&Path>) -> Option<PathBuf> {
    find_program(
        configured,
        &program_file_name(kind),
        env::var_os("PATH").as_deref(),
        installer_folder(kind).as_deref(),
    )
}

/// Searches in the order explained in [`locate_program`], without reading the environment.
fn find_program(
    configured: Option<&Path>,
    file_name: &str,
    search_path: Option<&OsStr>,
    installer_folder: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(configured) = configured {
        return is_program(configured).then(|| configured.to_path_buf());
    }

    search_path
        .into_iter()
        .flat_map(env::split_paths)
        .chain(installer_folder.map(Path::to_path_buf))
        .map(|folder| folder.join(file_name))
        .find(|path| is_program(path))
}

fn is_program(path: &Path) -> bool {
    let has_program_extension = !cfg!(windows)
        || path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"));
    path.is_absolute() && has_program_extension && path.is_file()
}

fn program_file_name(kind: AgentKind) -> String {
    let name = match kind {
        AgentKind::Claude => "claude",
        AgentKind::Gemini => "agy",
    };
    format!("{name}{}", env::consts::EXE_SUFFIX)
}

fn installer_folder(kind: AgentKind) -> Option<PathBuf> {
    match kind {
        AgentKind::Claude => env::home_dir().map(|home| home.join(".local").join("bin")),
        AgentKind::Gemini => {
            env::var_os("LOCALAPPDATA").map(|local| PathBuf::from(local).join("agy").join("bin"))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    static NEXT_FOLDER: AtomicU32 = AtomicU32::new(0);

    /// Three folders that may hold the program: configured, on `PATH` and of the installer.
    ///
    /// They are in `target`, inside the current folder, so they also have a relative path.
    struct Computer {
        relative_root: PathBuf,
        root: PathBuf,
        file_name: String,
    }

    impl Computer {
        fn with_program_in(folders: &[&str]) -> Self {
            let number = NEXT_FOLDER.fetch_add(1, Ordering::Relaxed);
            let name = format!("botbullpen locate ação {}-{number}", std::process::id());
            let relative_root = Path::new("target").join(name);
            let current_folder = env::current_dir().expect("a current folder");
            let computer = Self {
                root: current_folder.join(&relative_root),
                relative_root,
                file_name: program_file_name(AgentKind::Claude),
            };
            for folder in ["configured", "first", "second", "installer"] {
                fs::create_dir_all(computer.root.join(folder)).expect("a new folder");
            }
            for folder in folders {
                fs::write(computer.program_in(folder), "").expect("a new file");
            }
            computer
        }

        fn program_in(&self, folder: &str) -> PathBuf {
            self.root.join(folder).join(&self.file_name)
        }

        fn find(&self, configured: Option<&Path>, search_path: &[PathBuf]) -> Option<PathBuf> {
            let search_path = env::join_paths(search_path).expect("a valid PATH");
            find_program(
                configured,
                &self.file_name,
                Some(&search_path),
                Some(&self.root.join("installer")),
            )
        }

        fn search_path(&self) -> [PathBuf; 2] {
            ["first", "second"].map(|folder| self.root.join(folder))
        }
    }

    impl Drop for Computer {
        fn drop(&mut self) {
            if let Err(error) = fs::remove_dir_all(&self.root) {
                eprintln!("could not remove {}: {error}", self.root.display());
            }
        }
    }

    #[test]
    fn the_configured_path_comes_first() {
        let computer = Computer::with_program_in(&["configured", "first", "installer"]);
        let configured = computer.program_in("configured");

        let found = computer.find(Some(&configured), &computer.search_path());

        assert_eq!(found, Some(configured));
    }

    #[test]
    fn a_wrong_configured_path_is_not_replaced_by_another_program() {
        let computer = Computer::with_program_in(&["first", "installer"]);
        let missing = computer.program_in("configured");
        let folder = computer.root.join("first");
        let relative = computer
            .relative_root
            .join("first")
            .join(&computer.file_name);

        for configured in [missing, folder, relative] {
            let found = computer.find(Some(&configured), &computer.search_path());
            assert_eq!(found, None, "{}", configured.display());
        }
    }

    #[test]
    fn the_first_folder_of_the_search_path_wins() {
        let computer = Computer::with_program_in(&["first", "second", "installer"]);

        let found = computer.find(None, &computer.search_path());

        assert_eq!(found, Some(computer.program_in("first")));
    }

    #[test]
    fn the_installer_folder_comes_last() {
        let computer = Computer::with_program_in(&["installer"]);
        let expected = Some(computer.program_in("installer"));

        assert_eq!(computer.find(None, &computer.search_path()), expected);

        let installer = computer.root.join("installer");
        let without_path = find_program(None, &computer.file_name, None, Some(&installer));
        assert_eq!(without_path, expected);
    }

    #[test]
    fn nothing_installed_finds_nothing() {
        let computer = Computer::with_program_in(&[]);

        assert_eq!(computer.find(None, &computer.search_path()), None);
        assert_eq!(find_program(None, &computer.file_name, None, None), None);
    }

    #[test]
    fn relative_folders_never_provide_the_program() {
        let computer = Computer::with_program_in(&["first"]);
        let relative = computer.relative_root.join("first");
        assert!(relative.join(&computer.file_name).is_file());
        let search_path = env::join_paths([&relative]).expect("a valid PATH");

        let found = find_program(
            None,
            &computer.file_name,
            Some(&search_path),
            Some(&relative),
        );

        assert_eq!(found, None);
    }

    #[cfg(windows)]
    #[test]
    fn only_exe_files_count_on_windows() {
        let computer = Computer::with_program_in(&[]);
        let script = computer.root.join("first").join("claude.cmd");
        fs::write(&script, "").expect("a new file");
        let program = computer.root.join("first").join("other.EXE");
        fs::write(&program, "").expect("a new file");

        assert_eq!(computer.find(None, &computer.search_path()), None);
        assert_eq!(computer.find(Some(&script), &[]), None);
        assert_eq!(computer.find(Some(&program), &[]), Some(program));
    }
}
