//! The words of a balloon: what an agent does, or the beginning of what it said.
//!
//! They are only made from what the agent really told, which is in its messages. What an agent thinks does not come to
//! the program, and nothing here invents it.

use std::fmt;

use botbullpen::agents::AgentKind;

use super::code_in_a_text::{LEFT_OUT, LONGEST_ENDING, Line, LinesWithoutCode};
use super::path_in_a_text::{after_the_last_bar, is_a_whole_path, last_name};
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
    /// The names of files that are searched, with the folder after it when there is one.
    Pattern,
    Command,
    Address,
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
    pub(super) fn said(text: &CleanText) -> Option<Self> {
        let short = text.shortened(beginning_of_the_text);
        (!short.as_str().is_empty()).then_some(Self::Said(short))
    }

    /// A tool that is not known has its own name, because nobody knows what it does.
    pub(super) fn doing(agent: AgentKind, tool: &CleanText, summary: &CleanText) -> Self {
        let Some(known) = known_tool(agent, tool.as_str()) else {
            let name = Some(tool.as_str()).filter(|name| is_the_name_of_a_tool(name));
            let what = tool.shortened(|_| name.map_or_default(as_one_word));
            let action = if name.is_some() {
                texts::USING
            } else {
                texts::USING_A_TOOL
            };
            return Self::Doing { action, what };
        };
        let part = known.summary.part_that_can_be_shown(summary.as_str());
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
            Self::Path | Self::PathOrTitle => name_of_the_file(summary).map(as_one_word),
            Self::Pattern => ending_of_the_files(summary).map(|ending| format!("*.{ending}")),
            Self::Command => known_command(summary),
            Self::Address => host_of(summary).map(as_one_word),
            Self::FreeText => None,
        }
    }
}

/// The tools that the adapters of the core know: the names of Claude, and for Gemini the kinds of its protocol, which the
/// core tells when a tool call has no name.
fn known_tool(agent: AgentKind, name: &str) -> Option<KnownTool> {
    use AgentKind::{Claude, Gemini};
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
        (Claude, "Bash") | (Gemini, "execute") => {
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
        (Gemini, "fetch") => (texts::FETCHING, texts::FETCHING_A_PAGE, Summary::Address),
        _ => return None,
    };
    Some(KnownTool {
        action,
        whole_action,
        summary,
    })
}

/// A longer text may be there when a server of tools gives the names.
fn is_the_name_of_a_tool(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|letter| letter.is_alphanumeric() || "_-.:/".contains(letter))
}

/// The last part of a path. `None` when it has what the name of a file almost never has, and an address, a command or an
/// input without a known form do.
fn name_of_the_file(summary: &str) -> Option<&str> {
    if summary.starts_with('{') || summary.contains("://") {
        return None;
    }
    let name = if is_a_whole_path(summary) {
        last_name(summary)?
    } else {
        after_the_last_bar(summary)
    };
    let is_a_name =
        !name.is_empty() && !name.contains(|letter: char| "=?&;|<>\"'`$:%\n".contains(letter));
    is_a_name.then_some(name)
}

/// Of a search such as `**/*.rs`. The core may tell the folder after it, inside of parentheses.
fn ending_of_the_files(summary: &str) -> Option<&str> {
    let pattern = summary.split_whitespace().next()?;
    let name = pattern.rsplit(['/', '\\']).next()?;
    let ending = name.strip_prefix("*.")?;
    let is_an_ending = (1..=LONGEST_ENDING).contains(&ending.len())
        && ending.bytes().all(|byte| byte.is_ascii_alphanumeric());
    is_an_ending.then_some(ending)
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

/// The name of the computer in the first address, without the user, the password, the path and what comes after it.
fn host_of(summary: &str) -> Option<&str> {
    let address = summary.split_whitespace().find_map(|word| {
        word.strip_prefix("https://")
            .or_else(|| word.strip_prefix("http://"))
    })?;
    let place = address.split(['/', '?', '#']).next()?;
    let host_and_port = place.rsplit('@').next()?;
    let host = match host_and_port.rsplit_once(':') {
        Some((host, port)) if port.bytes().all(|byte| byte.is_ascii_digit()) => host,
        _ => host_and_port,
    };
    let is_a_host = (host == "localhost" || host.contains('.'))
        && host
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b".-".contains(&byte));
    is_a_host.then_some(host)
}

