//! Runs a real child process (`src/bin/fake_agent.rs`) through [`JsonLinesProcess`].

use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use botbullpen::agents::{AgentError, CancelToken, JsonLinesProcess};
use serde_json::{Value, json};

#[expect(
    dead_code,
    reason = "the Git repository helper is for another test file"
)]
mod common;

use common::TemporaryFolder;

const FAKE_AGENT: &str = env!("CARGO_BIN_EXE_fake_agent");
const DEADLINE: Duration = Duration::from_secs(5);
const MESSAGE_STARTS: &[&str] = &[r#"{"jsonrpc""#, r#"{"type""#];
/// Enough for the other thread to be blocked. The tests also pass when it is not blocked yet.
const TIME_TO_BLOCK: Duration = Duration::from_millis(200);

fn start(arguments: &[&str], cancel: &CancelToken) -> JsonLinesProcess {
    start_in(&env::temp_dir(), arguments, cancel)
}

fn start_in(folder: &Path, arguments: &[&str], cancel: &CancelToken) -> JsonLinesProcess {
    let arguments: Vec<String> = arguments.iter().map(ToString::to_string).collect();
    JsonLinesProcess::start(
        Path::new(FAKE_AGENT),
        &arguments,
        folder,
        MESSAGE_STARTS,
        cancel,
    )
    .expect("the fake agent should start")
}

/// Fails the test instead of letting it hang when `work` blocks forever.
fn within_deadline<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    let (sender, receiver) = mpsc::sync_channel(1);
    thread::spawn(move || sender.send(work()));
    receiver
        .recv_timeout(DEADLINE)
        .expect("the work should finish within the deadline")
}

fn is_locked(path: &Path) -> bool {
    let file = File::open(path).expect("the fake agent should have created the file");
    file.try_lock().is_err()
}

/// A file that a hanging fake agent keeps locked while it is alive.
struct LifeLock {
    path: PathBuf,
}

impl LifeLock {
    fn new(folder: &TemporaryFolder, name: &str) -> Self {
        Self {
            path: folder.path().join(name),
        }
    }

    fn argument(&self) -> &str {
        self.path.to_str().expect("the path should be Unicode")
    }

    fn is_held(&self) -> bool {
        is_locked(&self.path)
    }

    fn assert_released_within_deadline(&self) {
        let start = Instant::now();
        while self.is_held() {
            assert!(start.elapsed() < DEADLINE, "the process is still running");
            thread::sleep(Duration::from_millis(20));
        }
    }
}

#[test]
fn echoes_a_message() {
    let mut agent = start(&["echo"], &CancelToken::new());
    let message = json!({ "text": "ação\nsecond line", "number": 1 });

    for _ in 0..3 {
        agent.send(&message).expect("the message should be sent");
        assert_eq!(agent.receive().expect("an answer should arrive"), message);
    }
}

#[test]
fn echoes_a_message_larger_than_a_pipe() {
    let mut agent = start(&["echo"], &CancelToken::new());
    let message = json!({ "text": "x".repeat(1024 * 1024) });

    agent.send(&message).expect("the message should be sent");

    assert_eq!(agent.receive().expect("an answer should arrive"), message);
}

#[test]
fn skips_non_json_lines() {
    let mut agent = start(&["print-noise"], &CancelToken::new());

    let message = agent.receive().expect("the JSON line should arrive");

    assert_eq!(message, json!({ "type": "ready" }));
    assert!(matches!(agent.receive(), Err(AgentError::ExitedEarly)));
}

/// The message could be the end of the turn, and then nothing else would come.
#[test]
fn a_message_that_cannot_be_read_is_an_error() {
    let mut agent = start(&["print-broken-message"], &CancelToken::new());

    let result = within_deadline(move || agent.receive());

    assert!(matches!(result, Err(AgentError::Protocol(_))), "{result:?}");
}

