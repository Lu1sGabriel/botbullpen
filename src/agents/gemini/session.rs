//! One turn of Gemini: starts the CLI, prepares a session and follows the prompt until the answer.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::limits::read_gemini_usage;
use super::project_files::check_project_files;
use super::protocol::{
    AUTOMATIC_MODE, GeminiMessage, MANUAL_MODE, MESSAGE_STARTS, PROTOCOL_VERSION, PermissionAsked,
    can_be_allowed_once, cancelled_permission, error_response, failure_reason, gemini_mode_id,
    initialize_params, is_another_model, is_described, model_option, parse_gemini_message,
    permission_result, request, response, tool_name, update_tool_call,
};
use crate::agents::adapter::{
    USAGE_LIMIT, may_tell_quota, tell, tell_quota, tell_the_end, tool_failed,
};
use crate::agents::{
    Agent, AgentAccess, AgentError, AgentEvent, AgentTask, BlockReason, CancelToken, Decision,
    JsonLinesProcess, Notice, PermissionId, PermissionRequest,
};

/// How long the CLI may take to end the session and exit. It took less than 2 seconds in version
/// 1.6.4, and most of it is [`PAUSE_AFTER_CLOSE`].
const EXIT_GRACE: Duration = Duration::from_secs(5);

/// The CLI answers that the session is closed before it saves that the commands in the background
/// ended. Without the pause, `agy server` would continue the conversation when it starts.
const PAUSE_AFTER_CLOSE: Duration = Duration::from_millis(1500);

/// How often the decisions of the user are looked at while the CLI may send messages too. The
/// standard library cannot wait for both at the same time.
const DECISION_CHECK_INTERVAL: Duration = Duration::from_millis(50);

/// How long the CLI may take until it is ready for the prompt. It took less than 3 seconds in version
/// 1.6.4, and the first start of the day or a slow MCP server may take much longer.
const PREPARATION_LIMIT: Duration = Duration::from_secs(60);

/// The longest text accepted between two tool calls. It comes in pieces, so only this keeps an agent
/// that never stops writing from filling the memory.
const LONGEST_ANSWER_BYTES: usize = 1024 * 1024;

/// How long a wait without a limit takes before it starts again. Any value works.
const ONE_WAIT: Duration = Duration::from_secs(60);

/// Runs each task in a new process of the user's own Antigravity CLI.
#[derive(Debug, Clone)]
pub struct GeminiAgent {
    program: PathBuf,
    preparation_limit: Duration,
}

impl GeminiAgent {
    /// `program` is the full path of the CLI, as [`locate_program`](crate::agents::locate_program)
    /// returns it.
    #[must_use]
    pub fn new(program: PathBuf) -> Self {
        Self {
            program,
            preparation_limit: PREPARATION_LIMIT,
        }
    }

    /// Changes how long the CLI may take until it is ready for the prompt, which is one minute. The
    /// turn itself has no limit.
    #[must_use]
    pub fn with_preparation_limit(self, preparation_limit: Duration) -> Self {
        Self {
            preparation_limit,
            ..self
        }
    }

    /// Refuses a project whose files would make the CLI run commands. An agent may have written them,
    /// so each start looks again.
    fn start_cli(
        &self,
        task: &AgentTask,
        cancel: &CancelToken,
    ) -> Result<JsonLinesProcess, AgentError> {
        check_project_files(&task.cwd)?;
        let arguments = ["acp".to_owned()];
        JsonLinesProcess::start_with_grace(
            &self.program,
            &arguments,
            &task.cwd,
            MESSAGE_STARTS,
            cancel,
            EXIT_GRACE,
        )
    }
}

impl Agent for GeminiAgent {
    fn check_project(&self, folder: &Path) -> Result<(), AgentError> {
        check_project_files(folder)
    }

