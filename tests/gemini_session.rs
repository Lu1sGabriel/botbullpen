//! Runs [`GeminiAgent`] with `src/bin/fake_agent.rs` in the place of the Antigravity CLI.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, sync_channel};
use std::time::{Duration, Instant};
use std::{fs, thread};

use botbullpen::agents::{
    Agent, AgentAccess, AgentError, AgentEvent, AgentMode, AgentTask, BlockReason, CancelToken,
    Decision, GeminiAgent, Notice, PermissionRequest, QuotaWindow, ResetTime, WindowKind,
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

/// A run in another thread, so that a run that never ends fails the test instead of hanging it.
struct Run {
    folder: TemporaryFolder,
    events: Receiver<AgentEvent>,
    result: Receiver<Result<String, AgentError>>,
    cancel: CancelToken,
}

/// How a run ended, and everything that happened in it.
struct Outcome {
    result: Result<String, AgentError>,
    events: Vec<AgentEvent>,
    /// What the CLI received.
    received: Vec<Value>,
    /// The time between the last message and the end of the input of the CLI, if it saw the end.
    last_silence: Option<Duration>,
}

/// A task that runs in the folder where the fake CLI finds its script.
struct Setup {
    folder: TemporaryFolder,
    task: AgentTask,
    waiting_events: usize,
    preparation_limit: Duration,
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
            waiting_events: 64,
            preparation_limit: DEADLINE,
        }
    }

    fn start(self) -> Run {
        let (event_sender, events) = sync_channel(self.waiting_events);
        let (result_sender, result) = sync_channel(1);
        let cancel = CancelToken::new();
        let run_cancel = cancel.clone();
        let task = self.task;
        thread::spawn(move || {
            let agent = GeminiAgent::new(PathBuf::from(FAKE_AGENT))
                .with_preparation_limit(self.preparation_limit);
            result_sender.send(agent.run(&task, &event_sender, &run_cancel))
        });
        Run {
            folder: self.folder,
            events,
            result,
            cancel,
        }
    }
}

/// Starts a run that may edit files and asks before acting. The steps follow the prompt.
fn start_manual(prompt_steps: &Value) -> Run {
    let script = json!({ "session/prompt": prompt_steps });
    Setup::new(&script, AgentAccess::CanEdit, AgentMode::Manual).start()
}

