//! The desk of each role: its state and its messages.

use std::collections::HashMap;
use std::mem;

use botbullpen::agents::{AgentError, AgentEvent, QuotaWindow, ResetTime};
use botbullpen::orchestration::Role;
use jiff::Timestamp;

use crate::clean_text::{CleanMessage, CleanText, LONGEST_ENTRY_BYTES};
use crate::messages::{Entry, MessageLog};
use crate::texts;

/// What a desk shows about its person.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum DeskStatus {
    /// Did not start in this run.
    #[default]
    Waiting,
    Working,
    /// A permission request has no answer yet.
    NeedsYou,
    Finished,
    /// The reason is in the messages.
    Failed,
    /// The run ended before its work did.
    Stopped,
    /// The account of the agent has no usage left.
    LimitReached {
        /// When it can work again, or `None` when that is not certain. It comes from outside: it is only
        /// drawn as a date, never as it is.
        resets_at: Option<ResetTime>,
    },
}

#[derive(Default)]
struct Desk {
    /// It began to work in this run. An agent can fail before that, and then it did nothing.
    has_started: bool,
    /// Never [`DeskStatus::NeedsYou`], which depends on the queue of requests.
    status: DeskStatus,
    messages: MessageLog,
    /// Only what this role told in this run: the limits of an earlier one may have renewed.
    limits: Vec<QuotaWindow>,
}

/// The desks of one run. A role without anything to tell has no entry.
#[derive(Default)]
pub(super) struct Desks {
    desks: HashMap<Role, Desk>,
}

impl Desks {
    pub(super) fn status_of(&self, role: Role) -> DeskStatus {
        self.desks
            .get(&role)
            .map_or_default(|desk| desk.status.clone())
    }

    pub(super) fn messages_of(&self, role: Role) -> Option<&MessageLog> {
        self.desks.get(&role).map(|desk| &desk.messages)
    }

    /// Adds words of the program to the messages of a role.
    pub(super) fn tell(&mut self, role: Role, message: CleanMessage) {
        self.desk(role).messages.push(Entry::Program(message));
    }

    /// Changes the desk as the event says. The requests are not here: they belong to the queue.
    pub(super) fn receive(&mut self, role: Role, event: &AgentEvent) {
        match event {
            AgentEvent::Started { model } => self.start(role, model.as_deref()),
            AgentEvent::ManualModeFallback => {
                self.tell(role, CleanMessage::program(texts::NO_AUTOMATIC_MODE));
            }
            AgentEvent::Text(text) => {
                let text = CleanText::readable(text, LONGEST_ENTRY_BYTES);
                self.desk(role).messages.push(Entry::Agent(text));
            }
            AgentEvent::ToolUse { name, summary } => {
                self.desk(role).messages.push(Entry::Tool {
                    name: CleanText::name(name),
                    summary: CleanText::readable(summary, LONGEST_ENTRY_BYTES),
                });
            }
            AgentEvent::Blocked { tool, reason } => {
                let tool = CleanText::name(tool);
                self.tell(role, CleanMessage::quoting(texts::TOOL_BLOCKED, tool));
                self.tell(role, CleanMessage::of_block_reason(reason));
            }
            AgentEvent::Quota(windows) => update_limits(&mut self.desk(role).limits, windows),
            AgentEvent::Finished => {
                self.desk(role).status = DeskStatus::Finished;
                self.tell(role, CleanMessage::program(texts::FINISHED));
            }
            AgentEvent::Failed(error) => self.fail(role, error),
            AgentEvent::Notice(notice) => {
                self.tell(role, CleanMessage::of_notice(notice).after(texts::NOTICE));
            }
            AgentEvent::Permission(_) | AgentEvent::PermissionEnded(_) => {}
        }
    }

    pub(super) fn mark_started(&mut self, role: Role) {
        self.desk(role).has_started = true;
    }

    /// Whether the run got to the implementers, even if none of them began to work.
    pub(super) fn had_implementer_turn(&self) -> bool {
        self.desks.iter().any(|(role, desk)| {
            matches!(role, Role::Implementer(_)) && desk.status != DeskStatus::Waiting
        })
    }

    /// Whether the project may have half-done work, for a run that ended without a review. An agent that
    /// only reads also counts when it did not finish: to change nothing is a rule that it can break.
    pub(super) fn may_have_left_half_done_work(&self) -> bool {
        self.desks.iter().any(|(role, desk)| {
            desk.has_started
                && (matches!(role, Role::Implementer(_)) || desk.status != DeskStatus::Finished)
        })
    }