#[test]
fn a_message_cut_by_the_exit_is_only_the_exit() {
    let mut agent = start(&["print-half-message"], &CancelToken::new());

    let result = within_deadline(move || agent.receive());

    assert!(matches!(result, Err(AgentError::ExitedEarly)), "{result:?}");
}

#[test]
fn reports_early_exit() {
    let mut agent = start(&["print-noise"], &CancelToken::new());
    agent.receive().expect("the JSON line should arrive");

    for _ in 0..2 {
        assert!(matches!(agent.receive(), Err(AgentError::ExitedEarly)));
    }
    let message = json!({ "text": "x".repeat(1024 * 1024) });
    assert!(matches!(agent.send(&message), Err(AgentError::ExitedEarly)));
}

#[test]
fn delivers_every_message_sent_before_the_exit_to_a_slow_reader() {
    let mut agent = start(&["print-many", "200"], &CancelToken::new());
    // Longer than the time the process waits for more output after the exit.
    thread::sleep(Duration::from_millis(1500));

    for number in 0..200 {
        let message = agent.receive().expect("the message should arrive");
        assert_eq!(message, json!({ "number": number }));
    }
    assert!(matches!(agent.receive(), Err(AgentError::ExitedEarly)));
}

#[test]
fn reports_the_exit_when_a_grandchild_keeps_the_output_open() {
    let result = within_deadline(|| {
        let mut agent = start(&["leave-child-behind"], &CancelToken::new());
        agent.receive().expect("the message should arrive");
        // Dropping the process closes the input, which ends the grandchild.
        agent.receive()
    });

    assert!(matches!(result, Err(AgentError::ExitedEarly)));
}

#[test]
fn a_full_stderr_does_not_block_the_agent() {
    let result = within_deadline(|| start(&["fill-stderr"], &CancelToken::new()).receive());

    assert_eq!(
        result.expect("the message should arrive"),
        json!({ "type": "ready" })
    );
}

/// Only the end is kept, and it starts at the start of a line.
#[test]
fn an_early_exit_is_explained_by_the_end_of_the_error_output() {
    let error_of = |count: &str| {
        let mut agent = start(&["complain", count], &CancelToken::new());
        match agent.receive() {
            Err(AgentError::ExitedWithError(text)) => text,
            other => panic!("unexpected result: {other:?}"),
        }
    };

    assert_eq!(error_of("2"), "reason 1\nreason 2");

    let long = error_of("5000");
    let lines: Vec<&str> = long.lines().collect();
    assert_eq!(lines.last(), Some(&"reason 5000"));
    assert!(long.len() > 1900 && long.len() <= 2048, "{}", long.len());
    assert!(
        lines
            .iter()
            .all(|line| line.starts_with("reason ") && line.len() == "reason 5000".len()),
        "{long}"
    );
}

#[test]
fn reports_a_line_over_the_limit() {
    let mut agent = start(&["print-long-line"], &CancelToken::new());

    assert!(matches!(agent.receive(), Err(AgentError::LineTooLong)));
    // Nothing else is read, so the agent complains that its output closed.
    assert!(matches!(
        agent.receive(),
        Err(AgentError::ExitedEarly | AgentError::ExitedWithError(_))
    ));
}

#[test]
fn cancel_ends_a_hanging_agent_within_5_seconds() {
    let folder = TemporaryFolder::new();
    let life = LifeLock::new(&folder, "agent.lock");
    let cancel = CancelToken::new();
    let mut agent = start(&["hang", life.argument()], &cancel);
    agent.receive().expect("the agent should be ready");
    assert!(life.is_held());

    let canceller = cancel.clone();
    thread::spawn(move || {
        thread::sleep(TIME_TO_BLOCK);
        canceller.cancel();
    });
    let result = within_deadline(move || {
        let result = agent.receive();
        (result, agent.receive(), agent.send(&Value::Null))
    });

    assert!(matches!(
        result,
        (
            Err(AgentError::Cancelled),
            Err(AgentError::Cancelled),
            Err(AgentError::Cancelled)
        )
    ));
    assert!(cancel.is_cancelled());
    life.assert_released_within_deadline();
}

