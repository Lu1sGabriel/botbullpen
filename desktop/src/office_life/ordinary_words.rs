//! Which words of an agent a balloon may show: only the ones that are surely ordinary.
//!
//! A balloon is seen by whoever looks at the screen, which may be filmed. The forms of a secret, a command or a path never
//! end, so none of them is looked for here: what does not have a form of this file is not shown. The panel of the person
//! has the whole text.

use std::env;
use std::ffi::OsString;
use std::fmt;
use std::path::Path;

/// "internacionalização" has 19. A key made only of letters is almost always longer.
const LONGEST_WORD: usize = 20;
/// As "passo-a-passo".
const MOST_WORDS_IN_ONE: usize = 3;
/// As `OfficeFacts` or "JavaScript". In a key made only of letters the case changes all the time.
const MOST_CAPITALS_INSIDE: usize = 2;
const LONGEST_NAME_IN_A_CODE: usize = 30;
/// As `utf8` or `2026`, only in the name of a file or of a site.
const LONGEST_PART_WITH_A_DIGIT: usize = 6;
const MOST_DIGITS_IN_A_ROW: usize = 5;
/// As 10:30:15 or 27/12/2026. The address of a computer has four groups.
const MOST_GROUPS_OF_DIGITS: usize = 3;
/// At each side of a word, or alone, as in "2 ** 8".
const MOST_MARKS_TOGETHER: usize = 3;

/// The files that people know by their ending.
const ENDINGS: &str = "bat bmp c cfg conf cpp cs css csv dll doc docx env exe gif go gradle h hpp htm html ico ini java \
    jpeg jpg js json jsx kt less lock log lua md mjs mp3 mp4 pdf php png properties ps1 py rb rs scss sh sql svg swift \
    toml ts tsx txt vue xlsx xml yaml yml";

/// The name of the folder of the user, which is almost always the name of a person.
pub(super) struct UserNames(Vec<String>);

/// From the system, so that who forgets to give them does not show them.
impl Default for UserNames {
    fn default() -> Self {
        Self::of_folders(["USERPROFILE", "HOME"].into_iter().filter_map(env::var_os))
    }
}

/// Never the names: they would go to a log together with whoever has them.
impl fmt::Debug for UserNames {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("UserNames")
    }
}

impl UserNames {
    pub(super) fn of_folders(folders: impl IntoIterator<Item = OsString>) -> Self {
        let names = folders.into_iter().flat_map(|folder| {
            let name = Path::new(&folder).file_name().unwrap_or_default();
            parts_of_a_name(&name.to_string_lossy())
        });
        Self(names.collect())
    }

    /// As a whole word or as a part of one with hyphens or other marks. "Ana" is not in "banana".
    pub(super) fn are_in(&self, text: &str) -> bool {
        text.split(|letter: char| !letter.is_alphanumeric())
            .any(|part| self.0.contains(&part.to_lowercase()))
    }
}

/// "Maria de Souza" is "maria" and "souza": without the "de", almost every sentence would lose a word.
fn parts_of_a_name(name: &str) -> Vec<String> {
    const SHORTEST_PART: usize = 3;
    let parts: Vec<String> = name
        .to_lowercase()
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect();
    let is_long = |part: &String| part.chars().count() >= SHORTEST_PART;
    if parts.iter().any(is_long) {
        parts.into_iter().filter(is_long).collect()
    } else {
        parts
    }
}

/// What can be shown of a word, with the marks around it but without the ones of Markdown. `None` when it is not surely
/// ordinary.
pub(super) fn ordinary_part(word: &str, user: &UserNames) -> Option<String> {
    if is_only_marks(word) {
        return has_few_marks(word).then(|| word.to_owned());
    }
    let start = word.trim_start_matches(is_around_a_word);
    let inside = start.trim_end_matches(|mark| mark == '.' || is_around_a_word(mark));
    let before = &word[..word.len() - start.len()];
    let after = &start[inside.len()..];
    let is_a_code = before.contains('`') && after.contains('`');
    let shown = known_form(inside, is_a_code).filter(|shown| !user.are_in(shown))?;
    let [before, after] = [before, after].map(|marks| marks.replace(['`', '*', '_'], ""));
    (has_few_marks(&before) && has_few_marks(&after)).then(|| format!("{before}{shown}{after}"))
}

/// The place of a piece of code is not one.
pub(super) fn is_only_marks(word: &str) -> bool {
    !word.contains(|letter: char| letter.is_alphanumeric() || letter.is_control())
}

fn has_few_marks(marks: &str) -> bool {
    marks.chars().nth(MOST_MARKS_TOGETHER).is_none()
}

