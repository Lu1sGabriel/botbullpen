//! Runs [`CodexAgent`] with `src/bin/fake_agent.rs` in the place of the Codex CLI.
//!
//! The messages have the shape of version 0.180.0, from its schema and its own tests: nobody recorded a real run yet.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, sync_channel};
use std::time::{Duration, Instant};
use std::{fs, thread};

use botbullpen::agents::{
    Agent, AgentAccess, AgentError, AgentEvent, AgentMode, AgentTask, BlockReason, CancelToken,
    CodexAgent, CodexTrace, Decision, Notice, PermissionRequest, QuotaWindow, ResetTime,
    WindowKind,
};
use serde_json::{Value, json};

#[expect(
    dead_code,
    reason = "the Git repository helper is for another test file"
)]
mod common;

use common::TemporaryFolder;

const FAKE_AGENT: &str = env!("CARGO_BIN_EXE_fake_agent");
/// Only stops a test that would hang. It is long because each run ends a process, which takes seconds
/// on a busy computer.
const DEADLINE: Duration = Duration::from_secs(60);

/// What the user would see of a run that never ends.
struct Run {
    folder: TemporaryFolder,
    events: Receiver<AgentEvent>,
    result: Receiver<Result<String, AgentError>>,
    cancel: CancelToken,
    trace: CodexTrace,
}

struct Outcome {
    result: Result<String, AgentError>,
    events: Vec<AgentEvent>,
    /// What the CLI received.
    received: Vec<Value>,
    arguments: Vec<String>,
    trace: String,
}

struct Setup {
    folder: TemporaryFolder,
    task: AgentTask,
    preparation_limit: Duration,
    silence_limit: Duration,
    /// How many events fit before the run waits for the user's side.
    waiting_events: usize,
}

impl Setup {
    fn new(script: &Value, access: AgentAccess, mode: AgentMode) -> Self {
        let folder = TemporaryFolder::new();
        fs::write(folder.path().join("script.json"), script.to_string()).expect("a new file");
        let task = AgentTask {
            prompt: "the prompt".to_owned(),
            cwd: folder.path().to_owned(),
            model: None,
            access,
            mode,
            use_mcp_servers: false,
        };
        Self {
            folder,
            task,
            preparation_limit: DEADLINE,
            silence_limit: DEADLINE,
            waiting_events: 64,
        }
    }

    fn start(self) -> Run {
        let (event_sender, events) = sync_channel(self.waiting_events);
        let (result_sender, result) = sync_channel(1);
        let cancel = CancelToken::new();
        let run_cancel = cancel.clone();
        let trace = CodexTrace::default();
        let agent = CodexAgent::new(PathBuf::from(FAKE_AGENT))
            .with_preparation_limit(self.preparation_limit)
            .with_silence_limit(self.silence_limit)
            .with_trace(trace.clone());
        let task = self.task;
        thread::spawn(move || result_sender.send(agent.run(&task, &event_sender, &run_cancel)));
        Run {
            folder: self.folder,
            events,
            result,
            cancel,
            trace,
        }
    }
}

/// Runs a task that may edit files and asks before acting. The steps follow the answer to `turn/start`.
fn manual(steps: &[Value]) -> Setup {
    Setup::new(&turn(steps), AgentAccess::CanEdit, AgentMode::Manual)
}

fn read_only(script: &Value) -> Setup {
    Setup::new(script, AgentAccess::ReadOnly, AgentMode::Automatic)
}

impl Run {
    fn finish(self) -> Outcome {
        let mut events = Vec::new();
        while let Ok(event) = self.events.recv_timeout(DEADLINE) {
            events.push(event);
        }
        let result = self
            .result
            .recv_timeout(DEADLINE)
            .expect("the run should end within the deadline");
        let read = |name: &str| fs::read_to_string(self.folder.path().join(name));
        let received = read("received.jsonl").unwrap_or_default();
        let arguments = read("arguments.json").unwrap_or_else(|_| "[]".to_owned());
        Outcome {
            result,
            events,
            received: received
                .lines()
                .map(|line| serde_json::from_str(line).expect("a JSON line"))
                .collect(),
            arguments: serde_json::from_str(&arguments).expect("the arguments"),
            trace: self.trace.to_string(),
        }
    }

    fn next_permission(&self) -> PermissionRequest {
        loop {
            let event = self.events.recv_timeout(DEADLINE);
            if let AgentEvent::Permission(request) = event.expect("a permission request") {
                return request;
            }
        }
    }
}

impl Outcome {
    /// The methods that the CLI received, and the end of its input.
    fn methods(&self) -> Vec<&str> {
        self.received
            .iter()
            .filter_map(|message| message["method"].as_str().or(message.as_str()))
            .collect()
    }

    fn params_of(&self, method: &str) -> &Value {
        let message = self
            .received
            .iter()
            .find(|message| message["method"] == method);
        &message.expect("the CLI should have received it")["params"]
    }

    /// What the CLI got for one of its requests.
    fn decisions(&self, id: u64) -> Vec<&Value> {
        self.received
            .iter()
            .filter(|message| message.get("method").is_none() && message["id"] == id)
            .map(|message| message.get("result").unwrap_or(&message["error"]))
            .collect()
    }

    fn blocks(&self) -> Vec<(&str, &BlockReason)> {
        self.events
            .iter()
            .filter_map(|event| match event {
                AgentEvent::Blocked { tool, reason } => Some((tool.as_str(), reason)),
                _ => None,
            })
            .collect()
    }

    fn has_permission(&self) -> bool {
        self.events
            .iter()
            .any(|event| matches!(event, AgentEvent::Permission(_)))
    }

    fn assert_stopped_before_the_prompt(&self) {
        assert!(!self.methods().contains(&"turn/start"));
        assert!(matches!(self.events.last(), Some(AgentEvent::Failed(_))));
    }
}

fn turn(steps: &[Value]) -> Value {
    let started = json!({ "result": { "turn": {
        "id": "turn_456", "status": "inProgress", "items": [], "error": null,
    } } });
    let steps: Vec<&Value> = [&started].into_iter().chain(steps).collect();
    json!({ "turn/start": steps })
}

fn tells(method: &str, fields: &Value) -> Value {
    let mut params = json!({ "threadId": "thr_123", "turnId": "turn_456" });
    for (field, value) in fields.as_object().expect("an object") {
        params[field] = value.clone();
    }
    json!({ "print": { "method": method, "params": params } })
}

