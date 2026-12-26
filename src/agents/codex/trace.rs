//! The order and the kinds of the messages of a run, for a person who has to find out why it failed.
//!
//! It is safe to send to someone else: it has names of the protocol, codes and times. No text, path, account,
//! command or id of a message goes in. Off by default, and then nothing is kept.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::protocol::error_kind;

/// More messages than this only make the file long. The first ones and the end tell why a run failed.
const MOST_ENTRIES: usize = 2_000;

/// The names of the protocol are shorter.
const LONGEST_NAME_CHARS: usize = 64;

/// What takes the place of a name that does not look like one of the protocol.
const NOT_A_NAME: &str = "(another name)";

/// Keeps what the messages of a run are, and never what they say. The clones are the same trace.
#[derive(Debug, Clone)]
pub struct CodexTrace {
    entries: Arc<Mutex<Entries>>,
    start: Instant,
}

#[derive(Debug, Default)]
struct Entries {
    lines: Vec<Line>,
    /// The method of each of our requests, by its id, because an answer does not repeat it.
    asked: HashMap<u64, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Line {
    at: Duration,
    text: String,
    /// How many times in a row it happened.
    count: usize,
}

impl Default for CodexTrace {
    fn default() -> Self {
        Self {
            entries: Arc::default(),
            start: Instant::now(),
        }
    }
}

impl CodexTrace {
    pub(super) fn sent(&self, message: &Value) {
        let mut entries = self.lock();
        if let (Some(id), Some(method)) = (message["id"].as_u64(), message["method"].as_str()) {
            entries.asked.insert(id, name(method));
        }
        let text = describe(message, &entries.asked);
        self.add(&mut entries, format!("-> {text}"));
    }

    pub(super) fn received(&self, message: &Value) {
        let mut entries = self.lock();
        let text = describe(message, &entries.asked);
        self.add(&mut entries, format!("<- {text}"));
    }

    /// Why the adapter gave up. The type lets only words of this program in.
    pub(super) fn refused(&self, reason: &'static str) {
        self.add(&mut self.lock(), format!("!! {reason}"));
    }

