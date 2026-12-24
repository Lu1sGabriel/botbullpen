//! The messages of the Agent Client Protocol (ACP) version 1 that `agy acp` exchanges with us.
//!
//! Reference: <https://agentclientprotocol.com/protocol/v1/overview> and
//! <https://antigravity.google/docs/ide/extensions/acp>.

use serde_json::{Value, json};

use crate::agents::{AgentAccess, AgentMode, AgentTask, Decision};

pub(super) const AUTOMATIC_MODE: &str = "auto";
/// The mode that asks before edits and commands.
pub(super) const MANUAL_MODE: &str = "default";
const READ_ONLY_MODE: &str = "plan";

/// The only version of the protocol that this adapter speaks.
pub(super) const PROTOCOL_VERSION: u64 = 1;

const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

/// What one message of the agent means for the run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum GeminiMessage {
    /// The answer to one of our requests: its result, or the reason of its error.
    Response {
        id: Value,
        result: Result<Value, String>,
    },
    /// A piece of a message of the agent.
    TextChunk {
        /// Pieces with the same id are the same message. The id is optional in the protocol.
        message_id: Option<String>,
        text: String,
    },
    ToolUse {
        name: String,
        summary: String,
    },
    ModeChanged(String),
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
    pub(super) tool: String,
    /// The whole tool call, because its title, changes and files may be missing from its input.
    pub(super) details: String,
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
        Decision::Allow => "allow_once",
        Decision::Deny => "reject_once",
    };
    let option_id = options
        .as_array()
        .into_iter()
        .flatten()
        .find(|option| option["kind"] == wanted_kind)
        .and_then(|option| option["optionId"].as_str());

    match option_id {
        Some(id) => json!({ "outcome": { "outcome": "selected", "optionId": id } }),
        None => cancelled_permission(),
    }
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

/// The program offers no files and no terminal: the agent uses its own tools, with its own checks.
pub(super) fn initialize_params() -> Value {
    json!({
        "protocolVersion": PROTOCOL_VERSION,
        "clientCapabilities": {
            "fs": { "readTextFile": false, "writeTextFile": false },
            "terminal": false,
        },
    })
}

/// The option of the session that chooses the model, when the agent offers one.
pub(super) fn model_option(session: &Value) -> Option<&Value> {
    option_of_category(session, "model")
}

/// The current model, when the agent reports one that is not `requested`.
///
/// `agy` takes the names of `agy models`, but may report them in two options: `gemini-4-carbon-low` is
/// the model `gemini-4-carbon` with the thought level `low`.
pub(super) fn another_model<'a>(session: &'a Value, requested: &str) -> Option<&'a str> {
    let model = model_option(session)?["currentValue"].as_str()?;
    let is_requested_with_level = option_of_category(session, "thought_level")
        .and_then(|option| option["currentValue"].as_str())
        .is_some_and(|level| requested == format!("{model}-{level}"));
    (requested != model && !is_requested_with_level).then_some(model)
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
        (Some("session/request_permission"), Some(id)) => Some(parse_permission(id, params)),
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

fn parse_result(message: &Value) -> Result<Value, String> {
    let error = &message["error"];
    if !error.is_null() {
        let reason = error["message"].as_str().unwrap_or("error without details");
        return Err(match error["code"].as_i64() {
            Some(code) => format!("{reason} ({code})"),
            None => reason.to_owned(),
        });
    }
    message
        .get("result")
        .cloned()
        .ok_or_else(|| "response without a result".to_owned())
}

fn parse_permission(id: &Value, params: &Value) -> GeminiMessage {
    let tool_call = &params["toolCall"];
    // The user cannot decide about an operation that is not described.
    let is_described = ["title", "rawInput", "content"]
        .iter()
        .any(|field| has_something_to_show(&tool_call[field]));
    if !is_described {
        return GeminiMessage::Unsupported {
            id: id.clone(),
            code: INVALID_PARAMS,
            reason: "Permission request without a description of the tool call",
        };
    }
    GeminiMessage::PermissionRequest(PermissionAsked {
        id: id.clone(),
        tool: tool_name(tool_call),
        details: tool_call.to_string(),
        options: params["options"].clone(),
    })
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
        "tool_call" => Some(GeminiMessage::ToolUse {
            name: tool_name(update),
            summary: update["title"].as_str().unwrap_or_default().to_owned(),
        }),
        "current_mode_update" => Some(GeminiMessage::ModeChanged(
            update["currentModeId"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
        )),
        _ => None,
    }
}

