//! The only way for a text from outside of the program to get to the screen.
//!
//! What an agent, git or a file name says is cleaned here once, when it arrives, and only the result is
//! kept: cleaning reads the whole text, which is too slow for each frame. A [`CleanText`] cannot be made
//! without cleaning, so a function that draws one never draws a raw text.
//!
//! None of these types has a `Debug`, because the texts must never go to the log.

use std::path::Path;

use botbullpen::agents::{AgentError, BlockReason, Notice};
use botbullpen::orchestration::{
    GitChange, NotShown, ReviewFailure, RunFailure, SettingsError, SnapshotError,
};
use botbullpen::presentation::{self, Message, readable_details, readable_text, strict_text};

/// The most that one entry of the messages keeps. Longer than any real message; what agents write in
/// full (plan, reviews, answers) is also in the result. With 2,000 entries, it limits the memory of a role.
pub(crate) const LONGEST_ENTRY_BYTES: usize = 32 * 1024;

/// The most that is kept of a diff, a plan, an answer or a list of files. A diff that goes to a reviewer
/// is never cut, because it has at most 400 KB. It limits the time that cleaning holds the window.
pub(crate) const LONGEST_EVIDENCE_BYTES: usize = 2 * 1024 * 1024;

/// A text from outside, ready to be drawn: what cannot be seen or could deceive appears as its code.
#[derive(Clone, PartialEq, Eq)]
pub struct CleanText {
    text: String,
    was_cut: bool,
    has_codes: bool,
}

impl CleanText {
    /// Prose or code of any language, with its lines.
    pub(crate) fn readable(text: &str, most_bytes: usize) -> Self {
        Self::cleaned(text, most_bytes, readable_text)
    }

    /// A name, always in one line, with the strict rule.
    pub(crate) fn name(text: &str) -> Self {
        Self::cleaned(text, LONGEST_ENTRY_BYTES, strict_text)
    }

    /// The name of a model in the settings, with the strict rule. Real ones are far shorter than the cut, which
    /// makes it cheap enough to clean when it is drawn: the settings keep it as it is.
    pub(crate) fn model(name: &str) -> Self {
        const LONGEST_MODEL_BYTES: usize = 200;
        Self::cleaned(name, LONGEST_MODEL_BYTES, strict_text)
    }

    /// A path, with the strict rule. The raw one is only for opening or comparing it.
    #[must_use]
    pub fn of_path(path: &Path) -> Self {
        Self::name(&path.to_string_lossy())
    }

    /// The name of the tool of a permission request. It is never cut, as the details.
    pub(crate) fn whole_name(text: &str) -> Self {
        Self::cleaned(text, usize::MAX, |text| {
            only_of_the_fixed_width_font(strict_text(text))
        })
    }

    /// Names, one in each line, with the strict rule.
    fn names(text: &str) -> Self {
        Self::cleaned(text, LONGEST_EVIDENCE_BYTES, strict_lines)
    }

    /// The details of a permission request, with the strict rule. They are never cut: the user would allow
    /// something without seeing all of it.
    pub(crate) fn request_details(details: &str) -> Self {
        Self::cleaned(&readable_details(details), usize::MAX, |text| {
            only_of_the_fixed_width_font(strict_lines(text))
        })
    }

    /// The cut comes first, so that a huge text does not cost the time to clean it.
    fn cleaned(text: &str, most_bytes: usize, clean: impl Fn(&str) -> String) -> Self {
        let start = &text[..text.floor_char_boundary(most_bytes)];
        let clean = clean(start);
        Self {
            has_codes: has_new_codes(start, &clean),
            was_cut: start.len() < text.len(),
            text: clean,
        }
    }