    fn run(
        &self,
        task: &AgentTask,
        events: &SyncSender<AgentEvent>,
        cancel: &CancelToken,
    ) -> Result<String, AgentError> {
        let result = self.start_cli(task, cancel).and_then(|process| {
            let mut conversation = Conversation {
                task,
                events,
                cancel,
                process,
                ready_deadline: Instant::now().checked_add(self.preparation_limit),
                last_request_id: 0,
                session_id: String::new(),
                reported_mode: String::new(),
                confirmed_mode: None,
                pending_permissions: Vec::new(),
                tool_calls: HashMap::new(),
                denied_tool_calls: HashSet::new(),
                was_denied: false,
                current_message: String::new(),
                current_message_id: None,
            };
            let result = conversation.converse();
            conversation.end();
            result
        });
        // Only after the conversation ended.
        if may_tell_quota(&result) {
            let usage = read_gemini_usage(&self.program, &task.cwd, USAGE_LIMIT, cancel);
            tell_quota(events, cancel, usage);
        }
        tell_the_end(events, cancel, result)
    }
}

/// One session with one prompt, and everything that happens until its answer.
struct Conversation<'a> {
    task: &'a AgentTask,
    events: &'a SyncSender<AgentEvent>,
    cancel: &'a CancelToken,
    process: JsonLinesProcess,
    /// When the CLI must be ready for the prompt. `None` is no limit, as during the turn.
    ready_deadline: Option<Instant>,
    last_request_id: u64,
    /// Empty until the CLI creates the session.
    session_id: String,
    /// The last mode that the CLI told.
    reported_mode: String,
    /// The mode that the CLI accepted. Any other mode is an error after that.
    confirmed_mode: Option<&'static str>,
    pending_permissions: Vec<PendingPermission>,
    /// What is known about each tool call that did not end, by its id. A permission request may tell
    /// only what changed since.
    tool_calls: HashMap<String, Value>,
    /// The ids of the ones that were denied. The agent repeats a denial as a failure of the tool.
    denied_tool_calls: HashSet<String>,
    /// Whether a request was denied and no other tool call came after it.
    was_denied: bool,
    /// The text of the agent since its last tool call.
    current_message: String,
    /// The protocol message that the last piece of text belongs to, if the CLI told it.
    current_message_id: Option<String>,
}

/// A permission request that the user did not decide yet. Dropping it tells the user's side that
/// the decision does not matter anymore.
struct PendingPermission {
    /// The id of the message of the agent.
    id: Value,
    /// The id that the user's side knows.
    permission_id: PermissionId,
    /// Empty for a tool call that is not known here.
    tool_call_id: String,
    options: Value,
    decision: Receiver<Decision>,
}

