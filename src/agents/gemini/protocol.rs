//! The messages of the Agent Client Protocol (ACP) version 1 that `agy acp` exchanges with us.
//!
//! Reference: <https://agentclientprotocol.com/protocol/v1/overview> and
//! <https://antigravity.google/docs/ide/extensions/acp>.

use serde_json::{Value, json};

use crate::agents::{AgentAccess, AgentError, AgentMode, AgentTask, Decision};

/// How a message may start, as [`JsonLinesProcess::start`](crate::agents::JsonLinesProcess::start) needs it.
pub(super) const MESSAGE_STARTS: &[&str] = &[r#"{"jsonrpc""#, r#"{"type""#];

pub(super) const AUTOMATIC_MODE: &str = "auto";
/// The mode that asks before edits and commands.
pub(super) const MANUAL_MODE: &str = "default";
const READ_ONLY_MODE: &str = "plan";

/// The only version of the protocol that this adapter speaks.
pub(super) const PROTOCOL_VERSION: u64 = 1;

const ALLOW_ONCE: &str = "allow_once";

const METHOD_NOT_FOUND: i64 = -32601;
/// What the agent answers when the user is not signed in.
const AUTHENTICATION_REQUIRED: i64 = -32000;

/// The kinds of tool calls that change nothing. The title of any other does not tell what it does, and
/// a kind that is missing or not known here could be a command.
const KINDS_THAT_ONLY_READ: [&str; 4] = ["read", "search", "think", "fetch"];

/// What one message of the agent means for the run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum GeminiMessage {
    /// The answer to one of our requests.
    Response {
        id: Value,
        result: Result<Value, AgentError>,
    },
    /// A piece of a message of the agent.
    TextChunk {
        /// Pieces with the same id are the same message. The id is optional in the protocol.
        message_id: Option<String>,
        text: String,
    },
    /// A new tool call, with everything that the agent tells about it.
    ToolCall(Value),
    /// Only what changed in a tool call.
    ToolCallUpdate(Value),
    ModeChanged(String),
    /// The start of the conversation, where the prompt is, was replaced by a summary.
    ContextSummarized,
    /// Something that the agent wants the user to see.
    Warning(String),
    PermissionRequest(PermissionAsked),
    /// The agent no longer waits for the answer to one of its requests.
    RequestWithdrawn {
        id: Value,
    },
    /// A request that this program cannot serve.
    Unsupported {
        id: Value,
        code: i64,
        reason: &'static str,
    },
}

/// A tool call that waits for a decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PermissionAsked {
    pub(super) id: Value,
    /// Maybe only what changed in a tool call that was told before.
    pub(super) tool_call: Value,
    /// `false` for another session, such as the one of a subagent, whose tool calls are not told here.
    pub(super) is_of_this_session: bool,
    pub(super) options: Value,
}

/// The session mode that the task asks for.
#[must_use]
pub fn gemini_mode_id(task: &AgentTask) -> &'static str {
    match (task.access, task.mode) {
        (AgentAccess::ReadOnly, _) => READ_ONLY_MODE,
        (AgentAccess::CanEdit, AgentMode::Automatic) => AUTOMATIC_MODE,
        (AgentAccess::CanEdit, AgentMode::Manual) => MANUAL_MODE,
    }
}

/// The result of a `session/request_permission` request.
///
/// It selects only options for a single operation, found by their kind. Without the wanted option,
/// the request is cancelled, which never allows.
#[must_use]
pub fn permission_result(decision: Decision, options: &Value) -> Value {
    let wanted_kind = match decision {
        Decision::Allow => ALLOW_ONCE,
        Decision::Deny => "reject_once",
    };
    match option_of_kind(options, wanted_kind) {
        Some(id) => json!({ "outcome": { "outcome": "selected", "optionId": id } }),
        None => cancelled_permission(),
    }
}