#[test]
fn cancel_wakes_a_send_that_the_agent_does_not_read() {
    let folder = TemporaryFolder::new();
    let life = LifeLock::new(&folder, "agent.lock");
    let cancel = CancelToken::new();
    let mut agent = start(&["hang", life.argument()], &cancel);
    agent.receive().expect("the agent should be ready");

    let canceller = cancel.clone();
    thread::spawn(move || {
        thread::sleep(TIME_TO_BLOCK);
        canceller.cancel();
    });
    let result = within_deadline(move || agent.send(&json!({ "text": "x".repeat(1024 * 1024) })));

    assert!(matches!(result, Err(AgentError::Cancelled)));
    life.assert_released_within_deadline();
}

/// An agent that waits, after starting a process whose parent already exited. Ending the agent does
/// not end that one, which keeps the input and the output open and uses neither of them. So nothing
/// but the wake of the cancel can end a wait of the owner.
struct AgentWithOrphan {
    agent: Option<JsonLinesProcess>,
    end_of_orphan: PathBuf,
    /// Removed after `drop` creates the file. The orphan ends when it sees the file, or that the folder
    /// is gone.
    _folder: TemporaryFolder,
}

impl AgentWithOrphan {
    fn start(cancel: &CancelToken) -> Self {
        let folder = TemporaryFolder::new();
        let life = LifeLock::new(&folder, "agent.lock");
        let end_of_orphan = folder.path().join("end");
        let signal = end_of_orphan.to_str().expect("the path should be Unicode");
        let mut agent = start(&["hang-with-orphan", life.argument(), signal], cancel);
        agent.receive().expect("the agent should be ready");
        Self {
            agent: Some(agent),
            end_of_orphan,
            _folder: folder,
        }
    }

    /// What `wait` returns when the run is cancelled while it waits.
    fn cancel_during<T: Send + 'static>(
        &mut self,
        cancel: &CancelToken,
        wait: impl FnOnce(&mut JsonLinesProcess) -> T + Send + 'static,
    ) -> T {
        let mut agent = self.agent.take().expect("one wait for each agent");
        let canceller = cancel.clone();
        thread::spawn(move || {
            thread::sleep(TIME_TO_BLOCK);
            canceller.cancel();
        });
        within_deadline(move || wait(&mut agent))
    }
}

impl Drop for AgentWithOrphan {
    fn drop(&mut self) {
        // Without the file, the orphan ends when the folder is removed.
        let _ = File::create(&self.end_of_orphan);
    }
}

#[test]
fn cancel_wakes_a_receive_when_an_orphan_keeps_the_output_open() {
    let cancel = CancelToken::new();

    let result = AgentWithOrphan::start(&cancel).cancel_during(&cancel, JsonLinesProcess::receive);

    assert!(matches!(result, Err(AgentError::Cancelled)), "{result:?}");
}

#[test]
fn cancel_wakes_a_send_when_an_orphan_keeps_the_input_open() {
    let cancel = CancelToken::new();
    let message = json!({ "text": "x".repeat(1024 * 1024) });

    let result =
        AgentWithOrphan::start(&cancel).cancel_during(&cancel, move |agent| agent.send(&message));

    assert!(matches!(result, Err(AgentError::Cancelled)), "{result:?}");
}

/// Other systems end only the agent itself.
#[cfg(windows)]
#[test]
fn cancel_ends_the_whole_tree_even_when_nobody_is_receiving() {
    let folder = TemporaryFolder::new();
    let life = LifeLock::new(&folder, "agent.lock");
    let grandchild_life = LifeLock::new(&folder, "grandchild.lock");
    let cancel = CancelToken::new();
    let arguments = [
        "hang-with-child",
        life.argument(),
        grandchild_life.argument(),
    ];
    let mut agent = start(&arguments, &cancel);
    for _ in 0..2 {
        agent.receive().expect("both processes should be ready");
    }
    assert!(life.is_held() && grandchild_life.is_held());

    cancel.cancel();

    life.assert_released_within_deadline();
    grandchild_life.assert_released_within_deadline();
}

