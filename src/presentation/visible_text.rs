//! Text from outside of the program, made safe to look at: what cannot be seen appears as its code, such
//! as `\u{202e}`.
//!
//! There are two rules. [`strict_text`] is for what the user approves or runs, where a character that only
//! looks like another one matters. [`readable_text`] is for prose and code of any language, where only what
//! hides or reorders the text matters.
//!
//! In both, a code that is typed in the text looks the same as the code of a real character: the letters
//! `\u{202e}` and the character U+202E are shown alike. A screen has to tell, in a line of its own, that some
//! characters are shown as codes.
//!
//! Both read the whole text. A screen calls them once for each text and keeps the result, never at each
//! frame.

use std::fmt::Write;

use serde_json::Value;

/// A longer run of spaces is shown as a count.
const MAX_BLANK_RUN: usize = 16;

/// A longer run of the same character outside of the list is shown as one code and a count: some
/// commands draw lines of 80 of them.
const MAX_CODE_RUN: usize = 3;

/// Shown as they are by [`strict_text`], besides ASCII and the accented Latin letters. No dashes and no
/// curly quotes: in a command, one that is not the ASCII character matters.
const VISIBLE_PUNCTUATION: &str = "ªº°§…•→←✓★";

/// Put by the program around a count, and by a screen where it cuts a line. [`strict_text`] never leaves
/// one of the text itself, because it is not a character that is shown as it is.
pub const CUT_MARK: char = '¬';

/// Asks for the colored form of the symbol before it, as in most emoji.
const EMOJI_SELECTOR: char = '\u{fe0f}';

/// The text in one line, only with characters that can be seen and told apart: any other one is shown as
/// its code, line breaks included. A tab becomes four spaces, and a long run of spaces, or of the same
/// code, is shown as a count.
#[must_use]
pub fn strict_text(line: &str) -> String {
    let line = line.replace('\t', "    ");
    let mut shown = String::with_capacity(line.len());
    let mut rest = line.as_str();
    while let Some(character) = rest.chars().next() {
        let after = rest.trim_start_matches(character);
        let run = &rest[..rest.len() - after.len()];
        push_strict_run(&mut shown, character, run);
        rest = after;
    }
    shown
}

/// Adds a `run`, which has only this `character`. It writes in the text that is being made: a new text for each run
/// would be one for almost every letter of a request that may have 1 MB, while the window waits.
fn push_strict_run(shown: &mut String, character: char, run: &str) {
    let count = run.chars().count();
    if character == ' ' && count > MAX_BLANK_RUN {
        // Writing in a `String` never fails.
        let _ = write!(shown, "{CUT_MARK}{count} espaços{CUT_MARK}");
    } else if character == ' ' || is_shown_as_is(character) {
        shown.push_str(run);
    } else if count > MAX_CODE_RUN {
        let code = character.escape_unicode();
        // As above.
        let _ = write!(shown, "{code}{CUT_MARK}{count} vezes{CUT_MARK}");
    } else {
        shown.extend(run.chars().flat_map(char::escape_unicode));
    }
}

/// Printable ASCII, accented Latin letters and some punctuation, all of them one column wide. The
/// signs `×` and `÷`, which are among the letters, look like `x` and `+`.
fn is_shown_as_is(character: char) -> bool {
    match character {
        '×' | '÷' => false,
        '!'..='~' | '\u{c0}'..='\u{ff}' => true,
        _ => VISIBLE_PUNCTUATION.contains(character),
    }
}

/// The text with its lines and with the characters of any language. A tab becomes four spaces, and what is
/// invisible or changes the direction of the text appears as its code.
///
/// The line break of Windows, `\r\n`, becomes `\n`: agents write it, and it hides nothing. Any other `\r` is
/// shown as its code, because it could write over the line.
///
/// What the user approves needs [`strict_text`], because this one does not tell apart:
///
/// - characters that look alike, among them U+00A0 and U+3000, which look like common spaces;
/// - a letter such as `ã` and the same letter with an emoji selector after it, which stays and is not seen.
#[must_use]
pub fn readable_text(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            // The `\n` comes next, and it is what stays.
            '\r' if characters.peek() == Some(&'\n') => {}
            '\n' => shown.push(character),
            '\t' => shown.push_str("    "),
            EMOJI_SELECTOR if ends_with_symbol(&shown) => shown.push(character),
            _ if character.is_control()
                || is_default_ignorable(character)
                || is_invisible_out_of_the_list(character) =>
            {
                shown.extend(character.escape_unicode());
            }
            _ => shown.push(character),
        }
    }
    shown
}

