//! What is true about the office: the only thing that the scene may tell.

use botbullpen::agents::{AgentKind, QuotaWindow, ResetTime, WindowKind};
use botbullpen::orchestration::{Role, Verdict};
use jiff::Timestamp;

use super::floor_plan::place_of;
use crate::messages::Entry;
use crate::office_state::{DeskStatus, OfficeState, OutcomeKind, moment};

/// The tools that only read or search, by the names that the adapters of the core know. For Gemini they are the
/// kinds of its protocol, which the core uses when a tool call has no name. Any other name does not tell for
/// sure what the tool does.
const CLAUDE_READING_TOOLS: [&str; 3] = ["Read", "Glob", "Grep"];
const GEMINI_READING_TOOLS: [&str; 2] = ["read", "search"];
/// Codex reads the files by commands, and the name of a command does not tell what it does.
const CODEX_READING_TOOLS: [&str; 2] = ["imageView", "webSearch"];

/// What one person is really doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Situation {
    Waiting,
    Working,
    /// Working, and the last thing that the agent told is that it reads or searches.
    Reading,
    NeedsYou,
    Finished,
    Failed,
    Stopped,
    /// The account has no usage left, and the weekly limit is not certainly the reason: it may be the one of some
    /// hours, a time that nobody told, or a weekly limit that already renewed without a new run to say so.
    OutOfUsage,
    /// The weekly limit is certainly the one that was reached, and it did not renew yet.
    OutOfWeeklyUsage,
}

/// A small copy of the part of [`OfficeState`] that the scene shows. It is a copy, and not the state itself,
/// because the scene has to compare it with the one before, and because a test can write any of them in a line,
/// also the ones that only a strange run would cause.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each one is another fact, and any of them can be true with any other"
)]
pub struct OfficeFacts {
    pub orchestrator: Situation,
    pub implementers: Vec<Situation>,
    pub reviewers: Vec<Situation>,
    pub is_running: bool,
    /// How the last run ended. `None` during a run and before the first one.
    pub outcome: Option<OutcomeKind>,
    /// The numbers of the reviewers who rejected the work, when that is how the run ended.
    pub rejected_by: Vec<usize>,
    /// Whether the user may still ask for the correction of rejected work, also after a correction that failed or was
    /// stopped.
    pub may_be_corrected: bool,
    pub has_less_movement: bool,
    pub has_balloons: bool,
}

impl OfficeFacts {
    /// `now` only tells whether a weekly limit already renewed.
    #[must_use]
    pub fn of(office: &OfficeState, now: Timestamp) -> Self {
        let team = &office.settings().team;
        let situations = |count: usize, role: fn(usize) -> Role| {
            (1..=count)
                .map(|number| situation_in(office, role(number), now))
                .collect()
        };
        let outcome = office.outcome_view().map(|view| view.kind);
        Self {
            orchestrator: situation_in(office, Role::Orchestrator, now),
            implementers: situations(team.implementers.len(), Role::Implementer),
            reviewers: situations(team.reviewers.len(), Role::Reviewer),
            is_running: office.is_running(),
            outcome,
            rejected_by: if outcome == Some(OutcomeKind::Rejected) {
                rejections(office)
            } else {
                Vec::new()
            },
            // The criticism is already in the bar, or "Mandar corrigir" is there.
            may_be_corrected: office.can_correct() || office.request_under_correction().is_some(),
            has_less_movement: office.settings().reduce_motion,
            has_balloons: office.settings().show_balloons,
        }
    }

    /// Everybody, in the order in which they work.
    pub(super) fn roles(&self) -> impl Iterator<Item = Role> + use<> {
        let implementers = (1..=self.implementers.len()).map(Role::Implementer);
        let reviewers = (1..=self.reviewers.len()).map(Role::Reviewer);
        [Role::Orchestrator]
            .into_iter()
            .chain(implementers)
            .chain(reviewers)
    }

    /// The ones of the team and the one that is free on each side, in the order in which they work.
    pub(super) fn rooms(&self) -> Vec<Role> {
        let implementers = (1..=self.implementers.len() + 1).map(Role::Implementer);
        let reviewers = (1..=self.reviewers.len() + 1).map(Role::Reviewer);
        [Role::Orchestrator]
            .into_iter()
            .chain(implementers)
            .chain(reviewers)
            .collect()
    }

    /// The first `x` after the last room at the back, which is where the street begins.
    pub(super) fn end_of_the_corridor(&self) -> i32 {
        place_of(Role::Implementer(self.implementers.len() + 1))
            .area
            .right()
    }

    /// The first `y` after the review room.
    pub(super) fn end_of_the_reviews(&self) -> i32 {
        place_of(Role::Reviewer(self.reviewers.len() + 1))
            .area
            .front()
    }

