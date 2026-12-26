//! The local HTTP server that receives the permission requests of one Claude process.
//!
//! Claude calls it as a `PermissionRequest` hook and waits for the answer. Only a decision of the
//! user allows a request; everything else denies it. The settings also ask Claude to deny the
//! request by itself when the hook does not answer (`onFailure`).
//!
//! Reference: <https://code.claude.com/docs/en/hooks>.
//!
//! One thread accepts connections and serves each one in its own thread. They never block for long:
//! each wait looks at the cancel signal and at the end of the run every [`POLL_INTERVAL`], so ending
//! the server waits for all of them.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::mem;
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::agents::adapter::{Delivery, deliver};
use crate::agents::json_text::parse_json;
use crate::agents::{
    AgentAccess, AgentError, AgentEvent, AgentTask, BlockReason, CancelToken, Decision,
    PermissionId, PermissionRequest,
};
use crate::secret_files::SECRET_FILE_PATTERNS;

/// Commands that change something outside of the computer, so the user decides also in the automatic
/// mode, which could allow them. Each shell tool needs its own rule.
///
/// A rule reads the start of each part of a command, so `git -C . push` or a script that pushes does not
/// match it, and the check of the automatic mode decides.
const COMMANDS_THAT_ASK: [&str; 4] = [
    "Bash(git push *)",
    "Bash(gh *)",
    "PowerShell(git push *)",
    "PowerShell(gh *)",
];

/// How long Claude waits for the answer of the hook.
const HOOK_TIMEOUT_SECONDS: u32 = 600;

const WAITS: Waits = Waits {
    request: Duration::from_secs(5),
    // Less than the time that Claude waits, so the denial still reaches it.
    decision: Duration::from_secs(590),
};

/// How long to wait for a response to be sent, and for the other side to close the connection.
const CLOSE_WAIT: Duration = Duration::from_secs(1);

/// The standard library cannot wait for a connection, or for its data, and for a cancel at the same
/// time.
const POLL_INTERVAL: Duration = Duration::from_millis(50);

/// More connections than this wait until another one ends.
const MOST_CONNECTIONS: usize = 16;

/// What appears in the place of the secret.
const HIDDEN_TEXT: &str = "<hidden>";

/// For the first line, and again for the headers.
const LARGEST_HEAD_BYTES: u64 = 16 * 1024;
const LARGEST_BODY_BYTES: u64 = 1024 * 1024;

/// Limits of the waits for one request.
#[derive(Clone, Copy)]
struct Waits {
    /// For the whole request to arrive.
    request: Duration,
    /// For the decision of the user.
    decision: Duration,
}

/// Receives permission requests until it is dropped, and denies the ones still waiting then.
///
/// It has no `Debug`, because its address is a secret.
pub(super) struct HookServer {
    address: SocketAddr,
    secret: String,
    is_closed: Arc<AtomicBool>,
    listener: Option<JoinHandle<()>>,
}

impl HookServer {
    /// Starts to listen on a random port of this computer only.
    pub(super) fn start(
        task: &AgentTask,
        events: SyncSender<AgentEvent>,
        cancel: CancelToken,
    ) -> io::Result<Self> {
        Self::start_with_waits(task, events, cancel, WAITS)
    }

    fn start_with_waits(
        task: &AgentTask,
        events: SyncSender<AgentEvent>,
        cancel: CancelToken,
        waits: Waits,
    ) -> io::Result<Self> {
        let secret = random_secret()?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        let is_closed = Arc::new(AtomicBool::new(false));

        let desk = PermissionDesk {
            secret: secret.clone(),
            access: task.access,
            folder: task.cwd.clone(),
            events,
            cancel,
            is_closed: Arc::clone(&is_closed),
            waits,
        };
        let listener = thread::Builder::new()
            .name("claude hook".to_owned())
            .spawn(move || desk.serve(&listener))?;

        Ok(Self {
            address,
            secret,
            is_closed,
            listener: Some(listener),
        })
    }

    /// The value of `--settings`, which registers the hook for one run and changes no file.
    ///
    /// It also turns off:
    /// - the work in the background: the run ends at the first result, and a command that was still
    ///   running would be lost;
    /// - the automatic memory, which one task would leave for the next ones, outside of the project;
    /// - the artifacts, which publish a page.
    ///
    /// The tools that read files cannot open the secret files, nor anything outside of the folder of the
    /// task, except what Claude itself uses in `~/.claude`, as the rules. Claude only promises its best
    /// effort for the ones that search, and a command of a task that edits can still read anything.
    pub(super) fn settings(&self, access: AgentAccess) -> String {
        // `//` is the root of the file system, on every drive.
        let secret_files: Vec<String> = SECRET_FILE_PATTERNS
            .iter()
            .map(|pattern| format!("Read(//**/{pattern})"))
            .collect();
        let mut settings = json!({
            "autoMemoryEnabled": false,
            "enableArtifact": false,
            "env": { "CLAUDE_CODE_DISABLE_BACKGROUND_TASKS": "1" },
            "permissions": {
                "deny": secret_files,
                "blockReadsOutsideWorkingDirectories": true,
            },
            "hooks": { "PermissionRequest": [{
                "matcher": "*",
                "hooks": [{
                    "type": "http",
                    "url": format!("http://{}/{}", self.address, self.secret),
                    "timeout": HOOK_TIMEOUT_SECONDS,
                    "onFailure": "block",
                }],
            }] },
        });
        if access == AgentAccess::CanEdit {
            settings["permissions"]["ask"] = json!(COMMANDS_THAT_ASK);
        }
        settings.to_string()
    }

    /// Accepts nothing else and denies the requests that wait, without waiting for the connections to
    /// close.
    ///
    /// Call it before the process ends: its connections close then, and they would look like requests
    /// that Claude gave up on.
    pub(super) fn stop(&self) {
        self.is_closed.store(true, Ordering::Release);
    }