/// Whether the user can allow this operation without allowing the next ones too.
pub(super) fn can_be_allowed_once(options: &Value) -> bool {
    option_of_kind(options, ALLOW_ONCE).is_some()
}

fn option_of_kind<'a>(options: &'a Value, kind: &str) -> Option<&'a str> {
    options
        .as_array()?
        .iter()
        .find(|option| option["kind"] == kind)
        .and_then(|option| option["optionId"].as_str())
}

/// The result of a permission request that nobody will decide.
pub(super) fn cancelled_permission() -> Value {
    json!({ "outcome": { "outcome": "cancelled" } })
}

pub(super) fn request(id: u64, method: &str, params: &Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

pub(super) fn response(id: &Value, result: &Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

pub(super) fn error_response(id: &Value, code: i64, reason: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": reason } })
}

/// The program offers no files and no terminal: the agent uses its own tools, with its own checks. It
/// asks to be told when the start of the conversation is lost, and about the notices for the user.
pub(super) fn initialize_params() -> Value {
    json!({
        "protocolVersion": PROTOCOL_VERSION,
        "clientCapabilities": {
            "fs": { "readTextFile": false, "writeTextFile": false },
            "terminal": false,
            "session": { "notices": {}, "compaction": {} },
        },
    })
}

/// The option of the session that chooses the model, when the agent offers one.
pub(super) fn model_option(session: &Value) -> Option<&Value> {
    option_of_category(session, "model")
}

/// Whether the agent reports a current model that is not `requested`.
///
/// `agy` takes the names of `agy models`, but may report them in two options: `gemini-4-carbon-low` is
/// the model `gemini-4-carbon` with the thought level `low`.
pub(super) fn is_another_model(session: &Value, requested: &str) -> bool {
    let Some(model) = model_option(session).and_then(|option| option["currentValue"].as_str())
    else {
        return false;
    };
    let is_requested_with_level = option_of_category(session, "thought_level")
        .and_then(|option| option["currentValue"].as_str())
        .is_some_and(|level| requested == format!("{model}-{level}"));
    requested != model && !is_requested_with_level
}

fn option_of_category<'a>(session: &'a Value, category: &str) -> Option<&'a Value> {
    session["configOptions"]
        .as_array()?
        .iter()
        .find(|option| option["category"] == category)
}

/// Translates one message. Messages that do not matter for the run give nothing, and so do the
/// updates of other sessions, such as the ones of a subagent.
pub(super) fn parse_gemini_message(message: &Value, session_id: &str) -> Option<GeminiMessage> {
    let params = &message["params"];
    match (message["method"].as_str(), message.get("id")) {
        (None, Some(id)) => Some(GeminiMessage::Response {
            id: id.clone(),
            result: parse_result(message),
        }),
        // The protocol gives a null id to the error of a message without a readable id.
        (None, None) if !message["error"].is_null() => Some(GeminiMessage::Response {
            id: Value::Null,
            result: parse_result(message),
        }),
        (Some("session/request_permission"), Some(id)) => {
            Some(GeminiMessage::PermissionRequest(PermissionAsked {
                id: id.clone(),
                tool_call: params["toolCall"].clone(),
                is_of_this_session: params["sessionId"] == session_id,
                options: params["options"].clone(),
            }))
        }
        (Some(_), Some(id)) => Some(GeminiMessage::Unsupported {
            id: id.clone(),
            code: METHOD_NOT_FOUND,
            reason: "Method not found",
        }),
        (Some("session/update"), None) if params["sessionId"] == session_id => {
            parse_update(&params["update"])
        }
        (Some("$/cancel_request"), None) => Some(GeminiMessage::RequestWithdrawn {
            id: params["requestId"].clone(),
        }),
        _ => None,
    }
}

