//! What the orchestration asks from an agent, whatever its protocol is.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{SyncSender, TrySendError};
use std::thread;
use std::time::Duration;

use super::{AgentAccess, AgentError, AgentEvent, AgentMode, CancelToken, Notice, QuotaWindow};

/// How often a full event channel is tried again. The standard library has no send that a cancel can
/// interrupt.
const FULL_CHANNEL_RETRY: Duration = Duration::from_millis(20);

/// How long an agent may take to tell the usage limits of the account, after its answer. It took
/// from 3.3 to 3.9 seconds with both CLIs, and once 14 with Claude.
pub(super) const USAGE_LIMIT: Duration = Duration::from_secs(10);

const LONGEST_TOOL_FAILURE_CHARS: usize = 500;

/// One piece of work for one agent.
#[derive(Debug, Clone)]
pub struct AgentTask {
    pub prompt: String,
    /// The folder where the agent works.
    pub cwd: PathBuf,
    /// The model to use, or `None` for the default of the agent.
    pub model: Option<String>,
    pub access: AgentAccess,
    /// Only matters when the task can edit: a read-only task never needs an approval.
    pub mode: AgentMode,
    /// Whether the agent loads the MCP servers (connectors) that the user configured in it. Only
    /// matters when the task can edit: a read-only task never loads them.
    ///
    /// Gemini has no way to leave them out, so it always loads them, and this value does not matter.
    pub use_mcp_servers: bool,
}

/// Runs tasks with one kind of agent.
pub trait Agent: Send + Sync {
    /// Looks for something in the folder of a future task that would make [`run`](Self::run) refuse it,
    /// so that nobody works before a refusal. By default there is nothing.
    ///
    /// `run` has to look again, because the folder changes between the tasks.
    ///
    /// # Errors
    ///
    /// The error that `run` would give.
    fn check_project(&self, _folder: &Path) -> Result<(), AgentError> {
        Ok(())
    }

    /// Runs the task until the agent answers, and returns the answer.
    ///
    /// The last event is `Finished` or `Failed`, except after a cancel, which sends no more events.
    ///
    /// It waits while the channel is full. The channel needs room for at least one event: a screen
    /// that only looks at it from time to time (`try_recv`) gets nothing from a channel created with
    /// zero, and the run waits until a cancel.
    ///
    /// Dropping the receiver is the same as a cancel, because nobody could see what the agent does. The
    /// agent ends at its next event.
    ///
    /// No copy of `events` may stay alive after it returns: the caller waits for the channel to close.
    ///
    /// # Errors
    ///
    /// - [`AgentError::Cancelled`] when the token is cancelled, also while waiting, and when nobody
    ///   receives the events anymore.
    /// - The reason why the agent could not finish, in every other case.
    fn run(
        &self,
        task: &AgentTask,
        events: &SyncSender<AgentEvent>,
        cancel: &CancelToken,
    ) -> Result<String, AgentError>;
}

/// What happened to an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Delivery {
    Delivered,
    NobodyIsListening,
    Stopped,
}

/// Sends an event, waiting while the channel is full, until `should_stop` answers `true`.
///
/// A channel created with room for zero events only works with a receiver that waits in `recv`.
///
/// Used for the events of an agent and for the ones of a whole run.
pub(crate) fn deliver<Event>(
    events: &SyncSender<Event>,
    mut event: Event,
    should_stop: impl Fn() -> bool,
) -> Delivery {
    while !should_stop() {
        match events.try_send(event) {
            Ok(()) => return Delivery::Delivered,
            Err(TrySendError::Disconnected(_)) => return Delivery::NobodyIsListening,
            Err(TrySendError::Full(returned)) => event = returned,
        }
        thread::sleep(FULL_CHANNEL_RETRY);
    }
    Delivery::Stopped
}

/// Tells an event of a run. Every event of an agent goes through here, and so this is where the run
/// ends when nobody is listening anymore.
///
/// # Errors
///
/// [`AgentError::Cancelled`] when the run is cancelled, also while waiting, or when nobody is listening.
pub(super) fn tell(
    events: &SyncSender<AgentEvent>,
    cancel: &CancelToken,
    event: AgentEvent,
) -> Result<(), AgentError> {
    match deliver(events, event, || cancel.is_cancelled()) {
        Delivery::Delivered => Ok(()),
        Delivery::NobodyIsListening | Delivery::Stopped => Err(AgentError::Cancelled),
    }
}

