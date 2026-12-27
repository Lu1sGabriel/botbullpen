//! One turn of Codex: starts the CLI, opens a conversation with the permissions of the task and follows the
//! turn until the answer.

use std::collections::{HashMap, HashSet};
use std::env;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::connection::{Connection, UserSettings};
use super::limits::read_limits;
use super::project_files::check_project_files;
use super::protocol::{
    AUTOMATIC_REVIEWER, ApprovalAsked, ApprovalKind, CodexMessage, NotAskable, ThreadRules,
    approval_details, check_approval, does_the_same, failure_reason, parse_codex_message, text_of,
    thread_params, tool_of, turn_error,
};
use super::trace::CodexTrace;
use super::user_rules::check_no_user_rules;
use crate::agents::adapter::{
    USAGE_LIMIT, may_tell_quota, tell, tell_quota, tell_the_end, tool_failed,
};
use crate::agents::{
    Agent, AgentAccess, AgentError, AgentEvent, AgentMode, AgentTask, BlockReason, CancelToken,
    Decision, Notice, PermissionId, PermissionRequest, QuotaWindow,
};

/// How often the decisions of the user are looked at while Codex may send messages too.
const DECISION_CHECK_INTERVAL: Duration = Duration::from_millis(50);

/// Before a decision goes to Codex, what it already sent is read, because it may end the request. This is how long a
/// message may take from its output to here.
const ARRIVAL_WAIT: Duration = Duration::from_millis(20);

/// How long a decision may wait for messages in all, so that messages that never stop do not hold it. What came before
/// the decision needs much less: at most 17 messages wait inside of this program, and 72 KB outside of it. The time to
/// handle them does not count, because the window may be slow.
const LONGEST_WAIT_BEFORE_A_DECISION: Duration = Duration::from_secs(1);

/// How long Codex may take until it accepts the prompt. Nobody measured it: it is the limit of Gemini.
const PREPARATION_LIMIT: Duration = Duration::from_secs(60);

/// After this time without any message during the turn, Codex is asked whether it still works.
const SILENCE_LIMIT: Duration = Duration::from_mins(5);

/// How long Codex may take to answer that question.
const LONGEST_SILENT_ANSWER: Duration = Duration::from_secs(60);

/// After Codex says that it does not work anymore, the end of the turn must come within this time.
const LONGEST_WAIT_FOR_THE_END: Duration = Duration::from_secs(5);

/// The longest answer accepted since the last tool call. The same as in Gemini.
const LONGEST_ANSWER_BYTES: usize = 1024 * 1024;

/// Runs each task in a new process of the user's own Codex CLI.
///
/// It was written from the documentation and the code of version 0.180.0, and nobody ran it with a real
/// account yet.
#[derive(Debug, Clone)]
pub struct CodexAgent {
    program: PathBuf,
    preparation_limit: Duration,
    silence_limit: Duration,
    trace: CodexTrace,
}

impl CodexAgent {
    /// `program` is the full path of the CLI, as [`locate_program`](crate::agents::locate_program) returns it.
    #[must_use]
    pub fn new(program: PathBuf) -> Self {
        Self {
            program,
            preparation_limit: PREPARATION_LIMIT,
            silence_limit: SILENCE_LIMIT,
            trace: CodexTrace::default(),
        }
    }

    /// Changes how long the CLI may take until it accepts the prompt, which is one minute.
    #[must_use]
    pub fn with_preparation_limit(self, preparation_limit: Duration) -> Self {
        Self {
            preparation_limit,
            ..self
        }
    }

    /// Changes how long the CLI may say nothing during the turn before it is asked whether it still works,
    /// which is five minutes.
    #[must_use]
    pub fn with_silence_limit(self, silence_limit: Duration) -> Self {
        Self {
            silence_limit,
            ..self
        }
    }

    /// Keeps the kinds of the messages of the next runs in `trace`.
    #[must_use]
    pub fn with_trace(self, trace: CodexTrace) -> Self {
        Self { trace, ..self }
    }

