//! Finds the program of each agent, and Git, on this computer.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::{env, fs};

use super::AgentKind;
use super::repository::repository_root;

/// More links than this, one leading to the next, are not followed.
const MOST_LINKS: usize = 16;

/// A program that `BotBullpen` can prepare: the ones of the agents, and Git, which a run needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SetupProgram {
    Claude,
    Antigravity,
    Codex,
    Git,
}

impl SetupProgram {
    pub const ALL: [Self; 4] = [Self::Claude, Self::Antigravity, Self::Codex, Self::Git];

    /// Without the extension.
    fn file_name(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Antigravity => "agy",
            Self::Codex => "codex",
            Self::Git => "git",
        }
    }
}

/// Where this computer keeps its programs. Nothing is searched in a place that the system does not tell.
///
/// The program gives the real one, and a test one with folders of its own.
#[derive(Debug, Clone, Default)]
pub struct ProgramPlaces {
    /// `PATH`, as it was when this program started: what is installed later does not change it.
    pub search_path: Option<OsString>,
    /// `%USERPROFILE%`.
    pub home: Option<PathBuf>,
    /// `%LOCALAPPDATA%`.
    pub local_data: Option<PathBuf>,
    /// `%ProgramFiles%`.
    pub program_files: Option<PathBuf>,
    /// `%SystemRoot%`.
    pub system: Option<PathBuf>,
}

impl ProgramPlaces {
    #[must_use]
    pub fn of_this_computer() -> Self {
        let folder = |name| env::var_os(name).map(PathBuf::from);
        Self {
            search_path: env::var_os("PATH"),
            home: env::home_dir(),
            local_data: folder("LOCALAPPDATA"),
            program_files: folder("ProgramFiles"),
            system: folder("SystemRoot"),
        }
    }

    /// The full path of the program, from `PATH` and then from [`installer_folders`](Self::installer_folders), with
    /// the rule of [`locate_program`] about the repository of `project_folder`.
    ///
    /// It finds nothing when `project_folder` cannot be read, because then nobody knows what to skip.
    pub(crate) fn find(
        &self,
        program: SetupProgram,
        project_folder: Option<&Path>,
    ) -> Option<PathBuf> {
        find_outside_project(
            program.file_name(),
            self.search_path.as_deref(),
            &self.installer_folders(program),
            project_folder,
        )
    }

    /// Where the documentation of each program says that its installer puts it. These are the only folders outside of
    /// `PATH` that are ever searched.
    pub(crate) fn installer_folders(&self, program: SetupProgram) -> Vec<PathBuf> {
        let below = |folder: &Option<PathBuf>, names: &[&str]| {
            let folder = folder.as_ref()?;
            Some(folder.join(names.iter().collect::<PathBuf>()))
        };
        let folders = match program {
            SetupProgram::Claude => [below(&self.home, &[".local", "bin"]), None],
            SetupProgram::Antigravity => [below(&self.local_data, &["agy", "bin"]), None],
            SetupProgram::Codex => {
                let folder = ["Programs", "OpenAI", "Codex", "bin"];
                [below(&self.local_data, &folder), None]
            }
            // Only for this user, or for the whole computer.
            SetupProgram::Git => [
                below(&self.local_data, &["Programs", "Git", "cmd"]),
                below(&self.program_files, &["Git", "cmd"]),
            ],
        };
        folders.into_iter().flatten().collect()
    }
}

/// The full path of the agent's program, or `None` when it is not installed.
///
/// A path configured by the user is the only place searched. When it does not point to a program,
/// the answer is `None`: running another copy in silence would hide the mistake. Without it, the
/// order is `PATH` and then the folder where the agent's installer puts the program.
///
/// `project_folder` is `None` only while no project was ever chosen, and then every folder counts. In
/// every other case, the outermost repository that contains it never provides the program, nor
/// decides where it is, because an agent could write there: a folder inside of it does not count, even
/// when it is a link to another place. A personal folder that is a repository hides its own programs for
/// the same reason. Only the path configured by the user is free of this rule.
///
/// On Windows only `.exe` files count, because a batch file would run through `cmd.exe`, where arguments
/// are not safe.
#[must_use]
pub fn locate_program(
    kind: AgentKind,
    configured: Option<&Path>,
    project_folder: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(configured) = configured {
        return is_program(configured).then(|| configured.to_path_buf());
    }
    ProgramPlaces::of_this_computer().find(program_of(kind), project_folder)
}

fn program_of(kind: AgentKind) -> SetupProgram {
    match kind {
        AgentKind::Claude => SetupProgram::Claude,
        AgentKind::Gemini => SetupProgram::Antigravity,
        AgentKind::Codex => SetupProgram::Codex,
    }
}

