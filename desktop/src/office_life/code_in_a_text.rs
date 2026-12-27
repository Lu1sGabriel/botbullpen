//! Takes the code out of what an agent wrote.
//!
//! A balloon is seen by whoever looks at the screen, and a command may have a password. The panel of the person has the
//! whole text. This does not understand all of Markdown, and does not have to: where the marks leave a doubt, the text
//! ends before the first one. It is better to lose a sentence than to show a command.

use std::str::Lines;

use super::path_in_a_text::{is_a_whole_path, last_name, without_folders};

/// Where something was that is not shown. A [`CleanText`](crate::clean_text::CleanText) never has this character.
pub(super) const LEFT_OUT: char = '\0';

/// A line with this many spaces is code.
const SPACES_OF_A_BLOCK: usize = 4;
/// The least marks that begin a block.
const MARKS_OF_A_BLOCK: usize = 3;
/// They begin code too, in the middle of a line.
const OTHER_MARKS_OF_CODE: [&str; 3] = ["```", "<pre", "<code"];
/// A longer one with a digit looks more like a key than like `Vec2` or `u128`.
const LONGEST_NAME_WITH_A_DIGIT: usize = 6;
/// No ending of a file that people know is longer.
pub(super) const LONGEST_ENDING: usize = 5;

pub(super) enum Line {
    /// With [`LEFT_OUT`] in the place of what is not a name.
    Text(String),
    /// A whole block, or a line of it.
    Block,
}

/// The line before or after a block.
struct Fence {
    mark: char,
    marks: usize,
    column: usize,
    /// Only the marks, without a language.
    is_bare: bool,
}

pub(super) struct LinesWithoutCode<'a> {
    lines: Lines<'a>,
    blocks_are_in_doubt: bool,
    is_in_a_block: bool,
    has_ended: bool,
}

impl<'a> LinesWithoutCode<'a> {
    pub(super) fn of(text: &'a str) -> Self {
        Self {
            lines: text.lines(),
            blocks_are_in_doubt: blocks_are_in_doubt(text),
            is_in_a_block: false,
            has_ended: false,
        }
    }

    fn text_of(&mut self, line: &str) -> String {
        without_pieces(line).unwrap_or_else(|beginning| {
            self.has_ended = true;
            beginning
        })
    }
}

impl Iterator for LinesWithoutCode<'_> {
    type Item = Line;

    fn next(&mut self) -> Option<Line> {
        while !self.has_ended {
            let line = self.lines.next()?;
            if Fence::of(line).is_some() {
                self.has_ended = self.blocks_are_in_doubt;
                self.is_in_a_block = !self.is_in_a_block;
                if self.is_in_a_block {
                    return Some(Line::Block);
                }
            } else if !self.is_in_a_block {
                let (rest, is_code) = after_the_marks_of_items(line);
                return Some(if rest.is_empty() {
                    Line::Text(String::new())
                } else if is_code {
                    Line::Block
                } else {
                    Line::Text(self.text_of(line))
                });
            }
        }
        None
    }
}

impl Fence {
    fn of(line: &str) -> Option<Self> {
        let (rest, _) = after_the_marks_of_items(line);
        let mark = rest.chars().next().filter(|mark| "`~".contains(*mark))?;
        let after = rest.trim_start_matches(mark);
        let marks = rest.len() - after.len();
        (marks >= MARKS_OF_A_BLOCK && !after.contains('`')).then(|| Self {
            mark,
            marks,
            column: line.trim_end().len() - rest.len(),
            is_bare: after.is_empty(),
        })
    }

    fn is_the_end_of(&self, first: &Self) -> bool {
        self.is_bare
            && (self.mark, self.marks, self.column) == (first.mark, first.marks, first.column)
    }
}

/// Only blocks that end as they begin, one after the other, are clear. More than one and without a language, the text
/// between two of them could be the block.
fn blocks_are_in_doubt(text: &str) -> bool {
    let mut open: Option<Fence> = None;
    let mut blocks = 0;
    let mut has_a_bare_one = false;
    for line in text.lines() {
        let Some(fence) = Fence::of(line) else {
            if line.contains("```") {
                return true;
            }
            continue;
        };
        open = match open {
            None => {
                blocks += 1;
                has_a_bare_one |= fence.is_bare;
                Some(fence)
            }
            Some(first) if fence.is_the_end_of(&first) => None,
            Some(_) => return true,
        };
    }
    open.is_some() || (blocks > 1 && has_a_bare_one)
}

/// After the marks of lists and quotes, and if there is the space of a block of code before or after one of them.
fn after_the_marks_of_items(line: &str) -> (&str, bool) {
    let mut rest = line.trim_end();
    let mut is_code = false;
    loop {
        let text = rest.trim_start();
        let spaces = &rest[..rest.len() - text.len()];
        is_code |= spaces.contains('\t') || spaces.len() >= SPACES_OF_A_BLOCK;
        match after_the_mark_of_an_item(text) {
            Some(inside) => rest = inside,
            None => return (text, is_code),
        }
    }
}