impl Conversation<'_> {
    fn converse(&mut self) -> Result<String, AgentError> {
        let agent = self.request("initialize", &initialize_params())?;
        if agent["protocolVersion"] != PROTOCOL_VERSION {
            return Err(AgentError::Protocol(format!(
                "protocol version {} instead of {PROTOCOL_VERSION}",
                agent["protocolVersion"]
            )));
        }

        let model = self.open_session()?;
        let is_fallback = self.choose_mode()?;
        self.tell(AgentEvent::Started { model })?;
        if is_fallback {
            self.tell(AgentEvent::ManualModeFallback)?;
        }

        self.ready_deadline = None;
        let turn = self.try_request(
            "session/prompt",
            &json!({
                "sessionId": self.session_id,
                "prompt": [{ "type": "text", "text": self.task.prompt }],
            }),
        )?;
        let answer = self.finish_message()?;
        match turn?["stopReason"].as_str() {
            Some("end_turn") if answer.is_empty() && self.was_denied => {
                Err(AgentError::StoppedAfterDenial)
            }
            Some("end_turn") => Ok(answer),
            Some(reason) => Err(AgentError::EndedEarly(reason.to_owned())),
            None => Err(AgentError::Protocol("a turn without a stop reason".into())),
        }
    }

    /// Creates the session with the model of the task, and returns the name of the model.
    fn open_session(&mut self) -> Result<Option<String>, AgentError> {
        let folder = self.task.cwd.to_str().ok_or(AgentError::FolderNotUnicode)?;
        let session = self.request("session/new", &json!({ "cwd": folder, "mcpServers": [] }))?;
        session["sessionId"]
            .as_str()
            .ok_or_else(|| AgentError::Protocol("a session without an id".to_owned()))?
            .clone_into(&mut self.session_id);
        session["modes"]["currentModeId"]
            .as_str()
            .unwrap_or_default()
            .clone_into(&mut self.reported_mode);

        let option = model_option(&session);
        let Some(model) = &self.task.model else {
            return Ok(option
                .and_then(|option| option["currentValue"].as_str())
                .map(str::to_owned));
        };
        let option = option.ok_or(AgentError::ModelNotAvailable)?;
        let choice = self.try_request(
            "session/set_config_option",
            &json!({ "sessionId": self.session_id, "configId": option["id"], "value": model }),
        )?;
        let session = choice.map_err(|_| AgentError::ModelNotAvailable)?;
        if is_another_model(&session, model) {
            return Err(AgentError::ModelNotAvailable);
        }
        Ok(Some(model.clone()))
    }

    /// Leaves the session in the mode of the task, and tells whether the manual mode had to replace
    /// the automatic one.
    fn choose_mode(&mut self) -> Result<bool, AgentError> {
        let requested = gemini_mode_id(self.task);
        let refusal = self.set_mode(requested)?;
        let is_fallback = refusal.is_err() && requested == AUTOMATIC_MODE;
        if is_fallback {
            self.set_mode(MANUAL_MODE)??;
        } else {
            refusal?;
        }
        Ok(is_fallback)
    }

    /// Asks for a mode and waits until the CLI tells that it is the current one, or gives its refusal. The CLI does not tell a mode that was already the current one.
    fn set_mode(&mut self, mode: &'static str) -> Result<Result<(), AgentError>, AgentError> {
        let params = json!({ "sessionId": self.session_id, "modeId": mode });
        if let Err(refusal) = self.try_request("session/set_mode", &params)? {
            return Ok(Err(refusal));
        }

        self.confirmed_mode = Some(mode);
        while self.reported_mode != mode {
            let message = self.next_message()?;
            self.handle(message)?;
        }
        Ok(Ok(()))
    }

    /// Sends a request and gives its result. An error of the CLI ends the run.
    fn request(&mut self, method: &str, params: &Value) -> Result<Value, AgentError> {
        self.try_request(method, params)?
    }

    /// Sends a request and handles every other message until its response, which may be an error.
    fn try_request(
        &mut self,
        method: &str,
        params: &Value,
    ) -> Result<Result<Value, AgentError>, AgentError> {
        let request_id = self.next_request_id();
        self.process.send(&request(request_id, method, params))?;
        loop {
            match self.next_message()? {
                GeminiMessage::Response { id, result } if id == request_id => return Ok(result),
                message => self.handle(message)?,
            }
        }
    }

    fn next_request_id(&mut self) -> u64 {
        self.last_request_id += 1;
        self.last_request_id
    }

    /// Waits for the next message that matters, and answers the permission requests that the user
    /// decides in the meantime. A cancel, the end of the process and the limit to get ready interrupt
    /// it.
    fn next_message(&mut self) -> Result<GeminiMessage, AgentError> {
        loop {
            self.answer_decided_permissions()?;
            let limit = self.next_wait()?;
            let message = self
                .process
                .receive_within(limit)?
                .and_then(|message| parse_gemini_message(&message, &self.session_id));
            if let Some(message) = message {
                return Ok(message);
            }
        }
    }

    fn next_wait(&self) -> Result<Duration, AgentError> {
        let wait = if self.pending_permissions.is_empty() {
            ONE_WAIT
        } else {
            DECISION_CHECK_INTERVAL
        };
        let Some(deadline) = self.ready_deadline else {
            return Ok(wait);
        };
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(AgentError::NotReadyInTime);
        }
        Ok(wait.min(remaining))
    }

    fn handle(&mut self, message: GeminiMessage) -> Result<(), AgentError> {
        match message {
            // The CLI could not read one of our messages, and the turn may be waiting for it.
            GeminiMessage::Response {
                id: Value::Null,
                result: Err(error),
            } => Err(error),
            // Nobody waits for it.
            GeminiMessage::Response { .. } => Ok(()),
            GeminiMessage::TextChunk { message_id, text } => self.add_text(message_id, &text),
            GeminiMessage::ToolCall(call) => {
                self.finish_message()?;
                self.was_denied = false;
                self.tell(AgentEvent::ToolUse {
                    name: tool_name(&call),
                    summary: call["title"].as_str().unwrap_or_default().to_owned(),
                })?;
                if let Some(id) = call["toolCallId"].as_str() {
                    self.tool_calls.insert(id.to_owned(), call.clone());
                }
                self.update_tool_call(&call)
            }
            GeminiMessage::ToolCallUpdate(update) => self.update_tool_call(&update),
            // What a read-only task judges is in the prompt, and a verdict about a summary is worth
            // nothing. An implementer still has the files.
            GeminiMessage::ContextSummarized if self.task.access == AgentAccess::ReadOnly => {
                Err(AgentError::ContextLost)
            }
            GeminiMessage::ContextSummarized => {
                self.tell(AgentEvent::Notice(Notice::ContextSummarized))
            }
            GeminiMessage::Warning(text) => self.tell(AgentEvent::Notice(Notice::Warning(text))),
            GeminiMessage::ModeChanged(mode) => self.accept_mode(mode),
            GeminiMessage::PermissionRequest(asked) => self.ask_permission(asked),
            GeminiMessage::RequestWithdrawn { id } => self.withdraw_permission(&id),
            GeminiMessage::Unsupported { id, code, reason } => {
                self.process.send(&error_response(&id, code, reason))
            }
        }
    }

    fn accept_mode(&mut self, mode: String) -> Result<(), AgentError> {
        if let Some(confirmed) = self.confirmed_mode
            && mode != confirmed
        {
            return Err(AgentError::Protocol(format!(
                "session mode {mode:?} instead of {confirmed:?}"
            )));
        }
        self.reported_mode = mode;
        Ok(())
    }

    /// Keeps what changed in a tool call. A failure is told, unless the tool was denied, which was
    /// already told, or is not known.
    fn update_tool_call(&mut self, update: &Value) -> Result<(), AgentError> {
        let id = update["toolCallId"].as_str().unwrap_or_default();
        let Some(call) = self.tool_calls.get_mut(id) else {
            return Ok(());
        };
        update_tool_call(call, update);
        let has_failed = call["status"] == "failed";
        if has_failed || call["status"] == "completed" {
            let tool = tool_name(call);
            self.tool_calls.remove(id);
            let was_denied = self.denied_tool_calls.remove(id);
            if has_failed && !was_denied {
                return self.tell(tool_failed(tool, &failure_reason(update)));
            }
        }
        Ok(())
    }

    /// The user decides, and the turn goes on. What nobody may allow is denied at once: anything in a
    /// read-only task, an operation that the user would not see, and one that would allow the next
    /// ones too.
    fn ask_permission(&mut self, asked: PermissionAsked) -> Result<(), AgentError> {
        let PermissionAsked {
            id,
            mut tool_call,
            is_of_this_session,
            options,
        } = asked;
        // One answer could be taken as the answer to the other request.
        if self
            .pending_permissions
            .iter()
            .any(|pending| pending.id == id)
        {
            return Err(AgentError::Protocol(
                "two permission requests with the same id".to_owned(),
            ));
        }
        // The text before the request is not the answer that comes after it.
        self.finish_message()?;

        let mut tool_call_id = String::new();
        if is_of_this_session {
            self.update_tool_call(&tool_call)?;
            tool_call["toolCallId"]
                .as_str()
                .unwrap_or_default()
                .clone_into(&mut tool_call_id);
            if let Some(known) = self.tool_calls.get(&tool_call_id) {
                tool_call = known.clone();
            }
        }
        let tool = tool_name(&tool_call);
        let refusal = if self.task.access == AgentAccess::ReadOnly {
            Some(BlockReason::ReadOnlyTask)
        } else if !is_described(&tool_call) {
            Some(BlockReason::NotDescribed)
        } else if !can_be_allowed_once(&options) {
            Some(BlockReason::CannotBeAllowedOnce)
        } else {
            None
        };
        if let Some(reason) = refusal {
            self.decide(&id, &tool_call_id, &options, Decision::Deny)?;
            return self.tell(AgentEvent::Blocked { tool, reason });
        }

        let (reply, decision) = sync_channel(1);
        // All of the call, because the title, the changes and the files may be missing from the input.
        let request = PermissionRequest::new(tool, tool_call.to_string(), reply);
        self.pending_permissions.push(PendingPermission {
            id,
            permission_id: request.id,
            tool_call_id,
            options,
            decision,
        });
        self.tell(AgentEvent::Permission(request))
    }

    /// A request whose sender is gone without a decision is denied.
    fn answer_decided_permissions(&mut self) -> Result<(), AgentError> {
        let mut index = 0;
        while let Some(pending) = self.pending_permissions.get(index) {
            let decision = match pending.decision.try_recv() {
                Ok(decision) => decision,
                Err(TryRecvError::Disconnected) => Decision::Deny,
                Err(TryRecvError::Empty) => {
                    index += 1;
                    continue;
                }
            };
            let pending = self.pending_permissions.remove(index);
            self.decide(
                &pending.id,
                &pending.tool_call_id,
                &pending.options,
                decision,
            )?;
        }
        Ok(())
    }

    /// The agent gave up on a request. A decision that did not reach the agent does not count.
    fn withdraw_permission(&mut self, id: &Value) -> Result<(), AgentError> {
        let position = self
            .pending_permissions
            .iter()
            .position(|pending| pending.id == *id);
        let Some(position) = position else {
            return Ok(());
        };
        let PendingPermission { permission_id, .. } = self.pending_permissions.remove(position);
        self.answer_permission(id, &cancelled_permission())?;
        self.tell(AgentEvent::PermissionEnded(permission_id))
    }

    fn decide(
        &mut self,
        id: &Value,
        tool_call_id: &str,
        options: &Value,
        decision: Decision,
    ) -> Result<(), AgentError> {
        if decision == Decision::Deny {
            self.was_denied = true;
            self.denied_tool_calls.insert(tool_call_id.to_owned());
        } else {
            self.denied_tool_calls.remove(tool_call_id);
        }
        self.answer_permission(id, &permission_result(decision, options))
    }

    fn answer_permission(&mut self, id: &Value, result: &Value) -> Result<(), AgentError> {
        self.process.send(&response(id, result))
    }

    /// Another message starts in another line, so that a verdict stays alone in the last one.
    ///
    /// A piece without an id may belong to the message before it or to the one after it, so there is
    /// no break on either side of it: a lost verdict is better than an approval made of half a
    /// sentence.
    fn add_text(&mut self, message_id: Option<String>, text: &str) -> Result<(), AgentError> {
        let is_another_message = matches!(
            (&self.current_message_id, &message_id),
            (Some(current), Some(new)) if current != new
        );
        if is_another_message && !self.current_message.is_empty() {
            self.current_message.push('\n');
        }
        self.current_message_id = message_id;
        self.current_message.push_str(text);
        if self.current_message.len() > LONGEST_ANSWER_BYTES {
            return Err(AgentError::AnswerTooLong);
        }
        Ok(())
    }

    /// Tells the message that the agent was writing, and returns it.
    fn finish_message(&mut self) -> Result<String, AgentError> {
        let message = std::mem::take(&mut self.current_message);
        let message = message.trim();
        if !message.is_empty() {
            self.tell(AgentEvent::Text(message.to_owned()))?;
        }
        Ok(message.to_owned())
    }

    fn tell(&self, event: AgentEvent) -> Result<(), AgentError> {
        tell(self.events, self.cancel, event)
    }

    /// Closes the session and lets the CLI exit by itself, whatever the result of the run is.
    ///
    /// The CLI saves the state of the conversation while it exits. Ending the process before that
    /// leaves the conversation marked as interrupted, even after a normal answer, and `agy server`
    /// runs it again when it starts.
    fn end(mut self) {
        let mut goodbye: Vec<Value> = self
            .pending_permissions
            .drain(..)
            .map(|pending| response(&pending.id, &cancelled_permission()))
            .collect();
        // Without a session there is nothing to save, and dropping the process ends it.
        if self.session_id.is_empty() {
            return;
        }
        let close_id = self.next_request_id();
        let session = json!({ "sessionId": self.session_id });
        goodbye.push(request(close_id, "session/close", &session));

        self.process.end_gracefully(
            &goodbye,
            |message| message["id"] == close_id && message.get("method").is_none(),
            PAUSE_AFTER_CLOSE,
        );
    }
}