    /// The same text with only a part of it, for a place where all of it does not fit. `shorten` may only leave things out,
    /// or put a sign of the program such as `…`: nothing is cleaned again.
    pub(crate) fn shortened(&self, shorten: impl FnOnce(&str) -> String) -> Self {
        Self {
            text: shorten(&self.text),
            was_cut: self.was_cut,
            has_codes: self.has_codes,
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Whether the end of the text is missing.
    #[must_use]
    pub fn was_cut(&self) -> bool {
        self.was_cut
    }

    /// Whether the program put the code of some character in its place. An agent can write the same letters, and then
    /// they are its own: the screen tells about the codes only when this says so.
    #[must_use]
    pub fn has_codes(&self) -> bool {
        self.has_codes
    }
}

/// Whether the text has codes that it did not have before. The ones of before are letters that someone wrote.
pub(crate) fn has_new_codes(before: &str, after: &str) -> bool {
    let codes_in = |text: &str| text.matches("\\u{").count();
    codes_in(after) > codes_in(before)
}

/// [`strict_text`] for each line. Only `\n` ends a line: a `\r` could hide what comes before it, and it
/// appears as its code.
fn strict_lines(text: &str) -> String {
    text.split('\n')
        .map(strict_text)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Two characters that [`strict_text`] leaves are not in the font of a permission request: one would not be drawn, and
/// the other is wider than the column that the screen counts for it.
fn only_of_the_fixed_width_font(text: String) -> String {
    const MISSING: [char; 2] = ['✓', '★'];
    if !text.contains(MISSING) {
        return text;
    }
    MISSING.into_iter().fold(text, |text, character| {
        text.replace(character, &character.escape_unicode().to_string())
    })
}

/// The rule for the quote of a [`Message`].
#[derive(Clone, Copy)]
enum QuoteKind {
    /// What an agent or git says.
    Words,
    /// Names of files and of other things, where a character that only looks like another one matters.
    Names,
}

/// One thing to tell the user: a [`Message`] whose quote is clean.
#[derive(Clone, PartialEq, Eq)]
pub struct CleanMessage {
    text: String,
    quote: Option<CleanText>,
}

impl CleanMessage {
    /// Only words of the program.
    pub(crate) fn program(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            quote: None,
        }
    }

    pub(crate) fn quoting(text: impl Into<String>, quote: CleanText) -> Self {
        Self {
            text: text.into(),
            quote: Some(quote),
        }
    }

    /// The words of the program.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Words from outside, which the screen draws after the text and visibly apart from it.
    #[must_use]
    pub fn quote(&self) -> Option<&CleanText> {
        self.quote.as_ref()
    }

    /// The same message with these words of the program before it.
    pub(crate) fn after(self, start: &str) -> Self {
        Self {
            text: format!("{start}{}", self.text),
            quote: self.quote,
        }
    }

    /// The same message with these words of the program after its own, and before the quote.
    pub(crate) fn before(self, end: &str) -> Self {
        Self {
            text: format!("{}{end}", self.text),
            quote: self.quote,
        }
    }

    /// Whether the end of the quote is missing.
    pub(crate) fn was_cut(&self) -> bool {
        self.quote.as_ref().is_some_and(CleanText::was_cut)
    }

    /// A message whose quote is prose.
    pub(crate) fn quoting_words(message: Message) -> Self {
        Self::new(message, QuoteKind::Words)
    }

    fn new(message: Message, kind: QuoteKind) -> Self {
        let Message { text, quote } = message;
        Self {
            text,
            quote: quote.map(|quote| match kind {
                QuoteKind::Words => CleanText::readable(&quote, LONGEST_ENTRY_BYTES),
                QuoteKind::Names => CleanText::names(&quote),
            }),
        }
    }

    pub(crate) fn of_agent_error(error: &AgentError) -> Self {
        Self::new(
            presentation::agent_error(error),
            quote_of_agent_error(error),
        )
    }

    pub(crate) fn of_notice(notice: &Notice) -> Self {
        Self::quoting_words(presentation::notice(notice))
    }

    pub(crate) fn of_block_reason(reason: &BlockReason) -> Self {
        Self::quoting_words(presentation::block_reason(reason))
    }

    pub(crate) fn of_settings_error(error: &SettingsError) -> Self {
        Self::new(presentation::settings_error(error), QuoteKind::Names)
    }

    pub(crate) fn of_snapshot_error(error: &SnapshotError) -> Self {
        Self::new(
            presentation::snapshot_error(error),
            quote_of_snapshot_error(error),
        )
    }

    pub(crate) fn of_run_failure(failure: &RunFailure) -> Self {
        let kind = match failure {
            RunFailure::Agent(failure) => quote_of_agent_error(&failure.error),
            RunFailure::Snapshot(error) => quote_of_snapshot_error(error),
            RunFailure::Settings(_)
            | RunFailure::Record(_)
            | RunFailure::StagedBeforeCorrection(_) => QuoteKind::Names,
            RunFailure::EmptyRequest
            | RunFailure::RelativeProjectPath
            | RunFailure::BaselineOfAnotherProject
            | RunFailure::PromptTooLarge(_)
            | RunFailure::EmptyPlan
            | RunFailure::Other(_) => QuoteKind::Words,
        };
        Self::new(presentation::run_failure(failure), kind)
    }

    /// The reason: one message, or one for each reviewer that failed. The outcome already tells that the work
    /// stays in the project without a review, so a project that is not readable gives only its error.
    pub(crate) fn of_review_failure(failure: &ReviewFailure) -> Vec<Self> {
        let messages = presentation::review_failure(failure).into_iter();
        let kind = match failure {
            // The messages come in the order of the failures.
            ReviewFailure::ReviewerFailed(failures) => {
                return messages
                    .zip(failures)
                    .map(|(message, failure)| {
                        Self::new(message, quote_of_agent_error(&failure.error))
                    })
                    .collect();
            }
            ReviewFailure::ProjectNotReadable(error) => {
                return vec![Self::of_snapshot_error(error)];
            }
            ReviewFailure::TextBecameBinary(_) | ReviewFailure::UnreviewedStagedContent(_) => {
                QuoteKind::Names
            }
            ReviewFailure::DiffTooLarge
            | ReviewFailure::PromptTooLarge
            | ReviewFailure::MissingVerdict
            | ReviewFailure::ReviewerChangedFiles => QuoteKind::Words,
        };
        messages.map(|message| Self::new(message, kind)).collect()
    }

    /// The quote is the path. The path is one name, also when it has a line break.
    pub(crate) fn of_not_shown(item: &NotShown) -> Self {
        Self::with_one_name(presentation::not_shown(item))
    }

    pub(crate) fn of_git_change(change: &GitChange) -> Self {
        Self::with_one_name(presentation::git_change(change))
    }

    fn with_one_name(message: Message) -> Self {
        Self {
            text: message.text,
            quote: message.quote.as_deref().map(CleanText::name),
        }
    }
}

fn quote_of_agent_error(error: &AgentError) -> QuoteKind {
    match error {
        AgentError::UnsafeProjectFile { .. } | AgentError::ProjectFolderNotReadable { .. } => {
            QuoteKind::Names
        }
        _ => QuoteKind::Words,
    }
}

fn quote_of_snapshot_error(error: &SnapshotError) -> QuoteKind {
    match error {
        SnapshotError::NotReadable { .. } => QuoteKind::Names,
        _ => QuoteKind::Words,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_cut_between_two_characters() {
        let text = CleanText::readable("aéé", 4);
        assert_eq!(text.as_str(), "aé");
        assert!(text.was_cut());

        let whole = CleanText::readable("aéé", 5);
        assert_eq!(whole.as_str(), "aéé");
        assert!(!whole.was_cut());
    }

    /// The code that the program puts and the same letters typed by an agent look equal, so only this tells them apart.
    #[test]
    fn a_text_knows_whether_the_program_put_codes_in_it() {
        let has_codes = |text| CleanText::readable(text, 100).has_codes();
        assert!(has_codes("a\u{202e}b"));
        assert!(has_codes("typed \\u{202e} and real \u{202e}"));
        assert!(!has_codes("typed \\u{202e}"));
        assert!(!has_codes("a\r\n\tação — 界"));
        assert!(CleanText::name("a—b").has_codes());
    }

    #[test]
    fn prose_keeps_its_language_and_a_name_does_not() {
        let text = "ação — 界\u{202e}\nfim";

        assert_eq!(
            CleanText::readable(text, 100).as_str(),
            "ação — 界\\u{202e}\nfim"
        );
        assert_eq!(
            CleanText::name(text).as_str(),
            "ação \\u{2014} \\u{754c}\\u{202e}\\u{a}fim"
        );
    }

    #[test]
    fn a_carriage_return_cannot_hide_a_part_of_a_request() {
        let details = CleanText::request_details("rm -rf x\r\necho ok\n");

        assert_eq!(details.as_str(), "rm -rf x\\u{d}\necho ok\n");
    }

    /// The screen would draw nothing for one of them, and the user would not know that it is there.
    #[test]
    fn what_the_font_of_a_request_does_not_have_is_a_code() {
        let shown = "ok \\u{2713} \\u{2605}";
        assert_eq!(CleanText::request_details("ok ✓ ★").as_str(), shown);
        assert_eq!(CleanText::whole_name("ok ✓ ★").as_str(), shown);
    }
}
