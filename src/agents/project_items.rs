//! Looks at the files of a project that the program of an agent obeys.

use std::path::{Path, PathBuf};
use std::{fs, io};

use super::AgentError;
use super::repository::project_folders;

/// Checks the folder of the task and each parent, up to the outermost repository. When the folder is a link,
/// the parents of the link and of its target are checked.
///
/// # Errors
///
/// The first one of `check`, or [`AgentError::FolderNotFound`] when `folder` does not exist.
pub(super) fn check_each_level(
    folder: &Path,
    check: impl FnMut(&Path) -> Result<(), AgentError>,
) -> Result<(), AgentError> {
    let resolved = folder
        .canonicalize()
        .map_err(|_| AgentError::FolderNotFound)?;
    project_folders(&resolved)
        .chain(project_folders(folder))
        .try_for_each(check)
}

/// A folder that does not exist has no items.
pub(super) fn items_of(folder: &Path) -> Result<Vec<PathBuf>, AgentError> {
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

pub(super) fn unsafe_file(path: &Path) -> AgentError {
    AgentError::UnsafeProjectFile { path: shown(path) }
}

pub(super) fn is_missing<T>(result: &io::Result<T>) -> bool {
    matches!(result, Err(error) if error.kind() == io::ErrorKind::NotFound)
}

/// Without the prefix that Windows puts in a canonical path of a drive.
pub(super) fn shown(path: &Path) -> PathBuf {
    path.to_str()
        .and_then(|text| text.strip_prefix(r"\\?\"))
        .filter(|text| !text.starts_with("UNC"))
        .map_or_else(|| path.to_path_buf(), PathBuf::from)
}