    /// Looks whether a run could start and gives the usage limits, without a conversation, so it spends
    /// nothing. It waits for Codex as long as a run does. The limits are only information, and are empty when Codex
    /// does not tell them.
    ///
    /// # Errors
    ///
    /// [`AgentError::UnsupportedVersion`], [`AgentError::LoginRequired`], [`AgentError::SandboxNotReady`] and
    /// [`AgentError::OptionNotOff`], or why nobody could tell.
    pub fn check_account(&self, cancel: &CancelToken) -> Result<Vec<QuotaWindow>, AgentError> {
        let (mut connection, _) = Connection::open(
            &self.program,
            &env::temp_dir(),
            AgentAccess::ReadOnly,
            false,
            self.preparation_limit,
            &self.trace,
            cancel,
        )?;
        connection.set_limit(Some(USAGE_LIMIT));
        match read_limits(&mut connection) {
            Err(AgentError::Cancelled) => Err(AgentError::Cancelled),
            limits => Ok(limits.unwrap_or_default()),
        }
    }

    fn open(
        &self,
        task: &AgentTask,
        cancel: &CancelToken,
    ) -> Result<(Connection, UserSettings), AgentError> {
        check_project_files(&task.cwd)?;
        Connection::open(
            &self.program,
            &task.cwd,
            task.access,
            loads_connectors(task),
            self.preparation_limit,
            &self.trace,
            cancel,
        )
    }
}

/// A read-only task never has them.
fn loads_connectors(task: &AgentTask) -> bool {
    task.access == AgentAccess::CanEdit && task.use_mcp_servers
}

impl Agent for CodexAgent {
    fn check_project(&self, folder: &Path) -> Result<(), AgentError> {
        check_project_files(folder)
    }

    fn run(
        &self,
        task: &AgentTask,
        events: &SyncSender<AgentEvent>,
        cancel: &CancelToken,
    ) -> Result<String, AgentError> {
        let result = self.open(task, cancel).and_then(|(connection, settings)| {
            let mut conversation = Conversation {
                task,
                events,
                cancel,
                connection,
                silence_limit: self.silence_limit,
                rules: ThreadRules::of(task.access, task.mode),
                thread_id: String::new(),
                left_thread_id: None,
                turn: Turn::NotStarted,
                pending_approvals: Vec::new(),
                items: HashMap::new(),
                refused_items: HashSet::new(),
                was_denied: false,
                answer: String::new(),
            };
            let result = conversation.converse(&settings);
            conversation.finish(&result);
            result
        });
        tell_the_end(events, cancel, result)
    }
}

/// Where the only turn of a conversation is.
enum Turn {
    NotStarted,
    /// With its id.
    Running(String),
    /// With what Codex told about its end.
    Ended(Value),
}

/// One conversation with one prompt, and everything that happens until its answer.
struct Conversation<'a> {
    task: &'a AgentTask,
    events: &'a SyncSender<AgentEvent>,
    cancel: &'a CancelToken,
    connection: Connection,
    silence_limit: Duration,
    /// The ones that Codex has to follow until the end.
    rules: ThreadRules,
    /// Empty until Codex creates the conversation.
    thread_id: String,
    /// The conversation of the automatic mode, when the manual one took its place. It stays open, without a turn.
    left_thread_id: Option<String>,
    turn: Turn,
    pending_approvals: Vec<PendingApproval>,
    /// What Codex told about each item that did not end, by its id. The request to change files does not bring
    /// the changes.
    items: HashMap<String, Value>,
    /// The items that did not run because of a refusal that was already told.
    refused_items: HashSet<String>,
    /// Whether something was refused and no other tool came after it.
    was_denied: bool,
    /// What the agent wrote since its last tool, without its comments about the work.
    answer: String,
}

/// A request that the user did not decide yet. Dropping it tells the user's side that the decision does not
/// matter anymore.
struct PendingApproval {
    /// The id of the message of Codex.
    id: Value,
    /// The id that the user's side knows.
    permission_id: PermissionId,
    item_id: String,
    reply: Receiver<Decision>,
    /// What the user decided, until it goes to Codex.
    decision: Option<Decision>,
    waited_since_decision: Duration,
}

