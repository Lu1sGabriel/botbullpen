//! The command line of the Claude Code CLI and the messages of its `stream-json` format.
//!
//! Reference: <https://code.claude.com/docs/en/headless> and
//! <https://code.claude.com/docs/en/agent-sdk/typescript>.

use serde_json::{Value, json};

use crate::agents::types::whole_percent;
use crate::agents::{
    AgentAccess, AgentError, AgentMode, AgentTask, Notice, QuotaWindow, ResetTime, WindowKind,
};

pub(super) const AUTOMATIC_MODE: &str = "auto";
/// The mode that the screen of Claude Code calls "manual".
pub(super) const MANUAL_MODE: &str = "default";

/// The first version that denies when the hook does not answer (`onFailure: "block"`). An older one
/// would go on as if there was no hook.
pub(crate) const MINIMUM_VERSION: &str = "2.1.295";

/// What one message of Claude means for the run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClaudeSignal {
    Started {
        /// `None` when the message does not bring it.
        version: Option<String>,
        model: Option<String>,
        permission_mode: String,
    },
    Text(String),
    ToolUse {
        /// Repeated by what comes later about this call.
        id: String,
        name: String,
        summary: String,
    },
    PermissionDenied {
        id: String,
        tool: String,
        reason: String,
    },
    /// The tool call did not work, or was refused.
    ToolFailed {
        id: String,
        reason: String,
    },
    /// The permission mode, told again during the turn.
    ModeTold(String),
    Quota(Vec<QuotaWindow>),
    Notice(Notice),
    /// The start of the conversation, where the prompt is, was replaced by a summary.
    ContextSummarized,
    /// The turn ended with this answer.
    Finished(String),
    /// The turn ended with this error.
    Failed(AgentError),
    /// A request to the service failed, for a reason of this category, such as `rate_limit`. The
    /// result of the turn tells the error only in words.
    RequestFailed(String),
}

/// The arguments of the CLI for one task. The prompt is not one of them: it goes through the input.
///
/// The settings of the user are loaded too, so their own rules keep working. The ones of the project
/// are not: their hooks, `env` and helpers run commands without a click, even in a folder that the
/// user never trusted, and an agent could write them for the next one.
#[must_use]
pub fn claude_arguments(task: &AgentTask, hook_settings: &str) -> Vec<String> {
    let tools = match task.access {
        AgentAccess::ReadOnly => "Read,Glob,Grep",
        AgentAccess::CanEdit => "Read,Write,Edit,Bash,Glob,Grep",
    };
    let mut arguments = vec![
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--settings",
        hook_settings,
        "--setting-sources",
        "user",
        "--tools",
        tools,
        "--permission-mode",
        requested_mode(task),
    ];
    let is_read_only = task.access == AgentAccess::ReadOnly;
    if is_read_only || !task.use_mcp_servers {
        arguments.push("--strict-mcp-config");
    }
    if is_read_only {
        // `--tools` does not affect the tools of MCP servers, which may change things.
        arguments.extend(["--disallowedTools", "mcp__*"]);
    }
    if let Some(model) = &task.model {
        arguments.extend(["--model", model]);
    }
    arguments.into_iter().map(str::to_owned).collect()
}

/// The permission mode that the task asks for.
pub(super) fn requested_mode(task: &AgentTask) -> &'static str {
    match (task.access, task.mode) {
        (AgentAccess::CanEdit, AgentMode::Automatic) => AUTOMATIC_MODE,
        (AgentAccess::CanEdit, AgentMode::Manual) | (AgentAccess::ReadOnly, _) => MANUAL_MODE,
    }
}

/// The message that starts a turn.
pub(super) fn user_message(prompt: &str) -> Value {
    json!({ "type": "user", "message": { "role": "user", "content": prompt } })
}

