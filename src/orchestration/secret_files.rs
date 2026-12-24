//! The files that hold secrets and must stay out of what the program shows or sends to agents.

/// Name patterns of secret files, matched in any folder.
pub const SECRET_FILE_PATTERNS: &[&str] = &[
    ".env",
    ".env.*",
    "*.pem",
    "*.key",
    "*.p12",
    "*.pfx",
    "id_rsa*",
    "id_ed25519*",
    "*credentials*.json",
];

/// Git pathspecs that leave every secret file out of a command such as `git diff`.
///
/// They ignore case (`icase`), because on Windows and macOS `.ENV` or `KEY.PEM` hold secrets too.
#[must_use]
pub fn git_exclude_pathspecs() -> Vec<String> {
    SECRET_FILE_PATTERNS
        .iter()
        .map(|pattern| format!(":(exclude,glob,icase)**/{pattern}"))
        .collect()
}

/// Git pathspecs that select every secret file, the opposite of [`git_exclude_pathspecs`].
pub(super) fn git_secret_pathspecs() -> Vec<String> {
    SECRET_FILE_PATTERNS
        .iter()
        .map(|pattern| format!(":(glob,icase)**/{pattern}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excludes_every_secret_pattern_in_any_folder() {
        let pathspecs = git_exclude_pathspecs();

        assert!(pathspecs.contains(&":(exclude,glob,icase)**/.env".to_owned()));
        assert!(pathspecs.contains(&":(exclude,glob,icase)**/*.pem".to_owned()));
        assert_eq!(pathspecs.len(), SECRET_FILE_PATTERNS.len());
    }
}