fn parse_result(message: &Value) -> Result<Value, AgentError> {
    let error = &message["error"];
    if !error.is_null() {
        let reason = error["message"].as_str().unwrap_or("error without details");
        return Err(match error["code"].as_i64() {
            Some(AUTHENTICATION_REQUIRED) => AgentError::LoginRequired,
            Some(code) => AgentError::Agent(format!("{reason} ({code})")),
            None => AgentError::Agent(reason.to_owned()),
        });
    }
    message
        .get("result")
        .cloned()
        .ok_or_else(|| AgentError::Protocol("a response without a result".to_owned()))
}

/// Whether the user can see what a tool call does, and so decide about it. A title is enough only for
/// a tool that tells that it changes nothing.
pub(super) fn is_described(tool_call: &Value) -> bool {
    let only_reads = KINDS_THAT_ONLY_READ
        .iter()
        .any(|kind| tool_call["kind"] == *kind);
    ["rawInput", "content"]
        .iter()
        .any(|field| has_something_to_show(&tool_call[field]))
        || (only_reads && has_something_to_show(&tool_call["title"]))
}

/// Puts in a tool call what an update brings. A field that is missing or null did not change.
pub(super) fn update_tool_call(tool_call: &mut Value, update: &Value) {
    for (field, value) in update.as_object().into_iter().flatten() {
        if !value.is_null() {
            tool_call[field] = value.clone();
        }
    }
}

fn has_something_to_show(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::String(text) => !text.trim().is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(fields) => !fields.is_empty(),
        Value::Bool(_) | Value::Number(_) => true,
    }
}