    /// Removes the secret from a message of Claude, which repeats the address of a hook that failed.
    pub(super) fn hide_secret(&self, message: &mut Value) {
        hide_text(message, &self.secret);
    }

    /// The same, for the error output of Claude, which may repeat its arguments.
    pub(super) fn hide_secret_in_error(&self, error: AgentError) -> AgentError {
        match error {
            AgentError::ExitedWithError(text) => {
                AgentError::ExitedWithError(text.replace(&self.secret, HIDDEN_TEXT))
            }
            error => error,
        }
    }
}

impl Drop for HookServer {
    fn drop(&mut self) {
        self.stop();
        if let Some(listener) = self.listener.take() {
            // It fails only if a thread panicked, and then its connection closed without an answer,
            // which denies the request.
            let _ = listener.join();
        }
    }
}

/// 32 random bytes, in hexadecimal.
fn random_secret() -> io::Result<String> {
    let part = || getrandom::u64().map_err(io::Error::other);
    let (first, second, third, fourth) = (part()?, part()?, part()?, part()?);
    Ok(format!(
        "{first:016x}{second:016x}{third:016x}{fourth:016x}"
    ))
}

/// Replaces `hidden` in every text inside `value`, also in the names of the fields.
fn hide_text(value: &mut Value, hidden: &str) {
    match value {
        Value::String(text) if text.contains(hidden) => {
            *text = text.replace(hidden, HIDDEN_TEXT);
        }
        Value::Array(values) => values.iter_mut().for_each(|value| hide_text(value, hidden)),
        Value::Object(fields) => {
            if fields.keys().any(|name| name.contains(hidden)) {
                *fields = mem::take(fields)
                    .into_iter()
                    .map(|(name, value)| (name.replace(hidden, HIDDEN_TEXT), value))
                    .collect();
            }
            fields
                .values_mut()
                .for_each(|value| hide_text(value, hidden));
        }
        _ => {}
    }
}

/// The answer to one permission request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    Allowed(PermissionId),
    DeniedByTheUser,
    DeniedToReadOnlyTask,
    /// Nobody decided: the request was not valid, the screen dropped it, or the run ended.
    NotDecided,
    /// The user has this request, and nobody waits for the decision anymore: the time ended, or Claude
    /// closed the connection.
    Expired(PermissionId),
}

impl Answer {
    /// What Claude reads as the reason of a denial.
    const fn message(self) -> &'static str {
        match self {
            Self::Allowed(_) => "",
            Self::DeniedByTheUser => "The user denied this request.",
            Self::DeniedToReadOnlyTask => "This task is read-only.",
            Self::NotDecided | Self::Expired(_) => "The user did not approve this request.",
        }
    }

    fn body(self) -> String {
        let decision = match self {
            Self::Allowed(_) => json!({ "behavior": "allow" }),
            _ => json!({ "behavior": "deny", "message": self.message() }),
        };
        json!({ "hookSpecificOutput": {
            "hookEventName": "PermissionRequest",
            "decision": decision,
        } })
        .to_string()
    }
}

/// How Claude explains that a file is out of the folder of the task (2.1.358, not documented).
const BLOCKED_READ: &str =
    "the permissions.blockReadsOutsideWorkingDirectories setting blocks reads";

/// The reason of a denial that Claude reports, or `None` when the user already knows it: Claude also
/// reports the denials of this hook. The user made that decision, or the hook already sent the event.
pub(super) fn untold_reason(reported: String) -> Option<BlockReason> {
    let is_from = |answer: Answer| answer.message() == reported;
    if is_from(Answer::DeniedByTheUser) || is_from(Answer::DeniedToReadOnlyTask) {
        return None;
    }
    if is_from(Answer::NotDecided) {
        return Some(BlockReason::NotDecided);
    }
    // Its text tells the user to change settings that belong to this program.
    if reported.contains(BLOCKED_READ) {
        return Some(BlockReason::OutsideOfTheProject);
    }
    Some(BlockReason::Agent(reported))
}

/// The fields of the hook input that matter here.
#[derive(Deserialize)]
struct HookInput {
    tool_name: String,
    tool_input: serde_json::Map<String, Value>,
    /// Where the tool would run. Claude may have changed it.
    cwd: Option<PathBuf>,
}

/// Everything that the threads of the connections share.
struct PermissionDesk {
    secret: String,
    access: AgentAccess,
    /// The folder of the task.
    folder: PathBuf,
    events: SyncSender<AgentEvent>,
    cancel: CancelToken,
    is_closed: Arc<AtomicBool>,
    waits: Waits,
}

impl PermissionDesk {
    fn is_stopping(&self) -> bool {
        self.is_closed.load(Ordering::Acquire) || self.cancel.is_cancelled()
    }