fn as_one_word(text: &str) -> String {
    let mut short = FewWords::default();
    if short.add(text) {
        short.text
    } else {
        short.cut()
    }
}

/// The first sentence. A title of Markdown alone would tell little, so it only counts when there is nothing else.
fn beginning_of_the_text(text: &str) -> String {
    let without_titles = first_sentence(text, is_a_title);
    if without_titles.is_empty() {
        first_sentence(text, |_| false)
    } else {
        without_titles
    }
}

/// `#123` is not one, but the number of something.
fn is_a_title(line: &str) -> bool {
    let words = line.trim_start_matches('#');
    words.len() < line.len() && (words.is_empty() || words.starts_with(' '))
}

fn first_sentence(text: &str, is_left_out: impl Fn(&str) -> bool) -> String {
    let mut short = FewWords::default();
    for line in LinesWithoutCode::of(text) {
        // Two points introduce what comes after them.
        let is_an_introduction = short.text.ends_with(':');
        let goes_on = is_an_introduction || !short.can_be_read();
        let line = match line {
            Line::Text(line) => line,
            Line::Block if goes_on => {
                short = FewWords::default();
                continue;
            }
            Line::Block => break,
        };
        let (line, is_an_item) = without_the_mark_of_a_list(line.trim());
        if !goes_on && (line.is_empty() || is_an_item) {
            break;
        }
        if is_left_out(line) || is_only_a_drawing(line) {
            continue;
        }
        for word in line.split_whitespace() {
            if !short.add(&with_the_place_of_the_code(&without_marks(word))) {
                return short.cut();
            }
            if ends_a_sentence(word) {
                if short.can_be_read() {
                    return short.text;
                }
                short = FewWords::default();
            }
        }
    }
    if short.can_be_read() {
        short.text
    } else {
        String::new()
    }
}

