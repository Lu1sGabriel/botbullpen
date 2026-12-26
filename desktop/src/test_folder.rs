//! A folder for one test, so that no test touches the data of the user.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::{env, fs, process};

static NEXT_FOLDER: AtomicU32 = AtomicU32::new(0);

/// A folder that no other test uses, deleted when this value is dropped.
pub(crate) struct TestFolder {
    path: PathBuf,
}

impl TestFolder {
    pub(crate) fn new() -> Self {
        let number = NEXT_FOLDER.fetch_add(1, Ordering::Relaxed);
        let name = format!("botbullpen desktop ação {}-{number}", process::id());
        let path = env::temp_dir().join(name);
        fs::create_dir_all(&path).expect("a new folder");
        Self { path }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TestFolder {
    fn drop(&mut self) {
        // What is left in the temp directory does not change the result of a test.
        let _ = fs::remove_dir_all(&self.path);
    }
}