/// Whether an [`EMOJI_SELECTOR`] put here may stay, which is only a guess: to know whether it changes
/// something needs the list of all emoji.
///
/// It may not after another selector or after an ASCII character, which also ends every code. That includes
/// the digit of a keycap emoji, where the code is ugly and hides nothing. It may after anything else, also
/// after a letter such as `ã`, where it changes nothing and is not seen.
fn ends_with_symbol(shown: &str) -> bool {
    shown.ends_with(|last: char| !last.is_ascii() && last != EMOJI_SELECTOR)
}

/// The `Default_Ignorable_Code_Point` list of Unicode 18.0.0: what a font may draw as nothing. It has every
/// character of the `Bidi_Control` list, the ones that change the direction of the text.
///
/// - <https://www.unicode.org/Public/18.0.0/ucd/DerivedCoreProperties.txt>
/// - <https://www.unicode.org/Public/18.0.0/ucd/PropList.txt>
fn is_default_ignorable(character: char) -> bool {
    matches!(
        character,
        '\u{ad}'
            | '\u{34f}'
            | '\u{61c}'
            | '\u{115f}'..='\u{1160}'
            | '\u{17b4}'..='\u{17b5}'
            | '\u{180b}'..='\u{180f}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{3164}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}'
            | '\u{ffa0}'
            | '\u{fff0}'..='\u{fff8}'
            | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0000}'..='\u{e0fff}'
    )
}

/// What is also not seen, although it is neither a control character nor in the list of
/// [`is_default_ignorable`]:
///
/// - the line and paragraph separators, which break a line and that the fonts of the window do not draw;
/// - the braille pattern without dots, which is drawn as nothing and is not a space;
/// - the marks of an interlinear annotation, which are format controls. The official list leaves them out by
///   name.
fn is_invisible_out_of_the_list(character: char) -> bool {
    matches!(
        character,
        '\u{2028}' | '\u{2029}' | '\u{2800}' | '\u{fff9}'..='\u{fffb}'
    )
}

