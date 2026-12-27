//! The messages that `codex app-server` exchanges with us, one JSON object in each line.
//!
//! Every name here comes from version 0.180.0, tag `rust-v0.180.0`:
//! <https://github.com/openai/codex/tree/rust-v0.180.0/codex-rs/app-server-protocol>, and from
//! <https://learn.chatgpt.com/docs/app-server>. Nobody saw the real program answer yet.

use serde_json::{Map, Value, json};

use crate::agents::{AgentAccess, AgentError, AgentMode, AgentTask, Decision, Notice};

/// The version that the adapter was written for, and the first one that it accepts.
pub const MINIMUM_VERSION: &str = "0.180.0";

/// The name that this program gives to itself. Codex repeats it before its version.
const CLIENT_NAME: &str = "botbullpen";

const READ_ONLY_SANDBOX: &str = "read-only";
const WRITE_SANDBOX: &str = "workspace-write";
const ASK_POLICY: &str = "on-request";
const NEVER_ASK_POLICY: &str = "never";
const USER_REVIEWER: &str = "user";
/// Another AI of Codex looks at what would leave the sandbox.
pub(super) const AUTOMATIC_REVIEWER: &str = "auto_review";

const METHOD_NOT_FOUND: i64 = -32601;

/// Pieces of what comes whole later, so nothing is lost without them.
const NOT_NEEDED: [&str; 7] = [
    "item/agentMessage/delta",
    "item/plan/delta",
    "item/reasoning/summaryTextDelta",
    "item/reasoning/summaryPartAdded",
    "item/reasoning/textDelta",
    "turn/diff/updated",
    "thread/tokenUsage/updated",
];

/// What the user does not see in a request. Each name has the reason why he could not allow something without
/// knowing it. Any other field is shown, also one that is not known here.
const NOT_SHOWN: [&str; 11] = [
    // Denied when it is another conversation.
    "threadId",
    // A conversation has only one turn here.
    "turnId",
    // The changes of the item are shown, and a command comes in the request itself.
    "itemId",
    // It tells apart the requests of one item, and the answer goes by the id of the message.
    "approvalId",
    "startedAtMs",
    // Denied when it is not this computer.
    "environmentId",
    // Denied when it is not a new command.
    "kind",
    // How Codex reads the command that is shown.
    "commandActions",
    // What other decisions would add to the rules. `accept` adds nothing.
    "proposedExecpolicyAmendment",
    "proposedNetworkPolicyAmendments",
    // Denied when `accept` is not among them.
    "availableDecisions",
];

/// The name that Codex gives to the computer where it runs.
const LOCAL_ENVIRONMENT: &str = "local";

/// How the messages of Codex start.
pub(super) const MESSAGE_STARTS: &[&str] = &[r#"{"id""#, r#"{"method""#];

/// Subagents are off because nobody follows their conversations here, and the rest because it asks for more than a
/// command, or works outside of the sandbox.
///
/// In 0.180.0, `computer_use` and `browser_use` turn nothing off: Codex only lists them. The use of the computer and of
/// the browser comes from plugins, so what stops it is `features.plugins=false`, in [`OFF_WITHOUT_CONNECTORS`]. With the
/// connectors on, both may exist. The two lines stay in case another version obeys them.
const ALWAYS_OFF: [&str; 8] = [
    "features.multi_agent=false",
    "features.multi_agent_v2=false",
    "features.tool_suggest=false",
    "features.skill_mcp_dependency_install=false",
    "features.exec_permission_approvals=false",
    "features.request_permissions_tool=false",
    "features.computer_use=false",
    "features.browser_use=false",
];
const OFF_WITHOUT_CONNECTORS: [&str; 3] = [
    "features.apps=false",
    "features.plugins=false",
    "features.remote_plugin=false",
];
/// The hooks are commands of the user, and Codex runs them outside of the sandbox.
const OFF_WHEN_READ_ONLY: [&str; 1] = ["features.hooks=false"];
/// The old kind of hook: a program that runs at the end of the turn. It is not a feature.
const NO_NOTIFY_PROGRAM: &str = "notify=[]";
/// With only the two features off, the model chooses whether there are subagents, and most of them choose to have. This
/// one wins over the model while `multi_agent_v2` is off. It is not a feature.
const NO_SUBAGENTS: &str = "agents.enabled=false";

/// What one message of Codex means for the run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum CodexMessage {
    /// The answer to one of our requests.
    Response {
        id: Value,
        result: Result<Value, AgentError>,
    },
    ItemStarted(Value),
    ItemCompleted(Value),
    /// The changes of a `fileChange` item are other ones now.
    ChangesReplaced {
        item_id: String,
        changes: Value,
    },
    ApprovalAsked(ApprovalAsked),
    /// Codex no longer waits for the answer to one of its requests.
    RequestEnded {
        id: Value,
    },
    /// A request that this program does not serve.
    Unsupported {
        id: Value,
        method: String,
        /// The conversation, when it is not the one that is followed.
        another_thread: Option<String>,
    },
    /// The automatic reviewer did not approve something, so it did not run.
    RefusedByReviewer {
        item_id: String,
        tool: String,
        reason: String,
    },
    ConnectorStarted,
    /// A sign that Codex has another agent at work.
    SubagentStarted,
    /// News of the conversation with this id, which is not the one that is followed.
    OfAnotherConversation(String),
    /// The conversation has these rules now, in the shape of the answer to `thread/start`.
    RulesTold(Value),
    Notice(Notice),
    TurnCompleted(Value),
    /// Only a sign that Codex still works.
    Other,
}

