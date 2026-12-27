//! Which words of an agent a balloon may show: only the ones that are surely ordinary.
//!
//! A balloon is seen by whoever looks at the screen, which may be filmed. The forms of a secret, a command or a path never
//! end, so none of them is looked for here: what does not have a form of this file is not shown. The panel of the person
//! has the whole text.

use std::env;
use std::ffi::OsString;
use std::fmt;
use std::ops::RangeInclusive;
use std::path::Path;

/// "internacionalização" has 19. A key made only of letters is almost always longer.
const LONGEST_WORD: usize = 20;
/// As "passo-a-passo".
const MOST_WORDS_IN_ONE: usize = 3;
const MOST_CAPITALS: usize = 12;
/// As `OfficeFacts` or "JavaScript". In a key made only of letters the case changes all the time.
const MOST_CAPITALS_INSIDE: usize = 2;
const LONGEST_NAME_IN_A_CODE: usize = 30;
/// As `utf8` or `2026`, only in the name of a file or of a site.
const LONGEST_PART_WITH_A_DIGIT: usize = 6;
/// A code that the bank or a site sends has six. All the numbers side by side count as one.
const MOST_DIGITS: usize = 4;
/// The address of a computer has four.
const MOST_GROUPS_OF_DIGITS: usize = 3;
const UNITS: [&str; 7] = ["%", "x", "ms", "s", "KB", "MB", "GB"];
/// At each side of a word, or alone, as in "2 ** 8".
const MOST_MARKS_TOGETHER: usize = 3;

/// The files that people know by their ending.
const ENDINGS: &str = "bat bmp c cfg conf cpp cs css csv dll doc docx env exe gif go gradle h hpp htm html ico ini java \
    jpeg jpg js json jsx kt less lock log lua md mjs mp3 mp4 pdf php png properties ps1 py rb rs scss sh sql svg swift \
    toml ts tsx txt vue xlsx xml yaml yml";

/// Shorter ones, as "https" or "rustfmt", are only looked at in groups.
const SHORTEST_KEY: usize = 8;
const CONSONANTS_OF_A_KEY: usize = 5;
const CONSONANTS_OF_A_PART_OF_A_KEY: usize = 4;
/// What Portuguese and English have of these letters beside another consonant. In a key any pair may be there.
const RARE_CONSONANTS: [char; 5] = ['j', 'q', 'v', 'x', 'z'];
const PAIRS_WITH_A_RARE_ONE: &str = "vr vl vs vt xc xp xt xm xh xf xs js ql qs zz zm zh zl nx nj bj dj rj sj tz nz rz lz \
    dz lv rv nv dv sv mv bv lq rq cq nq sq kq dq bq tv";

/// The name of the folder of the user, which is almost always the name of a person.
pub(super) struct UserNames(Vec<String>);

/// From the system, so that who forgets to give them does not show them.
impl Default for UserNames {
    fn default() -> Self {
        Self::of_folders(
            ["USERPROFILE", "HOME", "USERNAME"]
                .into_iter()
                .filter_map(env::var_os),
        )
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
        without_accents(text)
            .split(|letter: char| !letter.is_alphanumeric())
            .any(|part| self.0.iter().any(|name| name == part))
    }
}

/// "Maria de Souza" is "maria" and "souza": without the "de", almost every sentence would lose a word.
fn parts_of_a_name(name: &str) -> Vec<String> {
    const LINKS: [&str; 11] = [
        "da", "das", "de", "del", "di", "do", "dos", "du", "la", "le", "van",
    ];
    let parts: Vec<String> = without_accents(name)
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect();
    let is_a_name = |part: &String| part.len() > 1 && !LINKS.contains(&part.as_str());
    if parts.iter().any(is_a_name) {
        parts.into_iter().filter(is_a_name).collect()
    } else {
        parts
    }
}

/// In small letters, each one without its accent, also when the accent is a character of its own.
fn without_accents(text: &str) -> String {
    const ACCENTED: [(char, &str); 8] = [
        ('a', "áàâãäå"),
        ('c', "ç"),
        ('e', "éèêë"),
        ('i', "íìîï"),
        ('n', "ñ"),
        ('o', "óòôõöø"),
        ('u', "úùûü"),
        ('y', "ýÿ"),
    ];
    let is_an_accent = |letter: &char| ('\u{300}'..='\u{36f}').contains(letter);
    text.chars()
        .flat_map(char::to_lowercase)
        .filter(|letter| !is_an_accent(letter))
        .map(|letter| {
            let plain = ACCENTED.iter().find(|(_, all)| all.contains(letter));
            plain.map_or(letter, |(plain, _)| *plain)
        })
        .collect()
}