/// The details of a permission request in several lines when they are JSON, so that a long one can be read.
/// They are not cleaned: each line still needs [`strict_text`].
///
/// The parser drops repeated keys and rounds numbers, so a text that it does not give back equal is
/// returned as it came. The adapters write the details with the same library, so theirs always come back
/// equal.
#[must_use]
pub fn readable_details(details: &str) -> String {
    serde_json::from_str::<Value>(details)
        .ok()
        .and_then(|value| {
            let given_back = value.to_string();
            (given_back == details).then(|| format!("{value:#}"))
        })
        .unwrap_or_else(|| details.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_character_outside_the_list_is_shown_as_its_code() {
        // Invisible selectors, a blank letter, a right-to-left letter, a combining mark, an emoji, a
        // no-break space, control and direction characters, and look-alikes: dashes, a dotless i, a
        // click letter, curly quotes, signs of arithmetic and the marks of the program.
        for character in
            "\u{fe0f}\u{fe00}\u{3164}א\u{301}🙂\u{a0}\u{1b}\r\n\u{202e}界–—─ıǀ‘’“”×÷¬¶".chars()
        {
            let shown = strict_text(&format!("a{character}b"));

            assert_eq!(shown, format!("a{}b", character.escape_unicode()));
        }
    }

    #[test]
    fn portuguese_text_stays_and_only_long_runs_of_spaces_are_counted() {
        let text =
            "Não fiz a ação: \"aspas\" … • → ← ✓ ★ 1º 2ª 25 °C § ÀÉÍÓÚ âêô ãõ ç [20 espaços]";
        assert_eq!(strict_text(text), text);
        assert_eq!(strict_text("a\tb"), "a    b");

        let short = format!("a{}b", " ".repeat(16));
        assert_eq!(strict_text(&short), short);
        assert_eq!(
            strict_text(&format!("a{}b", " \t".repeat(4))),
            "a¬20 espaços¬b"
        );
    }

    /// The character of the drawn lines looks like the dash of an option.
    #[test]
    fn a_long_run_of_the_same_code_is_counted() {
        assert_eq!(strict_text(&"─".repeat(80)), "\\u{2500}¬80 vezes¬");
        assert_eq!(strict_text("rm ───rf"), "rm \\u{2500}\\u{2500}\\u{2500}rf");
        assert_eq!(strict_text("======"), "======");
    }

    #[test]
    fn each_run_ends_where_the_character_changes() {
        for (text, shown) in [
            ("", ""),
            ("éé\t é", "éé     é"),
            ("──━━", "\\u{2500}\\u{2500}\\u{2501}\\u{2501}"),
            ("────━", "\\u{2500}¬4 vezes¬\\u{2501}"),
            ("🙂🙂🙂🙂", "\\u{1f642}¬4 vezes¬"),
        ] {
            assert_eq!(strict_text(text), shown, "{text:?}");
        }
        assert_eq!(strict_text(&" ".repeat(17)), "¬17 espaços¬");
    }

    #[test]
    fn readable_text_keeps_the_lines_and_the_letters_of_any_language() {
        let text = "Não – ação — “aspas” ‘simples’\nλόγος 日本語 🙂 × ─\n\n¬¶ ok\n";

        assert_eq!(readable_text(text), text);
        assert_eq!(readable_text(""), "");
    }

    #[test]
    fn a_tab_becomes_four_spaces_in_a_readable_text() {
        assert_eq!(readable_text("a\tb\n\t\tc"), "a    b\n        c");
    }

    #[test]
    fn readable_text_shows_what_is_invisible_as_its_code() {
        for character in
            "\0\u{7}\u{1b}\r\u{7f}\u{85}\u{200b}\u{202e}\u{2066}\u{feff}\u{ad}\u{e0041}".chars()
        {
            let shown = readable_text(&format!("a{character}b"));

            assert_eq!(shown, format!("a{}b", character.escape_unicode()));
        }
    }

    #[test]
    fn a_line_break_of_windows_is_only_a_line_break_in_a_readable_text() {
        for (text, shown) in [
            ("a\r\nb\r\n", "a\nb\n"),
            ("a\r\n\r\nb", "a\n\nb"),
            // Each of these could write over the line.
            ("a\rb", "a\\u{d}b"),
            ("a\r\r\nb", "a\\u{d}\nb"),
            ("a\n\rb", "a\n\\u{d}b"),
            ("a\r", "a\\u{d}"),
        ] {
            assert_eq!(readable_text(text), shown, "{text:?}");
        }
    }

    #[test]
    fn readable_text_shows_what_is_invisible_out_of_the_official_list_as_its_code() {
        for character in "\u{2028}\u{2029}\u{fff9}\u{fffa}\u{fffb}\u{2800}".chars() {
            let shown = readable_text(&format!("a{character}b"));

            assert_eq!(shown, format!("a{}b", character.escape_unicode()));
        }
        // Spaces that show as spaces, and a braille letter.
        let visible = "a\u{a0}b\u{3000}c\u{2801}";
        assert_eq!(readable_text(visible), visible);
    }

    /// The `Bidi_Control` list of Unicode 18.0.0. All of it is also ignorable, so the code has one list.
    #[test]
    fn readable_text_shows_every_direction_control_as_its_code() {
        let controls = ('\u{61c}'..='\u{61c}')
            .chain('\u{200e}'..='\u{200f}')
            .chain('\u{202a}'..='\u{202e}')
            .chain('\u{2066}'..='\u{2069}');
        for control in controls {
            assert_eq!(
                readable_text(&control.to_string()),
                control.escape_unicode().to_string()
            );
        }
    }

    /// The total that the file of Unicode 18.0.0 tells for the list.
    #[test]
    fn the_list_of_ignorable_characters_is_whole() {
        let ignorable = ('\0'..=char::MAX).filter(|character| is_default_ignorable(*character));

        assert_eq!(ignorable.count(), 4174);
    }

    #[test]
    fn only_one_emoji_selector_after_a_visible_symbol_stays() {
        for (text, shown) in [
            ("❤\u{fe0f}", "❤\u{fe0f}"),
            ("❤\u{fe0f}\u{fe0f}", "❤\u{fe0f}\\u{fe0f}"),
            ("❤\u{fe0f}❤\u{fe0f}", "❤\u{fe0f}❤\u{fe0f}"),
            ("\u{fe0f}", "\\u{fe0f}"),
            ("a\u{fe0f}", "a\\u{fe0f}"),
            ("\n\u{fe0f}", "\n\\u{fe0f}"),
            // The character before it is shown as a code, so there is no symbol to change.
            ("\u{200b}\u{fe0f}", "\\u{200b}\\u{fe0f}"),
        ] {
            assert_eq!(readable_text(text), shown, "{shown}");
        }
    }

    /// The parser keeps only the last of two equal keys, and the agent could use the first one.
    #[test]
    fn details_that_the_parser_would_change_are_shown_as_they_came() {
        for details in [
            r#"{"command":"rm -rf x","command":"ls"}"#,
            r#"{"a":{"b":1,"b":2}}"#,
            r#"{"timeout":1.0000000000000000001}"#,
            r#"{"command": "ls"}"#,
            "not JSON",
        ] {
            assert_eq!(readable_details(details), details);
        }
        assert_eq!(readable_details(r#"{"a":"b"}"#), "{\n  \"a\": \"b\"\n}");
    }
}
