//! Takes the pieces of code out of what an agent wrote. A command may be made only of ordinary words, so its words alone
//! do not tell what it is, but the marks around it do.
//!
//! This does not understand all of Markdown, and does not have to: where the marks leave a doubt, the text ends before
//! the first one. It is better to lose a sentence than to show a command.

/// Where a piece of code was. A [`CleanText`](crate::clean_text::CleanText) never has this character, and no word with it
/// is ordinary.
const LEFT_OUT: char = '\0';

/// A line with this many spaces is code. A tab is already four of them.
const SPACES_OF_A_BLOCK: usize = 4;
const MARKS_OF_A_BLOCK: [&str; 2] = ["```", "~~~"];
/// After one of them, outside of a block that is clear, nothing is shown.
const MARKS_IN_DOUBT: [&str; 4] = ["```", "~~~", "<pre", "<code"];

/// The beginning of a command that somebody typed.
const BEGINNINGS_OF_CODE: [&str; 4] = ["$ ", "PS ", "export ", "set "];
/// They are also words, so the end of the line has to be the one of code.
const BEGINNINGS_IN_DOUBT: [&str; 3] = ["return ", "fn ", "SELECT "];
const ENDS_OF_CODE: [char; 3] = [';', '{', '('];
const SIGNS_OF_CODE: [&str; 11] = [
    " = ", " == ", ":=", "=>", "&&", "||", " | ", "\":", "':", "~$ ", "\\> ",
];

/// What comes after the marks of lists and quotes.
pub(super) struct LineStart<'a> {
    pub(super) text: &'a str,
    pub(super) is_an_item: bool,
    is_code: bool,
}

/// The line before or after a block.
struct Fence<'a> {
    column: usize,
    marks: &'a str,
    /// Without a language.
    is_bare: bool,
}

/// `None` in the place of each line of code.
pub(super) fn lines_without_code(text: &str) -> Vec<Option<String>> {
    let is_in_doubt = blocks_are_in_doubt(text);
    let mut is_in_a_block = false;
    let mut lines = Vec::new();
    for line in text.lines() {
        let is_a_fence = !is_in_doubt && Fence::of(line).is_some();
        if is_a_fence || is_in_a_block {
            is_in_a_block ^= is_a_fence;
            lines.push(None);
            continue;
        }
        let (shown, is_clear) = match without_pieces(line) {
            Ok(shown) => (shown, true),
            Err(beginning) => (beginning, false),
        };
        let start = LineStart::of(&shown);
        let is_code = start.is_code || has_a_sign_of_code(start.text);
        lines.push((!is_code).then_some(shown));
        if !is_clear {
            break;
        }
    }
    lines
}

impl<'a> LineStart<'a> {
    pub(super) fn of(line: &'a str) -> Self {
        let mut rest = line.trim_end();
        let (mut is_an_item, mut has_the_space_of_code) = (false, false);
        loop {
            let text = rest.trim_start();
            has_the_space_of_code |= rest.len() - text.len() >= SPACES_OF_A_BLOCK;
            let Some(inside) = after_the_mark_of_an_item(text) else {
                return Self {
                    text,
                    is_an_item,
                    is_code: has_the_space_of_code && !text.is_empty(),
                };
            };
            is_an_item = true;
            rest = inside;
        }
    }
}

/// Without any mark of Markdown. A sentence that has one of them is lost too.
fn has_a_sign_of_code(line: &str) -> bool {
    let begins_with = |beginnings: &[&str]| beginnings.iter().any(|one| line.starts_with(one));
    let is_data = line.starts_with(['{', '[']) && line.contains(['"', '\'']);
    is_data
        || begins_with(&BEGINNINGS_OF_CODE)
        || (begins_with(&BEGINNINGS_IN_DOUBT) && line.trim_end().ends_with(ENDS_OF_CODE))
        || SIGNS_OF_CODE.iter().any(|sign| line.contains(sign))
}

/// The space after the mark stays, because it may be the one of a block.
fn after_the_mark_of_an_item(text: &str) -> Option<&str> {
    if let Some(inside) = text.strip_prefix('>') {
        return Some(inside);
    }
    let after_a_number = text.trim_start_matches(|letter: char| letter.is_ascii_digit());
    let inside = if after_a_number.len() < text.len() {
        after_a_number.strip_prefix(['.', ')'])
    } else {
        text.strip_prefix(['-', '*', '+'])
    };
    inside.filter(|inside| inside.is_empty() || inside.starts_with(char::is_whitespace))
}

impl<'a> Fence<'a> {
    fn of(line: &'a str) -> Option<Self> {
        let text = LineStart::of(line).text;
        let after = text.trim_start_matches(text.chars().next()?);
        let is_one = MARKS_OF_A_BLOCK.iter().any(|marks| text.starts_with(marks));
        (is_one && !after.contains('`')).then(|| Self {
            column: line.trim_end().len() - text.len(),
            marks: &text[..text.len() - after.len()],
            is_bare: after.is_empty(),
        })
    }

    fn is_the_end_of(&self, first: &Self) -> bool {
        self.is_bare && (self.column, self.marks) == (first.column, first.marks)
    }
}

/// Only blocks that end as they begin, one after the other, are clear. More than one and without a language, the text
/// between two of them could be the block.
fn blocks_are_in_doubt(text: &str) -> bool {
    let is_inside_of_a_line = |line: &str| line.contains("```") && Fence::of(line).is_none();
    let fences: Vec<Fence> = text.lines().filter_map(Fence::of).collect();
    let is_clear = |block: &[Fence]| match block {
        [first, last] => last.is_the_end_of(first) && (fences.len() == 2 || !first.is_bare),
        _ => false,
    };
    text.lines().any(is_inside_of_a_line) || !fences.chunks(2).all(is_clear)
}

/// Without the pieces between grave accents that are more than one word. `Err` has only what comes before the doubt.
fn without_pieces(line: &str) -> Result<String, String> {
    let doubt = MARKS_IN_DOUBT
        .iter()
        .filter_map(|mark| line.find(mark))
        .min();
    let clear = &line[..doubt.unwrap_or(line.len())];
    match (without_pairs_of_accents(clear), doubt) {
        (Some(shown), None) => Ok(shown),
        (Some(shown), Some(_)) => Err(format!("{shown}{LEFT_OUT}")),
        (None, _) => {
            let before = clear.split('`').next().unwrap_or_default();
            Err(format!("{before}{LEFT_OUT}"))
        }
    }
}

/// `None` when the accents are not clearly in pairs.
fn without_pairs_of_accents(line: &str) -> Option<String> {
    let mut text = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(start) = rest.find('`') {
        let (before, piece) = rest.split_at(start);
        let inside = piece.trim_start_matches('`');
        let marks = piece.len() - inside.len();
        let (code, end) = inside.split_at(inside.find('`')?);
        let after = end.trim_start_matches('`');
        if end.len() - after.len() != marks || code.trim() != code {
            return None;
        }
        text.push_str(before);
        if code.contains(char::is_whitespace) {
            text.push(LEFT_OUT);
        } else {
            text.extend(["`", code, "`"]);
        }
        rest = after;
    }
    text.push_str(rest);
    Some(text)
}