fn parse_update(update: &Value) -> Option<GeminiMessage> {
    match update["sessionUpdate"].as_str()? {
        "agent_message_chunk" => {
            update["content"]["text"]
                .as_str()
                .map(|text| GeminiMessage::TextChunk {
                    message_id: update["messageId"].as_str().map(str::to_owned),
                    text: text.to_owned(),
                })
        }
        "tool_call" => Some(GeminiMessage::ToolCall(update.clone())),
        "tool_call_update" => Some(GeminiMessage::ToolCallUpdate(update.clone())),
        "current_mode_update" => Some(GeminiMessage::ModeChanged(
            update["currentModeId"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
        )),
        // Told also by `current_mode_update`, but an agent may send only one of them.
        "config_option_update" => option_of_category(update, "mode")
            .and_then(|option| option["currentValue"].as_str())
            .map(|mode| GeminiMessage::ModeChanged(mode.to_owned())),
        "compaction_update" if update["status"] == "completed" => {
            Some(GeminiMessage::ContextSummarized)
        }
        "notice" if update["severity"] != "info" => {
            let texts = [&update["title"], &update["description"]];
            Some(GeminiMessage::Warning(join_texts(texts.into_iter())))
        }
        _ => None,
    }
}

/// Why a tool call failed: its content, or else what the tool gave.
pub(super) fn failure_reason(update: &Value) -> String {
    let content = update["content"].as_array().into_iter().flatten();
    let reason = join_texts(content.map(|item| &item["content"]["text"]));
    if reason.is_empty() {
        update["rawOutput"].as_str().unwrap_or_default().to_owned()
    } else {
        reason
    }
}

fn join_texts<'a>(texts: impl Iterator<Item = &'a Value>) -> String {
    texts
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The name is optional in the protocol, and so is the kind, which is a general category.
pub(super) fn tool_name(tool_call: &Value) -> String {
    ["name", "kind"]
        .iter()
        .find_map(|field| tool_call[field].as_str())
        .unwrap_or("other")
        .to_owned()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn task(access: AgentAccess, mode: AgentMode) -> AgentTask {
        AgentTask {
            prompt: "a prompt".to_owned(),
            cwd: PathBuf::from("project"),
            model: None,
            access,
            mode,
            use_mcp_servers: false,
        }
    }

    /// The options that `agy` 1.6.4 sends, and the ones that it could send.
    fn every_option() -> Value {
        json!([
            { "optionId": "a", "name": "Allow", "kind": "allow_always" },
            { "optionId": "b", "name": "Never", "kind": "reject_always" },
            { "optionId": "c", "name": "Deny", "kind": "allow_once" },
            { "optionId": "d", "name": "Allow", "kind": "reject_once" },
        ])
    }

    fn selected(option_id: &str) -> Value {
        json!({ "outcome": { "outcome": "selected", "optionId": option_id } })
    }

    fn cancelled() -> Value {
        json!({ "outcome": { "outcome": "cancelled" } })
    }

    #[test]
    fn read_only_uses_plan_mode() {
        for mode in [AgentMode::Automatic, AgentMode::Manual] {
            assert_eq!(gemini_mode_id(&task(AgentAccess::ReadOnly, mode)), "plan");
        }
    }

    #[test]
    fn an_edit_task_uses_the_mode_of_the_user() {
        let mode_id = |mode| gemini_mode_id(&task(AgentAccess::CanEdit, mode));

        assert_eq!(mode_id(AgentMode::Automatic), "auto");
        assert_eq!(mode_id(AgentMode::Manual), "default");
    }

    /// The names of the options are misleading on purpose.
    #[test]
    fn allow_picks_allow_once() {
        assert_eq!(
            permission_result(Decision::Allow, &every_option()),
            selected("c")
        );
    }

    #[test]
    fn deny_picks_reject_once() {
        assert_eq!(
            permission_result(Decision::Deny, &every_option()),
            selected("d")
        );
    }

    #[test]
    fn never_picks_allow_always() {
        let options = json!([{ "optionId": "a", "name": "Allow once", "kind": "allow_always" }]);

        for decision in [Decision::Allow, Decision::Deny] {
            assert_eq!(permission_result(decision, &options), cancelled());
        }
    }

    #[test]
    fn missing_option_cancels() {
        let only_allow = json!([{ "optionId": "a", "name": "Allow", "kind": "allow_once" }]);
        assert_eq!(
            permission_result(Decision::Deny, &only_allow),
            cancelled(),
            "a denial never allows"
        );

        for options in [
            json!(null),
            json!([]),
            json!("allow_once"),
            json!({ "kind": "allow_once", "optionId": "a" }),
            json!([{ "kind": "allow_once" }]),
            json!([{ "kind": "allow_once", "optionId": 1 }]),
            json!([null, "allow_once"]),
        ] {
            assert_eq!(
                permission_result(Decision::Allow, &options),
                cancelled(),
                "{options}"
            );
        }
    }

    fn parse_fixture(lines: &str) -> Vec<GeminiMessage> {
        lines
            .lines()
            .filter_map(|line| {
                let message = serde_json::from_str(line).expect("the fixture should be JSON");
                parse_gemini_message(&message, "session-1")
            })
            .filter(|message| !matches!(message, GeminiMessage::Response { .. }))
            .collect()
    }

    #[test]
    fn parses_message_chunks() {
        let chunk = |text: &str| GeminiMessage::TextChunk {
            message_id: Some("step-3".to_owned()),
            text: text.to_owned(),
        };

        assert_eq!(
            parse_fixture(include_str!(
                "../../../tests/fixtures/gemini/read_only_run.jsonl"
            ))
            .into_iter()
            .filter(|message| !matches!(
                message,
                GeminiMessage::ToolCall(_) | GeminiMessage::ToolCallUpdate(_)
            ))
            .collect::<Vec<_>>(),
            [
                GeminiMessage::ModeChanged("plan".to_owned()),
                chunk("- Em [sum.js](file:///C:/pro"),
                chunk("ject/sum.js#L1-L3), a função `add(a, b)` executa uma"),
                chunk(
                    " subtração (`return a - b;`) na linha 2 em vez de uma soma \
                     (`return a + b;`), contr"
                ),
                chunk("ariando o pedido original de somar dois números.\n\nREPROVADO"),
            ]
        );
    }

    #[test]
    fn parses_tool_calls_and_permission_requests() {
        let messages = parse_fixture(include_str!(
            "../../../tests/fixtures/gemini/denied_run.jsonl"
        ));

        let [
            GeminiMessage::ToolCall(call),
            GeminiMessage::ToolCallUpdate(_),
            GeminiMessage::PermissionRequest(asked),
            GeminiMessage::ToolCallUpdate(_),
            GeminiMessage::ToolCallUpdate(failed),
        ] = messages.as_slice()
        else {
            panic!("unexpected messages: {messages:?}");
        };
        assert_eq!(tool_name(call), "write_file");
        assert_eq!(asked.id, "1");
        assert_eq!(asked.tool_call["toolCallId"], "call_1");
        assert!(asked.is_of_this_session);
        assert!(can_be_allowed_once(&asked.options));
        assert_eq!(
            permission_result(Decision::Deny, &asked.options),
            selected("deny")
        );
        assert_eq!(failed["status"], "failed");
    }

    #[test]
    fn the_user_can_decide_only_about_what_is_described() {
        let with_kind = |kind: Value, fields: &Value| {
            let mut tool_call = json!({ "toolCallId": "call_1", "kind": kind });
            update_tool_call(&mut tool_call, fields);
            is_described(&tool_call)
        };
        let title = json!({ "title": "Run command" });

        for kind in ["execute", "edit", "delete", "move", "read"] {
            for described in [
                json!({ "rawInput": { "command": "echo one" } }),
                json!({ "content": [{ "type": "diff", "path": "a.txt", "newText": "a" }] }),
            ] {
                assert!(with_kind(json!(kind), &described), "{kind} {described}");
            }
            for nothing in [
                json!({}),
                json!({ "title": null, "rawInput": null, "content": null }),
                json!({ "title": " ", "rawInput": {}, "content": [] }),
            ] {
                assert!(!with_kind(json!(kind), &nothing), "{kind} {nothing}");
            }
        }
        for kind in [
            "execute",
            "edit",
            "delete",
            "move",
            "switch_mode",
            "other",
            "new",
        ] {
            assert!(!with_kind(json!(kind), &title), "{kind}");
        }
        assert!(!with_kind(json!(null), &title));
        for kind in ["read", "search", "think", "fetch"] {
            assert!(with_kind(json!(kind), &title), "{kind}");
        }
        assert!(!is_described(&json!(null)));
        assert!(!is_described(&json!("rm")));
    }

    #[test]
    fn an_update_changes_only_the_fields_that_it_brings() {
        let mut tool_call = json!({ "title": "one", "rawInput": { "command": "a" } });

        update_tool_call(
            &mut tool_call,
            &json!({ "title": "two", "rawInput": null, "status": "pending" }),
        );
        update_tool_call(&mut tool_call, &json!("not an object"));

        assert_eq!(
            tool_call,
            json!({ "title": "two", "rawInput": { "command": "a" }, "status": "pending" })
        );
    }

    #[test]
    fn unknown_requests_are_refused_and_withdrawn_ones_are_told() {
        let unknown = json!({ "id": 7, "method": "fs/read_text_file", "params": {} });
        assert!(matches!(
            parse_gemini_message(&unknown, "session-1"),
            Some(GeminiMessage::Unsupported { code: -32601, .. })
        ));

        let withdrawn = json!({ "method": "$/cancel_request", "params": { "requestId": "1" } });
        assert_eq!(
            parse_gemini_message(&withdrawn, "session-1"),
            Some(GeminiMessage::RequestWithdrawn { id: json!("1") })
        );
    }

    #[test]
    fn a_response_has_a_result_or_an_error() {
        let agent = |reason: &str| Err(AgentError::Agent(reason.to_owned()));
        let cases = [
            (json!({ "id": 1, "result": {} }), Ok(json!({}))),
            (
                json!({ "id": 1, "error": { "code": -32602, "message": "Unknown mode: x" } }),
                agent("Unknown mode: x (-32602)"),
            ),
            (
                json!({ "id": 1, "error": { "code": -32000, "message": "Sign in" } }),
                Err(AgentError::LoginRequired),
            ),
            (
                json!({ "id": 1, "result": {}, "error": {} }),
                agent("error without details"),
            ),
            (
                json!({ "id": 1 }),
                Err(AgentError::Protocol(
                    "a response without a result".to_owned(),
                )),
            ),
        ];
        for (message, expected) in cases {
            assert_eq!(
                parse_gemini_message(&message, "session-1"),
                Some(GeminiMessage::Response {
                    id: json!(1),
                    result: expected,
                }),
                "{message}"
            );
        }
    }

    #[test]
    fn ignores_other_sessions_and_messages_with_another_shape() {
        let update = |session_id: &str, update: Value| {
            json!({
                "method": "session/update",
                "params": { "sessionId": session_id, "update": update },
            })
        };
        let chunk = json!({
            "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": "x" },
        });
        for message in [
            json!(null),
            json!([1]),
            json!({}),
            json!({ "method": "something/new" }),
            update("a-subagent", chunk),
            update("session-1", json!({ "sessionUpdate": "something_new" })),
            update(
                "session-1",
                json!({ "sessionUpdate": "agent_message_chunk" }),
            ),
            update("session-1", json!("agent_message_chunk")),
        ] {
            assert_eq!(
                parse_gemini_message(&message, "session-1"),
                None,
                "{message}"
            );
        }
    }

    #[test]
    fn tells_what_the_user_should_know() {
        let parse = |update: Value| {
            let message = json!({
                "method": "session/update",
                "params": { "sessionId": "session-1", "update": update },
            });
            parse_gemini_message(&message, "session-1")
        };
        let notice = |severity: &str| {
            parse(json!({ "sessionUpdate": "notice", "severity": severity,
                          "title": "MCP server unavailable", "description": "Going on." }))
        };
        let warning = |text: &str| Some(GeminiMessage::Warning(text.to_owned()));

        for severity in ["warning", "error", "_custom"] {
            assert_eq!(
                notice(severity),
                warning("MCP server unavailable\nGoing on.")
            );
        }
        assert_eq!(notice("info"), None);
        assert_eq!(
            parse(json!({ "sessionUpdate": "notice", "title": "Only this", "description": null })),
            warning("Only this")
        );

        let compaction =
            |status: &str| parse(json!({ "sessionUpdate": "compaction_update", "status": status }));
        assert_eq!(
            compaction("completed"),
            Some(GeminiMessage::ContextSummarized)
        );
        for status in ["in_progress", "failed", "cancelled"] {
            assert_eq!(compaction(status), None, "{status}");
        }

        let options = |options: Value| {
            parse(json!({ "sessionUpdate": "config_option_update", "configOptions": options }))
        };
        assert_eq!(
            options(json!([{ "category": "mode", "currentValue": "accept-edits" }])),
            Some(GeminiMessage::ModeChanged("accept-edits".to_owned()))
        );
        assert_eq!(
            options(json!([{ "category": "model", "currentValue": "x" }])),
            None
        );
    }

    #[test]
    fn a_failure_has_the_reason_of_its_content_or_of_its_output() {
        let text = |text: &str| json!({ "content": { "type": "text", "text": text } });
        assert_eq!(
            failure_reason(&json!({ "content": [text("a"), text("b")], "rawOutput": "c" })),
            "a\nb"
        );
        assert_eq!(failure_reason(&json!({ "rawOutput": "c" })), "c");
        assert_eq!(failure_reason(&json!({ "rawOutput": { "code": 1 } })), "");
    }

    #[test]
    fn finds_the_model_by_its_category() {
        let session = json!({ "configOptions": [
            { "id": "mode", "category": "mode" },
            { "id": "the-model", "category": "model" },
        ] });

        assert_eq!(
            model_option(&session).map(|option| &option["id"]),
            Some(&json!("the-model"))
        );
        assert_eq!(model_option(&json!({ "configOptions": [] })), None);
        assert_eq!(model_option(&json!({})), None);
    }
}
