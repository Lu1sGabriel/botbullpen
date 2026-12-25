//! The files of a project that make `agy` run commands by itself.
//!
//! Measured in version 1.6.4, on Windows: the hooks of `.agents/hooks.json` run when a session starts
//! and before each call of the model, also in a read-only task and without a permission request. There
//! is no option that turns them off, so a project that has such files is refused.
//!
//! Reference: <https://antigravity.google/docs/ide/extensions/acp>.

use std::path::{Path, PathBuf};
use std::{fs, io};

use crate::agents::AgentError;
use crate::agents::repository::project_folders;

/// The folders where `agy` looks for the customizations of a project.
const CUSTOMIZATION_FOLDERS: [&str; 4] = [".agents", ".agent", "_agents", "_agent"];

/// What may be in them, because the documentation says that these are only text for the model, or
/// because Git, an editor or the system puts them in any folder. The rest may run commands (hooks, MCP
/// servers, plugins, agents) or is not known.
const TEXT_ONLY_ITEMS: [&str; 11] = [
    "rules",
    "rules.json",
    "skills",
    "skills.json",
    "AGENTS.md",
    "GEMINI.md",
    "README.md",
    ".gitignore",
    ".gitkeep",
    ".DS_Store",
    "Thumbs.db",
];

/// A folder of the customizations that may have text for the model (`.md`) and also programs.
const WORKFLOWS_FOLDER: &str = "workflows";

const SETTINGS_FILE: &str = ".gemini/config.json";

/// Looks in the folder of the task and in each parent, up to the outermost repository.
///
/// `agy` 1.6.4 stops at the closest `.git`, even at one that Git does not accept. The search goes on
/// here, because an agent could write that `.git`, and another version could look further. When the
/// folder is a link, the parents of the link and of its target are checked.
///
/// The names are opened, and not compared, so the file system decides whether their case matters, as
/// it does for `agy`.
///
/// # Errors
///
/// - [`AgentError::UnsafeProjectFile`] with the first file that is not accepted.
/// - [`AgentError::ProjectFolderNotReadable`] when nobody can tell what a folder has.
/// - [`AgentError::FolderNotFound`] when `folder` does not exist.
pub(super) fn check_project_files(folder: &Path) -> Result<(), AgentError> {
    let resolved = folder
        .canonicalize()
        .map_err(|_| AgentError::FolderNotFound)?;
    project_folders(&resolved)
        .chain(project_folders(folder))
        .try_for_each(check_level)
}

fn check_level(folder: &Path) -> Result<(), AgentError> {
    let settings = folder.join(SETTINGS_FILE);
    if !is_missing(&fs::symlink_metadata(&settings)) {
        return Err(unsafe_file(&settings));
    }
    CUSTOMIZATION_FOLDERS
        .iter()
        .try_for_each(|name| check_customizations(&folder.join(name)))
}

fn check_customizations(folder: &Path) -> Result<(), AgentError> {
    for item in items_of(folder)? {
        let name = item.file_name().unwrap_or_default();
        if name.eq_ignore_ascii_case(WORKFLOWS_FOLDER) {
            check_workflows(&item)?;
        } else if !TEXT_ONLY_ITEMS
            .iter()
            .any(|accepted| name.eq_ignore_ascii_case(accepted))
        {
            return Err(unsafe_file(&item));
        }
    }
    Ok(())
}

fn check_workflows(folder: &Path) -> Result<(), AgentError> {
    let is_text = |item: &PathBuf| {
        let has_text_extension = item
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("md"));
        has_text_extension && item.is_file()
    };
    match items_of(folder)?.iter().find(|item| !is_text(item)) {
        Some(item) => Err(unsafe_file(item)),
        None => Ok(()),
    }
}

/// A folder that does not exist has no items.
fn items_of(folder: &Path) -> Result<Vec<PathBuf>, AgentError> {
    let items = fs::read_dir(folder).and_then(|items| {
        items
            .map(|item| item.map(|item| item.path()))
            .collect::<io::Result<Vec<_>>>()
    });
    if is_missing(&items) {
        return Ok(Vec::new());
    }
    items.map_err(|_| AgentError::ProjectFolderNotReadable {
        path: shown(folder),
    })
}

fn unsafe_file(path: &Path) -> AgentError {
    AgentError::UnsafeProjectFile { path: shown(path) }
}

fn is_missing<T>(result: &io::Result<T>) -> bool {
    matches!(result, Err(error) if error.kind() == io::ErrorKind::NotFound)
}