/// A command or a change of files that waits for a decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ApprovalAsked {
    pub(super) id: Value,
    pub(super) kind: ApprovalKind,
    pub(super) params: Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ApprovalKind {
    Command,
    FileChange,
}

/// The permissions of one conversation. The answer of Codex has to repeat them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ThreadRules {
    sandbox: &'static str,
    /// The same sandbox, as the answer names it.
    told_sandbox: &'static str,
    policy: &'static str,
    pub(super) reviewer: &'static str,
}

impl ThreadRules {
    pub(super) fn of(access: AgentAccess, mode: AgentMode) -> Self {
        match (access, mode) {
            (AgentAccess::ReadOnly, _) => Self {
                policy: NEVER_ASK_POLICY,
                ..Self::asking_for_everything()
            },
            (AgentAccess::CanEdit, AgentMode::Manual) => Self::asking_for_everything(),
            (AgentAccess::CanEdit, AgentMode::Automatic) => Self {
                sandbox: WRITE_SANDBOX,
                told_sandbox: "workspaceWrite",
                policy: ASK_POLICY,
                reviewer: AUTOMATIC_REVIEWER,
            },
        }
    }

    /// The sandbox lets nothing write, so each change becomes a request.
    fn asking_for_everything() -> Self {
        Self {
            sandbox: READ_ONLY_SANDBOX,
            told_sandbox: "readOnly",
            policy: ASK_POLICY,
            reviewer: USER_REVIEWER,
        }
    }

    /// What is not the same in the answer to `thread/start`, if anything.
    pub(super) fn difference_in(&self, thread: &Value) -> Option<&'static str> {
        let sandbox = &thread["sandbox"];
        let environments = thread["thread"]["environments"].as_array();
        if sandbox["type"] != self.told_sandbox {
            Some("another sandbox")
        } else if sandbox["networkAccess"] != false {
            Some("a sandbox with network, or that does not tell it")
        } else if sandbox["writableRoots"]
            .as_array()
            .is_some_and(|roots| !roots.is_empty())
        {
            Some("a sandbox that writes in other folders")
        } else if thread["approvalPolicy"] != self.policy {
            Some("another approval policy")
        } else if thread["approvalsReviewer"] != self.reviewer {
            Some("another reviewer of approvals")
        } else if environments.is_some_and(|all| {
            all.iter()
                .any(|one| one["environmentId"] != LOCAL_ENVIRONMENT)
        }) {
            // A request to change files does not tell its environment.
            Some("an environment that is not this computer")
        } else {
            None
        }
    }
}

/// The features that a process must not have, as the command line turns them off.
pub(super) fn features_off(access: AgentAccess, loads_connectors: bool) -> Vec<&'static str> {
    let mut settings = ALWAYS_OFF.to_vec();
    if !loads_connectors {
        settings.extend(OFF_WITHOUT_CONNECTORS);
    }
    if access == AgentAccess::ReadOnly {
        settings.extend(OFF_WHEN_READ_ONLY);
    }
    settings
}

/// The command line. `-c` changes the settings only of this process.
///
/// `prefer_mxc` uses the sandbox of Windows itself, when it has one, and does not change the system.
pub(super) fn arguments(access: AgentAccess, features_off: &[&str]) -> Vec<String> {
    let is_read_only = access == AgentAccess::ReadOnly;
    ["features.prefer_mxc=true", NO_SUBAGENTS]
        .iter()
        .chain(features_off)
        .chain(is_read_only.then_some(&NO_NOTIFY_PROGRAM))
        .flat_map(|setting| ["-c", setting])
        .chain(["app-server"])
        .map(str::to_owned)
        .collect()
}

/// The parameters of `experimentalFeature/list`, for only these features. Without them, a newer version could give the
/// list in pages.
pub(super) fn feature_list_params(features_off: &[&str]) -> Value {
    let names: Vec<&str> = features_off
        .iter()
        .map(|setting| feature_name(setting))
        .collect();
    json!({ "names": names })
}