    /// `None` when the team does not have this role.
    pub(super) fn situation_of(&self, role: Role) -> Option<Situation> {
        match role {
            Role::Orchestrator => Some(self.orchestrator),
            Role::Implementer(number) => self.implementers.get(number.checked_sub(1)?).copied(),
            Role::Reviewer(number) => self.reviewers.get(number.checked_sub(1)?).copied(),
        }
    }

    /// Who gets the work of this role when it finishes. The first reviewer receives it for all of them.
    pub(super) fn next_after(&self, role: Role) -> Option<Role> {
        match role {
            Role::Orchestrator => Some(Role::Implementer(1)),
            Role::Implementer(number) if number < self.implementers.len() => {
                Some(Role::Implementer(number + 1))
            }
            Role::Implementer(_) => Some(Role::Reviewer(1)),
            Role::Reviewer(_) => None,
        }
    }

    /// Whether this role still waits for something, so that the person stays in the office: another agent during a run, the
    /// user, the renewal of the usage, or the correction of what was rejected. A correction that failed or was stopped does
    /// not tell who rejected the work, so all of them stay. The orchestrator always stays.
    pub(super) fn has_to_stay(&self, role: Role) -> bool {
        let Some(situation) = self.situation_of(role) else {
            return false;
        };
        let is_rejected = self.outcome == Some(OutcomeKind::Rejected);
        let waits_for_a_correction = match role {
            Role::Reviewer(number) if is_rejected => self.rejected_by.contains(&number),
            _ => is_rejected || self.may_be_corrected,
        };
        let is_busy = match situation {
            Situation::Working
            | Situation::Reading
            | Situation::NeedsYou
            | Situation::OutOfUsage
            | Situation::OutOfWeeklyUsage => true,
            Situation::Waiting | Situation::Finished | Situation::Failed | Situation::Stopped => {
                false
            }
        };
        role == Role::Orchestrator || self.is_running || waits_for_a_correction || is_busy
    }

    pub(super) fn last_implementer(&self) -> Role {
        Role::Implementer(self.implementers.len())
    }
}

fn rejections(office: &OfficeState) -> Vec<usize> {
    office
        .evidence()
        .into_iter()
        .flat_map(|evidence| &evidence.reviews)
        .filter(|review| review.verdict == Verdict::Rejected)
        .map(|review| review.reviewer)
        .collect()
}

fn situation_in(office: &OfficeState, role: Role, now: Timestamp) -> Situation {
    let agent = office
        .assignment_of(role)
        .map(|assignment| assignment.agent);
    match office.status_of(role) {
        DeskStatus::Waiting => Situation::Waiting,
        DeskStatus::Working if agent.is_some_and(|agent| is_reading(office, role, agent)) => {
            Situation::Reading
        }
        DeskStatus::Working => Situation::Working,
        DeskStatus::NeedsYou => Situation::NeedsYou,
        DeskStatus::Finished => Situation::Finished,
        DeskStatus::Failed => Situation::Failed,
        DeskStatus::Stopped => Situation::Stopped,
        DeskStatus::LimitReached {
            resets_at: Some(renewal),
        } if agent.is_some_and(|agent| is_weekly(office, agent, &renewal, now)) => {
            Situation::OutOfWeeklyUsage
        }
        DeskStatus::LimitReached { .. } => Situation::OutOfUsage,
    }
}

fn is_reading(office: &OfficeState, role: Role, agent: AgentKind) -> bool {
    let reading_tools = match agent {
        AgentKind::Claude => CLAUDE_READING_TOOLS.as_slice(),
        AgentKind::Gemini => GEMINI_READING_TOOLS.as_slice(),
        AgentKind::Codex => CODEX_READING_TOOLS.as_slice(),
    };
    let last_entry = office
        .messages_of(role)
        .and_then(|messages| messages.entries().back());
    matches!(last_entry, Some(Entry::Tool { name, .. }) if reading_tools.contains(&name.as_str()))
}

/// The status of a desk does not tell which limit was reached, only when it renews. It is the weekly one for sure
/// only when that window is the only one used up, and renews at that same time. The core rounds 99.6% to 100, so
/// with both at 100 the other one may be what stopped the agent. A window that already renewed holds nobody, even
/// if the last thing that the agent told about it was 100.
fn is_weekly(office: &OfficeState, agent: AgentKind, renewal: &ResetTime, now: Timestamp) -> bool {
    let already_renewed = |window: &QuotaWindow| {
        window
            .resets_at
            .as_ref()
            .and_then(moment)
            .is_some_and(|renewal| renewal <= now)
    };
    let mut used_up = office
        .limits_of(agent)
        .iter()
        .filter(|window| window.used_percent >= 100 && !already_renewed(window));
    let is_the_weekly_one = used_up.next().is_some_and(|window| {
        window.kind == WindowKind::Weekly && window.resets_at.as_ref() == Some(renewal)
    });
    // A renewal that cannot be read gives no hour to open the room, so it does not lock it.
    is_the_weekly_one && used_up.next().is_none() && moment(renewal).is_some()
}
