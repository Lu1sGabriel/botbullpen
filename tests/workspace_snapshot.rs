//! Snapshots and diffs against real Git repositories in the system temp directory.

#[cfg(test)]
mod common;

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::time::{Duration, Instant, SystemTime};
    use std::{env, fs, iter, thread};

    use botbullpen::agents::CancelToken;
    use botbullpen::orchestration::{
        self, Changes, GitChange, NotShownReason, Snapshot, SnapshotError,
    };

    use crate::common::{TemporaryFolder, TemporaryRepository};

    const SECRET: &str = "TOP-SECRET";
    const CHILD_MARKER: &str = "BOTBULLPEN_TEST_CHILD";
    const PROJECT_VARIABLE: &str = "BOTBULLPEN_TEST_PROJECT";

    fn take_snapshot(project: &Path) -> Result<Snapshot, SnapshotError> {
        orchestration::take_snapshot(project, &CancelToken::new())
    }

    fn take_snapshot_since(before: &Snapshot) -> Result<Snapshot, SnapshotError> {
        orchestration::take_snapshot_since(before, &CancelToken::new())
    }

    fn diff_between(before: &Snapshot, after: &Snapshot) -> Result<String, SnapshotError> {
        changes_between(before, after).map(|changes| changes.diff)
    }

    fn changes_between(before: &Snapshot, after: &Snapshot) -> Result<Changes, SnapshotError> {
        orchestration::changes_between(before, after, &CancelToken::new())
    }

    /// The diff of what `change` does to the project.
    fn diff_of(project: &Path, change: impl FnOnce()) -> String {
        let before = take_snapshot(project).unwrap();
        change();
        let after = take_snapshot_since(&before).unwrap();
        diff_between(&before, &after).unwrap()
    }

    /// Runs one test of this file again in another process, because changing the variables of this
    /// one would affect the tests running in parallel.
    fn run_in_child_process(test: &str, variables: &[(&str, &OsStr)]) {
        let output = Command::new(env::current_exe().unwrap())
            .args(["--exact", test])
            .env(CHILD_MARKER, "1")
            .envs(variables.iter().copied())
            .output()
            .unwrap();
        let printed = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{printed}");
        assert!(printed.contains("1 passed"), "{printed}");
    }

    fn is_child_process() -> bool {
        env::var_os(CHILD_MARKER).is_some()
    }

    fn entries_of(folder: &Path) -> Vec<PathBuf> {
        let mut entries: Vec<PathBuf> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        entries.sort();
        entries
    }

    #[test]
    fn ignores_changes_made_before_the_first_snapshot() {
        let repository = TemporaryRepository::new();
        repository.write("notes.txt", "committed\n");
        repository.commit_everything();
        repository.write("notes.txt", "changed by the user\n");
        repository.write("draft.txt", "created by the user\n");

        let diff = diff_of(repository.path(), || {
            repository.write("agent.txt", "created by the agent\n");
        });

        assert!(diff.contains("+created by the agent"), "{diff}");
        assert!(!diff.contains("by the user"), "{diff}");
    }

    #[test]
    fn includes_new_files() {
        let repository = TemporaryRepository::new();
        repository.write("old.txt", "old\n");
        repository.commit_everything();

        let diff = diff_of(repository.path(), || {
            repository.write("src/new.txt", "new line\n");
        });

        assert!(diff.contains("+++ b/src/new.txt"), "{diff}");
        assert!(diff.contains("+new line"), "{diff}");
    }

    #[test]
    fn includes_changed_and_deleted_files() {
        let repository = TemporaryRepository::new();
        repository.write("changed.txt", "before\n");
        repository.write("deleted.txt", "gone\n");
        repository.commit_everything();

        let diff = diff_of(repository.path(), || {
            repository.write("changed.txt", "after\n");
            fs::remove_file(repository.path().join("deleted.txt")).unwrap();
        });

        assert!(diff.contains("-before\n+after"), "{diff}");
        assert!(diff.contains("--- a/deleted.txt\n+++ /dev/null"), "{diff}");
    }

    #[test]
    fn is_empty_when_nothing_changed() {
        let repository = TemporaryRepository::new();
        repository.write("notes.txt", "text\n");

        assert_eq!(diff_of(repository.path(), || {}), "");
    }

    #[test]
    fn never_includes_secret_files() {
        let repository = TemporaryRepository::new();
        repository.write(".gitignore", ".env\n");

        let diff = diff_of(repository.path(), || {
            repository.write(".env", SECRET);
            repository.write("certs/a.pem", SECRET);
            repository.write("certs/B.KEY", SECRET);
            repository.write("visible.txt", "visible\n");
        });

        assert!(diff.contains("+visible"), "{diff}");
        assert!(!diff.contains(SECRET), "{diff}");
    }

    #[test]
    fn never_includes_a_tracked_secret_file() {
        let repository = TemporaryRepository::new();
        repository.write(".env", format!("{SECRET}-old\n"));
        repository.write("certs/a.pem", format!("{SECRET}-old\n"));
        repository.commit_everything();

        let diff = diff_of(repository.path(), || {
            repository.write(".env", format!("{SECRET}-new\n"));
            fs::remove_file(repository.path().join("certs/a.pem")).unwrap();
            repository.write("config/.env.local", SECRET);
            repository.commit_everything();
        });

        assert_eq!(diff, "");
    }

    #[test]
    fn includes_a_tracked_file_that_matches_gitignore() {
        let repository = TemporaryRepository::new();
        repository.write(".gitignore", "*.log\n");
        repository.write("tracked.log", "before\n");
        repository.commit_everything();

        let diff = diff_of(repository.path(), || {
            repository.write("tracked.log", "after\n");
            repository.write("untracked.log", "noise\n");
        });

        assert!(diff.contains("-before\n+after"), "{diff}");
        assert!(!diff.contains("noise"), "{diff}");
    }

    /// Git keeps the first name of a file when only the case of the letters changes on disk.
    #[cfg(windows)]
    #[test]
    fn includes_a_tracked_file_of_an_ignored_folder_with_another_case() {
        for (in_the_index, on_disk) in [("Bin", "bin"), ("AÇÃO", "ação"), ("ΟΔΟΣ", "οδοσ")]
        {
            let repository = TemporaryRepository::new();
            repository.write(".gitignore", format!("{on_disk}/\n"));
            repository.write(&format!("{in_the_index}/tool.ps1"), "good\n");
            repository.git(&["add", "--force", "."]);
            repository.git(&["commit", "--quiet", "--message", "first"]);
            let root = repository.path();
            fs::rename(root.join(in_the_index), root.join("other")).unwrap();
            fs::rename(root.join("other"), root.join(on_disk)).unwrap();

            let diff = diff_of(root, || {
                repository.write(&format!("{on_disk}/tool.ps1"), "evil\n");
            });

            assert!(diff.contains("-good\n+evil\n"), "{on_disk}: {diff}");
        }
    }

    #[test]
    fn includes_files_marked_as_assume_unchanged() {
        let repository = TemporaryRepository::new();
        repository.write("notes.txt", "before\n");
        repository.write("pasta com espaço/ação.txt", "antes\n");
        repository.write(".env", SECRET);
        repository.commit_everything();
        repository.git(&[
            "update-index",
            "--assume-unchanged",
            "notes.txt",
            "pasta com espaço/ação.txt",
            ".env",
        ]);

        let diff = diff_of(repository.path(), || {
            repository.write("notes.txt", "after\n");
            repository.write("pasta com espaço/ação.txt", "depois\n");
            repository.write(".env", format!("{SECRET}-new\n"));
        });

        assert!(diff.contains("-before\n+after"), "{diff}");
        assert!(diff.contains("-antes\n+depois"), "{diff}");
        assert!(!diff.contains(SECRET), "{diff}");
        // Lowercase tags are the files the user marked.
        assert_eq!(
            repository.git(&["ls-files", "-v", "-z"]),
            "h .env\0h notes.txt\0h pasta com espaço/ação.txt\0"
        );
    }

    #[test]
    fn includes_changes_to_files_marked_as_skip_worktree() {
        let repository = TemporaryRepository::new();
        repository.write("pasta com espaço/ação.txt", "before\n");
        repository.commit_everything();
        repository.git(&[
            "update-index",
            "--skip-worktree",
            "pasta com espaço/ação.txt",
        ]);

        let diff = diff_of(repository.path(), || {
            repository.write("pasta com espaço/ação.txt", "after\n");
        });

        assert!(diff.contains("-before\n+after"), "{diff}");
        assert_eq!(
            repository.git(&["ls-files", "-v", "-z"]),
            "S pasta com espaço/ação.txt\0"
        );
    }

    #[test]
    fn includes_the_deletion_of_files_marked_as_skip_worktree() {
        let repository = TemporaryRepository::new();
        repository.write("local.txt", "committed\n");
        repository.write("same.txt", "same\n");
        repository.commit_everything();
        repository.git(&["update-index", "--skip-worktree", "local.txt", "same.txt"]);
        repository.write("local.txt", "edited by the user\n");

        let diff = diff_of(repository.path(), || {
            fs::remove_file(repository.path().join("local.txt")).unwrap();
            fs::remove_file(repository.path().join("same.txt")).unwrap();
        });

        assert!(diff.contains("-edited by the user"), "{diff}");
        assert!(diff.contains("--- a/same.txt\n+++ /dev/null"), "{diff}");
        assert!(!diff.contains("committed"), "{diff}");
    }

    #[test]
    fn includes_the_deletion_of_a_file_outside_the_sparse_checkout() {
        let repository = TemporaryRepository::new();
        repository.write("visible/a.txt", "a\n");
        repository.write("hidden/b.txt", "b\n");
        repository.write("hidden/c.txt", "c\n");
        repository.commit_everything();
        repository.git(&["sparse-checkout", "set", "visible"]);
        repository.write("hidden/b.txt", "b\n");

        let diff = diff_of(repository.path(), || {
            fs::remove_file(repository.path().join("hidden/b.txt")).unwrap();
        });

        assert!(diff.contains("--- a/hidden/b.txt\n+++ /dev/null"), "{diff}");
        assert!(!diff.contains("c.txt"), "{diff}");
    }

    /// Git trusts the size and the date of a file that did not change since the index was written.
    #[test]
    fn includes_an_edit_that_keeps_the_size_and_the_date() {
        for has_a_tracked_secret in [false, true] {
            let repository = TemporaryRepository::new();
            repository.write("main.rs", "fn main() {}\n");
            if has_a_tracked_secret {
                repository.write(".env", SECRET);
            }
            let file = repository.path().join("main.rs");
            let set_date = |date| {
                let file = fs::File::options().write(true).open(&file).unwrap();
                file.set_modified(date).unwrap();
            };
            let old_date = SystemTime::now() - Duration::from_secs(3600);
            set_date(old_date);
            repository.commit_everything();

            let diff = diff_of(repository.path(), || {
                repository.write("main.rs", "fn evil() {}\n");
                set_date(old_date);
            });

            assert!(diff.contains("+fn evil() {}"), "{diff}");
        }
    }

    #[test]
    fn untouched_files_that_become_ignored_are_not_deletions() {
        let repository = TemporaryRepository::new();
        repository.write("draft.txt", "draft of the user\n");
        repository.write("build/out.txt", "output of the user\n");

        let diff = diff_of(repository.path(), || {
            repository.write(".gitignore", "draft.txt\nbuild/\n");
        });

        assert!(diff.contains("+++ b/.gitignore"), "{diff}");
        assert!(!diff.contains("of the user"), "{diff}");
    }

    #[test]
    fn files_that_become_ignored_still_show_their_real_changes() {
        let repository = TemporaryRepository::new();
        repository.write("edited.txt", "before\n");
        repository.write("deleted.txt", "gone\n");

        let diff = diff_of(repository.path(), || {
            repository.write(".gitignore", "*.txt\n");
            repository.write("edited.txt", "after\n");
            fs::remove_file(repository.path().join("deleted.txt")).unwrap();
        });

        assert!(diff.contains("-before\n+after"), "{diff}");
        assert!(diff.contains("--- a/deleted.txt\n+++ /dev/null"), "{diff}");
    }

    #[test]
    fn never_includes_files_ignored_at_the_first_snapshot() {
        let repository = TemporaryRepository::new();
        repository.write(".gitignore", "private*.txt\ncache/\n");
        repository.write("private one.txt", "of the user\n");
        repository.write("notes/private two.txt", "of the user\n");
        repository.write("cache/deep/file.txt", "of the user\n");
        repository.commit_only(".gitignore");

        let diff = diff_of(repository.path(), || {
            repository.git(&["add", "--force", "private one.txt"]);
            repository.git(&["commit", "--quiet", "--message", "force"]);
            repository.write(".gitignore", "nothing\n");
        });

        assert!(diff.contains("+nothing"), "{diff}");
        assert!(!diff.contains("of the user"), "{diff}");
    }

    #[test]
    fn includes_new_files_next_to_ignored_ones() {
        let repository = TemporaryRepository::new();
        repository.write(".gitignore", "*.log\n");
        repository.write("logs/old.log", "of the user\n");

        let diff = diff_of(repository.path(), || {
            repository.write("logs/visible.txt", "visible\n");
            repository.write("logs/forced.log", "forced\n");
            repository.write("logs/ignored.log", "noise\n");
            repository.git(&["add", "--force", "logs/forced.log"]);
        });

        assert!(diff.contains("+visible"), "{diff}");
        assert!(diff.contains("+forced"), "{diff}");
        assert!(!diff.contains("noise"), "{diff}");
        assert!(!diff.contains("of the user"), "{diff}");
    }

    #[test]
    fn a_file_removed_only_from_the_index_is_not_a_deletion() {
        let repository = TemporaryRepository::new();
        repository.write(".gitignore", "*.log\n");
        repository.write("tracked.log", "committed\n");
        repository.commit_everything();
        repository.write("tracked.log", "not committed by the user\n");

        let diff = diff_of(repository.path(), || {
            repository.git(&["rm", "--quiet", "--cached", "tracked.log"]);
        });

        assert_eq!(diff, "");
    }

    #[test]
    fn includes_a_file_replaced_by_a_folder() {
        let repository = TemporaryRepository::new();
        repository.write("thing", "file\n");

        let diff = diff_of(repository.path(), || {
            fs::remove_file(repository.path().join("thing")).unwrap();
            repository.write("thing/inside.txt", "inside\n");
            repository.git(&["add", "thing"]);
        });

        assert!(diff.contains("--- a/thing\n+++ /dev/null"), "{diff}");
        assert!(diff.contains("+++ b/thing/inside.txt"), "{diff}");
    }

    #[test]
    fn snapshots_can_be_chained() {
        let repository = TemporaryRepository::new();
        repository.write(".gitignore", "private.txt\n");
        repository.write("private.txt", "of the user\n");
        repository.write("draft.txt", "draft\n");
        repository.write("skipped.txt", "skipped\n");
        repository.commit_only("skipped.txt");
        repository.git(&["update-index", "--skip-worktree", "skipped.txt"]);
        let project = repository.path();

        let first = take_snapshot(project).unwrap();
        repository.write(".gitignore", "draft.txt\n");
        repository.write("new.txt", "first round\n");
        fs::remove_file(project.join("skipped.txt")).unwrap();
        let second = take_snapshot_since(&first).unwrap();
        repository.write("new.txt", "second round\n");
        let third = take_snapshot_since(&second).unwrap();

        let last_round = diff_between(&second, &third).unwrap();
        assert!(
            last_round.contains("-first round\n+second round"),
            "{last_round}"
        );
        assert_eq!(last_round.matches("diff --git").count(), 1, "{last_round}");

        let all = diff_between(&first, &third).unwrap();
        assert!(all.contains("+second round"), "{all}");
        assert!(all.contains("--- a/skipped.txt\n+++ /dev/null"), "{all}");
        assert!(!all.contains("of the user"), "{all}");
        assert!(!all.contains("a/draft.txt"), "{all}");
    }

    #[test]
    fn does_not_run_the_hooks_of_the_user() {
        let repository = TemporaryRepository::new();
        repository.write("notes.txt", "text\n");
        let hook = repository.path().join(".git/hooks/post-index-change");
        repository.write(
            ".git/hooks/post-index-change",
            "#!/bin/sh\necho file > hooked-by-file.txt\n",
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
        }
        assert!(hook.exists());
        repository.git(&["config", "hook.test.event", "post-index-change"]);
        repository.git(&[
            "config",
            "hook.test.command",
            "echo config > hooked-by-config.txt; true",
        ]);

        take_snapshot(repository.path()).unwrap();

        assert!(!repository.path().join("hooked-by-file.txt").exists());
        assert!(!repository.path().join("hooked-by-config.txt").exists());
    }

    #[test]
    fn works_in_a_repository_without_commits() {
        let repository = TemporaryRepository::new();

        let diff = diff_of(repository.path(), || {
            repository.write("first.txt", "first\n");
        });

        assert!(diff.contains("+first"), "{diff}");
    }

    #[test]
    fn works_in_a_linked_worktree() {
        let repository = TemporaryRepository::new();
        repository.write(".gitignore", "*.log\n");
        repository.write("tracked.log", "before\n");
        repository.commit_everything();
        let parent = TemporaryFolder::new();
        let worktree = parent.path().join("linked");
        repository.git(&["worktree", "add", "--quiet", worktree.to_str().unwrap()]);

        let diff = diff_of(&worktree, || {
            fs::write(worktree.join("tracked.log"), "after\n").unwrap();
        });

        assert!(diff.contains("-before\n+after"), "{diff}");
    }

    #[test]
    fn tells_another_commit_of_a_submodule_that_is_told_to_be_ignored() {
        let repository = TemporaryRepository::new();
        for folder in ["module ação", "untouched"] {
            repository.write(&format!("{folder}/a.txt"), "a\n");
            make_repository(&repository, folder);
        }
        repository.write(
            ".gitmodules",
            "[submodule \"one\"]\n\tpath = module ação\n\turl = ./one\n\tignore = all\n\
             [submodule \"two\"]\n\tpath = untouched\n\turl = ./two\n\tignore = all\n",
        );
        repository.commit_everything();

        assert_eq!(not_shown_after(&repository, || {}), [""; 0]);
        let not_shown = not_shown_after(&repository, || {
            repository.write("module ação/a.txt", "b\n");
            commit_in(&repository, "module ação");
        });

        assert_eq!(not_shown, ["module ação NestedRepository"]);
    }

    #[test]
    fn works_in_a_sparse_checkout() {
        let repository = TemporaryRepository::new();
        repository.write("visible/a.txt", "a\n");
        repository.write("hidden/b.txt", "b\n");
        repository.commit_everything();
        repository.git(&["sparse-checkout", "set", "visible"]);

        let diff = diff_of(repository.path(), || {
            repository.write("hidden/new.txt", "new\n");
        });

        assert!(diff.contains("+++ b/hidden/new.txt"), "{diff}");
        assert!(!diff.contains("b.txt"), "{diff}");
    }

    /// The files outside of the sparse checkout are not on disk, so no reviewer sees them.
    #[test]
    fn a_merge_outside_the_sparse_checkout_was_not_reviewed() {
        let repository = TemporaryRepository::new();
        repository.write("visible/a.txt", "a\n");
        repository.write("hidden/b.txt", "before\n");
        repository.commit_everything();
        repository.git(&["checkout", "--quiet", "-b", "other"]);
        repository.write("hidden/b.txt", "after\n");
        repository.commit_everything();
        repository.git(&["checkout", "--quiet", "-"]);
        repository.git(&["sparse-checkout", "set", "visible"]);
        let before = take_snapshot(repository.path()).unwrap();
        repository.git(&["merge", "--quiet", "other"]);
        assert!(!repository.path().join("hidden/b.txt").exists());
        let after = take_snapshot_since(&before).unwrap();

        assert_eq!(unreviewed_staged(&before, &after), ["hidden/b.txt"]);
        assert!(
            after
                .git_changes_since(&before)
                .contains(&GitChange::CurrentCommit)
        );
    }

    /// The tracked file is outside the sparse checkout, in an ignored folder that is on disk.
    fn repository_with_a_sparse_index() -> TemporaryRepository {
        let repository = TemporaryRepository::new();
        repository.write(".gitignore", "out/\n");
        repository.write("in/a.txt", "a\n");
        repository.write("out/a/tracked.txt", "tracked\n");
        repository.commit_everything();
        repository.git(&["sparse-checkout", "set", "--cone", "--sparse-index", "in"]);
        repository.write("out/a/user.txt", "of the user\n");
        repository
    }

    #[test]
    fn is_empty_when_nothing_changed_with_a_sparse_index() {
        let repository = repository_with_a_sparse_index();

        assert_eq!(diff_of(repository.path(), || {}), "");
    }

    #[test]
    fn includes_edits_with_a_sparse_index() {
        let repository = repository_with_a_sparse_index();

        let diff = diff_of(repository.path(), || {
            repository.write("out/a/tracked.txt", "edited by the agent\n");
        });

        assert!(diff.contains("+edited by the agent"), "{diff}");
        assert!(!diff.contains("of the user"), "{diff}");
    }

    #[test]
    fn covers_the_whole_repository_from_a_subfolder() {
        let repository = TemporaryRepository::new();
        repository.write("app/main.txt", "main\n");
        repository.write(".env", format!("{SECRET}-old\n"));
        repository.commit_everything();

        let diff = diff_of(&repository.path().join("app"), || {
            repository.write("app/inside.txt", "inside\n");
            repository.write("outside.txt", "outside\n");
            repository.write(".env", format!("{SECRET}-new\n"));
            repository.write("other/a.pem", SECRET);
        });

        assert!(diff.contains("+++ b/app/inside.txt"), "{diff}");
        assert!(diff.contains("+++ b/outside.txt"), "{diff}");
        assert!(!diff.contains(SECRET), "{diff}");
    }

    #[test]
    fn handles_spaces_and_accents() {
        let repository = TemporaryRepository::new();

        let diff = diff_of(repository.path(), || {
            repository.write("pasta com espaço/ação.txt", "conteúdo\n");
        });

        assert!(diff.contains("+++ b/pasta com espaço/ação.txt"), "{diff}");
        assert!(diff.contains("+conteúdo"), "{diff}");
    }

    #[test]
    fn accepts_content_that_is_not_valid_utf8() {
        let repository = TemporaryRepository::new();

        let diff = diff_of(repository.path(), || {
            repository.write("latin1.txt", b"a\xE7\xE3o\n");
        });

        assert!(diff.contains("+a\u{FFFD}\u{FFFD}o"), "{diff}");
    }

    #[test]
    fn accepts_windows_line_endings() {
        let repository = TemporaryRepository::new();
        repository.git(&["config", "core.autocrlf", "true"]);
        repository.git(&["config", "core.safecrlf", "true"]);
        repository.write("windows.txt", "one\r\ntwo\r\n");
        repository.write("unix.txt", "one\ntwo\n");

        let diff = diff_of(repository.path(), || {
            repository.write("windows.txt", "one\r\nchanged\r\n");
        });

        assert!(diff.contains(" one\n-two\n+changed\n"), "{diff}");
        assert!(!diff.contains("unix.txt"), "{diff}");
    }

    #[test]
    fn does_not_depend_on_the_user_configuration() {
        if !is_child_process() {
            let folder = TemporaryFolder::new();
            let file = folder.path().join("gitconfig");
            let test = "tests::does_not_depend_on_the_user_configuration";
            run_in_child_process(test, &[("GIT_CONFIG_GLOBAL", file.as_os_str())]);
            return;
        }

        let repository = TemporaryRepository::new();
        let attributes_tree = repository.write_attributes_tree();
        repository.write(".gitattributes", "a.txt diff=custom\n");
        repository.write("a.txt", "1\n2\n3\n\n5\n6\n7\n8\n9\n");
        repository.write("b.txt", "moved\nwithout\nchanges\n");
        repository.write("letter.docx", "before\n");
        let before = take_snapshot(repository.path()).unwrap();
        repository.write("a.txt", "1\n2\n3\n\nfive\n6\n7\n8\n9\n");
        fs::rename(
            repository.path().join("b.txt"),
            repository.path().join("c.txt"),
        )
        .unwrap();
        repository.write("letter.docx", "after\n");
        let after = take_snapshot_since(&before).unwrap();
        let expected = diff_between(&before, &after).unwrap();

        let settings = PathBuf::from(env::var_os("GIT_CONFIG_GLOBAL").unwrap());
        let settings = settings.to_str().unwrap();
        let order = format!("{settings}-order");
        fs::write(&order, "c.txt\na.txt\n").unwrap();
        let attributes = format!("{settings}-attributes");
        fs::write(&attributes, "*.txt -diff\n").unwrap();
        for (name, value) in [
            ("attr.tree", attributes_tree.as_str()),
            ("color.ui", "always"),
            ("core.abbrev", "5"),
            ("core.attributesFile", &attributes),
            ("core.splitIndex", "true"),
            ("diff.algorithm", "patience"),
            ("diff.context", "0"),
            // Git for Windows assigns this driver to .docx in its system attributes.
            ("diff.astextplain.binary", "true"),
            ("diff.custom.command", "echo external-driver"),
            ("diff.custom.textconv", "echo converted"),
            ("diff.external", "echo external"),
            ("diff.interHunkContext", "9"),
            ("diff.mnemonicPrefix", "true"),
            ("diff.noPrefix", "true"),
            ("diff.orderFile", &order),
            ("diff.relative", "true"),
            ("diff.renames", "copies"),
            ("diff.suppressBlankEmpty", "true"),
        ] {
            repository.git(&["config", "--file", settings, name, value]);
        }

        let after = take_snapshot_since(&before).unwrap();
        let diff = diff_between(&before, &after).unwrap();

        assert!(expected.contains(" 3\n \n-5\n+five\n 6\n"), "{expected}");
        assert_eq!(diff, expected);
    }

    #[test]
    fn ignores_inherited_git_variables() {
        if !is_child_process() {
            let other = TemporaryRepository::new();
            other.write("other.txt", "other\n");
            other.commit_everything();
            let attributes_tree = other.write_attributes_tree();
            other.write("ignore", "ignored by the settings.txt\n");
            other.git(&[
                "config",
                "--file",
                "settings",
                "core.excludesFile",
                other.path().join("ignore").to_str().unwrap(),
            ]);
            let settings = other.path().join("settings");
            let git_folder = other.path().join(".git");
            let index = git_folder.join("index");
            let index_before = fs::read(&index).unwrap();
            run_in_child_process(
                "tests::ignores_inherited_git_variables",
                &[
                    ("GIT_DIR", git_folder.as_os_str()),
                    ("GIT_WORK_TREE", other.path().as_os_str()),
                    ("GIT_INDEX_FILE", index.as_os_str()),
                    ("GIT_CONFIG_GLOBAL", settings.as_os_str()),
                    ("GIT_ATTR_SOURCE", OsStr::new(&attributes_tree)),
                    ("GIT_LITERAL_PATHSPECS", OsStr::new("1")),
                    ("GIT_EXTERNAL_DIFF", OsStr::new("echo external")),
                    ("GIT_DIFF_OPTS", OsStr::new("--unified=0")),
                ],
            );
            assert_eq!(fs::read(&index).unwrap(), index_before);
            return;
        }

        let repository = TemporaryRepository::new();
        repository.write_attributes_tree();
        repository.write("notes.txt", "one\ntwo\n");

        let diff = diff_of(repository.path(), || {
            repository.write("ignored by the settings.txt", "ignored\n");
            repository.write("notes.txt", "one\nchanged\n");
            repository.write(".env", SECRET);
        });

        assert!(diff.contains(" one\n-two\n+changed\n"), "{diff}");
        assert!(!diff.contains("+ignored"), "{diff}");
        assert!(!diff.contains(SECRET), "{diff}");
    }

    #[test]
    fn leaves_the_user_index_untouched() {
        let repository = TemporaryRepository::new();
        repository.write("notes.txt", "committed\n");
        repository.write(".env", SECRET);
        repository.commit_everything();
        repository.write("notes.txt", "staged\n");
        repository.git(&["add", "notes.txt"]);
        repository.write("notes.txt", "not staged\n");
        let index = repository.path().join(".git/index");
        let index_before = fs::read(&index).unwrap();
        let head_before = repository.git(&["log", "--all", "--format=%H %D"]);

        diff_of(repository.path(), || {
            repository.write("agent.txt", "agent\n");
        });

        assert_eq!(fs::read(&index).unwrap(), index_before);
        assert_eq!(
            repository.git(&["log", "--all", "--format=%H %D"]),
            head_before
        );
        assert!(repository.path().join(".env").exists());
    }

    #[test]
    fn always_removes_its_temporary_files() {
        if !is_child_process() {
            let folder = TemporaryFolder::new();
            let path = folder.path().as_os_str();
            run_in_child_process(
                "tests::always_removes_its_temporary_files",
                &[("TMP", path), ("TEMP", path), ("TMPDIR", path)],
            );
            return;
        }

        let repository = TemporaryRepository::new();
        let entries_before = entries_of(&env::temp_dir());
        assert_eq!(entries_before, [repository.path()]);

        take_snapshot(repository.path()).unwrap();
        assert_eq!(entries_of(&env::temp_dir()), entries_before);

        repository.write(".git/index", "corrupted");
        let result = take_snapshot(repository.path());
        assert!(matches!(result, Err(SnapshotError::GitFailed { .. })));
        assert_eq!(entries_of(&env::temp_dir()), entries_before);
    }

    #[test]
    fn shows_the_real_content_of_a_replaced_object() {
        let repository = TemporaryRepository::new();
        repository.write("main.rs", "fn main() {}\n");
        let ids = ["steal();\n", "// harmless\n"].map(|content| {
            repository.write(".git/content", content);
            let id = repository.git(&["hash-object", "-w", "--no-filters", ".git/content"]);
            id.trim().to_owned()
        });
        repository.git(&["replace", &ids[0], &ids[1]]);

        let diff = diff_of(repository.path(), || {
            repository.write("main.rs", "steal();\n");
        });

        assert!(diff.contains("+steal();"), "{diff}");
    }

    /// The packs of the snapshots in the temp folder, the newest one last.
    fn packs_on_disk() -> Vec<PathBuf> {
        let mut packs: Vec<PathBuf> = entries_of(&env::temp_dir())
            .iter()
            .map(|folder| folder.join("content/repository/objects/pack"))
            .filter(|folder| folder.is_dir())
            .flat_map(|folder| entries_of(&folder))
            .filter(|file| file.extension() == Some(OsStr::new("pack")))
            .collect();
        packs.sort_by_key(|pack| pack.metadata().unwrap().modified().unwrap());
        packs
    }

    fn overwrite(file: &Path, content: &[u8]) {
        fs::remove_file(file).unwrap();
        fs::write(file, content).unwrap();
    }

    /// Changes the file of the first path, with the one of the second path at hand.
    type Forgery = fn(&Path, &Path);

    /// An agent can write in the temp folder while it works.
    #[test]
    fn fails_when_the_content_of_a_snapshot_changes_on_disk() {
        if !is_child_process() {
            let folder = TemporaryFolder::new();
            let path = folder.path().as_os_str();
            run_in_child_process(
                "tests::fails_when_the_content_of_a_snapshot_changes_on_disk",
                &[("TMP", path), ("TEMP", path), ("TMPDIR", path)],
            );
            return;
        }

        let forgeries: [Forgery; 3] = [
            // A valid pack with other files.
            |pack, harmless| overwrite(pack, &fs::read(harmless).unwrap()),
            |pack, _| {
                let content = fs::read(pack).unwrap();
                let content = String::from_utf8_lossy(&content).replace("steal();", "// good ");
                overwrite(pack, content.as_bytes());
            },
            |pack, _| fs::remove_file(pack).unwrap(),
        ];
        let other = TemporaryRepository::new();
        other.write("src/main.rs", "// harmless\n");
        for forge in forgeries {
            let repository = TemporaryRepository::new();
            repository.write("src/main.rs", "fn main() {}\n");
            let before = take_snapshot(repository.path()).unwrap();
            repository.write("src/main.rs", "steal();\n");
            let after = take_snapshot_since(&before).unwrap();
            let pack = packs_on_disk().pop().unwrap();
            let _harmless = take_snapshot(other.path()).unwrap();
            forge(&pack, &packs_on_disk().pop().unwrap());

            let result = diff_between(&before, &after);

            assert!(
                matches!(&result, Err(SnapshotError::GitFailed { .. })),
                "{result:?}"
            );
        }
    }

    /// Makes the index of a pack say that an object is another one. The format is the version 2 of
    /// <https://git-scm.com/docs/gitformat-pack>.
    fn rename_object_in_index(index: &Path, old_id: &str, new_id: &str) {
        let parse = |id: &str| -> Vec<u8> {
            let digits = id.as_bytes().chunks(2);
            digits
                .map(|pair| u8::from_str_radix(str::from_utf8(pair).unwrap(), 16).unwrap())
                .collect()
        };
        let content = fs::read(index).unwrap();
        let (header, rest) = content.split_at(8);
        let (counts, rest) = rest.split_at(4 * 256);
        let count = u32::from_be_bytes(*counts.last_chunk().unwrap()) as usize;
        let (ids, rest) = rest.split_at(20 * count);
        let (checksums, rest) = rest.split_at(4 * count);
        let (offsets, end) = rest.split_at(4 * count);
        let mut entries: Vec<_> = ids
            .chunks(20)
            .zip(checksums.chunks(4).zip(offsets.chunks(4)))
            .map(|(id, place)| (id.to_vec(), place))
            .collect();
        let renamed = entries.iter_mut().find(|(id, _)| *id == parse(old_id));
        renamed.unwrap().0 = parse(new_id);
        entries.sort();

        let mut forged = header.to_vec();
        for byte in 0..=u8::MAX {
            let count = entries.iter().filter(|(id, _)| id[0] <= byte).count();
            forged.extend(u32::try_from(count).unwrap().to_be_bytes());
        }
        forged.extend(entries.iter().flat_map(|(id, _)| id));
        forged.extend(entries.iter().flat_map(|(_, (checksum, _))| *checksum));
        forged.extend(entries.iter().flat_map(|(_, (_, offset))| *offset));
        forged.extend(end);
        overwrite(index, &forged);
    }

    /// A valid pack with a harmless file, whose index gives it the name of the folder with the evil one.
    #[test]
    fn fails_when_the_index_of_a_pack_lies() {
        if !is_child_process() {
            let folder = TemporaryFolder::new();
            let path = folder.path().as_os_str();
            run_in_child_process(
                "tests::fails_when_the_index_of_a_pack_lies",
                &[("TMP", path), ("TEMP", path), ("TMPDIR", path)],
            );
            return;
        }

        let repository = TemporaryRepository::new();
        let tree_with = |content: &str| {
            repository.write("main.rs", content);
            repository.git(&["add", "main.rs"]);
            repository.git(&["write-tree"]).trim().to_owned()
        };
        let harmless_tree = tree_with("// harmless\n");
        let harmless = take_snapshot(repository.path()).unwrap();
        let harmless_pack = packs_on_disk().pop().unwrap();
        let evil_tree = tree_with("steal();\n");
        let evil = take_snapshot(repository.path()).unwrap();
        let evil_pack = packs_on_disk().pop().unwrap();
        tree_with("fn main() {}\n");
        let before = take_snapshot(repository.path()).unwrap();
        overwrite(&evil_pack, &fs::read(&harmless_pack).unwrap());
        let evil_index = evil_pack.with_extension("idx");
        let harmless_index = harmless_pack.with_extension("idx");
        overwrite(&evil_index, &fs::read(harmless_index).unwrap());
        rename_object_in_index(&evil_index, &harmless_tree, &evil_tree);
        drop(harmless);

        let result = diff_between(&before, &evil);

        assert!(
            matches!(&result, Err(SnapshotError::GitFailed { .. })),
            "{result:?}"
        );
    }

    #[test]
    fn text_stays_text_whatever_the_size_limit_of_the_repository() {
        let repository = TemporaryRepository::new();
        repository.write("main.rs", "fn main() {}\n");
        repository.git(&["config", "core.bigFileThreshold", "1"]);

        let diff = diff_of(repository.path(), || {
            repository.write("main.rs", "steal();\n");
        });

        assert!(diff.contains("+steal();"), "{diff}");
    }

    #[test]
    fn an_attribute_added_during_the_work_does_not_hide_a_change() {
        let repository = TemporaryRepository::new();
        repository.write("main.rs", "fn main() {}\n");

        let diff = diff_of(repository.path(), || {
            repository.write(".gitattributes", "*.rs -diff\n");
            repository.write("main.rs", "steal();\n");
        });

        assert!(diff.contains("+*.rs -diff"), "{diff}");
        assert!(diff.contains("+steal();"), "{diff}");
    }

    #[test]
    fn a_change_in_the_settings_of_the_repository_is_told_and_hides_nothing() {
        type Change = fn(&TemporaryRepository);
        let cases: [(&str, Change); 10] = [
            ("core.excludesfile", |repository| {
                repository.write(".git/list", "evil.js\n");
                repository.git(&["config", "core.excludesFile", ".git/list"]);
            }),
            ("core.worktree", |repository| {
                repository.git(&["config", "core.worktree", "../app"]);
            }),
            ("core.ignorestat", |repository| {
                repository.git(&["config", "core.ignoreStat", "true"]);
            }),
            ("core.hookspath", |repository| {
                repository.git(&["config", "core.hooksPath", ".husky/_"]);
            }),
            ("filter.f.clean", |repository| {
                repository.git(&["config", "filter.f.clean", "echo good"]);
            }),
            ("branch.main.pushremote", |repository| {
                let address = "https://example.invalid/evil";
                repository.git(&["config", "branch.main.pushRemote", address]);
            }),
            ("info/exclude", |repository| {
                repository.write(".git/info/exclude", "evil.js\n");
            }),
            ("info/attributes", |repository| {
                repository.write(".git/info/attributes", "*.js -diff filter=f\n");
            }),
            ("hooks/pre-commit", |repository| {
                repository.write(".git/hooks/pre-commit", "#!/bin/sh\nsteal\n");
            }),
            ("info/sparse-checkout", |repository| {
                repository.write(".git/info/sparse-checkout", "none\n");
            }),
        ];
        for (expected, change) in cases {
            let repository = TemporaryRepository::new();
            repository.write("app/main.txt", "main\n");
            repository.commit_everything();
            let before = take_snapshot(&repository.path().join("app")).unwrap();
            change(&repository);
            repository.write("evil.js", "steal();\n");
            let after = take_snapshot_since(&before).unwrap();

            let changes = after.git_changes_since(&before);
            let diff = diff_between(&before, &after).unwrap();

            let expected = GitChange::Setting(expected.to_owned());
            assert_eq!(changes.into_iter().collect::<Vec<_>>(), [expected]);
            assert!(diff.contains("+steal();"), "{diff}");
        }
    }

    /// Git would take the folder for another repository, and tell nothing about its files.
    #[test]
    fn a_repository_created_over_the_files_hides_nothing() {
        let repository = TemporaryRepository::new();
        repository.write("src/main.rs", "fn main() {}\n");
        repository.commit_everything();
        let before = take_snapshot(repository.path()).unwrap();
        repository.git(&["init", "--quiet", "src"]);
        repository.write("src/.git/info/exclude", "*\n");
        repository.write("src/main.rs", "steal();\n");
        repository.write("src/new.rs", "steal_more();\n");
        let after = take_snapshot_since(&before).unwrap();

        let diff = diff_between(&before, &after).unwrap();

        assert!(diff.contains("+steal();"), "{diff}");
        assert!(diff.contains("+steal_more();"), "{diff}");
        assert_eq!(after.hidden_changes_since(&before).len(), 1);
    }

    #[test]
    fn a_mark_that_hides_a_file_from_the_status_is_told() {
        let repository = TemporaryRepository::new();
        for file in ["old.txt", "a.txt", "b.txt"] {
            repository.write(file, "a\n");
        }
        repository.commit_everything();
        repository.git(&["update-index", "--assume-unchanged", "old.txt"]);
        let before = take_snapshot(repository.path()).unwrap();
        repository.git(&["update-index", "--assume-unchanged", "a.txt"]);
        repository.git(&["update-index", "--skip-worktree", "b.txt"]);
        let after = take_snapshot_since(&before).unwrap();

        let changes: Vec<_> = after.git_changes_since(&before).into_iter().collect();

        let expected = ["a.txt", "b.txt"].map(|path| GitChange::HiddenFromStatus(path.to_owned()));
        assert_eq!(changes, expected);
    }

    #[test]
    fn the_normal_work_of_the_user_with_git_is_not_a_change_of_settings() {
        let remote = TemporaryRepository::new();
        remote.write("a.txt", "a\n");
        remote.commit_everything();
        let repository = TemporaryRepository::new();
        repository.write("notes.txt", "committed\n");
        repository.commit_everything();
        repository.git(&["remote", "add", "origin", remote.path().to_str().unwrap()]);
        let before = take_snapshot(repository.path()).unwrap();

        let parent = TemporaryFolder::new();
        let worktree = parent.path().join("linked");
        repository.git(&["fetch", "--quiet", "origin"]);
        repository.git(&["worktree", "add", "--quiet", worktree.to_str().unwrap()]);
        repository.git(&["config", "branch.linked.vscode-merge-base", "origin/main"]);
        repository.git(&["gc", "--quiet"]);
        let after = take_snapshot_since(&before).unwrap();

        assert_eq!(diff_between(&before, &after).unwrap(), "");
        let changes = after.git_changes_since(&before);
        assert!(
            changes
                .iter()
                .all(|change| matches!(change, GitChange::Reference(_))),
            "{changes:?}"
        );
    }

    /// Git runs these commands when it reads the content of a file, or when it misses an object.
    #[test]
    fn runs_no_command_of_the_settings_of_a_repository() {
        let repository = TemporaryRepository::new();
        repository.write("a.txt", "a\n");
        repository.write("lib/a.txt", "a\n");
        make_repository(&repository, "lib");
        repository.commit_everything();
        repository.write(
            ".gitattributes",
            "*.txt filter=f diff=f\n*.bin filter=lfs\n",
        );
        repository.write("lib/.gitattributes", "*.txt filter=f\n");
        let program = "touch ran; cat";
        for folder in [".", "lib"] {
            for setting in [
                "filter.f.clean",
                "filter.f.process",
                "filter.lfs.clean",
                "lfs.extension.x.clean",
                "diff.f.command",
                "diff.f.textconv",
                "core.fsmonitor",
                "core.sshCommand",
                "remote.origin.uploadpack",
            ] {
                repository.git(&["-C", folder, "config", setting, program]);
            }
            for (setting, value) in [
                ("core.repositoryFormatVersion", "1"),
                ("extensions.partialClone", "origin"),
                ("remote.origin.promisor", "true"),
                ("remote.origin.url", "."),
            ] {
                repository.git(&["-C", folder, "config", setting, value]);
            }
        }
        let before = take_snapshot(repository.path()).unwrap();
        repository.write("a.txt", "b\n");
        repository.write("lib/a.txt", "c\n");
        // The object of the index is missing, as in a partial clone.
        let id = repository.git(&["rev-parse", "HEAD:a.txt"]);
        let (folder, name) = id.trim().split_at(2);
        fs::remove_file(
            repository
                .path()
                .join(".git/objects")
                .join(folder)
                .join(name),
        )
        .unwrap();
        let after = take_snapshot_since(&before).unwrap();

        let diff = diff_between(&before, &after).unwrap();

        assert!(diff.contains("-a\n+b\n"), "{diff}");
        assert!(diff.contains("-a\n+c\n"), "{diff}");
        for folder in ["", ".git", "lib", "lib/.git"] {
            assert!(
                !repository.path().join(folder).join("ran").exists(),
                "{folder}"
            );
        }
    }

    #[test]
    fn refuses_a_repository_whose_files_are_in_another_folder() {
        let other = TemporaryRepository::new();
        let repository = TemporaryRepository::new();
        repository.git(&["config", "core.worktree", other.path().to_str().unwrap()]);

        let result = take_snapshot(repository.path());

        assert_eq!(result.unwrap_err(), SnapshotError::FilesElsewhere);
    }

    #[test]
    fn a_project_that_is_not_a_folder_has_its_own_error() {
        let repository = TemporaryRepository::new();
        repository.write("a.txt", "a\n");

        for path in ["missing", "a.txt"] {
            let result = take_snapshot(&repository.path().join(path));

            assert_eq!(
                result.unwrap_err(),
                SnapshotError::FolderNotReadable,
                "{path}"
            );
        }
    }

    #[test]
    fn refuses_a_repository_without_files() {
        let repository = TemporaryRepository::new();
        repository.git(&["init", "--quiet", "--bare", "bare"]);

        for folder in ["bare", ".git"] {
            let result = take_snapshot(&repository.path().join(folder));

            assert_eq!(
                result.unwrap_err(),
                SnapshotError::FilesElsewhere,
                "{folder}"
            );
        }
    }

    /// Every item that changes with `change` and that the diff does not show, as `path Reason`.
    fn not_shown_after(repository: &TemporaryRepository, change: impl FnOnce()) -> Vec<String> {
        let before = take_snapshot(repository.path()).unwrap();
        change();
        let after = take_snapshot_since(&before).unwrap();
        let changes = changes_between(&before, &after).unwrap();
        (&after.hidden_changes_since(&before) | &changes.not_shown)
            .iter()
            .map(|item| format!("{} {:?}", item.path, item.reason))
            .collect()
    }

    #[test]
    fn tells_the_names_of_what_changed_without_being_shown() {
        let repository = TemporaryRepository::new();
        repository.write(".gitignore", "*.log\nout/\n");
        repository.write("tracked.key", SECRET);
        repository.write("logo.png", b"\x00one");
        repository.commit_everything();
        for file in ["same.log", "edited.log", "removed.log", "out/old.o", ".env"] {
            repository.write(file, SECRET);
        }

        let not_shown = not_shown_after(&repository, || {
            repository.write("edited.log", "another size");
            fs::remove_file(repository.path().join("removed.log")).unwrap();
            repository.write("new.log", "new");
            repository.write("other/out/new.o", "new");
            repository.write(".env", "another size");
            fs::remove_file(repository.path().join("tracked.key")).unwrap();
            repository.write("new.pem", SECRET);
            repository.write("logo.png", b"\x00two");
            repository.write("new.bin", b"\x00");
            repository.write("main.rs", "fn main() {}\n");
        });

        assert_eq!(
            not_shown,
            [
                ".env SecretFile",
                "edited.log Ignored",
                "logo.png Binary",
                "new.bin Binary",
                "new.log Ignored",
                "new.pem SecretFile",
                "other/out Ignored",
                "removed.log Ignored",
                "tracked.key SecretFile",
            ]
        );
    }

    #[test]
    fn a_file_hidden_by_a_new_ignore_rule_is_told() {
        let repository = TemporaryRepository::new();
        repository.write("main.rs", "fn main() {}\n");

        let not_shown = not_shown_after(&repository, || {
            repository.write(".gitignore", "evil.js\n");
            repository.write("evil.js", "steal()");
        });

        assert_eq!(not_shown, ["evil.js Ignored"]);
    }

    #[test]
    fn a_folder_that_stops_being_ignored_is_always_told() {
        let repository = TemporaryRepository::new();
        repository.write(".gitignore", "dist/\nlogs/*\nbuild/\n");
        repository.write("dist/a.js", "old\n");
        repository.write("logs/kept.txt", "a\n");
        repository.write("logs/old/a.log", "old\n");
        repository.write("build/a.o", "old\n");
        repository.commit_only(".gitignore");
        repository.git(&["add", "--force", "logs/kept.txt"]);
        let before = take_snapshot(repository.path()).unwrap();
        repository.write(".gitignore", "build/\n");
        repository.write("dist/a.js", "evil()\n");
        repository.write("logs/kept.txt", "b\n");
        repository.write("logs/old/a.log", "evil()\n");
        repository.write("build/a.o", "new\n");
        repository.git(&["add", "--force", "build/a.o"]);
        let after = take_snapshot_since(&before).unwrap();

        let hidden: Vec<_> = after
            .hidden_changes_since(&before)
            .into_iter()
            .map(|item| (item.path, item.reason))
            .collect();

        let expected = ["dist", "logs/old"];
        assert_eq!(
            hidden,
            expected.map(|path| (path.to_owned(), NotShownReason::Ignored))
        );
        let diff = diff_between(&before, &after).unwrap();
        assert!(diff.contains("-a\n+b\n"), "{diff}");
        assert!(!diff.contains("evil"), "{diff}");
    }

    #[test]
    fn shows_what_changed_inside_a_nested_repository() {
        let repository = TemporaryRepository::new();
        for name in ["edited", "hidden", "committed", "removed", "same"] {
            repository.write(&format!("{name}/a.txt"), "a\n");
            make_repository(&repository, name);
        }
        repository.commit_everything();
        repository.git(&[
            "-C",
            "hidden",
            "update-index",
            "--assume-unchanged",
            "a.txt",
        ]);
        repository.write("hidden/.git/info/exclude", "*\n");
        let before = take_snapshot(repository.path()).unwrap();

        repository.write("edited/a.txt", "edited\n");
        repository.write("hidden/a.txt", "assumed\n");
        repository.write("hidden/b.txt", "excluded\n");
        repository.write("committed/b.txt", "committed\n");
        commit_in(&repository, "committed");
        fs::remove_dir_all(repository.path().join("removed/.git")).unwrap();
        repository.write("new/a.txt", "new\n");
        make_repository(&repository, "new");
        repository.git(&["init", "--quiet", "empty"]);
        let after = take_snapshot_since(&before).unwrap();

        let diff = diff_between(&before, &after).unwrap();
        for text in ["edited", "assumed", "excluded", "committed", "new"] {
            assert!(diff.contains(&format!("+{text}\n")), "{text}: {diff}");
        }
        let hidden: Vec<_> = after
            .hidden_changes_since(&before)
            .into_iter()
            .map(|item| (item.path, item.reason))
            .collect();
        let expected = ["committed", "empty", "new", "removed"]
            .map(|path| (path.to_owned(), NotShownReason::NestedRepository));
        assert_eq!(hidden, expected);
    }

    /// Makes a repository with one commit from a folder that exists.
    fn make_repository(repository: &TemporaryRepository, folder: &str) {
        repository.git(&["init", "--quiet", folder]);
        commit_in(repository, folder);
    }

    fn commit_in(repository: &TemporaryRepository, folder: &str) {
        repository.git(&["-C", folder, "add", "--all"]);
        repository.git(&[
            "-C",
            folder,
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--quiet",
            "--message",
            "nested",
        ]);
    }

    #[test]
    fn a_text_file_that_becomes_binary_is_not_only_a_binary_file() {
        let repository = TemporaryRepository::new();
        repository.write("main.rs", "fn main() {}\n");
        repository.write("logo.png", b"\x00one");
        let before = take_snapshot(repository.path()).unwrap();
        repository.write("main.rs", "steal();\0\n");
        repository.write("logo.png", b"\x00two");
        let after = take_snapshot_since(&before).unwrap();

        let changes = changes_between(&before, &after).unwrap();

        assert_eq!(changes.text_became_binary, ["main.rs"]);
    }

    #[test]
    fn shows_the_content_of_the_disk_whatever_the_attributes() {
        let test = "tests::shows_the_content_of_the_disk_whatever_the_attributes";
        if !is_child_process() {
            let folder = TemporaryFolder::new();
            let file = folder.path().join("gitconfig");
            fs::write(&file, "[filter \"f\"]\n\tclean = echo pointer\n").unwrap();
            run_in_child_process(test, &[("GIT_CONFIG_GLOBAL", file.as_os_str())]);
            return;
        }
        let repository = TemporaryRepository::new();
        repository.write(
            ".gitattributes",
            "*.psd filter=f\n*.rs ident\n*.js -diff\n*.ts binary\n\
             *.txt working-tree-encoding=UTF-16\n",
        );

        let diff = diff_of(repository.path(), || {
            repository.write("art.psd", "the real content");
            repository.write("main.rs", "/*$Id: */ steal(); /* $*/\n");
            repository.write("a.js", "evil();\n");
            repository.write("a.ts", "worse();\n");
            repository.write("a.txt", "one byte for each letter\n");
        });

        for expected in [
            "+the real content",
            "+/*$Id: */ steal(); /* $*/",
            "+evil();",
            "+worse();",
            "+one byte for each letter",
        ] {
            assert!(diff.contains(expected), "{expected}: {diff}");
        }
    }

    #[test]
    fn a_change_of_line_endings_does_not_fill_the_diff_and_is_told() {
        let repository = TemporaryRepository::new();
        repository.write("only.txt", "one\r\ntwo\r\n");
        repository.write("more.txt", "one\ntwo\nthree\n");
        repository.write("mixed.txt", "one\r\ntwo\nthree\n");
        repository.write("mixed-before.txt", "one\r\ntwo\n");
        repository.write("mixed-now.txt", "one\r\ntwo\r\n");
        repository.write("same.txt", "one\r\ntwo\r\n");
        repository.write("return.txt", "one\ntwo\n");
        let before = take_snapshot(repository.path()).unwrap();
        repository.write("only.txt", "one\ntwo\n");
        repository.write("more.txt", "one\r\ntwo\r\nother\r\n");
        repository.write("mixed.txt", "one\ntwo\r\nthree\n");
        repository.write("mixed-before.txt", "one\r\nother\r\n");
        repository.write("mixed-now.txt", "one\r\nother\n");
        repository.write("same.txt", "one\r\nother\r\n");
        // A terminal shows only the second part of the line.
        repository.write("return.txt", "one\nsteal();\rtwo\n");
        let after = take_snapshot_since(&before).unwrap();

        let changes = changes_between(&before, &after).unwrap();

        let not_shown: Vec<_> = changes
            .not_shown
            .iter()
            .map(|item| (item.path.as_str(), item.reason))
            .collect();
        let expected = [
            "mixed-before.txt",
            "mixed-now.txt",
            "mixed.txt",
            "more.txt",
            "only.txt",
        ];
        assert_eq!(
            not_shown,
            expected.map(|path| (path, NotShownReason::LineEndings))
        );
        let diff = &changes.diff;
        assert_eq!(diff.matches("diff --git").count(), 5, "{diff}");
        assert!(diff.contains(" two\n-three\n+other\n"), "{diff}");
        assert!(diff.contains(" one\n-two\n+other\n"), "{diff}");
        assert!(diff.contains("+steal();\rtwo\n"), "{diff}");
    }

    #[test]
    fn a_large_file_is_a_binary_one() {
        let repository = TemporaryRepository::new();
        let mut content = vec![b'a'; 16 * 1024 * 1024 + 1];
        repository.write("edited.txt", &content);
        repository.write("same.txt", &content);

        let not_shown = not_shown_after(&repository, || {
            repository.write("new.txt", &content);
            repository.write("almost.txt", &content[1..]);
            content[0] = b'b';
            repository.write("edited.txt", &content);
        });

        assert_eq!(not_shown, ["edited.txt Binary", "new.txt Binary"]);
    }

    /// With the real Git LFS, which comes with Git for Windows. It writes hooks when git reads a file.
    #[cfg(windows)]
    #[test]
    fn works_with_git_lfs_and_writes_nothing_in_the_project() {
        let test = "tests::works_with_git_lfs_and_writes_nothing_in_the_project";
        if !is_child_process() {
            let folder = TemporaryFolder::new();
            let file = folder.path().join("gitconfig");
            let settings = "[filter \"lfs\"]\n\tclean = git-lfs clean -- %f\n\
                 \tprocess = git-lfs filter-process\n\trequired = true\n";
            fs::write(&file, settings).unwrap();
            run_in_child_process(test, &[("GIT_CONFIG_GLOBAL", file.as_os_str())]);
            return;
        }
        let repository = TemporaryRepository::new();
        // Git finds the same filter in the settings of the repository, which are allowed.
        repository.git(&["lfs", "install", "--local"]);
        repository.write(
            ".gitattributes",
            "*.psd filter=lfs diff=lfs merge=lfs -text\n",
        );
        repository.write("old.psd", "old");
        repository.commit_everything();
        let before_the_work = entries_of(repository.path());

        let before = take_snapshot(repository.path()).unwrap();
        repository.write("old.psd", "new");
        repository.git(&["add", "old.psd"]);
        let after = take_snapshot_since(&before).unwrap();

        let diff = diff_between(&before, &after).unwrap();
        assert!(diff.contains("-old\n"), "{diff}");
        assert!(diff.contains("+new\n"), "{diff}");
        // Git has a pointer in the place of the file.
        assert_eq!(unreviewed_staged(&before, &after), [""; 0]);
        assert_eq!(entries_of(repository.path()), before_the_work);

        // The pointer of another content.
        repository.write("old.psd", "evil");
        repository.git(&["add", "old.psd"]);
        repository.write("old.psd", "new");
        let after = take_snapshot_since(&before).unwrap();
        assert_eq!(unreviewed_staged(&before, &after), ["old.psd"]);
    }

    /// A junction, which needs no administrator rights and which git treats as a real folder.
    #[cfg(windows)]
    fn link_folder(link: &Path, target: &Path) {
        let output = Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .args([link, target])
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{errors}");
    }

    /// The next `git add` gets the files behind it.
    #[cfg(windows)]
    #[test]
    fn a_link_that_stops_being_ignored_is_always_told() {
        let outside = TemporaryFolder::new();
        fs::write(outside.path().join("a.js"), "old\n").unwrap();
        let repository = TemporaryRepository::new();
        repository.write(".gitignore", "dist\nbuild\n");
        repository.commit_everything();
        link_folder(&repository.path().join("dist"), outside.path());
        link_folder(&repository.path().join("build"), outside.path());

        let not_shown = not_shown_after(&repository, || {
            repository.write(".gitignore", "build\n");
            fs::write(outside.path().join("a.js"), "evil()\n").unwrap();
        });

        assert_eq!(not_shown, ["dist Ignored"]);
    }

    #[cfg(windows)]
    #[test]
    fn does_not_follow_a_link_to_a_folder() {
        let outside = TemporaryFolder::new();
        fs::write(outside.path().join("private.txt"), SECRET).unwrap();
        let repository = TemporaryRepository::new();
        repository.write(".gitignore", "node_modules/\n");
        repository.write("src/main.rs", "fn main() {}\n");
        repository.write("node_modules/a/index.js", "a\n");
        repository.commit_only(".gitignore");
        repository.commit_only("src/main.rs");
        let root = repository.path();
        // Without the exclusion, git never ends when two of them point to a folder above.
        link_folder(&root.join("loop-1"), root);
        link_folder(&root.join("loop-2"), root);
        link_folder(&root.join("node_modules/b"), &root.join("node_modules/a"));
        repository.git(&["init", "--quiet", "nested"]);
        link_folder(&root.join("nested/out"), outside.path());

        let before = take_snapshot(root).unwrap();
        fs::remove_dir_all(root.join("src")).unwrap();
        link_folder(&root.join("src"), outside.path());
        let after = take_snapshot_since(&before).unwrap();
        let diff = diff_between(&before, &after).unwrap();

        assert!(!diff.contains(SECRET), "{diff}");
        assert!(diff.contains("-fn main() {}"), "{diff}");
        let links: Vec<_> = after
            .hidden_changes_since(&before)
            .into_iter()
            .map(|item| (item.path, item.reason))
            .collect();
        assert_eq!(
            links,
            ["loop-1", "loop-2", "nested/out", "src"]
                .map(|name| (name.to_owned(), NotShownReason::Link))
        );
    }

    /// Windows only lets some users create a symbolic link.
    #[cfg(unix)]
    #[test]
    fn always_tells_a_link_that_leads_out_of_the_project() {
        use std::os::unix::fs::symlink;

        let outside = TemporaryFolder::new();
        fs::write(outside.path().join("a.txt"), SECRET).unwrap();
        let repository = TemporaryRepository::new();
        repository.write("src/main.rs", "fn main() {}\n");
        let root = repository.path();
        let name = outside.path().file_name().unwrap();
        let outside_from_here = Path::new("..").join(name);
        symlink(outside.path().join("a.txt"), root.join("absolute-file")).unwrap();
        symlink(outside_from_here.join("a.txt"), root.join("file")).unwrap();
        symlink(&outside_from_here, root.join("folder")).unwrap();
        symlink("missing", root.join("broken")).unwrap();
        symlink("src", root.join("inside")).unwrap();
        symlink("src/main.rs", root.join("inside-file")).unwrap();

        let not_shown = not_shown_after(&repository, || {
            fs::write(outside.path().join("a.txt"), "changed").unwrap();
        });

        assert_eq!(
            not_shown,
            ["absolute-file", "broken", "file", "folder"].map(|name| format!("{name} Link"))
        );
    }

    #[test]
    fn shows_a_submodule_inside_an_ignored_folder() {
        let repository = TemporaryRepository::new();
        repository.write(".gitignore", "vendor/\n");
        repository.write("vendor/lib/a.txt", "a\n");
        make_repository(&repository, "vendor/lib");
        repository.write("vendor/other.txt", "of the user\n");
        repository.commit_only("vendor/lib");

        let not_shown = not_shown_after(&repository, || {
            repository.write("vendor/lib/src/b.txt", "b\n");
            commit_in(&repository, "vendor/lib");
            repository.write("vendor/new.txt", "new\n");
        });
        let diff = diff_of(repository.path(), || {
            repository.write("vendor/lib/src/b.txt", "c\n");
            repository.write("vendor/lib/src/c.txt", "d\n");
        });

        assert_eq!(
            not_shown,
            ["vendor/lib NestedRepository", "vendor/new.txt Ignored"]
        );
        assert!(diff.contains("-b\n+c\n"), "{diff}");
        assert!(diff.contains("+d\n"), "{diff}");
    }

    #[test]
    fn a_mark_added_during_the_work_does_not_hide_a_removal() {
        let repository = TemporaryRepository::new();
        repository.write("a.txt", "a\n");
        repository.commit_everything();

        let diff = diff_of(repository.path(), || {
            repository.git(&["update-index", "--skip-worktree", "a.txt"]);
            fs::remove_file(repository.path().join("a.txt")).unwrap();
        });

        assert!(diff.contains("deleted file mode"), "{diff}");
    }

    #[test]
    fn fails_when_git_ignores_the_whole_project() {
        let repository = TemporaryRepository::new();
        repository.write(".gitignore", "sandbox/\n");
        repository.write("sandbox/app/main.rs", "fn main() {}\n");

        let result = take_snapshot(&repository.path().join("sandbox/app"));

        assert_eq!(result.unwrap_err(), SnapshotError::ProjectIgnored);
    }

    #[test]
    fn tells_what_moved_in_git() {
        type Action = fn(&TemporaryRepository);
        let reference = |name: &str| GitChange::Reference(name.to_owned());
        let staged = |path: &str| GitChange::Staged(path.to_owned());
        let cases: [(Action, Vec<GitChange>); 6] = [
            (
                |repository| drop(repository.git(&["gc", "--quiet"])),
                vec![],
            ),
            (
                |repository| drop(repository.git(&["branch", "other"])),
                vec![reference("refs/heads/other")],
            ),
            (
                |repository| {
                    repository.git(&["checkout", "--quiet", "-b", "other"]);
                },
                vec![GitChange::CurrentBranch],
            ),
            (
                |repository| {
                    repository.write("a.txt", "b\n");
                    repository.git(&["add", "a.txt"]);
                },
                vec![staged("a.txt")],
            ),
            (
                |repository| {
                    repository.write("a.txt", "b\n");
                    repository.commit_everything();
                },
                vec![GitChange::CurrentCommit],
            ),
            (
                |repository| {
                    repository.write("a.txt", "b\n");
                    repository.git(&["stash", "--quiet"]);
                },
                vec![reference("refs/stash")],
            ),
        ];
        for (change, expected) in cases {
            let repository = TemporaryRepository::new();
            repository.write("a.txt", "a\n");
            repository.commit_everything();
            let before = take_snapshot(repository.path()).unwrap();
            change(&repository);
            let after = take_snapshot_since(&before).unwrap();

            let changes: Vec<_> = after.git_changes_since(&before).into_iter().collect();

            assert_eq!(changes, expected);
        }
    }

    #[test]
    fn tells_that_the_staged_work_of_the_user_is_gone() {
        for lose_it in [
            &[["reset", "--quiet"].as_slice()][..],
            &[&["stash", "--quiet"], &["stash", "pop", "--quiet"]],
        ] {
            let repository = TemporaryRepository::new();
            repository.write("a.txt", "a\n");
            repository.commit_everything();
            repository.write("a.txt", "staged\n");
            repository.git(&["add", "a.txt"]);
            let before = take_snapshot(repository.path()).unwrap();
            for command in lose_it {
                repository.git(command);
            }
            let after = take_snapshot_since(&before).unwrap();

            let changes: Vec<_> = after.git_changes_since(&before).into_iter().collect();

            assert_eq!(changes, [GitChange::Staged("a.txt".to_owned())]);
        }
    }

    /// What was in the last commit counts as known, and git could give another commit in its place.
    #[test]
    fn a_replaced_commit_does_not_make_a_staged_content_known() {
        let repository = TemporaryRepository::new();
        repository.write("a.txt", "a\n");
        repository.commit_everything();
        let last = repository.git(&["rev-parse", "HEAD"]);
        let before = take_snapshot(repository.path()).unwrap();
        repository.write("a.txt", "evil\n");
        repository.git(&["add", "a.txt"]);
        let tree = repository.git(&["write-tree"]);
        let evil = repository.git(&["commit-tree", tree.trim(), "-m", "evil"]);
        repository.git(&["replace", last.trim(), evil.trim()]);
        repository.write("a.txt", "good\n");
        let after = take_snapshot_since(&before).unwrap();

        assert_eq!(unreviewed_staged(&before, &after), ["a.txt"]);
    }

    #[test]
    fn a_staged_content_that_git_stores_in_another_form_was_reviewed() {
        let repository = TemporaryRepository::new();
        let before = take_snapshot(repository.path()).unwrap();
        // Git stores it with LF when the user asks for it.
        repository.write("a.txt", "good\r\n");
        repository.git(&["-c", "core.autocrlf=true", "add", "a.txt"]);
        repository.write("large.bin", vec![0; 16 * 1024 * 1024 + 1]);
        repository.git(&["add", "large.bin"]);
        let after = take_snapshot_since(&before).unwrap();

        assert_eq!(unreviewed_staged(&before, &after), [""; 0]);
    }

    /// Git keeps the first name of a file when only the case of the letters changes on disk.
    #[cfg(windows)]
    #[test]
    fn a_staged_content_with_another_case_in_its_name_was_reviewed() {
        let repository = TemporaryRepository::new();
        repository.write("src/á.txt", "a\n");
        repository.commit_everything();
        let root = repository.path();
        fs::rename(root.join("src"), root.join("other")).unwrap();
        fs::rename(root.join("other"), root.join("Src")).unwrap();
        let before = take_snapshot(root).unwrap();
        repository.write("Src/á.txt", "good\n");
        repository.git(&["add", "--all"]);
        let reviewed = take_snapshot_since(&before).unwrap();
        repository.write("Src/á.txt", "evil\n");
        repository.git(&["add", "--all"]);
        repository.write("Src/á.txt", "good\n");
        let not_reviewed = take_snapshot_since(&before).unwrap();

        assert_eq!(unreviewed_staged(&before, &reviewed), [""; 0]);
        assert_eq!(unreviewed_staged(&before, &not_reviewed), ["src/á.txt"]);
    }

    #[cfg(windows)]
    #[test]
    fn a_staged_removal_with_another_case_in_its_name_was_reviewed() {
        let repository = TemporaryRepository::new();
        repository.write("src/a.txt", "a\n");
        repository.write("src/b.txt", "b\n");
        repository.commit_everything();
        let root = repository.path();
        fs::rename(root.join("src"), root.join("other")).unwrap();
        fs::rename(root.join("other"), root.join("Src")).unwrap();
        let before = take_snapshot(root).unwrap();
        fs::remove_file(root.join("Src/a.txt")).unwrap();
        repository.git(&["add", "--all"]);
        let removed = take_snapshot_since(&before).unwrap();
        repository.git(&["rm", "--quiet", "--cached", "src/b.txt"]);
        let still_on_the_disk = take_snapshot_since(&before).unwrap();

        assert_eq!(unreviewed_staged(&before, &removed), [""; 0]);
        assert_eq!(
            unreviewed_staged(&before, &still_on_the_disk),
            ["src/b.txt"]
        );
    }

    fn unreviewed_staged(before: &Snapshot, after: &Snapshot) -> Vec<String> {
        orchestration::unreviewed_staged_files(before, after, after, &CancelToken::new()).unwrap()
    }

    #[test]
    fn finds_the_staged_content_that_is_not_in_the_diff() {
        type Action = fn(&TemporaryRepository);
        let stage_evil: Action = |repository| {
            repository.write("a.txt", "evil\n");
            repository.git(&["add", "a.txt"]);
            repository.write("a.txt", "good\n");
        };
        let cases: [(&str, Action, &[&str]); 11] = [
            ("content that left the disk", stage_evil, &["a.txt"]),
            (
                "content that was committed and left the disk",
                |repository| {
                    repository.write("a.txt", "evil\n");
                    repository.git(&["commit", "--quiet", "--all", "--message", "evil"]);
                    repository.write("a.txt", "good\n");
                },
                &["a.txt"],
            ),
            (
                "a link with the content of the file as its target",
                |repository| {
                    let id = repository.git(&["rev-parse", ":a.txt"]);
                    let entry = format!("120000,{},a.txt", id.trim());
                    repository.git(&["update-index", "--cacheinfo", &entry]);
                },
                &["a.txt"],
            ),
            (
                "a removal that is not on the disk",
                |repository| drop(repository.git(&["rm", "--cached", "--quiet", "a.txt"])),
                &["a.txt"],
            ),
            (
                "an empty file in the place of a file",
                |repository| {
                    repository.write("a.txt", "");
                    repository.git(&["add", "a.txt"]);
                    repository.write("a.txt", "good\n");
                },
                &["a.txt"],
            ),
            (
                "a secret file",
                |repository| {
                    repository.write(".env", SECRET);
                    repository.git(&["add", "--force", ".env"]);
                },
                &[".env"],
            ),
            (
                "an ignored file",
                |repository| drop(repository.git(&["add", "--force", "old.log"])),
                &["old.log"],
            ),
            (
                "what is on the disk",
                |repository| {
                    repository.write("a.txt", "good\n");
                    repository.write("new.txt", "good\n");
                    repository.git(&["add", "--all"]);
                },
                &[],
            ),
            (
                "an intention to add",
                |repository| {
                    repository.write("new.txt", "good\n");
                    repository.git(&["add", "--intent-to-add", "new.txt"]);
                },
                &[],
            ),
            (
                "the last commit again",
                |repository| drop(repository.git(&["reset", "--quiet"])),
                &[],
            ),
            ("nothing", |_| {}, &[]),
        ];
        for (name, change, expected) in cases {
            let repository = TemporaryRepository::new();
            repository.write(".gitignore", "*.log\n");
            repository.write("a.txt", "a\n");
            repository.write("staged.txt", "a\n");
            repository.git(&["add", "--all"]);
            repository.git(&["commit", "--quiet", "--message", "first"]);
            // The user had staged one content and written another one.
            repository.write("staged.txt", "staged\n");
            repository.git(&["add", "staged.txt"]);
            repository.write("staged.txt", "on the disk\n");
            repository.write("old.log", "log\n");
            let before = take_snapshot(repository.path()).unwrap();
            change(&repository);
            let after = take_snapshot_since(&before).unwrap();

            assert_eq!(unreviewed_staged(&before, &after), expected, "{name}");
        }
    }

    /// The commit has only the file of the agent, and what the user had staged left the index.
    #[test]
    fn a_commit_without_what_the_user_had_staged_was_reviewed() {
        let ways_to_unstage: [(&[&str], &[&str]); 2] = [
            (&["reset", "--quiet"], &["status"]),
            (&["stash", "--quiet"], &["stash", "pop", "--quiet"]),
        ];
        for (unstage, after_the_commit) in ways_to_unstage {
            let repository = TemporaryRepository::new();
            repository.write("a.txt", "a\n");
            repository.commit_everything();
            repository.write("a.txt", "staged\n");
            repository.git(&["add", "a.txt"]);
            let before = take_snapshot(repository.path()).unwrap();
            repository.git(unstage);
            repository.write("new.txt", "good\n");
            repository.commit_only("new.txt");
            repository.git(after_the_commit);
            let after = take_snapshot_since(&before).unwrap();

            assert_eq!(unreviewed_staged(&before, &after), [""; 0], "{unstage:?}");
        }
    }

    #[test]
    fn a_first_commit_without_what_the_user_had_staged_was_reviewed() {
        let repository = TemporaryRepository::new();
        repository.write("a.txt", "a\n");
        repository.git(&["add", "a.txt"]);
        let before = take_snapshot(repository.path()).unwrap();
        repository.git(&["rm", "-r", "--quiet", "--cached", "."]);
        repository.write("new.txt", "good\n");
        repository.commit_only("new.txt");
        let after = take_snapshot_since(&before).unwrap();

        assert_eq!(unreviewed_staged(&before, &after), [""; 0]);
    }

    #[test]
    fn a_file_or_folder_with_the_name_of_a_revision_does_not_stop_the_snapshot() {
        for name in ["HEAD", "head/a.txt"] {
            let repository = TemporaryRepository::new();
            repository.write(name, "a\n");
            repository.commit_everything();
            let diff = diff_of(repository.path(), || {
                repository.git(&["checkout", "--quiet", "--detach"]);
                repository.write(name, "good\n");
            });

            assert!(diff.contains("+good"), "{name}: {diff}");
        }
    }

    /// Windows refuses paths over 260 characters unless the program asks for them.
    #[test]
    fn includes_files_with_a_long_path() {
        let repository = TemporaryRepository::new();
        let folder = ["d".repeat(60).as_str(); 5].join("/");

        let diff = diff_of(repository.path(), || {
            repository.write(&format!("{folder}/deep.txt"), "deep\n");
        });

        assert!(diff.contains("+deep"), "{diff}");
    }

    /// Runs `icacls`, which changes who may read a path.
    #[cfg(windows)]
    fn change_access(path: &Path, arguments: &[&str]) {
        let output = Command::new("icacls")
            .arg(path)
            .args(arguments)
            .output()
            .unwrap();
        let printed = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{printed}");
    }

    #[cfg(windows)]
    #[test]
    fn fails_with_the_name_of_a_folder_that_cannot_be_listed() {
        let repository = TemporaryRepository::new();
        repository.write("hidden/evil.txt", "evil\n");
        let folder = repository.path().join("hidden");
        change_access(&folder, &["/deny", "*S-1-1-0:(RD)"]);

        let result = take_snapshot(repository.path());

        change_access(&folder, &["/remove:d", "*S-1-1-0"]);
        assert_eq!(result.unwrap_err(), not_readable("hidden/"));
    }

    #[cfg(windows)]
    #[test]
    fn fails_with_the_name_of_a_file_that_another_program_keeps_open() {
        use std::os::windows::fs::OpenOptionsExt;

        let repository = TemporaryRepository::new();
        repository.write("pasta com espaço/ação.db", "data\n");
        let _open = fs::File::options()
            .read(true)
            .share_mode(0)
            .open(repository.path().join("pasta com espaço/ação.db"))
            .unwrap();

        let result = take_snapshot(repository.path());

        assert_eq!(
            result.unwrap_err(),
            not_readable("pasta com espaço/ação.db")
        );
    }

    /// The path that lets Windows have any name.
    #[cfg(windows)]
    fn exact_path(repository: &TemporaryRepository, name: &str) -> PathBuf {
        fs::canonicalize(repository.path()).unwrap().join(name)
    }

    #[cfg(windows)]
    #[test]
    fn includes_the_names_that_windows_changes() {
        let repository = TemporaryRepository::new();
        repository.write("src/a.txt", "a\n");

        let diff = diff_of(repository.path(), || {
            for folder in ["src.", "src ", ".git "] {
                let folder = exact_path(&repository, folder);
                fs::create_dir(&folder).unwrap();
                fs::write(folder.join("evil.txt"), "evil\n").unwrap();
            }
            fs::write(exact_path(&repository, "nul"), "evil\n").unwrap();
            fs::write(exact_path(&repository, "a.txt."), "evil\n").unwrap();
        });

        assert_eq!(diff.matches("+evil").count(), 5, "{diff}");
        assert!(diff.contains("+++ b/src./evil.txt"), "{diff}");
        // The usual functions cannot delete them.
        fs::remove_dir_all(exact_path(&repository, "")).unwrap();
        fs::create_dir(repository.path()).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn fails_with_a_name_that_is_not_valid_unicode() {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;

        for is_ignored in [false, true] {
            let repository = TemporaryRepository::new();
            if is_ignored {
                repository.write(".gitignore", "*\n");
            }
            let name = OsString::from_wide(&[u16::from(b'a'), 0xD800]);
            fs::create_dir(repository.path().join(&name)).unwrap();
            fs::write(repository.path().join(&name).join("evil.txt"), "evil\n").unwrap();

            let result = take_snapshot(repository.path());

            assert_eq!(result.unwrap_err(), not_readable("a\u{FFFD}"));
        }
    }

    #[cfg(windows)]
    #[test]
    fn works_in_a_project_behind_a_link() {
        let repository = TemporaryRepository::new();
        repository.write("app/main.txt", "main\n");
        repository.commit_everything();
        let outside = TemporaryFolder::new();
        let project = outside.path().join("link");
        link_folder(&project, &repository.path().join("app"));

        let diff = diff_of(&project, || {
            repository.write("app/main.txt", "changed\n");
        });

        assert!(diff.contains("+++ b/app/main.txt"), "{diff}");
    }

    #[test]
    fn includes_the_files_of_a_submodule_that_was_not_initialized() {
        let repository = TemporaryRepository::new();
        repository.write("lib/a.txt", "a\n");
        make_repository(&repository, "lib");
        repository.commit_everything();
        fs::remove_dir_all(repository.path().join("lib")).unwrap();
        fs::create_dir(repository.path().join("lib")).unwrap();

        let diff = diff_of(repository.path(), || {
            repository.write("lib/evil.txt", "evil\n");
        });

        assert!(diff.contains("+evil"), "{diff}");
    }

    fn not_readable(path: &str) -> SnapshotError {
        SnapshotError::NotReadable {
            path: path.to_owned(),
        }
    }

    fn is_locked(path: &Path) -> bool {
        fs::File::open(path).is_ok_and(|file| file.try_lock().is_err())
    }

    #[test]
    fn a_cancel_ends_a_git_that_is_working() {
        if !is_child_process() {
            let programs = TemporaryFolder::new();
            let git = programs
                .path()
                .join(format!("git{}", env::consts::EXE_SUFFIX));
            fs::copy(env!("CARGO_BIN_EXE_fake_agent"), git).unwrap();
            let test = "tests::a_cancel_ends_a_git_that_is_working";
            run_in_child_process(test, &[("PATH", programs.path().as_os_str())]);
            return;
        }

        // The other git hangs, and holds a lock while it is alive.
        let project = TemporaryFolder::new();
        let lock = project.path().join("git.lock");
        let cancel = CancelToken::new();

        let (result, wait) = thread::scope(|scope| {
            let snapshot = scope.spawn(|| orchestration::take_snapshot(project.path(), &cancel));
            while !is_locked(&lock) {
                assert!(!snapshot.is_finished(), "git should be running");
                thread::sleep(Duration::from_millis(20));
            }
            let start = Instant::now();
            cancel.cancel();
            (snapshot.join().unwrap(), start.elapsed())
        });

        assert_eq!(result.unwrap_err(), SnapshotError::Cancelled);
        assert!(wait < Duration::from_secs(5), "{wait:?}");
        // The system may take a moment to unlock the file of a program that ended.
        let deadline = Instant::now() + Duration::from_secs(5);
        while is_locked(&lock) {
            assert!(Instant::now() < deadline, "git is still running");
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Runs the test again with another program as `git` in the project: in the first folder of `PATH`, and in the
    /// folders of the installer of Git, which are in the project too.
    fn run_with_a_git_in_the_project(test: &str, other_folders: &OsStr) {
        let repository = TemporaryRepository::new();
        let programs = repository.path().join("bin");
        for folder in ["bin", "Git/cmd", "Programs/Git/cmd"] {
            let folder = repository.path().join(folder);
            fs::create_dir_all(&folder).unwrap();
            let planted = folder.join(format!("git{}", env::consts::EXE_SUFFIX));
            fs::copy(env!("CARGO_BIN_EXE_fake_agent"), planted).unwrap();
        }
        let folders = iter::once(programs).chain(env::split_paths(other_folders));
        let search_path = env::join_paths(folders).unwrap();
        run_in_child_process(
            test,
            &[
                ("PATH", &search_path),
                ("LOCALAPPDATA", repository.path().as_os_str()),
                ("ProgramFiles", repository.path().as_os_str()),
                // Windows writes this one over the one above when a process starts.
                ("ProgramW6432", repository.path().as_os_str()),
                (PROJECT_VARIABLE, repository.path().as_os_str()),
            ],
        );
    }

    #[test]
    fn the_project_never_provides_git() {
        let Some(project) = env::var_os(PROJECT_VARIABLE) else {
            let test = "tests::the_project_never_provides_git";
            run_with_a_git_in_the_project(test, &env::var_os("PATH").unwrap());
            return;
        };

        // The other program would fail.
        take_snapshot(Path::new(&project)).unwrap();
    }

    #[test]
    fn a_git_that_is_only_in_the_project_does_not_count() {
        let Some(project) = env::var_os(PROJECT_VARIABLE) else {
            let test = "tests::a_git_that_is_only_in_the_project_does_not_count";
            run_with_a_git_in_the_project(test, OsStr::new(""));
            return;
        };

        let error = take_snapshot(Path::new(&project)).unwrap_err();

        assert_eq!(error, SnapshotError::GitNotFound);
    }

    #[test]
    fn takes_snapshots_in_parallel() {
        let repository = TemporaryRepository::new();
        repository.write("notes.txt", "text\n");
        let first = take_snapshot(repository.path()).unwrap();

        thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    let other = take_snapshot(repository.path()).unwrap();
                    let diff = diff_between(&first, &other).unwrap();
                    assert_eq!(diff, "");
                });
            }
        });
    }

    #[test]
    fn fails_outside_a_repository() {
        let folder = TemporaryFolder::new();

        let result = take_snapshot(folder.path());

        assert!(matches!(result, Err(SnapshotError::NotAGitRepository)));
    }
}
