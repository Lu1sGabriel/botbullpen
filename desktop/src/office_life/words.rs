//! The words of a balloon: what an agent does, or the beginning of what it said.
//!
//! They are only made from what the agent really told, which is in its messages. What an agent thinks does not come to
//! the program, and nothing here invents it.

use std::fmt;

use botbullpen::agents::AgentKind;

use super::code_in_a_text::{LineStart, lines_without_code};
use super::ordinary_words::{
    UserNames, are_words, is_a_file, is_an_ending, is_only_marks, last_name, ordinary_parts,
    site_of,
};
use crate::clean_text::CleanText;
use crate::texts;

/// More than two short lines have, whatever the letters are. Who draws cuts the rest, because only there the width of a
/// letter is known.
const MOST_LETTERS: usize = 90;
/// In the place of what is not surely ordinary. Without it, "Use `cargo test --all` para testar" would say something else.
const LEFT_OUT: &str = "…";

#[derive(Clone, PartialEq, Eq)]
pub enum Words {
    /// It uses a tool.
    Doing {
        /// Of the program.
        action: &'static str,
        /// From the agent: the file, the program that runs or the site. Empty when it did not tell, or when it could be
        /// something that not everybody who sees the screen may read.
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

/// What the summary of a tool is, as the core tells it. Any of them may carry a secret, and a balloon is seen by whoever
/// looks at the screen, so only a part with a known form gets there. The panel of the person has the whole text.
#[derive(Clone, Copy)]
enum Summary {
    Path,
    /// A path too, or a title that the agent wrote.
    PathOrTitle,
    /// One or more, with ", " between them.
    Paths,
    /// The names of files that are searched, with the folder after it when there is one.
    Pattern,
    Command,
    Address,
    /// Of a tool, after the one of its server when there is one.
    ToolName,
    /// Nothing of it has a known form.
    FreeText,
}

/// What is told about a tool.
struct KnownTool {
    /// Before the part of the summary that can be shown.
    action: &'static str,
    /// When no part of it can be shown.
    whole_action: &'static str,
    summary: Summary,
}

/// The programs whose name can be in a balloon, each one with the second words that can go with it. The name of any other
/// one could be a path, a password or the beginning of a script.
const PROGRAMS: [(&str, &[&str]); 24] = [
    (
        "cargo",
        &["build", "check", "clippy", "doc", "fmt", "run", "test"],
    ),
    ("git", &["add", "commit", "diff", "log", "show", "status"]),
    ("npm", &["ci", "install", "test"]),
    ("pnpm", &["install", "test"]),
    ("yarn", &["install", "test"]),
    ("npx", &[]),
    ("node", &[]),
    ("deno", &["test"]),
    ("bun", &["test"]),
    ("python", &[]),
    ("python3", &[]),
    ("pytest", &[]),
    ("pip", &["install"]),
    ("go", &["build", "test"]),
    ("dotnet", &["build", "test"]),
    ("mvn", &["test"]),
    ("gradle", &["build", "test"]),
    ("make", &[]),
    ("docker", &["build"]),
    ("ls", &[]),
    ("cat", &[]),
    ("grep", &[]),
    ("rg", &[]),
    ("curl", &[]),
];

impl Words {
    /// `None` when there is nothing to read in it.
    pub(super) fn said(text: &CleanText, user: &UserNames) -> Option<Self> {
        let short = text.shortened(|text| beginning_of_the_text(text, user));
        (!short.as_str().is_empty()).then_some(Self::Said(short))
    }

    /// A tool that is not known has its own name, because nobody knows what it does.
    pub(super) fn doing(
        agent: AgentKind,
        tool: &CleanText,
        summary: &CleanText,
        user: &UserNames,
    ) -> Self {
        let Some(known) = known_tool(agent, tool.as_str()) else {
            let name = Some(tool.as_str())
                .filter(|name| is_the_name_of_a_tool(name) && !user.are_in(name));
            let what = tool.shortened(|_| name.map_or_default(as_one_word));
            let action = if name.is_some() {
                texts::USING
            } else {
                texts::USING_A_TOOL
            };
            return Self::Doing { action, what };
        };
        let part = known
            .summary
            .part_that_can_be_shown(summary.as_str())
            .filter(|part| !user.are_in(part));
        let action = if part.is_some() {
            known.action
        } else {
            known.whole_action
        };
        Self::Doing {
            action,
            what: summary.shortened(|_| part.unwrap_or_default()),
        }
    }

    /// How much there is to read.
    pub(super) fn letters(&self) -> usize {
        match self {
            Self::Doing { action, what } => action.chars().count() + what.as_str().chars().count(),
            Self::Said(text) => text.as_str().chars().count(),
        }
    }
}

impl Summary {
    fn part_that_can_be_shown(self, summary: &str) -> Option<String> {
        match self {
            // A title is a sentence.
            Self::PathOrTitle if summary.contains(char::is_whitespace) => None,
            Self::Path | Self::PathOrTitle => Some(last_name(summary))
                .filter(|name| is_a_file(name))
                .map(as_one_word),
            Self::Paths => {
                let mut names = summary.split(", ").map(last_name);
                let is_only_one = names.clone().count() == 1;
                let name = as_one_word(names.find(|name| is_a_file(name))?);
                Some(if is_only_one {
                    name
                } else {
                    format!("{name} {LEFT_OUT}")
                })
            }
            Self::Pattern => ending_of_the_files(summary).map(|ending| format!("*.{ending}")),
            Self::Command => known_command(summary),
            Self::Address => site_of(summary).map(as_one_word),
            Self::ToolName => summary
                .rsplit(": ")
                .next()
                .filter(|name| is_the_name_of_a_tool(name))
                .map(as_one_word),
            Self::FreeText => None,
        }
    }
}

/// The tools that the adapters of the core know: the names of Claude, the kinds of item of Codex, and for Gemini the kinds
/// of its protocol, which the core tells when a tool call has no name.
fn known_tool(agent: AgentKind, name: &str) -> Option<KnownTool> {
    use AgentKind::{Claude, Codex, Gemini};
    let path = if agent == Claude {
        Summary::Path
    } else {
        Summary::PathOrTitle
    };
    let (action, whole_action, summary) = match (agent, name) {
        (Claude, "Read") | (Gemini, "read") => (texts::READING, texts::READING_A_FILE, path),
        (Claude, "Write") => (texts::WRITING, texts::WRITING_A_FILE, path),
        (Claude, "Edit") | (Gemini, "edit") => (texts::EDITING, texts::EDITING_A_FILE, path),
        (Gemini, "delete") => (texts::DELETING, texts::DELETING_A_FILE, path),
        (Gemini, "move") => (texts::MOVING, texts::MOVING_A_FILE, Summary::FreeText),
        (Codex, "fileChange") => (texts::EDITING, texts::EDITING_A_FILE, Summary::Paths),
        (Codex, "imageView") => (texts::READING, texts::READING_A_FILE, Summary::Path),
        (Claude, "Bash") | (Codex, "commandExecution") | (Gemini, "execute") => {
            (texts::RUNNING, texts::RUNNING_A_COMMAND, Summary::Command)
        }
        (Claude, "Glob") => (
            texts::SEARCHING,
            texts::SEARCHING_FOR_FILES,
            Summary::Pattern,
        ),
        // Who looks for a leaked password searches for the password.
        (Claude, "Grep") | (Gemini, "search") => (
            texts::SEARCHING,
            texts::SEARCHING_FOR_A_TEXT,
            Summary::FreeText,
        ),
        (Codex, "webSearch") => (
            texts::SEARCHING,
            texts::SEARCHING_THE_WEB,
            Summary::FreeText,
        ),
        (Codex, "mcpToolCall" | "dynamicToolCall") => {
            (texts::USING, texts::USING_A_TOOL, Summary::ToolName)
        }
        (Gemini, "fetch") => (texts::FETCHING, texts::FETCHING_A_PAGE, Summary::Address),
        _ => return None,
    };
    Some(KnownTool {
        action,
        whole_action,
        summary,
    })
}

/// A server of tools gives the names, and it may put anything there.
fn is_the_name_of_a_tool(name: &str) -> bool {
    let parts: Vec<&str> = name
        .split(['_', '-', '.', ':', '/'])
        .filter(|part| !part.is_empty())
        .collect();
    !parts.is_empty() && are_words(&parts)
}

/// Of a search such as `**/*.rs`. The core may tell the folder after it, inside of parentheses.
fn ending_of_the_files(summary: &str) -> Option<&str> {
    let pattern = summary.split_whitespace().next()?;
    let ending = last_name(pattern).strip_prefix("*.")?;
    is_an_ending(ending).then_some(ending)
}

/// Only words of [`PROGRAMS`], whatever comes after them.
fn known_command(command: &str) -> Option<String> {
    let mut words = command.lines().next()?.split_whitespace();
    let first = words.next()?;
    let (program, seconds) = PROGRAMS.iter().find(|(name, _)| *name == first)?;
    let second = words.next().filter(|second| seconds.contains(second));
    Some(match second {
        Some(second) => format!("{program} {second}"),
        None => (*program).to_owned(),
    })
}

fn as_one_word(text: &str) -> String {
    let mut short = FewWords::default();
    if !short.add(text) {
        short.cut();
    }
    short.text
}

/// The first sentence. A title of Markdown alone would tell little, so it only counts when there is nothing else.
fn beginning_of_the_text(text: &str, user: &UserNames) -> String {
    let lines = lines_without_code(text);
    let without_titles = first_sentence(&lines, false, user);
    if without_titles.is_empty() {
        first_sentence(&lines, true, user)
    } else {
        without_titles
    }
}

/// `#123` is not one, but the number of something.
fn title_of(line: &str) -> Option<&str> {
    let words = line.strip_prefix('#')?.trim_start_matches('#');
    (words.is_empty() || words.starts_with(' ')).then_some(words)
}

fn first_sentence(lines: &[Option<String>], has_titles: bool, user: &UserNames) -> String {
    let mut words: Vec<&str> = Vec::new();
    for line in lines {
        // Two points introduce what comes after them, and say nothing without it.
        let is_an_introduction = words.last().is_some_and(|word| ends_with(word, &[':']));
        let line = line.as_deref().map(LineStart::of);
        let begins_another = line
            .as_ref()
            .is_none_or(|line| line.text.is_empty() || line.is_an_item);
        if begins_another && !is_an_introduction {
            if let Some(sentence) = sentence_of(&words, user) {
                return sentence;
            }
            words.clear();
        }
        let Some(LineStart { text, .. }) = line else {
            words.clear();
            continue;
        };
        let title = title_of(text);
        if is_only_marks(text) || (title.is_some() && !has_titles) {
            continue;
        }
        for word in title.unwrap_or(text).split_whitespace() {
            words.push(word);
            if ends_with(word, &['.', '!', '?', '…']) {
                if let Some(sentence) = sentence_of(&words, user) {
                    return sentence;
                }
                words.clear();
            }
        }
    }
    sentence_of(&words, user).unwrap_or_default()
}

/// Before the marks that close what is around it.
fn ends_with(word: &str, points: &[char]) -> bool {
    word.trim_end_matches(['"', '\'', '”', '»', ')', ']', '>', '*', '_', '`'])
        .ends_with(points)
}

/// `None` when too little of it can be shown: "Rodei …" says nothing.
fn sentence_of(words: &[&str], user: &UserNames) -> Option<String> {
    let mut short = FewWords::default();
    let (mut ordinary, mut left_out) = (0, 0);
    for (word, shown) in words.iter().zip(ordinary_parts(words, user)) {
        if shown.is_none() && short.text.ends_with(LEFT_OUT) {
            continue;
        }
        left_out += usize::from(shown.is_none());
        ordinary += usize::from(shown.is_some() && !is_only_marks(word));
        if !short.add(shown.as_deref().unwrap_or(LEFT_OUT)) {
            short.cut();
            break;
        }
    }
    (ordinary > left_out).then_some(short.text)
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

    fn cut(&mut self) {
        if !self.text.ends_with(LEFT_OUT) {
            self.text.push_str(LEFT_OUT);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::ffi::OsString;
    use std::path::Path;

    use super::*;
    use crate::clean_text::LONGEST_ENTRY_BYTES;

    fn clean(text: &str) -> CleanText {
        CleanText::readable(text, LONGEST_ENTRY_BYTES)
    }

    fn user(folder: &str) -> UserNames {
        UserNames::of_folders([OsString::from(folder)])
    }

    fn said(text: &str) -> String {
        said_with(&user("/home/luis"), text)
    }

    fn said_with(user: &UserNames, text: &str) -> String {
        match Words::said(&clean(text), user) {
            Some(Words::Said(text)) => text.as_str().to_owned(),
            Some(Words::Doing { .. }) => panic!("it said it"),
            None => String::new(),
        }
    }

    fn doing(agent: AgentKind, tool: &str, summary: &str) -> String {
        doing_with(&user("/home/luis"), agent, tool, summary)
    }

    fn doing_with(user: &UserNames, agent: AgentKind, tool: &str, summary: &str) -> String {
        match Words::doing(agent, &CleanText::name(tool), &clean(summary), user) {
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
            (Claude, "Bash", "git push --force", "Rodando git"),
            (Claude, "Bash", "npm test -- --watch", "Rodando npm test"),
            (Claude, "Bash", "cat <<'FIM'\num\nFIM", "Rodando cat"),
            (Claude, "Glob", "**/*.rs", "Procurando *.rs"),
            (Claude, "Glob", "*.rs (C:\\site\\src)", "Procurando *.rs"),
            (Claude, "Glob", "**/*", "Procurando arquivos "),
            (Claude, "Grep", "login", "Procurando um texto "),
            (Gemini, "read", "src/login.rs", "Lendo login.rs"),
            (Gemini, "edit", "src/login.rs", "Editando login.rs"),
            (Gemini, "delete", "src/velho.rs", "Apagando velho.rs"),
            (Gemini, "move", "a.rs -> b.rs", "Movendo um arquivo "),
            (Gemini, "execute", "cargo test", "Rodando cargo test"),
            (Gemini, "search", "login", "Procurando um texto "),
            (
                Gemini,
                "fetch",
                "https://docs.rs/egui/latest",
                "Buscando docs.rs",
            ),
            (
                Gemini,
                "fetch",
                "Ler http://localhost:8080/a",
                "Buscando localhost",
            ),
            (
                Gemini,
                "fetch",
                "https://eu:senha@site.com:8080/a",
                "Buscando site.com",
            ),
            (Gemini, "read", "Ler o arquivo", "Lendo um arquivo "),
            // The names of one are not the ones of the other, and what is not known only has its name.
            (Gemini, "Read", "x", "Usando Read"),
            (
                Claude,
                "mcp__shell__run",
                "{\"command\":\"ls\"}",
                "Usando mcp__shell__run",
            ),
            (Gemini, "think", "algo", "Usando think"),
            (Claude, "Read", "", "Lendo um arquivo "),
            (Claude, "Read", "{\"path\":\"a/b\"}", "Lendo um arquivo "),
        ] {
            assert_eq!(doing(agent, tool, summary), expected);
        }
    }

    #[test]
    fn each_tool_of_codex_has_its_short_line() {
        for (tool, summary, expected) in [
            ("commandExecution", "cargo test", "Rodando cargo test"),
            ("commandExecution", "docker login casa", "Rodando docker"),
            ("commandExecution", "", "Rodando um comando "),
            (
                "fileChange",
                r"C:\meu site\src\login.rs",
                "Editando login.rs",
            ),
            ("fileChange", "a/login.rs, b/tela.rs", "Editando login.rs …"),
            ("fileChange", "a/x=9, b/tela.rs", "Editando tela.rs …"),
            ("fileChange", "a/x=9, b/x=8", "Editando um arquivo "),
            ("fileChange", "", "Editando um arquivo "),
            ("imageView", r"C:\site\tela.png", "Lendo tela.png"),
            ("webSearch", "a senha é casa", "Pesquisando na internet "),
            ("mcpToolCall", "github: create_issue", "Usando create_issue"),
            ("mcpToolCall", "x: xkcdqwrtyplm", "Usando uma ferramenta "),
            ("dynamicToolCall", "open_page", "Usando open_page"),
            ("dynamicToolCall", "", "Usando uma ferramenta "),
        ] {
            assert_eq!(doing(AgentKind::Codex, tool, summary), expected);
        }
        let user = user("/home/joana");
        for (tool, summary) in [
            ("fileChange", "a/joana.rs, b/x.rs"),
            ("mcpToolCall", "joana: joana"),
        ] {
            let shown = doing_with(&user, AgentKind::Codex, tool, summary);
            assert!(!shown.contains("joana"), "{shown}");
        }
    }

    /// Whoever sees the screen reads a balloon, and only the panel has the whole command.
    #[test]
    fn no_secret_gets_to_a_balloon() {
        use AgentKind::{Claude, Gemini};
        const SECRET: &str = "sk-Inventado123";
        let commands = [
            format!("TOKEN={SECRET} curl https://site.com"),
            SECRET.to_owned(),
            format!("{SECRET} --help"),
            format!("\"{SECRET}\" test"),
            format!("'cargo' {SECRET}"),
            format!("/home/{SECRET}/run.sh"),
            format!("C:\\{SECRET}\\cargo test"),
            format!("cargo {SECRET}"),
            format!("cargo test {SECRET}"),
            format!("cargo --token {SECRET} publish"),
            format!("git clone https://eu:{SECRET}@site.com/a"),
            format!("git -c http.extraHeader={SECRET} fetch"),
            format!("git commit -m {SECRET}"),
            format!("curl --password {SECRET}"),
            format!("curl -H \"Authorization: {SECRET}\" x"),
            format!("cargo;{SECRET}"),
            format!("cargo\n{SECRET}"),
            format!("\n{SECRET}"),
            format!("$env:TOKEN='{SECRET}'; npm test"),
            format!("export TOKEN={SECRET}"),
            format!("echo {SECRET} | docker login"),
            format!("{{\"other\":\"{SECRET}\"}}"),
        ];
        let addresses = [
            format!("https://eu:{SECRET}@site.com/a"),
            format!("https://{SECRET}@site.com"),
            format!("https://eu:12/{SECRET}@site.com"),
            format!("https://site.com/{SECRET}"),
            format!("https://site.com?token={SECRET}"),
            format!("https://site.com#{SECRET}"),
            format!("https://site.com:80{SECRET}/"),
            format!("https://site.com\\{SECRET}"),
            format!("Buscar {SECRET} em https://site.com"),
            SECRET.to_owned(),
            format!("site.com/{SECRET}"),
        ];
        let searches = [
            SECRET.to_owned(),
            format!("**/{SECRET}*"),
            format!("*.{SECRET}"),
            format!("*.rs (C:\\{SECRET})"),
            format!("{SECRET}/*.rs"),
            format!("{SECRET} (C:\\site)"),
        ];
        let files = [
            format!("C:\\{SECRET}\\login.rs"),
            format!("https://site.com/{SECRET}"),
            format!("a/login.rs?token={SECRET}"),
            format!("a/TOKEN={SECRET}"),
            format!("{{\"path\":\"{SECRET}\"}}"),
        ];
        let titles = [
            format!("Ler com a senha {SECRET}"),
            format!("{SECRET} -> login.rs"),
        ];
        let tools_and_summaries = [
            (Claude, &["Bash"][..], &commands[..]),
            (Gemini, &["execute"], &commands),
            (Gemini, &["fetch"], &addresses),
            (Claude, &["Glob", "Grep"], &searches),
            (Gemini, &["search"], &searches),
            (Claude, &["Read", "Write", "Edit"], &files),
            (Gemini, &["read", "edit", "delete", "move"], &files),
            (
                Gemini,
                &[
                    "read", "edit", "delete", "move", "search", "fetch", "execute",
                ],
                &titles,
            ),
            (Claude, &["mcp__shell__run", "WebFetch"], &commands),
        ];
        for (agent, tools, summaries) in tools_and_summaries {
            for tool in tools {
                for summary in summaries {
                    let shown = doing(agent, tool, summary);
                    assert!(!shown.contains("nventado"), "{tool} {summary}: {shown}");
                }
            }
        }
        assert_eq!(
            doing(Gemini, &format!("run TOKEN={SECRET}"), ""),
            "Usando uma ferramenta "
        );
        // Known limits: a secret that is itself an ordinary word, and a command made of them, in a normal sentence.
        for code in &commands {
            for text in [
                format!("Rodei:\n```bash\n{code}\n```\nTudo passou."),
                format!("Rodei:\n\n~~~\n{code}\n~~~\n\nTudo passou."),
                format!("Rodei:\n```\n{code}"),
                format!("```sh\n{code}\n```"),
                format!("1. Rodei:\n   ```sh\n   {code}\n   ```"),
                format!("- ```sh\n  {code}\n  ```"),
                format!("> ```sh\n> {code}\n> ```"),
                format!("Rodei: ```sh\n{code}\n\n{code}\n```"),
                format!("Rodei:\n````md\n```\n{code}\n```\n{code}\n````"),
                format!("Rodei:\n\n    {}", code.replace('\n', "\n    ")),
                format!("Rodei `{code}` e passou."),
                format!("Rodei {code} e passou."),
                format!("Rodei `{code}"),
                format!("Rodei ``{code}`` e passou."),
                format!("**`{code}`**"),
            ] {
                assert!(!said(&text).contains("nventado"), "{text}: {}", said(&text));
            }
        }
    }

    /// What is not of the form that is expected says what is done, in words of the program.
    #[test]
    fn a_command_that_is_not_known_has_no_word_of_the_agent() {
        for command in [
            "",
            "  ",
            "./run.sh",
            "A=1 cargo test",
            "\"cargo\" test",
            "Cargo test",
        ] {
            for (agent, tool) in [(AgentKind::Claude, "Bash"), (AgentKind::Gemini, "execute")] {
                assert_eq!(doing(agent, tool, command), "Rodando um comando ");
            }
        }
    }

    /// It could look like another file.
    #[test]
    fn a_file_with_the_code_of_a_character_has_no_name() {
        assert_eq!(
            doing(AgentKind::Claude, "Read", "C:\\site\\a\u{202e}sr.exe"),
            "Lendo um arquivo "
        );
    }

    #[track_caller]
    fn assert_said(cases: &[(&str, &str)]) {
        for (text, expected) in cases {
            assert_eq!(said(text), *expected, "{text}");
        }
    }

    #[test]
    fn a_text_gives_its_first_sentence() {
        assert_said(&[
            ("Vou ler o projeto. Depois planejo.", "Vou ler o projeto."),
            ("Pronto! Terminei.", "Pronto!"),
            ("Ele disse \"não.\" E saiu.", "Ele disse \"não.\""),
            ("Uma linha\nque continua. Outra.", "Uma linha que continua."),
            ("Um parágrafo\n\noutro", "Um parágrafo"),
            (
                "Plano:\n\n1. Escrever a tela.\n2. Testar.",
                "Plano: Escrever a tela.",
            ),
            (
                "# Plano\n\n- Corrigir o login\n- Testar",
                "Corrigir o login",
            ),
            ("## **Só um título**", "Só um título"),
            (
                "**Pronto**, (**já**) **\"foi\"** ok",
                "Pronto, (já) \"foi\" ok",
            ),
            ("***Feito.*** Depois testo.", "Feito."),
            ("---\nPronto.", "Pronto."),
            (" \n\t\n", ""),
            ("```", ""),
            ("---", ""),
            ("", ""),
        ]);
    }

    /// The first ones showed a secret, a command or the name of the user in a version of before.
    const SHOWN: &[(&str, &str)] = &[
        (
            r"Editei `C:\Users\Luis\.ssh\config` agora.",
            "Editei … agora.",
        ),
        ("Veja </home/joao/projeto/app.rs>.", "Veja <app.rs>."),
        ("A pasta é [aqui](</home/joao>).", "A pasta é …"),
        (r"\\nas\dados\Users\Luis", ""),
        (r"A pasta é \\nas\dados\Users\Luis", "A pasta é …"),
        ("/cygdrive/c/Users/Luis", ""),
        ("A pasta é /cygdrive/c/Users/Luis", "A pasta é …"),
        (r"...\.claude\projects\C--Users-Luis-Codes", ""),
        (
            r"Li tudo em ...\.claude\projects\C--Users-Luis-Codes",
            "Li tudo em …",
        ),
        (">\texport TOKEN=abc123", ""),
        ("-\texport TOKEN=abc123", ""),
        ("## Comando\n    export TOKEN=abc123", "Comando"),
        ("https://site.com/x?token=abc", "site.com"),
        ("postgres://u:senha@db/x", ""),
        ("Use ``` para abrir.\n```\nTOKEN=abc\n```", ""),
        // Now they appear almost whole.
        (
            "Li /home/joao/projeto/app.rs e vi que a entrada/saída está certa.",
            "Li app.rs e vi que a entrada/saída está certa.",
        ),
        (
            "Corrigi /tmp/a.rs e os testes passaram (3/4).",
            "Corrigi a.rs e os testes passaram (3/4).",
        ),
        (
            "A rota /api/users/list agora responde certo.",
            "A rota … agora responde certo.",
        ),
        ("2 ** 4 dá 16.", "2 ** 4 dá 16."),
        // As agents write.
        (
            "I'll start by reading the project structure.",
            "I'll start by reading the project structure.",
        ),
        (
            "✅ **Tudo pronto!** Os 12 testes passam.",
            "✅ Tudo pronto!",
        ),
        (
            "⚠\u{fe0f} Atenção: a função não trata acentuação.",
            "⚠\u{fe0f} Atenção: a função não trata acentuação.",
        ),
        (
            "Mudei **só** o `app.css`, e não o resto.",
            "Mudei só o app.css, e não o resto.",
        ),
        (
            "O erro está em `parse_version()` (linha 42), que devolve `None`.",
            "O erro está em parse_version() (linha 42), que devolve None.",
        ),
        (
            "A tela usa `OfficeFacts` — não o estado inteiro.",
            "A tela usa OfficeFacts — não o estado inteiro.",
        ),
        (
            "The parser is done—now I'll wire it up.",
            "The parser is done—now I'll wire it up.",
        ),
        (
            "Let me check `src/login.rs:42` first.",
            "Let me check login.rs first.",
        ),
        (
            "All 1,234 tests pass (100%), no warnings!",
            "All 1,234 tests pass (100%), no warnings!",
        ),
        (
            "> **Nota:** o arquivo `.env` não foi lido.",
            "Nota: o arquivo .env não foi lido.",
        ),
        (
            "O caminho “C:\\projeto\\main.rs” existe às 10:30.",
            "O caminho “main.rs” existe às 10:30.",
        ),
        (
            "Fiz 3/4 do trabalho; falta a tela de entrada/saída.",
            "Fiz 3/4 do trabalho; falta a tela de entrada/saída.",
        ),
        (
            "Corrigi o #123, um passo-a-passo que faltava.",
            "Corrigi o #123, um passo-a-passo que faltava.",
        ),
        ("¿Está bien? «Sí», dijo él.", "¿Está bien?"),
        (
            "O build ficou 3,5 vezes mais rápido 🎉",
            "O build ficou 3,5 vezes mais rápido 🎉",
        ),
        (
            "I've updated the README.md and Cargo.toml files.",
            "I've updated the README.md and Cargo.toml files.",
        ),
        (
            "Use JavaScript ou TypeScript, não importa.",
            "Use JavaScript ou TypeScript, não importa.",
        ),
        (
            "Veja https://docs.rs/egui/latest antes de mudar.",
            "Veja docs.rs antes de mudar.",
        ),
        (
            "Não há copo d'água na tela de 27/12/2026.",
            "Não há copo d'água na tela de 27/12/2026.",
        ),
        (
            "Agora entendi: o cache nunca é limpo...",
            "Agora entendi: o cache nunca é limpo...",
        ),
    ];

    #[test]
    fn only_ordinary_words_are_shown() {
        assert_said(SHOWN);
    }

    #[test]
    fn what_is_not_surely_ordinary_is_not_shown() {
        for hidden in [
            "TOKEN=abc123",
            "$TOKEN",
            "%USERPROFILE%",
            "--flag",
            "-p",
            "a@b.com",
            "sk-12ab34cd",
            "hunter2",
            "4111111111111111",
            "192.168.0.10",
            "123.456.789-01",
            "wJalrXUtnFEMIbPxRfiCYzEXAMPLE",
            "aBcDeFgHiJ",
            "abcd-efgh-ijkl-mnop",
            "eyJhbGci.eyJzdWIi.c2ln",
            "parse_version",
            "`chave_abcdefghijklmnopqrstuvwxyz`",
            "`api_key_12ab`",
            "X=ab/cd.rs",
            "~/.ssh/config",
            "src/",
            "a|b",
            "f(x)=y",
            "http://eu:senha@db/x",
            "ftp://site.com/x",
            "https://f81d4fae7dec.site.com",
            "`docker login senha`",
            "``docker login senha``",
            "[o_plano](/home/joao/x)",
            "%%%%",
            "senha;;;;",
        ] {
            assert_eq!(
                said(&format!("Antes {hidden} e depois")),
                "Antes … e depois",
                "{hidden}"
            );
        }
        assert_said(&[
            ("Vi A=1 B=2 `c d` e saí", "Vi … e saí"),
            // The next sentence has its turn when little of one can be read.
            ("Rodei `cargo test`. Passou.", "Passou."),
            ("Rodei `ls -la`", ""),
            ("Com A=1 e B=2 e C=3, x9.\n\nTudo certo.", "Tudo certo."),
            ("- Rodei `ls -la`\n- Tudo certo", "Tudo certo"),
        ]);
    }

    /// They are one secret, whatever stands between them.
    #[test]
    fn numbers_side_by_side_count_as_one() {
        for hidden in [
            "4111 1111 1111 1111",
            "4111, 1111 e 1111 - 1111",
            "**4111** `1111`\n(1111) 1111.md",
            "482 913",
            "(11) 98765 4321",
            "123 456 789 01",
            "482.913",
            "482-913",
            "482913.md",
            "12345.12345.12345",
            "12/12/4111 11/11/1111",
            "+55 11 98",
            "https://10.0.0.1/a",
            "http://1.2.3.4:80/a",
        ] {
            assert_eq!(
                said(&format!("Testei agora {hidden} aqui mesmo")),
                "Testei agora … aqui mesmo",
                "{hidden}"
            );
        }
        for shown in [
            "Hoje é 27/12/2026 mesmo",
            "Rodou até 10:30:15 hoje",
            "Desde 2026-12-27 passa",
            "São 12 de 340 testes",
            "Now 12 of 340 tests pass",
            "Leva 2x mais e 30MB, ou 3-4 vezes",
            "Mudei 12 arquivos e 340 linhas",
            "Grava UTF-8 por HTTP/2 em arquivo(s)",
        ] {
            assert_eq!(said(shown), shown);
        }
    }

    #[test]
    fn a_key_made_only_of_letters_is_not_shown() {
        for hidden in [
            "xkcdqwrtyplmnbvz",
            "xkcd qwrt yplm nbvz",
            "abcd, efgh; ijkl\nmnop",
            "abcd-efgh-ijkl",
            "abcd_efgh_ijkl.md",
            "`abcd_efgh_ijkl`",
            "QWERTYUIOPASDFGHJKLZ",
            "INTERNACIONALIZAR",
            "QWERTYUIOPASDFGHJKLz",
            "mcvbnrtlpoiuw",
        ] {
            assert_eq!(
                said(&format!("Usei depois {hidden} sem medo")),
                "Usei depois … sem medo",
                "{hidden}"
            );
        }
        for shown in [
            "abstrair transcrição perspectiva tungstênio feldspato felizmente",
            "substituição subjetivo objetivo inequívoco adjacente advérbio",
            "obsolescência qualquer azteca pizzaria excêntrico transversal",
            "downstream fullscreen lightspeed strengths nightshift puzzles",
            "workspace blockquote timestamp breakpoints benchmarks subqueries",
            "PostgreSQL TypeScript JavaScript HashMap OfficeFacts WebSocket",
            "kubectl nginx rustfmt https sqlite npmrc stdlib jQuery ListView",
            "o que não tem fim deve dar erro logo",
        ] {
            assert_eq!(said(shown), shown);
        }
        let mut dice = Dice(5);
        let tries = 100_000;
        let hidden = (0..tries).filter(|_| {
            let key: String = (0..16)
                .map(|_| char::from(b"abcdefghijklmnopqrstuvwxyz"[dice.throw(26)]))
                .collect();
            said(&key).is_empty()
        });
        let hidden = hidden.count();
        println!("{hidden} of {tries} keys were hidden");
        assert!(hidden * 100 >= tries * 95, "{hidden}");
    }

    /// Nobody put it between grave accents, but it is typed as code is.
    #[test]
    fn a_line_with_a_sign_of_code_is_not_shown() {
        for code in [
            "$ docker login fulano",
            "PS docker login fulano",
            "> $ docker login fulano",
            "- $ docker login fulano",
            "export docker login",
            "set senha fulano",
            "{\"senha\": \"casa\"}",
            "{'senha': 'casa'}",
            "[\"senha\", \"casa\"]",
            "  \"senha\": \"casa\",",
            "O login deu {\"senha\":\"casa\"} agora.",
            "O login deu {'senha': 'casa'} agora.",
            "eu@pc:~$ docker login fulano",
            "C:\\> docker login fulano",
            "senha = casa",
            "senha := casa",
            "senha => casa",
            "docker login && casa",
            "docker login || casa",
            "echo casa | docker login",
        ] {
            assert_eq!(said(code), "", "{code}");
            assert_eq!(said(&format!("Rodei:\n{code}\nTudo certo.")), "Tudo certo.");
            assert_eq!(said(&format!("Rodei agora\n{code}")), "Rodei agora");
        }
    }

    /// What introduces a block says nothing without it, so the next sentence of normal text comes.
    #[test]
    fn a_block_of_code_is_not_a_sentence() {
        assert_said(&[
            ("Rodei:\n```sh\ncargo test\n```", ""),
            ("Rodei:\n```sh\ncargo test", ""),
            (
                "Rodei:\n```sh\ncargo test\n```\nTudo passou. Fim.",
                "Tudo passou.",
            ),
            ("Rodei:\n\n~~~\nls\n~~~\n\nTudo passou.", "Tudo passou."),
            ("Vou mudar isto\n```\na\n```\ne aquilo.", "Vou mudar isto"),
            ("- ```sh\n  ls\n  ```\n- Tudo passou.", "Tudo passou."),
            ("Rodei:\n\n    docker login\n\nTudo passou.", "Tudo passou."),
            ("Uma linha\n    que continua.", "Uma linha"),
            ("# Plano\n```\na\n```", "Plano"),
            (
                "> Rodei:\n>\n>     docker login\n>\n> Tudo passou.",
                "Tudo passou.",
            ),
            (
                "Instale:\n```sh\nnpm install\n```\nRode:\n```sh\nnpm start\n```\nPronto.",
                "Pronto.",
            ),
            // Which one is the end is in doubt, so nothing after the beginning comes.
            ("````\n```\na\n```\nb.\n````\nFim.", ""),
            ("Mudei. Veja:\n```\n```sh\na\n```\nb.\n```", "Mudei."),
            ("Rodei:\n```\na\n```\nb.\n```\nc\n```", ""),
            ("Na tela, use ``` assim.\n\nPronto.", "Na tela, use …"),
            ("Rodei:\n<pre>docker login</pre>", ""),
            (
                "Agora rodei <code>docker login</code> aqui.",
                "Agora rodei …",
            ),
            (
                "Agora rodei `docker login` e ```docker login```.",
                "Agora rodei … e …",
            ),
            ("Rodei assim: `docker\nlogin` e passou.", "Rodei assim: …"),
            ("Uma vez ` solta e `docker login` aqui.", "Uma vez …"),
            ("Agora vi ` e ` docker login ` aqui `.", "Agora vi …"),
            ("Agora rodei ``docker `login senha` x``", "Agora rodei …"),
        ]);
    }

    /// Of a tool too, and only as a whole word.
    #[test]
    fn the_name_of_the_user_is_never_shown() {
        use AgentKind::{Claude, Gemini};
        for (folder, text, expected) in [
            ("/home/luis", "Oi, Luis, está pronto.", "Oi, … está pronto."),
            ("/home/luis", "A tela é do LUIS's PC.", "A tela é do … PC."),
            ("/home/luis", "Li src/luis e saí.", "Li … e saí."),
            ("/home/luis", "Li luis.md e saí.", "Li … e saí."),
            ("/home/luis", "Li `luis_app` e saí.", "Li … e saí."),
            ("/home/luis", "Vi https://luis.dev/a e saí.", "Vi … e saí."),
            ("/home/ana/", "Ana comeu uma banana.", "… comeu uma banana."),
            ("/home/jose", "Oi, José, está pronto.", "Oi, … está pronto."),
            ("/home/José", "Oi, jose, está pronto.", "Oi, … está pronto."),
            ("/home/José", "Li jose\u{301}.md e saí.", "Li … e saí."),
            (
                "/home/Joa\u{303}o",
                "Oi, João, está pronto.",
                "Oi, … está pronto.",
            ),
            (
                "/home/Li Wei",
                "O Li leu e o Wei não.",
                "O … leu e o … não.",
            ),
            (
                "/home/Maria de Souza",
                "A tela de Maria e a de Souza.",
                "A tela de … e a de …",
            ),
            // A name that is an ordinary word is hidden everywhere, and the sentence goes on.
            ("/home/casa", "A casa está pronta.", "A … está pronta."),
            ("/home/Li", "Eu li o plano.", "Eu … o plano."),
            ("/home/joão", "Oi, João, está pronto.", "Oi, … está pronto."),
            ("/", "A casa está pronta.", "A casa está pronta."),
            ("", "A casa está pronta.", "A casa está pronta."),
        ] {
            assert_eq!(said_with(&user(folder), text), expected, "{folder} {text}");
        }
        for (agent, tool, summary, expected) in [
            (Claude, "Read", "C:/Users/Luis", "Lendo um arquivo "),
            (Claude, "Read", "C:/a/notas-luis.md", "Lendo um arquivo "),
            (
                Gemini,
                "fetch",
                "https://luis.dev/a",
                "Buscando uma página ",
            ),
            (Claude, "mcp__luis__run", "", "Usando uma ferramenta "),
            (Claude, "mcp__a1b2c3__run", "", "Usando uma ferramenta "),
            (Claude, "xkcdqwrtyplm", "", "Usando uma ferramenta "),
            (Claude, "abcd_efgh_ijkl", "", "Usando uma ferramenta "),
        ] {
            assert_eq!(doing(agent, tool, summary), expected);
        }
        assert_eq!(
            doing_with(&user("/home/test"), Claude, "Bash", "cargo test"),
            "Rodando um comando "
        );
        assert!(!format!("{:?}", user("/home/luis")).contains("luis"));
    }

    #[test]
    fn the_name_of_the_user_comes_from_the_system() {
        let folders = ["USERPROFILE", "HOME", "USERNAME"]
            .into_iter()
            .filter_map(env::var_os);
        for folder in folders {
            let Some(name) = Path::new(&folder).file_name() else {
                continue;
            };
            let is_hidden = UserNames::default().are_in(&name.to_string_lossy());
            assert!(is_hidden, "the name is not told here on purpose");
        }
    }

    const SECRETS: [&str; 16] = [
        "sk-Inventado123456",
        "hunter2hunter2",
        "aB3dE5fG7hJ9kL1m",
        "f81d4fae7dec11d0",
        "wJalrXUtnFEMIbPxRfiCYzEXAMPLE",
        "xkcdqwrtyplmnbvz",
        "QWERTYUIOPASDFGHJKLZ",
        "xkcd qwrt yplm nbvz",
        "XKCD QWRT YPLM NBVZ",
        "9876543210",
        "4111 1111 1111 1111",
        "482 913",
        "482.913",
        "123.456.789-01",
        "98765-4321",
        "(11) 98765 4321",
    ];

    /// Each one in a line of its own, as somebody types it.
    const LINES_OF_CODE: [&str; 5] = [
        "$ docker login casaverde",
        "PS C:\\> docker login casaverde",
        "export SENHA=casaverde",
        "{\"login\": \"casaverde\"}",
        "docker login casaverde && docker push",
    ];

    /// Always the same numbers, so that a failure happens again.
    struct Dice(u64);

    impl Dice {
        fn throw(&mut self, sides: usize) -> usize {
            // The generator of Knuth. Its high bits are the good ones.
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            usize::try_from(self.0 >> 33).unwrap() % sides
        }

        fn one_of<'a>(&mut self, options: &[&'a str]) -> &'a str {
            options[self.throw(options.len())]
        }
    }

    #[test]
    fn a_secret_and_the_user_never_appear_wherever_they_are() {
        const WORDS: [&str; 12] = [
            "a", "tela", "Rodei", "está", "pronta.", "cargo", "test", "Veja:", "12", "✅",
            "export", "e/ou",
        ];
        const MARKS: [&str; 44] = [
            "", "", "", "`", "``", "```", "~~~", "*", "**", "_", "\"", "'", "“", "”", "(", ")",
            "[", "](", "<", ">", "</", "/", "\\", "//", "://", "https://", "www.", ":", "@", "=",
            "-", "--", ".", ".rs", ".md", "$", "%", "#", "&", "|", "…", "é", "<pre>", "\u{202e}",
        ];
        const SPACES: [&str; 12] = [
            " ", " ", " ", "\n", "\n\n", "\t", "    ", "\n- ", "\n> ", "\n    ", "\n```\n", "\n1. ",
        ];
        const NAMES: [&str; 7] = [
            "Joana",
            "JOÁNA",
            "Joa\u{303}na",
            "joana",
            r"C:\Users\Joana\site",
            "C--Users-Joana-site",
            "/home/joana",
        ];
        let user = user("/home/joana");
        let mut dice = Dice(20_261_227);
        let mut shown_texts = 0;
        for _ in 0..50_000 {
            let secret = dice.one_of(&SECRETS);
            let name = dice.one_of(&NAMES);
            let mut text = String::new();
            for _ in 0..=dice.throw(8) {
                let what = match dice.throw(4) {
                    0 => secret,
                    1 => name,
                    _ => dice.one_of(&WORDS),
                };
                let (mut before, mut after) = (dice.one_of(&MARKS), dice.one_of(&MARKS));
                // A letter beside the name would make another word of it, and another size of a group. The strange
                // character is shown with letters.
                let has_letters = |mark: &str| {
                    mark.contains(|sign: char| sign.is_alphanumeric() || sign == '\u{202e}')
                };
                let is_changed_by_a_letter = what == name || what.contains(' ');
                if is_changed_by_a_letter && has_letters(before) {
                    before = "";
                }
                if is_changed_by_a_letter && has_letters(after) {
                    after = "";
                }
                text.extend([before, what, after, dice.one_of(&SPACES)]);
            }
            if dice.throw(4) == 0 {
                let start = dice.one_of(&["\n", "\n> ", "\n- ", "\n  ", "\n1. "]);
                text.extend([
                    start,
                    dice.one_of(&LINES_OF_CODE),
                    "\n",
                    dice.one_of(&WORDS),
                ]);
            }
            let (agent, tool) = [
                (AgentKind::Claude, "Read"),
                (AgentKind::Claude, "Bash"),
                (AgentKind::Claude, "Glob"),
                (AgentKind::Claude, "Grep"),
                (AgentKind::Gemini, "read"),
                (AgentKind::Gemini, "fetch"),
                (AgentKind::Codex, "commandExecution"),
                (AgentKind::Codex, "fileChange"),
                (AgentKind::Codex, "mcpToolCall"),
            ][dice.throw(9)];
            let said = said_with(&user, &text);
            shown_texts += usize::from(!said.is_empty());
            for shown in [said, doing_with(&user, agent, tool, &text)] {
                let pieces = secret
                    .split(|letter: char| !letter.is_alphanumeric())
                    .filter(|piece| piece.len() > 2 && shown.contains(piece))
                    .count();
                let small = shown
                    .to_lowercase()
                    .replace('á', "a")
                    .replace('\u{303}', "");
                let is_safe =
                    pieces == 0 && !small.contains("joana") && !small.contains("casaverde");
                assert!(is_safe, "{text:?}: {shown:?}");
            }
        }
        assert!(shown_texts > 5_000, "{shown_texts}");
    }

    #[test]
    fn a_long_text_is_cut_after_a_word() {
        let text = said(&"palavra ".repeat(1_000));
        assert!(text.ends_with("palavra…"), "{text}");
        assert!(text.chars().count() <= MOST_LETTERS + 1);

        assert_eq!(said(&"á".repeat(20_000)), "");
        let file = format!("{}.md", "ação-".repeat(50) + "fim");
        let name = doing(AgentKind::Claude, "Read", &file);
        assert_eq!(name.chars().count(), "Lendo ".len() + MOST_LETTERS + 1);
        assert!(name.ends_with('…'));
    }

    /// What could deceive is a code in the clean text, and a code is not an ordinary word.
    #[test]
    fn a_strange_character_is_never_shown() {
        let text = said("a\u{202e}b\u{7}c\rd \u{5e9}\u{5dc}");
        assert_eq!(text, "");
        assert_eq!(
            said("\u{5e9}\u{5dc} a\u{202e}b \u{5d5}"),
            "\u{5e9}\u{5dc} … \u{5d5}"
        );
    }

    #[test]
    fn what_an_agent_told_is_never_printed() {
        let words = [
            Words::said(&clean("segredo"), &user("")).unwrap(),
            Words::doing(
                AgentKind::Claude,
                &CleanText::name("Read"),
                &clean("segredo.md"),
                &user(""),
            ),
        ];
        assert!(!format!("{words:?}").contains("segredo"));
    }
}