fn starts(item: &Value) -> Value {
    tells("item/started", &json!({ "item": item, "startedAtMs": 1 }))
}

fn completes(item: &Value) -> Value {
    tells(
        "item/completed",
        &json!({ "item": item, "completedAtMs": 1 }),
    )
}

fn says(text: &str) -> Value {
    completes(&json!({ "type": "agentMessage", "id": "m", "text": text, "phase": "final_answer" }))
}

fn command(status: &str) -> Value {
    json!({
        "type": "commandExecution", "id": "call1", "command": "echo one", "commandActions": [],
        "cwd": "x", "status": status,
    })
}

fn patch(status: &str) -> Value {
    json!({ "type": "fileChange", "id": "patch-call", "status": status, "changes": [
        { "path": "README.md", "kind": { "type": "add" }, "diff": "new line\n" },
    ] })
}

fn ends(status: &str) -> Value {
    tells(
        "turn/completed",
        &json!({ "turn": { "id": "turn_456", "status": status, "items": [], "error": null } }),
    )
}

fn fails(info: &Value) -> Value {
    tells(
        "turn/completed",
        &json!({ "turn": { "id": "turn_456", "status": "failed", "items": [],
            "error": { "message": "the words of codex", "codexErrorInfo": info } } }),
    )
}

/// A request of Codex, with the number of its message.
fn requests(id: u64, method: &str, fields: &Value) -> Value {
    let mut message = tells(method, fields);
    message["print"]["id"] = json!(id);
    message
}

fn asks_command(id: u64, fields: &Value) -> Value {
    let mut params = json!({
        "itemId": "call1", "startedAtMs": 1, "command": "echo one", "cwd": "x",
        "reason": "needs more access", "availableDecisions": ["accept", "cancel"],
    });
    for (field, value) in fields.as_object().expect("an object") {
        params[field] = value.clone();
    }
    requests(id, "item/commandExecution/requestApproval", &params)
}

fn asks_patch(id: u64) -> Value {
    requests(
        id,
        "item/fileChange/requestApproval",
        &json!({ "itemId": "patch-call", "startedAtMs": 1, "reason": null, "grantRoot": null }),
    )
}

fn waits_answer(id: u64) -> Value {
    json!({ "wait_for_answer_to": id })
}

fn accepted() -> Value {
    json!({ "decision": "accept" })
}

fn declined() -> Value {
    json!({ "decision": "decline" })
}

fn run_setup(setup: Setup) -> Outcome {
    setup.start().finish()
}

#[test]
fn a_whole_turn_goes_in_the_order_of_the_protocol() {
    let script = turn(&[
        starts(&command("inProgress")),
        completes(&command("completed")),
        says("done"),
        ends("completed"),
    ]);

    let outcome = run_setup(read_only(&script));

    assert_eq!(outcome.result.as_deref().expect("an answer"), "done");
    let mut methods = vec!["initialize", "initialized", "account/read"];
    if cfg!(windows) {
        methods.push("windowsSandbox/readiness");
    }
    methods.extend([
        "experimentalFeature/list",
        "config/read",
        "thread/start",
        "turn/start",
        "account/rateLimits/read",
        "thread/unsubscribe",
        "end of input",
    ]);
    assert_eq!(outcome.methods(), methods);
    // Without it, Codex takes a field away from a request and does not tell.
    let capabilities = &outcome.params_of("initialize")["capabilities"];
    assert_eq!(capabilities["experimentalApi"], true);
    assert_eq!(
        outcome.params_of("turn/start"),
        &json!({ "threadId": "thr_123", "input": [{ "type": "text", "text": "the prompt" }] })
    );
    let [
        AgentEvent::Started { model: Some(model) },
        AgentEvent::ToolUse { name, summary },
        AgentEvent::Text(text),
        AgentEvent::Finished,
    ] = outcome.events.as_slice()
    else {
        panic!("unexpected events: {:?}", outcome.events);
    };
    assert_eq!(model, "test-model");
    assert_eq!(
        (name.as_str(), summary.as_str()),
        ("commandExecution", "echo one")
    );
    assert_eq!(text, "done");
}

#[test]
fn a_read_only_task_has_no_way_to_write() {
    let outcome = run_setup(read_only(&turn(&[says("x"), ends("completed")])));

    let params = outcome.params_of("thread/start");
    assert_eq!(params["sandbox"], "read-only");
    assert_eq!(params["approvalPolicy"], "never");
    assert_eq!(
        params["config"]["mcp_servers"]["files"],
        json!({ "enabled": false })
    );
    let arguments = outcome.arguments.join(" ");
    assert!(arguments.contains("features.apps=false"), "{arguments}");
    assert!(arguments.contains("features.exec_permission_approvals=false"));
    assert!(arguments.ends_with(" app-server"), "{arguments}");
}

/// They are commands of the user that run outside of the sandbox.
#[test]
fn only_a_task_that_edits_keeps_the_hooks_of_the_user() {
    for (access, is_off) in [(AgentAccess::ReadOnly, true), (AgentAccess::CanEdit, false)] {
        let script = turn(&[says("x"), ends("completed")]);

        let outcome = run_setup(Setup::new(&script, access, AgentMode::Automatic));

        for setting in ["features.hooks=false", "notify=[]"] {
            let is_sent = outcome.arguments.contains(&setting.to_owned());
            assert_eq!(is_sent, is_off, "{setting}");
        }
        assert_eq!(outcome.result.as_deref(), Ok("x"));
        let asked = outcome.params_of("experimentalFeature/list")["names"].as_array();
        let asked = asked.expect("the names of the features");
        assert_eq!(asked.contains(&json!("hooks")), is_off);
        assert!(asked.contains(&json!("exec_permission_approvals")));
    }
}

/// An option with another name, in a newer version, is ignored with only a line in the log of Codex.
#[test]
fn nothing_runs_when_an_option_is_not_known_to_be_off() {
    let feature = |name: &str, enabled: Value| json!({ "name": name, "enabled": enabled });
    let all_off_but = |other: Option<Value>| {
        let outcome = run_setup(read_only(&turn(&[says("x"), ends("completed")])));
        let names = outcome.params_of("experimentalFeature/list")["names"].clone();
        let names = names.as_array().expect("the names").clone();
        let features: Vec<Value> = names
            .iter()
            .filter_map(Value::as_str)
            .filter(|name| *name != "hooks")
            .map(|name| feature(name, json!(false)))
            .chain(other)
            .collect();
        json!([{ "result": { "data": features, "nextCursor": null } }])
    };
    for answer in [
        all_off_but(Some(feature("hooks", json!(true)))),
        all_off_but(Some(feature("hooks", Value::Null))),
        all_off_but(None),
    ] {
        let script = json!({ "experimentalFeature/list": answer });

        let outcome = run_setup(read_only(&script));

        let expected = AgentError::OptionNotOff("features.hooks=false");
        assert_eq!(outcome.result, Err(expected), "{answer}");
        outcome.assert_stopped_before_the_prompt();
    }
}

