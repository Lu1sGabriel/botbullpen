//! What each line of a unified diff is, for its color.
//!
//! The content of the files is of the agents, and a line of it may imitate anything of the diff itself. Inside of a hunk
//! only the first character counts, and how long a hunk is comes from its own header, which git writes.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffLine {
    Added,
    Removed,
    /// Where in the file the next lines are.
    Hunk,
    /// About the whole file: its name, or that it is new.
    File,
    Context,
}

/// `inside_hunk` is `false` until the header of a hunk, and again after the last line that it announced.
#[must_use]
pub fn classify(line: &str, inside_hunk: bool) -> DiffLine {
    match line.chars().next() {
        // The end of the diff, and `\ No newline at end of file`, which comes after the last line of a hunk.
        None | Some('\\') => DiffLine::Context,
        Some('+') if inside_hunk => DiffLine::Added,
        Some('-') if inside_hunk => DiffLine::Removed,
        Some(_) if inside_hunk => DiffLine::Context,
        Some('@') => DiffLine::Hunk,
        Some(_) => DiffLine::File,
    }
}

/// One for each line of the diff.
pub(super) fn lines_of(diff: &str) -> Vec<DiffLine> {
    let mut left = LinesOfAHunk::default();
    diff.split('\n')
        .map(|line| {
            let kind = classify(line, left.has_more());
            left.count(line, kind);
            kind
        })
        .collect()
}

/// How many lines the header of the hunk announced and did not come yet, in the file of before and in the new one.
#[derive(Default)]
struct LinesOfAHunk {
    before: usize,
    after: usize,
}

impl LinesOfAHunk {
    /// From `@@ -1,4 +1,6 @@`. What git writes can always be read. Of anything else, no line is announced.
    fn of(header: &str) -> Self {
        let mut ranges = header.split(' ').skip(1);
        let mut count_after = |sign| -> usize {
            let range = ranges.next().and_then(|range| range.strip_prefix(sign));
            match range.map(|range| range.split_once(',')) {
                Some(Some((_, count))) => count.parse().unwrap_or(0),
                // A single line has no count.
                Some(None) => 1,
                None => 0,
            }
        };
        Self {
            before: count_after('-'),
            after: count_after('+'),
        }
    }

    fn has_more(&self) -> bool {
        self.before > 0 || self.after > 0
    }

    fn count(&mut self, line: &str, kind: DiffLine) {
        let (before, after) = match kind {
            DiffLine::Hunk => {
                *self = Self::of(line);
                return;
            }
            DiffLine::Added => (0, 1),
            DiffLine::Removed => (1, 0),
            DiffLine::Context if !line.starts_with('\\') => (1, 1),
            DiffLine::Context | DiffLine::File => return,
        };
        self.before = self.before.saturating_sub(before);
        self.after = self.after.saturating_sub(after);
    }
}

#[cfg(test)]
mod tests {
    use super::DiffLine::{Added, Context, File, Hunk, Removed};
    use super::*;

    #[test]
    fn a_line_of_a_hunk_is_known_by_its_first_character() {
        for (line, expected) in [
            ("-- a comment of SQL", Removed),
            ("--- x", Removed),
            ("+++ x", Added),
            ("+@@ -1 +1 @@", Added),
            (" diff --git a/x b/x", Context),
            ("@@ -1 +1 @@", Context),
            ("\\ No newline at end of file", Context),
            ("", Context),
        ] {
            assert_eq!(classify(line, true), expected, "{line}");
        }
    }

    #[test]
    fn outside_of_a_hunk_there_are_only_headers() {
        for line in [
            "diff --git a/x b/x",
            "index 123..456 100644",
            "new file mode 100644",
            "--- a/x",
            "+++ b/x",
            "Binary files a/x and b/x differ",
        ] {
            assert_eq!(classify(line, false), File, "{line}");
        }
        assert_eq!(classify("@@ -1,2 +1 @@ fn main()", false), Hunk);
        assert_eq!(classify("\\ No newline at end of file", false), Context);
        assert_eq!(classify("", false), Context);
    }

    /// The agent wrote a file whose lines look like the headers of a diff, to hide a change or to invent one.
    #[test]
    fn the_text_of_an_agent_does_not_pass_for_a_header() {
        let diff = "\
diff --git a/a.sql b/a.sql
index 1111111..2222222 100644
--- a/a.sql
+++ b/a.sql
@@ -1,3 +1,4 @@
 first
--- the old comment
-diff --git a/safe b/safe
+++ b/secret
+@@ -1,900 +1,900 @@
+--- a/other
@@ -10 +11 @@ fn end()
-old
\\ No newline at end of file
+new
\\ No newline at end of file
diff --git a/b.txt b/b.txt
new file mode 100644
--- /dev/null
+++ b/b.txt
@@ -0,0 +1 @@
+only
";
        assert_eq!(
            lines_of(diff),
            [
                File, File, File, File, Hunk, Context, Removed, Removed, Added, Added, Added, Hunk,
                Removed, Context, Added, Context, File, File, File, File, Hunk, Added, Context
            ]
        );
    }

    /// A diff that was cut, or with numbers that nobody could count, still has a kind for each line.
    #[test]
    fn a_strange_header_does_not_stop_it() {
        for header in [
            "@@ -1,99999999999999999999999999 +1 @@",
            "@@ @@",
            "@@ -a,b +c,d @@",
            "@@ -1,5 +1,5",
        ] {
            let kinds = lines_of(&format!("{header}\n+a\n-b"));
            assert_eq!(kinds.len(), 3, "{header}");
        }
        assert_eq!(lines_of("@@ -1,5 +1,5 @@\n+a\n-b"), [Hunk, Added, Removed]);
    }
}