/// Whether Codex still works, when it says nothing for a long time.
enum Silence {
    /// Since when nothing came.
    Since(Instant),
    /// It was asked with this request, and must answer until then.
    Asked { request_id: u64, until: Instant },
    /// It does not work anymore, so the end of the turn must come until then.
    Over { until: Instant },
}

impl Conversation<'_> {
    fn converse(&mut self, settings: &UserSettings) -> Result<String, AgentError> {
        if self.task.access == AgentAccess::ReadOnly {
            check_no_user_rules(&settings.folder)?;
        }
        let (model, is_fallback) = self.open_thread(&settings.connectors)?;
        self.tell(AgentEvent::Started { model })?;
        if is_fallback {
            self.tell(AgentEvent::ManualModeFallback)?;
        }

        let input = json!([{ "type": "text", "text": self.task.prompt }]);
        let params = json!({ "threadId": self.thread_id, "input": input });
        let started = self.request("turn/start", &params)?;
        let turn_id = started["turn"]["id"].as_str().unwrap_or_default();
        if turn_id.is_empty() {
            return Err(self.connection.broken("a turn without an id"));
        }
        // The end may have come before the answer.
        if matches!(self.turn, Turn::NotStarted) {
            self.turn = Turn::Running(turn_id.to_owned());
        }
        self.connection.set_limit(None);
        let end = self.follow_turn()?;
        self.answer_of(&end)
    }

    /// Creates the conversation and gives the name of its model, and whether the manual mode had to take the
    /// place of the automatic one.
    fn open_thread(&mut self, connectors: &[String]) -> Result<(Option<String>, bool), AgentError> {
        let unwanted = if loads_connectors(self.task) {
            &[]
        } else {
            connectors
        };
        let params = thread_params(self.task, self.rules, unwanted);
        let mut thread = self.request("thread/start", &params)?;
        // Who manages the account may forbid the automatic reviewer.
        let is_fallback =
            self.rules.reviewer == AUTOMATIC_REVIEWER && thread["approvalsReviewer"] == "user";
        if is_fallback {
            self.left_thread_id = thread["thread"]["id"].as_str().map(str::to_owned);
            self.rules = ThreadRules::of(self.task.access, AgentMode::Manual);
            let params = thread_params(self.task, self.rules, unwanted);
            thread = self.request("thread/start", &params)?;
        }
        self.check_thread(&thread)?;
        text_of(&thread["thread"]["id"]).clone_into(&mut self.thread_id);
        if self.thread_id.is_empty() {
            return Err(self.connection.broken("a conversation without an id"));
        }
        Ok((thread["model"].as_str().map(str::to_owned), is_fallback))
    }

    /// Codex may not give what was asked, and the prompt must not go to a conversation that can do more.
    fn check_thread(&self, thread: &Value) -> Result<(), AgentError> {
        self.check_rules(thread)?;
        let told_folder = thread["cwd"].as_str().map(Path::new);
        let told_folder = told_folder.and_then(|folder| folder.canonicalize().ok());
        if told_folder.is_none() || told_folder != self.task.cwd.canonicalize().ok() {
            return Err(self.connection.broken("another folder"));
        }
        let is_another_model = self
            .task
            .model
            .as_ref()
            .is_some_and(|model| thread["model"] != model.as_str());
        if is_another_model {
            return Err(AgentError::ModelNotAvailable);
        }
        Ok(())
    }

    fn check_rules(&self, thread: &Value) -> Result<(), AgentError> {
        match self.rules.difference_in(thread) {
            Some(difference) => Err(self.connection.broken(difference)),
            None => Ok(()),
        }
    }

    /// Sends a request and handles every other message until its answer.
    fn request(&mut self, method: &str, params: &Value) -> Result<Value, AgentError> {
        let request_id = self.connection.send_request(method, params)?;
        loop {
            let Some(message) = self.next_message(self.silence_limit)? else {
                continue;
            };
            match message {
                CodexMessage::Response { id, result } if id == request_id => return result,
                message => self.handle(message)?,
            }
        }
    }

    /// Follows the turn until Codex tells its end, and gives what it told.
    ///
    /// The turn has no time limit. But a Codex that says nothing for a long time is asked whether it still
    /// works, so that an end that this program does not understand is an error, and not a wait forever.
    fn follow_turn(&mut self) -> Result<Value, AgentError> {
        let mut silence = Silence::Since(Instant::now());
        loop {
            if let Turn::Ended(end) = &self.turn {
                return Ok(end.clone());
            }
            let until = match &silence {
                // The user may take as long as he wants.
                Silence::Since(_) if !self.pending_approvals.is_empty() => None,
                Silence::Since(start) => start.checked_add(self.silence_limit),
                Silence::Asked { until, .. } | Silence::Over { until } => Some(*until),
            };
            let remaining = until.map_or(self.silence_limit, |until| {
                until.saturating_duration_since(Instant::now())
            });
            let message = if remaining.is_zero() {
                None
            } else {
                self.next_message(remaining)?
            };
            silence = match (message, silence) {
                (
                    Some(CodexMessage::Response { id, result }),
                    Silence::Asked { request_id, .. },
                ) if id == request_id => match result?["thread"]["status"]["type"].as_str() {
                    Some("active") => Silence::Since(Instant::now()),
                    _ => Silence::Over {
                        until: Instant::now() + LONGEST_WAIT_FOR_THE_END,
                    },
                },
                (Some(message), silence) => {
                    self.handle(message)?;
                    match silence {
                        Silence::Since(_) => Silence::Since(Instant::now()),
                        other => other,
                    }
                }
                (None, silence) if until.is_none_or(|until| Instant::now() < until) => silence,
                (None, Silence::Since(_)) => Silence::Asked {
                    request_id: self
                        .connection
                        .send_request("thread/read", &json!({ "threadId": self.thread_id }))?,
                    until: Instant::now() + LONGEST_SILENT_ANSWER,
                },
                (None, Silence::Asked { .. }) => {
                    return Err(self.connection.broken("codex stopped answering"));
                }
                (None, Silence::Over { .. }) => {
                    let reason = "the turn is over, and codex did not tell how it ended";
                    return Err(self.connection.broken(reason));
                }
            };
        }
    }

    /// `None` when nothing that matters comes within `wait`. It answers the requests that the user decides in
    /// the meantime. A cancel and the end of the process interrupt it.
    fn next_message(&mut self, wait: Duration) -> Result<Option<CodexMessage>, AgentError> {
        self.take_decisions();
        if let Some(message) = self.message_before_the_decisions()? {
            return Ok(Some(message));
        }
        self.answer_decided_approvals()?;
        let wait = if self.pending_approvals.is_empty() {
            wait
        } else {
            wait.min(DECISION_CHECK_INTERVAL)
        };
        self.receive(wait)
    }

    fn receive(&mut self, wait: Duration) -> Result<Option<CodexMessage>, AgentError> {
        let message = self.connection.receive(wait)?;
        Ok(message.map(|message| {
            parse_codex_message(&message, &self.thread_id).unwrap_or(CodexMessage::Other)
        }))
    }

    /// Keeps what the user decided. A request whose sender is gone without a decision is denied.
    fn take_decisions(&mut self) {
        for pending in &mut self.pending_approvals {
            if pending.decision.is_none() {
                pending.decision = match pending.reply.try_recv() {
                    Ok(decision) => Some(decision),
                    Err(TryRecvError::Disconnected) => Some(Decision::Deny),
                    Err(TryRecvError::Empty) => None,
                };
            }
        }
    }

    /// What Codex sent before the user decided, if something of that may still be unread.
    fn message_before_the_decisions(&mut self) -> Result<Option<CodexMessage>, AgentError> {
        let may_be_unread = self.pending_approvals.iter().any(|pending| {
            pending.decision.is_some()
                && pending.waited_since_decision < LONGEST_WAIT_BEFORE_A_DECISION
        });
        if !may_be_unread {
            return Ok(None);
        }
        let start = Instant::now();
        let message = self.receive(ARRIVAL_WAIT)?;
        for pending in &mut self.pending_approvals {
            if pending.decision.is_some() {
                pending.waited_since_decision += start.elapsed();
            }
        }
        Ok(message)
    }

    fn handle(&mut self, message: CodexMessage) -> Result<(), AgentError> {
        match message {
            // Codex could not read one of our messages, and the turn may be waiting for it.
            CodexMessage::Response {
                id: Value::Null,
                result: Err(error),
            } => Err(error),
            // Nobody waits for it, or it only tells that something still happens.
            CodexMessage::Response { .. } | CodexMessage::Other => Ok(()),
            CodexMessage::ItemStarted(item) => self.start_item(item),
            CodexMessage::ItemCompleted(item) => self.complete_item(&item),
            CodexMessage::ChangesReplaced { item_id, changes } => {
                self.replace_changes(&item_id, changes)
            }
            CodexMessage::ApprovalAsked(asked) => self.ask_approval(&asked),
            CodexMessage::RequestEnded { id } => {
                let position = self.pending_approvals.iter().position(|one| one.id == id);
                match position {
                    Some(position) => self.end_approval(position),
                    None => Ok(()),
                }
            }
            CodexMessage::Unsupported {
                id,
                method,
                another_thread,
            } => {
                self.connection.refuse(&id)?;
                if another_thread.is_some_and(|thread| self.is_of_a_subagent(&thread)) {
                    return Err(self.connection.subagent_started());
                }
                self.was_denied = true;
                self.tell_blocked(method, BlockReason::NotDescribed)
            }
            CodexMessage::RefusedByReviewer {
                item_id,
                tool,
                reason,
            } => {
                self.was_denied = true;
                self.refused_items.insert(item_id);
                self.tell_blocked(tool, BlockReason::Agent(reason))
            }
            CodexMessage::ConnectorStarted if loads_connectors(self.task) => Ok(()),
            CodexMessage::ConnectorStarted => Err(self
                .connection
                .broken("a connector started, and they are off")),
            CodexMessage::SubagentStarted => Err(self.connection.subagent_started()),
            CodexMessage::OfAnotherConversation(id) => {
                if self.is_of_a_subagent(&id) {
                    Err(self.connection.subagent_started())
                } else {
                    Ok(())
                }
            }
            CodexMessage::RulesTold(thread) => self.check_rules(&thread),
            CodexMessage::Notice(notice) => self.tell(AgentEvent::Notice(notice)),
            CodexMessage::TurnCompleted(turn) => {
                let is_this_turn = match &self.turn {
                    Turn::Running(id) => turn["id"] == id.as_str(),
                    Turn::NotStarted => true,
                    Turn::Ended(_) => false,
                };
                if is_this_turn {
                    self.turn = Turn::Ended(turn);
                }
                Ok(())
            }
        }
    }

    /// Whether a conversation is not of this task. Before the own one has an id, there is no turn that could start another.
    fn is_of_a_subagent(&self, thread_id: &str) -> bool {
        !self.thread_id.is_empty()
            && thread_id != self.thread_id
            && self.left_thread_id.as_deref() != Some(thread_id)
    }

    fn start_item(&mut self, item: Value) -> Result<(), AgentError> {
        self.tell_tool(&item)?;
        match item["id"].as_str().map(str::to_owned) {
            Some(id) => self.keep_item(&id, item),
            None => Ok(()),
        }
    }

    /// A request that shows something else is not valid anymore.
    fn keep_item(&mut self, id: &str, item: Value) -> Result<(), AgentError> {
        let known = self.items.get(id);
        let is_the_same = known.is_none_or(|known| does_the_same(known, &item));
        self.items.insert(id.to_owned(), item);
        if is_the_same {
            Ok(())
        } else {
            self.deny_requests_about(id)
        }
    }

    /// What came before a tool is not the answer that comes after it.
    fn tell_tool(&mut self, item: &Value) -> Result<(), AgentError> {
        let Some((name, summary)) = tool_of(item) else {
            return Ok(());
        };
        self.answer.clear();
        self.was_denied = false;
        self.tell(AgentEvent::ToolUse { name, summary })
    }

    fn complete_item(&mut self, item: &Value) -> Result<(), AgentError> {
        let id = item["id"].as_str().unwrap_or_default();
        // It is over, so the request is about nothing. And the same id could start again with something else.
        self.deny_requests_about(id)?;
        let was_told = self.items.remove(id).is_some();
        let was_refused = self.refused_items.remove(id);
        match item["type"].as_str() {
            Some("agentMessage") => return self.add_text(item),
            // What a read-only task judges is in the prompt, and a verdict about a summary is worth nothing.
            // An implementer still has the files.
            Some("contextCompaction") if self.task.access == AgentAccess::ReadOnly => {
                return Err(AgentError::ContextLost);
            }
            Some("contextCompaction") => {
                return self.tell(AgentEvent::Notice(Notice::ContextSummarized));
            }
            _ => {}
        }
        let Some((tool, _)) = tool_of(item) else {
            return Ok(());
        };
        if !was_told && !was_refused {
            self.tell_tool(item)?;
        }
        match item["status"].as_str() {
            _ if was_refused => Ok(()),
            Some("failed") => self.tell(tool_failed(tool, &failure_reason(item))),
            Some("declined") => {
                self.was_denied = true;
                let reason = match self.task.access {
                    AgentAccess::ReadOnly => BlockReason::ReadOnlyTask,
                    AgentAccess::CanEdit => BlockReason::Agent("declined".to_owned()),
                };
                self.tell_blocked(tool, reason)
            }
            _ => Ok(()),
        }
    }

    /// The comments of the agent about its work are told, and are not a part of the answer. Each message
    /// starts in another line, so that a verdict stays alone in the last one.
    fn add_text(&mut self, message: &Value) -> Result<(), AgentError> {
        let text = message["text"].as_str().unwrap_or_default().trim();
        if text.is_empty() {
            return Ok(());
        }
        if message["phase"] != "commentary" {
            if !self.answer.is_empty() {
                self.answer.push('\n');
            }
            self.answer.push_str(text);
        }
        if self.answer.len().max(text.len()) > LONGEST_ANSWER_BYTES {
            return Err(AgentError::AnswerTooLong);
        }
        self.tell(AgentEvent::Text(text.to_owned()))
    }

    fn replace_changes(&mut self, item_id: &str, changes: Value) -> Result<(), AgentError> {
        let Some(mut item) = self.items.get(item_id).cloned() else {
            return Ok(());
        };
        item["changes"] = changes;
        self.keep_item(item_id, item)
    }

    fn deny_requests_about(&mut self, item_id: &str) -> Result<(), AgentError> {
        while let Some(position) = self
            .pending_approvals
            .iter()
            .position(|pending| pending.item_id == item_id)
        {
            let id = self.pending_approvals[position].id.clone();
            self.deny(&id, item_id)?;
            self.end_approval(position)?;
        }
        Ok(())
    }

    /// The user decides, and the turn goes on. What nobody may allow is denied at once.
    fn ask_approval(&mut self, asked: &ApprovalAsked) -> Result<(), AgentError> {
        // One answer could be taken as the answer to the other request.
        if self.pending_approvals.iter().any(|one| one.id == asked.id) {
            return Err(self.connection.broken("two requests with the same id"));
        }
        let item_id = text_of(&asked.params["itemId"]);
        let told_thread = asked.params["threadId"].as_str();
        if told_thread.is_some_and(|id| self.is_of_a_subagent(id)) {
            self.deny(&asked.id, &item_id)?;
            return Err(self.connection.subagent_started());
        }
        let item = self.items.get(&item_id);
        let tool = match asked.kind {
            ApprovalKind::Command => "commandExecution",
            ApprovalKind::FileChange => "fileChange",
        }
        .to_owned();
        let refusal = if self.task.access == AgentAccess::ReadOnly {
            Some(BlockReason::ReadOnlyTask)
        } else {
            match check_approval(asked, &self.thread_id, item) {
                Ok(()) => None,
                Err(NotAskable::NotDescribed) => Some(BlockReason::NotDescribed),
                Err(NotAskable::CannotBeAllowedOnce) => Some(BlockReason::CannotBeAllowedOnce),
            }
        };
        if let Some(reason) = refusal {
            self.deny(&asked.id, &item_id)?;
            return self.tell_blocked(tool, reason);
        }

        let (sender, reply) = sync_channel(1);
        let details = approval_details(asked, item).to_string();
        // Codex does not tell for which commands it is so.
        let request = PermissionRequest::new(tool, details, sender)
            .with_unprotected_run(asked.kind == ApprovalKind::Command);
        self.pending_approvals.push(PendingApproval {
            id: asked.id.clone(),
            permission_id: request.id,
            item_id,
            reply,
            decision: None,
            waited_since_decision: Duration::ZERO,
        });
        self.tell(AgentEvent::Permission(request))
    }

    fn answer_decided_approvals(&mut self) -> Result<(), AgentError> {
        let mut index = 0;
        while let Some(pending) = self.pending_approvals.get(index) {
            let Some(decision) = pending.decision else {
                index += 1;
                continue;
            };
            let PendingApproval { id, item_id, .. } = self.pending_approvals.remove(index);
            match decision {
                Decision::Allow => self.connection.decide(&id, Decision::Allow)?,
                Decision::Deny => self.deny(&id, &item_id)?,
            }
        }
        Ok(())
    }

    fn deny(&mut self, id: &Value, item_id: &str) -> Result<(), AgentError> {
        self.was_denied = true;
        self.refused_items.insert(item_id.to_owned());
        self.connection.decide(id, Decision::Deny)
    }

    /// Nobody waits for the decision anymore, and nothing was allowed.
    fn end_approval(&mut self, position: usize) -> Result<(), AgentError> {
        let PendingApproval { permission_id, .. } = self.pending_approvals.remove(position);
        self.tell(AgentEvent::PermissionEnded(permission_id))
    }

    fn answer_of(&self, turn: &Value) -> Result<String, AgentError> {
        match turn["status"].as_str() {
            Some("completed") if self.answer.is_empty() && self.was_denied => {
                Err(AgentError::StoppedAfterDenial)
            }
            Some("completed") => Ok(self.answer.clone()),
            Some("failed") => Err(turn_error(&turn["error"])),
            Some("interrupted") => Err(AgentError::EndedEarly("interrupted".to_owned())),
            _ => Err(self
                .connection
                .broken("a turn that ended without a known status")),
        }
    }

    fn tell_blocked(&self, tool: String, reason: BlockReason) -> Result<(), AgentError> {
        self.tell(AgentEvent::Blocked { tool, reason })
    }

    fn tell(&self, event: AgentEvent) -> Result<(), AgentError> {
        tell(self.events, self.cancel, event)
    }

    /// Tells the usage limits when the agent worked, stops the turn if it still runs, and lets Codex exit.
    fn finish(mut self, result: &Result<String, AgentError>) {
        let thread = json!({ "threadId": self.thread_id });
        let (method, params) = match &self.turn {
            Turn::Running(id) => {
                let turn = json!({ "threadId": self.thread_id, "turnId": id });
                ("turn/interrupt", turn)
            }
            // Without a turn there is nothing to stop, and dropping the process ends it.
            Turn::NotStarted => return,
            Turn::Ended(_) => ("thread/unsubscribe", thread),
        };
        if may_tell_quota(result) && matches!(self.turn, Turn::Ended(_)) {
            self.connection.set_limit(Some(USAGE_LIMIT));
            tell_quota(self.events, self.cancel, read_limits(&mut self.connection));
        }
        let waiting: Vec<Value> = self
            .pending_approvals
            .drain(..)
            .map(|pending| pending.id)
            .collect();
        self.connection.close(&waiting, method, &params);
    }
}