/// The first of these features that the answer to `experimentalFeature/list` does not say that is off.
///
/// Codex ignores a feature that it does not know, with only a line in its log, and who manages the computer may keep one
/// on. So what was asked in the command line proves nothing.
pub(super) fn feature_not_off(
    features_off: &[&'static str],
    listed: &Value,
) -> Option<&'static str> {
    let listed = listed["data"].as_array().map_or(&[][..], Vec::as_slice);
    features_off.iter().copied().find(|setting| {
        !listed
            .iter()
            .any(|feature| feature["name"] == feature_name(setting) && feature["enabled"] == false)
    })
}

/// What is not off in the answer to `config/read`, for the options that are not features.
///
/// It has the settings in use. The ones of who manages the computer win over the command line.
pub(super) fn setting_not_off(access: AgentAccess, settings: &Value) -> Option<&'static str> {
    let settings = &settings["config"];
    if settings["agents"]["enabled"] != false {
        Some(NO_SUBAGENTS)
    } else if access == AgentAccess::ReadOnly && settings["notify"] != json!([]) {
        Some(NO_NOTIFY_PROGRAM)
    } else {
        None
    }
}

/// `multi_agent` in `features.multi_agent=false`.
fn feature_name(setting: &str) -> &str {
    setting
        .trim_start_matches("features.")
        .trim_end_matches("=false")
}

/// `experimentalApi` only makes Codex tell more. Without it, Codex takes `additionalPermissions` away from a request and
/// does not tell.
pub(super) fn initialize_params() -> Value {
    json!({
        "clientInfo": {
            "name": CLIENT_NAME,
            "title": "BotBullpen",
            "version": env!("CARGO_PKG_VERSION"),
        },
        "capabilities": {
            "experimentalApi": true,
            "optOutNotificationMethods": NOT_NEEDED,
        },
    })
}

/// The version in `botbullpen/0.180.0 (Windows 11 ...)`, which is what Codex answers to `initialize`.
pub(super) fn version_of(initialized: &Value) -> Option<&str> {
    initialized["userAgent"]
        .as_str()?
        .split_once('/')?
        .1
        .split_whitespace()
        .next()
}

/// The parameters of `thread/start`, with the connectors that must not start.
///
/// The folder is not among them: with it, Codex writes in the settings of the user that the project is
/// trusted, and then loads the settings and the hooks of the project. Without it, the folder is the one where
/// the process started.
pub(super) fn thread_params(task: &AgentTask, rules: ThreadRules, unwanted: &[String]) -> Value {
    let unwanted: Map<String, Value> = unwanted
        .iter()
        .map(|name| (name.clone(), json!({ "enabled": false })))
        .collect();
    let mut params = json!({
        "ephemeral": true,
        "sandbox": rules.sandbox,
        "approvalPolicy": rules.policy,
        "approvalsReviewer": rules.reviewer,
        "config": {
            "sandbox_workspace_write": { "network_access": false, "writable_roots": [] },
        },
    });
    if !unwanted.is_empty() {
        params["config"]["mcp_servers"] = Value::Object(unwanted);
    }
    if let Some(model) = &task.model {
        params["model"] = json!(model);
    }
    params
}

/// The names of the connectors in the answer to `config/read`. The rest of it is not read.
pub(super) fn connector_names(settings: &Value) -> Vec<String> {
    settings["config"]["mcp_servers"]
        .as_object()
        .into_iter()
        .flat_map(Map::keys)
        .cloned()
        .collect()
}

/// `params` is null for a method without parameters.
pub(super) fn request(id: u64, method: &str, params: &Value) -> Value {
    let mut request = json!({ "id": id, "method": method });
    if !params.is_null() {
        request["params"] = params.clone();
    }
    request
}

/// It allows only that one request: `accept`, and never `acceptForSession` or a change of the rules.
pub(super) fn decision_response(id: &Value, decision: Decision) -> Value {
    let decision = match decision {
        Decision::Allow => "accept",
        Decision::Deny => "decline",
    };
    json!({ "id": id, "result": { "decision": decision } })
}

/// Codex takes an error as a denial, whatever the request is.
pub(super) fn refusal_response(id: &Value) -> Value {
    json!({
        "id": id,
        "error": { "code": METHOD_NOT_FOUND, "message": "Not supported by this client" },
    })
}

