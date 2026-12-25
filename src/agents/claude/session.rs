//! One turn of Claude: starts the CLI, sends the prompt and follows it until the answer.

use std::env;
use std::path::{Path, PathBuf};
use std::sync::mpsc::SyncSender;

use super::hook_server::{HookServer, is_already_reported};
use super::limits::read_claude_usage;
use super::protocol::{
    AUTOMATIC_MODE, ClaudeSignal, MANUAL_MODE, MINIMUM_VERSION, claude_arguments,
    is_supported_version, parse_claude_message, requested_mode, user_message,
};
use crate::agents::adapter::{may_tell_quota, tell, tell_quota, tell_the_end};
use crate::agents::{Agent, AgentError, AgentEvent, AgentTask, CancelToken, JsonLinesProcess};

/// Runs each task in a new process of the user's own Claude Code CLI.
#[derive(Debug, Clone)]
pub struct ClaudeAgent {
    program: PathBuf,
    usage_folder: PathBuf,
}

impl ClaudeAgent {
    /// `program` is the full path of the CLI, as [`locate_program`](crate::agents::locate_program)
    /// returns it.
    #[must_use]
    pub fn new(program: PathBuf) -> Self {
        Self {
            program,
            usage_folder: env::temp_dir(),
        }
    }

    /// Changes the folder where the usage limits are asked, which is the temporary folder of the
    /// system. It should not be the folder of a task, whose files an agent changes. An agent, or
    /// another user of the computer, may be able to write in the temporary folder too: that is why
    /// the settings of the folder are not loaded.
    #[must_use]
    pub fn with_usage_folder(self, usage_folder: PathBuf) -> Self {
        Self {
            usage_folder,
            ..self
        }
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
        // Only after the CLI of the task ended.
        if may_tell_quota(&result) {
            let usage = read_claude_usage(&self.program, &self.usage_folder, cancel);
            tell_quota(events, cancel, usage);
        }
        tell_the_end(events, cancel, result)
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
    /// it. The settings of the hook turn off the background work of the shell tool and of subagents, so
    /// the first result has their results. Two things may still be running: a command that detached
    /// itself (`cmd &`) and, when the MCP servers are on, an MCP task. A program that a command left
    /// behind ends too on Windows, except when its parent already exited, but not on other systems (see
    /// [`JsonLinesProcess`]).
    fn run(&mut self, program: &Path) -> Result<String, AgentError> {
        let hook = HookServer::start(self.task.access, self.events.clone(), self.cancel.clone())
            .map_err(|error| AgentError::Spawn(error.kind()))?;
        let arguments = claude_arguments(self.task, &hook.settings(self.task.access));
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
                version,
                model,
                permission_mode,
            } => {
                check_version(version)?;
                self.start(model, &permission_mode)?;
            }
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

    fn tell(&self, event: AgentEvent) -> Result<(), AgentError> {
        tell(self.events, self.cancel, event)
    }
}

/// Refuses a CLI that could run a tool when the hook does not answer.
///
/// The CLI tells its version only after it gets the prompt, so the prompt goes first. The version comes
/// in the first message of the turn, before the model answers, and the error ends the process at once.
fn check_version(version: Option<String>) -> Result<(), AgentError> {
    if version.as_deref().is_some_and(is_supported_version) {
        return Ok(());
    }
    Err(AgentError::UnsupportedVersion {
        found: version,
        minimum: MINIMUM_VERSION,
    })
}