/// The words of Codex about it are in English, and do not tell what to do.
#[test]
fn a_codex_that_cannot_tell_its_options_gets_no_prompt() {
    let error = json!({ "code": -32601, "message": "unknown method" });
    for (method, option) in [
        ("experimentalFeature/list", "features.multi_agent=false"),
        ("config/read", "agents.enabled=false"),
    ] {
        let mut script = turn(&[says("x"), ends("completed")]);
        script[method] = json!([{ "error": error }]);

        let outcome = run_setup(read_only(&script));

        assert_eq!(outcome.result, Err(AgentError::OptionNotOff(option)));
        outcome.assert_stopped_before_the_prompt();
    }
}

/// The settings of who manages the computer win over the command line. And with only the two features off, the model
/// chooses whether there are subagents.
#[test]
fn nothing_runs_when_the_settings_in_use_are_not_the_ones_that_were_asked() {
    const AGENTS: &str = "agents.enabled=false";
    const NOTIFY: &str = "notify=[]";
    let off = || json!({ "enabled": false });
    for (access, agents, notify, refused) in [
        (AgentAccess::ReadOnly, off(), json!([]), None),
        (AgentAccess::CanEdit, off(), json!(["program"]), None),
        (AgentAccess::CanEdit, off(), Value::Null, None),
        (
            AgentAccess::ReadOnly,
            off(),
            json!(["program"]),
            Some(NOTIFY),
        ),
        (AgentAccess::ReadOnly, off(), Value::Null, Some(NOTIFY)),
        (
            AgentAccess::ReadOnly,
            json!({ "enabled": true }),
            json!([]),
            Some(AGENTS),
        ),
        (
            AgentAccess::CanEdit,
            json!({ "enabled": true }),
            json!([]),
            Some(AGENTS),
        ),
        (AgentAccess::CanEdit, json!({}), json!([]), Some(AGENTS)),
        (AgentAccess::CanEdit, Value::Null, json!([]), Some(AGENTS)),
    ] {
        let mut script = turn(&[says("x"), ends("completed")]);
        script["config/read"] =
            json!([{ "result": { "config": { "agents": agents, "notify": notify } } }]);
        let mut setup = Setup::new(&script, access, AgentMode::Manual);
        // Also when nobody needs the names of the connectors.
        setup.task.use_mcp_servers = true;

        let outcome = run_setup(setup);

        assert!(outcome.arguments.contains(&AGENTS.to_owned()));
        match refused {
            None => assert_eq!(outcome.result.as_deref(), Ok("x"), "{script}"),
            Some(option) => {
                let expected = AgentError::OptionNotOff(option);
                assert_eq!(outcome.result, Err(expected), "{script}");
                outcome.assert_stopped_before_the_prompt();
            }
        }
    }
}

/// Codex has no message that tells whether the model in use may call another agent, so the first sign of one counts.
#[test]
fn a_subagent_ends_the_task() {
    let activity = json!({
        "type": "subAgentActivity", "id": "a", "kind": "started", "agentThreadId": "thr_child",
        "agentPath": "/root/helper",
    });
    let call = json!({
        "type": "collabAgentToolCall", "id": "a", "tool": "spawnAgent", "status": "inProgress",
        "senderThreadId": "thr_123", "receiverThreadIds": [], "agentsStates": {},
    });
    let started =
        json!({ "method": "thread/started", "params": { "thread": { "id": "thr_child" } } });
    for sign in [
        starts(&activity),
        completes(&activity),
        starts(&call),
        json!({ "print": started }),
        tells(
            "item/started",
            &json!({ "threadId": "thr_child", "item": command("inProgress") }),
        ),
        tells(
            "turn/completed",
            &json!({ "threadId": "thr_child", "turn": { "id": "turn_456" } }),
        ),
    ] {
        let steps = [sign.clone(), says("x"), ends("completed")];
        for setup in [manual(&steps), read_only(&turn(&steps))] {
            let outcome = run_setup(setup);

            assert_eq!(outcome.result, Err(AgentError::SubagentStarted), "{sign}");
            assert!(outcome.methods().contains(&"turn/interrupt"));
            assert!(outcome.trace.contains("a subagent"), "{}", outcome.trace);
        }
    }
}

/// Its requests are denied before the task ends.
#[test]
fn a_request_of_a_subagent_is_denied_and_ends_the_task() {
    let of_the_child = json!({ "threadId": "thr_child" });
    let other = "item/permissions/requestApproval";
    let refusal = json!({ "code": -32601, "message": "Not supported by this client" });
    for (request, answer) in [
        (asks_command(3, &of_the_child), declined()),
        (requests(3, other, &of_the_child), refusal),
    ] {
        let steps = [request, waits_answer(3), says("x"), ends("completed")];

        let outcome = run_setup(manual(&steps));

        assert_eq!(outcome.result, Err(AgentError::SubagentStarted));
        assert_eq!(outcome.decisions(3), [&answer]);
        assert!(!outcome.has_permission());
    }
}

/// The end of the run is what takes the card of the request away from the screen.
#[test]
fn a_subagent_denies_the_request_that_is_open_even_after_a_click_that_was_not_sent() {
    let started =
        json!({ "method": "thread/started", "params": { "thread": { "id": "thr_child" } } });
    for was_clicked in [false, true] {
        let mut setup = manual(&[
            starts(&command("inProgress")),
            asks_command(0, &json!({})),
            tells("warning", &json!({ "message": "wait" })),
            json!({ "print": started }),
            waits_answer(0),
            says("x"),
            ends("completed"),
        ]);
        // The run stops at the warning until `finish`, so the click and the sign of the subagent wait together.
        setup.waiting_events = 0;
        let run = setup.start();
        let request = run.next_permission();
        thread::sleep(Duration::from_millis(500));
        if was_clicked {
            request.reply.send(Decision::Allow).expect("the run waits");
        }

        let outcome = run.finish();

        assert_eq!(outcome.result, Err(AgentError::SubagentStarted));
        assert_eq!(outcome.decisions(0), [&declined()], "{was_clicked}");
        assert!(matches!(
            outcome.events.last(),
            Some(AgentEvent::Failed(AgentError::SubagentStarted))
        ));
        assert!(request.reply.send(Decision::Allow).is_err(), "a late click");
    }
}

