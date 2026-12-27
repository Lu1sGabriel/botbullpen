//! Takes the folders out of the whole paths in what an agent wrote: they have the name of the user, and a balloon is seen
//! by whoever looks at the screen. A path that begins in the project, as `src/login.rs`, stays.

use super::code_in_a_text::{LEFT_OUT, is_a_file};

/// What may come after a path without being a part of it.
const AFTER_A_PATH: &str = ".,;:!?)]}>\"'”’»*_…";
/// The folders with one folder for each user. Farther from the root it is a folder of a project.
const FOLDERS_OF_USERS: [&str; 2] = ["users", "home"];
const FARTHEST_FOLDER_OF_USERS: usize = 1;
/// They come before the root, or only lead to it.
const NOT_COUNTED: [&str; 8] = ["", ".", "..", "?", "file:", "mnt", "wsl$", "wsl.localhost"];

/// `Err` has only what comes before a path of which the end is in doubt: a folder with a space would continue as if it
/// were the sentence.
pub(super) fn without_folders(text: &str) -> Result<String, String> {
    let mut shown = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = start_of_a_path(rest, 0) {
        shown.push_str(&rest[..start]);
        let before = rest[..start].chars().next_back();
        rest = &rest[start..];
        if let Some(end) = before.and_then(closing_mark).and_then(|end| rest.find(end)) {
            push_the_name(&mut shown, &rest[..end]);
            rest = &rest[end..];
            continue;
        }
        let next_path = start_of_a_path(rest, 1).unwrap_or(rest.len());
        let end = rest[..next_path]
            .find(char::is_whitespace)
            .unwrap_or(next_path);
        let path = rest[..end].trim_end_matches(|letter| AFTER_A_PATH.contains(letter));
        let may_continue =
            bars(&rest[end..next_path]).any(|(_, bar)| bars(path).any(|(_, other)| other == bar));
        if may_continue || is_the_folder_of_a_user(path) {
            shown.push(LEFT_OUT);
            return Err(shown);
        }
        push_the_name(&mut shown, path);
        rest = &rest[path.len()..];
    }
    shown.push_str(rest);
    Ok(shown)
}

pub(super) fn is_a_whole_path(text: &str) -> bool {
    start_of_a_path(text, 0) == Some(0)
}

/// `None` when it is the folder of a user.
pub(super) fn last_name(path: &str) -> Option<&str> {
    (!is_the_folder_of_a_user(path)).then(|| after_the_last_bar(path))
}

pub(super) fn after_the_last_bar(path: &str) -> &str {
    let path = path.trim_end_matches(['/', '\\']);
    let start = bars(path)
        .last()
        .map_or(0, |(index, bar)| index + bar.len_utf8());
    &path[start..]
}

fn push_the_name(shown: &mut String, path: &str) {
    // With a space, what comes after the last bar could be a part of a command.
    let is_a_name = |name: &&str| {
        !name.contains(|letter: char| "=?&#%".contains(letter))
            && (!path.contains(char::is_whitespace) || is_a_file(name))
    };
    match last_name(path).filter(is_a_name) {
        Some(name) => shown.push_str(name),
        None => shown.push(LEFT_OUT),
    }
}

fn is_the_folder_of_a_user(path: &str) -> bool {
    let mut folders: Vec<&str> = path
        .split(['/', '\\'])
        .filter(|folder| !NOT_COUNTED.contains(folder))
        .collect();
    folders.pop();
    let parent = folders
        .len()
        .checked_sub(1)
        .map(|index| (index, folders[index]));
    parent.is_some_and(|(index, folder)| {
        index <= FARTHEST_FOLDER_OF_USERS
            && FOLDERS_OF_USERS
                .iter()
                .any(|users| folder.eq_ignore_ascii_case(users))
    })
}

/// The code of a character that cannot be seen starts with a bar too, and it is a part of the name.
fn bars(text: &str) -> impl Iterator<Item = (usize, char)> {
    text.char_indices().filter(|(index, letter)| {
        *letter == '/' || (*letter == '\\' && !text[*index..].starts_with("\\u{"))
    })
}

fn closing_mark(before: char) -> Option<char> {
    match before {
        '"' | '\'' => Some(before),
        '“' => Some('”'),
        '«' => Some('»'),
        _ => None,
    }
}

/// From this byte on. A path that begins inside of another one is a part of it.
fn start_of_a_path(text: &str, from: usize) -> Option<usize> {
    let mut starts = text.char_indices().skip_while(|(index, _)| *index < from);
    starts.find_map(|(index, _)| {
        // Two asterisks may be around it.
        let before = text[..index].trim_end_matches('*').chars().next_back();
        let is_inside_of_another = from > 0 && before.is_some_and(|letter| "/\\:".contains(letter));
        (!is_inside_of_another && begins_a_path(before, &text[index..])).then_some(index)
    })
}

fn begins_a_path(before: Option<char>, text: &str) -> bool {
    if before.is_some_and(char::is_alphanumeric) {
        return false;
    }
    let begins_with = |beginnings: &[&str]| {
        beginnings.iter().any(|beginning| {
            text.get(..beginning.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(beginning))
        })
    };
    let is_after = |letters: &str| before.is_some_and(|letter| letters.contains(letter));
    let mut letters = text.chars();
    let is_a_drive = letters
        .next()
        .is_some_and(|letter| letter.is_ascii_alphabetic())
        && letters.next() == Some(':')
        && letters.next().is_some_and(|letter| "/\\".contains(letter));
    let is_in_a_share = begins_with(&["\\\\"]) && !text[1..].starts_with("\\u{") && !is_after("\\");
    let goes_up = begins_with(&["../", "..\\"]) && !is_after("./\\");
    is_a_drive
        || is_in_a_share
        || goes_up
        || begins_with(&["file:/", "~/", "~\\"])
        || text.starts_with("Users/")
        || text.starts_with("Users\\")
        || (!is_after("./\\<~") && begins_at_the_root(before, text))
}

/// With one bar it is something else, as `/help`. With two after two points it is the address of a page.
fn begins_at_the_root(before: Option<char>, text: &str) -> bool {
    let word = text.split(char::is_whitespace).next().unwrap_or_default();
    let is_an_address = before == Some(':') && text.starts_with("//");
    text.starts_with('/')
        && !text.starts_with("/*")
        && !is_an_address
        && word.contains(char::is_alphanumeric)
        && bars(word).count() > 1
}