/// A build or a test runner starts programs all the time, and one that is starting at the moment of the
/// stop must end too.
#[cfg(windows)]
#[test]
fn a_stop_ends_the_programs_that_are_starting() {
    let folder = TemporaryFolder::new();
    let life = LifeLock::new(&folder, "agent.lock");
    let started = folder.path().join("started");
    fs::create_dir(&started).expect("a new folder");
    let started_argument = started.to_str().expect("the path should be Unicode");
    let arguments = ["hang-with-busy-child", life.argument(), started_argument];
    let mut agent = start(&arguments, &CancelToken::new());
    for _ in 0..10 {
        agent.receive().expect("the programs should be ready");
    }

    drop(agent);

    // Enough for a program that was starting to lock its file.
    thread::sleep(Duration::from_secs(1));
    let alive: Vec<_> = fs::read_dir(&started)
        .expect("the folder")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| is_locked(path))
        .collect();
    assert_eq!(alive, Vec::<PathBuf>::new());
}

/// What the agent leaves behind when it exits by itself has nobody to stop it later.
#[cfg(windows)]
#[test]
fn the_exit_of_the_agent_ends_what_it_left_behind() {
    let folder = TemporaryFolder::new();
    let life = LifeLock::new(&folder, "child.lock");
    let arguments = ["leave-hanging-child".to_owned(), life.argument().to_owned()];
    let result = within_deadline(move || {
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        let mut agent = start(&arguments, &CancelToken::new());
        loop {
            if let Err(error) = agent.receive() {
                return error;
            }
        }
    });

    assert!(matches!(result, AgentError::ExitedEarly), "{result:?}");
    life.assert_released_within_deadline();
}

/// The task manager, a crash or the end of the user's session give the program no time to stop
/// anything.
#[cfg(windows)]
#[test]
fn the_agent_ends_when_the_program_is_ended_by_force() {
    let folder = TemporaryFolder::new();
    let life = LifeLock::new(&folder, "agent.lock");
    let mut program = Command::new(FAKE_AGENT)
        .args(["own-an-agent", life.argument()])
        .stdout(Stdio::piped())
        .spawn()
        .expect("the program should start");
    let mut ready = String::new();
    BufReader::new(program.stdout.take().expect("an output"))
        .read_line(&mut ready)
        .expect("the program should be ready");
    assert!(life.is_held());

    program.kill().expect("the program should be running");
    program.wait().expect("the program should end");

    life.assert_released_within_deadline();
}

#[test]
fn one_token_ends_every_agent() {
    let folder = TemporaryFolder::new();
    let lives = ["first.lock", "second.lock"].map(|name| LifeLock::new(&folder, name));
    let cancel = CancelToken::new();
    let mut agents = lives
        .each_ref()
        .map(|life| start(&["hang", life.argument()], &cancel));
    for agent in &mut agents {
        agent.receive().expect("the agent should be ready");
    }

    cancel.cancel();

    for life in &lives {
        life.assert_released_within_deadline();
    }
}

#[test]
fn dropping_the_process_ends_the_agent() {
    let folder = TemporaryFolder::new();
    let life = LifeLock::new(&folder, "agent.lock");
    let mut agent = start(&["hang", life.argument()], &CancelToken::new());
    agent.receive().expect("the agent should be ready");
    assert!(life.is_held());

    within_deadline(move || drop(agent));

    life.assert_released_within_deadline();
}

