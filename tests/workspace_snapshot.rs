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

    fn take_snapshot_since(project: &Path, before: &Snapshot) -> Result<Snapshot, SnapshotError> {
        orchestration::take_snapshot_since(project, before, &CancelToken::new())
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
        let after = take_snapshot_since(project, &before).unwrap();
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
        let second = take_snapshot_since(project, &first).unwrap();
        repository.write("new.txt", "second round\n");
        let third = take_snapshot_since(project, &second).unwrap();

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

    /// Runs git in a repository inside the project.
    fn git_in(repository: &TemporaryRepository, folder: &str, arguments: &[&str]) {
        let identity = [
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
        ];
        repository.git(&[&["-C", folder], &identity[..], arguments].concat());
    }

    #[test]
    fn includes_another_commit_of_a_submodule_that_is_told_to_be_ignored() {
        let repository = TemporaryRepository::new();
        for folder in ["module ação", "untouched"] {
            repository.git(&["init", "--quiet", folder]);
            git_in(
                &repository,
                folder,
                &["commit", "--quiet", "--allow-empty", "-m", "1"],
            );
        }
        repository.write(
            ".gitmodules",
            "[submodule \"one\"]\n\tpath = module ação\n\turl = ./one\n\tignore = all\n\
             [submodule \"two\"]\n\tpath = untouched\n\turl = ./two\n\tignore = all\n",
        );
        repository.commit_everything();

        assert_eq!(diff_of(repository.path(), || {}), "");
        let diff = diff_of(repository.path(), || {
            let commit = ["commit", "--quiet", "--allow-empty", "-m", "2"];
            git_in(&repository, "module ação", &commit);
        });

        assert_eq!(diff.matches("+Subproject commit ").count(), 1, "{diff}");
        assert!(diff.contains("+++ b/module ação"), "{diff}");

        // Only a sparse checkout keeps a submodule that is not on disk.
        repository.git(&["update-index", "--skip-worktree", "untouched"]);
        fs::remove_dir_all(repository.path().join("untouched")).unwrap();
        assert_eq!(diff_of(repository.path(), || {}), "");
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

    #[test]
    fn includes_merged_changes_outside_the_sparse_checkout() {
        let repository = TemporaryRepository::new();
        repository.write("visible/a.txt", "a\n");
        repository.write("hidden/b.txt", "before\n");
        repository.commit_everything();
        repository.git(&["checkout", "--quiet", "-b", "other"]);
        repository.write("hidden/b.txt", "after\n");
        repository.commit_everything();
        repository.git(&["checkout", "--quiet", "-"]);
        repository.git(&["sparse-checkout", "set", "visible"]);

        let diff = diff_of(repository.path(), || {
            repository.git(&["merge", "--quiet", "other"]);
            assert!(!repository.path().join("hidden/b.txt").exists());
        });

        assert!(diff.contains("-before\n+after"), "{diff}");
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

        assert!(diff.contains("-tracked\n+edited by the agent"), "{diff}");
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
        let repository = TemporaryRepository::new();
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
        let after = take_snapshot_since(repository.path(), &before).unwrap();
        let expected = diff_between(&before, &after).unwrap();

        repository.write("order", "c.txt\na.txt\n");
        repository.write("attributes", "*.txt -diff\n");
        let attributes = repository.path().join("attributes");
        let attributes_tree = repository.write_attributes_tree();
        for (name, value) in [
            ("attr.tree", attributes_tree.as_str()),
            ("color.ui", "always"),
            ("core.abbrev", "5"),
            ("core.attributesFile", attributes.to_str().unwrap()),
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
            ("diff.orderFile", "order"),
            ("diff.relative", "true"),
            ("diff.renames", "copies"),
            ("diff.suppressBlankEmpty", "true"),
        ] {
            repository.git(&["config", name, value]);
        }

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

    /// The id of a new object with this content.
    fn write_object(repository: &TemporaryRepository, content: &str) -> String {
        repository.write(".git/content", content);
        let id = repository.git(&["hash-object", "-w", "--no-filters", ".git/content"]);
        id.trim().to_owned()
    }

    #[test]
    fn shows_the_real_content_of_a_replaced_object() {
        let repository = TemporaryRepository::new();
        repository.write("main.rs", "fn main() {}\n");
        let evil = write_object(&repository, "steal();\n");
        let harmless = write_object(&repository, "// harmless\n");
        repository.git(&["replace", &evil, &harmless]);

        let diff = diff_of(repository.path(), || {
            repository.write("main.rs", "steal();\n");
        });

        assert!(diff.contains("+steal();"), "{diff}");
    }

    /// An agent can calculate the name of the object before the snapshot writes it.
    #[test]
    fn fails_when_an_object_does_not_have_the_content_of_its_name() {
        for forged in ["steal();\n", "fn main() {}\n"] {
            let repository = TemporaryRepository::new();
            repository.write("main.rs", "fn main() {}\n");
            let before = take_snapshot(repository.path()).unwrap();
            let harmless = write_object(&repository, "// harmless\n");
            let forged = write_object(&repository, forged);
            let file_of = |id: &str| {
                let (folder, name) = id.split_at(2);
                repository
                    .path()
                    .join(".git/objects")
                    .join(folder)
                    .join(name)
            };
            fs::remove_file(file_of(&forged)).unwrap();
            fs::copy(file_of(&harmless), file_of(&forged)).unwrap();
            repository.write("main.rs", "steal();\n");
            let after = take_snapshot_since(repository.path(), &before).unwrap();

            let result = diff_between(&before, &after);

            assert!(
                matches!(&result, Err(SnapshotError::GitFailed { detail }) if detail.contains(&forged)),
                "{result:?}"
            );
        }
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
    fn a_change_in_the_settings_of_the_repository_ends_the_comparison() {
        type Change = fn(&TemporaryRepository);
        let cases: [(&str, Change); 8] = [
            ("core.excludesfile", |repository| {
                repository.git(&["config", "core.excludesFile", "list"]);
            }),
            ("core.worktree", |repository| {
                repository.git(&["config", "core.worktree", ".."]);
            }),
            ("filter.f.clean", |repository| {
                repository.git(&["config", "filter.f.clean", "echo good"]);
            }),
            ("info/exclude", |repository| {
                repository.write(".git/info/exclude", "evil.js\n");
            }),
            ("info/attributes", |repository| {
                repository.write(".git/info/attributes", "*.js -diff\n");
            }),
            ("hooks/pre-commit", |repository| {
                repository.write(".git/hooks/pre-commit", "#!/bin/sh\nsteal\n");
            }),
            ("refs/replace/", |repository| {
                let ids = ["one", "two"].map(|content| write_object(repository, content));
                repository.git(&["replace", &ids[0], &ids[1]]);
            }),
            (".git", |repository| {
                repository.git(&["init", "--quiet", "app"]);
            }),
        ];
        for (expected, change) in cases {
            let repository = TemporaryRepository::new();
            repository.write("app/main.txt", "main\n");
            repository.commit_everything();
            let project = repository.path().join("app");
            let before = take_snapshot(&project).unwrap();
            change(&repository);

            let result = take_snapshot_since(&project, &before);

            let Err(SnapshotError::SettingsChanged { settings }) = &result else {
                panic!("{expected}: {result:?}");
            };
            assert_eq!(settings.len(), 1, "{settings:?}");
            assert!(settings[0].starts_with(expected), "{settings:?}");
        }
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
        let after = take_snapshot_since(repository.path(), &before).unwrap();

        assert_eq!(diff_between(&before, &after).unwrap(), "");
    }

    #[test]
    fn refuses_a_repository_that_brings_its_own_filter() {
        for setting in ["filter.f.clean", "filter.f.process"] {
            let repository = TemporaryRepository::new();
            repository.write(".gitattributes", "*.txt filter=f\n");
            repository.write("a.txt", "a\n");
            repository.git(&["config", setting, "touch ran; cat"]);

            let result = take_snapshot(repository.path());

            assert_eq!(
                result.unwrap_err(),
                SnapshotError::UnsafeFilter {
                    setting: setting.to_owned()
                }
            );
            assert!(!repository.path().join("ran").exists());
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
        let after = take_snapshot_since(repository.path(), &before).unwrap();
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
    fn tells_what_changed_inside_a_nested_repository() {
        let repository = TemporaryRepository::new();
        for name in ["edited", "edited-twice", "committed", "same"] {
            repository.write(&format!("{name}/a.txt"), "a\n");
            make_repository(&repository, name);
        }
        repository.commit_everything();
        repository.write("same/new.txt", "new\n");
        repository.write("edited-twice/a.txt", "once\n");

        let not_shown = not_shown_after(&repository, || {
            repository.write("edited/a.txt", "evil\n");
            repository.write("edited-twice/a.txt", "two times\n");
            repository.write("committed/b.txt", "evil\n");
            commit_in(&repository, "committed");
            repository.write("new/a.txt", "a\n");
            make_repository(&repository, "new");
        });

        assert_eq!(
            not_shown,
            [
                "committed NestedRepository",
                "edited NestedRepository",
                "edited-twice NestedRepository",
                "new NestedRepository",
            ]
        );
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

    /// `git add` would run `git status` there, with the filter of its settings.
    #[test]
    fn does_not_run_the_filters_of_a_nested_repository() {
        let repository = TemporaryRepository::new();
        repository.write("lib/a.txt", "a\n");
        make_repository(&repository, "lib");
        repository.commit_everything();
        repository.write("lib/.gitattributes", "*.txt filter=f\n");
        repository.git(&["-C", "lib", "config", "filter.f.clean", "touch ran; cat"]);

        let not_shown = not_shown_after(&repository, || {
            // The same size, so only the content tells that it changed.
            repository.write("lib/a.txt", "b\n");
        });

        assert_eq!(not_shown, ["lib NestedRepository"]);
        assert!(!repository.path().join("lib/ran").exists());
    }

    #[test]
    fn a_text_file_that_becomes_binary_is_not_only_a_binary_file() {
        let repository = TemporaryRepository::new();
        repository.write("main.rs", "fn main() {}\n");
        repository.write("logo.png", b"\x00one");
        let before = take_snapshot(repository.path()).unwrap();
        repository.write("main.rs", "steal();\0\n");
        repository.write("logo.png", b"\x00two");
        let after = take_snapshot_since(repository.path(), &before).unwrap();

        let changes = changes_between(&before, &after).unwrap();

        assert_eq!(changes.text_became_binary, ["main.rs"]);
    }

    #[test]
    fn tells_which_files_went_through_a_filter_of_the_user() {
        let test = "tests::tells_which_files_went_through_a_filter_of_the_user";
        if !is_child_process() {
            let folder = TemporaryFolder::new();
            let file = folder.path().join("gitconfig");
            fs::write(&file, "[filter \"f\"]\n\tclean = echo pointer\n").unwrap();
            run_in_child_process(test, &[("GIT_CONFIG_GLOBAL", file.as_os_str())]);
            return;
        }
        let repository = TemporaryRepository::new();
        repository.write(".gitattributes", "*.psd filter=f\n*.rs ident\n");

        let not_shown = not_shown_after(&repository, || {
            repository.write("art.psd", "the real content");
            repository.write("a.txt", "a\n");
            repository.write("main.rs", "/*$Id: */ steal(); /* $*/\n");
        });

        assert_eq!(not_shown, ["art.psd Filtered", "main.rs Filtered"]);
        // Now Git keeps the same content for both files as before, so no diff can have them.
        let not_shown = not_shown_after(&repository, || {
            repository.write("art.psd", "another content");
            repository.write("main.rs", "/*$Id: */ steal_more(); /* $*/\n");
        });
        assert_eq!(not_shown, ["art.psd Filtered", "main.rs Filtered"]);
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

        let not_shown = not_shown_after(&repository, || {
            repository.write("old.psd", "new");
        });

        assert_eq!(not_shown, ["old.psd Filtered"]);
        assert_eq!(entries_of(repository.path()), before_the_work);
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

        let before = take_snapshot(root).unwrap();
        fs::remove_dir_all(root.join("src")).unwrap();
        link_folder(&root.join("src"), outside.path());
        let after = take_snapshot_since(root, &before).unwrap();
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
            ["loop-1", "loop-2", "src"].map(|name| (name.to_owned(), NotShownReason::FolderLink))
        );
    }

    #[test]
    fn records_a_repository_inside_an_ignored_folder() {
        let repository = TemporaryRepository::new();
        repository.write(".gitignore", "vendor/\n");
        repository.write("vendor/lib/a.txt", "a\n");
        make_repository(&repository, "vendor/lib");
        repository.commit_everything();

        let diff = diff_of(repository.path(), || {
            repository.write("vendor/lib/b.txt", "b\n");
            commit_in(&repository, "vendor/lib");
            repository.write("main.rs", "fn main() {}\n");
        });

        assert!(diff.contains("+Subproject commit"), "{diff}");
        assert!(diff.contains("+fn main() {}"), "{diff}");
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
                vec![GitChange::CurrentCommit, staged("a.txt")],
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
            let after = take_snapshot_since(repository.path(), &before).unwrap();

            let changes: Vec<_> = after.git_changes_since(&before).into_iter().collect();

            assert_eq!(changes, expected);
        }
    }

    #[test]
    fn finds_the_staged_content_that_is_not_in_the_diff() {
        type Action = fn(&TemporaryRepository);
        let stage_evil: Action = |repository| {
            repository.write("a.txt", "evil\n");
            repository.git(&["add", "a.txt"]);
            repository.write("a.txt", "good\n");
        };
        let cases: [(&str, Action, &[&str]); 9] = [
            ("content that left the disk", stage_evil, &["a.txt"]),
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
            let after = take_snapshot_since(repository.path(), &before).unwrap();

            let files = orchestration::unreviewed_staged_files(
                &before,
                &after,
                &after,
                &CancelToken::new(),
            );

            assert_eq!(files.unwrap(), expected, "{name}");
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

    #[test]
    fn fails_with_the_name_of_a_nested_repository_without_commits() {
        let repository = TemporaryRepository::new();
        repository.git(&["init", "--quiet", "new"]);

        let result = take_snapshot(repository.path());

        assert_eq!(result.unwrap_err(), not_readable("new/"));
    }

    fn not_readable(path: &str) -> SnapshotError {
        SnapshotError::NotReadable {
            path: path.to_owned(),
        }
    }

    /// The filter is in the settings of the user, not of the repository.
    /// Runs the test again with a global filter that starts a program and leaves it running, without
    /// a parent. The program locks the file `left.lock` of the project while it is alive.
    fn run_with_a_filter_that_leaves_a_program(test: &str, last_command: &str) {
        let settings = TemporaryFolder::new();
        let file = settings.path().join("settings");
        let program = env!("CARGO_BIN_EXE_fake_agent").replace('\\', "/");
        let filter =
            format!("'{program}' leave-hanging-child left.lock >/dev/null; {last_command}");
        fs::write(
            &file,
            format!("[filter \"left\"]\n\tclean = \"{filter}\"\n"),
        )
        .unwrap();
        run_in_child_process(test, &[("GIT_CONFIG_GLOBAL", file.as_os_str())]);
    }

    fn repository_with_a_filtered_file() -> TemporaryRepository {
        let repository = TemporaryRepository::new();
        repository.write(".gitattributes", "*.left filter=left\n");
        repository.write(".gitignore", "left.lock\n");
        repository.write("a.left", "text\n");
        repository
    }

    fn is_locked(path: &Path) -> bool {
        fs::File::open(path).is_ok_and(|file| file.try_lock().is_err())
    }

    /// The system may take a moment to unlock the file of a program that ended.
    #[cfg(windows)]
    fn assert_the_left_program_ended(repository: &TemporaryRepository) {
        let lock = repository.path().join("left.lock");
        assert!(lock.exists(), "the filter should have run");
        let deadline = Instant::now() + Duration::from_secs(5);
        while is_locked(&lock) {
            assert!(Instant::now() < deadline, "the program is still running");
            thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn a_cancel_ends_a_git_that_is_working() {
        if !is_child_process() {
            let test = "tests::a_cancel_ends_a_git_that_is_working";
            run_with_a_filter_that_leaves_a_program(test, "sleep 50; cat");
            return;
        }

        let repository = repository_with_a_filtered_file();
        let lock = repository.path().join("left.lock");
        let cancel = CancelToken::new();

        let (result, wait) = thread::scope(|scope| {
            let snapshot = scope.spawn(|| orchestration::take_snapshot(repository.path(), &cancel));
            while !is_locked(&lock) {
                assert!(!snapshot.is_finished(), "the filter should be running");
                thread::sleep(Duration::from_millis(20));
            }
            let start = Instant::now();
            cancel.cancel();
            (snapshot.join().unwrap(), start.elapsed())
        });

        assert_eq!(result.unwrap_err(), SnapshotError::Cancelled);
        assert!(wait < Duration::from_secs(5), "{wait:?}");
        #[cfg(windows)]
        assert_the_left_program_ended(&repository);
    }

    #[test]
    fn a_program_left_by_a_filter_does_not_outlive_git() {
        if !is_child_process() {
            let test = "tests::a_program_left_by_a_filter_does_not_outlive_git";
            run_with_a_filter_that_leaves_a_program(test, "cat");
            return;
        }

        let repository = repository_with_a_filtered_file();
        let start = Instant::now();

        take_snapshot(repository.path()).unwrap();

        // The program would end by itself after one minute.
        let wait = start.elapsed();
        assert!(wait < Duration::from_secs(30), "{wait:?}");
        #[cfg(windows)]
        assert_the_left_program_ended(&repository);
    }

    /// Runs the test again with another program as `git` in the project, in the first folder of `PATH`.
    fn run_with_a_git_in_the_project(test: &str, other_folders: &OsStr) {
        let repository = TemporaryRepository::new();
        let programs = repository.path().join("bin");
        fs::create_dir(&programs).unwrap();
        let planted = programs.join(format!("git{}", env::consts::EXE_SUFFIX));
        fs::copy(env!("CARGO_BIN_EXE_fake_agent"), planted).unwrap();
        let folders = iter::once(programs).chain(env::split_paths(other_folders));
        let search_path = env::join_paths(folders).unwrap();
        run_in_child_process(
            test,
            &[
                ("PATH", &search_path),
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