/// The conversation of the automatic mode stays open when the manual one takes its place, and is not a subagent. Nor
/// is a message that tells no conversation, or the start of the one in use.
#[test]
fn the_news_of_the_own_conversations_end_nothing() {
    let named = |id: &str| {
        json!({ "print": {
        "method": "thread/started", "params": { "thread": { "id": id } },
    } })
    };
    let mut script = turn(&[
        tells(
            "thread/status/changed",
            &json!({ "threadId": "thr_automatic", "status": { "type": "idle" } }),
        ),
        named("thr_automatic"),
        named("thr_123"),
        json!({ "print": { "method": "warning", "params": { "threadId": null, "message": "w" } } }),
        says("done"),
        ends("completed"),
    ]);
    script["thread/start/auto_review"] = json!([
        named("thr_automatic"),
        { "usual_result_with": {
            "approvalsReviewer": "user", "thread": { "id": "thr_automatic" },
        } },
    ]);

    let outcome = run_setup(Setup::new(
        &script,
        AgentAccess::CanEdit,
        AgentMode::Automatic,
    ));

    assert_eq!(outcome.result.as_deref(), Ok("done"));
    assert_eq!(outcome.params_of("turn/start")["threadId"], "thr_123");
}

/// The message of Codex does not tell it, so the program does. A patch does only the changes that it shows.
#[test]
fn only_a_command_may_run_outside_of_the_protection() {
    for (steps, may_run_unprotected) in [
        (vec![asks_command(3, &json!({}))], true),
        (vec![starts(&patch("inProgress")), asks_patch(3)], false),
    ] {
        let steps = [steps, vec![waits_answer(3), ends("completed")]].concat();
        let run = manual(&steps).start();

        let request = run.next_permission();

        assert_eq!(request.may_run_unprotected, may_run_unprotected);
        request.reply.send(Decision::Deny).expect("the run waits");
        run.finish();
    }
}

/// A change of files does not tell where it happens, so the conversation has to.
#[test]
fn a_conversation_in_another_place_gets_no_prompt() {
    let at = |id: &str| json!({ "environmentId": id, "cwd": "x", "runtimeWorkspaceRoots": [] });
    for (environments, is_accepted) in [
        (json!([at("local")]), true),
        (json!([at("remote")]), false),
        (json!([at("local"), at("remote")]), false),
        (json!([{}]), false),
        // Codex does not tell them.
        (Value::Null, true),
    ] {
        let mut script = turn(&[says("x"), ends("completed")]);
        script["thread/start"] = json!([{ "usual_result_with": {
            "thread": { "id": "thr_123", "environments": environments },
        } }]);

        let outcome = run_setup(read_only(&script));

        assert_eq!(outcome.result.is_ok(), is_accepted, "{environments}");
        assert_eq!(outcome.methods().contains(&"turn/start"), is_accepted);
    }
}

#[test]
fn a_change_of_the_rules_during_the_turn_is_an_error() {
    let settings = |policy: &str, sandbox: &str, environment: &str| {
        let settings = json!({
            "approvalPolicy": policy, "approvalsReviewer": "user",
            "sandboxPolicy": { "type": sandbox, "networkAccess": false },
            "environments": [{ "environmentId": environment, "cwd": "x" }],
        });
        tells(
            "thread/settings/updated",
            &json!({ "threadSettings": settings }),
        )
    };
    for (told, is_accepted) in [
        (settings("on-request", "readOnly", "local"), true),
        (settings("never", "readOnly", "local"), false),
        (settings("on-request", "workspaceWrite", "local"), false),
        (settings("on-request", "readOnly", "remote"), false),
    ] {
        let outcome = run_setup(manual(&[told.clone(), says("x"), ends("completed")]));

        assert_eq!(outcome.result.is_ok(), is_accepted, "{told}");
    }
}

#[test]
fn connectors_stay_only_when_the_user_wants_them_in_a_task_that_edits() {
    for (access, is_wanted) in [(AgentAccess::CanEdit, true), (AgentAccess::ReadOnly, false)] {
        let script = turn(&[
            tells(
                "mcpServer/startupStatus/updated",
                &json!({ "name": "files", "status": "ready" }),
            ),
            says("x"),
            ends("completed"),
        ]);
        let mut setup = Setup::new(&script, access, AgentMode::Automatic);
        setup.task.use_mcp_servers = true;

        let outcome = run_setup(setup);

        let is_off = outcome
            .arguments
            .contains(&"features.apps=false".to_owned());
        assert_eq!(is_off, !is_wanted);
        // One that starts in spite of everything ends the run.
        assert_eq!(outcome.result.is_ok(), is_wanted, "{:?}", outcome.result);
    }
}

#[test]
fn the_prompt_does_not_go_to_a_conversation_with_other_rules() {
    for (field, value) in [
        ("sandbox", json!({ "type": "dangerFullAccess" })),
        (
            "sandbox",
            json!({ "type": "readOnly", "networkAccess": true }),
        ),
        ("approvalPolicy", json!("on-request")),
        ("approvalsReviewer", json!("auto_review")),
        ("cwd", json!(std::env::temp_dir())),
        ("cwd", Value::Null),
        ("thread", json!({})),
    ] {
        let script = json!({ "thread/start": [{ "usual_result_with": { field: value } }] });

        let outcome = run_setup(read_only(&script));

        assert!(
            matches!(outcome.result, Err(AgentError::Protocol(_))),
            "{field}: {:?}",
            outcome.result
        );
        outcome.assert_stopped_before_the_prompt();
    }
}

#[test]
fn another_model_is_an_error() {
    let script = json!({ "thread/start": [{ "usual_result_with": { "model": "other" } }] });
    let mut setup = read_only(&script);
    setup.task.model = Some("wanted".to_owned());

    let outcome = run_setup(setup);

    assert_eq!(outcome.result, Err(AgentError::ModelNotAvailable));
    assert_eq!(outcome.params_of("thread/start")["model"], "wanted");
    outcome.assert_stopped_before_the_prompt();
}

