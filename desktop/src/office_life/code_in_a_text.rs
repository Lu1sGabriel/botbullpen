//! Takes the code out of what an agent wrote.
//!
//! A balloon is seen by whoever looks at the screen, and a command may have a password. The panel of the person has the
//! whole text. In doubt it is code: a text that is still coming may not have the end of a block yet.

use std::str::Lines;

/// Where a piece of code was. A [`CleanText`](crate::clean_text::CleanText) never has this character.
pub(super) const LEFT_OUT: char = '\0';

/// In Markdown a line with this many spaces, after an empty one, is code.
const SPACES_OF_A_BLOCK: usize = 4;
/// The least marks that begin a block.
const MARKS_OF_A_BLOCK: usize = 3;
/// A longer one with a digit looks more like a key than like `Vec2` or `u128`.
const LONGEST_NAME_WITH_A_DIGIT: usize = 6;
/// No ending of a file that people know is longer.
pub(super) const LONGEST_ENDING: usize = 5;

pub(super) enum Line {
    /// With [`LEFT_OUT`] in the place of each piece of code that is not a name.
    Text(String),
    /// A whole block, once.
    Block,
}

/// The line that began a block.
struct Fence {
    mark: char,
    marks: usize,
    /// Of the line, before the marks.
    before: usize,
    is_in_a_quote: bool,
}

pub(super) struct LinesWithoutCode<'a> {
    lines: Lines<'a>,
    block: Option<Fence>,
    /// How many grave accents end the piece that began in a line before.
    piece: Option<usize>,
    may_begin_with_spaces: bool,
}

impl<'a> LinesWithoutCode<'a> {
    pub(super) fn of(text: &'a str) -> Self {
        Self {
            lines: text.lines(),
            block: None,
            piece: None,
            may_begin_with_spaces: true,
        }
    }

    /// `None` when the whole line is inside of a piece that began before.
    fn without_pieces(&mut self, line: &str) -> Option<String> {
        let mut rest = line;
        if let Some(marks) = self.piece {
            let (_, after) = split_at_marks(rest, marks)?;
            self.piece = None;
            rest = after;
            if rest.trim().is_empty() {
                return None;
            }
        }
        let mut text = String::with_capacity(rest.len());
        while let Some(start) = rest.find('`') {
            text.push_str(&rest[..start]);
            let marks = count_of(rest, start, '`');
            let after = &rest[start + marks..];
            let Some((code, after)) = split_at_marks(after, marks) else {
                text.push(LEFT_OUT);
                if marks >= MARKS_OF_A_BLOCK {
                    self.block = Some(Fence {
                        mark: '`',
                        marks,
                        before: line.len() - line.trim_start().len(),
                        is_in_a_quote: line.trim_start().starts_with('>'),
                    });
                } else {
                    self.piece = Some(marks);
                }
                return Some(text);
            };
            if is_a_plain_name(code) {
                text.push_str(code);
            } else {
                text.push(LEFT_OUT);
            }
            rest = after;
        }
        text.push_str(rest);
        Some(text)
    }
}

impl Iterator for LinesWithoutCode<'_> {
    type Item = Line;

    fn next(&mut self) -> Option<Line> {
        loop {
            let line = self.lines.next()?;
            if let Some(fence) = &self.block {
                if fence.ends_in(line) {
                    self.block = None;
                    self.may_begin_with_spaces = true;
                }
                continue;
            }
            if let Some(fence) = Fence::that_begins_in(line) {
                self.block = Some(fence);
                self.piece = None;
                return Some(Line::Block);
            }
            if line.trim().is_empty() {
                self.piece = None;
                self.may_begin_with_spaces = true;
                return Some(Line::Text(String::new()));
            }
            if self.may_begin_with_spaces && begins_with_the_spaces_of_a_block(line) {
                return Some(Line::Block);
            }
            self.may_begin_with_spaces = false;
            if let Some(text) = self.without_pieces(line) {
                return Some(Line::Text(text));
            }
        }
    }
}

