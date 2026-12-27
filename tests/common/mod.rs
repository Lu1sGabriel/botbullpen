//! Temporary folders and Git repositories for the integration tests.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use std::{env, fs, io, process, thread};

/// Windows holds the file of a program, and the folder where it ran, for a moment after it ended.
const LONGEST_REMOVAL: Duration = Duration::from_secs(10);

static NEXT_FOLDER: AtomicU32 = AtomicU32::new(0);

/// A folder in the system temp directory, deleted when the test ends.
///
/// Its name has a space and accents, so every test also covers such paths.
pub struct TemporaryFolder {
    path: PathBuf,
}

impl TemporaryFolder {
    pub fn new() -> Self {
        let number = NEXT_FOLDER.fetch_add(1, Ordering::Relaxed);
        let name = format!("botbullpen test ação {}-{number}", process::id());
        let path = env::temp_dir().join(name);
        // Left by a test that was killed and had the same process number.
        let _ = fs::remove_dir_all(&path);
        fs::create_dir(&path).expect("the test folder should be new");
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TemporaryFolder {
    fn drop(&mut self) {
        let start = Instant::now();
        while let Err(error) = fs::remove_dir_all(&self.path) {
            if error.kind() == io::ErrorKind::NotFound {
                return;
            }
            if start.elapsed() > LONGEST_REMOVAL {
                // A panic here would hide the failure of the test itself.
                eprintln!("could not remove {}: {error}", self.path.display());
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
}

/// A Git repository that does not depend on the configuration of the machine.
pub struct TemporaryRepository {
    folder: TemporaryFolder,
}

impl TemporaryRepository {
    pub fn new() -> Self {
        let repository = Self {
            folder: TemporaryFolder::new(),
        };
        repository.git(&["init", "--quiet"]);
        repository.git(&["config", "user.name", "Test"]);
        repository.git(&["config", "user.email", "test@example.invalid"]);
        repository.git(&["config", "commit.gpgsign", "false"]);
        repository.git(&["config", "core.autocrlf", "false"]);
        repository
    }

    pub fn path(&self) -> &Path {
        self.folder.path()
    }

    pub fn write(&self, relative_path: &str, content: impl AsRef<[u8]>) {
        let path = self.path().join(relative_path);
        let parent = path.parent().expect("the file should have a parent");
        fs::create_dir_all(parent).expect("the parent folder should be created");
        fs::write(path, content).expect("the file should be written");
    }

    pub fn commit_everything(&self) {
        self.git(&["add", "--all", "--force"]);
        self.git(&["commit", "--quiet", "--message", "test"]);
    }

    pub fn commit_only(&self, relative_path: &str) {
        self.git(&["add", "--force", relative_path]);
        self.git(&["commit", "--quiet", "--message", "test"]);
    }

    /// Stores a tree whose attributes hide the content of text files, and returns its id.
    pub fn write_attributes_tree(&self) -> String {
        self.write("attributes-tree/.gitattributes", "*.txt -diff\n");
        self.git(&["add", "attributes-tree"]);
        self.git(&["write-tree", "--prefix=attributes-tree/"])
            .trim()
            .to_owned()
    }

    /// Runs git in the repository and returns what it printed.
    pub fn git(&self, arguments: &[&str]) -> String {
        let mut command = Command::new("git");
        for (name, _) in env::vars_os() {
            if name.to_string_lossy().starts_with("GIT_") {
                command.env_remove(name);
            }
        }
        let output = command
            .args(arguments)
            .current_dir(self.path())
            .output()
            .expect("git should start");
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "git {arguments:?}: {errors}");
        String::from_utf8_lossy(&output.stdout).into_owned()
    }
}
