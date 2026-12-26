//! The words of a balloon: what an agent does, or the beginning of what it said.
//!
//! They are only made from what the agent really told, which is in its messages. What an agent thinks does not come to
//! the program, and nothing here invents it.

use std::fmt;

use botbullpen::agents::AgentKind;

use crate::clean_text::CleanText;
use crate::texts;

/// More than two short lines have, whatever the letters are. Who draws cuts the rest, because only there the width of a
/// letter is known.
const MOST_LETTERS: usize = 90;

#[derive(Clone, PartialEq, Eq)]
pub enum Words {
    /// It uses a tool.
    Doing {
        /// Of the program.
        action: &'static str,
        /// From the agent: the file, the command or what it searches. Empty when it did not tell.
        what: CleanText,
    },
    /// Everything is from the agent.
    Said(CleanText),
}

/// Never the words: a [`Scene`](super::Scene) can be printed, and what an agent says cannot.
impl fmt::Debug for Words {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Doing { action, .. } => action,
            Self::Said(_) => "Said",
        })
    }
}

/// What the summary of a tool is, as the core tells it.
#[derive(Clone, Copy)]
enum Summary {
    File,
    /// A search, with the folder after it when there is one.
    Pattern,
    /// The same, for words that are searched inside of the files.
    Text,
    /// A command, or the title that the agent gives to what it does.
    Line,
}

impl Words {
    /// `None` when there is nothing to read in it.
    pub(super) fn said(text: &CleanText) -> Option<Self> {
        let short = text.shortened(beginning_of_the_text);
        (!short.as_str().is_empty()).then_some(Self::Said(short))
    }

    /// A tool that is not known has its own name, because nobody knows what it does.
    pub(super) fn doing(agent: AgentKind, tool: &CleanText, summary: &CleanText) -> Self {
        let Some((action, kind)) = known_tool(agent, tool.as_str()) else {
            return Self::Doing {
                action: texts::USING,
                what: tool.shortened(first_line),
            };
        };
        let what = summary.shortened(|summary| match kind {
            Summary::File => first_line(name_of_the_file(summary)),
            Summary::Pattern => first_line(without_the_folder(summary)),
            Summary::Text => {
                let searched = first_line(without_the_folder(summary));
                if searched.is_empty() {
                    searched
                } else {
                    format!("\"{searched}\"")
                }
            }
            Summary::Line => first_line(summary),
        });
        Self::Doing { action, what }
    }

    /// How much there is to read.
    pub(super) fn letters(&self) -> usize {
        match self {
            Self::Doing { action, what } => action.chars().count() + what.as_str().chars().count(),
            Self::Said(text) => text.as_str().chars().count(),
        }
    }
}

/// The tools that the adapters of the core know: the names of Claude, and for Gemini the kinds of its protocol, which the
/// core tells when a tool call has no name.
fn known_tool(agent: AgentKind, name: &str) -> Option<(&'static str, Summary)> {
    Some(match (agent, name) {
        (AgentKind::Claude, "Read") | (AgentKind::Gemini, "read") => {
            (texts::READING, Summary::File)
        }
        (AgentKind::Claude, "Write") => (texts::WRITING, Summary::File),
        (AgentKind::Claude, "Edit") | (AgentKind::Gemini, "edit") => {
            (texts::EDITING, Summary::File)
        }
        (AgentKind::Claude, "Bash") | (AgentKind::Gemini, "execute") => {
            (texts::RUNNING_A_COMMAND, Summary::Line)
        }
        (AgentKind::Claude, "Glob") => (texts::SEARCHING, Summary::Pattern),
        (AgentKind::Claude, "Grep") => (texts::SEARCHING, Summary::Text),
        (AgentKind::Gemini, "search") => (texts::SEARCHING, Summary::Line),
        (AgentKind::Gemini, "delete") => (texts::DELETING, Summary::File),
        (AgentKind::Gemini, "move") => (texts::MOVING, Summary::Line),
        (AgentKind::Gemini, "fetch") => (texts::FETCHING, Summary::Line),
        _ => return None,
    })
}

/// The last part of a path. A title with other words, which Gemini may give, stays whole.
fn name_of_the_file(summary: &str) -> &str {
    let is_a_title = summary.contains(' ') && !summary.contains(['/', '\\']);
    if is_a_title || summary.starts_with('{') {
        return summary;
    }
    let path = summary.trim_end_matches(['/', '\\']);
    let start = path
        .char_indices()
        // The code of a character that cannot be seen starts with this bar, and it is a part of the name.
        .rfind(|(index, letter)| {
            *letter == '/' || (*letter == '\\' && !path[*index..].starts_with("\\u{"))
        })
        .map_or(0, |(index, bar)| index + bar.len_utf8());
    &path[start..]
}