#[test]
fn the_manual_mode_takes_the_place_of_an_automatic_one_that_is_not_allowed() {
    let mut script = turn(&[says("done"), ends("completed")]);
    // It answers `user` to both requests, as an account whose manager forbids the other reviewer.
    script["thread/start"] = json!([{ "usual_result_with": { "approvalsReviewer": "user" } }]);

    let outcome = run_setup(Setup::new(
        &script,
        AgentAccess::CanEdit,
        AgentMode::Automatic,
    ));

    assert_eq!(outcome.result.as_deref(), Ok("done"));
    let sandboxes: Vec<&Value> = outcome
        .received
        .iter()
        .filter(|message| message["method"] == "thread/start")
        .map(|message| &message["params"]["sandbox"])
        .collect();
    assert_eq!(sandboxes, ["workspace-write", "read-only"]);
    assert!(
        outcome
            .events
            .iter()
            .any(|event| matches!(event, AgentEvent::ManualModeFallback))
    );
}

#[test]
fn what_is_missing_before_the_prompt_has_its_own_error() {
    let old = |version: &str| json!({ "initialize": [{ "usual_result_with": { "userAgent": version } }] });
    let not_supported = |found: Option<&str>| AgentError::UnsupportedVersion {
        found: found.map(str::to_owned),
        minimum: "0.180.0",
    };
    for (script, expected) in [
        (
            old("botbullpen/0.179.9 (x)"),
            not_supported(Some("0.179.9")),
        ),
        (
            old("botbullpen/0.181.0-alpha.1 (x)"),
            not_supported(Some("0.181.0-alpha.1")),
        ),
        (old("something else"), not_supported(None)),
        // The answer of the documentation for an account without a sign-in.
        (
            json!({ "account/read": [{ "result": { "account": null, "requiresOpenaiAuth": true } }] }),
            AgentError::LoginRequired,
        ),
    ] {
        let outcome = run_setup(read_only(&script));

        assert_eq!(outcome.result, Err(expected));
        outcome.assert_stopped_before_the_prompt();
    }
}

#[test]
fn an_answer_that_does_not_tell_the_state_is_an_error() {
    for script in [
        json!({ "initialize": [{ "usual_result_with": { "codexHome": null } }] }),
        json!({ "initialize": [{ "usual_result_with": { "codexHome": "relative" } }] }),
        json!({ "account/read": [{ "result": {} }] }),
        json!({ "account/read": [{ "result": { "account": "x" } }] }),
        json!({ "turn/start": [{ "result": {} }] }),
    ] {
        let outcome = run_setup(read_only(&script));

        assert!(
            matches!(outcome.result, Err(AgentError::Protocol(_))),
            "{:?}",
            outcome.result
        );
    }
}

#[cfg(windows)]
#[test]
fn nothing_runs_without_the_sandbox_of_windows() {
    for status in ["notConfigured", "updateRequired"] {
        let script = json!({ "windowsSandbox/readiness": [{ "result": { "status": status } }] });

        let outcome = run_setup(read_only(&script));

        assert_eq!(outcome.result, Err(AgentError::SandboxNotReady));
        outcome.assert_stopped_before_the_prompt();
    }
    let script = json!({ "windowsSandbox/readiness": [{ "result": { "status": "new" } }] });
    let outcome = run_setup(read_only(&script));
    assert!(matches!(outcome.result, Err(AgentError::Protocol(_))));
}

#[test]
fn rules_of_the_user_refuse_only_a_read_only_task() {
    for (access, is_refused) in [(AgentAccess::ReadOnly, true), (AgentAccess::CanEdit, false)] {
        let setup = Setup::new(
            &turn(&[says("done"), ends("completed")]),
            access,
            AgentMode::Manual,
        );
        let rules = setup.folder.path().join("codex home").join("rules");
        fs::create_dir_all(&rules).expect("a new folder");
        fs::write(rules.join("default.rules"), "prefix_rule(x)").expect("a new file");

        let outcome = run_setup(setup);

        let is_error = matches!(outcome.result, Err(AgentError::UnsafeUserRules { .. }));
        assert_eq!(is_error, is_refused, "{:?}", outcome.result);
        assert_eq!(!outcome.methods().contains(&"thread/start"), is_refused);
    }
}

#[test]
fn a_project_with_settings_of_codex_is_refused_before_it_starts() {
    let setup = read_only(&json!({}));
    let settings = setup.folder.path().join(".codex");
    fs::create_dir(&settings).expect("a new folder");
    fs::write(settings.join("config.toml"), "").expect("a new file");

    let outcome = run_setup(setup);

    assert!(matches!(
        outcome.result,
        Err(AgentError::UnsafeProjectFile { .. })
    ));
    assert_eq!(outcome.received, [Value::Null; 0]);
}

#[test]
fn a_cli_that_goes_silent_before_the_prompt_is_an_error() {
    for method in ["initialize", "account/read", "thread/start", "turn/start"] {
        let mut setup = read_only(&json!({ method: [] }));
        setup.preparation_limit = Duration::from_secs(2);

        let outcome = run_setup(setup);

        assert_eq!(outcome.result, Err(AgentError::NotReadyInTime), "{method}");
    }
}

/// The user sees the whole request, and the decision goes to that request alone.
#[test]
fn the_decision_of_the_user_reaches_codex() {
    for (decision, answer, expected) in [
        (Decision::Allow, "completed", accepted()),
        (Decision::Deny, "declined", declined()),
    ] {
        let run = manual(&[
            starts(&command("inProgress")),
            asks_command(0, &json!({})),
            waits_answer(0),
            completes(&command(answer)),
            starts(&patch("inProgress")),
            asks_patch(1),
            waits_answer(1),
            completes(&patch(answer)),
            says("the end"),
            ends("completed"),
        ])
        .start();

        let request = run.next_permission();
        assert_eq!(request.tool, "commandExecution");
        assert_eq!(
            serde_json::from_str::<Value>(&request.details).expect("JSON"),
            json!({ "command": "echo one", "cwd": "x", "reason": "needs more access" })
        );
        request.reply.send(decision).expect("the run waits");
        let request = run.next_permission();
        assert_eq!(request.tool, "fileChange");
        assert_eq!(
            serde_json::from_str::<Value>(&request.details).expect("JSON"),
            json!({ "changes": patch("")["changes"] })
        );
        request.reply.send(decision).expect("the run waits");

        let outcome = run.finish();
        assert_eq!(outcome.result.as_deref(), Ok("the end"));
        for id in [0, 1] {
            assert_eq!(outcome.decisions(id), [&expected]);
        }
        // The user already knows what he denied.
        assert_eq!(outcome.blocks(), []);
    }
}