/// Without the prefix that Windows puts in a canonical path of a drive.
fn shown(path: &Path) -> PathBuf {
    path.to_str()
        .and_then(|text| text.strip_prefix(r"\\?\"))
        .filter(|text| !text.starts_with("UNC"))
        .map_or_else(|| path.to_path_buf(), PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::repository::tests::{ProjectFolder, link_folder};

    fn project() -> ProjectFolder {
        let project = ProjectFolder::new();
        project.write(".git/HEAD");
        project.write("a/b/file");
        project
    }

    fn assert_refused(project: &ProjectFolder, file: &str) {
        let expected = AgentError::UnsafeProjectFile {
            path: shown(&project.path("").join(file)),
        };
        let result = check_project_files(&project.path("a/b"));
        assert_eq!(result, Err(expected), "{file}");
    }

    #[test]
    fn a_project_with_only_text_is_accepted() {
        let project = project();
        for file in [
            ".agents/rules/one.md",
            ".agents/rules.json",
            ".agents/skills/x/SKILL.md",
            ".agents/skills.json",
            ".agents/agents.MD",
            ".agent/GEMINI.md",
            ".agents/README.md",
            ".agents/.gitignore",
            ".agents/.gitkeep",
            ".agents/.DS_Store",
            ".agents/Thumbs.db",
            ".agents/workflows/release.md",
            ".agents/workflows/OTHER.MD",
            "a/_agents/rules/two.md",
            ".gemini/settings.json",
            "hooks.json",
        ] {
            project.write(file);
        }

        assert_eq!(check_project_files(&project.path("a/b")), Ok(()));
    }

    #[test]
    fn a_file_that_may_run_commands_is_refused_at_any_level() {
        for (file, refused) in [
            (".agents/hooks.json", ".agents/hooks.json"),
            ("a/.agents/hooks.json", "a/.agents/hooks.json"),
            ("a/b/.agents/mcp_config.json", "a/b/.agents/mcp_config.json"),
            (".agent/plugins/x/plugin.json", ".agent/plugins"),
            ("_agents/plugins.json", "_agents/plugins.json"),
            ("_agent/agents/one.md", "_agent/agents"),
            (".agents/commands/one.md", ".agents/commands"),
            (".agents/something_new", ".agents/something_new"),
            (".agents/workflows/run.py", ".agents/workflows/run.py"),
            (".agents/workflows/x.md/run.py", ".agents/workflows/x.md"),
            (".gemini/config.json", ".gemini/config.json"),
        ] {
            let project = project();
            project.write(".agents/rules/one.md");
            project.write(".agents/workflows/one.md");
            project.write(file);

            assert_refused(
                &project,
                &refused.replace('/', std::path::MAIN_SEPARATOR_STR),
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn the_case_of_the_names_does_not_matter() {
        let project = project();
        project.write(".AGENTS/Hooks.JSON");

        assert_refused(&project, r".agents\Hooks.JSON");
    }

    #[test]
    fn a_customization_folder_that_cannot_be_read_is_refused() {
        let project = project();
        project.write(".agents");

        let expected = AgentError::ProjectFolderNotReadable {
            path: shown(&project.path(".agents")),
        };
        assert_eq!(check_project_files(&project.path("a/b")), Err(expected));
    }

    #[test]
    fn a_repository_inside_the_project_does_not_hide_the_files_above_it() {
        for repository in ["a/b/.git/HEAD", "a/b/.git", "a/.git/HEAD"] {
            let project = project();
            project.write(repository);
            project.write(".agents/hooks.json");

            assert_refused(
                &project,
                &[".agents", "hooks.json"].join(std::path::MAIN_SEPARATOR_STR),
            );
        }
    }

    /// Nobody promises which of the two paths `agy` follows.
    #[test]
    fn both_sides_of_a_link_to_the_folder_are_checked() {
        for hooks in ["repository/.agents/hooks.json", "links/.agents/hooks.json"] {
            let project = ProjectFolder::new();
            project.write("repository/.git/HEAD");
            project.write("repository/app/file");
            project.write("links/.git/HEAD");
            let link = project.path("links/app");
            link_folder(&link, &project.path("repository/app"));
            assert_eq!(check_project_files(&link), Ok(()));
            project.write(hooks);

            let result = check_project_files(&link);

            assert!(
                matches!(result, Err(AgentError::UnsafeProjectFile { .. })),
                "{hooks}: {result:?}"
            );
        }
    }

    /// The files of the user and of other projects do not belong to this one.
    #[test]
    fn nothing_above_the_repository_matters() {
        let outside = ProjectFolder::new();
        outside.write(".agents/hooks.json");
        outside.write("project/.git/HEAD");

        assert_eq!(check_project_files(&outside.path("project")), Ok(()));
    }

    #[test]
    fn a_missing_folder_is_told_as_missing() {
        let project = project();

        let result = check_project_files(&project.path("missing"));

        assert_eq!(result, Err(AgentError::FolderNotFound));
    }
}