/// Translates one message. What does not matter for the run gives nothing. A request always gives something, because
/// Codex waits for its answer.
pub(super) fn parse_codex_message(message: &Value, thread_id: &str) -> Option<CodexMessage> {
    let params = &message["params"];
    let of_another_thread = params["threadId"]
        .as_str()
        .or_else(|| params["thread"]["id"].as_str())
        .filter(|told| *told != thread_id);
    match (message["method"].as_str(), message.get("id")) {
        (None, Some(id)) => Some(CodexMessage::Response {
            id: id.clone(),
            result: parse_result(message),
        }),
        (None, None) => None,
        (Some(method), Some(id)) => {
            let kind = match method {
                "item/commandExecution/requestApproval" => ApprovalKind::Command,
                "item/fileChange/requestApproval" => ApprovalKind::FileChange,
                _ => {
                    return Some(CodexMessage::Unsupported {
                        id: id.clone(),
                        method: method.to_owned(),
                        another_thread: of_another_thread.map(str::to_owned),
                    });
                }
            };
            Some(CodexMessage::ApprovalAsked(ApprovalAsked {
                id: id.clone(),
                kind,
                params: params.clone(),
            }))
        }
        (Some(method), None) => match of_another_thread {
            Some(id) => Some(CodexMessage::OfAnotherConversation(id.to_owned())),
            None => parse_notification(method, params),
        },
    }
}

fn parse_notification(method: &str, params: &Value) -> Option<CodexMessage> {
    match method {
        "item/started" | "item/completed" if is_about_a_subagent(&params["item"]) => {
            Some(CodexMessage::SubagentStarted)
        }
        "item/started" => Some(CodexMessage::ItemStarted(params["item"].clone())),
        "item/completed" => Some(CodexMessage::ItemCompleted(params["item"].clone())),
        "item/fileChange/patchUpdated" => Some(CodexMessage::ChangesReplaced {
            item_id: text_of(&params["itemId"]),
            changes: params["changes"].clone(),
        }),
        "item/autoApprovalReview/completed" => parse_review(params),
        "serverRequest/resolved" => Some(CodexMessage::RequestEnded {
            id: params["requestId"].clone(),
        }),
        "thread/settings/updated" => {
            let settings = &params["threadSettings"];
            Some(CodexMessage::RulesTold(json!({
                "sandbox": settings["sandboxPolicy"],
                "approvalPolicy": settings["approvalPolicy"],
                "approvalsReviewer": settings["approvalsReviewer"],
                "thread": { "environments": settings["environments"] },
            })))
        }
        "turn/completed" => Some(CodexMessage::TurnCompleted(params["turn"].clone())),
        // Without `willRetry`, the end of the turn tells the same error.
        "error" if params["willRetry"] == true => Some(warning(&params["error"]["message"])),
        "warning" | "guardianWarning" => Some(warning(&params["message"])),
        "configWarning" => Some(warning(&params["summary"])),
        "model/rerouted" => Some(CodexMessage::Notice(Notice::ModelReplaced {
            original: text_of(&params["fromModel"]),
            replacement: text_of(&params["toModel"]),
        })),
        "mcpServer/startupStatus/updated"
            if params["status"] == "starting" || params["status"] == "ready" =>
        {
            Some(CodexMessage::ConnectorStarted)
        }
        _ => None,
    }
}

fn is_about_a_subagent(item: &Value) -> bool {
    item["type"] == "subAgentActivity" || item["type"] == "collabAgentToolCall"
}

fn warning(text: &Value) -> CodexMessage {
    CodexMessage::Notice(Notice::Warning(text_of(text)))
}

/// This notification may change without notice, says its documentation. What Codex does not run is not affected.
fn parse_review(params: &Value) -> Option<CodexMessage> {
    let status = params["review"]["status"].as_str().unwrap_or_default();
    if status == "approved" {
        return None;
    }
    let reason = params["review"]["rationale"].as_str().unwrap_or(status);
    Some(CodexMessage::RefusedByReviewer {
        item_id: text_of(&params["targetItemId"]),
        tool: text_of(&params["action"]["type"]),
        reason: reason.to_owned(),
    })
}

pub(super) fn parse_result(message: &Value) -> Result<Value, AgentError> {
    let error = &message["error"];
    if !error.is_null() {
        let reason = error["message"].as_str().unwrap_or("error without details");
        return Err(AgentError::Agent(match error["code"].as_i64() {
            Some(code) => format!("{reason} ({code})"),
            None => reason.to_owned(),
        }));
    }
    message
        .get("result")
        .cloned()
        .ok_or_else(|| AgentError::Protocol("a response without a result".to_owned()))
}

/// The error of a turn that failed.
pub(super) fn turn_error(error: &Value) -> AgentError {
    let message = error["message"].as_str().unwrap_or("error without details");
    match error_kind(error) {
        "usageLimitExceeded"
        | "rateLimitExceeded"
        | "sessionBudgetExceeded"
        | "apiKeySpendLimitExceeded"
        | "projectSpendLimitExceeded"
        | "organizationSpendLimitExceeded"
        | "gatewaySpendLimitExceeded" => AgentError::LimitReached(message.to_owned()),
        "unauthorized" => AgentError::LoginRequired,
        "modelNotFound" => AgentError::ModelNotAvailable,
        _ => AgentError::Agent(message.to_owned()),
    }
}