#[test]
fn a_request_that_nobody_decides_is_denied() {
    let run = manual(&[
        starts(&command("inProgress")),
        asks_command(0, &json!({})),
        waits_answer(0),
        ends("completed"),
    ])
    .start();

    // The side of the user drops a request when its time ends.
    drop(run.next_permission());

    let outcome = run.finish();
    assert_eq!(outcome.decisions(0), [&declined()]);
    assert_eq!(outcome.result, Err(AgentError::StoppedAfterDenial));
}

#[test]
fn several_requests_wait_at_the_same_time() {
    let run = manual(&[
        starts(&command("inProgress")),
        starts(&patch("inProgress")),
        asks_command(7, &json!({})),
        asks_patch(8),
        waits_answer(8),
        waits_answer(7),
        says("done"),
        ends("completed"),
    ])
    .start();

    let first = run.next_permission();
    let second = run.next_permission();
    second.reply.send(Decision::Allow).expect("the run waits");
    first.reply.send(Decision::Deny).expect("the run waits");

    let outcome = run.finish();
    assert_eq!(outcome.decisions(7), [&declined()]);
    assert_eq!(outcome.decisions(8), [&accepted()]);
}

#[test]
fn two_requests_with_the_same_id_end_the_run() {
    let run = manual(&[
        asks_command(7, &json!({})),
        asks_command(7, &json!({ "command": "echo two" })),
    ])
    .start();

    let outcome = run.finish();

    assert!(matches!(outcome.result, Err(AgentError::Protocol(_))));
    assert_eq!(outcome.decisions(7), [&declined()]);
}

#[test]
fn a_request_that_cannot_be_asked_is_denied_and_told() {
    for (fields, reason) in [
        (json!({ "command": null }), BlockReason::NotDescribed),
        (json!({ "kind": "writeStdin" }), BlockReason::NotDescribed),
        (
            json!({ "additionalPermissions": { "network": { "enabled": true } } }),
            BlockReason::NotDescribed,
        ),
        (
            json!({ "environmentId": "remote" }),
            BlockReason::NotDescribed,
        ),
        (
            json!({ "networkApprovalContext": { "host": "example.com", "protocol": "https" } }),
            BlockReason::CannotBeAllowedOnce,
        ),
        (
            json!({ "availableDecisions": ["acceptForSession", "cancel"] }),
            BlockReason::CannotBeAllowedOnce,
        ),
    ] {
        let outcome = run_setup(manual(&[
            asks_command(3, &fields),
            waits_answer(3),
            says("went on"),
            ends("completed"),
        ]));

        assert_eq!(outcome.result.as_deref(), Ok("went on"));
        assert_eq!(outcome.decisions(3), [&declined()], "{fields}");
        assert_eq!(outcome.blocks(), [("commandExecution", &reason)]);
        assert!(!outcome.has_permission());
    }
}

/// A patch without its item says nothing about what it changes.
#[test]
fn a_patch_that_was_not_described_is_denied() {
    let outcome = run_setup(manual(&[asks_patch(3), waits_answer(3), ends("completed")]));

    assert_eq!(outcome.decisions(3), [&declined()]);
    assert_eq!(
        outcome.blocks(),
        [("fileChange", &BlockReason::NotDescribed)]
    );
}

#[test]
fn a_read_only_task_denies_without_asking() {
    let outcome = run_setup(read_only(&turn(&[
        starts(&patch("inProgress")),
        asks_patch(3),
        waits_answer(3),
        completes(&patch("declined")),
        says("done"),
        ends("completed"),
    ])));

    assert_eq!(outcome.decisions(3), [&declined()]);
    assert_eq!(
        outcome.blocks(),
        [("fileChange", &BlockReason::ReadOnlyTask)]
    );
    assert!(!outcome.has_permission());
}

#[test]
fn any_other_request_gets_an_error_and_is_told() {
    let method = "item/permissions/requestApproval";
    let outcome = run_setup(manual(&[
        requests(3, method, &json!({ "permissions": {} })),
        waits_answer(3),
        says("done"),
        ends("completed"),
    ]));

    assert_eq!(outcome.decisions(3)[0]["code"], -32601);
    assert_eq!(outcome.blocks(), [(method, &BlockReason::NotDescribed)]);
}

#[test]
fn a_request_that_codex_gives_up_is_told_as_ended() {
    let run = manual(&[
        starts(&command("inProgress")),
        asks_command(0, &json!({})),
        tells("serverRequest/resolved", &json!({ "requestId": 0 })),
        says("done"),
        ends("completed"),
    ])
    .start();
    let request = run.next_permission();

    let outcome = run.finish();

    assert!(
        outcome
            .events
            .iter()
            .any(|event| matches!(event, AgentEvent::PermissionEnded(id) if *id == request.id))
    );
    // A late click reaches nobody.
    assert!(request.reply.send(Decision::Allow).is_err());
    assert_eq!(outcome.decisions(0), [&Value::Null; 0]);
}

#[test]
fn changes_that_are_not_the_ones_shown_are_not_allowed() {
    let other_changes = json!([{ "path": "other", "kind": { "type": "delete" }, "diff": "" }]);
    let run = manual(&[
        starts(&patch("inProgress")),
        asks_patch(0),
        tells(
            "item/fileChange/patchUpdated",
            &json!({ "itemId": "patch-call", "changes": other_changes }),
        ),
        waits_answer(0),
        says("done"),
        ends("completed"),
    ])
    .start();
    let request = run.next_permission();

    let outcome = run.finish();

    assert_eq!(outcome.decisions(0), [&declined()]);
    assert!(request.reply.send(Decision::Allow).is_err());
}

fn with(item: &Value, field: &str, value: Value) -> Value {
    let mut item = item.clone();
    item[field] = value;
    item
}

