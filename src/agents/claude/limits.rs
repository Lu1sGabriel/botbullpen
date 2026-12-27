//! The usage limits of the Claude account, from the answer of the CLI to the `/usage` command.
//!
//! The `usage_report` of the answer is not documented. Observed in version 2.1.358: the built-in
//! command answers without a turn of the model. A skill or a command named `usage` or `cost` takes
//! the place of the command of the same name (`/cost` is another name of `/usage`), and the start of
//! the session does not always list it. So the question goes to another CLI, without customizations
//! and without the settings of the project, though the settings of the user still load.

use std::path::Path;
use std::time::Instant;

use serde_json::Value;

use super::protocol::{MESSAGE_STARTS, user_message};
use crate::agents::adapter::USAGE_LIMIT;
use crate::agents::types::whole_percent;
use crate::agents::{
    AgentError, CancelToken, JsonLinesProcess, QuotaWindow, ResetTime, WindowKind,
};

/// - `--safe-mode` leaves out the skills, commands, plugins and hooks of the user and of the project,
///   but not the settings files (managed hooks may stay too).
/// - `--setting-sources user` leaves out the settings of the project and the local ones of the
///   folder, whose `env` and `apiKeyHelper` would work even in a folder that was never trusted.
/// - `--tools ""` leaves a turn of the model, if one started, without built-in tools. It does not stop
///   commands that the settings of the user or managed ones configure.
/// - `--no-session-persistence` keeps the question out of the history of the user.
///
/// Measured in version 2.1.358: with custom items in the project `/usage` stays the built-in one, and
/// an `apiKeyHelper` and an `env` of the folder have no effect.
const USAGE_ARGUMENTS: [&str; 15] = [
    "-p",
    "--input-format",
    "stream-json",
    "--output-format",
    "stream-json",
    "--verbose",
    "--safe-mode",
    "--tools",
    "",
    "--strict-mcp-config",
    "--setting-sources",
    "user",
    "--no-session-persistence",
    "--permission-mode",
    "default",
];

/// Runs a new CLI in `folder`, asks it for the limits, and waits at most [`USAGE_LIMIT`] for the
/// report. The process is ended when this returns.
///
/// The first message of the model or result ends the wait, with a report or not, so a turn that
/// starts by mistake is ended with the process.
pub(crate) fn read_claude_usage(
    program: &Path,
    folder: &Path,
    cancel: &CancelToken,
) -> Result<Vec<QuotaWindow>, AgentError> {
    // Sending the question has no limit of its own, only the cancel and the exit of the process. It
    // is much smaller than the buffer of the input, so it does not wait for the CLI to read it.
    let deadline = Instant::now() + USAGE_LIMIT;
    let arguments = USAGE_ARGUMENTS.map(str::to_owned);
    let mut process = JsonLinesProcess::start(program, &arguments, folder, MESSAGE_STARTS, cancel)?;
    process.send(&user_message("/usage"))?;
    while Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let Some(message) = process.receive_within(remaining)? else {
            break;
        };
        if matches!(message["type"].as_str(), Some("assistant" | "result")) {
            return Ok(parse_claude_usage(&message));
        }
    }
    Ok(Vec::new())
}

/// The five-hour and weekly limits of a message with a `usage_report`. Any other message, and any
/// limit that is not one of the two, gives nothing.
#[must_use]
pub fn parse_claude_usage(message: &Value) -> Vec<QuotaWindow> {
    message["usage_report"]["rate_limits"]["limits"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(parse_limit)
        .collect()
}

fn parse_limit(limit: &Value) -> Option<QuotaWindow> {
    let kind = match limit["kind"].as_str()? {
        "session" => WindowKind::FiveHour,
        "weekly_all" => WindowKind::Weekly,
        _ => return None,
    };
    Some(QuotaWindow {
        kind,
        used_percent: whole_percent(limit["percent"].as_f64()?),
        resets_at: limit["resets_at"]
            .as_str()
            .map(|date| ResetTime::Iso8601(date.to_owned())),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn report(limits: &Value) -> Value {
        json!({ "type": "assistant", "usage_report": { "rate_limits": { "limits": limits } } })
    }

    fn window(kind: WindowKind, used_percent: u8, resets_at: Option<&str>) -> QuotaWindow {
        QuotaWindow {
            kind,
            used_percent,
            resets_at: resets_at.map(|date| ResetTime::Iso8601(date.to_owned())),
        }
    }

    #[test]
    fn parses_claude_usage_fixture() {
        let message =
            serde_json::from_str(include_str!("../../../tests/fixtures/claude/usage.json"))
                .expect("a JSON fixture");

        assert_eq!(
            parse_claude_usage(&message),
            [window(
                WindowKind::Weekly,
                3,
                Some("2026-12-27T12:00:00+00:00")
            )]
        );
    }

    /// The `session` kind is in the plan, but the captured account did not send it.
    #[test]
    fn the_session_limit_is_the_five_hour_window() {
        let message = report(&json!([{ "kind": "session", "percent": 12.6, "resets_at": null }]));

        assert_eq!(
            parse_claude_usage(&message),
            [window(WindowKind::FiveHour, 13, None)]
        );
    }

    #[test]
    fn skips_what_it_does_not_know_and_limits_the_percentage() {
        let message = report(&json!([
            { "kind": "weekly_scoped", "percent": 1 },
            { "kind": "session" },
            { "kind": "session", "percent": "10" },
            { "percent": 10 },
            null,
            { "kind": "session", "percent": 250 },
            { "kind": "weekly_all", "percent": -3 },
        ]));

        assert_eq!(
            parse_claude_usage(&message),
            [
                window(WindowKind::FiveHour, 100, None),
                window(WindowKind::Weekly, 0, None),
            ]
        );
    }

    #[test]
    fn unknown_format_returns_empty() {
        for message in [
            json!(null),
            json!({ "type": "assistant" }),
            json!({ "usage_report": { "rate_limits": null } }),
            report(&json!({ "kind": "session" })),
        ] {
            assert_eq!(parse_claude_usage(&message), [], "{message}");
        }
    }
}
