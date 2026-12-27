//! One agent process that exchanges JSON lines through its standard input and output.
//!
//! Four threads serve each process, so its owner never waits on something that a cancel cannot
//! interrupt:
//!
//! - the reader turns the output of the process into messages;
//! - the writer sends the messages of the owner to the process;
//! - another reader keeps the end of the error output, which may tell why the process exited;
//! - the supervisor is the only one that owns the process. It ends the process when asked to, and
//!   wakes the owner when the run is cancelled or the process exits.
//!
//! An agent that must save its state before ending gets a grace after a cancel. The owner uses it to
//! say goodbye, and the supervisor ends the process after it in any case.

use std::env;
use std::ffi::OsStr;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::json_text::parse_json;
use super::{AgentError, CancelToken};
use crate::process_tree::ProcessTree;

/// The longest line accepted from an agent, with its line break. Nothing above it is kept in memory.
const LONGEST_LINE_BYTES: usize = 16 * 1024 * 1024;

/// How much of the end of the error output is kept.
const KEPT_ERROR_BYTES: usize = 2 * 1024;

/// How many messages may wait for the owner before the agent has to wait.
const WAITING_MESSAGES: usize = 16;

/// How often the supervisor looks whether the process exited by itself. The standard library cannot
/// wait for that and for a request to stop at the same time. A request to stop is seen at once.
const EXIT_CHECK_INTERVAL: Duration = Duration::from_millis(100);

/// After the process exits, output that takes longer than this is not coming: a process that it left
/// behind is keeping the output open.
const LAST_OUTPUT_WAIT: Duration = Duration::from_secs(1);

/// How long `receive` waits before it starts to wait again. Any value works.
const ONE_WAIT: Duration = Duration::from_secs(60);

/// The start of the names of the variables that make an agent believe it runs inside another one, or
/// inside a program such as Herdr, whose rules would make it open other agents.
const AGENT_VARIABLE_PREFIXES: &[&str] = &["CLAUDE", "ANTHROPIC", "CODEX", "AI_AGENT", "HERDR"];

/// Kept in spite of their prefix: they only tell where the settings and the login of the user and
/// Git Bash are, or which certificates the network of a company needs. Without them an agent would use another
/// account or not start.
const KEPT_VARIABLES: &[&str] = &[
    "CLAUDE_CONFIG_DIR",
    "CLAUDE_CODE_GIT_BASH_PATH",
    "CODEX_HOME",
    "CODEX_SQLITE_HOME",
    "CODEX_CA_CERTIFICATE",
];

/// A running agent. It ends when the run is cancelled and when this value is dropped.
///
/// On Windows, everything that it started ends with it, in every case: a stop, an exit of its own, and
/// the end of this program, also by force. On other systems a stop ends only the agent itself, and the
/// end of this program by force ends nothing.
#[derive(Debug)]
pub struct JsonLinesProcess {
    cancel: CancelToken,
    output: Receiver<Output>,
    output_closed: bool,
    /// `None` after the input was closed.
    input: Option<SyncSender<Vec<u8>>>,
    input_results: Receiver<InputResult>,
    /// Gets the end of the error output when it closes.
    error_output: Receiver<String>,
    process_exited: Arc<AtomicBool>,
    exit_grace: Duration,
    stop: SyncSender<()>,
    owner_is_gone: Arc<AtomicBool>,
    supervisor: Option<JoinHandle<()>>,
}

/// What `receive` waits for.
#[derive(Debug)]
enum Output {
    Message(Value),
    LineTooLong,
    /// A message of the agent that is not valid JSON.
    Unreadable,
    Closed,
    /// Something else changed: the run was cancelled or the process exited.
    Wake,
}

/// What `send` waits for.
#[derive(Debug)]
enum InputResult {
    Written,
    Failed,
    /// The same as [`Output::Wake`].
    Wake,
}

