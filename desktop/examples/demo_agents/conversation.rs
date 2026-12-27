//! How an agent of the demonstration talks: as a real one, it waits between the messages, for room in the
//! channel and for the user, and a cancel ends any of these waits.

use std::fs;
use std::io;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

use botbullpen::agents::{
    AgentError, AgentEvent, AgentTask, CancelToken, Decision, PermissionId, PermissionRequest,
};
use serde_json::Value;

/// How often a wait looks for a cancel.
const CANCEL_CHECK: Duration = Duration::from_millis(20);

/// How long the agents wait. The default is for a person who watches them.
#[derive(Clone, Copy)]
pub struct Pace {
    pub before_each_message: Duration,
    /// How long the request that expires waits for an answer.
    pub expiry: Duration,
    /// How many times the orchestrator and each implementer look at the project before the work.
    pub rounds_of_reading: usize,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            before_each_message: Duration::from_millis(900),
            expiry: Duration::from_secs(5),
            rounds_of_reading: 1,
        }
    }
}

/// A request that the agent made, and where its answer comes.
pub(super) struct OpenRequest {
    id: PermissionId,
    decision: Receiver<Decision>,
}

/// One task of one agent. Every wait gives [`AgentError::Cancelled`] when the run is stopped.
pub(super) struct Conversation<'a> {
    pub(super) task: &'a AgentTask,
    events: &'a SyncSender<AgentEvent>,
    cancel: &'a CancelToken,
    pub(super) pace: Pace,
}

impl<'a> Conversation<'a> {
    pub(super) fn new(
        task: &'a AgentTask,
        events: &'a SyncSender<AgentEvent>,
        cancel: &'a CancelToken,
        pace: Pace,
    ) -> Self {
        Self {
            task,
            events,
            cancel,
            pace,
        }
    }

    pub(super) fn tell(&self, mut event: AgentEvent) -> Result<(), AgentError> {
        loop {
            self.stop_if_cancelled()?;
            match self.events.try_send(event) {
                Ok(()) => return Ok(()),
                Err(TrySendError::Disconnected(_)) => return Err(AgentError::Cancelled),
                Err(TrySendError::Full(returned)) => event = returned,
            }
            thread::sleep(CANCEL_CHECK);
        }
    }

    pub(super) fn say(&self, text: &str) -> Result<(), AgentError> {
        self.pause()?;
        self.tell(AgentEvent::Text(text.to_owned()))
    }

    pub(super) fn use_tool(&self, name: &str, summary: &str) -> Result<(), AgentError> {
        self.pause()?;
        self.tell(AgentEvent::ToolUse {
            name: name.to_owned(),
            summary: summary.to_owned(),
        })
    }

    /// Asks as Claude does: first it tells the use of the tool, and then the request has its input in JSON.
    /// `what_it_touches` is the file or the command.
    pub(super) fn ask(
        &self,
        tool: &str,
        what_it_touches: &str,
        input: &Value,
    ) -> Result<OpenRequest, AgentError> {
        self.tell(AgentEvent::ToolUse {
            name: tool.to_owned(),
            summary: what_it_touches.to_owned(),
        })?;
        let (reply, decision) = sync_channel(1);
        let request = PermissionRequest::new(tool.to_owned(), format!("{input:#}"), reply);
        let id = request.id;
        self.tell(AgentEvent::Permission(request))?;
        Ok(OpenRequest { id, decision })
    }

    /// Waits for the user, without a limit.
    pub(super) fn is_allowed(&self, request: &OpenRequest) -> Result<bool, AgentError> {
        loop {
            self.stop_if_cancelled()?;
            match request.decision.recv_timeout(CANCEL_CHECK) {
                Ok(decision) => return Ok(decision == Decision::Allow),
                Err(RecvTimeoutError::Disconnected) => return Ok(false),
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }

    /// Waits for the user only for a while. `None` when the request expired, which is told here.
    pub(super) fn is_allowed_before_expiry(
        &self,
        request: OpenRequest,
    ) -> Result<Option<bool>, AgentError> {
        let asked = Instant::now();
        loop {
            self.stop_if_cancelled()?;
            let left = self.pace.expiry.saturating_sub(asked.elapsed());
            match request.decision.recv_timeout(left.min(CANCEL_CHECK)) {
                Ok(decision) => return Ok(Some(decision == Decision::Allow)),
                Err(RecvTimeoutError::Disconnected) => return Ok(Some(false)),
                Err(RecvTimeoutError::Timeout) if left.is_zero() => break,
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
        let OpenRequest { id, decision } = request;
        // From here on, a click of the user is told as too late.
        drop(decision);
        self.tell(AgentEvent::PermissionEnded(id))?;
        Ok(None)
    }

    pub(super) fn read(&self, file: &str) -> Result<String, AgentError> {
        fs::read_to_string(self.task.cwd.join(file)).map_err(|error| file_error(file, &error))
    }

    pub(super) fn write(&self, file: &str, content: &str) -> Result<(), AgentError> {
        fs::write(self.task.cwd.join(file), content).map_err(|error| file_error(file, &error))
    }

    /// A file that is already gone is what was wanted.
    pub(super) fn delete(&self, file: &str) -> Result<(), AgentError> {
        match fs::remove_file(self.task.cwd.join(file)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(file_error(file, &error)),
            _ => Ok(()),
        }
    }

    fn pause(&self) -> Result<(), AgentError> {
        let start = Instant::now();
        loop {
            self.stop_if_cancelled()?;
            let left = self
                .pace
                .before_each_message
                .saturating_sub(start.elapsed());
            if left.is_zero() {
                return Ok(());
            }
            thread::sleep(left.min(CANCEL_CHECK));
        }
    }

    fn stop_if_cancelled(&self) -> Result<(), AgentError> {
        if self.cancel.is_cancelled() {
            return Err(AgentError::Cancelled);
        }
        Ok(())
    }
}

fn file_error(file: &str, error: &io::Error) -> AgentError {
    AgentError::Agent(format!(
        "A demonstração não conseguiu usar o arquivo {file}: {}.",
        error.kind()
    ))
}