/// What can be shown of each word of a sentence. `None` in the place of the ones that are not surely ordinary: some only
/// tell what they are by the ones beside them.
pub(super) fn ordinary_parts(words: &[&str], user: &UserNames) -> Vec<Option<String>> {
    words
        .chunk_by(|one, next| Neighbour::of(one) == Neighbour::of(next))
        .flat_map(|group| {
            let secret = match Neighbour::of(group[0]) {
                Neighbour::OfNumbers => long_number_in(group),
                Neighbour::OfWordsWith(_) => {
                    is_a_key_in_groups(group).then_some(0..=group.len() - 1)
                }
            };
            group.iter().enumerate().map(move |(place, word)| {
                let is_secret = secret.as_ref().is_some_and(|all| all.contains(&place));
                ordinary_part(word, user).filter(|_| !is_secret)
            })
        })
        .collect()
}

/// Words side by side that may be only one secret.
#[derive(PartialEq, Eq)]
enum Neighbour {
    /// A number, or what may be between two of them: marks and very short words.
    OfNumbers,
    /// With this many letters.
    OfWordsWith(usize),
}

impl Neighbour {
    fn of(word: &str) -> Self {
        const MOST_LETTERS_BETWEEN_NUMBERS: usize = 2;
        match letters_in(word) {
            0..=MOST_LETTERS_BETWEEN_NUMBERS => Self::OfNumbers,
            letters => Self::OfWordsWith(letters),
        }
    }
}

/// From its first group to its last one. A date, an hour and "12 de 340" are not one.
fn long_number_in(words: &[&str]) -> Option<RangeInclusive<usize>> {
    let has_a_digit = |word: &&str| digits_in(word) > 0;
    let all = words.iter().position(has_a_digit)?..=words.iter().rposition(has_a_digit)?;
    let is_exact = match words[all.clone()] {
        [one] => is_a_date_or_an_hour(sides_of(one).1),
        [_, "de" | "of", _] => true,
        _ => false,
    };
    let digits: usize = words.iter().map(|word| digits_in(word)).sum();
    (!is_exact && digits > MOST_DIGITS).then_some(all)
}

fn letters_in(text: &str) -> usize {
    text.chars().filter(|letter| letter.is_alphabetic()).count()
}

fn digits_in(text: &str) -> usize {
    text.bytes().filter(u8::is_ascii_digit).count()
}

/// As "xkcd qwrt yplm nbvz": of the same size, and one of them cannot be said.
fn is_a_key_in_groups(words: &[&str]) -> bool {
    const FEWEST_GROUPS: usize = 3;
    const LONGEST_GROUP: usize = 8;
    let is_of_the_same_size = |word: &&str| letters_in(word) == letters_in(words[0]);
    words.len() >= FEWEST_GROUPS
        && letters_in(words[0]) <= LONGEST_GROUP
        && words.iter().all(is_of_the_same_size)
        && words.iter().any(|word| {
            let word = without_accents(word);
            !word.contains(is_a_vowel) || cannot_be_said(&word, CONSONANTS_OF_A_PART_OF_A_KEY)
        })
}

fn is_a_vowel(letter: char) -> bool {
    "aeiouy".contains(letter)
}

/// With this many consonants in a row, or two that are never side by side. Of a word without accents. A double letter
/// and a pair as "th" count once, and the "w" of "down" is a vowel.
fn cannot_be_said(word: &str, too_many: usize) -> bool {
    let is_rare = |letter| RARE_CONSONANTS.contains(&letter);
    let mut consonants = 0;
    let mut last = 'a';
    for letter in word.chars().filter(char::is_ascii_lowercase) {
        if is_a_vowel(letter) || (letter == 'w' && is_a_vowel(last)) {
            consonants = 0;
        } else if letter != last && (letter != 'h' || is_a_vowel(last)) {
            consonants += 1;
        }
        let is_a_strange_pair = !is_a_vowel(letter)
            && !is_a_vowel(last)
            && (is_rare(letter) || is_rare(last))
            && !PAIRS_WITH_A_RARE_ONE.contains(&format!("{last}{letter}"));
        if consonants >= too_many || is_a_strange_pair {
            return true;
        }
        last = letter;
    }
    false
}

/// What can be shown of a word, with the marks around it but without the ones of Markdown. `None` when it is not surely
/// ordinary.
fn ordinary_part(word: &str, user: &UserNames) -> Option<String> {
    if is_only_marks(word) {
        return has_few_marks(word).then(|| word.to_owned());
    }
    let (before, inside, after) = sides_of(word);
    let is_a_code = before.contains('`') && after.contains('`');
    let shown = known_form(inside, is_a_code).filter(|shown| !user.are_in(shown))?;
    let [before, after] = [before, after].map(|marks| marks.replace(['`', '*', '_'], ""));
    (has_few_marks(&before) && has_few_marks(&after)).then(|| format!("{before}{shown}{after}"))
}

