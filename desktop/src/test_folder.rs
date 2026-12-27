//! A folder for one test, so that no test touches the data of the user.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use std::{env, fs, io, process, thread};

/// Windows holds the file of a program, and the folder where it ran, for a moment after it ended.
const LONGEST_REMOVAL: Duration = Duration::from_secs(10);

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

/// Makes `link` another name of the folder `target`, as an agent could. On Windows it is a junction, which needs no
/// special permission.
pub(crate) fn link_folder(link: &Path, target: &Path) {
    let mut command = if cfg!(windows) {
        let mut command = Command::new("cmd");
        command.args(["/c", "mklink", "/J"]).args([link, target]);
        command
    } else {
        let mut command = Command::new("ln");
        command.arg("-s").args([target, link]);
        command
    };
    let output = command.output().expect("a command of the system");
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{errors}");
}

impl Drop for TestFolder {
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