/// The core tells the folder of a search after it, inside of parentheses. A pattern may have parentheses of its own, so
/// only what is surely a path leaves.
fn without_the_folder(summary: &str) -> &str {
    summary
        .strip_suffix(')')
        .and_then(|summary| summary.rsplit_once(" ("))
        .filter(|(_, folder)| folder.contains(['/', '\\']) && !folder.contains('\n'))
        .map_or(summary, |(pattern, _)| pattern)
}

fn first_line(text: &str) -> String {
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let mut short = FewWords::default();
    for word in lines.next().unwrap_or_default().split_whitespace() {
        if !short.add(word) {
            return short.cut();
        }
    }
    if lines.next().is_some() {
        short.cut()
    } else {
        short.text
    }
}

/// The first sentence. A title of Markdown alone would tell little, so it only counts when there is nothing else.
fn beginning_of_the_text(text: &str) -> String {
    let without_titles = first_sentence(text, |line| line.starts_with('#'));
    if without_titles.is_empty() {
        first_sentence(text, |_| false)
    } else {
        without_titles
    }
}

fn first_sentence(text: &str, is_left_out: impl Fn(&str) -> bool) -> String {
    let mut short = FewWords::default();
    for line in text.lines().map(str::trim) {
        // Two points introduce what comes after them.
        let goes_on = short.text.is_empty() || short.text.ends_with(':');
        let (line, is_an_item) = without_the_mark_of_a_list(line);
        if !goes_on && (line.is_empty() || is_an_item) {
            break;
        }
        if is_left_out(line) || is_only_a_drawing(line) {
            continue;
        }
        for word in line.split_whitespace() {
            if !short.add(&without_marks(word)) {
                return short.cut();
            }
            if ends_a_sentence(word) {
                return short.text;
            }
        }
    }
    short.text
}

/// A number stays, because it is also what the agent wrote.
fn without_the_mark_of_a_list(line: &str) -> (&str, bool) {
    for mark in ["- ", "* ", "+ ", "> "] {
        if let Some(item) = line.strip_prefix(mark) {
            return (item.trim_start(), true);
        }
    }
    let first = line.split_whitespace().next().unwrap_or_default();
    (line, is_the_number_of_an_item(first))
}

fn is_the_number_of_an_item(word: &str) -> bool {
    word.strip_suffix(['.', ')']).is_some_and(|number| {
        !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
    })
}

/// The line around a piece of code, or between two parts of a text.
fn is_only_a_drawing(line: &str) -> bool {
    line.starts_with("```") || (line.len() > 2 && line.bytes().all(|byte| b"-*_=".contains(&byte)))
}

/// Without what Markdown puts around a word. Between grave accents everything counts, as in `**/*.rs`.
fn without_marks(word: &str) -> String {
    if word.contains('`') {
        word.replace('`', "")
    } else {
        word.trim_start_matches('#').replace("**", "")
    }
}

fn ends_a_sentence(word: &str) -> bool {
    word.trim_end_matches(['"', '\'', '”', '»', ')', '*', '_', '`'])
        .ends_with(['.', '!', '?', '…'])
        && !is_the_number_of_an_item(word)
}

/// Whole words, as many as a balloon may need.
#[derive(Default)]
struct FewWords {
    text: String,
    letters: usize,
}

impl FewWords {
    /// `false` when there is no space for it.
    fn add(&mut self, word: &str) -> bool {
        let space = usize::from(self.letters > 0);
        let free = MOST_LETTERS.saturating_sub(self.letters + space);
        // An enormous one is not counted to its end.
        let letters = word.chars().take(MOST_LETTERS + 1).count();
        if letters > free {
            if self.letters == 0 {
                self.text.extend(word.chars().take(MOST_LETTERS));
            }
            return false;
        }
        if letters > 0 {
            if space > 0 {
                self.text.push(' ');
            }
            self.text.push_str(word);
            self.letters += space + letters;
        }
        true
    }

