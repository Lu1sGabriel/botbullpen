//! The usage limits of the account, from `account/rateLimits/read`.
//!
//! Reference: <https://learn.chatgpt.com/docs/app-server>. An account that pays by API key has no such answer.

use serde_json::Value;

use super::connection::Connection;
use crate::agents::types::whole_percent;
use crate::agents::{AgentError, QuotaWindow, ResetTime, WindowKind};

const FIVE_HOURS_IN_MINUTES: u64 = 300;
const WEEK_IN_MINUTES: u64 = 10_080;

pub(super) fn read_limits(connection: &mut Connection) -> Result<Vec<QuotaWindow>, AgentError> {
    let answer = connection.ask("account/rateLimits/read", &Value::Null)?;
    Ok(windows_of(&answer))
}

/// Only the limits of Codex itself. A window of another length is left out, because the program has no name
/// for it.
fn windows_of(answer: &Value) -> Vec<QuotaWindow> {
    let limits = [
        &answer["rateLimitsByLimitId"]["codex"],
        &answer["rateLimits"],
    ]
    .into_iter()
    .find(|limits| limits.is_object());
    let Some(limits) = limits else {
        return Vec::new();
    };
    ["primary", "secondary"]
        .iter()
        .filter_map(|window| parse_window(&limits[window]))
        .collect()
}

fn parse_window(window: &Value) -> Option<QuotaWindow> {
    let kind = match window["windowDurationMins"].as_u64()? {
        FIVE_HOURS_IN_MINUTES => WindowKind::FiveHour,
        WEEK_IN_MINUTES => WindowKind::Weekly,
        _ => return None,
    };
    Some(QuotaWindow {
        kind,
        used_percent: whole_percent(window["usedPercent"].as_f64()?),
        resets_at: window["resetsAt"].as_u64().map(ResetTime::UnixSeconds),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// The example of the documentation, with the windows of a real plan in the place of the 15 minutes.
    #[test]
    fn reads_the_limits_of_codex() {
        let answer = json!({
            "rateLimits": { "limitId": "codex_other", "primary": {
                "usedPercent": 99, "windowDurationMins": 300, "resetsAt": 1 } },
            "rateLimitsByLimitId": {
                "codex": {
                    "limitId": "codex", "limitName": null,
                    "primary": { "usedPercent": 25, "windowDurationMins": 300, "resetsAt": 1_730_947_200 },
                    "secondary": { "usedPercent": 101, "windowDurationMins": 10_080, "resetsAt": null },
                    "rateLimitReachedType": null,
                },
                "codex_other": { "primary": { "usedPercent": 42, "windowDurationMins": 10_080 } },
            },
        });

        assert_eq!(
            windows_of(&answer),
            [
                QuotaWindow {
                    kind: WindowKind::FiveHour,
                    used_percent: 25,
                    resets_at: Some(ResetTime::UnixSeconds(1_730_947_200)),
                },
                QuotaWindow {
                    kind: WindowKind::Weekly,
                    used_percent: 100,
                    resets_at: None,
                },
            ]
        );
    }

    /// Exactly as in the documentation: its window has 15 minutes.
    #[test]
    fn a_window_of_another_length_is_not_told() {
        let window =
            json!({ "usedPercent": 25, "windowDurationMins": 15, "resetsAt": 1_730_947_200 });
        let answer = json!({ "rateLimits": { "primary": window, "secondary": null } });

        assert_eq!(windows_of(&answer), []);
        assert_eq!(windows_of(&json!({ "rateLimits": "x" })), []);
        assert_eq!(windows_of(&Value::Null), []);
    }
}