#[test]
fn a_limited_wait_ends_without_a_message() {
    let mut agent = start(&["echo"], &CancelToken::new());

    let nothing = agent.receive_within(Duration::from_millis(50));
    assert!(matches!(nothing, Ok(None)), "{nothing:?}");

    let message = json!({ "number": 1 });
    agent.send(&message).expect("the message should be sent");
    let received = within_deadline(move || agent.receive_within(DEADLINE));
    assert_eq!(received.expect("a message"), Some(message));
}

#[test]
fn a_limited_wait_reports_the_end_of_the_process() {
    let mut agent = start(&["print-many", "0"], &CancelToken::new());

    let result = within_deadline(move || agent.receive_within(Duration::from_secs(60)));

    assert!(matches!(result, Err(AgentError::ExitedEarly)), "{result:?}");
}

/// Much longer than [`DEADLINE`], so a test that passes did not wait for it.
const LONG_GRACE: Duration = Duration::from_secs(50);

fn start_with_grace(
    arguments: &[&str],
    cancel: &CancelToken,
    exit_grace: Duration,
) -> JsonLinesProcess {
    let arguments: Vec<String> = arguments.iter().map(ToString::to_string).collect();
    let program = Path::new(FAKE_AGENT);
    JsonLinesProcess::start_with_grace(
        program,
        &arguments,
        &env::temp_dir(),
        MESSAGE_STARTS,
        cancel,
        exit_grace,
    )
    .expect("the fake agent should start")
}

/// The fake agent ends by itself when its input closes.
#[test]
fn a_cancelled_agent_can_hear_a_goodbye_and_end_by_itself() {
    let cancel = CancelToken::new();
    let mut agent = start_with_grace(&["echo"], &cancel, LONG_GRACE);

    cancel.cancel();

    assert!(matches!(agent.receive(), Err(AgentError::Cancelled)));
    let goodbye = json!({ "goodbye": true });
    let sent = goodbye.clone();
    let heard = within_deadline(move || {
        let (sender, receiver) = mpsc::channel();
        agent.end_gracefully(
            &[goodbye],
            |answer| {
                let _ = sender.send(answer.clone());
                true
            },
            Duration::ZERO,
        );
        receiver.try_recv()
    });
    assert_eq!(heard, Ok(sent));
}

#[test]
fn an_agent_that_ignores_the_goodbye_ends_after_the_grace() {
    let folder = TemporaryFolder::new();
    let lock = LifeLock::new(&folder, "agent");
    let cancel = CancelToken::new();
    let grace = Duration::from_millis(300);
    let mut agent = start_with_grace(&["hang", lock.argument()], &cancel, grace);
    agent.receive().expect("the agent should be ready");

    cancel.cancel();
    within_deadline(move || agent.end_gracefully(&[json!({})], |_| true, Duration::ZERO));

    lock.assert_released_within_deadline();
}

/// The agent had its chance to end its own processes. Other systems end only the agent itself.
#[cfg(windows)]
#[test]
fn the_end_of_the_grace_ends_the_whole_tree() {
    let folder = TemporaryFolder::new();
    let lock = LifeLock::new(&folder, "agent");
    let child_lock = LifeLock::new(&folder, "child");
    let arguments = ["hang-with-child", lock.argument(), child_lock.argument()];
    let grace = Duration::from_millis(300);
    let mut agent = start_with_grace(&arguments, &CancelToken::new(), grace);
    for _ in 0..2 {
        agent.receive().expect("both processes should be ready");
    }
    assert!(lock.is_held() && child_lock.is_held());

    within_deadline(move || agent.end_gracefully(&[json!({})], |_| true, Duration::ZERO));

    lock.assert_released_within_deadline();
    child_lock.assert_released_within_deadline();
}

/// The owner may be busy when the user stops everything.
#[test]
fn a_cancel_ends_the_agent_after_the_grace_without_a_goodbye() {
    let folder = TemporaryFolder::new();
    let lock = LifeLock::new(&folder, "agent");
    let cancel = CancelToken::new();
    let grace = Duration::from_millis(300);
    let mut agent = start_with_grace(&["hang", lock.argument()], &cancel, grace);
    agent.receive().expect("the agent should be ready");

    cancel.cancel();

    lock.assert_released_within_deadline();
    drop(agent);
}