/// The full path of Git, with the same rules.
pub(crate) fn locate_git(project_folder: Option<&Path>) -> Option<PathBuf> {
    ProgramPlaces::of_this_computer().find(SetupProgram::Git, project_folder)
}

/// The first program with this name, without the extension, in `search_path` and then in `last_folders`.
fn find_outside_project(
    name: &str,
    search_path: Option<&OsStr>,
    last_folders: &[PathBuf],
    project_folder: Option<&Path>,
) -> Option<PathBuf> {
    let repository = project_folder.map(repository_root).transpose().ok()?;
    let is_of_the_project = |path: &Path| {
        repository
            .as_deref()
            .is_some_and(|repository| depends_on(path, repository, MOST_LINKS))
    };
    let file_name = format!("{name}{}", env::consts::EXE_SUFFIX);

    search_path
        .into_iter()
        .flat_map(env::split_paths)
        .chain(last_folders.iter().cloned())
        .map(|folder| folder.join(&file_name))
        .find(|path| is_program(path) && !is_of_the_project(path))
}

/// Whether something inside of this folder of a project is on the way of `path`: the agents write there, so they would
/// decide what it is. Only the folder itself counts, and not an outer repository, because a path that the user
/// configured is the way to a program when the whole personal folder is a repository.
///
/// A project that does not exist has nothing inside.
pub(crate) fn is_inside_the_project(path: &Path, project_folder: &Path) -> bool {
    project_folder
        .canonicalize()
        .is_ok_and(|project| depends_on(path, &project, MOST_LINKS))
}

/// Whether something inside `repository` is on the way of `path`, so that who writes there decides what
/// `path` is. Each folder of the path may be a link, and so may the target of a link. A way that cannot
/// be followed counts too.
fn depends_on(path: &Path, repository: &Path, links_left: usize) -> bool {
    path.ancestors().any(|step| {
        let is_outside = step
            .canonicalize()
            .is_ok_and(|resolved| !resolved.starts_with(repository));
        if !is_outside {
            return true;
        }
        let Ok(target) = fs::read_link(step) else {
            return false;
        };
        let target = step.parent().unwrap_or(step).join(target);
        links_left == 0 || depends_on(&target, repository, links_left - 1)
    })
}

