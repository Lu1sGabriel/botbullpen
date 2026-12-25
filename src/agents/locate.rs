//! Finds the program of each agent on this computer.

use std::env;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use super::AgentKind;
use super::repository::repository_root;

/// The full path of the agent's program, or `None` when it is not installed.
///
/// A path configured by the user is the only place searched. When it does not point to a program,
/// the answer is `None`: running another copy in silence would hide the mistake. Without it, the
/// order is `PATH` and then the folder where the agent's installer puts the program.
///
/// The repository of `project_folder` never provides the program, unless the user configured it: an
/// agent could write one there. On Windows only `.exe` files count, because a batch file would run
/// through `cmd.exe`, where arguments are not safe.
#[must_use]
pub fn locate_program(
    kind: AgentKind,
    configured: Option<&Path>,
    project_folder: &Path,
) -> Option<PathBuf> {
    if let Some(configured) = configured {
        return is_program(configured).then(|| configured.to_path_buf());
    }
    let name = match kind {
        AgentKind::Claude => "claude",
        AgentKind::Gemini => "agy",
    };
    locate_outside_project(name, installer_folder(kind).as_deref(), project_folder)
}

/// The full path of a program, from `PATH` and then from `last_folder`, never from the repository of
/// `project_folder`. The name has no extension.
///
/// It finds nothing when `project_folder` cannot be read, because then nobody knows what to skip.
pub(crate) fn locate_outside_project(
    name: &str,
    last_folder: Option<&Path>,
    project_folder: &Path,
) -> Option<PathBuf> {
    let search_path = env::var_os("PATH");
    find_outside_project(name, search_path.as_deref(), last_folder, project_folder)
}

/// The same as [`locate_outside_project`], without reading the environment.
fn find_outside_project(
    name: &str,
    search_path: Option<&OsStr>,
    last_folder: Option<&Path>,
    project_folder: &Path,
) -> Option<PathBuf> {
    let repository = repository_root(project_folder).ok()?;
    let is_outside = |folder: &PathBuf| {
        folder
            .canonicalize()
            .is_ok_and(|folder| !folder.starts_with(&repository))
    };
    let file_name = format!("{name}{}", env::consts::EXE_SUFFIX);

    search_path
        .into_iter()
        .flat_map(env::split_paths)
        .chain(last_folder.map(Path::to_path_buf))
        .filter(is_outside)
        .map(|folder| folder.join(&file_name))
        .find(|path| is_program(path))
}

fn is_program(path: &Path) -> bool {
    let has_program_extension = !cfg!(windows)
        || path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"));
    path.is_absolute() && has_program_extension && path.is_file()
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

    /// The folders that may hold the program: configured, on `PATH`, of the installer and of the
    /// project.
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
                file_name: format!("claude{}", env::consts::EXE_SUFFIX),
            };
            for folder in ["configured", "first", "second", "installer", "project/.git"] {
                fs::create_dir_all(computer.root.join(folder)).expect("a new folder");
            }
            fs::write(computer.root.join("project/.git/HEAD"), "").expect("a new file");
            for folder in folders {
                fs::create_dir_all(computer.root.join(folder)).expect("a new folder");
                fs::write(computer.program_in(folder), "").expect("a new file");
            }
            computer
        }

        fn program_in(&self, folder: &str) -> PathBuf {
            self.root.join(folder).join(&self.file_name)
        }

        fn find(&self, search_path: &[PathBuf]) -> Option<PathBuf> {
            let search_path = env::join_paths(search_path).expect("a valid PATH");
            self.find_in(Some(&search_path), Some(&self.root.join("installer")))
        }

        fn find_in(
            &self,
            search_path: Option<&OsStr>,
            installer: Option<&Path>,
        ) -> Option<PathBuf> {
            find_outside_project("claude", search_path, installer, &self.root.join("project"))
        }

        fn locate(&self, configured: &Path) -> Option<PathBuf> {
            locate_program(
                AgentKind::Claude,
                Some(configured),
                &self.root.join("project"),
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

        assert_eq!(computer.locate(&configured), Some(configured));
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
            let found = computer.locate(&configured);
            assert_eq!(found, None, "{}", configured.display());
        }
    }

    #[test]
    fn the_first_folder_of_the_search_path_wins() {
        let computer = Computer::with_program_in(&["first", "second", "installer"]);

        let found = computer.find(&computer.search_path());

        assert_eq!(found, Some(computer.program_in("first")));
    }

    /// An agent can write a program in the project, and the project may be on `PATH`.
    #[test]
    fn the_project_never_provides_the_program() {
        let computer = Computer::with_program_in(&["project", "project/tools/bin", "second"]);
        let inside = ["project", "project/tools/bin", "first/../project/tools"]
            .map(|folder| computer.root.join(folder));

        assert_eq!(computer.find(&inside), None);
        let mut search_path = inside.to_vec();
        search_path.push(computer.root.join("second"));
        assert_eq!(
            computer.find(&search_path),
            Some(computer.program_in("second"))
        );

        let configured = computer.program_in("project");
        assert_eq!(computer.locate(&configured), Some(configured));
    }

    #[test]
    fn a_project_that_does_not_exist_finds_nothing() {
        let computer = Computer::with_program_in(&["first"]);
        let search_path = computer.root.join("first").into_os_string();

        let found = find_outside_project(
            "claude",
            Some(&search_path),
            None,
            &computer.root.join("missing"),
        );

        assert_eq!(found, None);
    }

    #[test]
    fn the_installer_folder_comes_last() {
        let computer = Computer::with_program_in(&["installer"]);
        let expected = Some(computer.program_in("installer"));

        assert_eq!(computer.find(&computer.search_path()), expected);

        let installer = computer.root.join("installer");
        let without_path = computer.find_in(None, Some(&installer));
        assert_eq!(without_path, expected);
    }

    #[test]
    fn nothing_installed_finds_nothing() {
        let computer = Computer::with_program_in(&[]);

        assert_eq!(computer.find(&computer.search_path()), None);
        assert_eq!(computer.find_in(None, None), None);
    }

    #[test]
    fn relative_folders_never_provide_the_program() {
        let computer = Computer::with_program_in(&["first"]);
        let relative = computer.relative_root.join("first");
        assert!(relative.join(&computer.file_name).is_file());
        let search_path = env::join_paths([&relative]).expect("a valid PATH");

        let found = computer.find_in(Some(&search_path), Some(&relative));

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

        assert_eq!(computer.find(&computer.search_path()), None);
        assert_eq!(computer.locate(&script), None);
        assert_eq!(computer.locate(&program), Some(program));
    }
}
