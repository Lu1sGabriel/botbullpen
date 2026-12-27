//! The usage limits of the Gemini account, from `agy usage --json`.
//!
//! Observed in version 1.6.4: one line with `command.data.groups[].buckets[]`.

use std::path::Path;
use std::time::Instant;

use serde_json::Value;

use super::project_files::check_project_files;
use super::protocol::MESSAGE_STARTS;
use crate::agents::adapter::USAGE_LIMIT;
use crate::agents::types::whole_percent;
use crate::agents::{
    AgentError, CancelToken, JsonLinesProcess, QuotaWindow, ResetTime, WindowKind,
};

/// The group of the account that Gemini spends. The CLI also tells the limits of other models.
const GEMINI_GROUP: &str = "Gemini Models";

/// What a run without a terminal tells when nobody is signed in, on the error output and, with `--json`,
/// in `error`. It was not seen in this command.
///
/// Reference: <https://antigravity.google/docs/cli/headless>.
const NOT_SIGNED_IN: &str = "authentication required";

/// The date that means that there is no date.
const EPOCH_YEAR_PREFIX: &str = "1970-";

/// Runs `agy usage --json` and waits at most [`USAGE_LIMIT`] for its answer and its exit. The
/// process is ended when this returns.
///
/// After a task, the folder is the one of the task, and the agent may have changed it, so its files are
/// looked at again.
///
/// # Errors
///
/// - [`AgentError::LoginRequired`] when the whole message of the CLI is the text of the documentation for
///   an account that is not signed in, which nobody saw here.
/// - [`AgentError::NotReadyInTime`] when it does not answer in time.
/// - What the start of the CLI and [`JsonLinesProcess::receive`] give, and an unsafe file of the folder.
pub(crate) fn read_gemini_usage(
    program: &Path,
    folder: &Path,
    cancel: &CancelToken,
) -> Result<Vec<QuotaWindow>, AgentError> {
    check_project_files(folder)?;
    let arguments = ["usage", "--json"].map(str::to_owned);
    let mut process = JsonLinesProcess::start(program, &arguments, folder, MESSAGE_STARTS, cancel)?;
    let deadline = Instant::now() + USAGE_LIMIT;
    let output = process
        .receive_within(USAGE_LIMIT)
        .map_err(|error| match error {
            AgentError::ExitedWithError(text) if tells_no_sign_in(&text) => {
                AgentError::LoginRequired
            }
            error => error,
        })?
        .ok_or(AgentError::NotReadyInTime)?;
    // The answer is one line, so what comes next is the exit: waiting for it lets the CLI save its
    // state. Its result does not matter, because the drop ends a CLI that is still running.
    let _ = process.receive_within(deadline.saturating_duration_since(Instant::now()));
    if output["error"] == NOT_SIGNED_IN {
        return Err(AgentError::LoginRequired);
    }
    Ok(windows_of(&output))
}

/// Whether one line says only that. Inside another sentence, the same words may be about an MCP server or a
/// proxy.
fn tells_no_sign_in(errors: &str) -> bool {
    errors.lines().any(|line| {
        let line = line.trim();
        line.strip_prefix("Error: ").unwrap_or(line) == NOT_SIGNED_IN
    })
}

/// The five-hour and weekly limits of the Gemini models in the output of `agy usage --json`.
/// Any other output gives nothing.
#[must_use]
pub fn parse_gemini_usage(output: &str) -> Vec<QuotaWindow> {
    serde_json::from_str(output).map_or_default(|output| windows_of(&output))
}

fn windows_of(output: &Value) -> Vec<QuotaWindow> {
    output["command"]["data"]["groups"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|group| group["name"] == GEMINI_GROUP)
        .filter_map(|group| group["buckets"].as_array())
        .flatten()
        .filter_map(parse_bucket)
        .collect()
}

fn parse_bucket(bucket: &Value) -> Option<QuotaWindow> {
    let kind = match bucket["window"].as_str()? {
        "5h" => WindowKind::FiveHour,
        "weekly" => WindowKind::Weekly,
        _ => return None,
    };
    let remaining = bucket["remaining_fraction"].as_f64()?;
    Some(QuotaWindow {
        kind,
        used_percent: whole_percent(100.0 - remaining * 100.0),
        resets_at: bucket["reset_time"]
            .as_str()
            .filter(|date| !date.is_empty() && !date.starts_with(EPOCH_YEAR_PREFIX))
            .map(|date| ResetTime::Iso8601(date.to_owned())),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn output(group: &str, buckets: &Value) -> String {
        json!({ "command": { "data": { "groups": [{ "name": group, "buckets": buckets }] } } })
            .to_string()
    }

    fn window(kind: WindowKind, used_percent: u8, resets_at: Option<&str>) -> QuotaWindow {
        QuotaWindow {
            kind,
            used_percent,
            resets_at: resets_at.map(|date| ResetTime::Iso8601(date.to_owned())),
        }
    }

    #[test]
    fn parses_remaining_as_used() {
        let output = output(
            "Gemini Models",
            &json!([{ "window": "weekly", "remaining_fraction": 0.73,
                      "reset_time": "2026-12-28T14:25:38Z" }]),
        );

        assert_eq!(
            parse_gemini_usage(&output),
            [window(WindowKind::Weekly, 27, Some("2026-12-28T14:25:38Z"))]
        );
    }

    #[test]
    fn epoch_means_no_reset_date() {
        for reset_time in [json!("1970-01-01T00:00:00Z"), json!(""), json!(null)] {
            let output = output(
                "Gemini Models",
                &json!([{ "window": "5h", "remaining_fraction": 1, "reset_time": reset_time }]),
            );

            assert_eq!(
                parse_gemini_usage(&output),
                [window(WindowKind::FiveHour, 0, None)],
                "{output}"
            );
        }
    }

    #[test]
    fn ignores_other_model_groups() {
        let output = output(
            "Claude and GPT models",
            &json!([{ "window": "weekly", "remaining_fraction": 0.5 }]),
        );

        assert_eq!(parse_gemini_usage(&output), []);
    }

    #[test]
    fn parses_gemini_usage_fixture() {
        let windows = parse_gemini_usage(include_str!("../../../tests/fixtures/gemini/usage.json"));

        assert_eq!(
            windows,
            [
                window(WindowKind::Weekly, 0, Some("2026-12-28T14:25:38Z")),
                window(WindowKind::FiveHour, 0, Some("2026-12-25T06:45:16Z")),
            ]
        );
    }

    #[test]
    fn skips_unknown_windows_and_limits_the_percentage() {
        let output = output(
            "Gemini Models",
            &json!([
                { "window": "daily", "remaining_fraction": 0.5 },
                { "window": "weekly" },
                { "window": "weekly", "remaining_fraction": "0.5" },
                { "remaining_fraction": 0.5 },
                null,
                { "window": "weekly", "remaining_fraction": -2 },
                { "window": "5h", "remaining_fraction": 7 },
            ]),
        );

        assert_eq!(
            parse_gemini_usage(&output),
            [
                window(WindowKind::Weekly, 100, None),
                window(WindowKind::FiveHour, 0, None),
            ]
        );
    }

    #[test]
    fn unknown_format_returns_empty() {
        for output in [
            "",
            "not JSON",
            "Gemini Models\tWeekly Limit Remaining\t73%\t2026-12-28T14:25:38Z",
            "[]",
            r#"{"command":{"data":{"groups":{}}}}"#,
        ] {
            assert_eq!(parse_gemini_usage(output), [], "{output}");
        }
    }
}
