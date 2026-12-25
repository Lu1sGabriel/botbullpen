//! Which files on the disk belong to the project of a task.

use std::io;
use std::path::{Path, PathBuf};

/// The outermost folder with a repository that contains `folder`, or `folder` itself when there is none.
///
/// The path is canonical, so it can be compared with another canonical path.
///
/// A closer repository does not count: an agent could write a `.git` in the folder of the task, and the
/// rest of the project would look like it is outside. The cost is that a submodule, a worktree or a
/// project inside a personal folder that is a repository belongs to the outer one.
///
/// # Errors
///
/// When `folder` does not exist or cannot be read.
pub(super) fn repository_root(folder: &Path) -> io::Result<PathBuf> {
    let folder = folder.canonicalize()?;
    let root = project_folders(&folder).last();
    Ok(root.unwrap_or(&folder).to_path_buf())
}

/// `folder` and each folder above it, up to the outermost one with a repository. The path is used as it
/// is, without following links.
pub(super) fn project_folders(folder: &Path) -> impl Iterator<Item = &Path> {
    let levels = folder
        .ancestors()
        .zip(1..)
        .filter(|(ancestor, _)| has_repository(ancestor))
        .last()
        .map_or(1, |(_, level)| level);
    folder.ancestors().take(levels)
}

/// `.git` is a file in a worktree and in a submodule. An empty folder is not a repository for Git either.
fn has_repository(folder: &Path) -> bool {
    let git = folder.join(".git");
    git.is_file() || git.join("HEAD").is_file()
}

#[cfg(test)]
pub(super) mod tests {
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::{env, fs};

    use super::*;

    static NEXT_FOLDER: AtomicU32 = AtomicU32::new(0);

    /// A folder with files for one test, removed at the end of it.
    pub(crate) struct ProjectFolder {
        path: PathBuf,
    }

    impl ProjectFolder {
        pub(crate) fn new() -> Self {
            let number = NEXT_FOLDER.fetch_add(1, Ordering::Relaxed);
            let name = format!("botbullpen project ação {}-{number}", std::process::id());
            let path = env::temp_dir().join(name);
            // Left by a test that was killed and had the same process number.
            let _ = fs::remove_dir_all(&path);
            fs::create_dir(&path).expect("a new folder");
            Self {
                path: path.canonicalize().expect("the new folder"),
            }
        }

        pub(crate) fn path(&self, relative: &str) -> PathBuf {
            self.path.join(relative)
        }

        pub(crate) fn write(&self, relative: &str) {
            let file = self.path(relative);
            let folder = file.parent().expect("a parent");
            fs::create_dir_all(folder).expect("a new folder");
            fs::write(file, "").expect("a new file");
        }
    }

    /// Makes `link` another name of the folder `target`. On Windows it is a junction, which needs no
    /// special permission, as an agent would do.
    pub(crate) fn link_folder(link: &Path, target: &Path) {
        let without_prefix = |path: &Path| path.to_str().unwrap().replace(r"\\?\", "");
        let status = if cfg!(windows) {
            Command::new("cmd")
                .args(["/c", "mklink", "/J"])
                .args([without_prefix(link), without_prefix(target)])
                .stdout(Stdio::null())
                .status()
        } else {
            Command::new("ln").arg("-s").args([target, link]).status()
        };
        assert!(status.expect("a shell command").success());
    }

    impl Drop for ProjectFolder {
        fn drop(&mut self) {
            if let Err(error) = fs::remove_dir_all(&self.path) {
                eprintln!("could not remove {}: {error}", self.path.display());
            }
        }
    }

    /// An agent could write a `.git` in the folder of the task, so a closer one does not matter.
    #[test]
    fn finds_the_outermost_repository() {
        let project = ProjectFolder::new();
        project.write(".git/HEAD");
        project.write("a/b/file");
        project.write("worktree/.git");
        project.write("worktree/c/file");
        project.write("planted/.git/HEAD");

        for folder in ["", "a/b", "worktree", "worktree/c", "planted"] {
            let found = repository_root(&project.path(folder)).expect("a folder");
            assert_eq!(found, project.path, "{folder}");
        }
    }

    #[test]
    fn an_empty_git_folder_does_not_hide_the_repository() {
        let project = ProjectFolder::new();
        project.write(".git/HEAD");
        fs::create_dir_all(project.path("a/.git")).expect("a new folder");

        let found = repository_root(&project.path("a")).expect("a folder");

        assert_eq!(found, project.path);
    }

    #[test]
    fn a_folder_without_a_repository_is_its_own_root() {
        let project = ProjectFolder::new();
        project.write("a/file");

        let found = repository_root(&project.path("a")).expect("a folder");

        assert_eq!(found, project.path("a"));
        assert!(repository_root(&project.path("missing")).is_err());
    }
}