/// An emoji too. A bar, a dollar, a hyphen and the others are a part of what they are beside.
fn is_around_a_word(mark: char) -> bool {
    "()[]{}<>\"'`*_,;:!?".contains(mark) || !(mark.is_ascii() || mark.is_alphanumeric())
}

fn known_form(text: &str, is_a_code: bool) -> Option<&str> {
    let is_two_words = |(one, other)| is_a_word(one) && is_a_word(other);
    let is_shown_whole = is_a_word(text)
        || is_a_number(text)
        || is_a_file(text)
        || (is_a_code && is_a_name_in_a_code(text))
        || text.split_once('/').is_some_and(is_two_words);
    if is_shown_whole {
        Some(text)
    } else if text.contains("://") || text.starts_with("www.") {
        site_of(text)
    } else {
        file_of_a_path(text)
    }
}

/// Of any language, with hyphens or apostrophes inside.
fn is_a_word(text: &str) -> bool {
    let parts = || text.split(['-', '–', '—', '\'', '’']);
    parts().count() <= MOST_WORDS_IN_ONE && parts().all(has_only_letters)
}

fn has_only_letters(text: &str) -> bool {
    let is_short = !text.is_empty() && text.chars().nth(LONGEST_WORD).is_none();
    let is_a_capital_inside =
        |(one, next): &(char, char)| one.is_lowercase() && next.is_uppercase();
    is_short
        && text.chars().all(char::is_alphabetic)
        && text
            .chars()
            .zip(text.chars().skip(1))
            .filter(is_a_capital_inside)
            .count()
            <= MOST_CAPITALS_INSIDE
}

/// As 12, 3,5, 40%, 10:30, 3/4 or #123.
fn is_a_number(text: &str) -> bool {
    let number = text.strip_prefix('#').unwrap_or(text);
    let number = number.strip_suffix('%').unwrap_or(number);
    let groups = || number.split([',', '.', ':', '/']);
    groups().count() <= MOST_GROUPS_OF_DIGITS
        && groups().all(|group| group.len() <= MOST_DIGITS_IN_A_ROW && has_only_digits(group))
}

fn has_only_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// A function or a type, as `parse_version`. A key almost always has a digit.
fn is_a_name_in_a_code(text: &str) -> bool {
    text.len() <= LONGEST_NAME_IN_A_CODE && text.split('_').all(has_only_letters)
}

/// The name of a file, without folders, or a hidden one as `.gitignore`.
pub(super) fn is_a_file(name: &str) -> bool {
    if let Some(hidden) = name.strip_prefix('.') {
        return has_only_letters(hidden);
    }
    name.rsplit_once('.').is_some_and(|(name, ending)| {
        is_an_ending(ending) && name.split(['.', '-', '_', ' ']).all(is_a_part_of_a_name)
    })
}

pub(super) fn is_an_ending(text: &str) -> bool {
    ENDINGS.split(' ').any(|ending| ending == text)
}

pub(super) fn is_a_part_of_a_name(text: &str) -> bool {
    has_only_letters(text)
        || (!text.is_empty()
            && text.len() <= LONGEST_PART_WITH_A_DIGIT
            && text.bytes().all(|byte| byte.is_ascii_alphanumeric()))
}

pub(super) fn last_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or_default()
}

/// Of a path inside of a sentence, which may have the number of a line after it. An assignment with a bar is not one.
fn file_of_a_path(text: &str) -> Option<&str> {
    let path = without_the_number(text);
    let has_a_drive = path.get(1..2) == Some(":");
    let folders = if has_a_drive { &path[2..] } else { path };
    let is_a_path = folders
        .chars()
        .all(|letter| letter.is_alphanumeric() || "/\\._-~".contains(letter));
    let name = last_name(path);
    (is_a_path && is_a_file(name)).then_some(name)
}

/// The first page in the text, without the user, the password, the port, the path and what comes after it.
pub(super) fn site_of(text: &str) -> Option<&str> {
    let address = text.split_whitespace().find_map(|word| {
        word.strip_prefix("https://")
            .or_else(|| word.strip_prefix("http://"))
            .or_else(|| word.starts_with("www.").then_some(word))
    })?;
    let place = address.split(['/', '?', '#']).next()?;
    let site = without_the_number(place.rsplit('@').next()?);
    let is_a_site = site == "localhost"
        || (site.contains('.') && site.split(['.', '-']).all(is_a_part_of_a_name));
    is_a_site.then_some(site)
}

/// The port of a computer, or the line of a file.
fn without_the_number(text: &str) -> &str {
    match text.rsplit_once(':') {
        Some((before, number)) if has_only_digits(number) => before,
        _ => text,
    }
}
