//! Where each program comes from, as the official page of its maker tells for Windows. Everything here is fixed in the
//! program: no address or command is ever read from a file, the settings or the network.

use crate::agents::SetupProgram;

/// The address of an official page or installer. Only this module makes one, so no text from outside can become one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OfficialAddress(&'static str);

impl OfficialAddress {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.0
    }

    /// An address of the computer where the test runs.
    #[cfg(all(test, windows))]
    pub(super) fn for_a_test(address: String) -> Self {
        let is_of_this_computer = |start: &&str| address.starts_with(*start);
        let starts = ["http://127.0.0.1:", "https://127.0.0.1:"];
        assert!(starts.iter().any(is_of_this_computer));
        Self(address.leak())
    }
}

/// What the user accepts by installing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Terms {
    /// As the maker calls them.
    pub name: &'static str,
    pub address: OfficialAddress,
}

/// How to install a program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recipe {
    pub maker: &'static str,
    /// The page with the instructions, to install by hand.
    pub page: OfficialAddress,
    /// Where the installer comes from.
    pub source: OfficialAddress,
    pub terms: &'static [Terms],
    /// Only when nothing in the installer asks for it.
    pub needs_no_administrator: bool,
    pub(super) method: Method,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Method {
    /// The script in [`Recipe::source`], which the page tells to give to PowerShell.
    Script,
    /// This package of the `winget` source.
    WinGet { package: &'static str },
}

/// The recipe of each program. The pages were read on 2026-12-26.
#[must_use]
pub const fn recipe_of(program: SetupProgram) -> &'static Recipe {
    match program {
        SetupProgram::Claude => &CLAUDE,
        SetupProgram::Antigravity => &ANTIGRAVITY,
        SetupProgram::Codex => &CODEX,
        SetupProgram::Git => &GIT,
    }
}

const CLAUDE: Recipe = Recipe {
    maker: "Anthropic",
    page: OfficialAddress("https://code.claude.com/docs/en/setup"),
    source: OfficialAddress("https://claude.ai/install.ps1"),
    terms: &[
        Terms {
            name: "Consumer Terms",
            address: OfficialAddress("https://www.anthropic.com/legal/consumer-terms"),
        },
        Terms {
            name: "Commercial Terms",
            address: OfficialAddress("https://www.anthropic.com/legal/commercial-terms"),
        },
    ],
    needs_no_administrator: true,
    method: Method::Script,
};

const ANTIGRAVITY: Recipe = Recipe {
    maker: "Google",
    page: OfficialAddress("https://antigravity.google/docs/cli/getting-started"),
    source: OfficialAddress("https://antigravity.google/cli/install.ps1"),
    terms: &[Terms {
        name: "Antigravity Terms",
        address: OfficialAddress("https://antigravity.google/terms"),
    }],
    needs_no_administrator: true,
    method: Method::Script,
};

const CODEX: Recipe = Recipe {
    maker: "OpenAI",
    page: OfficialAddress("https://github.com/openai/codex"),
    source: OfficialAddress("https://chatgpt.com/codex/install.ps1"),
    terms: &[Terms {
        name: "Terms of Use",
        address: OfficialAddress("https://openai.com/policies/terms-of-use/"),
    }],
    needs_no_administrator: true,
    method: Method::Script,
};

/// The package installs for the user, and Windows may still ask for an administrator.
const GIT: Recipe = Recipe {
    maker: "Git for Windows",
    page: OfficialAddress("https://git-scm.com/install/windows"),
    source: OfficialAddress("https://github.com/git-for-windows/git/releases"),
    terms: &[Terms {
        name: "GNU GPL v2",
        address: OfficialAddress("https://github.com/git-for-windows/git/blob/main/COPYING"),
    }],
    needs_no_administrator: false,
    method: Method::WinGet { package: "Git.Git" },
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_address_is_https_and_can_be_inside_of_a_quoted_text() {
        for program in SetupProgram::ALL {
            let recipe = recipe_of(program);
            let terms = recipe.terms.iter().map(|terms| terms.address);
            for address in terms.chain([recipe.page, recipe.source]) {
                let address = address.as_str();
                assert!(address.starts_with("https://"), "{address}");
                let is_plain = |character: char| {
                    character.is_ascii_alphanumeric() || "/:.-_".contains(character)
                };
                assert!(address.chars().all(is_plain), "{address}");
            }
            assert!(!recipe.terms.is_empty(), "{program:?}");
        }
    }
}
