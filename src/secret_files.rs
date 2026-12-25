//! The files that hold secrets and must stay out of what the program shows or sends to agents.

/// Name patterns of secret files, matched in any folder. `*` stands for any text.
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

/// Whether a file with this name holds secrets. The case does not matter, because on Windows and macOS
/// `.ENV` or `KEY.PEM` hold secrets too.
pub(crate) fn is_secret_file_name(name: &str) -> bool {
    let name = name.to_lowercase();
    SECRET_FILE_PATTERNS
        .iter()
        .any(|pattern| matches_pattern(&name, pattern))
}

fn matches_pattern(name: &str, pattern: &str) -> bool {
    let Some((start, rest)) = pattern.split_once('*') else {
        return name == pattern;
    };
    name.strip_prefix(start).is_some_and(|name| {
        name.char_indices()
            .map(|(position, _)| &name[position..])
            .chain([""])
            .any(|name| matches_pattern(name, rest))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_names_of_secret_files() {
        let secret = [
            ".env",
            ".ENV",
            ".env.local",
            "a.pem",
            "B.KEY",
            "id_rsa",
            "id_rsa.pub",
            "id_ed25519_work",
            "credentials.json",
            "my-credentials-2.json",
            // The login of Claude Code, in a folder that its tools can read.
            ".credentials.json",
            "AÇÃO.PFX",
        ];
        let normal = [
            ".envrc",
            "env",
            "a.pem.txt",
            "key",
            "my_id_rsa",
            "credentials.txt",
            "credential.json",
            "",
        ];

        for name in secret {
            assert!(is_secret_file_name(name), "{name}");
        }
        for name in normal {
            assert!(!is_secret_file_name(name), "{name}");
        }
    }
}