#[test]
fn dropping_the_process_does_not_wait_for_the_grace() {
    let folder = TemporaryFolder::new();
    let lock = LifeLock::new(&folder, "agent");
    let mut agent = start_with_grace(&["hang", lock.argument()], &CancelToken::new(), LONG_GRACE);
    agent.receive().expect("the agent should be ready");

    within_deadline(move || drop(agent));

    lock.assert_released_within_deadline();
}

#[test]
fn does_not_start_after_a_cancel() {
    let cancel = CancelToken::new();
    cancel.cancel();

    let result = JsonLinesProcess::start(
        Path::new(FAKE_AGENT),
        &["echo".to_owned()],
        &env::temp_dir(),
        MESSAGE_STARTS,
        &cancel,
    );

    assert!(matches!(result, Err(AgentError::Cancelled)));
}

#[test]
fn reports_a_missing_program() {
    let folder = TemporaryFolder::new();
    let program = folder.path().join("missing.exe");

    let result = JsonLinesProcess::start(
        &program,
        &[],
        folder.path(),
        MESSAGE_STARTS,
        &CancelToken::new(),
    );

    assert!(matches!(result, Err(AgentError::ProgramNotFound)));
}

#[test]
fn a_missing_working_folder_is_not_a_missing_program() {
    let folder = TemporaryFolder::new();
    let missing = folder.path().join("missing");

    let result = JsonLinesProcess::start(
        Path::new(FAKE_AGENT),
        &[],
        &missing,
        MESSAGE_STARTS,
        &CancelToken::new(),
    );

    assert!(matches!(result, Err(AgentError::Spawn(_))));
}

#[test]
fn passes_arguments_and_folder_unchanged() {
    let folder = TemporaryFolder::new();
    let arguments = [
        "describe",
        "",
        "two words",
        r#"a "quoted" word"#,
        r"ends with \",
        "%PATH% & echo ação > file\nsecond line",
    ];
    let mut agent = start_in(folder.path(), &arguments, &CancelToken::new());

    let description = agent.receive().expect("the description should arrive");

    assert_eq!(description["arguments"], json!(arguments));
    let reported = description["folder"].as_str().expect("a folder");
    assert_eq!(
        Path::new(reported).canonicalize().expect("the folder"),
        folder.path().canonicalize().expect("the folder")
    );
}

/// The variables of the test process cannot change safely, so the test runs itself again with them.
#[test]
fn the_agent_process_does_not_inherit_agent_variables() {
    const TEST_NAME: &str = "the_agent_process_does_not_inherit_agent_variables";
    const MARKER: &str = "BOTBULLPEN_TEST_MARKER";

    if env::var_os(MARKER).is_none() {
        let output = Command::new(env::current_exe().expect("the test program"))
            .args(["--exact", TEST_NAME])
            .env(MARKER, "1")
            .env("CLAUDECODE", "1")
            .env("anthropic_api_key", "fake")
            .env("CLAUDE_CONFIG_DIR", "fake")
            .output()
            .expect("the test program should start");
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && text.contains("1 passed"),
            "{text}"
        );
        return;
    }

    let mut agent = start(&["describe"], &CancelToken::new());
    let description = agent.receive().expect("the description should arrive");
    let names: Vec<String> = description["variables"]
        .as_array()
        .expect("a list of names")
        .iter()
        .map(|name| name.as_str().expect("a name").to_ascii_uppercase())
        .collect();

    for kept in [MARKER, "CLAUDE_CONFIG_DIR"] {
        assert!(names.contains(&kept.to_owned()), "{kept} was removed");
    }
    for removed in ["CLAUDECODE", "ANTHROPIC_API_KEY"] {
        assert!(!names.contains(&removed.to_owned()), "{removed} was kept");
    }
}