/// The marks before it, the word and the marks after it.
fn sides_of(word: &str) -> (&str, &str, &str) {
    let start = word.trim_start_matches(is_around_a_word);
    let inside = start.trim_end_matches(|mark| mark == '.' || is_around_a_word(mark));
    let before = &word[..word.len() - start.len()];
    (before, inside, &start[inside.len()..])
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
        || text.split_once('/').is_some_and(is_two_words)
        || has_one_digit_at_the_end(text)
        || text.strip_suffix("(s").is_some_and(is_a_word);
    if is_shown_whole {
        Some(text)
    } else if text.contains("://") || text.starts_with("www.") {
        site_of(text)
    } else {
        file_of_a_path(text)
    }
}

/// As UTF-8 or HTTP/2.
fn has_one_digit_at_the_end(text: &str) -> bool {
    text.split_once(['-', '/'])
        .is_some_and(|(word, digit)| is_a_word(word) && digit.len() == 1 && has_only_digits(digit))
}

/// Of any language, with hyphens or apostrophes inside.
fn is_a_word(text: &str) -> bool {
    let parts: Vec<&str> = text.split(['-', '–', '—', '\'', '’']).collect();
    parts.len() <= MOST_WORDS_IN_ONE && are_words(&parts)
}

pub(super) fn are_words(parts: &[&str]) -> bool {
    parts.iter().all(|part| has_only_letters(part)) && !is_a_key_in_groups(parts)
}

fn has_only_letters(text: &str) -> bool {
    let is_short = !text.is_empty() && text.chars().nth(LONGEST_WORD).is_none();
    is_short && text.chars().all(char::is_alphabetic) && !is_a_key(text)
}

/// A key made only of letters. A short one passes, and about one in twenty-five of the ones with sixteen.
fn is_a_key(text: &str) -> bool {
    let letters = text.chars().count();
    let capitals = text.chars().filter(|letter| letter.is_uppercase()).count();
    let is_a_capital_inside =
        |(one, next): &(char, char)| one.is_lowercase() && next.is_uppercase();
    let pairs = text.chars().zip(text.chars().skip(1));
    pairs.filter(is_a_capital_inside).count() > MOST_CAPITALS_INSIDE
        || capitals > MOST_CAPITALS
        || (letters >= SHORTEST_KEY && cannot_be_said(&without_accents(text), CONSONANTS_OF_A_KEY))
}

/// As 12, 3,5, 40%, 30MB, 10:30, 3/4, 3-4 or #123.
fn is_a_number(text: &str) -> bool {
    let number = text.strip_prefix('#').unwrap_or(text);
    let without_unit = UNITS.iter().find_map(|unit| number.strip_suffix(unit));
    let number = without_unit.unwrap_or(number);
    let groups = || number.split([',', '.', ':', '/', '-']);
    let is_short = digits_in(number) <= MOST_DIGITS && groups().count() <= MOST_GROUPS_OF_DIGITS;
    (is_short && groups().all(has_only_digits)) || is_a_date_or_an_hour(number)
}

/// As 27/12/2026, 2026-12-27 or 10:30:15, exactly.
fn is_a_date_or_an_hour(text: &str) -> bool {
    let has_groups = |mark: char, sizes: [usize; 3]| {
        text.split(mark).map(str::len).eq(sizes) && text.split(mark).all(has_only_digits)
    };
    has_groups('/', [2, 2, 4]) || has_groups('-', [4, 2, 2]) || has_groups(':', [2, 2, 2])
}

fn has_only_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// A function or a type, as `parse_version`. A key almost always has a digit.
fn is_a_name_in_a_code(text: &str) -> bool {
    text.len() <= LONGEST_NAME_IN_A_CODE && are_words(&text.split('_').collect::<Vec<_>>())
}

/// The name of a file, without folders, or a hidden one as `.gitignore`.
pub(super) fn is_a_file(name: &str) -> bool {
    if let Some(hidden) = name.strip_prefix('.') {
        return has_only_letters(hidden);
    }
    name.rsplit_once('.').is_some_and(|(name, ending)| {
        let parts: Vec<&str> = name.split(['.', '-', '_', ' ']).collect();
        is_an_ending(ending)
            && digits_in(name) <= MOST_DIGITS
            && parts.iter().all(|part| is_a_part_of_a_name(part))
            && !is_a_key_in_groups(&parts)
    })
}

pub(super) fn is_an_ending(text: &str) -> bool {
    ENDINGS.split(' ').any(|ending| ending == text)
}

fn is_a_part_of_a_name(text: &str) -> bool {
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
    // The address of a computer ends with a number.
    let is_a_name = |(name, ending): (&str, &str)| {
        has_only_letters(ending)
            && digits_in(name) <= MOST_DIGITS
            && name.split(['.', '-']).all(is_a_part_of_a_name)
    };
    let is_a_site = site == "localhost" || site.rsplit_once('.').is_some_and(is_a_name);
    is_a_site.then_some(site)
}

/// The port of a computer, or the line of a file.
fn without_the_number(text: &str) -> &str {
    match text.rsplit_once(':') {
        Some((before, number)) if has_only_digits(number) => before,
        _ => text,
    }
}
