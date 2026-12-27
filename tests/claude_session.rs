//! Runs [`ClaudeAgent`] with `src/bin/fake_agent.rs` in the place of the Claude Code CLI.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, sync_channel};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use botbullpen::agents::{
    Agent, AgentAccess, AgentError, AgentEvent, AgentMode, AgentTask, BlockReason, CancelToken,
    ClaudeAgent, Decision, Notice, PermissionRequest, QuotaWindow, ResetTime, WindowKind,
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
    events: Receiver<AgentEvent>,
    result: Receiver<Result<String, AgentError>>,
    cancel: CancelToken,
}

fn task(steps: &Value, access: AgentAccess, mode: AgentMode) -> AgentTask {
    AgentTask {
        prompt: steps.to_string(),
        cwd: env::temp_dir(),
        model: None,
        access,
        mode,
        use_mcp_servers: false,
    }
}

fn start(task: AgentTask, waiting_events: usize) -> Run {
    start_agent(
        ClaudeAgent::new(PathBuf::from(FAKE_AGENT)),
        task,
        waiting_events,
    )
}

fn start_agent(agent: ClaudeAgent, task: AgentTask, waiting_events: usize) -> Run {
    let (event_sender, events) = sync_channel(waiting_events);
    let (result_sender, result) = sync_channel(1);
    let cancel = CancelToken::new();
    let run_cancel = cancel.clone();
    thread::spawn(move || result_sender.send(agent.run(&task, &event_sender, &run_cancel)));
    Run {
        events,
        result,
        cancel,
    }
}

/// Starts a run that may edit files and asks before acting.
fn start_manual(steps: &Value) -> Run {
    start(task(steps, AgentAccess::CanEdit, AgentMode::Manual), 64)
}

impl Run {
    fn result(&self) -> Result<String, AgentError> {
        self.result
            .recv_timeout(DEADLINE)
            .expect("the run should end within the deadline")
    }