/// A failure of a tool, with only the start of its reason, which may be the whole output of a command.
pub(super) fn tool_failed(tool: String, reason: &str) -> AgentEvent {
    AgentEvent::Notice(Notice::ToolFailed {
        tool,
        reason: reason.chars().take(LONGEST_TOOL_FAILURE_CHARS).collect(),
    })
}

/// Whether the usage limits are worth asking for: the agent answered, or told an error of its own,
/// which may be that the limits are over. In the other cases there is no agent to ask, or the user
/// asked to stop.
pub(super) fn may_tell_quota(result: &Result<String, AgentError>) -> bool {
    matches!(
        result,
        Ok(_)
            | Err(AgentError::Agent(_)
                | AgentError::EndedEarly(_)
                | AgentError::LimitReached(_)
                | AgentError::StoppedAfterDenial
                | AgentError::ToolNotChecked(_))
    )
}

/// Tells the usage limits, when the query found any. Reading them is best effort: a failed query
/// says nothing, and the run keeps its result.
pub(super) fn tell_quota(
    events: &SyncSender<AgentEvent>,
    cancel: &CancelToken,
    query: Result<Vec<QuotaWindow>, AgentError>,
) {
    if let Ok(windows) = query
        && !windows.is_empty()
    {
        // `tell_the_end` fails for the same reason.
        let _ = tell(events, cancel, AgentEvent::Quota(windows));
    }
}

/// Tells the last event of a run and gives its result back. A cancelled run has no last event.
///
/// # Errors
///
/// The error of the run, or [`AgentError::Cancelled`] when it is cancelled before the event is told.
pub(super) fn tell_the_end(
    events: &SyncSender<AgentEvent>,
    cancel: &CancelToken,
    result: Result<String, AgentError>,
) -> Result<String, AgentError> {
    match &result {
        Ok(_) => tell(events, cancel, AgentEvent::Finished)?,
        Err(AgentError::Cancelled) => {}
        Err(error) => tell(events, cancel, AgentEvent::Failed(error.clone()))?,
    }
    result
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::mpsc::sync_channel;

    use super::*;

    #[test]
    fn delivers_an_event_when_there_is_room() {
        let (events, receiver) = sync_channel(1);

        let delivery = deliver(&events, AgentEvent::Finished, || false);

        assert_eq!(delivery, Delivery::Delivered);
        assert!(matches!(receiver.try_recv(), Ok(AgentEvent::Finished)));
    }

    #[test]
    fn waits_for_room_in_a_full_channel() {
        let (events, receiver) = sync_channel(1);
        events.send(AgentEvent::Finished).expect("room for one");
        let sender = thread::spawn(move || {
            deliver(&events, AgentEvent::Text("second".to_owned()), || false)
        });

        assert!(matches!(receiver.recv(), Ok(AgentEvent::Finished)));
        assert!(matches!(receiver.recv(), Ok(AgentEvent::Text(text)) if text == "second"));
        assert_eq!(sender.join().expect("no panic"), Delivery::Delivered);
    }

    #[test]
    fn a_stop_interrupts_the_wait_for_a_full_channel() {
        let (events, _receiver) = sync_channel(1);
        events.send(AgentEvent::Finished).expect("room for one");

        let checks = Cell::new(0);
        let should_stop = || {
            checks.set(checks.get() + 1);
            checks.get() > 2
        };

        let delivery = deliver(&events, AgentEvent::Finished, should_stop);

        assert_eq!(delivery, Delivery::Stopped);
        assert_eq!(checks.get(), 3);
    }

    #[test]
    fn reports_that_nobody_is_listening() {
        let (events, receiver) = sync_channel(1);
        drop(receiver);

        assert_eq!(
            deliver(&events, AgentEvent::Finished, || false),
            Delivery::NobodyIsListening
        );
    }
}
