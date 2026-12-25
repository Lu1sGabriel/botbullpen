//! Reads the JSON of the agents, which may have texts cut in the middle of a character.

use serde::de::DeserializeOwned;

/// A `\u` escape has six bytes, such as `\ud83d`.
const UNICODE_ESCAPE_BYTES: usize = 6;

/// The escape of the character that means that something could not be read.
const REPLACEMENT: &[u8] = br"\ufffd";

/// Reads a JSON text.
///
/// JavaScript writes half of an emoji as an escape without its pair (`"\ud83d"`), for example when a
/// program cuts a text at a number of characters. It is not a character, so `serde_json` refuses the
/// whole text. Here such an escape becomes the replacement character.
///
/// # Errors
///
/// When the text is not JSON for another reason, or has more than 128 levels.
pub(super) fn parse_json<Content: DeserializeOwned>(text: &[u8]) -> serde_json::Result<Content> {
    serde_json::from_slice(text)
        .or_else(|_| serde_json::from_slice(&replace_unpaired_surrogates(text)))
}

fn replace_unpaired_surrogates(text: &[u8]) -> Vec<u8> {
    let mut replaced = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some(&byte) = rest.first() {
        let is_pair = matches!(surrogate(rest), Some(Surrogate::High))
            && matches!(
                rest.get(UNICODE_ESCAPE_BYTES..).and_then(surrogate),
                Some(Surrogate::Low)
            );
        let (kept, length) = if is_pair {
            (None, 2 * UNICODE_ESCAPE_BYTES)
        } else if surrogate(rest).is_some() {
            (Some(REPLACEMENT), UNICODE_ESCAPE_BYTES)
        } else if byte == b'\\' {
            // The next byte belongs to this escape, so it does not start another one.
            (None, 2.min(rest.len()))
        } else {
            (None, 1)
        };
        let (item, others) = rest.split_at(length);
        replaced.extend_from_slice(kept.unwrap_or(item));
        rest = others;
    }
    replaced
}

#[derive(Debug, Clone, Copy)]
enum Surrogate {
    High,
    Low,
}

/// The half of a character that the text starts with, if it starts with one.
fn surrogate(text: &[u8]) -> Option<Surrogate> {
    let digits = text.get(..UNICODE_ESCAPE_BYTES)?.strip_prefix(br"\u")?;
    let code = u16::from_str_radix(str::from_utf8(digits).ok()?, 16).ok()?;
    match code {
        0xd800..=0xdbff => Some(Surrogate::High),
        0xdc00..=0xdfff => Some(Surrogate::Low),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    #[test]
    fn half_of_a_character_is_replaced_and_the_rest_stays() {
        for (text, expected) in [
            (r#"["cut \ud83d"]"#, "cut \u{fffd}"),
            (r#"["\uD83D end"]"#, "\u{fffd} end"),
            (r#"["\ude00\ud83d"]"#, "\u{fffd}\u{fffd}"),
            (r#"["\ud83d\ud83d\ude00"]"#, "\u{fffd}\u{1f600}"),
            (r#"["\ud83d\u0041\n"]"#, "\u{fffd}A\n"),
            // An escaped backslash before the letters is not an escape of a character.
            (r#"["\\ud83d \ud83d"]"#, "\\ud83d \u{fffd}"),
            (r#"["\\\ud83d"]"#, "\\\u{fffd}"),
            (r#"["\ud83d ação"]"#, "\u{fffd} ação"),
        ] {
            let read: Value = parse_json(text.as_bytes()).expect(text);
            assert_eq!(read, json!([expected]), "{text}");
        }
    }

    #[test]
    fn a_text_without_the_defect_is_not_changed() {
        let text = r#"{"a":"\ud83d\ude00 \\ud83d ação","b":[1,null]}"#;

        let read: Value = parse_json(text.as_bytes()).expect("JSON");

        assert_eq!(
            read,
            json!({ "a": "\u{1f600} \\ud83d ação", "b": [1, null] })
        );
    }

    #[test]
    fn what_is_not_json_is_still_an_error() {
        let deep = format!("{}{}", "[".repeat(140), "]".repeat(140));
        for text in [
            "",
            "{",
            r#"["\ud83d"#,
            r#"["\ud8"]"#,
            r#"["\"#,
            r#"["\u+123"]"#,
            &deep,
        ] {
            assert!(parse_json::<Value>(text.as_bytes()).is_err(), "{text}");
        }
        assert!(parse_json::<Value>(b"[\"\xff\"]").is_err());
    }
}