    /// The result, and every event that nobody received before.
    ///
    /// The events end only when nothing of the run is left.
    fn finish(self) -> (Result<String, AgentError>, Vec<AgentEvent>) {
        let result = self.result();
        let mut events = Vec::new();
        while let Ok(event) = self.events.recv_timeout(DEADLINE) {
            events.push(event);
        }
        (result, events)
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

fn started(permission_mode: &str) -> Value {
    json!({ "print": {
        "type": "system", "subtype": "init", "model": "test", "permissionMode": permission_mode,
        "claude_code_version": "2.1.358",
    } })
}

fn says(text: &str) -> Value {
    json!({ "print": {
        "type": "assistant", "message": { "content": [{ "type": "text", "text": text }] },
    } })
}

fn answers(text: &str) -> Value {
    json!({ "print": {
        "type": "result", "subtype": "success", "is_error": false, "result": text,
    } })
}

fn is_denied(reason: &str) -> Value {
    json!({ "print": {
        "type": "system", "subtype": "permission_denied", "tool_name": "Write",
        "decision_reason": reason, "message": reason,
    } })
}

fn write_request() -> Value {
    json!({
        "hook_event_name": "PermissionRequest",
        "tool_name": "Write",
        "tool_input": { "file_path": "a.txt", "content": "text" },
    })
}

fn fixture_steps(lines: &str) -> Value {
    lines
        .lines()
        .map(|line| {
            let message: Value = serde_json::from_str(line).expect("the fixture should be JSON");
            json!({ "print": message })
        })
        .collect()
}

fn texts(events: &[AgentEvent]) -> Vec<&str> {
    events
        .iter()
        .filter_map(|event| match event {
            AgentEvent::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn blocked(events: &[AgentEvent]) -> Vec<(&str, &BlockReason)> {
    events
        .iter()
        .filter_map(|event| match event {
            AgentEvent::Blocked { tool, reason } => Some((tool.as_str(), reason)),
            _ => None,
        })
        .collect()
}

/// The fake CLI keeps running after the answer, as the real one does.
#[test]
fn returns_the_answer_and_tells_every_step() {
    let steps = fixture_steps(include_str!("fixtures/claude/read_only_run.jsonl"));
    let run = start(
        task(&steps, AgentAccess::ReadOnly, AgentMode::Automatic),
        64,
    );

    let (result, events) = run.finish();

    assert_eq!(result.expect("an answer"), "pineapple");
    let [
        AgentEvent::Started { model: Some(model) },
        AgentEvent::Text(first),
        AgentEvent::ToolUse { name, summary },
        AgentEvent::Quota(quota),
        AgentEvent::Text(second),
        AgentEvent::Finished,
    ] = events.as_slice()
    else {
        panic!("unexpected events: {events:?}");
    };
    assert_eq!(model, "claude-haiku-5-5");
    assert_eq!(first, "Vou ler o arquivo note.txt na pasta atual.");
    assert_eq!(
        (name.as_str(), summary.as_str()),
        ("Read", r"C:\project\note.txt")
    );
    assert_eq!(second, "pineapple");
    assert_eq!(
        quota,
        &[QuotaWindow {
            kind: WindowKind::Weekly,
            used_percent: 42,
            resets_at: Some(ResetTime::UnixSeconds(1_800_000_000)),
        }]
    );
}

#[test]
fn starts_the_cli_in_the_folder_of_the_task_with_its_arguments() {
    let folder = TemporaryFolder::new();
    let steps = json!([started("default"), { "describe": true }, answers("done")]);
    let run = start(
        AgentTask {
            cwd: folder.path().to_owned(),
            model: Some("haiku".to_owned()),
            ..task(&steps, AgentAccess::ReadOnly, AgentMode::Manual)
        },
        64,
    );

    let (result, events) = run.finish();

    assert_eq!(result.expect("an answer"), "done");
    let description: Value = serde_json::from_str(texts(&events)[0]).expect("a description");
    let reported = description["folder"].as_str().expect("a folder");
    assert_eq!(
        Path::new(reported).canonicalize().expect("the folder"),
        folder.path().canonicalize().expect("the folder")
    );
    let arguments = description["arguments"].to_string();
    assert!(arguments.contains(r#""--model","haiku""#), "{arguments}");
    assert!(
        arguments.contains(r#""--tools","Read,Glob,Grep""#),
        "{arguments}"
    );
    assert!(!arguments.contains("describe"), "the prompt is an argument");
}

#[test]
fn tells_when_the_automatic_mode_is_not_available() {
    let steps = json!([started("default"), answers("done")]);
    let run = start(task(&steps, AgentAccess::CanEdit, AgentMode::Automatic), 64);

    let (result, events) = run.finish();

    assert_eq!(result.expect("an answer"), "done");
    assert!(
        matches!(
            events.as_slice(),
            [
                AgentEvent::Started { .. },
                AgentEvent::ManualModeFallback,
                AgentEvent::Finished
            ]
        ),
        "{events:?}"
    );
}

#[test]
fn stops_when_the_permission_mode_is_not_the_requested_one() {
    let cases = [
        (AgentAccess::CanEdit, AgentMode::Manual, "auto"),
        (AgentAccess::CanEdit, AgentMode::Manual, "bypassPermissions"),
        (AgentAccess::ReadOnly, AgentMode::Automatic, "auto"),
        (AgentAccess::CanEdit, AgentMode::Automatic, "acceptEdits"),
        (
            AgentAccess::CanEdit,
            AgentMode::Automatic,
            "bypassPermissions",
        ),
    ];
    for (access, mode, reported) in cases {
        let steps = json!([started(reported), answers("done")]);

        let (result, events) = start(task(&steps, access, mode), 64).finish();

        assert!(
            matches!(&result, Err(AgentError::Protocol(reason)) if reason.contains(reported)),
            "{result:?}"
        );
        assert!(
            matches!(events.as_slice(), [AgentEvent::Failed(_)]),
            "{events:?}"
        );
    }
}

/// The CLI tells its version after it gets the prompt and before the turn starts.
#[test]
fn a_version_that_is_not_accepted_ends_the_run_before_the_turn() {
    for version in [json!("2.1.294"), json!(null), json!("newest")] {
        let setup = UsageSetup::new(&json!([]));
        let lock = setup.project.path().join("lock");
        let mut init = started("default");
        init["print"]["claude_code_version"] = version.clone();
        let steps = json!([init, { "hang_holding": lock }]);

        let (result, events) = setup.start(&steps).finish();

        let expected = AgentError::UnsupportedVersion {
            found: version.as_str().map(str::to_owned),
            minimum: "2.1.295",
        };
        assert_eq!(result, Err(expected.clone()));
        assert!(
            matches!(events.as_slice(), [AgentEvent::Failed(error)] if *error == expected),
            "{events:?}"
        );
        // It may end before it takes the lock.
        assert!(!lock.exists() || is_free(&lock), "the CLI is still running");
        assert!(!setup.marker().exists(), "the limits were asked");
    }
}

/// Without the first message, nobody knows which permission mode the answer was made in.
#[test]
fn an_answer_without_a_confirmed_permission_mode_is_an_error() {
    let steps = json!([says("text"), answers("APROVADO")]);

    let (result, events) = start_manual(&steps).finish();

    assert!(matches!(result, Err(AgentError::Protocol(_))), "{result:?}");
    assert!(matches!(events.last(), Some(AgentEvent::Failed(_))));
}

#[test]
fn an_error_result_is_not_an_answer() {
    let steps = fixture_steps(include_str!("fixtures/claude/failed_run.jsonl"));

    let (result, events) = start_manual(&steps).finish();

    assert!(
        matches!(result, Err(AgentError::ModelNotAvailable)),
        "{result:?}"
    );
    assert!(matches!(events.last(), Some(AgentEvent::Failed(_))));
}

/// The CLI keeps running after the result, so a result that is skipped would hang the run.
#[test]
fn a_result_that_cannot_be_read_ends_the_run() {
    let broken = r#"{"type":"result","subtype":"success","is_error":false,"result":"APROVADO"#;
    let steps = json!([started("default"), { "print_raw": broken }]);

    let (result, _) = start_manual(&steps).finish();

    assert!(matches!(result, Err(AgentError::Protocol(_))), "{result:?}");
}

/// They are the starts of the messages of Codex, and here only a part of some other text.
#[test]
fn a_warning_with_the_start_of_a_message_of_another_agent_is_ignored() {
    let line = r#"{"type":"result","subtype":"success","is_error":false,"result":"done"}"#;
    for warning in [r#"a warning {"id":1,"#, r#"a warning {"method":"x","#] {
        let steps = json!([started("default"), { "print_raw": warning }, { "print_raw": line }]);

        let (result, _) = start_manual(&steps).finish();

        assert_eq!(result.expect("an answer"), "done");
    }
}

/// Claude cuts long texts, and the cut may leave half of an emoji.
#[test]
fn half_of_a_character_does_not_end_the_run() {
    let line = r#"{"type":"result","subtype":"success","is_error":false,"result":"cut \ud83d"}"#;
    let steps = json!([started("default"), { "print_raw": line }]);

    let (result, _) = start_manual(&steps).finish();

    assert_eq!(result.expect("an answer"), "cut \u{fffd}");
}

#[test]
fn a_refused_or_cut_turn_is_not_an_answer() {
    for (field, reason) in [
        ("stop_reason", "refusal"),
        ("stop_reason", "max_tokens"),
        ("terminal_reason", "hook_stopped"),
    ] {
        let mut last = answers("APROVADO");
        last["print"][field] = json!(reason);

        let (result, _) = start_manual(&json!([started("default"), last])).finish();

        assert!(
            matches!(&result, Err(AgentError::EndedEarly(found)) if found == reason),
            "{result:?}"
        );
    }
}

fn summarizes_the_context() -> Value {
    json!({ "print": {
        "type": "system", "subtype": "compact_boundary",
        "compact_metadata": { "trigger": "auto", "pre_tokens": 180_000 },
    } })
}

/// The text that a reviewer has to read is in the start of the conversation.
#[test]
fn a_read_only_task_that_lost_the_start_of_its_text_has_no_answer() {
    let steps = json!([
        started("default"),
        summarizes_the_context(),
        answers("APROVADO")
    ]);

    let (result, _) = start(task(&steps, AgentAccess::ReadOnly, AgentMode::Manual), 64).finish();

    assert!(matches!(result, Err(AgentError::ContextLost)), "{result:?}");
}

#[test]
fn a_task_that_edits_goes_on_after_a_summary_and_tells_it() {
    let steps = json!([
        started("default"),
        summarizes_the_context(),
        answers("done")
    ]);

    let (result, events) = start_manual(&steps).finish();

    assert_eq!(result.expect("an answer"), "done");
    assert!(
        events
            .iter()
            .any(|event| matches!(event, AgentEvent::Notice(Notice::ContextSummarized))),
        "{events:?}"
    );
}

#[test]
fn a_process_that_dies_in_the_middle_of_a_turn_is_an_error() {
    let steps = json!([started("default"), says("APROVADO"), { "exit": true }]);

    let (result, events) = start_manual(&steps).finish();

    assert!(matches!(result, Err(AgentError::ExitedEarly)), "{result:?}");
    assert!(matches!(events.last(), Some(AgentEvent::Failed(_))));
}

/// The error output may repeat the arguments, where the address of the hook is.
#[test]
fn the_error_output_explains_an_early_exit_without_the_secret() {
    let steps = json!([started("default"), { "complain_about_arguments": true }, { "exit": true }]);

    let (result, _) = start_manual(&steps).finish();

    let Err(AgentError::ExitedWithError(reason)) = &result else {
        panic!("unexpected result: {result:?}");
    };
    assert!(reason.contains("unknown option: -p"), "{reason}");
    assert!(reason.contains("/<hidden>"), "{reason}");
}

/// The result says only in words what the message before it says with a category.
#[test]
fn the_category_of_a_failed_request_chooses_the_error() {
    let failed_request = json!({ "print": {
        "type": "assistant", "error": "rate_limit", "parent_tool_use_id": null,
        "message": { "content": [{ "type": "text", "text": "Limit reached, resets 3pm" }] },
    } });
    let reason = "Limit reached, resets 3pm";

    let steps = json!([started("default"), failed_request, fails_with(reason)]);
    let (limited, _) = start_manual(&steps).finish();
    let steps = json!([
        started("default"),
        failed_request,
        says("going on"),
        fails_with("boom")
    ]);
    let (other, _) = start_manual(&steps).finish();

    assert!(
        matches!(&limited, Err(AgentError::LimitReached(told)) if told == reason),
        "{limited:?}"
    );
    assert!(
        matches!(&other, Err(AgentError::Agent(told)) if told == "boom"),
        "{other:?}"
    );
}

#[test]
fn reports_a_missing_program() {
    let folder = TemporaryFolder::new();
    let agent = ClaudeAgent::new(folder.path().join("missing.exe"));
    let task = task(&json!([]), AgentAccess::ReadOnly, AgentMode::Manual);
    let (sender, events) = sync_channel(8);

    let result = agent.run(&task, &sender, &CancelToken::new());

    assert!(matches!(result, Err(AgentError::ProgramNotFound)));
    assert!(matches!(
        events.try_recv(),
        Ok(AgentEvent::Failed(AgentError::ProgramNotFound))
    ));
}

#[test]
fn the_decision_of_the_user_reaches_the_agent() {
    for (decision, expected) in [(Decision::Allow, "allow"), (Decision::Deny, "deny")] {
        let steps = json!([
            started("default"),
            { "ask_permission": write_request() },
            answers("done"),
        ]);
        let run = start_manual(&steps);

        let request = run.next_permission();
        assert_eq!(request.tool, "Write");
        assert!(request.details.contains("a.txt") && request.details.contains("text"));
        request.reply.send(decision).expect("the agent is waiting");
        let (result, events) = run.finish();

        assert_eq!(result.expect("an answer"), "done");
        assert_eq!(texts(&events), [expected]);
    }
}

#[test]
fn a_read_only_task_blocks_requests_and_tells_it_once() {
    let steps = json!([
        started("default"),
        { "ask_permission": write_request() },
        is_denied("This task is read-only."),
        answers("done"),
    ]);
    let run = start(
        task(&steps, AgentAccess::ReadOnly, AgentMode::Automatic),
        64,
    );

    let (result, events) = run.finish();

    assert_eq!(result.expect("an answer"), "done");
    assert_eq!(texts(&events), ["deny"]);
    assert_eq!(blocked(&events), [("Write", &BlockReason::ReadOnlyTask)]);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, AgentEvent::Permission(_)))
    );
}

#[test]
fn tells_what_the_agent_blocked_but_not_what_the_user_denied() {
    let steps = json!([
        started("default"),
        is_denied("The user denied this request."),
        is_denied("Too risky"),
        answers("done"),
    ]);

    let (_, events) = start_manual(&steps).finish();

    let reason = BlockReason::Agent("Too risky".to_owned());
    assert_eq!(blocked(&events), [("Write", &reason)]);
}

/// A refusal by a rule may come only as the result of the tool, and then the tool looks like one that
/// worked.
#[test]
fn tells_the_tools_that_failed_and_not_the_denied_ones() {
    let uses = |id: &str, name: &str| {
        json!({ "print": { "type": "assistant", "message": { "content": [
            { "type": "tool_use", "id": id, "name": name, "input": {} },
        ] } } })
    };
    let fails = |id: &str| {
        json!({ "print": { "type": "user", "message": { "content": [
            { "type": "tool_result", "tool_use_id": id, "is_error": true,
              "content": "x".repeat(600) },
        ] } } })
    };
    let mut denied = is_denied("The user denied this request.");
    denied["print"]["tool_use_id"] = json!("2");
    let steps = json!([
        started("default"),
        uses("1", "Read"),
        uses("2", "Write"),
        denied,
        fails("2"),
        fails("1"),
        fails("1"),
        answers("done"),
    ]);

    let (_, events) = start_manual(&steps).finish();

    let failures: Vec<(&str, usize)> = events
        .iter()
        .filter_map(|event| match event {
            AgentEvent::Notice(Notice::ToolFailed { tool, reason }) => {
                Some((tool.as_str(), reason.len()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(failures, [("Read", 500)]);
}

#[test]
fn a_change_of_mode_during_the_turn_is_an_error() {
    let status = |mode: Value| json!({ "print": { "type": "system", "subtype": "status", "permissionMode": mode } });
    let run_with = |mode: Value| {
        let steps = json!([started("default"), status(mode), answers("done")]);
        start_manual(&steps).finish().0
    };

    for same in [json!("default"), json!(null)] {
        assert_eq!(run_with(same).expect("an answer"), "done");
    }
    let changed = run_with(json!("bypassPermissions"));
    assert!(
        matches!(&changed, Err(AgentError::Protocol(reason)) if reason.contains("bypass")),
        "{changed:?}"
    );
}

#[test]
fn a_cancel_denies_the_pending_permission_and_ends_the_run() {
    let steps = json!([
        started("default"),
        { "ask_permission": write_request() },
        answers("done"),
    ]);
    let run = start_manual(&steps);
    let request = run.next_permission();

    run.cancel.cancel();
    let (result, events) = run.finish();

    assert!(matches!(result, Err(AgentError::Cancelled)), "{result:?}");
    assert!(request.reply.send(Decision::Allow).is_err());
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, AgentEvent::Finished | AgentEvent::Failed(_))),
        "{events:?}"
    );
}

#[test]
fn the_end_of_the_process_denies_the_pending_permission() {
    let folder = TemporaryFolder::new();
    let signal = folder.path().join("exit");
    let steps = json!([
        started("default"),
        { "ask_permission_and_exit_when_exists": { "input": write_request(), "path": signal } },
    ]);
    let run = start_manual(&steps);
    let request = run.next_permission();

    fs::write(&signal, "").expect("a new file");
    let (result, _) = run.finish();

    assert!(matches!(result, Err(AgentError::ExitedEarly)), "{result:?}");
    assert!(request.reply.send(Decision::Allow).is_err());
}

#[test]
fn a_request_that_the_cli_gave_up_on_is_told_while_the_run_goes_on() {
    let folder = TemporaryFolder::new();
    let (give_up, answer) = (folder.path().join("give up"), folder.path().join("answer"));
    let steps = json!([
        started("default"),
        { "open_permission": write_request() },
        { "wait_for_file": give_up },
        { "give_up_permission": true },
        { "wait_for_file": answer },
        answers("done"),
    ]);
    let run = start_manual(&steps);
    let request = run.next_permission();

    fs::write(&give_up, "").expect("a new file");

    let event = run.events.recv_timeout(DEADLINE);
    assert!(
        matches!(event, Ok(AgentEvent::PermissionEnded(id)) if id == request.id),
        "{event:?}"
    );
    assert!(request.reply.send(Decision::Allow).is_err());
    fs::write(&answer, "").expect("a new file");
    assert_eq!(run.finish().0.expect("an answer"), "done");
}

/// The process ends with its connection open. `Finished` already tells that nobody waits.
///
/// It does not protect the call of `HookServer::stop` before the process ends: without it, the hook would
/// have to look at the connection in the moment between the end of the process and its own, which almost
/// never happens here. No signal of the test can come in that moment, because the CLI is already ended by
/// force. The unit tests of the hook cover what `stop` does.
#[test]
fn a_request_that_waits_at_the_end_of_the_run_is_not_told_as_ended() {
    let folder = TemporaryFolder::new();
    let answer = folder.path().join("answer");
    let steps = json!([
        started("default"),
        { "open_permission": write_request() },
        { "wait_for_file": answer },
        answers("done"),
    ]);
    let run = start_manual(&steps);
    let _request = run.next_permission();

    fs::write(&answer, "").expect("a new file");
    let (result, events) = run.finish();

    assert_eq!(result.expect("an answer"), "done");
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, AgentEvent::PermissionEnded(_))),
        "{events:?}"
    );
}

#[test]
fn a_full_event_channel_does_not_hang_a_cancel() {
    let steps = json!([
        started("default"),
        says("one"),
        says("two"),
        answers("done")
    ]);
    let task = task(&steps, AgentAccess::CanEdit, AgentMode::Manual);
    let run = start(task, 0);
    let first = run.events.recv_timeout(DEADLINE);
    assert!(matches!(first, Ok(AgentEvent::Started { .. })));

    run.cancel.cancel();

    assert!(matches!(run.result(), Err(AgentError::Cancelled)));
}

/// The screen is gone, so nobody can see what the agent does, nor stop it.
#[test]
fn a_run_without_a_listener_ends() {
    let folder = TemporaryFolder::new();
    let lock = folder.path().join("agent.lock");
    let steps = json!([started("default"), { "hang_holding": lock }]);
    let Run { events, result, .. } = start_manual(&steps);
    drop(events);

    let result = result.recv_timeout(DEADLINE).expect("the run should end");

    assert!(matches!(result, Err(AgentError::Cancelled)), "{result:?}");
}

/// The address of the hook is an argument of the CLI, and Claude repeats it when a hook fails.
#[test]
fn the_address_of_the_hook_never_reaches_the_events() {
    let steps = json!([started("default"), { "describe": true }, answers("done")]);

    let (_, events) = start_manual(&steps).finish();

    let description = texts(&events)[0];
    let (_, path) = description
        .split_once("http://127.0.0.1:")
        .and_then(|(_, rest)| rest.split_once('/'))
        .expect("the address of the hook");
    assert!(path.starts_with("<hidden>"), "{path}");
}

/// The folder of a task and, apart from it, the folder where the limits are asked.
struct UsageSetup {
    project: TemporaryFolder,
    neutral: TemporaryFolder,
}

impl UsageSetup {
    fn new(usage_steps: &Value) -> Self {
        let neutral = TemporaryFolder::new();
        let file = neutral.path().join("usage_steps.json");
        fs::write(file, usage_steps.to_string()).expect("a new file");
        Self {
            project: TemporaryFolder::new(),
            neutral,
        }
    }

    fn start(&self, steps: &Value) -> Run {
        let task = AgentTask {
            cwd: self.project.path().to_owned(),
            ..task(steps, AgentAccess::CanEdit, AgentMode::Manual)
        };
        let agent = ClaudeAgent::new(PathBuf::from(FAKE_AGENT))
            .with_usage_folder(self.neutral.path().to_owned());
        start_agent(agent, task, 64)
    }

    /// A run that answers `done`.
    fn start_answering(&self) -> Run {
        self.start(&json!([started("default"), answers("done")]))
    }

    fn marker(&self) -> PathBuf {
        self.neutral.path().join("usage_asked.txt")
    }
}

/// Whether the process that held the lock ended.
fn is_free(lock: &Path) -> bool {
    fs::File::open(lock).is_ok_and(|file| file.try_lock().is_ok())
}

fn assert_done_without_quota(run: Run) {
    let (result, events) = run.finish();

    assert_eq!(result.expect("an answer"), "done");
    assert!(
        matches!(
            events.as_slice(),
            [AgentEvent::Started { .. }, AgentEvent::Finished]
        ),
        "{events:?}"
    );
}

#[test]
fn tells_the_limits_after_the_answer() {
    let report: Value =
        serde_json::from_str(include_str!("fixtures/claude/usage.json")).expect("a JSON fixture");
    let setup = UsageSetup::new(&json!([{ "print": report }]));

    let (result, events) = setup.start_answering().finish();

    assert_eq!(result.expect("an answer"), "done");
    let [
        AgentEvent::Started { .. },
        AgentEvent::Quota(quota),
        AgentEvent::Finished,
    ] = events.as_slice()
    else {
        panic!("unexpected events: {events:?}");
    };
    assert_eq!(
        quota,
        &[QuotaWindow {
            kind: WindowKind::Weekly,
            used_percent: 3,
            resets_at: Some(ResetTime::Iso8601("2026-12-27T12:00:00+00:00".to_owned())),
        }]
    );
}

/// A skill or command of the project can take the place of `/usage` or `/cost`, and nothing tells
/// it before it runs. So the question goes to a CLI without customizations and without tools, away
/// from the project, and the CLI of the task gets nothing after its answer.
#[test]
fn asks_the_limits_where_no_custom_item_can_answer() {
    let setup = UsageSetup::new(&json!([{ "exit": true }]));
    let extra_input = setup.project.path().join("extra_input.txt");
    let steps = json!([
        { "print": {
            "type": "system", "subtype": "init", "model": "test", "permissionMode": "default",
            "claude_code_version": "2.1.358", "slash_commands": ["usage", "cost"],
        } },
        answers("done"),
        { "record_next_input": extra_input },
    ]);

    assert_done_without_quota(setup.start(&steps));

    assert!(!extra_input.exists(), "the task's CLI got another message");
    let marker = fs::read_to_string(setup.marker()).expect("the limits were asked");
    let arguments: Vec<String> = serde_json::from_str(&marker).expect("the arguments");
    assert_eq!(
        arguments,
        [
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
        ]
    );
}

#[test]
fn a_usage_query_that_fails_keeps_the_answer() {
    let failures = [
        json!([{ "exit": true }]),
        json!([{ "print_garbage": true }, { "exit": true }]),
        json!([says("Unknown command: /usage")]),
        json!([answers("no report")]),
    ];
    for usage_steps in failures {
        let setup = UsageSetup::new(&usage_steps);

        assert_done_without_quota(setup.start_answering());

        assert!(setup.marker().exists(), "{usage_steps}");
    }
}

#[test]
fn a_usage_query_that_hangs_is_given_up() {
    let lock_folder = TemporaryFolder::new();
    let lock = lock_folder.path().join("lock");
    let setup = UsageSetup::new(&json!([{ "print_garbage": true }, { "hang_holding": lock }]));
    let start = Instant::now();

    assert_done_without_quota(setup.start_answering());

    // The limit is 10 seconds, and the fake CLI ends by itself only after 60.
    let waited = start.elapsed();
    assert!(waited < Duration::from_secs(30), "{waited:?}");
    assert!(is_free(&lock), "the CLI is still running");
}

#[test]
fn a_cancel_during_the_usage_query_returns_quickly() {
    let lock_folder = TemporaryFolder::new();
    let lock = lock_folder.path().join("lock");
    let setup = UsageSetup::new(&json!([{ "hang_holding": lock }]));
    let run = setup.start_answering();
    let start = Instant::now();
    while !lock.exists() {
        assert!(start.elapsed() < DEADLINE, "the query did not start");
        thread::sleep(Duration::from_millis(20));
    }

    let cancelled_at = Instant::now();
    run.cancel.cancel();
    let result = run.result();

    assert!(matches!(result, Err(AgentError::Cancelled)), "{result:?}");
    // Less than the time limit of the query.
    let waited = cancelled_at.elapsed();
    assert!(waited < Duration::from_secs(8), "{waited:?}");
    assert!(is_free(&lock), "the CLI is still running");
}

fn fails_with(reason: &str) -> Value {
    json!({ "print": {
        "type": "result", "subtype": "success", "is_error": true, "result": reason,
    } })
}

/// The reason may be that the limits are over.
#[test]
fn tells_the_limits_after_an_error_of_the_agent() {
    let report: Value =
        serde_json::from_str(include_str!("fixtures/claude/usage.json")).expect("a JSON fixture");
    for (usage_steps, quotas) in [
        (json!([{ "print": report }]), 1),
        (json!([{ "exit": true }]), 0),
    ] {
        let setup = UsageSetup::new(&usage_steps);

        let (result, events) = setup
            .start(&json!([started("default"), fails_with("no more quota")]))
            .finish();

        assert!(
            matches!(&result, Err(AgentError::Agent(reason)) if reason == "no more quota"),
            "{result:?}"
        );
        assert!(setup.marker().exists());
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
    let failures = [
        json!([started("auto"), answers("done")]),
        json!([started("default"), { "exit": true }]),
    ];
    for steps in failures {
        let setup = UsageSetup::new(&json!([]));

        let (result, _) = setup.start(&steps).finish();

        assert!(result.is_err(), "{result:?}");
        assert!(!setup.marker().exists(), "{steps}");
    }

    let setup = UsageSetup::new(&json!([]));
    let run = setup.start(&json!([started("default"), { "ask_permission": write_request() }]));
    let _request = run.next_permission();
    run.cancel.cancel();
    assert!(matches!(run.result(), Err(AgentError::Cancelled)));
    assert!(!setup.marker().exists());
}