/// Codex may tell the same item again, and what the user saw may not be what runs anymore.
#[test]
fn an_item_that_is_replaced_ends_its_request() {
    let change = patch("inProgress");
    let run = command("inProgress");
    let other_changes = json!([{ "path": "other", "kind": { "type": "delete" }, "diff": "" }]);
    let other_change = starts(&with(&change, "changes", other_changes));
    let ask_command = asks_command(0, &json!({}));
    for (item, asks, replaced) in [
        (&change, asks_patch(0), vec![other_change.clone()]),
        (
            &run,
            ask_command.clone(),
            vec![starts(&with(&run, "command", json!("echo two")))],
        ),
        (
            &run,
            ask_command.clone(),
            vec![starts(&with(&run, "cwd", json!("y")))],
        ),
        // The end of an item also ends what was asked about it.
        (
            &change,
            asks_patch(0),
            vec![completes(&patch("completed")), other_change],
        ),
        (&run, ask_command, vec![completes(&command("completed"))]),
    ] {
        let mut steps = vec![starts(item), asks];
        steps.extend(replaced.clone());
        steps.extend([waits_answer(0), says("done"), ends("completed")]);
        let run = manual(&steps).start();
        let request = run.next_permission();

        let outcome = run.finish();

        assert_eq!(outcome.decisions(0), [&declined()], "{replaced:?}");
        assert!(request.reply.send(Decision::Allow).is_err());
        assert!(
            outcome
                .events
                .iter()
                .any(|event| matches!(event, AgentEvent::PermissionEnded(id) if *id == request.id))
        );
    }
}

#[test]
fn an_item_that_is_told_again_without_a_change_keeps_its_request() {
    let same_command = with(&command("inProgress"), "processId", json!("7"));
    for (item, again, asks) in [
        (patch("inProgress"), patch("inProgress"), asks_patch(0)),
        (
            command("inProgress"),
            same_command,
            asks_command(0, &json!({})),
        ),
    ] {
        let run = manual(&[
            starts(&item),
            asks,
            starts(&again),
            waits_answer(0),
            says("done"),
            ends("completed"),
        ])
        .start();
        let request = run.next_permission();
        // The run already read the item again.
        thread::sleep(Duration::from_millis(500));
        request.reply.send(Decision::Allow).expect("the run waits");

        assert_eq!(run.finish().decisions(0), [&accepted()]);
    }
}

/// The run cannot tell the user anything while nobody takes the event before, so the change waits unread when the
/// click arrives.
#[test]
fn a_change_that_already_arrived_is_read_before_the_click_is_answered() {
    let other_changes = json!([{ "path": "other", "kind": { "type": "delete" }, "diff": "" }]);
    let mut setup = manual(&[
        starts(&patch("inProgress")),
        asks_patch(0),
        tells("warning", &json!({ "message": "wait" })),
        starts(&with(&patch("inProgress"), "changes", other_changes)),
        waits_answer(0),
        says("done"),
        ends("completed"),
    ]);
    setup.waiting_events = 0;
    let run = setup.start();
    let request = run.next_permission();
    thread::sleep(Duration::from_millis(500));

    request.reply.send(Decision::Allow).expect("the run waits");

    assert_eq!(run.finish().decisions(0), [&declined()]);
}

#[test]
fn messages_that_never_stop_do_not_hold_the_click() {
    // As fast as possible, and slow enough for each one to be waited for.
    for pause_ms in [0, 10] {
        let message = &tells("something/new", &json!({}))["print"];
        let run = manual(&[
            starts(&command("inProgress")),
            asks_command(0, &json!({})),
            json!({ "print_forever": message, "pause_ms": pause_ms }),
            waits_answer(0),
            says("done"),
            ends("completed"),
        ])
        .start();
        let request = run.next_permission();
        let click = Instant::now();
        request.reply.send(Decision::Allow).expect("the run waits");

        let outcome = run.finish();

        assert_eq!(outcome.decisions(0), [&accepted()]);
        assert_eq!(outcome.result.as_deref(), Ok("done"));
        assert!(click.elapsed() < Duration::from_secs(8), "{pause_ms} ms");
    }
}

#[test]
fn a_cancel_denies_the_request_and_stops_the_turn() {
    let run = manual(&[starts(&command("inProgress")), asks_command(0, &json!({}))]).start();
    let _request = run.next_permission();

    run.cancel.cancel();

    let outcome = run.finish();
    assert_eq!(outcome.result, Err(AgentError::Cancelled));
    assert_eq!(outcome.decisions(0), [&declined()]);
    assert_eq!(
        outcome.params_of("turn/interrupt"),
        &json!({ "threadId": "thr_123", "turnId": "turn_456" })
    );
    assert!(
        outcome
            .methods()
            .ends_with(&["turn/interrupt", "end of input"])
    );
}

#[test]
fn a_process_that_dies_is_an_error() {
    let outcome = run_setup(manual(&[says("half"), json!({ "exit": true })]));

    assert_eq!(outcome.result, Err(AgentError::ExitedEarly));
}

