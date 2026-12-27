//! What somebody does besides being at the own desk: to walk, or to wait for a room that is built.
//!
//! An activity knows when it ends and what comes after it, so that an hour with the window minimized goes
//! through all of them at once. Every one of them ends by itself.

use std::time::Duration;

use botbullpen::orchestration::Role;

use super::floor_plan::{Direction, GridPoint, Route, place_of};
use super::rhythm::{
    CONVERSATION_TIME, HANDING_OVER_TIME, HURRY, LONGEST_WALK, PIECE_TIME, STEP_TIME,
};
use super::scene::Piece;

/// The times are the ones of the clock of the office. Somebody without an activity is at the own desk.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Activity {
    /// The room is built, and nobody is in it yet.
    Building {
        since: Duration,
    },
    Walking {
        errand: Errand,
        walk: Walk,
    },
    /// Beside the desk of `to`, with the sheet.
    HandingOver {
        to: Role,
        since: Duration,
        until: Duration,
    },
    /// The person already left.
    TakingApart {
        since: Duration,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Errand {
    /// To the own room, for the first time.
    Enter,
    /// Takes the sheet.
    Deliver { to: Role },
    /// Back to the own desk, without the sheet.
    Return { from: Role },
    /// Out of the office.
    Leave,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Walk {
    route: Route,
    since: Duration,
    /// The tiles walked before `since`, at another speed.
    already_walked: f64,
    step: Duration,
    is_hurrying: bool,
}

impl Walk {
    fn new(route: Route, since: Duration) -> Self {
        let step = STEP_TIME.min(LONGEST_WALK / route.length().max(1));
        Self {
            route,
            since,
            already_walked: 0.0,
            step,
            is_hurrying: false,
        }
    }

    fn walked_until(&self, clock: Duration) -> f64 {
        self.already_walked + clock.saturating_sub(self.since).div_duration_f64(self.step)
    }

    fn end(&self) -> Duration {
        let left = f64::from(self.route.length()) - self.already_walked;
        self.since + self.step.mul_f64(left.max(0.0))
    }

    pub(super) fn position(&self, clock: Duration) -> (GridPoint, Direction) {
        self.route.after(self.walked_until(clock))
    }

    fn hurry(&mut self, clock: Duration) {
        if !self.is_hurrying {
            self.already_walked = self.walked_until(clock);
            self.since = clock;
            self.step /= HURRY;
            self.is_hurrying = true;
        }
    }
}

impl Activity {
    pub(super) fn deliver(from: Role, to: Role, clock: Duration) -> Self {
        let (own, other) = (place_of(from), place_of(to));
        Self::Walking {
            errand: Errand::Deliver { to },
            walk: Walk::new(
                Route::between((&own, own.chair), (&other, other.visitor)),
                clock,
            ),
        }
    }

    pub(super) fn leave(role: Role, clock: Duration) -> Self {
        let own = place_of(role);
        Self::Walking {
            errand: Errand::Leave,
            walk: Walk::new(Route::to_the_corridor(&own, own.by_the_window), clock),
        }
    }

    fn enter(role: Role, clock: Duration) -> Self {
        let own = place_of(role);
        Self::Walking {
            errand: Errand::Enter,
            walk: Walk::new(
                Route::to_the_corridor(&own, own.by_the_window).reversed(),
                clock,
            ),
        }
    }

    fn go_back(role: Role, from: Role, clock: Duration) -> Self {
        let (own, other) = (place_of(role), place_of(from));
        Self::Walking {
            errand: Errand::Return { from },
            walk: Walk::new(
                Route::between((&other, other.visitor), (&own, own.chair)),
                clock,
            ),
        }
    }

    /// The activity of `role` at that moment, after every one that already ended. `None` when nothing is left:
    /// the person is at the own desk, or left the office. With balloons, who takes the sheet to somebody also talks.
    pub(super) fn at(self, role: Role, clock: Duration, has_balloons: bool) -> Option<Self> {
        let mut current = self;
        while current.end() <= clock {
            current = current.next(role, has_balloons)?;
        }
        Some(current)
    }

    fn end(&self) -> Duration {
        match self {
            Self::Building { since } | Self::TakingApart { since } => {
                *since + PIECE_TIME * Piece::COUNT
            }
            Self::Walking { walk, .. } => walk.end(),
            Self::HandingOver { until, .. } => *until,
        }
    }

    fn next(&self, role: Role, has_balloons: bool) -> Option<Self> {
        let end = self.end();
        match self {
            Self::Building { .. } => Some(Self::enter(role, end)),
            Self::HandingOver { to, .. } => Some(Self::go_back(role, *to, end)),
            Self::Walking { errand, .. } => match errand {
                Errand::Deliver { to } => Some(Self::HandingOver {
                    to: *to,
                    since: end,
                    until: end
                        + if has_balloons {
                            CONVERSATION_TIME
                        } else {
                            HANDING_OVER_TIME
                        },
                }),
                Errand::Leave => Some(Self::TakingApart { since: end }),
                Errand::Enter | Errand::Return { .. } => None,
            },
            Self::TakingApart { .. } => None,
        }
    }

    /// Somebody else in whose place this happens.
    pub(super) fn visited(&self) -> Option<Role> {
        match self {
            Self::Walking {
                errand: Errand::Deliver { to: other } | Errand::Return { from: other },
                ..
            }
            | Self::HandingOver { to: other, .. } => Some(*other),
            _ => None,
        }
    }

    /// Nobody talks to an empty chair. A messenger waits for a listener who already comes back, and only leaves the sheet
    /// there when the listener went somewhere else.
    pub(super) fn talk_later_or_never(&mut self, is_coming_back: bool, clock: Duration) {
        let Self::HandingOver { since, until, .. } = self else {
            return;
        };
        if is_coming_back {
            *until = clock + until.saturating_sub(*since);
            *since = clock;
        } else {
            *until = (*until).min(clock.max(*since + HANDING_OVER_TIME));
        }
    }

    pub(super) fn is_coming_back(&self) -> bool {
        matches!(
            self,
            Self::Walking {
                errand: Errand::Return { .. },
                ..
            }
        )
    }

    /// Makes a messenger who still has the sheet faster. It does nothing to anybody else.
    pub(super) fn hurry(&mut self, clock: Duration) {
        if let Self::Walking {
            errand: Errand::Deliver { .. },
            walk,
        } = self
        {
            walk.hurry(clock);
        }
    }

    /// How many pieces of the own room can be seen.
    pub(super) fn pieces(&self, clock: Duration) -> u32 {
        let changed = |since: Duration| {
            let pieces = clock.saturating_sub(since).as_nanos() / PIECE_TIME.as_nanos();
            u32::try_from(pieces).unwrap_or(u32::MAX).saturating_add(1)
        };
        match self {
            Self::Building { since } => changed(*since).min(Piece::COUNT),
            Self::TakingApart { since } => Piece::COUNT.saturating_sub(changed(*since)),
            Self::Walking { .. } | Self::HandingOver { .. } => Piece::COUNT,
        }
    }
}
