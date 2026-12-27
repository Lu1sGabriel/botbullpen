//! The rules of the user that run commands outside of the sandbox.
//!
//! A rule that allows a command makes version 0.180.0 run it without the sandbox and without a request, also
//! in a read-only conversation, and `codex app-server` has no way to leave the rules out. They are a small
//! language, so nobody tries to find out here which ones allow.
//!
//! Reference: <https://learn.chatgpt.com/docs/agent-configuration/rules>.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::agents::AgentError;

const RULES_FOLDER: &str = "rules";
const RULES_EXTENSION: &str = "rules";

/// Refuses a read-only task when the user, or who manages the computer, has any rule.
///
/// # Errors
///
/// [`AgentError::UnsafeUserRules`] with the first file that has something more than comments, or with what
/// cannot be read.
pub(super) fn check_no_user_rules(settings_folder: &Path) -> Result<(), AgentError> {
    [Some(settings_folder.to_path_buf()), system_folder()]
        .into_iter()
        .flatten()
        .try_for_each(|folder| check_rules_in(&folder.join(RULES_FOLDER)))
}

/// Where who manages the computer puts settings for everybody.
fn system_folder() -> Option<PathBuf> {
    if cfg!(windows) {
        env::var_os("ProgramData").map(|data| PathBuf::from(data).join("OpenAI").join("Codex"))
    } else {
        Some(PathBuf::from("/etc/codex"))
    }
}

fn check_rules_in(folder: &Path) -> Result<(), AgentError> {
    let refused = |path: &Path| AgentError::UnsafeUserRules {
        path: path.to_path_buf(),
    };
    if !folder.try_exists().map_err(|_| refused(folder))? {
        return Ok(());
    }
    for item in fs::read_dir(folder).map_err(|_| refused(folder))? {
        let path = item.map_err(|_| refused(folder))?.path();
        let has_rules = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case(RULES_EXTENSION));
        if has_rules && !fs::read_to_string(&path).is_ok_and(|text| has_only_comments(&text)) {
            return Err(refused(&path));
        }
    }
    Ok(())
}

fn has_only_comments(text: &str) -> bool {
    text.lines()
        .map(str::trim)
        .all(|line| line.is_empty() || line.starts_with('#'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::repository::tests::ProjectFolder;

    fn check(files: &[(&str, &str)]) -> Result<(), AgentError> {
        let settings = ProjectFolder::new();
        for (file, text) in files {
            settings.write(file);
            fs::write(settings.path(file), text).expect("a new file");
        }
        check_rules_in(&settings.path("rules"))
    }

    #[test]
    fn a_rule_of_any_kind_is_refused() {
        for text in [
            "prefix_rule(pattern=[\"git\", \"push\"], decision=\"allow\")\n",
            "# a comment\n\nprefix_rule(pattern=[\"ls\"])",
            "x",
        ] {
            let result = check(&[("rules/empty.rules", ""), ("rules/default.rules", text)]);

            assert!(
                matches!(&result, Err(AgentError::UnsafeUserRules { path })
                    if path.ends_with("default.rules")),
                "{text}: {result:?}"
            );
        }
    }

    #[test]
    fn comments_and_other_files_are_accepted() {
        assert_eq!(check(&[]), Ok(()));
        assert_eq!(
            check(&[
                ("rules/default.rules", "# only this\n\n  # and this\n"),
                ("rules/README.md", "prefix_rule"),
            ]),
            Ok(())
        );
    }

    #[test]
    fn what_cannot_be_read_is_refused() {
        let is_a_folder = check(&[("rules/x.rules/file", "")]);
        let is_a_file = check(&[("rules", "")]);

        for result in [is_a_folder, is_a_file] {
            assert!(
                matches!(result, Err(AgentError::UnsafeUserRules { .. })),
                "{result:?}"
            );
        }
    }
}