#[test]
fn text_that_is_not_a_message_is_ignored_and_a_broken_message_is_not() {
    let noise = [
        json!({ "print_raw": "WARNING: something" }),
        tells("something/new", &json!({ "x": 1 })),
        json!({ "print": { "x": 1 } }),
        says("done"),
        ends("completed"),
    ];
    assert_eq!(run_setup(manual(&noise)).result.as_deref(), Ok("done"));

    let broken = [json!({ "print_raw": r#"{"method":"turn/completed","params":{"#})];
    let outcome = run_setup(manual(&broken));
    assert!(
        matches!(outcome.result, Err(AgentError::Protocol(_))),
        "{:?}",
        outcome.result
    );
}

#[test]
fn a_line_or_an_answer_that_is_too_long_is_an_error() {
    let long_line = json!({ "print_raw": "x".repeat(17 * 1024 * 1024) });
    let outcome = run_setup(manual(&[long_line]));
    assert_eq!(outcome.result, Err(AgentError::LineTooLong));

    let outcome = run_setup(manual(&[says(&"x".repeat(1024 * 1024 + 1))]));
    assert_eq!(outcome.result, Err(AgentError::AnswerTooLong));
}

#[test]
fn a_turn_that_failed_tells_why() {
    for (info, expected) in [
        (
            json!("usageLimitExceeded"),
            AgentError::LimitReached("the words of codex".to_owned()),
        ),
        (json!("unauthorized"), AgentError::LoginRequired),
        (
            json!({ "httpConnectionFailed": { "httpStatusCode": 503 } }),
            AgentError::Agent("the words of codex".to_owned()),
        ),
    ] {
        let outcome = run_setup(manual(&[says("half"), fails(&info)]));
        assert_eq!(outcome.result, Err(expected));
    }
    for status in ["interrupted", "something new"] {
        let outcome = run_setup(manual(&[says("half"), ends(status)]));
        assert!(outcome.result.is_err(), "{status}");
    }
}

#[test]
fn only_the_text_after_the_last_tool_is_the_answer() {
    let comment = completes(&json!({
        "type": "agentMessage", "id": "c", "text": "still working", "phase": "commentary",
    }));
    let outcome = run_setup(manual(&[
        says("APROVADO"),
        starts(&command("inProgress")),
        completes(&command("completed")),
        comment,
        says("first"),
        says("last"),
        ends("completed"),
    ]));

    assert_eq!(outcome.result.as_deref(), Ok("first\nlast"));
}

#[test]
fn a_lost_start_of_the_conversation_ends_only_a_read_only_task() {
    let steps = turn(&[
        completes(&json!({ "type": "contextCompaction", "id": "c" })),
        says("done"),
        ends("completed"),
    ]);

    assert_eq!(
        run_setup(read_only(&steps)).result,
        Err(AgentError::ContextLost)
    );
    let outcome = run_setup(Setup::new(&steps, AgentAccess::CanEdit, AgentMode::Manual));
    assert_eq!(outcome.result.as_deref(), Ok("done"));
    assert!(
        outcome
            .events
            .iter()
            .any(|event| matches!(event, AgentEvent::Notice(Notice::ContextSummarized)))
    );
}

#[test]
fn what_the_reviewer_of_codex_refuses_is_told_once() {
    let refusal = tells(
        "item/autoApprovalReview/completed",
        &json!({
            "targetItemId": "call1", "action": { "type": "command" },
            "review": { "status": "denied", "rationale": "too risky" },
        }),
    );
    let script = turn(&[
        starts(&command("inProgress")),
        refusal,
        completes(&command("declined")),
        says("done"),
        ends("completed"),
    ]);

    let outcome = run_setup(Setup::new(
        &script,
        AgentAccess::CanEdit,
        AgentMode::Automatic,
    ));

    assert_eq!(
        outcome.blocks(),
        [("command", &BlockReason::Agent("too risky".to_owned()))]
    );
}

/// A turn whose end this program does not understand must not wait forever.
#[test]
fn a_turn_that_is_over_without_a_known_end_is_an_error() {
    let mut script = turn(&[says("half")]);
    script["thread/read"] =
        json!([{ "result": { "thread": { "id": "thr_123", "status": { "type": "idle" } } } }]);
    let mut setup = read_only(&script);
    setup.silence_limit = Duration::from_secs(1);

    let outcome = run_setup(setup);

    assert!(
        matches!(&outcome.result, Err(AgentError::Protocol(reason)) if reason.contains("over")),
        "{:?}",
        outcome.result
    );
    assert!(
        outcome.trace.contains("!! the turn is over"),
        "{}",
        outcome.trace
    );
}

/// A slow command is not an error: Codex says that it still works.
#[test]
fn a_long_silence_of_a_codex_that_works_is_accepted() {
    let mut script = turn(&[starts(&command("inProgress"))]);
    let active = json!({ "result": { "thread": { "status": { "type": "active" } } } });
    script["thread/read"] = json!([active, says("done"), ends("completed")]);
    let mut setup = read_only(&script);
    setup.silence_limit = Duration::from_secs(1);

    assert_eq!(run_setup(setup).result.as_deref(), Ok("done"));
}

#[test]
fn a_request_may_wait_longer_than_the_silence_limit() {
    let mut setup = manual(&[
        asks_command(0, &json!({})),
        waits_answer(0),
        says("done"),
        ends("completed"),
    ]);
    setup.silence_limit = Duration::from_millis(300);
    let run = setup.start();
    let request = run.next_permission();

    thread::sleep(Duration::from_secs(1));
    request.reply.send(Decision::Allow).expect("the run waits");

    let outcome = run.finish();
    assert_eq!(outcome.result.as_deref(), Ok("done"));
    assert!(!outcome.methods().contains(&"thread/read"));
}

#[test]
fn tells_the_limits_after_the_answer() {
    let mut script = turn(&[says("done"), ends("completed")]);
    script["account/rateLimits/read"] = json!([{ "result": { "rateLimits": {
        "limitId": "codex",
        "primary": { "usedPercent": 25, "windowDurationMins": 300, "resetsAt": 1_730_947_200 },
        "secondary": null,
    } } }]);

    let outcome = run_setup(read_only(&script));

    let quota = outcome.events.iter().find_map(|event| match event {
        AgentEvent::Quota(windows) => Some(windows.as_slice()),
        _ => None,
    });
    assert_eq!(
        quota,
        Some(
            [QuotaWindow {
                kind: WindowKind::FiveHour,
                used_percent: 25,
                resets_at: Some(ResetTime::UnixSeconds(1_730_947_200)),
            }]
            .as_slice()
        )
    );
}

#[test]
fn limits_that_cannot_be_read_keep_the_answer() {
    let mut script = turn(&[says("done"), ends("completed")]);
    script["account/rateLimits/read"] = json!([{ "error": { "code": -32600, "message": "no" } }]);

    assert_eq!(run_setup(read_only(&script)).result.as_deref(), Ok("done"));
}

/// The whole path, and not only the trace alone: nothing that a person wrote or that identifies someone.
#[test]
fn the_trace_of_a_run_has_nothing_from_the_messages() {
    let secret = "sk-planted-1234";
    let mut script = turn(&[
        starts(
            &json!({ "type": "commandExecution", "id": secret, "command": secret,
            "status": "inProgress" }),
        ),
        asks_command(0, &json!({ "command": secret, "reason": secret })),
        waits_answer(0),
        says(secret),
        fails(&json!(secret)),
    ]);
    script["account/read"] =
        json!([{ "result": { "account": { "type": "chatgpt", "email": secret } } }]);
    let mut setup = Setup::new(&script, AgentAccess::CanEdit, AgentMode::Manual);
    setup.task.prompt = secret.to_owned();
    let folder = setup.folder.path().to_string_lossy().into_owned();
    let run = setup.start();
    drop(run.next_permission());

    let outcome = run.finish();

    let trace = outcome.trace;
    assert!(outcome.result.is_err());
    assert!(
        trace.contains("<- request item/commandExecution/requestApproval"),
        "{trace}"
    );
    for planted in [secret, "planted", folder.as_str(), "the words of codex"] {
        assert!(!trace.contains(planted), "{trace}");
    }
}
