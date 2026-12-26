//! Where each line of a text in the fixed-width font is broken. Only the width of each character is needed, so nothing is
//! laid out to know the number of rows.

use std::ops::Range;

#[derive(Clone)]
pub(super) struct Row {
    /// In bytes.
    pub(super) place: Range<usize>,
    /// The same line of the text continues in the next row.
    pub(super) goes_on: bool,
}

/// An empty line also has its row. `columns_of` tells how many columns a character takes.
pub(super) fn wrapped(
    text: &str,
    columns: usize,
    mut columns_of: impl FnMut(char) -> usize,
) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut start = 0;
    for line in text.split('\n') {
        let end_of_the_line = start + line.len();
        while let Some(length) =
            length_of_a_full_row(&text[start..end_of_the_line], columns, &mut columns_of)
        {
            rows.push(Row {
                place: start..start + length,
                goes_on: true,
            });
            start += length;
        }
        rows.push(Row {
            place: start..end_of_the_line,
            goes_on: false,
        });
        start = end_of_the_line + 1;
    }
    rows
}

/// In bytes, and `None` when all of it fits in one row. It breaks after a space when that leaves no large hole, because
/// a word in two parts is hard to read.
fn length_of_a_full_row(
    text: &str,
    columns: usize,
    columns_of: &mut impl FnMut(char) -> usize,
) -> Option<usize> {
    let mut used = 0;
    let (most, _) = text.char_indices().find(|(place, character)| {
        used += columns_of(*character);
        // A row always has one character, or it would never end.
        used > columns && *place > 0
    })?;
    let after_a_space = text[..most].rfind(' ').map(|space| space + 1);
    Some(
        after_a_space
            .filter(|length| 2 * length > most)
            .unwrap_or(most),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows_of(text: &str, columns: usize) -> Vec<&str> {
        let columns_of = |character: char| if character == '🚀' { 2 } else { 1 };
        wrapped(text, columns, columns_of)
            .into_iter()
            .map(|row| &text[row.place])
            .collect()
    }

    #[test]
    fn a_wide_character_takes_its_columns() {
        assert_eq!(rows_of("🚀🚀🚀", 5), ["🚀🚀", "🚀"]);
        assert_eq!(rows_of("a🚀b", 3), ["a🚀", "b"]);
    }

    #[test]
    fn a_place_without_width_still_ends() {
        assert_eq!(rows_of("🚀a", 0), ["🚀", "a"]);
        assert_eq!(rows_of("", 0), [""]);
    }
}
