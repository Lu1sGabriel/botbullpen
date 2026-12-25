//! A Git repository of this program, in the temporary folder, where the snapshots live.
//!
//! The repository of the user belongs to the project: a hostile folder or an agent can change its
//! settings, index, attributes, filters and objects, and a snapshot made there would show something
//! else. This one has no settings, attributes, filters or hooks, and each step gets a new one. Only the
//! packs with the files of a snapshot stay on disk between two steps. An agent can write there too, so
//! git calculates the name of each object again before a diff: a changed one is then missing.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use super::git_command::GitRunner;
use super::repository::{IGNORES_CASE, IgnoreLists, texts};
use super::{Snapshot, SnapshotError};

/// A larger file counts as a binary one, for this program and for the diff of git. No reviewer could
/// read it, and the program would need the memory for all of it.
pub(super) const LARGEST_TEXT_BYTES: u64 = 16 * 1024 * 1024;

pub(super) struct PrivateRepository<'a> {
    runner: &'a GitRunner<'a>,
    folder: PathBuf,
}

impl<'a> PrivateRepository<'a> {
    /// Writes an empty repository in the temporary folder of the runner.
    pub(super) fn create(
        runner: &'a GitRunner,
        object_format: &str,
    ) -> Result<Self, SnapshotError> {
        let folder = runner.temporary_file("repository");
        let settings = format!(
            "[core]\n\trepositoryformatversion = 1\n\tbare = false\n\
             [extensions]\n\tobjectFormat = {object_format}\n"
        );
        let create = || -> io::Result<()> {
            for sub_folder in ["objects/pack", "refs", "info"] {
                fs::create_dir_all(folder.join(sub_folder))?;
            }
            fs::write(folder.join("HEAD"), "ref: refs/heads/none\n")?;
            fs::write(folder.join("config"), &settings)?;
            fs::write(folder.join("empty"), "")
        };
        create().map_err(|error| SnapshotError::from_io("create a repository", &error))?;
        Ok(Self { runner, folder })
    }

    /// The same, with the files of these snapshots.
    pub(super) fn with_files_of(
        snapshots: [&Snapshot; 2],
        runner: &'a GitRunner,
    ) -> Result<Self, SnapshotError> {
        let repository = Self::create(runner, &snapshots[0].repository.object_format)?;
        for (number, pack) in snapshots
            .iter()
            .flat_map(|snapshot| &snapshot.packs)
            .enumerate()
        {
            let copy = repository
                .packs_folder()
                .join(format!("pack-{number}.pack"));
            // Some file systems have no hard links.
            fs::hard_link(pack, &copy)
                .or_else(|_| fs::copy(pack, &copy).map(drop))
                .map_err(|error| SnapshotError::from_io("read a snapshot", &error))?;
            // Reads the pack and calculates the name of each object.
            runner.run(repository.git().arg("index-pack").arg(copy))?;
        }
        Ok(repository)
    }

    fn packs_folder(&self) -> PathBuf {
        self.folder.join("objects/pack")
    }

    /// A git command in this repository, without any setting of the user or of the system.
    pub(super) fn git(&self) -> Command {
        let mut command = self.runner.git(&self.folder);
        command
            .env("GIT_DIR", &self.folder)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.folder.join("empty"))
            .env("GIT_ATTR_NOSYSTEM", "1")
            .args(["-c", "core.attributesFile="])
            .arg("-c")
            .arg(format!("core.bigFileThreshold={LARGEST_TEXT_BYTES}"));
        command
    }

    pub(super) fn use_ignore_lists(&self, lists: &IgnoreLists) -> Result<(), SnapshotError> {
        fs::write(self.folder.join("info/exclude"), &lists.repository)
            .and_then(|()| fs::write(self.folder.join("ignore"), &lists.global))
            .map_err(|error| SnapshotError::from_io("write the ignore lists", &error))
    }

    /// The ones that an ignore rule covers, also when they are tracked.
    pub(super) fn ignored_among(
        &self,
        paths: &[&str],
        work_tree: &Path,
    ) -> Result<HashSet<String>, SnapshotError> {
        if paths.is_empty() {
            return Ok(HashSet::new());
        }
        // A name that starts with `:` would be a pattern.
        let paths: Vec<String> = paths.iter().map(|path| format!("./{path}")).collect();
        let mut excludes_file = OsString::from("core.excludesFile=");
        excludes_file.push(self.folder.join("ignore"));
        let output = self.runner.run_that_may_find_nothing(
            self.git()
                .current_dir(work_tree)
                .env("GIT_WORK_TREE", work_tree)
                .arg("-c")
                .arg(excludes_file)
                .args(["-c", &format!("core.ignoreCase={IGNORES_CASE}")])
                .args(["check-ignore", "--no-index", "--stdin", "-z"])
                .stdin(self.runner.input_file(&paths)?),
        )?;
        Ok(texts(&output)
            .map(|path| path.trim_start_matches("./").to_owned())
            .collect())
    }

    /// Runs `git fast-import` with what `write` sends, and returns what it printed.
    pub(super) fn import(
        &self,
        write: impl FnOnce(&mut dyn Write) -> Result<(), SnapshotError>,
    ) -> Result<Vec<u8>, SnapshotError> {
        self.runner.run_with_input(
            self.git()
                // The files live for some minutes, so the time matters more than the room.
                .args(["-c", "core.compression=0"])
                // Always a pack, never a file for each object.
                .args(["-c", "fastimport.unpackLimit=0"])
                .args(["-c", "core.protectNTFS=false"])
                .args(["-c", "core.protectHFS=false"])
                // The search for similar contents takes longer than reading the files.
                .args(["fast-import", "--quiet", "--done", "--depth=0"]),
            write,
        )
    }

    /// The files with the objects that [`Self::import`] stored.
    pub(super) fn packs(&self) -> Result<Vec<PathBuf>, SnapshotError> {
        let list = || -> io::Result<Vec<PathBuf>> {
            let mut packs = Vec::new();
            for entry in fs::read_dir(self.packs_folder())? {
                let path = entry?.path();
                if path
                    .extension()
                    .is_some_and(|extension| extension == "pack")
                {
                    packs.push(path);
                }
            }
            Ok(packs)
        };
        list().map_err(|error| SnapshotError::from_io("list the stored files", &error))
    }

    /// The id that git gives to the content of the file, which is not stored.
    pub(super) fn id_of(&self, file: fs::File) -> Result<String, SnapshotError> {
        let id = self
            .runner
            .run(self.git().args(["hash-object", "--stdin"]).stdin(file))?;
        Ok(String::from_utf8_lossy(&id).trim().to_owned())
    }

    /// What Git LFS stores in the place of the file, or `None` when it is not installed. Here it has no
    /// settings, so it runs none of the extensions of a repository.
    pub(super) fn lfs_pointer(&self, file: fs::File) -> Result<Option<Vec<u8>>, SnapshotError> {
        match self
            .runner
            .run(self.git().args(["lfs", "clean"]).stdin(file))
        {
            Err(SnapshotError::GitFailed { .. }) => Ok(None),
            other => other.map(Some),
        }
    }
}
