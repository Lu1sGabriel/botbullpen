//! Where each line of a permission request is broken. It is done once for each width, because a request may have 1 MB,
//! and then each frame draws only the rows that can be seen.
//!
//! Every character that [`strict_text`](botbullpen::presentation::strict_text) leaves is one column wide in the font of
//! the card, so counting them is enough: nothing has to be laid out to know the number of rows.

use std::ops::Range;

use botbullpen::presentation::CUT_MARK;

use crate::permission_queue::PendingRequest;

/// A longer name of a tool is read with the details, where everything can be scrolled.
const MOST_ROWS_OF_A_NAME: usize = 2;

/// The rows of one request, without its text.
pub(super) struct RequestRows {
    name: Vec<Row>,
    details: Vec<Row>,
    has_codes: bool,
    has_broken_rows: bool,
}

struct Row {
    /// In bytes.
    place: Range<usize>,
    /// The same line of the text continues in the next row.
    goes_on: bool,
}

/// One row, to be drawn. Without `Debug`, because it has words of the agent.
pub(super) struct RowText<'a> {
    pub(super) text: &'a str,
    pub(super) goes_on: bool,
}

impl RequestRows {
    pub(super) fn of(request: &PendingRequest, columns: usize) -> Self {
        let has_codes = |text: &str| text.contains(CUT_MARK) || text.contains("\\u{");
        let (name, details) = (request.tool.as_str(), request.details.as_str());
        let has_codes = has_codes(name) || has_codes(details);
        let (name, details) = (wrapped(name, columns), wrapped(details, columns));
        Self {
            has_codes,
            has_broken_rows: name.iter().chain(&details).any(|row| row.goes_on),
            name,
            details,
        }
    }

    /// Whether some line goes on in the next row, wherever it is: what explains it cannot appear and disappear while the
    /// user scrolls.
    pub(super) fn has_broken_rows(&self) -> bool {
        self.has_broken_rows
    }

    /// Whether the program shows a character as its code, or a count of them. The same letters typed by the agent also
    /// count: they look the same.
    pub(super) fn has_codes(&self) -> bool {
        self.has_codes
    }

    /// The name of the tool, which has its own box when it is not in the text.
    pub(super) fn name<'a>(&self, request: &'a PendingRequest) -> Vec<RowText<'a>> {
        let name = self.name.iter();
        name.map(|row| row.of(request.tool.as_str())).collect()
    }

    pub(super) fn name_is_in_the_text(&self) -> bool {
        self.name.len() > MOST_ROWS_OF_A_NAME
    }

    /// How many rows of the text are the name of the tool.
    pub(super) fn rows_of_the_name(&self) -> usize {
        if self.name_is_in_the_text() {
            self.name.len()
        } else {
            0
        }
    }

    /// How many rows the text that scrolls has.
    pub(super) fn count(&self) -> usize {
        self.rows_of_the_name() + self.details.len()
    }

    /// One row of the text that scrolls.
    pub(super) fn row<'a>(&self, request: &'a PendingRequest, index: usize) -> Option<RowText<'a>> {
        match index.checked_sub(self.rows_of_the_name()) {
            None => Some(self.name.get(index)?.of(request.tool.as_str())),
            Some(index) => Some(self.details.get(index)?.of(request.details.as_str())),
        }
    }
}

impl Row {
    fn of<'a>(&self, text: &'a str) -> RowText<'a> {
        RowText {
            text: text.get(self.place.clone()).unwrap_or_default(),
            goes_on: self.goes_on,
        }
    }
}

/// An empty line also has its row.
fn wrapped(text: &str, columns: usize) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut start = 0;
    for line in text.split('\n') {
        let end_of_the_line = start + line.len();
        while let Some(length) = length_of_a_full_row(&text[start..end_of_the_line], columns.max(1))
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
fn length_of_a_full_row(text: &str, columns: usize) -> Option<usize> {
    let (most, _) = text.char_indices().nth(columns)?;
    let after_a_space = text[..most].rfind(' ').map(|space| space + 1);
    Some(
        after_a_space
            .filter(|length| 2 * length > most)
            .unwrap_or(most),
    )
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::sync_channel;

    use botbullpen::agents::PermissionRequest;
    use botbullpen::orchestration::Role;

    use super::*;
    use crate::permission_queue::PermissionQueue;

    fn queue_with(tool: &str, details: &str) -> PermissionQueue {
        let (reply, _) = sync_channel(1);
        let mut queue = PermissionQueue::default();
        let request = PermissionRequest::new(tool.to_owned(), details.to_owned(), reply);
        queue.push(Role::Orchestrator, request);
        queue
    }

    fn rows_of(tool: &str, details: &str, columns: usize) -> Vec<(String, bool)> {
        let queue = queue_with(tool, details);
        let request = queue.current().unwrap();
        let rows = RequestRows::of(request, columns);
        assert!(rows.row(request, rows.count()).is_none());
        (0..rows.count())
            .map(|index| rows.row(request, index).unwrap())
            .map(|row| (row.text.to_owned(), row.goes_on))
            .collect()
    }

    fn row(text: &str, goes_on: bool) -> (String, bool) {
        (text.to_owned(), goes_on)
    }

    #[test]
    fn a_long_line_is_broken_and_tells_it() {
        assert_eq!(
            rows_of("Bash", "abcdef\n\nação→xy\nabc", 3),
            [
                row("abc", true),
                row("def", false),
                row("", false),
                row("açã", true),
                row("o→x", true),
                row("y", false),
                row("abc", false),
            ]
        );
        assert_eq!(rows_of("Bash", "", 3), [row("", false)]);
    }

    #[test]
    fn a_word_is_kept_whole_when_it_can() {
        assert_eq!(
            rows_of("Bash", "remove the file", 8),
            [row("remove ", true), row("the file", false)]
        );
        // The space is too far from the end.
        assert_eq!(
            rows_of("Bash", "rm abcdefghij", 8),
            [row("rm abcde", true), row("fghij", false)]
        );
    }

    /// In the box, a long name would push the buttons out of the window. Cut, it could hide what it is.
    #[test]
    fn a_very_long_name_is_read_with_the_details() {
        assert_eq!(rows_of("abcdef", "x", 3), [row("x", false)]);
        assert_eq!(
            rows_of("abcdefg", "x", 3),
            [
                row("abc", true),
                row("def", true),
                row("g", false),
                row("x", false)
            ]
        );
    }

    #[test]
    fn nothing_of_a_large_request_is_lost() {
        let details = format!("start {} end", "0123456789".repeat(100_000));
        let rows = rows_of("Bash", &details, 45);
        let joined: String = rows.iter().map(|(text, _)| text.as_str()).collect();
        assert!(joined == details, "a part is missing");
    }

    #[test]
    fn the_codes_are_noticed_in_both_texts() {
        let has_codes = |tool, details| {
            let queue = queue_with(tool, details);
            RequestRows::of(queue.current().unwrap(), 40).has_codes()
        };
        assert!(!has_codes("Bash", "rm a.txt"));
        assert!(has_codes("Bash", "rm \u{202e}a.txt"));
        assert!(has_codes("Ba\u{200b}sh", "rm a.txt"));
        assert!(has_codes("Bash", &format!("rm a{}b", " ".repeat(50))));
    }
}