/// The name is optional in the protocol, and so is the kind, which is a general category.
fn tool_name(tool_call: &Value) -> String {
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
    fn parses_message_chunks_and_tool_calls() {
        let chunk = |text: &str| GeminiMessage::TextChunk {
            message_id: Some("step-3".to_owned()),
            text: text.to_owned(),
        };

        assert_eq!(
            parse_fixture(include_str!(
                "../../../tests/fixtures/gemini/read_only_run.jsonl"
            )),
            [
                GeminiMessage::ModeChanged("plan".to_owned()),
                GeminiMessage::ToolUse {
                    name: "read_file".to_owned(),
                    summary: "File sum.js".to_owned(),
                },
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
    fn a_permission_request_shows_the_whole_tool_call() {
        let messages = parse_fixture(include_str!(
            "../../../tests/fixtures/gemini/denied_run.jsonl"
        ));

        let [
            GeminiMessage::ToolUse { name, summary },
            GeminiMessage::PermissionRequest(asked),
        ] = messages.as_slice()
        else {
            panic!("unexpected messages: {messages:?}");
        };
        assert_eq!(
            (name.as_str(), summary.as_str()),
            ("write_file", "File hello.txt")
        );
        assert_eq!(
            (&asked.id, asked.tool.as_str()),
            (&json!("1"), "write_file")
        );
        let details: Value = serde_json::from_str(&asked.details).expect("JSON details");
        assert_eq!(details["toolCallId"], "call_1");
        assert_eq!(details["content"][0]["newText"], "hello");
        assert_eq!(
            permission_result(Decision::Deny, &asked.options),
            selected("deny")
        );
    }

    #[test]
    fn a_permission_request_without_a_tool_call_is_refused() {
        for params in [json!(null), json!({}), json!({ "toolCall": "rm" })] {
            let message = json!({
                "id": 7, "method": "session/request_permission", "params": params,
            });
            assert!(
                matches!(
                    parse_gemini_message(&message, "session-1"),
                    Some(GeminiMessage::Unsupported { code: -32602, .. })
                ),
                "{message}"
            );
        }
    }

    /// The user must see what they approve.
    #[test]
    fn a_permission_request_without_a_description_is_refused() {
        let parse = |described: Value| {
            let mut tool_call = json!({ "toolCallId": "call_1", "kind": "execute" });
            for (field, value) in described.as_object().expect("an object") {
                tool_call[field] = value.clone();
            }
            let message = json!({
                "id": 7,
                "method": "session/request_permission",
                "params": { "toolCall": tool_call },
            });
            parse_gemini_message(&message, "session-1")
        };

        for nothing in [
            json!({}),
            json!({ "title": null, "rawInput": null, "content": null }),
            json!({ "title": " ", "rawInput": {}, "content": [] }),
        ] {
            assert!(
                matches!(
                    parse(nothing.clone()),
                    Some(GeminiMessage::Unsupported { code: -32602, .. })
                ),
                "{nothing}"
            );
        }
        for something in [
            json!({ "title": "echo one" }),
            json!({ "rawInput": { "command": "echo one" } }),
            json!({ "content": [{ "type": "diff", "path": "a.txt", "newText": "a" }] }),
        ] {
            assert!(
                matches!(
                    parse(something.clone()),
                    Some(GeminiMessage::PermissionRequest(_))
                ),
                "{something}"
            );
        }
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
    fn a_response_has_a_result_or_the_reason_of_its_error() {
        let cases = [
            (json!({ "id": 1, "result": {} }), Ok(json!({}))),
            (
                json!({ "id": 1, "error": { "code": -32602, "message": "Unknown mode: x" } }),
                Err("Unknown mode: x (-32602)"),
            ),
            (
                json!({ "id": 1, "result": {}, "error": {} }),
                Err("error without details"),
            ),
            (json!({ "id": 1 }), Err("response without a result")),
        ];
        for (message, expected) in cases {
            assert_eq!(
                parse_gemini_message(&message, "session-1"),
                Some(GeminiMessage::Response {
                    id: json!(1),
                    result: expected.map_err(str::to_owned),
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
