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
use crate::agents::repository::repository_root;

/// The folders where `agy` looks for the customizations of a project.
const CUSTOMIZATION_FOLDERS: [&str; 4] = [".agents", ".agent", "_agents", "_agent"];

/// What may be in them, because the documentation says that these are only text for the model. The
/// rest may run commands (hooks, MCP servers, plugins, agents) or is not known.
const TEXT_ONLY_ITEMS: [&str; 6] = [
    "rules",
    "rules.json",
    "skills",
    "skills.json",
    "AGENTS.md",
    "GEMINI.md",
];

const SETTINGS_FILE: &str = ".gemini/config.json";

/// Looks in the folder of the task and in each parent, up to the root of the repository.
///
/// The names are opened, and not compared, so the file system decides whether their case matters, as
/// it does for `agy`.
///
/// # Errors
///
/// - [`AgentError::UnsafeProjectFile`] with the first file that is not accepted, or with a folder that
///   cannot be read.
/// - [`AgentError::FolderNotFound`] when `folder` does not exist.
pub(super) fn check_project_files(folder: &Path) -> Result<(), AgentError> {
    let root = repository_root(folder).map_err(|_| AgentError::FolderNotFound)?;
    let folder = folder
        .canonicalize()
        .map_err(|_| AgentError::FolderNotFound)?;
    for level in folder
        .ancestors()
        .take_while(|level| level.starts_with(&root))
    {
        if let Some(path) = find_unsafe_file(level) {
            return Err(AgentError::UnsafeProjectFile { path: shown(&path) });
        }
    }
    Ok(())
}

fn find_unsafe_file(folder: &Path) -> Option<PathBuf> {
    let settings = folder.join(SETTINGS_FILE);
    if !is_missing(&fs::symlink_metadata(&settings)) {
        return Some(settings);
    }
    CUSTOMIZATION_FOLDERS
        .iter()
        .find_map(|name| find_unsafe_item(&folder.join(name)))
}

fn find_unsafe_item(customizations: &Path) -> Option<PathBuf> {
    let items = fs::read_dir(customizations);
    if is_missing(&items) {
        return None;
    }
    let Ok(items) = items else {
        return Some(customizations.to_path_buf());
    };
    for item in items {
        let Ok(item) = item else {
            return Some(customizations.to_path_buf());
        };
        let name = item.file_name();
        if !TEXT_ONLY_ITEMS
            .iter()
            .any(|accepted| name.eq_ignore_ascii_case(accepted))
        {
            return Some(item.path());
        }
    }
    None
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
    use crate::agents::repository::tests::ProjectFolder;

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
        for file in [
            ".agents/hooks.json",
            "a/.agents/hooks.json",
            "a/b/.agents/mcp_config.json",
            ".agent/plugins",
            "_agents/plugins.json",
            "_agent/agents",
            ".agents/something_new",
            ".gemini/config.json",
        ] {
            let project = project();
            project.write(".agents/rules/one.md");
            project.write(file);

            assert_refused(&project, &file.replace('/', std::path::MAIN_SEPARATOR_STR));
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

        assert_refused(&project, ".agents");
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