    fn add(&self, entries: &mut Entries, text: String) {
        let at = self.start.elapsed();
        let is_full = entries.lines.len() >= MOST_ENTRIES;
        match entries.lines.last_mut() {
            Some(last) if last.text == text => last.count += 1,
            // The end matters more than what came just before it.
            Some(last) if is_full => *last = Line { at, text, count: 1 },
            _ => entries.lines.push(Line { at, text, count: 1 }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Entries> {
        // A trace that lost a line is still useful.
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// One line for each kind of message, with the seconds since the start.
impl fmt::Display for CodexTrace {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for Line { at, text, count } in &self.lock().lines {
            write!(formatter, "{:8.3} {text}", at.as_secs_f64())?;
            if *count > 1 {
                write!(formatter, " (x{count})")?;
            }
            writeln!(formatter)?;
        }
        Ok(())
    }
}

fn describe(message: &Value, asked: &HashMap<u64, String>) -> String {
    let params = &message["params"];
    let mut parts = match (message["method"].as_str(), message.get("id")) {
        (Some(method), Some(_)) => vec!["request".to_owned(), name(method)],
        (Some(method), None) => vec!["notice".to_owned(), name(method)],
        (None, id) => {
            let method = id.and_then(Value::as_u64).and_then(|id| asked.get(&id));
            let is_error = !message["error"].is_null();
            let kind = if is_error { "error" } else { "answer" };
            vec![
                kind.to_owned(),
                method.cloned().unwrap_or_else(|| "to codex".to_owned()),
            ]
        }
    };
    let result = &message["result"];
    let names = [
        &params["item"]["type"],
        &params["item"]["status"],
        &params["review"]["status"],
        &params["turn"]["status"],
        &params["status"],
        &params["status"]["type"],
        &params["kind"],
        &result["decision"],
        &result["status"],
        &result["thread"]["status"]["type"],
        &result["approvalPolicy"],
        &result["approvalsReviewer"],
        &result["sandbox"]["type"],
        &result["platformOs"],
    ];
    parts.extend(names.into_iter().filter_map(Value::as_str).map(name));
    for error in [&params["error"], &params["turn"]["error"]] {
        let kind = error_kind(error);
        if !kind.is_empty() {
            parts.push(name(kind));
        }
    }
    if let Some(code) = message["error"]["code"].as_i64() {
        parts.push(code.to_string());
    }
    parts.join(" ")
}

/// Only letters and the signs that join the names of the protocol, so no path, account, key or sentence passes
/// for one.
fn name(text: &str) -> String {
    let is_name = !text.is_empty()
        && text.len() <= LONGEST_NAME_CHARS
        && text
            .chars()
            .all(|letter| letter.is_ascii_alphabetic() || matches!(letter, '/' | '-' | '_'));
    if is_name { text } else { NOT_A_NAME }.to_owned()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// The lines without their times.
    fn lines(trace: &CodexTrace) -> Vec<String> {
        trace
            .to_string()
            .lines()
            .map(|line| {
                line.trim_start()
                    .split_once(' ')
                    .expect("a time")
                    .1
                    .to_owned()
            })
            .collect()
    }

    #[test]
    fn tells_the_kind_and_the_name_of_each_message() {
        let trace = CodexTrace::default();
        trace.sent(&json!({ "id": 1, "method": "thread/start", "params": {} }));
        trace.received(&json!({ "id": 1, "result": {
            "approvalPolicy": "on-request", "approvalsReviewer": "auto_review",
            "sandbox": { "type": "workspaceWrite" },
        } }));
        for _ in 0..3 {
            trace.received(&json!({ "method": "item/commandExecution/outputDelta", "params": {} }));
        }
        trace.received(&json!({ "method": "item/completed", "params": {
            "item": { "type": "commandExecution", "status": "declined" },
        } }));
        trace.received(&json!({
            "id": 7, "method": "item/fileChange/requestApproval", "params": {},
        }));
        trace.sent(&json!({ "id": 7, "result": { "decision": "decline" } }));
        trace.sent(&json!({ "id": 2, "method": "turn/start" }));
        trace.received(&json!({ "id": 2, "error": { "code": -32600, "message": "x" } }));
        trace.received(&json!({ "method": "turn/completed", "params": { "turn": {
            "status": "failed",
            "error": { "codexErrorInfo": { "httpConnectionFailed": { "httpStatusCode": 503 } } },
        } } }));
        trace.refused("another sandbox");

        assert_eq!(
            lines(&trace),
            [
                "-> request thread/start",
                "<- answer thread/start on-request auto_review workspaceWrite",
                "<- notice item/commandExecution/outputDelta (x3)",
                "<- notice item/completed commandExecution declined",
                "<- request item/fileChange/requestApproval",
                "-> answer to codex decline",
                "-> request turn/start",
                "<- error turn/start -32600",
                "<- notice turn/completed failed httpConnectionFailed",
                "!! another sandbox",
            ]
        );
    }

    /// The same words in every place where a message has a value.
    #[test]
    fn nothing_that_a_message_says_goes_in() {
        for planted in [
            "sk-1234567890",
            "someone@example.invalid",
            r"C:\Users\someone\project",
            "/home/some one/project",
            "delete the files",
            "a\nb",
        ] {
            let trace = CodexTrace::default();
            let every_field = json!({
                "type": planted, "status": planted, "text": planted, "command": planted,
                "message": planted, "path": planted, "codexErrorInfo": planted, "id": planted,
            });
            let params = json!({
                "item": every_field, "turn": every_field, "review": every_field,
                "error": every_field, "status": planted, "kind": planted, "cwd": planted,
            });
            for message in [
                json!({ "method": planted, "params": params }),
                json!({ "id": planted, "method": planted, "params": params }),
                json!({ "id": 1, "method": planted, "params": params }),
                json!({ "id": 1, "result": {
                    "decision": planted, "status": planted, "platformOs": planted,
                    "approvalPolicy": planted, "userAgent": planted, "codexHome": planted,
                    "account": { "email": planted }, "thread": { "status": { "type": planted } },
                } }),
                json!({ "id": planted, "error": { "code": planted, "message": planted } }),
                json!({ "error": { planted: planted } }),
            ] {
                trace.sent(&message);
                trace.received(&message);
            }

            let text = trace.to_string();
            assert!(!text.contains(planted), "{text}");
            assert!(text.contains(NOT_A_NAME), "{text}");
        }
    }

    #[test]
    fn keeps_the_first_lines_and_the_last_one() {
        let trace = CodexTrace::default();
        for number in 0..=MOST_ENTRIES {
            let method = if number % 2 == 0 { "warning" } else { "error" };
            trace.received(&json!({ "method": method }));
        }
        trace.refused("the end");

        let lines = lines(&trace);
        assert_eq!(lines.len(), MOST_ENTRIES);
        assert_eq!(lines.last().map(String::as_str), Some("!! the end"));
    }
}