impl Fence {
    /// Also inside of a list or a quote, where the marks come after the ones of the item.
    fn that_begins_in(line: &str) -> Option<Self> {
        let mut rest = line.trim_start();
        while let Some(inside) = inside_of_an_item(rest) {
            rest = inside.trim_start();
        }
        let mark = rest.chars().next().filter(|mark| "`~".contains(*mark))?;
        let marks = count_of(rest, 0, mark);
        // With an end in the same line it is a piece of a sentence.
        let is_a_piece = mark == '`' && rest[marks..].contains("```");
        (marks >= MARKS_OF_A_BLOCK && !is_a_piece).then(|| Self {
            mark,
            marks,
            before: line.len() - rest.len(),
            is_in_a_quote: line.trim_start().starts_with('>'),
        })
    }

    /// Marks that are farther to the right are a part of the code.
    fn ends_in(&self, line: &str) -> bool {
        let rest = line.trim_start_matches(|letter: char| {
            letter.is_whitespace() || (self.is_in_a_quote && letter == '>')
        });
        let before = line.len() - rest.len();
        let marks = count_of(rest, 0, self.mark);
        before < self.before + SPACES_OF_A_BLOCK
            && marks >= self.marks
            && rest[marks..].trim().is_empty()
    }
}

fn inside_of_an_item(line: &str) -> Option<&str> {
    let of_a_list = ["- ", "* ", "+ ", ">"]
        .iter()
        .find_map(|mark| line.strip_prefix(mark));
    of_a_list.or_else(|| {
        let after = line.trim_start_matches(|letter: char| letter.is_ascii_digit());
        let is_a_number = after.len() < line.len();
        is_a_number
            .then(|| {
                after
                    .strip_prefix(". ")
                    .or_else(|| after.strip_prefix(") "))
            })
            .flatten()
    })
}

fn begins_with_the_spaces_of_a_block(line: &str) -> bool {
    let spaces = &line[..line.len() - line.trim_start().len()];
    spaces.contains('\t') || spaces.len() >= SPACES_OF_A_BLOCK
}

/// How many of these marks, of one byte each, there are from `start` on.
fn count_of(text: &str, start: usize, mark: char) -> usize {
    let rest = &text[start..];
    rest.len() - rest.trim_start_matches(mark).len()
}

/// What is before and after the first group of exactly this many grave accents.
fn split_at_marks(text: &str, marks: usize) -> Option<(&str, &str)> {
    let mut from = 0;
    while let Some(found) = text[from..].find('`') {
        let start = from + found;
        let count = count_of(text, start, '`');
        if count == marks {
            return Some((&text[..start], &text[start + count..]));
        }
        from = start + count;
    }
    None
}

/// A file with its folders, a function, a type or a word. A space, an address, an assignment or a key is not one.
fn is_a_plain_name(code: &str) -> bool {
    let code = code.strip_suffix("()").unwrap_or(code);
    let (folders, name) = match code.rfind(['/', '\\']) {
        Some(bar) => (&code[..bar], &code[bar + 1..]),
        None => ("", code),
    };
    let mut folders = folders.split(['/', '\\']).enumerate();
    // Two points inside of a folder would be the name of a computer.
    let are_folders = folders.all(|(index, folder)| {
        folder.is_empty()
            || (index == 0 && is_a_drive(folder))
            || is_a_part_of_a_name(folder.trim_start_matches('.'))
    });
    let mut parts = name
        .split("::")
        .flat_map(|part| part.split(['.', '<', '>']));
    are_folders && !code.is_empty() && (is_a_file(name) || parts.all(is_a_part_of_a_name))
}

fn is_a_drive(folder: &str) -> bool {
    let letter = folder.strip_suffix(':').unwrap_or_default();
    letter.len() == 1 && letter.bytes().all(|byte| byte.is_ascii_alphabetic())
}

/// Its name may have digits, as the ones with a date do.
fn is_a_file(name: &str) -> bool {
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