/// Translates one message. Messages that do not matter for the run give nothing.
#[must_use]
pub fn parse_claude_message(value: &Value) -> Vec<ClaudeSignal> {
    match (value["type"].as_str(), value["subtype"].as_str()) {
        (Some("system"), Some("init")) => vec![ClaudeSignal::Started {
            version: value["claude_code_version"].as_str().map(str::to_owned),
            model: value["model"].as_str().map(str::to_owned),
            permission_mode: text_of(&value["permissionMode"]),
        }],
        (Some("system"), Some("permission_denied")) => vec![ClaudeSignal::PermissionDenied {
            id: text_of(&value["tool_use_id"]),
            tool: text_of(&value["tool_name"]),
            reason: text_of(&value["message"]),
        }],
        (Some("system"), Some("compact_boundary")) => vec![ClaudeSignal::ContextSummarized],
        (Some("system"), Some("status")) => value["permissionMode"]
            .as_str()
            .map(|mode| ClaudeSignal::ModeTold(mode.to_owned()))
            .into_iter()
            .collect(),
        (Some("system"), Some(subtype)) => parse_notice(value, subtype)
            .map(ClaudeSignal::Notice)
            .into_iter()
            .collect(),
        (Some("user"), _) => value["message"]["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(parse_tool_failure)
            .collect(),
        (Some("assistant"), _) => value["message"]["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(parse_content_block)
            .chain(parse_request_failure(value))
            .collect(),
        (Some("rate_limit_event"), _) => {
            let info = &value["rate_limit_info"];
            let is_over = info["status"] == "rejected" || info["errorCode"] == "credits_required";
            parse_quota(info)
                .map(|window| ClaudeSignal::Quota(vec![window]))
                .into_iter()
                .chain(is_over.then_some(ClaudeSignal::Notice(Notice::LimitReached)))
                .collect()
        }
        (Some("result"), subtype) => vec![parse_result(value, subtype)],
        _ => Vec::new(),
    }
}

/// Whether the version is [`MINIMUM_VERSION`] or newer. One that cannot be read is not.
pub(super) fn is_supported_version(version: &str) -> bool {
    version_numbers(version) >= version_numbers(MINIMUM_VERSION)
}

/// Whether the version is surely older than [`MINIMUM_VERSION`]. `None` when it cannot be read, and then a
/// run refuses it too.
pub(crate) fn is_older_than_minimum(version: &str) -> Option<bool> {
    version_numbers(version).map(|_| !is_supported_version(version))
}

/// `None`, which is less than any version, when the text is not three numbers.
fn version_numbers(version: &str) -> Option<[u64; 3]> {
    let numbers: Option<Vec<u64>> = version.split('.').map(|part| part.parse().ok()).collect();
    numbers?.try_into().ok()
}

fn text_of(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

/// What the user should know among the messages of the program itself.
fn parse_notice(message: &Value, subtype: &str) -> Option<Notice> {
    match subtype {
        "api_retry" => Some(Notice::Retrying {
            attempt: message["attempt"].as_u64().unwrap_or_default(),
            most_attempts: message["max_retries"].as_u64().unwrap_or_default(),
            reason: text_of(&message["error"]),
        }),
        "model_refusal_fallback" => Some(Notice::ModelReplaced {
            original: text_of(&message["original_model"]),
            replacement: text_of(&message["fallback_model"]),
        }),
        // Such as settings of the user that were not loaded, with their rules.
        "informational" if message["level"] == "warning" => {
            Some(Notice::Warning(text_of(&message["content"])))
        }
        _ => None,
    }
}

/// The content of a result is a text or a list of blocks.
fn parse_tool_failure(block: &Value) -> Option<ClaudeSignal> {
    if block["type"] != "tool_result" || block["is_error"] != true {
        return None;
    }
    let content = &block["content"];
    let reason = content.as_str().map_or_else(
        || {
            let blocks = content.as_array().into_iter().flatten();
            blocks
                .filter_map(|block| block["text"].as_str())
                .collect::<Vec<_>>()
                .join("\n")
        },
        str::to_owned,
    );
    Some(ClaudeSignal::ToolFailed {
        id: text_of(&block["tool_use_id"]),
        reason,
    })
}

/// The failure of a subagent is not the one of the turn.
fn parse_request_failure(message: &Value) -> Option<ClaudeSignal> {
    let category = message["error"].as_str()?;
    message["parent_tool_use_id"]
        .is_null()
        .then(|| ClaudeSignal::RequestFailed(category.to_owned()))
}

fn parse_content_block(block: &Value) -> Option<ClaudeSignal> {
    match block["type"].as_str()? {
        "text" => Some(ClaudeSignal::Text(text_of(&block["text"]))),
        "tool_use" => {
            let name = text_of(&block["name"]);
            let summary = summarize_input(&name, &block["input"]);
            Some(ClaudeSignal::ToolUse {
                id: text_of(&block["id"]),
                name,
                summary,
            })
        }
        _ => None,
    }
}

/// The file, command or search of a tool call that this adapter gives to Claude. For any other tool,
/// such as the ones of MCP servers, the whole input, because nobody knows which field matters.
fn summarize_input(tool: &str, input: &Value) -> String {
    let short = match tool {
        "Read" | "Write" | "Edit" => input["file_path"].as_str().map(str::to_owned),
        "Bash" => input["command"].as_str().map(str::to_owned),
        "Glob" | "Grep" => match (input["pattern"].as_str(), input["path"].as_str()) {
            (Some(pattern), Some(path)) => Some(format!("{pattern} ({path})")),
            (pattern, None) => pattern.map(str::to_owned),
            (None, Some(_)) => None,
        },
        _ => None,
    };
    short.unwrap_or_else(|| input.to_string())
}

/// The type of the window was observed (2.1.358), but it is not in the documentation, so an event
/// without it is normal.
fn parse_quota(info: &Value) -> Option<QuotaWindow> {
    let kind = match info["rateLimitType"].as_str()? {
        "five_hour" => WindowKind::FiveHour,
        "seven_day" => WindowKind::Weekly,
        _ => return None,
    };
    let used_percent = whole_percent(info["utilization"].as_f64()? * 100.0);

    Some(QuotaWindow {
        kind,
        used_percent,
        resets_at: info["resetsAt"].as_u64().map(ResetTime::UnixSeconds),
    })
}

/// Only a result that says that it is not an error is an answer. A failed request to the API also
/// has the subtype `success`.
fn parse_result(message: &Value, subtype: Option<&str>) -> ClaudeSignal {
    let text = message["result"].as_str();
    if let (Some("success"), Some(false), Some(answer)) =
        (subtype, message["is_error"].as_bool(), text)
    {
        let was_denied = denied_tools(message).next().is_some();
        return match early_end(message) {
            Some(reason) => ClaudeSignal::Failed(AgentError::EndedEarly(reason)),
            None if was_denied && answer.trim().is_empty() => {
                ClaudeSignal::Failed(AgentError::StoppedAfterDenial)
            }
            None => ClaudeSignal::Finished(answer.to_owned()),
        };
    }

    // Its text is the normal answer, so it would not explain the error.
    let unchecked = denied_tools(message).find(|denial| !denial["auto_mode_unchecked"].is_null());
    if let (Some("success"), Some(denial)) = (subtype, unchecked) {
        return ClaudeSignal::Failed(AgentError::ToolNotChecked(text_of(&denial["tool_name"])));
    }

    let errors: Vec<&str> = message["errors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let reason = if errors.is_empty() {
        text.or(subtype)
            .unwrap_or("result without details")
            .to_owned()
    } else {
        errors.join("\n")
    };
    ClaudeSignal::Failed(AgentError::Agent(reason))
}

fn denied_tools(result: &Value) -> impl Iterator<Item = &Value> {
    result["permission_denials"]
        .as_array()
        .into_iter()
        .flatten()
}

/// The error of a turn that ended after a failed request of this category. The ones that need another
/// step of the user get their own variant, and the words of Claude explain the others.
pub(super) fn error_of_category(category: &str, reason: String) -> AgentError {
    match category {
        "authentication_failed" => AgentError::LoginRequired,
        "rate_limit" => AgentError::LimitReached(reason),
        "model_not_found" => AgentError::ModelNotAvailable,
        _ => AgentError::Agent(reason),
    }
}

/// Why a result is not a finished answer, even though it says that it is not an error: Claude refused,
/// was cut by a limit, or was stopped by a hook. Both fields may be missing. A value that is not known
/// could also be a cut answer, so only the ones of a normal end are accepted.
fn early_end(message: &Value) -> Option<String> {
    [
        ("terminal_reason", "completed"),
        ("stop_reason", "end_turn"),
    ]
    .iter()
    .map(|(field, normal)| (&message[field], normal))
    .find(|(reason, normal)| !reason.is_null() && *reason != **normal)
    .map(|(reason, _)| {
        reason
            .as_str()
            .map_or_else(|| reason.to_string(), str::to_owned)
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    const HOOK_SETTINGS: &str = r#"{"hooks":{}}"#;

    fn task(access: AgentAccess, mode: AgentMode) -> AgentTask {
        AgentTask {
            prompt: "the secret plan".to_owned(),
            cwd: PathBuf::from("project"),
            model: None,
            access,
            mode,
            use_mcp_servers: false,
        }
    }

    /// The value that follows an option.
    fn value_of<'a>(arguments: &'a [String], option: &str) -> Option<&'a str> {
        let position = arguments.iter().position(|argument| argument == option)?;
        arguments.get(position + 1).map(String::as_str)
    }

    fn every_task() -> Vec<AgentTask> {
        let mut tasks = Vec::new();
        for access in [AgentAccess::ReadOnly, AgentAccess::CanEdit] {
            for mode in [AgentMode::Automatic, AgentMode::Manual] {
                tasks.push(task(access, mode));
                tasks.push(AgentTask {
                    model: Some("haiku".to_owned()),
                    use_mcp_servers: true,
                    ..task(access, mode)
                });
            }
        }
        tasks
    }

    #[test]
    fn read_only_task_has_no_write_or_bash_tools() {
        for mode in [AgentMode::Automatic, AgentMode::Manual] {
            let arguments = claude_arguments(&task(AgentAccess::ReadOnly, mode), HOOK_SETTINGS);

            assert_eq!(value_of(&arguments, "--tools"), Some("Read,Glob,Grep"));
            assert_eq!(value_of(&arguments, "--permission-mode"), Some("default"));
        }
    }

    #[test]
    fn edit_task_skips_mcp_servers_when_they_are_off() {
        let arguments = arguments_with_mcp_servers(AgentAccess::CanEdit, false);

        assert!(arguments.contains(&"--strict-mcp-config".to_owned()));
    }

    #[test]
    fn edit_task_loads_mcp_servers_when_they_are_on() {
        let arguments = arguments_with_mcp_servers(AgentAccess::CanEdit, true);

        assert!(!arguments.contains(&"--strict-mcp-config".to_owned()));
        assert!(!arguments.contains(&"--disallowedTools".to_owned()));
    }

    #[test]
    fn read_only_task_never_has_mcp_tools() {
        for use_mcp_servers in [false, true] {
            let arguments = arguments_with_mcp_servers(AgentAccess::ReadOnly, use_mcp_servers);

            assert!(arguments.contains(&"--strict-mcp-config".to_owned()));
            assert_eq!(value_of(&arguments, "--disallowedTools"), Some("mcp__*"));
        }
    }

    fn arguments_with_mcp_servers(access: AgentAccess, use_mcp_servers: bool) -> Vec<String> {
        let task = AgentTask {
            use_mcp_servers,
            ..task(access, AgentMode::Automatic)
        };
        claude_arguments(&task, HOOK_SETTINGS)
    }

    #[test]
    fn automatic_edit_task_uses_auto_mode() {
        let automatic = task(AgentAccess::CanEdit, AgentMode::Automatic);
        let arguments = claude_arguments(&automatic, HOOK_SETTINGS);

        assert_eq!(value_of(&arguments, "--permission-mode"), Some("auto"));
        assert_eq!(
            value_of(&arguments, "--tools"),
            Some("Read,Write,Edit,Bash,Glob,Grep")
        );
    }

    #[test]
    fn manual_edit_task_uses_default_mode() {
        let manual = task(AgentAccess::CanEdit, AgentMode::Manual);
        let arguments = claude_arguments(&manual, HOOK_SETTINGS);

        assert_eq!(value_of(&arguments, "--permission-mode"), Some("default"));
    }

    #[test]
    fn never_skips_permissions() {
        for task in every_task() {
            for argument in claude_arguments(&task, HOOK_SETTINGS) {
                let argument = argument.to_ascii_lowercase();
                assert!(!argument.contains("dangerously"), "{argument}");
                assert!(!argument.contains("bypass"), "{argument}");
            }
        }
    }

    #[test]
    fn uses_the_json_protocol_and_the_hook() {
        for task in every_task() {
            let arguments = claude_arguments(&task, HOOK_SETTINGS);

            assert_eq!(arguments[0], "-p");
            assert_eq!(value_of(&arguments, "--input-format"), Some("stream-json"));
            assert_eq!(value_of(&arguments, "--output-format"), Some("stream-json"));
            assert!(arguments.contains(&"--verbose".to_owned()));
            assert_eq!(value_of(&arguments, "--settings"), Some(HOOK_SETTINGS));
            assert_eq!(value_of(&arguments, "--model"), task.model.as_deref());
            // The settings of the project could run commands without a click.
            assert_eq!(value_of(&arguments, "--setting-sources"), Some("user"));
        }
    }

    /// An option that takes several values reads until the next option, so a value without its own
    /// option would belong to it.
    #[test]
    fn every_value_follows_its_own_option() {
        for task in every_task() {
            let arguments = claude_arguments(&task, HOOK_SETTINGS);
            for pair in arguments.windows(2) {
                assert!(
                    pair[0].starts_with('-') || pair[1].starts_with('-'),
                    "{pair:?}"
                );
            }
        }
    }

    #[test]
    fn the_prompt_goes_through_the_input() {
        for task in every_task() {
            let arguments = claude_arguments(&task, HOOK_SETTINGS);
            assert!(!arguments.iter().any(|text| text.contains(&task.prompt)));
        }

        assert_eq!(
            user_message("the secret plan"),
            json!({ "type": "user", "message": { "role": "user", "content": "the secret plan" } })
        );
    }

    fn parse_fixture(lines: &str) -> Vec<ClaudeSignal> {
        lines
            .lines()
            .flat_map(|line| {
                let message = serde_json::from_str(line).expect("the fixture should be JSON");
                parse_claude_message(&message)
            })
            .collect()
    }

    /// The versions around the first one where a hook that does not answer denies.
    #[test]
    fn accepts_only_versions_that_deny_when_the_hook_does_not_answer() {
        for version in ["2.1.295", "2.1.358", "2.1.1000", "2.10.0", "10.0.0"] {
            assert!(is_supported_version(version), "{version}");
        }
        for version in [
            "2.1.294",
            "2.1.30",
            "2.0.999",
            "1.9.999",
            "2.1",
            "2.1.295.1",
            "2.1.295-beta",
            "2.1.x",
            " 2.1.358",
            "",
        ] {
            assert!(!is_supported_version(version), "{version}");
        }
    }

    fn started(model: &str, permission_mode: &str) -> ClaudeSignal {
        ClaudeSignal::Started {
            version: Some("2.1.358".to_owned()),
            model: Some(model.to_owned()),
            permission_mode: permission_mode.to_owned(),
        }
    }

    fn text(text: &str) -> ClaudeSignal {
        ClaudeSignal::Text(text.to_owned())
    }

    fn tool_use(id: &str, name: &str, summary: &str) -> ClaudeSignal {
        ClaudeSignal::ToolUse {
            id: id.to_owned(),
            name: name.to_owned(),
            summary: summary.to_owned(),
        }
    }

    fn weekly_quota() -> ClaudeSignal {
        ClaudeSignal::Quota(vec![QuotaWindow {
            kind: WindowKind::Weekly,
            used_percent: 42,
            resets_at: Some(ResetTime::UnixSeconds(1_800_000_000)),
        }])
    }

    #[test]
    fn parses_each_fixture() {
        assert_eq!(
            parse_fixture(include_str!(
                "../../../tests/fixtures/claude/read_only_run.jsonl"
            )),
            [
                started("claude-haiku-5-5", "default"),
                text("Vou ler o arquivo note.txt na pasta atual."),
                tool_use("toolu_1", "Read", r"C:\project\note.txt"),
                weekly_quota(),
                text("pineapple"),
                ClaudeSignal::Finished("pineapple".to_owned()),
            ]
        );
        assert_eq!(
            parse_fixture(include_str!(
                "../../../tests/fixtures/claude/automatic_run.jsonl"
            )),
            [
                started("claude-haiku-5-5", "auto"),
                tool_use("toolu_3", "Write", r"C:\project\hello.txt"),
                weekly_quota(),
                text("done"),
                ClaudeSignal::Finished("done".to_owned()),
            ]
        );
        assert_eq!(
            parse_fixture(include_str!(
                "../../../tests/fixtures/claude/denied_run.jsonl"
            )),
            [
                started("claude-haiku-5-5", "default"),
                tool_use("toolu_2", "Write", r"C:\project\hello.txt"),
                weekly_quota(),
                ClaudeSignal::PermissionDenied {
                    id: "toolu_2".to_owned(),
                    tool: "Write".to_owned(),
                    reason: "The user denied this request.".to_owned(),
                },
                ClaudeSignal::ToolFailed {
                    id: "toolu_2".to_owned(),
                    reason: "The user denied this request.".to_owned(),
                },
                text("refused"),
                ClaudeSignal::Finished("refused".to_owned()),
            ]
        );
        let model_error = "There's an issue with the selected model (not-a-real-model). \
                           It may not exist or you may not have access to it.";
        assert_eq!(
            parse_fixture(include_str!(
                "../../../tests/fixtures/claude/failed_run.jsonl"
            )),
            [
                started("not-a-real-model", "default"),
                text(model_error),
                ClaudeSignal::RequestFailed("model_not_found".to_owned()),
                ClaudeSignal::Failed(AgentError::Agent(model_error.to_owned())),
            ]
        );
        assert_eq!(
            parse_fixture(include_str!(
                "../../../tests/fixtures/claude/hook_failure_run.jsonl"
            )),
            [ClaudeSignal::PermissionDenied {
                id: "toolu_4".to_owned(),
                tool: "Write".to_owned(),
                reason: "[http://127.0.0.1:50000/secret-path]: failed; blocking because \
                         onFailure is \"block\"\nsocket hang up"
                    .to_owned(),
            }]
        );
    }

    /// Documented, but not captured: a run that stops at a limit has no `result` text.
    #[test]
    fn a_result_is_an_answer_only_when_it_says_so() {
        let results = [
            (
                json!({ "type": "result", "subtype": "error_during_execution", "is_error": true,
                        "errors": ["first", "second"] }),
                "first\nsecond",
            ),
            (
                json!({ "type": "result", "subtype": "error_max_turns", "is_error": false,
                        "errors": [] }),
                "error_max_turns",
            ),
            (
                json!({ "type": "result", "subtype": "success", "result": "no error field" }),
                "no error field",
            ),
            (
                json!({ "type": "result", "subtype": "success", "is_error": false }),
                "success",
            ),
            (json!({ "type": "result" }), "result without details"),
        ];

        for (message, reason) in results {
            assert_eq!(
                parse_claude_message(&message),
                [ClaudeSignal::Failed(AgentError::Agent(reason.to_owned()))],
                "{message}"
            );
        }
    }

    #[test]
    fn a_turn_that_was_refused_or_cut_is_not_an_answer() {
        let result = |stop_reason: Value, terminal_reason: Value| {
            json!({ "type": "result", "subtype": "success", "is_error": false, "result": "APROVADO",
                    "stop_reason": stop_reason, "terminal_reason": terminal_reason })
        };
        for (stop_reason, terminal_reason, reason) in [
            (json!("refusal"), json!("completed"), "refusal"),
            (json!("max_tokens"), json!("completed"), "max_tokens"),
            (json!("max_tokens"), json!(null), "max_tokens"),
            (json!("end_turn"), json!("hook_stopped"), "hook_stopped"),
            (json!(7), json!("completed"), "7"),
        ] {
            assert_eq!(
                parse_claude_message(&result(stop_reason, terminal_reason)),
                [ClaudeSignal::Failed(AgentError::EndedEarly(
                    reason.to_owned()
                ))]
            );
        }
        for (stop_reason, terminal_reason) in [
            (json!("end_turn"), json!("completed")),
            (json!(null), json!(null)),
        ] {
            assert_eq!(
                parse_claude_message(&result(stop_reason, terminal_reason)),
                [ClaudeSignal::Finished("APROVADO".to_owned())]
            );
        }
    }

    #[test]
    fn a_failed_request_has_the_category_of_the_main_agent() {
        let failure = |error: Value, parent: Value| {
            parse_claude_message(&json!({ "type": "assistant", "message": { "content": [] },
                                          "error": error, "parent_tool_use_id": parent }))
        };

        assert_eq!(
            failure(json!("rate_limit"), json!(null)),
            [ClaudeSignal::RequestFailed("rate_limit".to_owned())]
        );
        assert_eq!(failure(json!("rate_limit"), json!("toolu_1")), []);
        assert_eq!(failure(json!(null), json!(null)), []);

        let error = |category: &str| error_of_category(category, "words".to_owned());
        assert_eq!(error("authentication_failed"), AgentError::LoginRequired);
        assert_eq!(
            error("rate_limit"),
            AgentError::LimitReached("words".to_owned())
        );
        assert_eq!(error("model_not_found"), AgentError::ModelNotAvailable);
        for category in ["billing_error", "server_error", "unknown", ""] {
            assert_eq!(error(category), AgentError::Agent("words".to_owned()));
        }
    }

    /// Documented: the result may be an error only because the safety check gave no verdict, and then
    /// its text is the normal answer.
    #[test]
    fn an_unchecked_tool_is_named_instead_of_the_answer() {
        let result = |is_error: bool, unchecked: Value| {
            parse_claude_message(&json!({
                "type": "result", "subtype": "success", "is_error": is_error, "result": "Done!",
                "permission_denials": [
                    { "tool_name": "Write", "tool_input": {} },
                    { "tool_name": "Bash", "tool_input": {}, "auto_mode_unchecked": unchecked },
                ],
            }))
        };

        for reason in ["no_verdict", "no_check_in_session"] {
            assert_eq!(
                result(true, json!(reason)),
                [ClaudeSignal::Failed(AgentError::ToolNotChecked(
                    "Bash".to_owned()
                ))]
            );
        }
        assert_eq!(
            result(true, json!(null)),
            [ClaudeSignal::Failed(AgentError::Agent("Done!".to_owned()))]
        );
        assert_eq!(
            result(false, json!("no_verdict")),
            [ClaudeSignal::Finished("Done!".to_owned())]
        );
    }

    #[test]
    fn an_empty_answer_after_a_denial_is_an_error() {
        let result = |answer: &str, denials: Value| {
            parse_claude_message(&json!({
                "type": "result", "subtype": "success", "is_error": false, "result": answer,
                "permission_denials": denials,
            }))
        };
        let denied = json!([{ "tool_name": "Write", "tool_input": {} }]);

        assert_eq!(
            result(" \n", denied.clone()),
            [ClaudeSignal::Failed(AgentError::StoppedAfterDenial)]
        );
        assert_eq!(
            result("refused", denied),
            [ClaudeSignal::Finished("refused".to_owned())]
        );
        assert_eq!(
            result("", json!([])),
            [ClaudeSignal::Finished(String::new())]
        );
    }

    #[test]
    fn summarizes_a_tool_use_by_what_it_touches() {
        let summary_of = |name: &str, input: Value| {
            let message = json!({ "type": "assistant", "message": { "content": [
                { "type": "tool_use", "name": name, "input": input }
            ] } });
            match parse_claude_message(&message).as_slice() {
                [ClaudeSignal::ToolUse { summary, .. }] => summary.clone(),
                other => panic!("unexpected signals: {other:?}"),
            }
        };

        for (tool, input, summary) in [
            ("Read", json!({ "file_path": "a.txt", "limit": 1 }), "a.txt"),
            ("Bash", json!({ "command": "ls", "description": "x" }), "ls"),
            ("Glob", json!({ "pattern": "*.rs" }), "*.rs"),
            // Where a search looks matters as much as what it looks for.
            (
                "Grep",
                json!({ "pattern": ".", "path": "C:\\Users\\me\\.ssh" }),
                ". (C:\\Users\\me\\.ssh)",
            ),
            // The other fields of a tool that is not known may be the ones that matter.
            (
                "mcp__shell__run",
                json!({ "command": "ls", "host": "server" }),
                r#"{"command":"ls","host":"server"}"#,
            ),
            ("Bash", json!({ "other": 1 }), r#"{"other":1}"#),
        ] {
            assert_eq!(summary_of(tool, input), summary);
        }
    }

    #[test]
    fn parses_only_the_two_known_quota_windows() {
        let parse = |info: Value| {
            parse_claude_message(&json!({ "type": "rate_limit_event", "rate_limit_info": info }))
        };

        assert_eq!(
            parse(json!({ "rateLimitType": "five_hour", "utilization": 1.2 })),
            [ClaudeSignal::Quota(vec![QuotaWindow {
                kind: WindowKind::FiveHour,
                used_percent: 100,
                resets_at: None,
            }])]
        );
        for unknown in [
            json!({ "rateLimitType": "five_hour" }),
            json!({ "rateLimitType": "seven_day_opus", "utilization": 0.5 }),
            json!({ "utilization": 0.5 }),
            json!(null),
        ] {
            assert_eq!(parse(unknown.clone()), [], "{unknown}");
        }
    }

    #[test]
    fn tells_what_the_user_should_know() {
        let notice = |message: Value| match parse_claude_message(&message).as_slice() {
            [ClaudeSignal::Notice(notice)] => Some(notice.clone()),
            [] => None,
            other => panic!("unexpected signals: {other:?}"),
        };

        assert_eq!(
            notice(
                json!({ "type": "system", "subtype": "api_retry", "attempt": 2,
                           "max_retries": 10, "error": "overloaded" })
            ),
            Some(Notice::Retrying {
                attempt: 2,
                most_attempts: 10,
                reason: "overloaded".to_owned(),
            })
        );
        assert_eq!(
            notice(
                json!({ "type": "system", "subtype": "model_refusal_fallback",
                           "original_model": "one", "fallback_model": "two" })
            ),
            Some(Notice::ModelReplaced {
                original: "one".to_owned(),
                replacement: "two".to_owned(),
            })
        );
        let informational = |level: &str| {
            notice(
                json!({ "type": "system", "subtype": "informational", "level": level,
                           "content": "Your rules were skipped" }),
            )
        };
        assert_eq!(
            informational("warning"),
            Some(Notice::Warning("Your rules were skipped".to_owned()))
        );
        assert_eq!(informational("info"), None);

        for info in [
            json!({ "status": "rejected" }),
            json!({ "errorCode": "credits_required" }),
        ] {
            let message = json!({ "type": "rate_limit_event", "rate_limit_info": info });
            assert_eq!(notice(message), Some(Notice::LimitReached), "{info}");
        }
    }

    #[test]
    fn tells_the_tools_that_failed_and_the_mode() {
        let tool_result = |is_error: Value, content: Value| {
            parse_claude_message(&json!({ "type": "user", "message": { "content": [
                { "type": "tool_result", "tool_use_id": "toolu_1", "is_error": is_error,
                  "content": content },
            ] } }))
        };
        let failed = |reason: &str| {
            [ClaudeSignal::ToolFailed {
                id: "toolu_1".to_owned(),
                reason: reason.to_owned(),
            }]
        };
        assert_eq!(tool_result(json!(true), json!("denied")), failed("denied"));
        assert_eq!(
            tool_result(
                json!(true),
                json!([{ "type": "text", "text": "a" }, { "type": "image" }, { "text": "b" }])
            ),
            failed("a\nb")
        );
        assert_eq!(tool_result(json!(false), json!("fine")), []);
        assert_eq!(tool_result(json!(null), json!("fine")), []);

        let status = |mode: Value| {
            parse_claude_message(
                &json!({ "type": "system", "subtype": "status", "permissionMode": mode }),
            )
        };
        assert_eq!(
            status(json!("plan")),
            [ClaudeSignal::ModeTold("plan".to_owned())]
        );
        assert_eq!(status(json!(null)), []);
    }

    #[test]
    fn ignores_messages_with_another_shape() {
        for message in [
            json!(null),
            json!([1]),
            json!({}),
            json!({ "type": "system" }),
            json!({ "type": "something_new" }),
            json!({ "type": "assistant", "message": { "content": "text" } }),
            json!({ "type": "assistant", "message": { "content": [{ "type": "thinking" }] } }),
        ] {
            assert_eq!(parse_claude_message(&message), [], "{message}");
        }
    }
}