/// Without it, "Use `cargo test --all` para testar" would say something else. It also ends a sentence without a point.
fn with_the_place_of_the_code(word: &str) -> String {
    word.replace(&format!("{LEFT_OUT}."), "…")
        .replace(LEFT_OUT, "…")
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

/// The line between two parts of a text.
fn is_only_a_drawing(line: &str) -> bool {
    line.len() > 2 && line.bytes().all(|byte| b"-*_=".contains(&byte))
}

/// Without what Markdown puts around a word: two asterisks or more. Beside a bar, as in `**/*.rs`, or between two letters
/// they are not a mark.
fn without_marks(word: &str) -> String {
    const MARK: &str = "**";
    if word.bytes().all(|byte| byte == b'#') {
        return String::new();
    }
    // Alone it is around nothing, as in "2 ** 8".
    if word.bytes().all(|byte| byte == b'*') {
        return word.to_owned();
    }
    let mut text = String::with_capacity(word.len());
    let mut rest = word;
    while let Some(start) = rest.find(MARK) {
        text.push_str(&rest[..start]);
        let after = rest[start..].trim_start_matches('*');
        let sides = [text.chars().next_back(), after.chars().next()];
        let is_in_a_path = sides
            .iter()
            .flatten()
            .any(|side| ['/', '\\'].contains(side));
        let is_between_letters = sides
            .iter()
            .all(|side| side.is_some_and(char::is_alphanumeric));
        if is_in_a_path || is_between_letters {
            text.push_str(&rest[start..rest.len() - after.len()]);
        }
        rest = after;
    }
    text.push_str(rest);
    text
}

fn ends_a_sentence(word: &str) -> bool {
    word.trim_end_matches(['"', '\'', '”', '»', ')', '*', '_'])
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

    /// Only the place of a code says nothing.
    fn can_be_read(&self) -> bool {
        !self.text.is_empty()
            && (!self.text.contains('…') || self.text.contains(char::is_alphanumeric))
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
        // Known limits: a file or a site whose own name is the secret, and a secret that the agent writes in the middle
        // of its sentence, without any mark of code.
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
            (
                "Mudei src/**/*.rs e src/**, só",
                "Mudei src/**/*.rs e src/**, só",
            ),
            (
                "**Pronto**, (**já**) **\"foi\"** ok",
                "Pronto, (já) \"foi\" ok",
            ),
            ("São 2**3 casos", "São 2**3 casos"),
            ("2 ** 8 dá 256.", "2 ** 8 dá 256."),
            ("#123 está corrigido", "#123 está corrigido"),
            ("Corrigi o #123.", "Corrigi o #123."),
            ("Um # sozinho", "Um sozinho"),
            ("***Pronto***, ***já*** foi", "Pronto, já foi"),
            ("***Feito.*** Depois testo.", "Feito."),
            (" \n\t\n", ""),
            ("```", ""),
        ] {
            assert_eq!(said(text), expected, "{text}");
        }
    }

    /// What introduces a block says nothing without it, so the next sentence of normal text comes.
    #[test]
    fn a_block_of_code_is_not_a_sentence() {
        for (text, expected) in [
            ("---\n```rust\nfn main() {}\n```", ""),
            ("Rodei:\n```sh\ncargo test\n```", ""),
            ("Rodei:\n```sh\ncargo test", ""),
            (
                "Rodei:\n```sh\ncargo test\n```\nTudo passou. Fim.",
                "Tudo passou.",
            ),
            ("Rodei:\n\n~~~\nls\n~~~\n\nTudo passou.", "Tudo passou."),
            ("Vou mudar isto\n```\na\n```\ne aquilo.", "Vou mudar isto"),
            ("Mudei a tela.\n```\na\n```", "Mudei a tela."),
            ("- ```sh\n  ls\n  ```\n- Tudo passou.", "Tudo passou."),
            ("Rodei:\n\n    ls -la\n\nTudo passou.", "Tudo passou."),
            ("Uma linha\n    que continua.", "Uma linha"),
            ("# Plano\n```\na\n```", "Plano"),
            // Which one is the end is in doubt, so nothing after the beginning comes.
            ("````\n```\na\n```\nb.\n````\nFim.", ""),
            ("Mudei. Veja:\n```\n```sh\na\n```\nb.\n```", "Mudei."),
            ("Rodei:\n```\na\n```\nb.\n```\nc\n```", ""),
            ("Use ``` assim.\n\nPronto.\n```\na\n```\nb.", "Use …"),
            ("## Comando\n    export TOKEN=abc123", "Comando"),
            ("> Rodei:\n>\n>     export X=abc", ""),
            (
                "> Rodei:\n>\n>     export X=abc\n>\n> Tudo passou.",
                "Tudo passou.",
            ),
            ("- Rodei:\n\n\texport X=abc", ""),
            ("Rodei:\n<pre>export X=abc</pre>", "Rodei: …"),
        ] {
            assert_eq!(said(text), expected, "{text}");
        }
    }

    /// A name says what the sentence is about. Of the rest only the place stays, because without it the sentence could
    /// say something else.
    #[test]
    fn a_piece_of_code_in_a_sentence_only_stays_when_it_is_a_name() {
        for (text, expected) in [
            ("Mudei `src/login.rs`.", "Mudei src/login.rs."),
            ("Abri `C:\\site\\login.rs`", "Abri login.rs"),
            (
                "O `2026-12-27-plano.md` está pronto.",
                "O 2026-12-27-plano.md está pronto.",
            ),
            (
                "Chamei `Office::update()` aqui.",
                "Chamei Office::update() aqui.",
            ),
            ("Troquei `Vec<u8>` por `Vec2`.", "Troquei Vec<u8> por Vec2."),
            ("O **`.gitignore`** falta", "O .gitignore falta"),
            ("Use `cargo test --all` para testar.", "Use … para testar."),
            ("Rodei `cargo test`. Passou.", "Rodei …"),
            ("Rodei (`ls -la`), e passou", "Rodei (…), e passou"),
            ("Abri `https://site.com/a` ontem", "Abri … ontem"),
            ("Abri `site.com/a` ontem", "Abri … ontem"),
            ("Pus `PORTA=80` lá", "Pus … lá"),
            ("A chave é `abcDEF123456`", "A chave é …"),
            ("Rodei `ls\n-la` e passou.", "Rodei …"),
            ("Uma ` solta e `export X=abc` aqui.", "Uma …"),
            ("Uma ` e outra ` e `export X=abc`", "Uma …"),
            ("Rodei `ls -la", "Rodei …"),
            ("`ls -la`. Tudo passou.", "Tudo passou."),
            ("`ls -la`", ""),
        ] {
            assert_eq!(said(text), expected, "{text}");
        }
    }

    /// The folders have the name of the user. Where a path with spaces ends is only known inside of quotation marks.
    #[test]
    fn a_whole_path_only_shows_its_last_name() {
        for (text, expected) in [
            (
                r"Editei `C:\Users\Luis\.ssh\config` agora.",
                "Editei config agora.",
            ),
            ("Veja `/home/joao/projeto/app.rs`.", "Veja app.rs."),
            (
                r"Editei C:\Users\Luis\.ssh\config agora.",
                "Editei config agora.",
            ),
            ("Veja /home/joao/projeto/app.rs.", "Veja app.rs."),
            ("Li ~/.ssh/config e `~/.ssh/known`", "Li config e known"),
            (r"Li \\server\share\joao\nota.txt hoje", "Li nota.txt hoje"),
            (
                r"Li `\\server\share\joao\nota.txt` hoje",
                "Li nota.txt hoje",
            ),
            ("Li file:///C:/Users/Luis/nota.txt hoje", "Li nota.txt hoje"),
            ("Li `file:///home/joao/nota.txt` hoje", "Li nota.txt hoje"),
            (
                r#"Li "C:\Users\Luis Goes\Meus Textos\nota.txt" hoje"#,
                "Li \"nota.txt\" hoje",
            ),
            (r"Li `C:\Users\Luis Goes\nota.txt` hoje", "Li … hoje"),
            (r"Li C:\Users\Luis Goes\Meus Textos\nota.txt hoje", "Li …"),
            ("Li /home/dados/Luis Goes/nota.txt hoje", "Li …"),
            (r"A pasta é C:\Users\Luis.", "A pasta é …"),
            (r"PS C:\Users\Luis> $env:X = 1", "PS …"),
            (r"A pasta é C:\Users\Luis Goes agora", "A pasta é …"),
            ("A pasta é `/home/joao/` agora", "A pasta é … agora"),
            (
                r"Movi C:\Users\Luis\a.txt para D:\b\c.txt.",
                "Movi a.txt para c.txt.",
            ),
            (
                r"Li /c/Users/Luis/a.txt e C:\Users\LUIS~1\b.txt",
                "Li a.txt e b.txt",
            ),
            ("Li ../../home/joao/a.txt", "Li a.txt"),
            (
                "Veja [app.rs](/home/joao/app.rs:12) agora",
                "Veja [app.rs](app.rs:12) agora",
            ),
            ("**/home/joao/app.rs** mudou", "app.rs mudou"),
            ("Li /srv/a.txt?token=abc hoje", "Li … hoje"),
            (
                "Mudei src/login.rs e/ou web/app.css",
                "Mudei src/login.rs e/ou web/app.css",
            ),
            ("Use /help em 24/12 às 10:30", "Use /help em 24/12 às 10:30"),
            (
                "Veja https://docs.rs/egui/latest",
                "Veja https://docs.rs/egui/latest",
            ),
        ] {
            assert_eq!(said(text), expected, "{text}");
        }
        assert_eq!(
            doing(AgentKind::Gemini, "read", r"C:\Users\Luis"),
            "Lendo um arquivo "
        );
    }

    /// As they really write, to see that what is harmless goes on appearing.
    #[test]
    fn texts_as_agents_write_them() {
        for (text, expected) in [
            (
                "I'll start by reading the project structure.",
                "I'll start by reading the project structure.",
            ),
            (
                "Perfeito! Agora vou rodar os testes:\n\n```bash\ncargo test --workspace\n```",
                "Perfeito!",
            ),
            (
                "Agora vou rodar os testes:\n\n```bash\nexport KEY=abc\n```\n\nTodos passaram.",
                "Todos passaram.",
            ),
            (
                "## Resumo\n\n- **Login**: `src/login.rs` agora usa `Argon2`.\n- Testes: ok",
                "Login: src/login.rs agora usa Argon2.",
            ),
            (
                "✅ **Tudo pronto!** Os 12 testes passam.",
                "✅ Tudo pronto!",
            ),
            (
                "1. Criei `C:\\Users\\Luis\\site\\app.css`\n2. Testei",
                "1. Criei app.css",
            ),
            (
                "O erro está em `parse()` (linha 42), que devolve `None`.",
                "O erro está em parse() (linha 42), que devolve None.",
            ),
            (
                "Rodei `curl -H \"Authorization: Bearer abc\" https://site.com` e deu 200.",
                "Rodei … e deu 200.",
            ),
            (
                "Defina a variável:\n\n    $env:API_KEY = \"abc\"\n\nDepois abra o programa.",
                "Depois abra o programa.",
            ),
            (
                "1. Instale:\n   ```sh\n   npm install\n   ```\n2. Rode:\n   ```sh\n   npm start\n   ```",
                "",
            ),
            (
                "Aqui está o arquivo:\n```toml\n[a]\nkey = \"abc\"\n```\nE o outro:\n```toml\nb = 1\n```",
                "",
            ),
            (
                "```diff\n- senha = \"abc\"\n+ senha = env()\n```\nTroquei a senha fixa.",
                "Troquei a senha fixa.",
            ),
            (
                "> **Nota:** o arquivo `.env` não foi lido.",
                "Nota: o arquivo .env não foi lido.",
            ),
            (
                "| Arquivo | Estado |\n|---|---|\n| app.rs | ok |",
                "| Arquivo | Estado | |---|---| | app.rs | ok |",
            ),
            (
                "Salvei em /tmp/claude/relatorio.md, com 3 tabelas.",
                "Salvei em relatorio.md, com 3 tabelas.",
            ),
            (
                "Working directory: /home/joao/projeto\n\nLet me check.",
                "Working directory: projeto",
            ),
            (
                "error: could not find `Cargo.toml` in `/home/joao/x` or any parent directory",
                "error: could not find Cargo.toml in x or any parent directory",
            ),
            ("Rodei ```cargo test``` e passou.", "Rodei …"),
            (
                "Use `git log -p | grep 'abc'`; depois, `git status`.",
                "Use …; depois, …",
            ),
            (
                "O caminho \"C:\\Program Files\\Git\\bin\\bash.exe\" existe.",
                "O caminho \"bash.exe\" existe.",
            ),
            (
                "Fiz 3/4 do trabalho; falta a tela de entrada/saída.",
                "Fiz 3/4 do trabalho; falta a tela de entrada/saída.",
            ),
            (
                "<details>\n<summary>Comandos</summary>\n\n<code>export X=abc</code>",
                "<details> <summary>Comandos</summary>",
            ),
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