    fn cut(mut self) -> String {
        if !self.text.is_empty() && !self.text.ends_with('…') {
            self.text.push('…');
        }
        self.text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clean_text::LONGEST_ENTRY_BYTES;

    fn clean(text: &str) -> CleanText {
        CleanText::readable(text, LONGEST_ENTRY_BYTES)
    }

    fn said(text: &str) -> String {
        match Words::said(&clean(text)) {
            Some(Words::Said(text)) => text.as_str().to_owned(),
            Some(Words::Doing { .. }) => panic!("it said it"),
            None => String::new(),
        }
    }

    fn doing(agent: AgentKind, tool: &str, summary: &str) -> String {
        match Words::doing(agent, &CleanText::name(tool), &clean(summary)) {
            Words::Doing { action, what } => format!("{action} {}", what.as_str()),
            Words::Said(_) => panic!("it is a tool"),
        }
    }

    #[test]
    fn each_tool_of_the_core_has_its_short_line() {
        use AgentKind::{Claude, Gemini};
        for (agent, tool, summary, expected) in [
            (
                Claude,
                "Read",
                r"C:\projects\site\src\login.rs",
                "Lendo login.rs",
            ),
            (Claude, "Read", "src/login.rs", "Lendo login.rs"),
            (
                Claude,
                "Write",
                "notas da reunião.md",
                "Escrevendo notas da reunião.md",
            ),
            (Claude, "Edit", "web/app.css", "Editando app.css"),
            (Claude, "Bash", "cargo test", "Rodando cargo test"),
            (
                Claude,
                "Bash",
                "cat <<'FIM'\num\nFIM",
                "Rodando cat <<'FIM'…",
            ),
            (Claude, "Glob", "**/*.rs", "Procurando **/*.rs"),
            (Claude, "Grep", "senha", "Procurando \"senha\""),
            (
                Claude,
                "Grep",
                "senha (C:\\site\\src)",
                "Procurando \"senha\"",
            ),
            // This one is a part of what it searches.
            (Claude, "Grep", "fn (a|b)", "Procurando \"fn (a|b)\""),
            (Gemini, "read", "src/login.rs", "Lendo login.rs"),
            (Gemini, "edit", "src/login.rs", "Editando login.rs"),
            (Gemini, "delete", "src/velho.rs", "Apagando velho.rs"),
            (Gemini, "execute", "cargo test", "Rodando cargo test"),
            (Gemini, "search", "senha", "Procurando senha"),
            (Gemini, "read", "Ler o arquivo", "Lendo Ler o arquivo"),
            // The names of one are not the ones of the other, and what is not known only has its name.
            (Gemini, "Read", "x", "Usando Read"),
            (
                Claude,
                "mcp__shell__run",
                "{\"command\":\"ls\"}",
                "Usando mcp__shell__run",
            ),
            (Gemini, "think", "algo", "Usando think"),
            (Claude, "Read", "", "Lendo "),
            (
                Claude,
                "Read",
                "{\"path\":\"a/b\"}",
                "Lendo {\"path\":\"a/b\"}",
            ),
        ] {
            assert_eq!(doing(agent, tool, summary), expected);
        }
    }

    /// A bar of a code would cut the name in the middle, and hide that something is there.
    #[test]
    fn the_code_of_a_character_stays_in_the_name_of_a_file() {
        assert_eq!(
            doing(AgentKind::Claude, "Read", "C:\\site\\a\u{202e}sr.exe"),
            "Lendo a\\u{202e}sr.exe"
        );
    }

    #[test]
    fn a_text_gives_its_first_sentence() {
        for (text, expected) in [
            ("Vou ler o projeto. Depois planejo.", "Vou ler o projeto."),
            ("Pronto! Terminei.", "Pronto!"),
            ("Ele disse \"não.\" E saiu.", "Ele disse \"não.\""),
            ("Uma linha\nque continua. Outra.", "Uma linha que continua."),
            ("Um parágrafo\n\noutro", "Um parágrafo"),
            (
                "O arquivo main.rs tem 2.5 KB de código",
                "O arquivo main.rs tem 2.5 KB de código",
            ),
            (
                "Plano:\n\n1. Escrever a tela.\n2. Testar.",
                "Plano: 1. Escrever a tela.",
            ),
            (
                "# Plano\n\n- Corrigir o login\n- Testar",
                "Corrigir o login",
            ),
            ("## **Só um título**", "Só um título"),
            ("Mudei **só** o `app.css`.", "Mudei só o app.css."),
            ("Veja `**/*.rs` e nada mais", "Veja **/*.rs e nada mais"),
            ("---\n```rust\nfn main() {}\n```", "fn main() {}"),
            (" \n\t\n", ""),
            ("```", ""),
        ] {
            assert_eq!(said(text), expected, "{text}");
        }
    }

    #[test]
    fn a_long_text_is_cut_after_a_word() {
        let text = said(&"palavra ".repeat(1_000));
        assert!(text.ends_with("palavra…"), "{text}");
        assert!(text.chars().count() <= MOST_LETTERS + 1);

        let one_word = said(&"á".repeat(20_000));
        assert_eq!(one_word.chars().count(), MOST_LETTERS + 1);
        assert!(one_word.ends_with('…'));
    }

    /// The same rule of the panel: what could deceive appears as its code, and never takes effect.
    #[test]
    fn strange_characters_are_the_ones_of_the_clean_text() {
        let text = said("a\u{202e}b\u{7}c\rd \u{5e9}\u{5dc}");
        assert_eq!(text, "a\\u{202e}b\\u{7}c\\u{d}d \u{5e9}\u{5dc}");
    }

    #[test]
    fn what_an_agent_told_is_never_printed() {
        let words = [
            Words::said(&clean("segredo")).unwrap(),
            Words::doing(
                AgentKind::Claude,
                &CleanText::name("Read"),
                &clean("segredo"),
            ),
        ];
        assert!(!format!("{words:?}").contains("segredo"));
    }
}
