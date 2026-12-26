//! The files of a project that could change the permissions of Codex or make it run something.
//!
//! Version 0.180.0 loads the settings, the hooks, the rules and the MCP servers of `.codex/` only from a
//! project that the user marked as trusted. Nobody can tell here whether that happened, and an agent could
//! have written them, so a project that has any is refused.
//!
//! References: <https://learn.chatgpt.com/docs/config-file/config-advanced> and
//! <https://learn.chatgpt.com/docs/hooks>.

use std::path::Path;

use crate::agents::AgentError;
use crate::agents::project_items::{check_each_level, items_of, unsafe_file};

const SETTINGS_FOLDER: &str = ".codex";

/// Git, an editor or the system puts these in any folder, and Codex does not read them.
const COMMON_ITEMS: [&str; 5] = [
    "README.md",
    ".gitignore",
    ".gitkeep",
    ".DS_Store",
    "Thumbs.db",
];

/// Its plugins may bring hooks and MCP servers. The skills that may be beside it are text.
const PLUGINS_FOLDER: &str = ".agents/plugins";

/// Looks in the folder of the task and in each parent, up to the outermost repository. Codex stops at the
/// closest one, but an agent could write a `.git`.
///
/// `AGENTS.md` is text for the model, and is accepted.
///
/// # Errors
///
/// - [`AgentError::UnsafeProjectFile`] with the first file that is not accepted.
/// - [`AgentError::ProjectFolderNotReadable`] when nobody can tell what a folder has.
/// - [`AgentError::FolderNotFound`] when `folder` does not exist.
pub(super) fn check_project_files(folder: &Path) -> Result<(), AgentError> {
    check_each_level(folder, check_level)
}

fn check_level(folder: &Path) -> Result<(), AgentError> {
    let settings = items_of(&folder.join(SETTINGS_FOLDER))?;
    let plugins = items_of(&folder.join(PLUGINS_FOLDER))?;
    let is_common = |item: &Path| {
        let name = item.file_name().unwrap_or_default();
        COMMON_ITEMS
            .iter()
            .any(|common| name.eq_ignore_ascii_case(common))
    };
    match settings
        .iter()
        .chain(&plugins)
        .find(|item| !is_common(item))
    {
        Some(item) => Err(unsafe_file(item)),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::path::MAIN_SEPARATOR_STR;

    use super::*;
    use crate::agents::project_items::shown;
    use crate::agents::repository::tests::ProjectFolder;

    fn project() -> ProjectFolder {
        let project = ProjectFolder::new();
        project.write(".git/HEAD");
        project.write("a/b/file");
        project
    }

    #[test]
    fn a_project_with_only_text_is_accepted() {
        let project = project();
        for file in [
            "AGENTS.md",
            "a/AGENTS.override.md",
            ".agents/skills/x/SKILL.md",
            ".agents/hooks.json",
            ".codex/README.md",
            "a/.codex/.gitkeep",
            "config.toml",
        ] {
            project.write(file);
        }

        assert_eq!(check_project_files(&project.path("a/b")), Ok(()));
    }

    #[test]
    fn a_file_that_codex_could_obey_is_refused_at_any_level() {
        for file in [
            ".codex/config.toml",
            "a/.codex/hooks.json",
            "a/b/.codex/rules/one.rules",
            ".codex/something_new",
            ".agents/plugins/marketplace.json",
        ] {
            let project = project();
            project.write(file);

            let refused = file.strip_suffix("/one.rules").unwrap_or(file);
            let refused = refused.replace('/', MAIN_SEPARATOR_STR);
            let result = check_project_files(&project.path("a/b"));

            let Err(AgentError::UnsafeProjectFile { path }) = &result else {
                panic!("{file}: {result:?}");
            };
            let told = path.to_string_lossy().replace('/', MAIN_SEPARATOR_STR);
            assert!(told.ends_with(&refused), "{told}");
        }
    }

    #[test]
    fn a_repository_inside_the_project_does_not_hide_the_files_above_it() {
        let project = project();
        project.write("a/b/.git/HEAD");
        project.write(".codex/config.toml");

        assert!(matches!(
            check_project_files(&project.path("a/b")),
            Err(AgentError::UnsafeProjectFile { .. })
        ));
    }

    #[test]
    fn settings_that_cannot_be_read_are_refused() {
        let project = project();
        project.write(".codex");

        assert_eq!(
            check_project_files(&project.path("a/b")),
            Err(AgentError::ProjectFolderNotReadable {
                path: shown(&project.path(".codex")),
            })
        );
    }
}