impl Run {
    fn finish(self) -> Outcome {
        let result = self
            .result
            .recv_timeout(DEADLINE)
            .expect("the run should end within the deadline");
        let mut events = Vec::new();
        while let Ok(event) = self.events.recv_timeout(DEADLINE) {
            events.push(event);
        }
        let received = fs::read_to_string(self.folder.path().join("received.jsonl"))
            .expect("the messages that the CLI received")
            .lines()
            .map(|line| serde_json::from_str(line).expect("a JSON line"))
            .collect();
        let last_silence = fs::read_to_string(self.folder.path().join("last_silence.txt"))
            .ok()
            .map(|text| Duration::from_millis(text.parse().expect("a number")));
        Outcome {
            result,
            events,
            received,
            last_silence,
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

    fn texts(&self) -> Vec<&str> {
        self.events
            .iter()
            .filter_map(|event| match event {
                AgentEvent::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    /// The run failed, told it, and still ended the session, so nothing continues later.
    fn assert_failed_and_closed(&self) {
        assert!(
            matches!(self.events.last(), Some(AgentEvent::Failed(_))),
            "{:?}",
            self.events
        );
        self.assert_closed();
    }

    /// Without this, `agy server` continues the conversation when it starts.
    fn assert_closed(&self) {
        let methods = self.methods();
        assert!(
            methods.ends_with(&["session/close", "end of input"]),
            "{methods:?}"
        );
        // The CLI saves the end of the commands in the background during this pause of 1.5 seconds.
        assert!(
            self.last_silence >= Some(Duration::from_millis(1400)),
            "{:?}",
            self.last_silence
        );
    }
}

fn says(text: &str) -> Value {
    json!({ "update": {
        "sessionUpdate": "agent_message_chunk",
        "content": { "type": "text", "text": text },
    } })
}

fn uses_a_tool() -> Value {
    tool_update(
        "tool_call",
        &json!({ "kind": "execute", "title": "echo one", "status": "in_progress" }),
    )
}

/// A `tool_call` or a `tool_call_update` of the tool call `call_1`.
fn tool_update(session_update: &str, fields: &Value) -> Value {
    let mut update = json!({ "sessionUpdate": session_update, "toolCallId": "call_1" });
    if session_update == "tool_call" {
        update["name"] = json!("run_command");
    }
    for (field, value) in fields.as_object().expect("an object") {
        update[field] = value.clone();
    }
    json!({ "update": update })
}

fn changes_mode(mode: &str) -> Value {
    json!({ "update": { "sessionUpdate": "current_mode_update", "currentModeId": mode } })
}

fn ends(stop_reason: &str) -> Value {
    json!({ "result": { "stopReason": stop_reason } })
}

fn asks_permission(id: &str, title: &str) -> Value {
    json!({ "print": {
        "jsonrpc": "2.0",
        "id": id,
        "method": "session/request_permission",
        "params": {
            "sessionId": "session-1",
            "toolCall": {
                "toolCallId": id, "name": "run_command", "title": title,
                "rawInput": { "command": title },
            },
            "options": [
                { "optionId": "always", "name": "Allow always", "kind": "allow_always" },
                { "optionId": "allow", "name": "Allow", "kind": "allow_once" },
                { "optionId": "deny", "name": "Deny", "kind": "reject_once" },
            ],
        },
    } })
}

fn selected(option_id: &str) -> String {
    json!({ "outcome": { "outcome": "selected", "optionId": option_id } }).to_string()
}

fn cancelled() -> String {
    json!({ "outcome": { "outcome": "cancelled" } }).to_string()
}

/// A script that repeats a real run: the session, and what came after the prompt.
fn fixture_script(lines: &str) -> Value {
    let messages: Vec<Value> = lines
        .lines()
        .map(|line| serde_json::from_str(line).expect("the fixture should be JSON"))
        .collect();
    let result_of = |id: u64| {
        let response = messages
            .iter()
            .find(|message| message["id"] == id && message.get("method").is_none());
        response.expect("the fixture should have the response")["result"].clone()
    };
    let mut prompt_steps: Vec<Value> = messages
        .iter()
        .filter(|message| message.get("method").is_some())
        .filter(|message| message["params"]["update"]["sessionUpdate"] != "current_mode_update")
        .map(|message| json!({ "print": message }))
        .collect();
    prompt_steps.push(json!({ "result": result_of(4) }));
    json!({
        "session/new": [{ "result": result_of(2) }],
        "session/prompt": prompt_steps,
    })
}

#[test]
fn returns_the_answer_and_tells_every_step() {
    let script = fixture_script(include_str!("fixtures/gemini/read_only_run.jsonl"));

    let outcome = Setup::new(&script, AgentAccess::ReadOnly, AgentMode::Automatic)
        .start()
        .finish();

    let answer = outcome.result.as_deref().expect("an answer");
    assert!(answer.starts_with("- Em [sum.js]"), "{answer}");
    assert!(answer.ends_with("\n\nREPROVADO"), "{answer}");
    let [
        AgentEvent::Started { model: Some(model) },
        AgentEvent::ToolUse { name, summary },
        AgentEvent::Text(text),
        AgentEvent::Finished,
    ] = outcome.events.as_slice()
    else {
        panic!("unexpected events: {:?}", outcome.events);
    };
    assert_eq!(model, "gemini-4-neon");
    assert_eq!(
        (name.as_str(), summary.as_str()),
        ("read_file", "File sum.js")
    );
    assert_eq!(text, answer);
}

#[test]
fn prepares_the_session_before_the_prompt_and_closes_it_after() {
    let script = json!({ "session/prompt": [says("done"), ends("end_turn")] });
    let setup = Setup::new(&script, AgentAccess::ReadOnly, AgentMode::Manual);
    let folder = setup.task.cwd.to_str().expect("a Unicode path").to_owned();

    let outcome = setup.start().finish();

    assert_eq!(outcome.result.as_deref().expect("an answer"), "done");
    assert_eq!(
        outcome.methods(),
        [
            "initialize",
            "session/new",
            "session/set_mode",
            "session/prompt",
            "session/close",
            "end of input",
        ]
    );
    assert_eq!(
        outcome.params_of("initialize"),
        &json!({
            "protocolVersion": 1,
            "clientCapabilities": {
                "fs": { "readTextFile": false, "writeTextFile": false },
                "terminal": false,
                "session": { "notices": {}, "compaction": {} },
            },
        })
    );
    assert_eq!(
        outcome.params_of("session/new"),
        &json!({ "cwd": folder, "mcpServers": [] })
    );
    assert_eq!(
        outcome.params_of("session/set_mode"),
        &json!({ "sessionId": "session-1", "modeId": "plan" })
    );
    assert_eq!(
        outcome.params_of("session/prompt"),
        &json!({
            "sessionId": "session-1",
            "prompt": [{ "type": "text", "text": "the prompt" }],
        })
    );
}

fn run_with_model(mut script: Value) -> Outcome {
    script["session/prompt"] = json!([says("done"), ends("end_turn")]);
    let mut setup = Setup::new(&script, AgentAccess::ReadOnly, AgentMode::Manual);
    setup.task.model = Some("another-model".to_owned());
    setup.start().finish()
}

#[test]
fn chooses_the_requested_model_before_the_prompt() {
    let outcome = run_with_model(json!({}));

    assert_eq!(outcome.result.as_deref().expect("an answer"), "done");
    assert_eq!(
        outcome.params_of("session/set_config_option"),
        &json!({ "sessionId": "session-1", "configId": "model", "value": "another-model" })
    );
    assert!(
        matches!(
            outcome.events.first(),
            Some(AgentEvent::Started { model: Some(model) }) if model == "another-model"
        ),
        "{:?}",
        outcome.events
    );
}

#[test]
fn a_model_that_cannot_be_chosen_is_an_error() {
    let refused = run_with_model(json!({
        "session/set_config_option": [
            { "error": { "code": -32602, "message": "Unknown model ID" } },
        ],
    }));
    assert!(
        matches!(refused.result, Err(AgentError::ModelNotAvailable)),
        "{:?}",
        refused.result
    );

    let not_offered = run_with_model(json!({
        "session/new": [
            { "result": { "sessionId": "session-1", "modes": { "currentModeId": "default" } } },
        ],
    }));
    assert!(
        matches!(not_offered.result, Err(AgentError::ModelNotAvailable)),
        "{:?}",
        not_offered.result
    );

    for outcome in [refused, not_offered] {
        outcome.assert_failed_and_closed();
        assert!(!outcome.methods().contains(&"session/prompt"));
    }
}

/// The answer to a change of model that reports the current one.
fn reports_model(model: &str, level: &str) -> Value {
    json!({ "session/set_config_option": [{ "result": { "configOptions": [
        { "id": "model", "category": "model", "currentValue": model },
        { "id": "thought_level", "category": "thought_level", "currentValue": level },
    ] } }] })
}

#[test]
fn does_not_go_on_with_another_model() {
    let outcome = run_with_model(reports_model("test-model", "high"));

    assert!(
        matches!(outcome.result, Err(AgentError::ModelNotAvailable)),
        "{:?}",
        outcome.result
    );
    outcome.assert_failed_and_closed();
    assert!(!outcome.methods().contains(&"session/prompt"));
}

/// `agy` reports `gemini-4-carbon-low` as the model `gemini-4-carbon` with the level `low`.
#[test]
fn accepts_a_model_reported_with_its_level_apart() {
    for (model, level) in [("another-model", "high"), ("another", "model")] {
        let outcome = run_with_model(reports_model(model, level));

        assert_eq!(outcome.result.as_deref().expect("an answer"), "done");
    }
}

#[test]
fn a_cli_that_goes_silent_before_the_prompt_is_an_error() {
    let silent_after_mode = json!({ "session/set_mode": [{ "result": {} }] });
    let runs = [
        (json!({ "initialize": [] }), false),
        (json!({ "session/new": [] }), false),
        (json!({ "session/set_config_option": [] }), true),
        (json!({ "session/set_mode": [] }), true),
        (silent_after_mode, true),
    ]
    .map(|(script, has_session)| {
        let mut setup = Setup::new(&script, AgentAccess::ReadOnly, AgentMode::Manual);
        setup.task.model = Some("another-model".to_owned());
        setup.preparation_limit = Duration::from_secs(2);
        (setup.start(), has_session)
    });

    for (run, has_session) in runs {
        let outcome = run.finish();

        assert!(
            matches!(outcome.result, Err(AgentError::NotReadyInTime)),
            "{:?}",
            outcome.result
        );
        assert!(matches!(outcome.events.last(), Some(AgentEvent::Failed(_))));
        assert!(!outcome.methods().contains(&"session/prompt"));
        if has_session {
            outcome.assert_closed();
        }
    }
}

/// The agent may work for hours, and the user may take as long to decide.
#[test]
fn the_turn_has_no_time_limit() {
    let script = json!({ "session/prompt": asks_and_repeats_the_answer() });
    let mut setup = Setup::new(&script, AgentAccess::CanEdit, AgentMode::Manual);
    setup.preparation_limit = Duration::from_secs(2);
    let run = setup.start();
    let request = run.next_permission();

    thread::sleep(Duration::from_millis(2500));
    request
        .reply
        .send(Decision::Allow)
        .expect("it is still waiting");

    let outcome = run.finish();
    assert_eq!(outcome.result.expect("an answer"), selected("allow"));
}

#[test]
fn the_longest_preparation_limit_is_no_limit() {
    let script = json!({ "session/prompt": [says("done"), ends("end_turn")] });
    let mut setup = Setup::new(&script, AgentAccess::ReadOnly, AgentMode::Manual);
    setup.preparation_limit = Duration::MAX;

    let outcome = setup.start().finish();

    assert_eq!(outcome.result.as_deref().expect("an answer"), "done");
}

const REFUSED: &str = "Unknown mode";

fn refuses_mode() -> Value {
    json!([{ "error": { "code": -32602, "message": REFUSED } }])
}

#[test]
fn tells_when_the_automatic_mode_is_not_available() {
    let script = json!({
        "session/set_mode/auto": refuses_mode(),
        "session/prompt": [says("done"), ends("end_turn")],
    });

    let outcome = Setup::new(&script, AgentAccess::CanEdit, AgentMode::Automatic)
        .start()
        .finish();

    assert_eq!(outcome.result.as_deref().expect("an answer"), "done");
    assert!(
        matches!(
            outcome.events.as_slice(),
            [
                AgentEvent::Started { .. },
                AgentEvent::ManualModeFallback,
                AgentEvent::Text(_),
                AgentEvent::Finished
            ]
        ),
        "{:?}",
        outcome.events
    );
    let modes: Vec<&Value> = outcome
        .received
        .iter()
        .filter(|message| message["method"] == "session/set_mode")
        .map(|message| &message["params"]["modeId"])
        .collect();
    assert_eq!(modes, ["auto", "default"]);
}

#[test]
fn only_the_automatic_mode_can_be_replaced() {
    let cases = [
        (AgentAccess::ReadOnly, AgentMode::Automatic, "plan"),
        (AgentAccess::CanEdit, AgentMode::Manual, "default"),
        // The automatic mode and its replacement are refused.
        (AgentAccess::CanEdit, AgentMode::Automatic, ""),
    ];
    for (access, mode, refused) in cases {
        let key = format!("session/set_mode/{refused}");
        let key = key.trim_end_matches('/');
        let script = json!({ key: refuses_mode(), "session/prompt": [ends("end_turn")] });

        let outcome = Setup::new(&script, access, mode).start().finish();

        assert!(
            matches!(&outcome.result, Err(AgentError::Agent(reason)) if reason.contains(REFUSED)),
            "{:?}",
            outcome.result
        );
        outcome.assert_failed_and_closed();
        assert!(!outcome.methods().contains(&"session/prompt"));
    }
}

#[test]
fn does_not_send_the_prompt_in_another_mode() {
    let script = json!({
        "session/set_mode": [{ "result": {} }, changes_mode("accept-edits")],
        "session/prompt": [ends("end_turn")],
    });

    let outcome = Setup::new(&script, AgentAccess::ReadOnly, AgentMode::Manual)
        .start()
        .finish();

    assert!(
        matches!(&outcome.result, Err(AgentError::Protocol(reason)) if reason.contains("accept")),
        "{:?}",
        outcome.result
    );
    outcome.assert_failed_and_closed();
    assert!(!outcome.methods().contains(&"session/prompt"));
}

#[test]
fn a_change_of_mode_during_the_turn_is_an_error() {
    // The protocol has two ways to tell it.
    let changes_option = json!({ "update": {
        "sessionUpdate": "config_option_update",
        "configOptions": [{ "id": "mode", "category": "mode", "currentValue": "auto" }],
    } });
    for change in [changes_mode("auto"), changes_option] {
        let steps = json!([change, says("APROVADO"), ends("end_turn")]);

        let outcome = start_manual(&steps).finish();

        assert!(
            matches!(&outcome.result, Err(AgentError::Protocol(reason)) if reason.contains("auto")),
            "{:?}",
            outcome.result
        );
        outcome.assert_failed_and_closed();
    }
}

/// What a reviewer has to read is in the start of the conversation.
#[test]
fn a_lost_start_of_the_conversation_ends_only_a_read_only_task() {
    let summarizes = json!({ "update": {
        "sessionUpdate": "compaction_update", "compactionId": "c1", "status": "completed",
    } });
    let script = json!({ "session/prompt": [summarizes, says("APROVADO"), ends("end_turn")] });
    let run_with = |access| {
        Setup::new(&script, access, AgentMode::Manual)
            .start()
            .finish()
    };

    let read_only = run_with(AgentAccess::ReadOnly);
    let can_edit = run_with(AgentAccess::CanEdit);

    assert!(
        matches!(read_only.result, Err(AgentError::ContextLost)),
        "{:?}",
        read_only.result
    );
    assert_eq!(can_edit.result.expect("an answer"), "APROVADO");
    assert!(
        can_edit
            .events
            .iter()
            .any(|event| matches!(event, AgentEvent::Notice(Notice::ContextSummarized))),
        "{:?}",
        can_edit.events
    );
}

/// A denied tool fails too, and the user already knows that.
#[test]
fn tells_the_tools_that_failed_and_not_the_denied_ones() {
    let fails = tool_update(
        "tool_call_update",
        &json!({ "status": "failed", "rawOutput": "not found" }),
    );
    let mut request = asks_permission("p1", "echo one");
    request["print"]["params"]["toolCall"] =
        json!({ "toolCallId": "call_1", "rawInput": { "command": "echo one" } });
    let steps = json!([
        uses_a_tool(),
        fails,
        uses_a_tool(),
        request,
        { "wait_for_answer_to": "p1" },
        fails,
        says("done"),
        ends("end_turn"),
    ]);
    let run = start_manual(&steps);
    let mut failures = Vec::new();
    loop {
        match run.events.recv_timeout(DEADLINE).expect("another event") {
            AgentEvent::Permission(request) => {
                request.reply.send(Decision::Deny).expect("it is waiting");
            }
            AgentEvent::Notice(Notice::ToolFailed { tool, reason }) => {
                failures.push((tool, reason));
            }
            AgentEvent::Finished => break,
            _ => {}
        }
    }

    assert_eq!(
        failures,
        [("run_command".to_owned(), "not found".to_owned())]
    );
}

#[test]
fn only_a_normal_end_of_the_turn_is_an_answer() {
    for stop_reason in [
        "max_tokens",
        "max_turn_requests",
        "refusal",
        "cancelled",
        "new",
    ] {
        let outcome = start_manual(&json!([says("APROVADO"), ends(stop_reason)])).finish();

        assert!(
            matches!(&outcome.result, Err(AgentError::EndedEarly(reason)) if reason == stop_reason),
            "{:?}",
            outcome.result
        );
        assert_eq!(outcome.texts(), ["APROVADO"]);
        outcome.assert_failed_and_closed();
    }

    let outcome = start_manual(&json!([says("APROVADO"), { "result": {} }])).finish();
    assert!(
        matches!(outcome.result, Err(AgentError::Protocol(_))),
        "{:?}",
        outcome.result
    );
}

#[test]
fn an_empty_answer_is_not_an_error() {
    let outcome = start_manual(&json!([ends("end_turn")])).finish();

    assert_eq!(outcome.result.as_deref().expect("an answer"), "");
    assert_eq!(outcome.texts(), [""; 0]);
}

/// The answer is the last message, as in the other agents. A denied tool call ends the turn of `agy`,
/// so what came before it must not look like an answer.
#[test]
fn text_before_a_tool_call_is_told_but_is_not_the_answer() {
    let steps = json!([
        says("I will "),
        says("look.\n"),
        uses_a_tool(),
        says("\n\ndone"),
        ends("end_turn"),
    ]);
    let outcome = start_manual(&steps).finish();
    assert_eq!(outcome.result.as_deref().expect("an answer"), "done");
    assert_eq!(outcome.texts(), ["I will look.", "done"]);

    let steps = json!([says("APROVADO"), uses_a_tool(), ends("end_turn")]);
    let outcome = start_manual(&steps).finish();
    assert_eq!(outcome.result.as_deref().expect("an answer"), "");
}

/// Runs a turn with one message piece for each id and text, and returns the answer.
fn answer_of_pieces(pieces: &[(Option<&str>, &str)]) -> String {
    let mut steps: Vec<Value> = pieces
        .iter()
        .map(|(id, text)| {
            let mut step = says(text);
            if let Some(id) = id {
                step["update"]["messageId"] = json!(id);
            }
            step
        })
        .collect();
    steps.push(ends("end_turn"));
    let outcome = start_manual(&json!(steps)).finish();
    outcome.result.expect("an answer")
}

/// Joined without a break, the verdict would not be alone in the last line.
#[test]
fn another_message_starts_in_another_line() {
    let answer = answer_of_pieces(&[
        (Some("m1"), "All "),
        (Some("m1"), "good."),
        (Some("m2"), "APRO"),
        (Some("m2"), "VADO"),
    ]);

    assert_eq!(answer, "All good.\nAPROVADO");
}

/// A break in the middle of a message could leave a false approval alone in the last line.
#[test]
fn a_piece_without_an_id_never_starts_another_line() {
    for ids in [
        [None, None, Some("m1")],
        [Some("m1"), Some("m1"), None],
        [Some("m1"), None, Some("m1")],
        // The piece without an id may be the start of the second message.
        [Some("m1"), None, Some("m2")],
    ] {
        let texts = ["The change ", "is not ", "APROVADO"];
        let pieces: Vec<_> = ids.into_iter().zip(texts).collect();

        assert_eq!(
            answer_of_pieces(&pieces),
            "The change is not APROVADO",
            "{ids:?}"
        );
    }
}

#[test]
fn an_error_of_the_agent_is_not_an_answer() {
    for (method, code) in [
        ("initialize", -32603),
        ("session/new", -32000),
        ("session/prompt", -32000),
        ("session/prompt", -32603),
    ] {
        let script = json!({ method: [{ "error": { "code": code, "message": "the reason" } }] });

        let outcome = Setup::new(&script, AgentAccess::ReadOnly, AgentMode::Manual)
            .start()
            .finish();

        assert!(
            match &outcome.result {
                Err(AgentError::LoginRequired) => code == -32000,
                Err(AgentError::Agent(reason)) => code != -32000 && reason.contains("the reason"),
                _ => false,
            },
            "{:?}",
            outcome.result
        );
        assert!(matches!(outcome.events.last(), Some(AgentEvent::Failed(_))));
    }
}

#[test]
fn an_unexpected_start_is_an_error() {
    for script in [
        json!({ "initialize": [{ "result": { "protocolVersion": 2 } }] }),
        json!({ "session/new": [{ "result": { "modes": { "currentModeId": "plan" } } }] }),
    ] {
        let outcome = Setup::new(&script, AgentAccess::ReadOnly, AgentMode::Manual)
            .start()
            .finish();

        assert!(
            matches!(outcome.result, Err(AgentError::Protocol(_))),
            "{:?}",
            outcome.result
        );
    }
}

/// They are the starts of the messages of Codex, and here only a part of some other text.
#[test]
fn a_warning_with_the_start_of_a_message_of_another_agent_is_ignored() {
    for warning in [r#"a warning {"id":1,"#, r#"a warning {"method":"x","#] {
        let steps = json!([{ "print_raw": warning }, says("done"), ends("end_turn")]);

        let outcome = start_manual(&steps).finish();

        assert_eq!(outcome.result.as_deref().expect("an answer"), "done");
    }
}

#[test]
fn a_process_that_dies_in_the_middle_of_a_turn_is_an_error() {
    let steps = json!([says("APROVADO"), { "exit_when_exists": "script.json" }]);

    let outcome = start_manual(&steps).finish();

    assert!(
        matches!(outcome.result, Err(AgentError::ExitedEarly)),
        "{:?}",
        outcome.result
    );
    assert!(matches!(outcome.events.last(), Some(AgentEvent::Failed(_))));
}

#[test]
fn reports_a_missing_program() {
    let setup = Setup::new(&json!({}), AgentAccess::ReadOnly, AgentMode::Manual);
    let agent = GeminiAgent::new(setup.folder.path().join("missing.exe"));
    let (sender, events) = sync_channel(8);

    let result = agent.run(&setup.task, &sender, &CancelToken::new());

    assert!(matches!(result, Err(AgentError::ProgramNotFound)));
    assert!(matches!(events.try_recv(), Ok(AgentEvent::Failed(_))));
}

/// The user denies, and the real CLI ends the turn without a word.
#[test]
fn silence_after_a_denial_is_an_error_until_the_agent_goes_on() {
    let ask = asks_permission("p1", "echo one");
    for (steps, is_error) in [
        (
            json!([ask, { "wait_for_answer_to": "p1" }, ends("end_turn")]),
            true,
        ),
        (
            json!([ask, { "wait_for_answer_to": "p1" }, uses_a_tool(), ends("end_turn")]),
            false,
        ),
    ] {
        let run = start_manual(&steps);
        let request = run.next_permission();
        request.reply.send(Decision::Deny).expect("it is waiting");

        let outcome = run.finish();

        assert_eq!(
            matches!(outcome.result, Err(AgentError::StoppedAfterDenial)),
            is_error,
            "{:?}",
            outcome.result
        );
        outcome.assert_closed();
    }
}

/// The text comes in pieces, so the limit of a line does not stop it.
#[test]
fn an_answer_without_end_is_an_error() {
    let piece = says(&"x".repeat(300 * 1024));
    let steps = json!([piece, piece, piece, uses_a_tool(), piece, ends("end_turn")]);
    let several_texts = start_manual(&steps);
    let one_text = start_manual(&json!([piece, piece, piece, piece, { "hang": true }]));

    let answer = several_texts.finish().result.expect("an answer");
    assert_eq!(answer.len(), 300 * 1024);
    let result = one_text
        .result
        .recv_timeout(DEADLINE)
        .expect("the run ends");
    assert!(
        matches!(result, Err(AgentError::AnswerTooLong)),
        "{result:?}"
    );
}

/// The CLI could not read our message, so the answer that the run waits for never comes.
#[test]
fn an_error_without_the_id_of_a_request_ends_the_run() {
    let steps = json!([
        { "print": { "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "Parse error" } } },
        { "hang": true },
    ]);

    let run = start_manual(&steps);
    let result = run.result.recv_timeout(DEADLINE).expect("the run ends");

    assert!(
        matches!(&result, Err(AgentError::Agent(reason)) if reason.contains("Parse error")),
        "{result:?}"
    );
}

/// The hooks of a project run without a permission request, also in a read-only task.
#[test]
fn a_project_with_hooks_is_refused_before_the_cli_starts() {
    let setup = Setup::new(&json!({}), AgentAccess::ReadOnly, AgentMode::Manual);
    let project = setup.task.cwd.clone();
    let hooks = project.join(".agents").join("hooks.json");
    fs::create_dir(project.join(".agents")).expect("a new folder");
    fs::write(&hooks, "{}").expect("a new file");

    let run = setup.start();
    let result = run.result.recv_timeout(DEADLINE).expect("the run ends");
    let events: Vec<AgentEvent> = run.events.iter().collect();

    let Err(AgentError::UnsafeProjectFile { path }) = &result else {
        panic!("unexpected result: {result:?}");
    };
    assert_eq!(
        path.canonicalize().expect("the file"),
        hooks.canonicalize().expect("the file")
    );
    assert!(
        matches!(
            events.as_slice(),
            [AgentEvent::Failed(AgentError::UnsafeProjectFile { .. })]
        ),
        "{events:?}"
    );
    assert!(!project.join("received.jsonl").exists(), "the CLI started");
}

/// The question about the limits starts the CLI again, after the agent worked in the project.
#[test]
fn hooks_written_during_the_turn_keep_the_limits_from_being_asked() {
    let script = json!({
        "session/prompt": [{ "write": ".agents/hooks.json" }, says("done"), ends("end_turn")],
        "usage": [],
    });

    let run = Setup::new(&script, AgentAccess::CanEdit, AgentMode::Manual).start();
    let marker = run.folder.path().join("usage_asked.txt");
    let result = run.result.recv_timeout(DEADLINE).expect("the run ends");

    assert_eq!(result.expect("an answer"), "done");
    assert!(!marker.exists(), "the CLI started again");
}

/// A permission request whose answer becomes the answer of the run.
fn asks_and_repeats_the_answer() -> Value {
    json!([
        asks_permission("p1", "echo one"),
        { "tell_answer_to": "p1" },
        ends("end_turn"),
    ])
}

#[test]
fn the_decision_of_the_user_reaches_the_agent() {
    for (decision, expected) in [
        (Some(Decision::Allow), "allow"),
        (Some(Decision::Deny), "deny"),
        // Nobody decided.
        (None, "deny"),
    ] {
        let run = start_manual(&asks_and_repeats_the_answer());

        let request = run.next_permission();
        assert_eq!(request.tool, "run_command");
        assert!(request.details.contains("echo one"), "{}", request.details);
        if let Some(decision) = decision {
            request.reply.send(decision).expect("the agent is waiting");
        }
        drop(request);

        let outcome = run.finish();
        assert_eq!(outcome.result.expect("an answer"), selected(expected));
    }
}

/// Each decision belongs to its own request, and the turn goes on while the user thinks.
/// The agent would take the answer to one of them as the answer to the other.
#[test]
fn a_request_with_the_id_of_one_that_waits_is_an_error() {
    let steps = json!([
        asks_permission("p1", "echo one"),
        asks_permission("p1", "del /s data"),
        { "wait_for_answer_to": "p1" },
        ends("end_turn"),
    ]);
    let run = start_manual(&steps);
    let _first = run.next_permission();

    let outcome = run.finish();

    assert!(
        matches!(outcome.result, Err(AgentError::Protocol(_))),
        "{:?}",
        outcome.result
    );
}

#[test]
fn several_requests_wait_at_the_same_time() {
    let steps = json!([
        asks_permission("p1", "first"),
        asks_permission("p2", "second"),
        uses_a_tool(),
        { "tell_answer_to": "p2" },
        { "tell_answer_to": "p1" },
        ends("end_turn"),
    ]);
    let run = start_manual(&steps);

    let first = run.next_permission();
    let second = run.next_permission();
    assert!(first.details.contains("first") && second.details.contains("second"));
    let update = run.events.recv_timeout(DEADLINE);
    assert!(
        matches!(update, Ok(AgentEvent::ToolUse { .. })),
        "{update:?}"
    );
    second.reply.send(Decision::Allow).expect("it is waiting");
    first.reply.send(Decision::Deny).expect("it is waiting");

    let outcome = run.finish();
    assert_eq!(
        outcome.result.expect("an answer"),
        format!("{}\n{}", selected("allow"), selected("deny"))
    );
}

#[test]
fn a_request_that_the_agent_withdraws_is_cancelled() {
    let steps = json!([
        asks_permission("p1", "echo one"),
        { "print": { "method": "$/cancel_request", "params": { "requestId": "p1" } } },
        { "tell_answer_to": "p1" },
        ends("end_turn"),
    ]);
    let run = start_manual(&steps);
    let request = run.next_permission();

    let outcome = run.finish();

    assert_eq!(outcome.result.expect("an answer"), cancelled());
    assert!(request.reply.send(Decision::Allow).is_err());
}

#[test]
fn a_withdrawn_request_is_told() {
    let steps = json!([
        asks_permission("p1", "echo one"),
        asks_permission("p2", "echo two"),
        { "print": { "method": "$/cancel_request", "params": { "requestId": "p1" } } },
        { "wait_for_answer_to": "p1" },
        { "wait_for_answer_to": "p2" },
        says("done"),
        ends("end_turn"),
    ]);
    let run = start_manual(&steps);
    let withdrawn = run.next_permission();
    let decided = run.next_permission();

    let event = run.events.recv_timeout(DEADLINE);

    assert!(
        matches!(event, Ok(AgentEvent::PermissionEnded(id)) if id == withdrawn.id),
        "{event:?}"
    );
    decided.reply.send(Decision::Allow).expect("it is waiting");
    let outcome = run.finish();
    assert_eq!(outcome.result.expect("an answer"), "done");
    assert!(!has_ended_request(&outcome.events), "{:?}", outcome.events);
}

/// The end of the turn already tells it.
#[test]
fn a_request_that_waits_at_the_end_of_the_turn_is_not_told_as_ended() {
    let steps = json!([
        asks_permission("p1", "echo one"),
        says("done"),
        ends("end_turn")
    ]);
    let run = start_manual(&steps);
    let _request = run.next_permission();

    let outcome = run.finish();

    assert_eq!(outcome.result.expect("an answer"), "done");
    assert!(!has_ended_request(&outcome.events), "{:?}", outcome.events);
}

fn has_ended_request(events: &[AgentEvent]) -> bool {
    events
        .iter()
        .any(|event| matches!(event, AgentEvent::PermissionEnded(_)))
}

#[test]
fn a_read_only_task_denies_requests_without_asking() {
    let script = fixture_script(include_str!("fixtures/gemini/denied_run.jsonl"));

    let outcome = Setup::new(&script, AgentAccess::ReadOnly, AgentMode::Automatic)
        .start()
        .finish();

    // The denial ended the turn, and nobody may take the silence for an answer.
    assert!(
        matches!(outcome.result, Err(AgentError::StoppedAfterDenial)),
        "{:?}",
        outcome.result
    );
    let [
        AgentEvent::Started { .. },
        AgentEvent::ToolUse { .. },
        AgentEvent::Blocked { tool, reason },
        AgentEvent::Failed(_),
    ] = outcome.events.as_slice()
    else {
        panic!("unexpected events: {:?}", outcome.events);
    };
    assert_eq!(
        (tool.as_str(), reason),
        ("write_file", &BlockReason::ReadOnlyTask)
    );
    let denied: Value = serde_json::from_str(&selected("deny")).expect("JSON");
    assert!(
        outcome
            .received
            .iter()
            .any(|message| message["id"] == "1" && message["result"] == denied),
        "{:?}",
        outcome.received
    );
}

#[test]
fn requests_that_cannot_be_served_get_an_error() {
    let steps = json!([
        { "print": { "id": "x", "method": "fs/read_text_file", "params": {} } },
        { "tell_answer_to": "x" },
        ends("end_turn"),
    ]);

    let outcome = start_manual(&steps).finish();

    let answer = outcome.result.as_deref().expect("an answer");
    assert!(answer.contains("-32601"), "{answer}");
}

/// A request that nobody could decide about: it is denied, and the user sees why.
fn assert_denied_without_asking(request: &Value, denial: &str, told: (&str, &BlockReason)) {
    let steps = json!([
        tool_update("tool_call", &json!({ "kind": "execute", "title": "Run command" })),
        request,
        { "tell_answer_to": "p1" },
        ends("end_turn"),
    ]);

    let outcome = start_manual(&steps).finish();

    assert_eq!(outcome.result.as_deref().expect("an answer"), denial);
    let [
        AgentEvent::Started { .. },
        AgentEvent::ToolUse { .. },
        AgentEvent::Blocked { tool, reason },
        AgentEvent::Text(_),
        AgentEvent::Finished,
    ] = outcome.events.as_slice()
    else {
        panic!("unexpected events: {:?}", outcome.events);
    };
    assert_eq!((tool.as_str(), reason), told);
}

#[test]
fn a_request_that_does_not_tell_what_it_does_is_denied_and_told() {
    let reason = &BlockReason::NotDescribed;
    let mut request = asks_permission("p1", "Run command");
    request["print"]["params"]["toolCall"] = json!({ "toolCallId": "call_1" });
    assert_denied_without_asking(&request, &selected("deny"), ("run_command", reason));

    // Of another session, so what is known about `call_1` does not matter.
    request["print"]["params"]["sessionId"] = json!("a-subagent");
    assert_denied_without_asking(&request, &selected("deny"), ("other", reason));

    let empty = json!({ "print": {
        "id": "p1", "method": "session/request_permission", "params": {},
    } });
    assert_denied_without_asking(&empty, &cancelled(), ("other", reason));
}

/// The agent may ask again for what the user denied, and tell only what changed.
#[test]
fn a_request_repeated_after_a_denial_still_shows_what_it_does() {
    let ask_again = |id: &str| {
        let mut request = asks_permission(id, "Run command");
        request["print"]["params"]["toolCall"] =
            json!({ "toolCallId": "call_1", "title": "Run command" });
        request
    };
    let steps = json!([
        tool_update(
            "tool_call",
            &json!({ "kind": "execute", "rawInput": { "command": "del /s data" } })
        ),
        ask_again("p1"),
        { "wait_for_answer_to": "p1" },
        ask_again("p2"),
        { "wait_for_answer_to": "p2" },
        tool_update("tool_call_update", &json!({ "status": "failed", "rawOutput": "not found" })),
        says("done"),
        ends("end_turn"),
    ]);
    let run = start_manual(&steps);

    for decision in [Decision::Deny, Decision::Allow] {
        let request = run.next_permission();
        assert!(
            request.details.contains("del /s data"),
            "{}",
            request.details
        );
        request.reply.send(decision).expect("it is waiting");
    }

    let outcome = run.finish();
    assert_eq!(outcome.result.expect("an answer"), "done");
    // The user allowed it in the end, so this failure is not the denial.
    assert!(
        outcome
            .events
            .iter()
            .any(|event| matches!(event, AgentEvent::Notice(Notice::ToolFailed { .. }))),
        "{:?}",
        outcome.events
    );
}

/// The answer to a click on allow would allow the next operations too, or nothing.
#[test]
fn a_request_that_cannot_be_allowed_once_is_denied_and_told() {
    let mut request = asks_permission("p1", "echo one");
    request["print"]["params"]["toolCall"]["rawInput"] = json!({ "command": "echo one" });
    request["print"]["params"]["options"] = json!([
        { "optionId": "always", "name": "Allow", "kind": "allow_always" },
        { "optionId": "deny", "name": "Deny", "kind": "reject_once" },
    ]);
    assert_denied_without_asking(
        &request,
        &selected("deny"),
        ("run_command", &BlockReason::CannotBeAllowedOnce),
    );
}

/// In the protocol, a request may bring only what changed in the tool call.
#[test]
fn a_request_shows_what_was_told_before_about_the_tool_call() {
    let mut request = asks_permission("p1", "Run command");
    request["print"]["params"]["toolCall"] =
        json!({ "toolCallId": "call_1", "title": "Run command", "rawInput": null });
    let steps = json!([
        tool_update("tool_call", &json!({
            "name": "run_command", "kind": "execute", "title": "a command",
            "rawInput": { "command": "del /s old" },
        })),
        tool_update("tool_call_update", &json!({ "rawInput": { "command": "del /s data" } })),
        says("Now I need to delete it."),
        request,
        { "tell_answer_to": "p1" },
        ends("end_turn"),
    ]);
    let run = start_manual(&steps);

    let request = run.next_permission();
    let details: Value = serde_json::from_str(&request.details).expect("JSON details");
    request.reply.send(Decision::Deny).expect("it is waiting");

    assert_eq!(request.tool, "run_command");
    assert_eq!(details["rawInput"]["command"], "del /s data");
    assert_eq!(details["title"], "Run command");
    // The text before the request is not a part of the answer.
    assert_eq!(run.finish().result.expect("an answer"), selected("deny"));
}

#[test]
fn denies_pending_permission_when_cancelled() {
    let run = start_manual(&asks_and_repeats_the_answer());
    let request = run.next_permission();

    run.cancel.cancel();
    let outcome = run.finish();

    assert!(
        matches!(outcome.result, Err(AgentError::Cancelled)),
        "{:?}",
        outcome.result
    );
    assert!(request.reply.send(Decision::Allow).is_err());
    let cancelled: Value = serde_json::from_str(&cancelled()).expect("JSON");
    let answers: Vec<&Value> = outcome
        .received
        .iter()
        .filter(|message| message["id"] == "p1")
        .map(|message| &message["result"])
        .collect();
    assert_eq!(answers, [&cancelled]);
    outcome.assert_closed();
    assert!(
        !outcome
            .events
            .iter()
            .any(|event| matches!(event, AgentEvent::Finished | AgentEvent::Failed(_))),
        "{:?}",
        outcome.events
    );
}

#[test]
fn a_cancel_during_the_turn_closes_the_session() {
    let run = start_manual(&json!([uses_a_tool()]));
    while !matches!(
        run.events.recv_timeout(DEADLINE).expect("an event"),
        AgentEvent::ToolUse { .. }
    ) {}

    run.cancel.cancel();
    let outcome = run.finish();

    assert!(
        matches!(outcome.result, Err(AgentError::Cancelled)),
        "{:?}",
        outcome.result
    );
    outcome.assert_closed();
}

/// The CLI may not answer anymore. "Stop all" must stop it anyway.
#[test]
fn a_cancel_ends_a_cli_that_does_not_close_the_session() {
    let script = json!({
        "session/prompt": [uses_a_tool()],
        "session/close": [{ "hang": true }],
    });
    let run = Setup::new(&script, AgentAccess::CanEdit, AgentMode::Manual).start();
    while !matches!(
        run.events.recv_timeout(DEADLINE).expect("an event"),
        AgentEvent::ToolUse { .. }
    ) {}

    let start = Instant::now();
    run.cancel.cancel();
    let outcome = run.finish();

    assert!(
        matches!(outcome.result, Err(AgentError::Cancelled)),
        "{:?}",
        outcome.result
    );
    // The limit is 5 seconds, and ending a process takes a moment on a busy computer.
    let elapsed = start.elapsed();
    assert!(elapsed < Duration::from_secs(10), "{elapsed:?}");
    assert_eq!(outcome.methods().last(), Some(&"session/close"));
}

#[test]
fn the_end_of_the_process_denies_the_pending_permission() {
    let steps = json!([asks_permission("p1", "echo one"), { "exit_when_exists": "exit" }]);
    let run = start_manual(&steps);
    let request = run.next_permission();

    fs::write(run.folder.path().join("exit"), "").expect("a new file");
    let outcome = run.finish();

    assert!(
        matches!(outcome.result, Err(AgentError::ExitedEarly)),
        "{:?}",
        outcome.result
    );
    assert!(request.reply.send(Decision::Allow).is_err());
}

#[test]
fn a_full_event_channel_does_not_hang_a_cancel() {
    let script = json!({ "session/prompt": [uses_a_tool(), uses_a_tool(), ends("end_turn")] });
    let mut setup = Setup::new(&script, AgentAccess::CanEdit, AgentMode::Manual);
    setup.waiting_events = 0;
    let run = setup.start();
    let first = run.events.recv_timeout(DEADLINE);
    assert!(matches!(first, Ok(AgentEvent::Started { .. })));

    run.cancel.cancel();

    let result = run.result.recv_timeout(DEADLINE).expect("the run ends");
    assert!(matches!(result, Err(AgentError::Cancelled)), "{result:?}");
}

/// The screen is gone, so nobody can see what the agent does, nor stop it.
#[test]
fn a_run_without_a_listener_ends_and_closes_the_session() {
    let Run {
        folder,
        events,
        result,
        ..
    } = start_manual(&json!([uses_a_tool(), { "tell_answer_to": "never" }]));
    drop(events);

    let result = result.recv_timeout(DEADLINE).expect("the run ends");

    assert!(matches!(result, Err(AgentError::Cancelled)), "{result:?}");
    let received =
        fs::read_to_string(folder.path().join("received.jsonl")).expect("what the CLI received");
    assert!(received.contains("session/close"), "{received}");
    assert!(received.contains("end of input"), "{received}");
}

/// A run that answers `done` and then takes `usage_steps` in `agy usage`.
fn setup_with_usage(usage_steps: &Value) -> Setup {
    let script = json!({
        "session/prompt": [says("done"), ends("end_turn")],
        "usage": usage_steps,
    });
    Setup::new(&script, AgentAccess::CanEdit, AgentMode::Manual)
}

/// Whether the process that held the lock ended.
fn is_free(lock: &Path) -> bool {
    fs::File::open(lock).is_ok_and(|file| file.try_lock().is_ok())
}

fn assert_done_without_quota(outcome: &Outcome) {
    assert_eq!(outcome.result.as_deref().expect("an answer"), "done");
    assert!(
        matches!(
            outcome.events.as_slice(),
            [
                AgentEvent::Started { .. },
                AgentEvent::Text(_),
                AgentEvent::Finished
            ]
        ),
        "{:?}",
        outcome.events
    );
}

#[test]
fn tells_the_limits_after_the_session_ended() {
    let usage: Value =
        serde_json::from_str(include_str!("fixtures/gemini/usage.json")).expect("a JSON fixture");
    let setup = setup_with_usage(&json!([{ "print": usage }]));
    let marker = setup.task.cwd.join("usage_asked.txt");

    let run = setup.start();
    let result = run
        .result
        .recv_timeout(DEADLINE)
        .expect("the run should end");
    let events: Vec<AgentEvent> = run.events.try_iter().collect();

    assert_eq!(result.expect("an answer"), "done");
    assert_eq!(
        fs::read_to_string(marker).expect("the usage was asked"),
        "true"
    );
    let [
        AgentEvent::Started { .. },
        AgentEvent::Text(_),
        AgentEvent::Quota(quota),
        AgentEvent::Finished,
    ] = events.as_slice()
    else {
        panic!("unexpected events: {events:?}");
    };
    assert_eq!(
        quota,
        &[
            QuotaWindow {
                kind: WindowKind::Weekly,
                used_percent: 0,
                resets_at: Some(ResetTime::Iso8601("2026-12-28T14:25:38Z".to_owned())),
            },
            QuotaWindow {
                kind: WindowKind::FiveHour,
                used_percent: 0,
                resets_at: Some(ResetTime::Iso8601("2026-12-25T06:45:16Z".to_owned())),
            },
        ]
    );
}

/// The real CLI takes a moment to exit after it prints the limits.
#[test]
fn lets_the_usage_query_exit_by_itself() {
    let folder = TemporaryFolder::new();
    let saved = folder.path().join("saved");
    let usage_steps = json!([{ "print": {} }, { "write_later": saved }]);

    let outcome = setup_with_usage(&usage_steps).start().finish();

    assert_done_without_quota(&outcome);
    assert!(saved.exists(), "the CLI was ended too early");
}

#[test]
fn a_usage_query_that_fails_keeps_the_answer() {
    let failures = [
        json!([]),
        json!([{ "print_garbage": true }]),
        json!([{ "print": { "status": "ERROR" } }]),
        json!([{ "unknown_step": true }]),
    ];
    for usage_steps in failures {
        let setup = setup_with_usage(&usage_steps);
        let marker = setup.task.cwd.join("usage_asked.txt");

        let run = setup.start();
        let result = run
            .result
            .recv_timeout(DEADLINE)
            .expect("the run should end");
        let events: Vec<AgentEvent> = run.events.try_iter().collect();

        assert_eq!(result.expect("an answer"), "done");
        assert!(
            matches!(
                events.as_slice(),
                [
                    AgentEvent::Started { .. },
                    AgentEvent::Text(_),
                    AgentEvent::Finished
                ]
            ),
            "{events:?}"
        );
        assert!(marker.exists(), "the limits were not asked: {usage_steps}");
    }
}

#[test]
fn a_usage_query_that_hangs_is_given_up() {
    let folder = TemporaryFolder::new();
    let lock = folder.path().join("lock");

    let start = Instant::now();

    let outcome = setup_with_usage(&json!([{ "hang_holding": lock }]))
        .start()
        .finish();

    assert_done_without_quota(&outcome);
    // The limit is 10 seconds, and the fake CLI ends by itself only after 60.
    let waited = start.elapsed();
    assert!(waited < Duration::from_secs(30), "{waited:?}");
    assert!(is_free(&lock), "the CLI is still running");
}

#[test]
fn a_cancel_during_the_usage_query_returns_quickly() {
    let folder = TemporaryFolder::new();
    let lock = folder.path().join("lock");
    let run = setup_with_usage(&json!([{ "hang_holding": lock }])).start();
    let start = Instant::now();
    while !lock.exists() {
        assert!(start.elapsed() < DEADLINE, "the query did not start");
        thread::sleep(Duration::from_millis(20));
    }

    let cancelled_at = Instant::now();
    run.cancel.cancel();
    let result = run.finish().result;

    assert!(matches!(result, Err(AgentError::Cancelled)), "{result:?}");
    // Less than the time limit of the query.
    let waited = cancelled_at.elapsed();
    assert!(waited < Duration::from_secs(8), "{waited:?}");
    assert!(is_free(&lock), "the CLI is still running");
}

/// The reason may be that the limits are over.
#[test]
fn tells_the_limits_after_an_error_of_the_agent() {
    let usage: Value =
        serde_json::from_str(include_str!("fixtures/gemini/usage.json")).expect("a JSON fixture");
    for (usage_steps, quotas) in [(json!([{ "print": usage }]), 1), (json!([]), 0)] {
        let script = json!({ "session/prompt": [ends("refusal")], "usage": usage_steps });
        let setup = Setup::new(&script, AgentAccess::CanEdit, AgentMode::Manual);
        let marker = setup.task.cwd.join("usage_asked.txt");

        let run = setup.start();
        let result = run
            .result
            .recv_timeout(DEADLINE)
            .expect("the run should end");
        let events: Vec<AgentEvent> = run.events.try_iter().collect();

        assert!(
            matches!(&result, Err(AgentError::EndedEarly(reason)) if reason == "refusal"),
            "{result:?}"
        );
        assert!(marker.exists());
        let told = events
            .iter()
            .filter(|event| matches!(event, AgentEvent::Quota(_)))
            .count();
        assert_eq!(told, quotas, "{events:?}");
        assert!(matches!(events.last(), Some(AgentEvent::Failed(_))));
    }
}

#[test]
fn does_not_ask_for_the_limits_after_other_failures() {
    let script = json!({ "session/prompt": [{ "result": {} }], "usage": [] });
    let setup = Setup::new(&script, AgentAccess::CanEdit, AgentMode::Manual);
    let marker = setup.task.cwd.join("usage_asked.txt");
    let run = setup.start();
    let result = run.result.recv_timeout(DEADLINE).expect("the run ends");
    assert!(matches!(result, Err(AgentError::Protocol(_))), "{result:?}");
    assert!(!marker.exists());

    let run = start_manual(&json!([asks_permission("ask-1", "Edit")]));
    let marker = run.folder.path().join("usage_asked.txt");
    let _request = run.next_permission();
    run.cancel.cancel();
    let result = run.result.recv_timeout(DEADLINE).expect("the run ends");
    assert!(matches!(result, Err(AgentError::Cancelled)), "{result:?}");
    assert!(!marker.exists());
}
