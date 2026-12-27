//! What runs outside the thread of the window: a run of the agents, and short jobs such as a check.
//!
//! The window never waits. It asks for what already arrived (`next_event`, `take`), and the other thread
//! calls `wake` after each thing that arrives, so that a window at rest looks again. `wake` is called in that
//! other thread and must not wait for the window.
//!
//! Nothing here prints or logs an event, a report or the text of a panic: they have texts of the user and of
//! the agents.

use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread::{self, JoinHandle};

use botbullpen::agents::CancelToken;
use botbullpen::orchestration::{
    AgentFailure, Evidence, Role, RunEvent, RunFailure, RunOutcome, RunReport, RunSettings,
    Unreviewed, run_sequence,
};

use crate::agent_factory::{FindAgents, MissingAgent, assignments};
use crate::office_state::{BridgeEvent, CancelRun, StartOrder};

/// How many events wait for the window, and as many wait for the thread that passes them on. When both are
/// full, the agents wait.
const WAITING_EVENTS: usize = 256;

/// A run in its own threads, seen from the window.
///
/// Dropping it cancels the run without waiting for the agents, which still take some seconds to end. Nobody
/// gets the report then, and every request that nobody read is denied. The exception is a
/// [`BridgeEvent::Ended`] that arrived and was not read: it is dropped in the thread of the caller, and its report
/// may be the last owner of the temporary folders of the snapshots, which are deleted there. It took 8.5 ms with
/// 3,000 files. A window that reads until the end never pays for it.
///
/// # When the program closes
///
/// The end of the program does not wait for these threads. So the window cancels, goes on reading until
/// [`BridgeEvent::Ended`], and only then lets the program end
/// ([`should_close`](crate::office_state::OfficeState::should_close)). If it does not wait:
/// - on Windows, the system ends each agent with everything that it started, because they are in a Job Object
///   that closes with the program. The reviews that had already ended are lost, and the temporary files stay
///   until the next run;
/// - on the other systems, an agent may go on working without anybody seeing it.
pub struct RunHandle {
    events: Receiver<BridgeEvent>,
    cancel: CancelToken,
}

impl RunHandle {
    /// Starts the order. The search of the agents is also part of the run.
    ///
    /// [`BridgeEvent::Ended`] always comes, once, after every other event: also when an agent is not found,
    /// when something panics, and when the window stops reading for a while. An agent that is not found and a
    /// panic give only `Ended`, without a [`RunEvent::Finished`].
    ///
    /// After a cancel the outcome is [`RunOutcome::Stopped`], except when the run panicked: that stays
    /// [`RunOutcome::Failed`], because the user has to know about a defect of the program.
    ///
    /// A panic of `wake` is ignored: the event is already there, and the next one calls it again.
    ///
    /// # Errors
    ///
    /// When the system cannot make the first thread. Then nothing started, and no event comes.
    pub fn start(
        order: StartOrder,
        agents: FindAgents,
        wake: impl Fn() + Send + 'static,
    ) -> io::Result<Self> {
        let (window, events) = sync_channel(WAITING_EVENTS);
        let cancel = CancelToken::new();
        let cancel_of_the_run = cancel.clone();
        // Nobody joins it: `Ended` is the sign of its end, and the window could not wait anyway.
        thread::Builder::new()
            .name("run bridge".to_owned())
            .spawn(move || run_and_tell(order, agents, cancel_of_the_run, &window, &wake))?;
        Ok(Self { events, cancel })
    }

    /// The next event that already arrived. It never waits.
    #[must_use]
    pub fn next_event(&self) -> Option<BridgeEvent> {
        // A closed channel is also nothing: `Ended` was already read.
        self.events.try_recv().ok()
    }

    /// Asks the agents to end, and returns at once. The end comes as [`BridgeEvent::Ended`].
    ///
    /// The order is the proof that the state already denied what was pending.
    pub fn cancel(&self, _order: CancelRun) {
        self.cancel.cancel();
    }
}

