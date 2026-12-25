//! Reading the verdict a reviewer writes at the end of its review.

/// The outcome of a review.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Approved,
    Rejected,
    /// No readable verdict: the review did not happen.
    Missing,
}

/// Reads the verdict from the last non-empty line of a review.
///
/// The line must be exactly `APROVADO` or `REPROVADO`, ignoring surrounding spaces and markdown
/// asterisks. Anything else is [`Verdict::Missing`], so a doubtful answer never counts as approval.
/// So is a review that also has the opposite verdict alone in another line: nobody can tell which one
/// is the conclusion and which one is a quotation.
#[must_use]
pub fn parse_verdict(review: &str) -> Verdict {
    let last_line = review
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or_default();
    let verdict = verdict_of(last_line);
    let contradicts =
        |line| !matches!(verdict_of(line), Verdict::Missing) && verdict_of(line) != verdict;
    if review.lines().any(contradicts) {
        return Verdict::Missing;
    }
    verdict
}

fn verdict_of(line: &str) -> Verdict {
    match line.trim_matches(|c: char| c.is_whitespace() || c == '*') {
        "APROVADO" => Verdict::Approved,
        "REPROVADO" => Verdict::Rejected,
        _ => Verdict::Missing,
    }
}

/// Joins the verdicts of all reviewers: one rejection rejects, and approval needs every reviewer.
///
/// An empty slice is [`Verdict::Missing`].
#[must_use]
pub fn combine_verdicts(verdicts: &[Verdict]) -> Verdict {
    if verdicts.contains(&Verdict::Rejected) {
        Verdict::Rejected
    } else if verdicts.is_empty() || verdicts.contains(&Verdict::Missing) {
        Verdict::Missing
    } else {
        Verdict::Approved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_verdict_on_the_last_non_empty_line() {
        let cases = [
            ("ok\nAPROVADO", Verdict::Approved),
            ("**REPROVADO**", Verdict::Rejected),
            ("REPROVADO antes\nAPROVADO", Verdict::Approved),
            ("APROVADO\nok\nAPROVADO", Verdict::Approved),
            ("ok\r\n  ** APROVADO **  \r\n\r\n   \n", Verdict::Approved),
        ];
        for (review, expected) in cases {
            assert_eq!(parse_verdict(review), expected, "review: {review:?}");
        }
    }

    #[test]
    fn anything_but_the_exact_word_is_missing() {
        let reviews = [
            "",
            "  \n\n",
            "APROVADO se corrigir\n",
            "APROVADO REPROVADO",
            "APROVADO ou REPROVADO",
            "REPROVADO\nAPROVADO",
            "**APROVADO**\nREPROVADO",
            "APROVADO\nmas veja os detalhes",
            "APROVADO\n**",
            "aprovado",
            "APROVADO.",
            "`APROVADO`",
            "# APROVADO",
        ];
        for review in reviews {
            assert_eq!(
                parse_verdict(review),
                Verdict::Missing,
                "review: {review:?}"
            );
        }
    }

    #[test]
    fn combines_the_verdicts_of_all_reviewers() {
        use Verdict::{Approved, Missing, Rejected};

        let cases: [(&[Verdict], Verdict); 6] = [
            (&[], Missing),
            (&[Approved], Approved),
            (&[Approved, Approved], Approved),
            (&[Approved, Missing], Missing),
            (&[Missing, Rejected, Approved], Rejected),
            (&[Approved, Rejected], Rejected),
        ];
        for (verdicts, expected) in cases {
            assert_eq!(combine_verdicts(verdicts), expected, "{verdicts:?}");
        }
    }
}