    /// Accepts connections until the run stops, and then waits for the ones that are open.
    fn serve(&self, listener: &TcpListener) {
        thread::scope(|scope| {
            let mut connections = Vec::with_capacity(MOST_CONNECTIONS);
            while !self.is_stopping() {
                connections.retain(|connection: &thread::ScopedJoinHandle<'_, ()>| {
                    !connection.is_finished()
                });
                if connections.len() < MOST_CONNECTIONS
                    && let Ok((stream, _)) = listener.accept()
                {
                    // When the thread cannot start, the connection closes without an answer, which
                    // denies the request.
                    if let Ok(connection) =
                        thread::Builder::new().spawn_scoped(scope, move || self.answer(&stream))
                    {
                        connections.push(connection);
                    }
                } else {
                    // No connection is waiting, or there is no place for it. An error belongs to a
                    // connection that already ended.
                    thread::sleep(POLL_INTERVAL);
                }
            }
        });
    }

    /// Answers one connection. When the answer cannot be sent, Claude denies the request itself.
    fn answer(&self, stream: &TcpStream) {
        let deadline = Instant::now() + self.waits.request;
        let mut request = BufReader::new(PatientReader {
            stream,
            deadline,
            desk: self,
        });

        let is_sent = if self.is_for_this_hook(&mut request) {
            // Claude is asking, so every failure from here on is an explicit denial.
            let answer = read_hook_input(&mut request)
                .map_or(Answer::NotDecided, |input| self.decide(input, stream));
            let body = answer.body();
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let is_sent = send_response(stream, &response).is_ok();
            self.tell_if_ended(answer, is_sent);
            is_sent
        } else {
            let response =
                "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            send_response(stream, response).is_ok()
        };

        if is_sent {
            // Closing with unread data would discard the response on its way. Nothing here matters
            // for the answer, so a failure only ends the wait.
            let _ = io::copy(
                &mut PatientReader {
                    stream,
                    deadline: Instant::now() + CLOSE_WAIT,
                    desk: self,
                },
                &mut io::sink(),
            );
        }
    }

    /// Tells that a request which the user has does not wait anymore. Not when the run is ending,
    /// because its end tells it.
    fn tell_if_ended(&self, answer: Answer, is_sent: bool) {
        let ended = match answer {
            Answer::Expired(id) => id,
            // The user allowed it, and Claude did not get the whole answer, so it denies.
            Answer::Allowed(id) if !is_sent => id,
            _ => return,
        };
        // When nobody receives the event, there is no screen with the request.
        let _ = deliver(&self.events, AgentEvent::PermissionEnded(ended), || {
            self.is_stopping()
        });
    }

    /// Reads the first line and compares it with the only accepted one.
    fn is_for_this_hook(&self, request: &mut impl BufRead) -> bool {
        read_head_line(&mut request.take(LARGEST_HEAD_BYTES))
            .is_ok_and(|line| line == format!("POST /{} HTTP/1.1", self.secret))
    }

    /// What the user sees: the input of the tool, and also the folder when it is not the one of the
    /// task, because the same command does another thing there.
    fn details_of(&self, input: &HookInput) -> Value {
        match &input.cwd {
            Some(cwd) if !is_same_folder(cwd, &self.folder) => {
                json!({ "cwd": cwd, "tool_input": input.tool_input })
            }
            _ => json!(input.tool_input),
        }
    }

    /// Asks the user, unless the task is read-only.
    fn decide(&self, input: HookInput, stream: &TcpStream) -> Answer {
        let deadline = Instant::now() + self.waits.decision;
        let is_late = || Instant::now() >= deadline;
        let should_stop = || self.is_stopping() || is_late();

        if self.access == AgentAccess::ReadOnly {
            let event = AgentEvent::Blocked {
                tool: input.tool_name,
                reason: BlockReason::ReadOnlyTask,
            };
            // The answer is the same when nobody receives the event.
            let _ = deliver(&self.events, event, should_stop);
            return Answer::DeniedToReadOnlyTask;
        }

        // The agent can read its own arguments, where the secret is.
        // Replaced in the final text, so no field can disappear from what the user sees.
        let details = format!("{:#}", self.details_of(&input)).replace(&self.secret, HIDDEN_TEXT);
        let (reply, decision) = sync_channel(1);
        let request = PermissionRequest::new(input.tool_name, details, reply);
        let id = request.id;
        let event = AgentEvent::Permission(request);
        if deliver(&self.events, event, should_stop) == Delivery::Delivered {
            self.wait_for_decision(id, &decision, || is_late() || is_closed_by_client(stream))
        } else {
            Answer::NotDecided
        }
    }

    /// The only place that allows a request. `is_abandoned` tells that nobody waits for the answer.
    fn wait_for_decision(
        &self,
        id: PermissionId,
        decision: &Receiver<Decision>,
        is_abandoned: impl Fn() -> bool,
    ) -> Answer {
        loop {
            let received = decision.recv_timeout(POLL_INTERVAL);
            match received {
                Ok(Decision::Deny) => return Answer::DeniedByTheUser,
                Err(RecvTimeoutError::Disconnected) => return Answer::NotDecided,
                Ok(Decision::Allow) | Err(RecvTimeoutError::Timeout) => {}
            }
            // Also after an approval, because one that comes too late does not count.
            if self.is_stopping() {
                return Answer::NotDecided;
            }
            if is_abandoned() {
                return Answer::Expired(id);
            }
            if received == Ok(Decision::Allow) {
                return Answer::Allowed(id);
            }
        }
    }
}

/// Whether the other side closed the connection, or it broke, while the answer was not sent yet.
///
/// A client that closed only its sending side looks the same. Claude does not do it (2.1.358).
fn is_closed_by_client(stream: &TcpStream) -> bool {
    let peeked = stream
        .set_nonblocking(true)
        .and_then(|()| stream.peek(&mut [0]));
    match peeked {
        Ok(length) => length == 0,
        Err(error) => error.kind() != io::ErrorKind::WouldBlock,
    }
}

/// Whether both are the same folder, written in any way. A folder that cannot be found is another one.
fn is_same_folder(one: &Path, other: &Path) -> bool {
    match (one.canonicalize(), other.canonicalize()) {
        (Ok(one), Ok(other)) => one == other,
        _ => false,
    }
}

/// Reads from a connection until the deadline. After the end of the run it still reads what already
/// arrived, so a valid request gets its denial, but it waits for nothing else.
struct PatientReader<'a> {
    stream: &'a TcpStream,
    deadline: Instant,
    desk: &'a PermissionDesk,
}

impl Read for PatientReader<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        // A read timeout would be simpler, but on Windows a socket is not reliable after one, see
        // `SO_RCVTIMEO` in
        // https://learn.microsoft.com/windows/win32/winsock/sol-socket-socket-options
        self.stream.set_nonblocking(true)?;
        loop {
            if Instant::now() >= self.deadline {
                return Err(io::ErrorKind::TimedOut.into());
            }
            match self.stream.read(buffer) {
                Err(error)
                    if error.kind() == io::ErrorKind::WouldBlock && !self.desk.is_stopping() =>
                {
                    thread::sleep(POLL_INTERVAL);
                }
                result => return result,
            }
        }
    }
}