fn after_the_mark_of_an_item(text: &str) -> Option<&str> {
    if let Some(inside) = text.strip_prefix('>') {
        return Some(inside.strip_prefix(' ').unwrap_or(inside));
    }
    let after_a_number = text.trim_start_matches(|letter: char| letter.is_ascii_digit());
    let marks: &[&str] = if after_a_number.len() < text.len() {
        &[". ", ") "]
    } else {
        &["- ", "* ", "+ "]
    };
    marks
        .iter()
        .find_map(|mark| after_a_number.strip_prefix(mark))
}

/// `Err` has only what comes before the doubt.
fn without_pieces(line: &str) -> Result<String, String> {
    let doubt = OTHER_MARKS_OF_CODE
        .iter()
        .filter_map(|mark| line.find(mark))
        .chain(first_piece_in_doubt(line))
        .min();
    let mut text = String::with_capacity(line.len());
    if let Some(end) = doubt {
        if push_without_folders(&mut text, &line[..end]) {
            text.push(LEFT_OUT);
        }
        return Err(text);
    }
    let mut rest = line;
    while let Some((before, code, after)) = split_at_a_piece(rest) {
        if !push_without_folders(&mut text, before) {
            return Err(text);
        }
        match name_in_a_piece(code) {
            Some(name) => text.push_str(name),
            None => text.push(LEFT_OUT),
        }
        rest = after;
    }
    if push_without_folders(&mut text, rest) {
        Ok(text)
    } else {
        Err(text)
    }
}

/// `false` when the text has to end there.
fn push_without_folders(text: &mut String, piece: &str) -> bool {
    let result = without_folders(piece);
    let (Ok(shown) | Err(shown)) = &result;
    text.push_str(shown);
    result.is_ok()
}

/// Where the first grave accent is, when they are not clearly in pairs.
fn first_piece_in_doubt(line: &str) -> Option<usize> {
    let mut rest = line;
    while let Some((_, code, after)) = split_at_a_piece(rest) {
        let has_a_space_at_an_end =
            code.starts_with(char::is_whitespace) || code.ends_with(char::is_whitespace);
        if code.is_empty() || has_a_space_at_an_end {
            return line.find('`');
        }
        rest = after;
    }
    if rest.contains('`') {
        line.find('`')
    } else {
        None
    }
}

/// What is before, inside and after the next piece. The groups of marks around it are equal.
fn split_at_a_piece(text: &str) -> Option<(&str, &str, &str)> {
    let (before, rest) = text.split_at(text.find('`')?);
    let inside = rest.trim_start_matches('`');
    let marks = &rest[..rest.len() - inside.len()];
    let (code, end) = inside.split_at(inside.find('`')?);
    let after = end.trim_start_matches('`');
    (end.len() - after.len() == marks.len()).then_some((before, code, after))
}

/// Of a whole path only the last one, as in the balloon of a tool.
fn name_in_a_piece(code: &str) -> Option<&str> {
    let name = if is_a_whole_path(code) && !code.contains(char::is_whitespace) {
        last_name(code)?
    } else {
        code
    };
    is_a_plain_name(name).then_some(name)
}

/// A file with its folders, a function, a type or a word. A space, an address, an assignment or a key is not one.
fn is_a_plain_name(code: &str) -> bool {
    let code = code.strip_suffix("()").unwrap_or(code);
    let (folders, name) = match code.rfind(['/', '\\']) {
        Some(bar) => (&code[..bar], &code[bar + 1..]),
        None => ("", code),
    };
    // Two points inside of a folder would be the name of a computer.
    let are_folders = folders
        .split(['/', '\\'])
        .all(|folder| is_a_part_of_a_name(folder.trim_start_matches('.')));
    let mut parts = name
        .split("::")
        .flat_map(|part| part.split(['.', '<', '>']));
    are_folders && !code.is_empty() && (is_a_file(name) || parts.all(is_a_part_of_a_name))
}

/// Its name may have digits, as the ones with a date do.
pub(super) fn is_a_file(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(name, ending)| {
        !name.is_empty()
            && name
                .chars()
                .all(|letter| is_of_a_name(letter) || letter == '.')
            && (1..=LONGEST_ENDING).contains(&ending.len())
            && ending.starts_with(|letter: char| letter.is_ascii_alphabetic())
            && ending.bytes().all(|byte| byte.is_ascii_alphanumeric())
    })
}

fn is_a_part_of_a_name(part: &str) -> bool {
    let has_a_digit = part.contains(char::is_numeric);
    part.chars().all(is_of_a_name)
        && (!has_a_digit || part.chars().count() <= LONGEST_NAME_WITH_A_DIGIT)
}

fn is_of_a_name(letter: char) -> bool {
    letter.is_alphanumeric() || "_-*".contains(letter)
}