/// A file that can be started by its full path.
pub(crate) fn is_program(path: &Path) -> bool {
    let has_program_extension = !cfg!(windows)
        || path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"));
    path.is_absolute() && has_program_extension && path.is_file()
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use std::slice;

    use super::*;
    use crate::agents::repository::tests::link_folder;

    static NEXT_FOLDER: AtomicU32 = AtomicU32::new(0);

    /// The folders that may hold the program: configured, on `PATH`, of the installer and of the
    /// project.
    struct Computer {
        root: PathBuf,
        file_name: String,
    }

    impl Computer {
        fn with_program_in(folders: &[&str]) -> Self {
            let number = NEXT_FOLDER.fetch_add(1, Ordering::Relaxed);
            let name = format!("botbullpen locate ação {}-{number}", std::process::id());
            let computer = Self {
                root: env::temp_dir().join(name),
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
            find_outside_project(
                "claude",
                search_path,
                installer.map(Path::to_path_buf).as_slice(),
                Some(&self.root.join("project")),
            )
        }

        fn places(&self) -> ProgramPlaces {
            ProgramPlaces {
                search_path: None,
                home: Some(self.root.join("home")),
                local_data: Some(self.root.join("local")),
                program_files: Some(self.root.join("programs")),
                system: None,
            }
        }

        fn locate(&self, configured: &Path) -> Option<PathBuf> {
            locate_program(
                AgentKind::Claude,
                Some(configured),
                Some(&self.root.join("project")),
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
    fn each_agent_has_its_own_program() {
        let names = AgentKind::ALL.map(|kind| program_of(kind).file_name());
        assert_eq!(names, ["claude", "agy", "codex"]);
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

        for configured in [missing, folder] {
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

    /// An agent can replace a folder of the project that is on `PATH` by a link to another place.
    #[test]
    fn a_link_that_the_project_decides_never_leads_to_the_program() {
        let computer =
            Computer::with_program_in(&["first", "first/bin", "second", "project/tools"]);
        let path = |relative: &str| computer.root.join(relative);
        let link = |link: &str, target: &str| link_folder(&path(link), &path(target));
        link("project/scripts", "first");
        link("project/venv", "first");
        link("to_link", "project/scripts");
        link("to_tools", "project/tools");
        link("elsewhere", "second");

        for folder in [
            "project/scripts",
            "project/venv/bin",
            "to_link",
            "to_link/bin",
            "to_tools",
        ] {
            assert_eq!(computer.find(&[path(folder)]), None, "{folder}");
        }
        assert_eq!(
            computer.find(&[path("elsewhere")]),
            Some(computer.program_in("elsewhere"))
        );
    }

    #[test]
    fn a_repository_planted_in_the_project_does_not_make_the_rest_of_it_outside() {
        let computer = Computer::with_program_in(&["project/tools"]);
        let app = computer.root.join("project/app");
        fs::create_dir_all(app.join(".git")).expect("a new folder");
        fs::write(app.join(".git/HEAD"), "").expect("a new file");
        let tools = computer.root.join("project/tools").into_os_string();

        assert_eq!(
            find_outside_project("claude", Some(&tools), &[], Some(&app)),
            None
        );
    }

    #[test]
    fn without_a_project_every_folder_of_the_search_path_counts() {
        let computer = Computer::with_program_in(&["project", "installer"]);
        let installer = computer.root.join("installer");
        let find = |folder: &str| {
            let search_path = computer.root.join(folder).into_os_string();
            find_outside_project(
                "claude",
                Some(&search_path),
                slice::from_ref(&installer),
                None,
            )
        };

        assert_eq!(find("project"), Some(computer.program_in("project")));
        assert_eq!(find("first"), Some(computer.program_in("installer")));
    }

    #[test]
    fn a_project_that_does_not_exist_finds_nothing() {
        let computer = Computer::with_program_in(&["first"]);
        let search_path = computer.root.join("first").into_os_string();

        let found = find_outside_project(
            "claude",
            Some(&search_path),
            &[],
            Some(&computer.root.join("missing")),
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

    /// `PATH` has nothing, as in a program that was open while something was installed.
    #[test]
    fn what_was_just_installed_is_found_in_the_folder_that_its_documentation_tells() {
        for (program, folder, file_name) in [
            (SetupProgram::Claude, "home/.local/bin", "claude"),
            (SetupProgram::Antigravity, "local/agy/bin", "agy"),
            (
                SetupProgram::Codex,
                "local/Programs/OpenAI/Codex/bin",
                "codex",
            ),
            (SetupProgram::Git, "local/Programs/Git/cmd", "git"),
            (SetupProgram::Git, "programs/Git/cmd", "git"),
        ] {
            let mut computer = Computer::with_program_in(&[]);
            computer.file_name = format!("{file_name}{}", env::consts::EXE_SUFFIX);
            let places = computer.places();
            assert_eq!(places.find(program, None), None, "{folder}");

            fs::create_dir_all(computer.root.join(folder)).expect("a new folder");
            fs::write(computer.program_in(folder), "").expect("a new file");

            let found = places.find(program, Some(&computer.root.join("project")));
            let found = found.expect(folder).canonicalize().expect("a file");
            let expected = computer.program_in(folder).canonicalize();
            assert_eq!(found, expected.expect("a file"));
        }
    }

    #[test]
    fn a_folder_of_the_installer_inside_the_project_does_not_count() {
        let computer = Computer::with_program_in(&["project/.local/bin"]);
        let places = ProgramPlaces {
            home: Some(computer.root.join("project")),
            ..ProgramPlaces::default()
        };
        let find = |project: Option<&Path>| places.find(SetupProgram::Claude, project);

        assert!(find(None).is_some());
        assert_eq!(find(Some(&computer.root.join("project"))), None);
    }

    #[test]
    fn a_place_that_the_system_does_not_tell_is_not_searched() {
        for program in SetupProgram::ALL {
            assert_eq!(ProgramPlaces::default().find(program, None), None);
        }
    }

    #[test]
    fn nothing_installed_finds_nothing() {
        let computer = Computer::with_program_in(&[]);

        assert_eq!(computer.find(&computer.search_path()), None);
        assert_eq!(computer.find_in(None, None), None);
    }

    /// It would depend on the current folder.
    #[test]
    fn a_relative_path_is_never_a_program() {
        let name = format!(
            "botbullpen {}{}",
            std::process::id(),
            env::consts::EXE_SUFFIX
        );
        let relative = Path::new("target").join(name);
        fs::create_dir_all("target").expect("a folder");
        fs::write(&relative, "").expect("a new file");
        let absolute = env::current_dir().expect("a folder").join(&relative);

        let found = [&absolute, &relative].map(|path| is_program(path));
        fs::remove_file(&relative).expect("the new file");

        assert_eq!(found, [true, false]);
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