/// A name, or an object with the name as its only field. Empty when Codex does not tell it.
pub(super) fn error_kind(error: &Value) -> &str {
    match &error["codexErrorInfo"] {
        Value::String(kind) => kind,
        Value::Object(fields) => fields.keys().next().map_or("", String::as_str),
        _ => "",
    }
}

/// The name and the summary of the tool that an item uses, or `None` when it uses none. An item that is not
/// known here may be a tool.
pub(super) fn tool_of(item: &Value) -> Option<(String, String)> {
    let kind = item["type"].as_str().unwrap_or("item");
    let summary = match kind {
        "agentMessage" | "userMessage" | "hookPrompt" | "plan" | "reasoning" | "sleep"
        | "functionCallOutput" | "enteredReviewMode" | "exitedReviewMode" | "contextCompaction" => {
            return None;
        }
        "commandExecution" => text_of(&item["command"]),
        "fileChange" => changed_paths(&item["changes"]).join(", "),
        "mcpToolCall" => format!("{}: {}", text_of(&item["server"]), text_of(&item["tool"])),
        "dynamicToolCall" => text_of(&item["tool"]),
        "webSearch" => text_of(&item["query"]),
        "imageView" => text_of(&item["path"]),
        _ => String::new(),
    };
    Some((kind.to_owned(), summary))
}

fn changed_paths(changes: &Value) -> Vec<&str> {
    changes
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|change| change["path"].as_str())
        .collect()
}

/// Why a tool did not work. Both fields may be missing.
pub(super) fn failure_reason(item: &Value) -> String {
    let told = [&item["error"]["message"], &item["aggregatedOutput"]]
        .into_iter()
        .filter_map(Value::as_str)
        .find(|text| !text.trim().is_empty());
    match (told, item["exitCode"].as_i64()) {
        (Some(text), _) => text.to_owned(),
        (None, Some(code)) => format!("exit code {code}"),
        (None, None) => String::new(),
    }
}

/// Why nobody can be asked about a request, if there is a reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NotAskable {
    NotDescribed,
    CannotBeAllowedOnce,
}

/// Whether the user would see everything that the request does, and could allow only that.
///
/// `known_item` is the item that Codex told before: the request of a change of files does not bring the changes.
pub(super) fn check_approval(
    asked: &ApprovalAsked,
    thread_id: &str,
    known_item: Option<&Value>,
) -> Result<(), NotAskable> {
    let params = &asked.params;
    let offers_accept = params["availableDecisions"]
        .as_array()
        .is_none_or(|decisions| decisions.iter().any(|decision| decision == "accept"));
    // One answer about the network goes to every request that waits for the same place, and a root is for the
    // rest of the session.
    let is_for_more_than_one = !params["networkApprovalContext"].is_null()
        || !params["grantRoot"].is_null()
        || !offers_accept;
    if is_for_more_than_one {
        return Err(NotAskable::CannotBeAllowedOnce);
    }
    let is_described = match asked.kind {
        // Any other kind is about a terminal that is already open.
        ApprovalKind::Command => {
            (params["kind"].is_null() || params["kind"] == "command")
                && has_text(&params["command"])
        }
        ApprovalKind::FileChange => known_item.is_some_and(tells_its_changes),
    };
    let place = &params["environmentId"];
    let is_here = place.is_null() || place == LOCAL_ENVIRONMENT;
    // The user would allow the command and also an access that is not in it.
    let has_only_the_command = params["additionalPermissions"].is_null();
    if is_described && is_here && has_only_the_command && params["threadId"] == thread_id {
        Ok(())
    } else {
        Err(NotAskable::NotDescribed)
    }
}

/// Whether what the user saw of an item is still true, when Codex tells the item again.
pub(super) fn does_the_same(known: &Value, told: &Value) -> bool {
    ["type", "command", "cwd", "changes"]
        .iter()
        .all(|field| known[field] == told[field])
}

/// Every change needs its path, its kind and its text, which is empty for an empty file.
fn tells_its_changes(item: &Value) -> bool {
    let changes = item["changes"].as_array();
    item["type"] == "fileChange"
        && changes.is_some_and(|changes| {
            !changes.is_empty()
                && changes.iter().all(|change| {
                    has_text(&change["path"])
                        && change["diff"].is_string()
                        && has_text(&change["kind"]["type"])
                })
        })
}

fn has_text(value: &Value) -> bool {
    value.as_str().is_some_and(|text| !text.trim().is_empty())
}