impl Drop for RunHandle {
    /// An agent that says nothing would only notice the closed channel at its next event.
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

/// The thread of the bridge. The run has a thread of its own, so that this one still tells the end when that
/// one panics or cannot be made.
fn run_and_tell(
    order: StartOrder,
    agents: FindAgents,
    cancel: CancelToken,
    window: &SyncSender<BridgeEvent>,
    wake: &impl Fn(),
) {
    let (sender, events) = sync_channel(WAITING_EVENTS);
    // The sender goes with the thread, or is dropped if there is none, so the channel always closes.
    let run = thread::Builder::new()
        .name("run".to_owned())
        .spawn(move || run_order(&order, agents, &sender, &cancel));
    for event in events {
        // It waits for room, which ends when the window reads or drops the handle.
        if window.send(BridgeEvent::Run(event)).is_err() {
            break;
        }
        call(wake);
    }
    let ended = BridgeEvent::Ended(Box::new(report_of(run)));
    // It fails when the window dropped the handle, and then there is nobody to tell.
    let _ = window.send(ended);
    call(wake);
}

fn run_order(
    start: &StartOrder,
    agents: FindAgents,
    events: &SyncSender<RunEvent>,
    cancel: &CancelToken,
) -> RunReport {
    match agents() {
        Ok(agents) => run_sequence(
            &start.order,
            &start.project,
            &start.team,
            &*agents,
            events,
            cancel,
        ),
        // The same rule of the sequence: after a cancel, the outcome is always this one.
        Err(_) if cancel.is_cancelled() => report_without_work(RunOutcome::Stopped),
        Err(missing) => failed_report(agent_failure(missing, &start.team)),
    }
}

/// The first role that needs the agent is the one that fails.
fn agent_failure(missing: MissingAgent, team: &RunSettings) -> RunFailure {
    let MissingAgent { kind, error } = missing;
    let role = assignments(team)
        .find(|(_, assignment)| assignment.agent == kind)
        .map_or(Role::Orchestrator, |(role, _)| role);
    AgentFailure { role, error }.into()
}

/// Waits for the end of the run. The text of a panic stays out, because it may have data of the user.
fn report_of(run: io::Result<JoinHandle<RunReport>>) -> RunReport {
    match run.map(JoinHandle::join) {
        Ok(Ok(report)) => report,
        Ok(Err(_)) => failed_report(RunFailure::Other(
            "the thread of the run panicked".to_owned(),
        )),
        Err(error) => failed_report(RunFailure::Other(format!(
            "could not start a thread: {}",
            error.kind()
        ))),
    }
}

fn failed_report(failure: RunFailure) -> RunReport {
    report_without_work(RunOutcome::Failed(failure, Unreviewed::default()))
}

/// Without a baseline: in a correction, the window goes on with the one that it already has.
fn report_without_work(outcome: RunOutcome) -> RunReport {
    RunReport {
        outcome,
        evidence: Evidence::default(),
        baseline: None,
    }
}

/// A failure of the window to wake must not lose the events that come after it.
fn call(wake: &impl Fn()) {
    // The hook of the panics already told it, and the next event tries again.
    let _ = catch_unwind(AssertUnwindSafe(wake));
}

/// The job of a [`Background`] panicked. The log of failures has the place, and the text stays out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobPanicked;

/// One result of a job in another thread.
///
/// Dropping it returns at once. A job of [`start_cancellable`](Self::start_cancellable) is cancelled then, and
/// any other goes on until its end; nobody gets the result in both cases.
pub struct Background<T> {
    result: Receiver<Result<T, JobPanicked>>,
    cancel: CancelToken,
}

impl<T: Send + 'static> Background<T> {
    /// Starts a job that cannot be cancelled, such as a file dialog.
    ///
    /// # Errors
    ///
    /// When the system cannot make the thread. Then the job did not start.
    pub fn start(
        job: impl FnOnce() -> T + Send + 'static,
        wake: impl Fn() + Send + 'static,
    ) -> io::Result<Self> {
        Self::start_cancellable(|_| job(), wake)
    }

    /// Starts a job that ends early when the token that it gets is cancelled, which happens when this value is
    /// dropped.
    ///
    /// # Errors
    ///
    /// When the system cannot make the thread. Then the job did not start.
    pub fn start_cancellable(
        job: impl FnOnce(&CancelToken) -> T + Send + 'static,
        wake: impl Fn() + Send + 'static,
    ) -> io::Result<Self> {
        let (sender, result) = sync_channel(1);
        let cancel = CancelToken::new();
        let cancel_of_the_job = cancel.clone();
        thread::Builder::new()
            .name("background".to_owned())
            .spawn(move || {
                let result = catch_unwind(AssertUnwindSafe(|| job(&cancel_of_the_job)));
                // It fails when the window does not want the result anymore.
                let _ = sender.send(result.map_err(|_| JobPanicked));
                call(&wake);
            })?;
        Ok(Self { result, cancel })
    }

    /// Asks the job to end early. Its result still comes, and tells when it ended.
    pub fn cancel(&self) {
        self.cancel.cancel();
    }

    /// The result, once. It never waits: `None` before the end of the job, and after the result was taken.
    ///
    /// `Some(Err(JobPanicked))` tells that the job ended without a result, so the window stops waiting.
    #[must_use]
    pub fn take(&self) -> Option<Result<T, JobPanicked>> {
        self.result.try_recv().ok()
    }
}

impl<T> Drop for Background<T> {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No test can make the system refuse a thread, so only what comes after it is tested.
    #[test]
    fn a_run_without_a_thread_ends_as_failed() {
        let report = report_of(Err(io::ErrorKind::OutOfMemory.into()));

        assert_eq!(
            report.outcome,
            RunOutcome::Failed(
                RunFailure::Other("could not start a thread: out of memory".to_owned()),
                Unreviewed::default()
            )
        );
    }
}