impl JsonLinesProcess {
    /// Starts `program`, which should be an absolute path, in the folder `cwd`.
    ///
    /// The end of its error output is only used to explain an early exit. `message_starts` is how the messages of
    /// this agent start. A line that has one of them after other text is a message that cannot be read, and any other
    /// text is skipped.
    ///
    /// # Errors
    ///
    /// - [`AgentError::Cancelled`] when the token is already cancelled.
    /// - [`AgentError::ProgramNotFound`] when `program` does not exist.
    /// - [`AgentError::Spawn`] when it cannot start for another reason.
    pub fn start(
        program: &Path,
        args: &[String],
        cwd: &Path,
        message_starts: &'static [&'static str],
        cancel: &CancelToken,
    ) -> Result<Self, AgentError> {
        Self::start_with_grace(program, args, cwd, message_starts, cancel, Duration::ZERO)
    }

    /// The same as [`start`](Self::start), for an agent that has to save its state before it ends.
    ///
    /// After a cancel, the process may run for `exit_grace` more, so that the owner can call
    /// [`end_gracefully`](Self::end_gracefully). Then it is ended, whatever the owner is doing.
    ///
    /// # Errors
    ///
    /// The same as [`start`](Self::start).
    pub fn start_with_grace(
        program: &Path,
        args: &[String],
        cwd: &Path,
        message_starts: &'static [&'static str],
        cancel: &CancelToken,
        exit_grace: Duration,
    ) -> Result<Self, AgentError> {
        if cancel.is_cancelled() {
            return Err(AgentError::Cancelled);
        }

        let mut command = agent_command(program, args, cwd);
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let tree = ProcessTree::spawn(command).map_err(|error| start_error(program, &error))?;

        Self::serve(tree, message_starts, cancel, exit_grace)
            .map_err(|error| AgentError::Spawn(error.kind()))
    }

    /// Starts the threads. When one of them cannot start, `tree` is dropped and the process ends.
    fn serve(
        mut tree: ProcessTree,
        message_starts: &'static [&'static str],
        cancel: &CancelToken,
        exit_grace: Duration,
    ) -> io::Result<Self> {
        let Some((stdin, stdout, stderr)) = tree.take_pipes() else {
            return Err(io::Error::other("the process has no input or output"));
        };
        let (output_sender, output) = sync_channel(WAITING_MESSAGES);
        // One place for a message whose wait was cancelled, and one for the goodbye after it.
        let (input, input_receiver) = sync_channel(2);
        let (result_sender, input_results) = sync_channel(1);
        let (error_sender, error_output) = sync_channel(1);
        let (stop, stop_receiver) = sync_channel(1);
        let process_exited = Arc::new(AtomicBool::new(false));
        let owner_is_gone = Arc::new(AtomicBool::new(false));

        // The readers and the writer are never joined, because a process left behind by the agent can
        // hold the pipes open. They end when the pipes close or this value is dropped.
        let reader_output = output_sender.clone();
        spawn_thread("agent output", move || {
            forward_output(stdout, message_starts, &reader_output);
        })?;
        let writer_results = result_sender.clone();
        spawn_thread("agent input", move || {
            forward_input(stdin, &input_receiver, &writer_results);
        })?;
        spawn_thread("agent errors", move || {
            // It fails when the owner is gone, and then nobody needs to know.
            let _ = error_sender.send(read_last_errors(stderr));
        })?;
        let supervisor_exited = Arc::clone(&process_exited);
        let supervisor_owner_is_gone = Arc::clone(&owner_is_gone);
        let supervisor = spawn_thread("agent supervisor", move || {
            let wake_owner = || {
                // A full channel needs no wake: the owner has something to receive, and looks at the
                // state after it.
                let _ = output_sender.try_send(Output::Wake);
                let _ = result_sender.try_send(InputResult::Wake);
            };
            let exit_grace = || {
                if supervisor_owner_is_gone.load(Ordering::Acquire) {
                    Duration::ZERO
                } else {
                    exit_grace
                }
            };
            supervise(
                tree,
                &stop_receiver,
                exit_grace,
                &supervisor_exited,
                wake_owner,
            );
        })?;
        cancel.notify_on_cancel(stop.clone());

        Ok(Self {
            cancel: cancel.clone(),
            output,
            output_closed: false,
            input: Some(input),
            input_results,
            error_output,
            process_exited,
            exit_grace,
            stop,
            owner_is_gone,
            supervisor: Some(supervisor),
        })
    }

    /// Sends one message and waits until the agent's input accepts it.
    ///
    /// # Errors
    ///
    /// - [`AgentError::Cancelled`] when the run is cancelled, also while waiting.
    /// - [`AgentError::ExitedEarly`] or [`AgentError::ExitedWithError`] when the process exited or
    ///   closed its input.
    pub fn send(&mut self, message: &Value) -> Result<(), AgentError> {
        self.check_can_send()?;
        let is_accepted = self
            .input
            .as_ref()
            .is_some_and(|input| input.send(json_line(message)).is_ok());
        if !is_accepted {
            return Err(self.closed_error());
        }

        loop {
            match self.input_results.recv() {
                Ok(InputResult::Written) => return Ok(()),
                Ok(InputResult::Failed) | Err(_) => return Err(self.closed_error()),
                Ok(InputResult::Wake) => self.check_can_send()?,
            }
        }
    }

    /// Waits for the next message. Lines that do not start as a JSON object are skipped.
    ///
    /// Messages sent before the process exited are still delivered.
    ///
    /// # Errors
    ///
    /// - [`AgentError::Cancelled`] when the run is cancelled, also while waiting.
    /// - [`AgentError::ExitedEarly`] or [`AgentError::ExitedWithError`] when the process exited or
    ///   closed its output.
    /// - [`AgentError::LineTooLong`] when a line passes the limit. Nothing else is read after it.
    /// - [`AgentError::Protocol`] when a message cannot be read. It could be the end of the turn, a
    ///   permission request or a part of the answer, so going on without it is not safe.
    pub fn receive(&mut self) -> Result<Value, AgentError> {
        loop {
            if let Some(message) = self.receive_within(ONE_WAIT)? {
                return Ok(message);
            }
        }
    }

    /// The same as [`receive`](Self::receive), but gives `None` when no message comes within
    /// `limit`. It may take one second more when the process has just exited.
    ///
    /// # Errors
    ///
    /// The same as [`receive`](Self::receive).
    pub fn receive_within(&mut self, limit: Duration) -> Result<Option<Value>, AgentError> {
        let deadline = Instant::now() + limit;
        loop {
            if self.output_closed || self.cancel.is_cancelled() {
                return Err(self.closed_error());
            }
            let output = self.wait_for_output(deadline);
            if self.cancel.is_cancelled() {
                return Err(AgentError::Cancelled);
            }
            match output {
                Some(Output::Message(message)) => return Ok(Some(message)),
                Some(Output::LineTooLong) => return Err(AgentError::LineTooLong),
                Some(Output::Unreadable) => {
                    return Err(AgentError::Protocol(
                        "a message that is not valid JSON".to_owned(),
                    ));
                }
                Some(Output::Closed) => self.output_closed = true,
                Some(Output::Wake) => {}
                None => return Ok(None),
            }
        }
    }

    /// While the process runs, the supervisor wakes this wait. After the exit, only output that was
    /// already on the way can arrive, so what does not come soon is not coming.
    fn wait_for_output(&self, deadline: Instant) -> Option<Output> {
        let is_running = !self.process_exited.load(Ordering::Acquire);
        let limit = if is_running {
            deadline.saturating_duration_since(Instant::now())
        } else {
            LAST_OUTPUT_WAIT
        };
        match self.output.recv_timeout(limit) {
            Ok(output) => Some(output),
            Err(RecvTimeoutError::Timeout) if is_running => None,
            Err(_) => Some(Output::Closed),
        }
    }

    /// Lets the agent end by itself, also after a cancel: sends the `goodbye` messages, waits for the
    /// message that `is_answer` accepts, waits for `pause` more, closes the input of the agent and
    /// waits for its exit.
    ///
    /// All of it takes at most the grace given to [`start_with_grace`](Self::start_with_grace). The
    /// process is ended if it is still running then. Every other message is lost.
    pub fn end_gracefully(
        mut self,
        goodbye: &[Value],
        is_answer: impl Fn(&Value) -> bool,
        pause: Duration,
    ) {
        let deadline = Instant::now() + self.exit_grace;
        // This does not wait, and it does not tell whether the agent reads the messages. They always
        // fit in the channel as a single item, so it fails only when the writer already ended.
        let lines: Vec<u8> = goodbye.iter().flat_map(json_line).collect();
        let is_sent = self
            .input
            .as_ref()
            .is_some_and(|input| input.try_send(lines).is_ok());
        let is_answered = is_sent
            && self.discard_output(
                deadline,
                |output| matches!(output, Output::Message(message) if is_answer(message)),
            );
        if is_answered {
            self.discard_output(deadline.min(Instant::now() + pause), |_| false);
        }

        // The writer closes the input of the agent when nobody can send anymore.
        self.input = None;
        self.discard_output(deadline, |_| false);
    }

    /// Discards what the agent sends, so it never waits for the owner, until `is_last` accepts
    /// something. Answers `false` when the process exits or the deadline passes before that.
    fn discard_output(&self, deadline: Instant, is_last: impl Fn(&Output) -> bool) -> bool {
        while !self.process_exited.load(Ordering::Acquire) {
            // The writer also waits for the owner.
            while self.input_results.try_recv().is_ok() {}

            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return false;
            }
            match self.output.recv_timeout(remaining.min(EXIT_CHECK_INTERVAL)) {
                Ok(output) if is_last(&output) => return true,
                Ok(_) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return false,
            }
        }
        false
    }

    fn check_can_send(&self) -> Result<(), AgentError> {
        if self.cancel.is_cancelled() || self.process_exited.load(Ordering::Acquire) {
            return Err(self.closed_error());
        }
        Ok(())
    }

    /// A cancel also closes the pipes, so it is always the first explanation. The error output closes
    /// with the process, unless something that it left behind keeps it open.
    fn closed_error(&self) -> AgentError {
        if self.cancel.is_cancelled() {
            return AgentError::Cancelled;
        }
        match self.error_output.recv_timeout(LAST_OUTPUT_WAIT) {
            Ok(errors) if !errors.is_empty() => AgentError::ExitedWithError(errors),
            _ => AgentError::ExitedEarly,
        }
    }
}

