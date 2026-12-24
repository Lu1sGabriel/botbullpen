//! One turn of Claude: starts the CLI, sends the prompt and follows it until the answer.

use std::path::{Path, PathBuf};
use std::sync::mpsc::SyncSender;

use super::hook_server::{HookServer, is_already_reported};
use super::protocol::{
    AUTOMATIC_MODE, ClaudeSignal, MANUAL_MODE, claude_arguments, parse_claude_message,
    requested_mode, user_message,
};
use crate::agents::adapter::{Delivery, deliver};
use crate::agents::{Agent, AgentError, AgentEvent, AgentTask, CancelToken, JsonLinesProcess};

/// Runs each task in a new process of the user's own Claude Code CLI.
#[derive(Debug, Clone)]
pub struct ClaudeAgent {
    program: PathBuf,
}

impl ClaudeAgent {
    /// `program` is the full path of the CLI, as [`locate_program`](crate::agents::locate_program)
    /// returns it.
    #[must_use]
    pub fn new(program: PathBuf) -> Self {
        Self { program }
    }
}

impl Agent for ClaudeAgent {
    fn run(
        &self,
        task: &AgentTask,
        events: &SyncSender<AgentEvent>,
        cancel: &CancelToken,
    ) -> Result<String, AgentError> {
        let mut turn = Turn {
            task,
            events,
            cancel,
            is_mode_confirmed: false,
        };
        let result = turn.run(&self.program);
        match &result {
            Ok(_) => turn.tell(AgentEvent::Finished)?,
            Err(AgentError::Cancelled) => {}
            Err(error) => turn.tell(AgentEvent::Failed(error.to_string()))?,
        }
        result
    }
}

/// One prompt and everything that happens until its answer.
struct Turn<'a> {
    task: &'a AgentTask,
    events: &'a SyncSender<AgentEvent>,
    cancel: &'a CancelToken,
    /// Whether Claude told the permission mode, and it is an accepted one.
    is_mode_confirmed: bool,
}

impl Turn<'_> {
    /// The CLI keeps running after the answer, waiting for more input, and dropping the process ends
    /// it. The settings of the hook turn off the work in the background, so the first result is the
    /// whole answer. A program that a command left behind ends too on Windows, but not on other
    /// systems (see [`JsonLinesProcess`]).
    fn run(&mut self, program: &Path) -> Result<String, AgentError> {
        let hook = HookServer::start(self.task.access, self.events.clone(), self.cancel.clone())
            .map_err(AgentError::Spawn)?;
        let arguments = claude_arguments(self.task, &hook.settings());
        // Declared after the hook, so it ends first: no request can come when the hook is gone.
        let mut process =
            JsonLinesProcess::start(program, &arguments, &self.task.cwd, self.cancel)?;
        process.send(&user_message(&self.task.prompt))?;

        loop {
            let mut message = process.receive()?;
            hook.hide_secret(&mut message);
            for signal in parse_claude_message(&message) {
                if let Some(answer) = self.handle(signal)? {
                    return Ok(answer);
                }
            }
        }
    }

    /// Returns the answer when the signal is the end of the turn.
    fn handle(&mut self, signal: ClaudeSignal) -> Result<Option<String>, AgentError> {
        match signal {
            ClaudeSignal::Started {
                model,
                permission_mode,
            } => self.start(model, &permission_mode)?,
            ClaudeSignal::Text(text) => self.tell(AgentEvent::Text(text))?,
            ClaudeSignal::ToolUse { name, summary } => {
                self.tell(AgentEvent::ToolUse { name, summary })?;
            }
            ClaudeSignal::PermissionDenied { tool, reason } => {
                if !is_already_reported(&reason) {
                    self.tell(AgentEvent::Blocked { tool, reason })?;
                }
            }
            ClaudeSignal::Quota(windows) => self.tell(AgentEvent::Quota(windows))?,
            ClaudeSignal::Finished(answer) if self.is_mode_confirmed => return Ok(Some(answer)),
            ClaudeSignal::Finished(_) => {
                return Err(AgentError::Protocol(
                    "an answer before the permission mode".to_owned(),
                ));
            }
            ClaudeSignal::Failed(reason) => return Err(AgentError::Agent(reason)),
        }
        Ok(None)
    }

    /// Accepts only the requested permission mode, or the manual one when the automatic mode is not
    /// available to the account or to the model.
    fn start(&mut self, model: Option<String>, permission_mode: &str) -> Result<(), AgentError> {
        let requested = requested_mode(self.task);
        let is_fallback = requested == AUTOMATIC_MODE && permission_mode == MANUAL_MODE;
        if permission_mode != requested && !is_fallback {
            return Err(AgentError::Protocol(format!(
                "permission mode {permission_mode:?} instead of {requested:?}"
            )));
        }

        self.is_mode_confirmed = true;

        self.tell(AgentEvent::Started { model })?;
        if is_fallback {
            self.tell(AgentEvent::ManualModeFallback)?;
        }
        Ok(())
    }

    /// Sends an event. It is lost when nobody is listening, which is not a reason to stop.
    fn tell(&self, event: AgentEvent) -> Result<(), AgentError> {
        match deliver(self.events, event, || self.cancel.is_cancelled()) {
            Delivery::Delivered | Delivery::NobodyIsListening => Ok(()),
            Delivery::Stopped => Err(AgentError::Cancelled),
        }
    }
}
