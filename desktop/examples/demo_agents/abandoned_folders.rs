//! Deletes the folders of the demonstrations that were ended by force, which could not do it themselves.

use std::collections::HashSet;
use std::fs::{self, DirEntry};
use std::path::{Path, PathBuf};
use std::process::{self, Command};

/// The name of each folder begins with it, and has then the number of the process.
pub const NAME_PREFIX: &str = "botbullpen demonstração ";
/// The end of the name of the folder with the settings.
pub const DATA_SUFFIX: &str = " dados";

/// Deletes in `temp`, and not in the folders inside of it, what is of a demonstration that surely ended: a real folder
/// whose whole name is one that [`DemoProject`](super::DemoProject) gives, and whose process does not exist anymore. In doubt
/// it stays there, as when another program got the same number. It starts `tasklist`, so on other systems nothing is
/// deleted.
pub fn delete_abandoned_folders(temp: &Path) {
    let Ok(entries) = fs::read_dir(temp) else {
        return;
    };
    let folders: Vec<(u32, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| owned_folder(&entry))
        .collect();
    // Asked after the folders are known: the owner of each one already existed, so one that is not here ended.
    let Some(running) = running_processes() else {
        return;
    };
    for (owner, folder) in folders {
        if !running.contains(&owner) {
            // It does not follow the links inside. What could not be deleted waits for the next demonstration.
            let _ = fs::remove_dir_all(folder);
        }
    }
}

/// The process of a folder of a demonstration, and its path.
fn owned_folder(entry: &DirEntry) -> Option<(u32, PathBuf)> {
    // A link, also a junction, is not a folder here: it could lead to any place.
    if !entry.file_type().ok()?.is_dir() {
        return None;
    }
    let owner = owner_in(entry.file_name().to_str()?)?;
    Some((owner, entry.path()))
}

/// The process in `botbullpen demonstração <process>-<time>-<number>`, with ` dados` at the end or not.
fn owner_in(name: &str) -> Option<u32> {
    let numbers = name.strip_prefix(NAME_PREFIX)?;
    let numbers = numbers.strip_suffix(DATA_SUFFIX).unwrap_or(numbers);
    let parts: Vec<&str> = numbers.split('-').collect();
    let is_number =
        |part: &&str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    match parts.as_slice() {
        [owner, _, _] if parts.iter().all(is_number) => owner.parse().ok(),
        _ => None,
    }
}

/// `None` when the list surely misses something, because this process is not in it.
///
/// Reference: <https://learn.microsoft.com/windows-server/administration/windows-commands/tasklist>.
fn running_processes() -> Option<HashSet<u32>> {
    if !cfg!(windows) {
        return None;
    }
    let output = Command::new("tasklist")
        .args(["/FO", "CSV", "/NH"])
        .output()
        .ok()?;
    let list = String::from_utf8_lossy(&output.stdout);
    // `"name","number",...`, and no name of a file has quotation marks.
    let number = |line: &str| line.split("\",\"").nth(1)?.parse().ok();
    let running: HashSet<u32> = list.lines().filter_map(number).collect();
    (output.status.success() && running.contains(&process::id())).then_some(running)
}