/// Reads one line without its line break. A line cut by the size limit or by the end of the data is
/// an error.
fn read_head_line(reader: &mut impl BufRead) -> io::Result<String> {
    let mut line = String::new();
    reader.read_line(&mut line)?;
    line.strip_suffix("\r\n")
        .map(str::to_owned)
        .ok_or_else(|| io::ErrorKind::InvalidData.into())
}

/// Reads the headers and the body, or returns `None` when they are too large, incomplete or not
/// valid.
fn read_hook_input(request: &mut impl BufRead) -> Option<HookInput> {
    let length = read_body_length(&mut request.take(LARGEST_HEAD_BYTES))
        .filter(|length| *length <= LARGEST_BODY_BYTES)?;
    let mut body = Vec::new();
    let read = request.take(length).read_to_end(&mut body).ok()?;
    if u64::try_from(read).ok()? != length {
        return None;
    }
    parse_json(&body).ok()
}

/// Reads the headers until the empty line that ends them.
fn read_body_length(headers: &mut impl BufRead) -> Option<u64> {
    let mut length = None;
    loop {
        let line = read_head_line(headers).ok()?;
        if line.is_empty() {
            return length;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("Content-Length")
        {
            length = value.trim().parse().ok();
        }
    }
}

/// Sends the response and tells the other side that nothing else comes. After an error, the other side
/// did not get the whole response.
fn send_response(mut stream: &TcpStream, response: &str) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_write_timeout(Some(CLOSE_WAIT))?;
    stream.write_all(response.as_bytes())?;
    // The whole response is already on its way, so this is not a failure to send it.
    let _ = stream.shutdown(Shutdown::Write);
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::TrySendError;

    use super::*;
    use crate::agents::AgentMode;

    const DEADLINE: Duration = Duration::from_secs(5);
    /// Much less than the waits of the server, so it proves that something interrupted them.
    const SOON: Duration = Duration::from_secs(2);

    const SHORT_WAITS: Waits = Waits {
        request: Duration::from_millis(300),
        decision: Duration::from_millis(300),
    };

    struct Setup {
        server: HookServer,
        events: Receiver<AgentEvent>,
        cancel: CancelToken,
    }

    fn start(access: AgentAccess) -> Setup {
        start_with(access, WAITS, 8)
    }

    fn start_with(access: AgentAccess, waits: Waits, waiting_events: usize) -> Setup {
        start_with_sender(access, waits, waiting_events).0
    }

    /// The same, with also a sender, so the test can fill the channel.
    fn start_with_sender(
        access: AgentAccess,
        waits: Waits,
        waiting_events: usize,
    ) -> (Setup, SyncSender<AgentEvent>) {
        let (sender, events) = sync_channel(waiting_events);
        let cancel = CancelToken::new();
        let task = AgentTask {
            prompt: String::new(),
            cwd: std::env::temp_dir(),
            model: None,
            access,
            mode: AgentMode::Automatic,
            use_mcp_servers: false,
        };
        let server = HookServer::start_with_waits(&task, sender.clone(), cancel.clone(), waits)
            .expect("the server should start");
        let setup = Setup {
            server,
            events,
            cancel,
        };
        (setup, sender)
    }

    impl Setup {
        fn connect(&self) -> TcpStream {
            let stream = TcpStream::connect(self.server.address).expect("a connection");
            stream
                .set_read_timeout(Some(DEADLINE))
                .expect("a read timeout");
            stream
        }

        /// Sends a request and returns the connection, without waiting for the answer.
        fn send(&self, request_line: &str, headers: &str, body: &[u8]) -> TcpStream {
            let mut stream = self.connect();
            write!(stream, "{request_line}\r\n{headers}\r\n").expect("the head should be sent");
            stream.write_all(body).expect("the body should be sent");
            stream
        }

        fn post(&self, body: &[u8]) -> TcpStream {
            let headers = format!("Host: localhost\r\ncontent-length: {}\r\n", body.len());
            self.send(&self.valid_request_line(), &headers, body)
        }

        fn valid_request_line(&self) -> String {
            format!("POST /{} HTTP/1.1", self.server.secret)
        }

        fn next_permission(&self) -> PermissionRequest {
            match self.events.recv_timeout(DEADLINE) {
                Ok(AgentEvent::Permission(request)) => request,
                other => panic!("unexpected event: {other:?}"),
            }
        }

        fn assert_next_is_the_end_of(&self, request: PermissionId) {
            let event = self.events.recv_timeout(DEADLINE);
            assert!(
                matches!(event, Ok(AgentEvent::PermissionEnded(id)) if id == request),
                "{event:?}"
            );
        }

        /// Ends the server, which waits for every connection, and looks at what is left in the channel.
        fn assert_nothing_else_is_told(self) {
            drop(self.server);
            let event = self.events.recv_timeout(DEADLINE);
            assert!(
                matches!(event, Err(RecvTimeoutError::Disconnected)),
                "{event:?}"
            );
        }
    }

    fn hook_input(tool: &str, input: &Value) -> Vec<u8> {
        json!({ "hook_event_name": "PermissionRequest", "tool_name": tool, "tool_input": input })
            .to_string()
            .into_bytes()
    }

    fn write_request() -> Vec<u8> {
        hook_input(
            "Write",
            &json!({ "file_path": "a.txt", "content": "ação\nend" }),
        )
    }

    fn read_response(mut stream: TcpStream) -> String {
        let mut response = String::new();
        stream
            .read_to_string(&mut response)
            .expect("a complete response");
        response
    }

    /// The decision that Claude reads from the response.
    fn behavior(stream: TcpStream) -> String {
        let response = read_response(stream);
        let (head, body) = response.split_once("\r\n\r\n").expect("a head and a body");
        assert!(head.starts_with("HTTP/1.1 200 "), "{head}");
        assert!(
            head.contains(&format!("\r\nContent-Length: {}", body.len())),
            "{head}"
        );
        let body: Value = serde_json::from_str(body).expect("a JSON body");
        let output = &body["hookSpecificOutput"];
        assert_eq!(output["hookEventName"], "PermissionRequest");
        let decision = &output["decision"];
        assert_eq!(
            decision["message"].is_string(),
            decision["behavior"] == "deny"
        );
        decision["behavior"]
            .as_str()
            .expect("a behavior")
            .to_owned()
    }

    #[test]
    fn hook_allows_only_on_allow_decision() {
        let setup = start(AgentAccess::CanEdit);
        for (decision, expected) in [
            (Some(Decision::Allow), "allow"),
            (Some(Decision::Deny), "deny"),
            (None, "deny"),
        ] {
            let client = setup.post(&write_request());
            let request = setup.next_permission();
            if let Some(decision) = decision {
                request.reply.send(decision).expect("the hook is waiting");
            }
            drop(request);

            assert_eq!(behavior(client), expected, "{decision:?}");
        }
    }

    #[test]
    fn the_user_sees_the_whole_input() {
        let setup = start(AgentAccess::CanEdit);
        let input =
            json!({ "command": "echo ação", "content": "x".repeat(700_000), "z": [1, null] });
        let _client = setup.post(&hook_input("Bash", &input));

        let request = setup.next_permission();

        assert_eq!(request.tool, "Bash");
        let details: Value = serde_json::from_str(&request.details).expect("JSON details");
        assert_eq!(details, input);
    }

    /// Claude may change its folder without a request, and the same command does another thing there.
    #[test]
    fn the_user_sees_the_folder_when_it_is_not_the_one_of_the_task() {
        let setup = start(AgentAccess::CanEdit);
        let details_in = |cwd: Value| {
            let input = json!({
                "tool_name": "Bash", "tool_input": { "command": "rm -rf ./*" }, "cwd": cwd,
            });
            let _client = setup.post(input.to_string().as_bytes());
            let details = setup.next_permission().details;
            serde_json::from_str::<Value>(&details).expect("JSON details")
        };
        let task_folder = std::env::temp_dir();
        let same_folder = task_folder.join(".").join("");
        let another = task_folder.parent().expect("a parent");
        let command = json!({ "command": "rm -rf ./*" });

        for same in [json!(null), json!(task_folder), json!(same_folder)] {
            assert_eq!(details_in(same.clone()), command, "{same}");
        }
        for other in [json!(another), json!(task_folder.join("missing folder"))] {
            assert_eq!(
                details_in(other.clone()),
                json!({ "cwd": other, "tool_input": command })
            );
        }
    }

    /// The agent can read its own arguments, where the address is.
    #[test]
    fn the_details_do_not_show_the_secret() {
        let setup = start(AgentAccess::CanEdit);
        let secret = &setup.server.secret;
        let mut input = json!({ "command": format!("curl /{secret}") });
        input[format!("key {secret}")] = json!(1);
        let _client = setup.post(&hook_input("Bash", &input));

        let details = setup.next_permission().details;

        assert!(!details.contains(secret), "{details}");
        assert!(details.contains("curl /<hidden>"), "{details}");
        assert!(details.contains("key <hidden>"), "{details}");
    }

    #[test]
    fn each_request_has_its_own_decision() {
        let setup = start(AgentAccess::CanEdit);
        let first = setup.post(&hook_input("First", &json!({})));
        let first_request = setup.next_permission();
        let second = setup.post(&hook_input("Second", &json!({})));
        let second_request = setup.next_permission();
        assert_eq!(second_request.tool, "Second");

        let allowed = second_request.reply.send(Decision::Allow);
        allowed.expect("the hook is waiting");
        assert_eq!(behavior(second), "allow");
        let denied = first_request.reply.send(Decision::Deny);
        denied.expect("the first request is still waiting");
        assert_eq!(behavior(first), "deny");
    }

    #[test]
    fn hook_denies_when_receiver_is_gone() {
        let Setup {
            server,
            events,
            cancel,
        } = start(AgentAccess::CanEdit);
        drop(events);
        let (_sender, events) = sync_channel(1);
        let setup = Setup {
            server,
            events,
            cancel,
        };

        assert_eq!(behavior(setup.post(&write_request())), "deny");
    }

    #[test]
    fn hook_denies_when_cancelled() {
        let setup = start(AgentAccess::CanEdit);
        let client = setup.post(&write_request());
        let request = setup.next_permission();

        setup.cancel.cancel();
        // Too late. It fails when the hook already answered.
        let _ = request.reply.send(Decision::Allow);

        assert_eq!(behavior(client), "deny");
    }

    /// A request that already arrived, answered without the accepting thread, so the test chooses
    /// when the cancel comes.
    fn answer_arrived_request(cancel: &CancelToken, events: SyncSender<AgentEvent>) -> TcpStream {
        answer_arrived_request_on(cancel, events).0
    }

    /// The same, with also the side of the server, so the test can break it.
    fn answer_arrived_request_on(
        cancel: &CancelToken,
        events: SyncSender<AgentEvent>,
    ) -> (TcpStream, TcpStream) {
        let desk = PermissionDesk {
            secret: "secret".to_owned(),
            access: AgentAccess::CanEdit,
            folder: PathBuf::new(),
            events,
            cancel: cancel.clone(),
            is_closed: Arc::new(AtomicBool::new(false)),
            waits: WAITS,
        };
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port");
        let address = listener.local_addr().expect("an address");
        let mut client = TcpStream::connect(address).expect("a connection");
        let body = write_request();
        let length = body.len();
        write!(
            client,
            "POST /secret HTTP/1.1\r\nContent-Length: {length}\r\n\r\n"
        )
        .expect("the head should be sent");
        client.write_all(&body).expect("the body should be sent");
        let (stream, _) = listener.accept().expect("the connection");
        let server_side = stream.try_clone().expect("another handle");
        thread::spawn(move || desk.answer(&stream));
        (client, server_side)
    }

    /// The run may stop before the thread of the connection reads the request.
    #[test]
    fn denies_a_request_that_arrived_but_was_not_read_before_a_cancel() {
        let (events, receiver) = sync_channel(1);
        let cancel = CancelToken::new();
        cancel.cancel();

        assert_eq!(behavior(answer_arrived_request(&cancel, events)), "deny");

        assert!(receiver.recv().is_err());
    }

    #[test]
    fn a_cancel_interrupts_a_request_that_waits_for_a_full_channel() {
        let (events, _receiver) = sync_channel(1);
        events.send(AgentEvent::Finished).expect("room for one");
        let cancel = CancelToken::new();
        let client = answer_arrived_request(&cancel, events);
        // Enough for the request to be waiting. The test also passes when it is not waiting yet.
        thread::sleep(POLL_INTERVAL * 3);

        cancel.cancel();

        assert_eq!(behavior(client), "deny");
    }

    #[test]
    fn hook_denies_when_the_run_ends() {
        let setup = start(AgentAccess::CanEdit);
        let client = setup.post(&write_request());
        let request = setup.next_permission();

        let start = Instant::now();
        drop(setup.server);

        assert!(start.elapsed() < SOON);
        assert!(request.reply.send(Decision::Allow).is_err());
        assert_eq!(behavior(client), "deny");
    }

    #[test]
    fn hook_denies_when_the_user_takes_too_long() {
        let setup = start_with(AgentAccess::CanEdit, SHORT_WAITS, 8);
        let client = setup.post(&write_request());
        let request = setup.next_permission();

        assert_eq!(behavior(client), "deny");
        assert!(request.reply.send(Decision::Allow).is_err());
    }

    #[test]
    fn an_expired_request_is_told() {
        let setup = start_with(AgentAccess::CanEdit, SHORT_WAITS, 8);
        let client = setup.post(&write_request());
        let request = setup.next_permission();

        setup.assert_next_is_the_end_of(request.id);

        assert!(request.reply.send(Decision::Allow).is_err());
        assert_eq!(behavior(client), "deny");
        setup.assert_nothing_else_is_told();
    }

    /// Claude gave up on the tool, long before the time of the user ends.
    #[test]
    fn a_request_whose_connection_closed_is_told() {
        let setup = start(AgentAccess::CanEdit);
        let client = setup.post(&write_request());
        let request = setup.next_permission();

        drop(client);

        setup.assert_next_is_the_end_of(request.id);
        assert!(request.reply.send(Decision::Allow).is_err());
        setup.assert_nothing_else_is_told();
    }

    /// The click and the end of the connection may come together: the request ends, and only once.
    #[test]
    fn an_approval_of_a_request_whose_connection_closed_does_not_count() {
        let setup = start(AgentAccess::CanEdit);
        let client = setup.post(&write_request());
        let request = setup.next_permission();

        drop(client);
        // It fails when the hook already saw the end of the connection.
        let _ = request.reply.send(Decision::Allow);

        setup.assert_next_is_the_end_of(request.id);
        setup.assert_nothing_else_is_told();
    }

    #[test]
    fn an_allowed_answer_that_cannot_be_sent_is_told() {
        let (events, receiver) = sync_channel(8);
        let (client, server_side) = answer_arrived_request_on(&CancelToken::new(), events);
        let Ok(AgentEvent::Permission(request)) = receiver.recv_timeout(DEADLINE) else {
            panic!("a permission request should come first");
        };
        // Claude still waits, so only the sending fails.
        server_side
            .shutdown(Shutdown::Write)
            .expect("the connection is open");

        let allowed = request.reply.send(Decision::Allow);

        allowed.expect("the hook is waiting");
        let event = receiver.recv_timeout(DEADLINE);
        assert!(
            matches!(event, Ok(AgentEvent::PermissionEnded(id)) if id == request.id),
            "{event:?}"
        );
        assert_eq!(read_response(client), "");
    }

    /// Dropping the request without a decision is also something that the screen did.
    #[test]
    fn a_decided_request_is_not_told_as_ended() {
        for decision in [Some(Decision::Allow), Some(Decision::Deny), None] {
            let setup = start(AgentAccess::CanEdit);
            let client = setup.post(&write_request());
            let PermissionRequest { reply, .. } = setup.next_permission();
            if let Some(decision) = decision {
                reply.send(decision).expect("the hook is waiting");
            }
            drop(reply);
            behavior(client);

            setup.assert_nothing_else_is_told();
        }
    }

    /// The end of the run and the stop already tell it.
    #[test]
    fn the_end_of_a_run_does_not_tell_its_requests_as_ended() {
        for is_cancelled in [false, true] {
            let setup = start(AgentAccess::CanEdit);
            let client = setup.post(&write_request());
            let _request = setup.next_permission();
            if is_cancelled {
                setup.cancel.cancel();
            } else {
                setup.server.stop();
            }
            // The process ends after that, and its connections close.
            drop(client);

            setup.assert_nothing_else_is_told();
        }
    }

    /// The end of a request waits for a place in the channel, and the end of the run cannot wait for it.
    #[test]
    fn the_end_of_the_server_interrupts_an_event_that_waits_for_a_full_channel() {
        let (setup, sender) = start_with_sender(AgentAccess::CanEdit, WAITS, 1);
        let client = setup.post(&write_request());
        let request = setup.next_permission();
        sender.send(AgentEvent::Finished).expect("room for one");

        drop(client);
        // The hook drops the other side when it sees that the connection closed. An approval that it reads
        // before that does not count.
        let start = Instant::now();
        while !matches!(
            request.reply.try_send(Decision::Allow),
            Err(TrySendError::Disconnected(_))
        ) {
            assert!(
                start.elapsed() < DEADLINE,
                "the closed connection was not seen"
            );
            thread::yield_now();
        }

        let (done, is_done) = sync_channel(1);
        let server = setup.server;
        // In another thread, so that an end that never comes fails the test instead of hanging it.
        thread::spawn(move || {
            server.stop();
            drop(server);
            done.send(())
        });
        is_done.recv_timeout(SOON).expect("the server should end");
        assert!(matches!(setup.events.try_recv(), Ok(AgentEvent::Finished)));
        assert!(setup.events.try_recv().is_err());
    }

    #[test]
    fn a_denial_that_the_user_knows_is_not_told_again() {
        let untold = |answer: Answer| untold_reason(answer.message().to_owned());

        assert_eq!(untold(Answer::DeniedByTheUser), None);
        assert_eq!(untold(Answer::DeniedToReadOnlyTask), None);
        assert_eq!(untold(Answer::NotDecided), Some(BlockReason::NotDecided));
        assert_eq!(
            untold_reason("Too risky".to_owned()),
            Some(BlockReason::Agent("Too risky".to_owned()))
        );
    }

    /// The text is the one of a real run (2.1.358), with other folders.
    #[test]
    fn a_read_out_of_the_project_has_its_own_reason() {
        let reported = "C:\\work\\note.txt is outside C:\\work\\project; the \
            permissions.blockReadsOutsideWorkingDirectories setting blocks reads outside the working \
            directories. Ask the user to add the directory with /add-dir, or to remove that setting \
            and restart Claude Code.";

        assert_eq!(
            untold_reason(reported.to_owned()),
            Some(BlockReason::OutsideOfTheProject)
        );
    }

    #[test]
    fn read_only_task_denies_without_asking() {
        let setup = start(AgentAccess::ReadOnly);

        assert_eq!(behavior(setup.post(&write_request())), "deny");

        let event = setup.events.try_recv();
        assert!(
            matches!(&event, Ok(AgentEvent::Blocked { tool, reason: BlockReason::ReadOnlyTask })
                if tool == "Write"),
            "{event:?}"
        );
        assert!(setup.events.try_recv().is_err());
    }

    #[test]
    fn hook_rejects_unknown_path() {
        let setup = start(AgentAccess::CanEdit);
        let secret = setup.server.secret.clone();
        let body = write_request();
        let headers = format!("Content-Length: {}\r\n", body.len());
        for request_line in [
            "POST / HTTP/1.1".to_owned(),
            "POST /other HTTP/1.1".to_owned(),
            format!("POST /{} HTTP/1.1", &secret[1..]),
            format!("POST /{secret}/ HTTP/1.1"),
            format!("POST /{secret}?x=1 HTTP/1.1"),
            format!("GET /{secret} HTTP/1.1"),
            format!("OPTIONS /{secret} HTTP/1.1"),
            "nonsense".to_owned(),
            String::new(),
        ] {
            let response = read_response(setup.send(&request_line, &headers, &body));

            assert!(response.starts_with("HTTP/1.1 404 "), "{request_line}");
            assert!(!response.contains(&secret), "{request_line}");
        }
        assert!(setup.events.try_recv().is_err());
    }

    /// The path is right, so Claude is asking, and it gets an explicit denial.
    #[test]
    fn hook_denies_a_head_that_it_cannot_read() {
        let setup = start_with(AgentAccess::CanEdit, SHORT_WAITS, 8);
        let line = setup.valid_request_line();
        let limit = usize::try_from(LARGEST_HEAD_BYTES).expect("a small number");
        let too_large = format!("X-Long: {}\r\nContent-Length: 2\r\n", "x".repeat(limit));
        let mut not_text = setup.connect();
        write!(not_text, "{line}\r\nX-Bytes: ").expect("the head should be sent");
        not_text
            .write_all(b"\xff\xfe\r\nContent-Length: 2\r\n\r\n{}")
            .expect("the rest should be sent");
        let mut incomplete = setup.connect();
        write!(incomplete, "{line}\r\nContent-Le").expect("the head should be sent");

        let requests = [setup.send(&line, &too_large, b"{}"), not_text, incomplete];

        for (number, client) in requests.into_iter().enumerate() {
            assert_eq!(behavior(client), "deny", "request {number}");
        }
        assert!(setup.events.try_recv().is_err());
    }

    #[test]
    fn a_first_line_that_is_too_large_is_an_unknown_path() {
        let setup = start(AgentAccess::CanEdit);
        let limit = usize::try_from(LARGEST_HEAD_BYTES).expect("a small number");
        let line = format!("{}{}", setup.valid_request_line(), "x".repeat(limit));

        let response = read_response(setup.send(&line, "", b""));

        assert!(response.starts_with("HTTP/1.1 404 "), "{response}");
    }

    /// Claude cuts long texts, and the cut may leave half of a character.
    #[test]
    fn a_request_with_half_of_a_character_is_shown() {
        let setup = start(AgentAccess::CanEdit);
        let _client =
            setup.post(br#"{"tool_name":"Bash","tool_input":{"command":"echo \ud83d; ls"}}"#);

        let details = setup.next_permission().details;

        assert!(details.contains("echo \u{fffd}; ls"), "{details}");
    }

    #[test]
    fn hook_denies_a_body_that_it_cannot_read() {
        let setup = start_with(AgentAccess::CanEdit, SHORT_WAITS, 8);
        let line = setup.valid_request_line();
        let body = write_request();
        let mut too_large = write_request();
        too_large.resize(
            usize::try_from(LARGEST_BODY_BYTES).expect("a number") + 1,
            b' ',
        );

        let requests = [
            setup.post(b""),
            setup.post(b"not JSON"),
            setup.post(b"[]"),
            setup.post(br#"{"tool_input":{}}"#),
            setup.post(br#"{"tool_name":"Write"}"#),
            setup.post(br#"{"tool_name":"Write","tool_input":null}"#),
            setup.post(&too_large),
            // Without a length, with a wrong one, and with a body that never ends.
            setup.send(&line, "", &body),
            setup.send(&line, "Content-Length: many\r\n", &body),
            setup.send(&line, "Content-Length: 99999999999999999999999\r\n", &body),
            setup.send(
                &line,
                "Transfer-Encoding: chunked\r\n",
                b"2\r\n{}\r\n0\r\n\r\n",
            ),
            setup.send(&line, "Content-Length: 5000\r\n", &body),
        ];

        for (number, client) in requests.into_iter().enumerate() {
            assert_eq!(behavior(client), "deny", "request {number}");
        }
        assert!(setup.events.try_recv().is_err());
    }

    #[test]
    fn accepts_a_body_of_the_largest_size() {
        let setup = start(AgentAccess::CanEdit);
        let mut body = write_request();
        body.resize(usize::try_from(LARGEST_BODY_BYTES).expect("a number"), b' ');
        let client = setup.post(&body);

        let reply = setup.next_permission().reply;

        reply.send(Decision::Allow).expect("the hook is waiting");
        assert_eq!(behavior(client), "allow");
    }

    #[test]
    fn a_stuck_client_blocks_nobody() {
        let setup = start(AgentAccess::CanEdit);
        let silent = setup.connect();
        let half_head = setup.send(&setup.valid_request_line(), "X-Half: ", b"");
        let half_body = setup.send(&setup.valid_request_line(), "Content-Length: 9\r\n", b"{");

        let client = setup.post(&write_request());
        let reply = setup.next_permission().reply;
        reply.send(Decision::Allow).expect("the hook is waiting");
        assert_eq!(behavior(client), "allow");

        let start = Instant::now();
        drop(setup.server);
        assert!(start.elapsed() < SOON);
        drop((silent, half_head));
        assert_eq!(behavior(half_body), "deny");
    }

    #[test]
    fn stuck_clients_lose_their_place() {
        let setup = start_with(AgentAccess::ReadOnly, SHORT_WAITS, 8);
        let stuck: Vec<TcpStream> = (0..MOST_CONNECTIONS).map(|_| setup.connect()).collect();

        assert_eq!(behavior(setup.post(&write_request())), "deny");
        assert!(matches!(
            setup.events.try_recv(),
            Ok(AgentEvent::Blocked { .. })
        ));
        drop(stuck);
    }

    #[test]
    fn the_settings_point_to_a_secret_local_address_that_fails_closed() {
        let setup = start(AgentAccess::CanEdit);
        let secret = &setup.server.secret;
        assert_eq!(secret.len(), 64);
        assert!(secret.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert_ne!(secret, &start(AgentAccess::CanEdit).server.secret);
        let address = setup.server.address;
        assert!(address.ip().is_loopback());

        for access in [AgentAccess::ReadOnly, AgentAccess::CanEdit] {
            assert_eq!(
                settings_of(&setup.server, access)["hooks"],
                json!({ "PermissionRequest": [{ "matcher": "*", "hooks": [{
                    "type": "http",
                    "url": format!("http://127.0.0.1:{}/{secret}", address.port()),
                    "timeout": 600,
                    "onFailure": "block",
                }] }] })
            );
        }
    }

    fn settings_of(server: &HookServer, access: AgentAccess) -> Value {
        serde_json::from_str(&server.settings(access)).expect("JSON")
    }

    #[test]
    fn no_task_reads_secret_files_or_files_outside_of_the_project() {
        let server = start(AgentAccess::ReadOnly).server;
        for access in [AgentAccess::ReadOnly, AgentAccess::CanEdit] {
            let permissions = &settings_of(&server, access)["permissions"];

            let rules = permissions["deny"].as_array().expect("rules");
            assert_eq!(rules.len(), SECRET_FILE_PATTERNS.len());
            assert!(rules.contains(&json!("Read(//**/.env)")), "{rules:?}");
            assert!(rules.contains(&json!("Read(//**/*.pem)")), "{rules:?}");
            assert_eq!(permissions["blockReadsOutsideWorkingDirectories"], true);
        }
    }

    #[test]
    fn a_task_that_edits_asks_before_it_changes_something_outside_of_the_computer() {
        let server = start(AgentAccess::CanEdit).server;
        let rules_of = |access| settings_of(&server, access)["permissions"]["ask"].clone();

        assert_eq!(
            rules_of(AgentAccess::CanEdit),
            json!([
                "Bash(git push *)",
                "Bash(gh *)",
                "PowerShell(git push *)",
                "PowerShell(gh *)",
            ])
        );
        // It has no tool that runs commands.
        assert_eq!(rules_of(AgentAccess::ReadOnly), Value::Null);
    }

    #[test]
    fn no_task_leaves_anything_running_remembered_or_published() {
        let server = start(AgentAccess::CanEdit).server;
        for access in [AgentAccess::ReadOnly, AgentAccess::CanEdit] {
            let settings = settings_of(&server, access);

            assert_eq!(settings["env"]["CLAUDE_CODE_DISABLE_BACKGROUND_TASKS"], "1");
            assert_eq!(settings["autoMemoryEnabled"], false);
            assert_eq!(settings["enableArtifact"], false);
        }
    }

    /// Claude puts the address of a hook that failed in its messages (see `hook_failure_run.jsonl`).
    #[test]
    fn hides_the_secret_of_the_messages() {
        let setup = start(AgentAccess::CanEdit);
        let secret = setup.server.secret.clone();
        let mut message = json!({
            "reason": format!("[http://127.0.0.1:1/{secret}]: failed"),
            "content": [{ "text": secret }, 1, "other"],
            "input": { "path": "a.txt" },
        });
        message["input"][format!("key {secret}")] = json!(secret);

        setup.server.hide_secret(&mut message);

        assert_eq!(
            message,
            json!({
                "reason": "[http://127.0.0.1:1/<hidden>]: failed",
                "content": [{ "text": "<hidden>" }, 1, "other"],
                "input": { "path": "a.txt", "key <hidden>": "<hidden>" },
            })
        );
    }
}