/// All that the user has to see: the request and, for a change of files, the changes.
pub(super) fn approval_details(asked: &ApprovalAsked, known_item: Option<&Value>) -> Value {
    let mut details: Map<String, Value> = asked
        .params
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(name, value)| !value.is_null() && !NOT_SHOWN.contains(&name.as_str()))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    if asked.kind == ApprovalKind::FileChange
        && let Some(item) = known_item
    {
        details.insert("changes".to_owned(), item["changes"].clone());
    }
    Value::Object(details)
}

pub(super) fn text_of(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    const THREAD: &str = "67e55044-10b1-426f-9247-bb680e5fe0c8";

    /// The answer to `thread/start` is the one of `serialize_client_response`, in the tests of the protocol of
    /// Codex, and the order is the one of its tests of approvals, in `turn_start.rs`. The values are examples, and
    /// each message was checked with the JSON schema of the same version.
    fn manual_run() -> Vec<Value> {
        include_str!("../../../tests/fixtures/codex/manual_run.jsonl")
            .lines()
            .map(|line| serde_json::from_str(line).expect("a message in each line"))
            .collect()
    }

    fn result_of(id: u64) -> Value {
        let message = manual_run()
            .into_iter()
            .find(|message| message["id"] == id && message["result"].is_object());
        message.expect("an answer")["result"].clone()
    }

    fn asked(kind: ApprovalKind) -> ApprovalAsked {
        manual_run()
            .iter()
            .filter_map(|message| parse_codex_message(message, THREAD))
            .find_map(|message| match message {
                CodexMessage::ApprovalAsked(asked) if asked.kind == kind => Some(asked),
                _ => None,
            })
            .expect("a request")
    }

    fn patch() -> Value {
        json!({ "type": "fileChange", "id": "patch-call", "status": "inProgress", "changes": [
            { "path": r"C:\project\README.md", "kind": { "type": "add" }, "diff": "new line\n" },
        ] })
    }

    fn task(access: AgentAccess, mode: AgentMode) -> AgentTask {
        AgentTask {
            prompt: "x".to_owned(),
            cwd: PathBuf::from("x"),
            model: None,
            access,
            mode,
            use_mcp_servers: false,
        }
    }

    #[test]
    fn reads_a_run_with_two_approvals() {
        let kinds: Vec<&str> = manual_run()
            .iter()
            .filter_map(|message| parse_codex_message(message, THREAD))
            .map(|message| match message {
                CodexMessage::Response { result: Ok(_), .. } => "response",
                CodexMessage::ItemStarted(_) => "started",
                CodexMessage::ItemCompleted(_) => "completed",
                CodexMessage::ApprovalAsked(_) => "asked",
                CodexMessage::RequestEnded { .. } => "ended",
                CodexMessage::TurnCompleted(_) => "end",
                other => panic!("{other:?}"),
            })
            .collect();

        assert_eq!(
            kinds,
            [
                "response",
                "response",
                "response",
                "response",
                "response",
                "started",
                "asked",
                "ended",
                "completed",
                "started",
                "asked",
                "ended",
                "completed",
                "completed",
                "end",
            ]
        );
    }

    #[test]
    fn reads_the_version_after_the_name_of_the_client() {
        assert_eq!(version_of(&result_of(1)), Some("0.180.0"));
        assert_eq!(version_of(&json!({ "userAgent": "botbullpen" })), None);
        assert_eq!(version_of(&json!({})), None);
    }

    #[test]
    fn each_kind_of_task_asks_for_its_rules() {
        for (access, mode, sandbox, policy, reviewer) in [
            (
                AgentAccess::ReadOnly,
                AgentMode::Automatic,
                "read-only",
                "never",
                "user",
            ),
            (
                AgentAccess::ReadOnly,
                AgentMode::Manual,
                "read-only",
                "never",
                "user",
            ),
            (
                AgentAccess::CanEdit,
                AgentMode::Manual,
                "read-only",
                "on-request",
                "user",
            ),
            (
                AgentAccess::CanEdit,
                AgentMode::Automatic,
                "workspace-write",
                "on-request",
                "auto_review",
            ),
        ] {
            let task = task(access, mode);
            let params = thread_params(&task, ThreadRules::of(access, mode), &["a.b".to_owned()]);

            assert_eq!(params["sandbox"], sandbox);
            assert_eq!(params["approvalPolicy"], policy);
            assert_eq!(params["approvalsReviewer"], reviewer);
            assert_eq!(
                params["config"]["mcp_servers"],
                json!({ "a.b": { "enabled": false } })
            );
            // With them, Codex would trust the project, or use another model in silence.
            assert_eq!(params.get("cwd"), None);
            assert_eq!(params.get("model"), None);
        }
    }

    #[test]
    fn any_other_rule_in_the_answer_is_noticed() {
        let rules = ThreadRules::of(AgentAccess::CanEdit, AgentMode::Manual);
        let answer = result_of(4);
        assert_eq!(rules.difference_in(&answer), None);

        for (field, value) in [
            // The value of the official example.
            ("sandbox", json!({ "type": "dangerFullAccess" })),
            (
                "sandbox",
                json!({ "type": "workspaceWrite", "networkAccess": false }),
            ),
            (
                "sandbox",
                json!({ "type": "readOnly", "networkAccess": true }),
            ),
            ("sandbox", json!({ "type": "readOnly" })),
            ("sandbox", json!("read-only")),
            ("approvalPolicy", json!("never")),
            ("approvalPolicy", json!({ "granular": {} })),
            ("approvalsReviewer", json!("auto_review")),
            ("approvalsReviewer", Value::Null),
        ] {
            let mut answer = answer.clone();
            answer[field] = value.clone();
            assert!(rules.difference_in(&answer).is_some(), "{field}: {value}");
        }

        let rules = ThreadRules::of(AgentAccess::CanEdit, AgentMode::Automatic);
        let mut answer = answer;
        answer["approvalsReviewer"] = json!("auto_review");
        for (roots, is_accepted) in [(json!([]), true), (json!([r"C:\other"]), false)] {
            answer["sandbox"] =
                json!({ "type": "workspaceWrite", "networkAccess": false, "writableRoots": roots });
            assert_eq!(rules.difference_in(&answer).is_none(), is_accepted);
        }
    }

    #[test]
    fn only_a_read_of_the_connectors_leaves_the_settings() {
        let settings = json!({ "config": {
            "mcp_servers": { "files": { "command": "x" }, "web": {} }, "model": "secret",
        } });

        assert_eq!(connector_names(&settings), ["files", "web"]);
        assert_eq!(connector_names(&json!({ "config": {} })), [""; 0]);
    }

    #[test]
    fn a_complete_request_can_be_asked() {
        let command = asked(ApprovalKind::Command);
        let change = asked(ApprovalKind::FileChange);

        assert_eq!(check_approval(&command, THREAD, None), Ok(()));
        assert_eq!(check_approval(&change, THREAD, Some(&patch())), Ok(()));
        assert_eq!(
            approval_details(&command, None),
            json!({
                "command": "python3 -c \"print(42)\"",
                "cwd": r"C:\project",
                "reason": "needs more access",
            })
        );
        assert_eq!(
            approval_details(&change, Some(&patch())),
            json!({ "changes": patch()["changes"] })
        );
    }

    #[test]
    fn a_field_that_is_not_known_is_shown() {
        let mut command = asked(ApprovalKind::Command);
        command.params["somethingNew"] = json!({ "disk": "all" });

        let details = approval_details(&command, None);

        assert_eq!(details["somethingNew"], json!({ "disk": "all" }));
    }

    #[test]
    fn the_place_of_a_local_command_does_not_stop_the_request() {
        let mut command = asked(ApprovalKind::Command);
        for place in [Value::Null, json!("local")] {
            command.params["environmentId"] = place;
            assert_eq!(check_approval(&command, THREAD, None), Ok(()));
        }
    }

    #[test]
    fn a_request_that_hides_something_is_not_asked() {
        for (field, value) in [
            ("command", Value::Null),
            ("command", json!(" ")),
            ("command", json!(["ls"])),
            ("kind", json!("writeStdin")),
            ("kind", json!("humanCommand")),
            ("environmentId", json!("remote")),
            ("environmentId", json!(1)),
            ("additionalPermissions", json!({})),
            (
                "additionalPermissions",
                json!({ "network": { "enabled": true } }),
            ),
            ("threadId", json!("another")),
            ("threadId", Value::Null),
        ] {
            let mut command = asked(ApprovalKind::Command);
            command.params[field] = value;
            assert_eq!(
                check_approval(&command, THREAD, None),
                Err(NotAskable::NotDescribed),
                "{field}"
            );
        }

        let change = asked(ApprovalKind::FileChange);
        for item in [
            None,
            Some(json!({ "type": "fileChange", "changes": [] })),
            Some(json!({ "type": "fileChange" })),
            Some(json!({ "type": "commandExecution", "changes": patch()["changes"] })),
            Some(json!({ "type": "fileChange", "changes": [{ "path": "a", "diff": "x" }] })),
            Some(json!({ "type": "fileChange", "changes": [
                { "path": "a", "kind": { "type": "add" } },
            ] })),
        ] {
            assert_eq!(
                check_approval(&change, THREAD, item.as_ref()),
                Err(NotAskable::NotDescribed),
                "{item:?}"
            );
        }
    }

    #[test]
    fn an_approval_for_more_than_one_request_is_not_asked() {
        for (field, value) in [
            (
                "networkApprovalContext",
                json!({ "host": "example.com", "protocol": "https" }),
            ),
            ("availableDecisions", json!(["acceptForSession", "decline"])),
            ("availableDecisions", json!([])),
        ] {
            let mut command = asked(ApprovalKind::Command);
            command.params[field] = value;
            assert_eq!(
                check_approval(&command, THREAD, None),
                Err(NotAskable::CannotBeAllowedOnce),
                "{field}"
            );
        }

        let mut change = asked(ApprovalKind::FileChange);
        change.params["grantRoot"] = json!(r"C:\");
        assert_eq!(
            check_approval(&change, THREAD, Some(&patch())),
            Err(NotAskable::CannotBeAllowedOnce)
        );
    }

    #[test]
    fn a_decision_is_only_about_one_request() {
        assert_eq!(
            decision_response(&json!(8), Decision::Allow),
            json!({ "id": 8, "result": { "decision": "accept" } })
        );
        assert_eq!(
            decision_response(&json!("a"), Decision::Deny),
            json!({ "id": "a", "result": { "decision": "decline" } })
        );
    }

    #[test]
    fn every_other_request_is_answered() {
        for method in [
            "item/permissions/requestApproval",
            "item/tool/requestUserInput",
            "mcpServer/elicitation/request",
            "something/new",
        ] {
            let message = json!({ "id": 3, "method": method, "params": { "threadId": "another" } });

            assert_eq!(
                parse_codex_message(&message, THREAD),
                Some(CodexMessage::Unsupported {
                    id: json!(3),
                    method: method.to_owned(),
                    another_thread: Some("another".to_owned()),
                })
            );
        }
    }

    #[test]
    fn the_news_of_another_conversation_are_never_taken_for_the_own_ones() {
        let end = json!({ "method": "turn/completed", "params": {
            "threadId": "another", "turn": { "id": "t", "status": "completed" },
        } });
        let start =
            json!({ "method": "thread/started", "params": { "thread": { "id": "another" } } });
        let another = Some(CodexMessage::OfAnotherConversation("another".to_owned()));

        assert_eq!(parse_codex_message(&end, THREAD), another);
        assert_eq!(parse_codex_message(&start, THREAD), another);
        assert!(matches!(
            parse_codex_message(&end, "another"),
            Some(CodexMessage::TurnCompleted(_))
        ));
        assert_eq!(parse_codex_message(&start, "another"), None);
    }

    /// The first two and the object are values of the documentation and of the tests of the protocol of Codex.
    #[test]
    fn the_reason_of_a_failed_turn_has_a_variant() {
        let error = |info: Value| turn_error(&json!({ "message": "m", "codexErrorInfo": info }));

        assert_eq!(
            error(json!("usageLimitExceeded")),
            AgentError::LimitReached("m".to_owned())
        );
        assert_eq!(error(json!("unauthorized")), AgentError::LoginRequired);
        assert_eq!(error(json!("modelNotFound")), AgentError::ModelNotAvailable);
        for other in [
            json!({ "responseTooManyFailedAttempts": { "httpStatusCode": 401 } }),
            json!("something new"),
            Value::Null,
        ] {
            assert_eq!(error(other), AgentError::Agent("m".to_owned()));
        }
        assert!(matches!(turn_error(&Value::Null), AgentError::Agent(_)));
    }

    #[test]
    fn an_item_that_is_not_known_is_a_tool() {
        let tool = |item: Value| tool_of(&item);
        let used = |name: &str, summary: &str| Some((name.to_owned(), summary.to_owned()));

        assert_eq!(tool(json!({ "type": "something" })), used("something", ""));
        assert_eq!(
            tool(json!({ "type": "mcpToolCall", "server": "files", "tool": "read" })),
            used("mcpToolCall", "files: read")
        );
        assert_eq!(tool(patch()), used("fileChange", r"C:\project\README.md"));
        assert_eq!(tool(json!({ "type": "reasoning" })), None);
    }

    #[test]
    fn what_the_reviewer_of_codex_approves_is_not_told() {
        let review = |status: &str| {
            json!({ "method": "item/autoApprovalReview/completed", "params": {
                "threadId": THREAD, "targetItemId": "i",
                "review": { "status": status, "rationale": "why" }, "action": { "type": "command" },
            } })
        };

        assert_eq!(parse_codex_message(&review("approved"), THREAD), None);
        for status in ["denied", "timedOut", "aborted", "something new"] {
            assert_eq!(
                parse_codex_message(&review(status), THREAD),
                Some(CodexMessage::RefusedByReviewer {
                    item_id: "i".to_owned(),
                    tool: "command".to_owned(),
                    reason: "why".to_owned(),
                })
            );
        }
    }
}