impl Drop for JsonLinesProcess {
    fn drop(&mut self) {
        self.owner_is_gone.store(true, Ordering::Release);
        // It fails when a request to stop is already waiting or the process already ended.
        let _ = self.stop.try_send(());
        if let Some(supervisor) = self.supervisor.take() {
            // The supervisor never waits for the owner, so this cannot block both. It fails only if
            // the supervisor panicked, and then the process tree was dropped, which ends it.
            let _ = supervisor.join();
        }
    }
}

/// A command that does not make an agent believe that it runs inside another one.
pub(crate) fn agent_command(
    program: &Path,
    arguments: &[impl AsRef<OsStr>],
    folder: &Path,
) -> Command {
    let mut command = Command::new(program);
    command
        .args(arguments)
        .current_dir(folder)
        .env_clear()
        .envs(without_agent_variables(env::vars_os()));
    command
}

/// Why `program` did not start. A missing folder gives the same kind of error as a missing program.
pub(super) fn start_error(program: &Path, error: &io::Error) -> AgentError {
    if error.kind() == io::ErrorKind::NotFound && !program.exists() {
        AgentError::ProgramNotFound
    } else {
        AgentError::Spawn(error.kind())
    }
}

/// Waits for a request to stop or for the exit of the process, and then ends what is left of it.
///
/// After the first request, the process has the time of `exit_grace` to exit by itself. A second
/// request ends it at once.
fn supervise(
    mut tree: ProcessTree,
    stop: &Receiver<()>,
    exit_grace: impl Fn() -> Duration,
    process_exited: &AtomicBool,
    wake_owner: impl Fn(),
) {
    let mut end_of_grace: Option<Instant> = None;
    loop {
        match stop.recv_timeout(EXIT_CHECK_INTERVAL) {
            Err(RecvTimeoutError::Timeout) => {
                // An error means that the state is unknown, so the process is ended too.
                if !matches!(tree.exit_status(), Ok(None)) {
                    process_exited.store(true, Ordering::Release);
                    break;
                }
                if end_of_grace.is_some_and(|end| Instant::now() >= end) {
                    break;
                }
            }
            Ok(()) if end_of_grace.is_none() && !exit_grace().is_zero() => {
                end_of_grace = Some(Instant::now() + exit_grace());
                wake_owner();
            }
            Ok(()) | Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    // Before ending the process, which may take a moment.
    wake_owner();
    drop(tree);
}

/// Sends every message of the agent to the owner, until the output closes or the owner is gone.
fn forward_output(stdout: ChildStdout, message_starts: &[&str], output: &SyncSender<Output>) {
    let mut stdout = BufReader::new(stdout);
    loop {
        match read_line(&mut stdout, LONGEST_LINE_BYTES) {
            Ok(Line::Complete(line)) => {
                let Some(message) = read_message(&line, message_starts) else {
                    continue;
                };
                if output.send(message).is_err() {
                    return;
                }
            }
            Ok(Line::TooLong) => {
                // Fails for the same reason as the last message below.
                let _ = output.send(Output::LineTooLong);
                break;
            }
            // An output that cannot be read is the same as a closed one.
            Ok(Line::EndOfOutput) | Err(_) => break,
        }
    }
    // It fails when the owner is gone, and then nobody needs to know.
    let _ = output.send(Output::Closed);
}

/// Reads the error output until it closes, so that the agent never waits for it, and gives its end.
fn read_last_errors(mut stderr: impl Read) -> String {
    let mut kept = Vec::new();
    let mut piece = [0; KEPT_ERROR_BYTES];
    let mut is_cut = false;
    loop {
        let read = match stderr.read(&mut piece) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            // An output that cannot be read is the same as a closed one.
            Ok(0) | Err(_) => break,
            Ok(read) => read,
        };
        kept.extend_from_slice(&piece[..read]);
        let excess = kept.len().saturating_sub(KEPT_ERROR_BYTES);
        kept.drain(..excess);
        is_cut |= excess > 0;
    }

    let text = String::from_utf8_lossy(&kept);
    if !is_cut {
        return text.trim().to_owned();
    }
    let text = match text.split_once('\n') {
        // The rest of a cut line says little when there are others.
        Some((_, lines)) if !lines.trim().is_empty() => lines,
        // The first word may be cut too. Half of a secret would not be recognized, nor hidden.
        _ => text.trim_start_matches(char::is_alphanumeric),
    };
    text.trim().to_owned()
}

/// Gives nothing for a line that is not a message: other text that the program prints, and a message
/// without its line break, because the program ended while it was writing it.
fn read_message(line: &[u8], message_starts: &[&str]) -> Option<Output> {
    let is_message = line.trim_ascii_start().starts_with(b"{");
    if is_message && let Ok(message) = parse_json(line) {
        return Some(Output::Message(message));
    }
    // Other text may come before a message in the same line, and the run would wait for that message.
    let has_message = is_message
        || message_starts.iter().any(|start| {
            line.windows(start.len())
                .any(|part| part == start.as_bytes())
        });
    (has_message && line.ends_with(b"\n")).then_some(Output::Unreadable)
}

/// Writes every line of the owner, until a write fails or the owner is gone.
fn forward_input(
    mut stdin: ChildStdin,
    input: &Receiver<Vec<u8>>,
    results: &SyncSender<InputResult>,
) {
    for line in input {
        let is_written = stdin.write_all(&line).is_ok();
        let result = if is_written {
            InputResult::Written
        } else {
            InputResult::Failed
        };
        if results.send(result).is_err() || !is_written {
            return;
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Line {
    Complete(Vec<u8>),
    TooLong,
    EndOfOutput,
}

/// Reads one line without ever holding more than `limit` bytes of it, line break included.
fn read_line(reader: &mut impl BufRead, limit: usize) -> io::Result<Line> {
    let mut line = Vec::new();
    let read = reader.take(limit as u64).read_until(b'\n', &mut line)?;

    Ok(if read == 0 {
        Line::EndOfOutput
    } else if read == limit && !line.ends_with(b"\n") {
        Line::TooLong
    } else {
        Line::Complete(line)
    })
}

fn json_line(message: &Value) -> Vec<u8> {
    let mut line = message.to_string().into_bytes();
    line.push(b'\n');
    line
}

fn spawn_thread(name: &str, work: impl FnOnce() + Send + 'static) -> io::Result<JoinHandle<()>> {
    thread::Builder::new().name(name.to_owned()).spawn(work)
}

/// The variables without the ones that would make an agent believe it runs inside another agent.
///
/// The case of the names does not matter, and the values do not need to be Unicode.
fn without_agent_variables<Text: AsRef<OsStr>>(
    variables: impl Iterator<Item = (Text, Text)>,
) -> impl Iterator<Item = (Text, Text)> {
    variables.filter(|(name, _)| !is_agent_variable(name.as_ref()))
}

fn is_agent_variable(name: &OsStr) -> bool {
    let name = name.to_string_lossy().to_ascii_uppercase();
    let has_agent_prefix = AGENT_VARIABLE_PREFIXES
        .iter()
        .any(|prefix| name.starts_with(prefix));
    has_agent_prefix && !KEPT_VARIABLES.contains(&name.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_lines(text: &str, limit: usize) -> Vec<Line> {
        // A small buffer, so a line arrives in pieces.
        let mut reader = BufReader::with_capacity(3, text.as_bytes());
        let mut lines = Vec::new();
        loop {
            let line = read_line(&mut reader, limit).expect("reading memory should work");
            let is_last = !matches!(line, Line::Complete(_));
            lines.push(line);
            if is_last {
                return lines;
            }
        }
    }

    fn complete(text: &str) -> Line {
        Line::Complete(text.as_bytes().to_vec())
    }

    #[test]
    fn a_long_last_line_of_the_error_output_keeps_its_end() {
        let secret = "0123456789abcdef".repeat(4);
        let end = format!("\" {}: the reason", "b ".repeat(990));
        assert!(end.len() < KEPT_ERROR_BYTES && end.len() + secret.len() > KEPT_ERROR_BYTES);

        for line_break in ["", "\n", "\r\n\n"] {
            let start = "a line before\nfailed: http://127.0.0.1/";
            let output = format!("{start}{secret}{end}{line_break}");
            // The part of the secret that was not cut is not shown either.
            assert_eq!(read_last_errors(output.as_bytes()), end);
        }
    }

    #[test]
    fn a_message_with_other_text_before_it_is_not_ignored() {
        let starts = [r#"{"jsonrpc""#, r#"{"type""#];
        for (message, is_of_this_agent) in [
            (r#"{"jsonrpc":"2.0","id":1}"#, true),
            (r#"{"type":"result"}"#, true),
            (r#"{"id":1,"result":{}}"#, false),
        ] {
            for line in [
                format!("a warning{message}\n"),
                format!("\u{1b}[0m {message}\n"),
            ] {
                let output = read_message(line.as_bytes(), &starts);
                let is_unreadable = matches!(output, Some(Output::Unreadable));
                assert_eq!(is_unreadable, is_of_this_agent, "{line}");
            }
        }
        for noise in ["a warning\n", "{ not first\n", "", "a warning {\"jsonrpc\""] {
            let noise = noise.replace("{ not", "is { not");
            assert!(read_message(noise.as_bytes(), &starts).is_none(), "{noise}");
        }
    }

    #[test]
    fn accepts_lines_up_to_the_limit() {
        assert_eq!(
            read_lines("1234567\n\nlast", 8),
            [
                complete("1234567\n"),
                complete("\n"),
                complete("last"),
                Line::EndOfOutput
            ]
        );
    }

    #[test]
    fn stops_reading_at_the_limit() {
        let mut reader = BufReader::with_capacity(3, "12345678\nnext\n".as_bytes());

        let line = read_line(&mut reader, 8).expect("reading memory should work");

        assert_eq!(line, Line::TooLong);
        let mut rest = String::new();
        reader.read_to_string(&mut rest).expect("the rest");
        assert_eq!(rest, "\nnext\n");
    }

    #[test]
    fn leaves_out_the_variables_of_another_agent() {
        let variables = [
            "PATH",
            "MY_CLAUDE",
            "CLAUDE_CONFIG_DIR",
            "Claude_Code_Git_Bash_Path",
            "CODEX_HOME",
            "CLAUDECODE",
            "Claude_Code_Entrypoint",
            "CLAUDE_CONFIG_DIR_2",
            "ANTHROPIC_API_KEY",
            "anthropic_base_url",
            "AI_AGENT",
            "CODEX_SANDBOX",
            "CODEX_THREAD_ID",
            "HERDR_ENV",
        ]
        .map(|name| (name, "value"));

        let kept: Vec<_> = without_agent_variables(variables.into_iter()).collect();

        assert_eq!(kept, variables[..5]);
    }

    #[cfg(windows)]
    #[test]
    fn keeps_variables_that_are_not_unicode() {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;

        let not_unicode = OsString::from_wide(&[0xD800]);
        let variables = [
            (OsString::from("NAME"), not_unicode.clone()),
            (not_unicode.clone(), OsString::from("value")),
            (OsString::from("claude_x"), not_unicode),
        ];

        let kept: Vec<_> = without_agent_variables(variables.clone().into_iter()).collect();

        assert_eq!(kept, variables[..2]);
    }
}