    fn desk(&mut self, role: Role) -> &mut Desk {
        self.desks.entry(role).or_default()
    }

    fn start(&mut self, role: Role, model: Option<&str>) {
        self.desk(role).status = DeskStatus::Working;
        let message = match model {
            Some(model) => CleanMessage::quoting(texts::STARTED_WITH_MODEL, CleanText::name(model)),
            None => CleanMessage::program(texts::STARTED),
        };
        self.tell(role, message);
    }

    fn fail(&mut self, role: Role, error: &AgentError) {
        let desk = self.desk(role);
        desk.status = status_after(error, &desk.limits);
        let reason = CleanMessage::of_agent_error(error).after(texts::FAILED);
        self.tell(role, reason);
    }

    /// Nobody works after the end of the run.
    pub(super) fn end_run(&mut self) {
        for desk in self.desks.values_mut() {
            if desk.status == DeskStatus::Working {
                desk.status = DeskStatus::Stopped;
            }
        }
    }

    /// The limit was of another agent.
    pub(super) fn forget_limit_of(&mut self, role: Role) {
        if let Some(desk) = self.desks.get_mut(&role)
            && matches!(desk.status, DeskStatus::LimitReached { .. })
        {
            desk.status = DeskStatus::Waiting;
        }
    }

    /// Gives each desk the new number of its role, and takes out the ones that have none anymore.
    pub(super) fn renumber(&mut self, new_role: impl Fn(Role) -> Option<Role>) {
        self.desks = mem::take(&mut self.desks)
            .into_iter()
            .filter_map(|(role, desk)| Some((new_role(role)?, desk)))
            .collect();
    }
}

/// Whether the event proves that the agent began to work. Before that, an agent can only tell its limits, a
/// notice, or that it failed.
pub(super) fn proves_work(event: &AgentEvent) -> bool {
    match event {
        AgentEvent::Started { .. }
        | AgentEvent::ManualModeFallback
        | AgentEvent::Text(_)
        | AgentEvent::ToolUse { .. }
        | AgentEvent::Blocked { .. }
        | AgentEvent::Permission(_)
        | AgentEvent::Finished => true,
        AgentEvent::PermissionEnded(_)
        | AgentEvent::Quota(_)
        | AgentEvent::Failed(_)
        | AgentEvent::Notice(_) => false,
    }
}

/// Puts the newest value of each window in the place of the old one. An agent may tell only one window at a
/// time, and then the other keeps its value.
pub(super) fn update_limits(limits: &mut Vec<QuotaWindow>, windows: &[QuotaWindow]) {
    for window in windows {
        match limits.iter_mut().find(|known| known.kind == window.kind) {
            Some(known) => known.clone_from(window),
            None => limits.push(window.clone()),
        }
    }
}

fn is_used_up(window: &QuotaWindow) -> bool {
    window.used_percent >= 100
}

fn status_after(error: &AgentError, limits: &[QuotaWindow]) -> DeskStatus {
    match error {
        AgentError::Cancelled => DeskStatus::Stopped,
        AgentError::LimitReached(_) => DeskStatus::LimitReached {
            resets_at: last_renewal(limits),
        },
        _ if limits.iter().any(is_used_up) => DeskStatus::LimitReached {
            resets_at: last_renewal(limits),
        },
        _ => DeskStatus::Failed,
    }
}

/// When every window that is used up has renewed, because before that the agent does not work. `None` when
/// one of them does not tell a valid time: the other alone could be too early.
fn last_renewal(limits: &[QuotaWindow]) -> Option<ResetTime> {
    limits
        .iter()
        .filter(|window| is_used_up(window))
        .map(|window| {
            let time = window.resets_at.as_ref()?;
            Some((moment(time)?, time))
        })
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .max_by_key(|(moment, _)| *moment)
        .map(|(_, time)| time.clone())
}

/// The time that an agent told, or `None` when it is not a valid one.
pub(crate) fn moment(time: &ResetTime) -> Option<Timestamp> {
    match time {
        ResetTime::Iso8601(text) => text.parse().ok(),
        ResetTime::UnixSeconds(seconds) => {
            Timestamp::from_second(i64::try_from(*seconds).ok()?).ok()
        }
    }
}
