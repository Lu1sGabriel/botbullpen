//! Which files on the disk belong to the project of a task.

use std::io;
use std::path::{Path, PathBuf};

/// The folder of the repository that contains `folder`, or `folder` itself when there is none.
///
/// The path is canonical, so it can be compared with another canonical path.
///
/// An empty `.git` does not count, because Git does not accept it either: an agent could write one in
/// a folder of the project to make the rest of the repository look like it is outside.
///
/// # Errors
///
/// When `folder` does not exist or cannot be read.
pub(super) fn repository_root(folder: &Path) -> io::Result<PathBuf> {
    let folder = folder.canonicalize()?;
    let root = folder.ancestors().find(|ancestor| has_repository(ancestor));
    Ok(root.unwrap_or(&folder).to_path_buf())
}

/// `.git` is a file in a worktree and in a submodule.
fn has_repository(folder: &Path) -> bool {
    let git = folder.join(".git");
    git.is_file() || git.join("HEAD").is_file()
}

#[cfg(test)]
pub(super) mod tests {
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

    impl Drop for ProjectFolder {
        fn drop(&mut self) {
            if let Err(error) = fs::remove_dir_all(&self.path) {
                eprintln!("could not remove {}: {error}", self.path.display());
            }
        }
    }

    #[test]
    fn finds_the_closest_repository() {
        let project = ProjectFolder::new();
        project.write(".git/HEAD");
        project.write("a/b/file");
        project.write("worktree/.git");
        project.write("worktree/c/file");

        for (folder, root) in [("", ""), ("a/b", ""), ("worktree/c", "worktree")] {
            let found = repository_root(&project.path(folder)).expect("a folder");
            assert_eq!(
                found,
                project.path(root).canonicalize().unwrap(),
                "{folder}"
            );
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
