//! What somebody who is in the office does: to be at the own desk, to walk, to deliver a sheet, or to have a break.
//!
//! An activity knows when it ends and what comes after it, so that an hour with the window minimized goes through all of
//! them at once. Every one of them ends by itself, at the own desk or outside.

use std::time::Duration;

use botbullpen::orchestration::Role;

use super::break_spots::Spot;
use super::floor_plan::{Direction, GridPoint, Route, Tile, place_of};
use super::rhythm::{CONVERSATION_TIME, HANDING_OVER_TIME, HURRY, LONGEST_WALK};

/// The times are the ones of the clock of the office. Somebody without an activity is not in the office.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Activity {
    /// In the own part of the office. The situation tells what they do there.
    AtTheDesk,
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
    OnABreak {
        spot: Spot,
        since: Duration,
        until: Duration,
        /// From the own desk to there.
        way: Route,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Errand {
    /// From the street to the own desk.
    Enter {
        /// Who finished before arriving takes the sheet to this one after that.
        then: Option<Role>,
    },
    /// Takes the sheet.
    Deliver {
        to: Role,
    },
    /// Back to the own desk, maybe out of the room of somebody.
    Return {
        from: Option<Role>,
        /// The same as for who comes in.
        then: Option<Role>,
    },
    TakeABreak {
        spot: Spot,
        until: Duration,
    },
    /// Out of the office.
    Leave,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Walk {
    route: Route,
    /// It may be a little later than now, for two people not to come through the door together.
    since: Duration,
    /// The part of the time of the route that was over at `since`.
    already_walked: Duration,
    /// For one tile of the building.
    step: Duration,
    /// How many times faster than that.
    hurry: u32,
}

impl Walk {
    pub(super) fn new(route: Route, since: Duration) -> Self {
        let step = route.step_within(LONGEST_WALK);
        Self::at_the_pace(step, route, since)
    }

    fn at_the_pace(step: Duration, route: Route, since: Duration) -> Self {
        Self {
            step,
            route,
            since,
            already_walked: Duration::ZERO,
            hurry: 1,
        }
    }

    fn walked_until(&self, clock: Duration) -> Duration {
        let passed = clock.saturating_sub(self.since);
        self.already_walked
            .saturating_add(passed.saturating_mul(self.hurry))
    }

    fn time(&self) -> Duration {
        self.route.time(self.step)
    }

    fn end(&self) -> Duration {
        self.since + self.time().saturating_sub(self.already_walked) / self.hurry
    }

    pub(super) fn has_started(&self, clock: Duration) -> bool {
        self.since <= clock
    }

    pub(super) fn position(&self, clock: Duration) -> (GridPoint, Direction) {
        self.route.after(self.walked_until(clock), self.step)
    }

    /// When who leaves goes through the door.
    fn time_at_the_door(&self) -> Duration {
        self.since + self.route.time_to_the_door(self.step)
    }

    /// Who is still in the building walks on through the new part of it. Outside, the street moves along with the
    /// building, and everybody stays at the same place of the pavement.
    fn with_a_longer_corridor(self, end_of_the_corridor: i32, clock: Duration) -> Self {
        let before = self.route.time_to_the_door(self.step);
        let is_outside = self.walked_until(clock) >= before;
        let route = self.route.with_a_longer_corridor(end_of_the_corridor);
        let longer = route.time_to_the_door(self.step).saturating_sub(before);
        Self {
            route,
            already_walked: if is_outside {
                self.already_walked + longer
            } else {
                self.already_walked
            },
            ..self
        }
    }

    fn hurry(&mut self, clock: Duration) {
        if self.hurry != HURRY {
            self.already_walked = self.walked_until(clock);
            self.since = clock;
            self.hurry = HURRY;
        }
    }

    /// From the beginning, and that much later.
    fn put_off(&mut self, by: Duration) {
        self.since += by;
        self.already_walked = Duration::ZERO;
    }

    /// From the same point, on the way back.
    fn turned_back(self, clock: Duration) -> Self {
        Self {
            already_walked: self.time().saturating_sub(self.walked_until(clock)),
            since: clock,
            route: self.route.reversed(),
            ..self
        }
    }
}

impl Activity {
    /// From the street at that moment, to the desk where the work already began. `step` is the time for one tile of the
    /// building, the same for everybody who comes in or leaves.
    pub(super) fn enter(
        role: Role,
        end_of_the_corridor: i32,
        step: Duration,
        since: Duration,
    ) -> Self {
        let own = place_of(role);
        let route = Route::to_the_street(&own, own.chair, end_of_the_corridor).reversed();
        Self::Walking {
            errand: Errand::Enter { then: None },
            walk: Walk::at_the_pace(step, route, since),
        }
    }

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

    pub(super) fn take_a_break(way: Route, spot: Spot, until: Duration, clock: Duration) -> Self {
        Self::Walking {
            errand: Errand::TakeABreak { spot, until },
            walk: Walk::new(way, clock),
        }
    }

    /// The same `step` as for who comes in.
    pub(super) fn leave(way: Route, step: Duration, since: Duration) -> Self {
        Self::Walking {
            errand: Errand::Leave,
            walk: Walk::at_the_pace(step, way, since),
        }
    }

    /// Does nothing to who is not on the way out.
    pub(super) fn with_a_longer_corridor(self, end_of_the_corridor: i32, clock: Duration) -> Self {
        match self {
            Self::Walking {
                errand: Errand::Leave,
                walk,
            } => Self::Walking {
                errand: Errand::Leave,
                walk: walk.with_a_longer_corridor(end_of_the_corridor, clock),
            },
            other => other,
        }
    }

    fn go_back(role: Role, from: Role, clock: Duration) -> Self {
        let (own, other) = (place_of(role), place_of(from));
        Self::Walking {
            errand: Errand::Return {
                from: Some(from),
                then: None,
            },
            walk: Walk::new(
                Route::between((&other, other.visitor), (&own, own.chair)),
                clock,
            ),
        }
    }

    /// Somebody who is somewhere else, and whose work began: they turn around where they are, and hurry to the chair.
    pub(super) fn called_to_work(self, role: Role, clock: Duration) -> Self {
        let chair = place_of(role).chair;
        let back = |walk: Walk, from| {
            let mut walk = walk;
            walk.hurry(clock);
            walk.route.end_at(chair);
            Self::Walking {
                errand: Errand::Return { from, then: None },
                walk,
            }
        };
        match self {
            Self::AtTheDesk => self,
            Self::Walking {
                errand: Errand::Enter { .. },
                walk,
            } => Self::Walking {
                errand: Errand::Enter { then: None },
                walk,
            },
            Self::Walking {
                errand: Errand::Return { from, .. },
                walk,
            } => back(walk, from),
            Self::Walking {
                errand: Errand::Deliver { to },
                walk,
            } => back(walk.turned_back(clock), Some(to)),
            Self::Walking {
                errand: Errand::TakeABreak { .. } | Errand::Leave,
                walk,
            } => back(walk.turned_back(clock), None),
            Self::HandingOver { to, .. } => match Self::go_back(role, to, clock) {
                Self::Walking { walk, .. } => back(walk, Some(to)),
                other => other,
            },
            Self::OnABreak { way, .. } => back(Walk::new(way.reversed(), clock), None),
        }
    }

    /// Takes the sheet to somebody. It is on the own desk, so who is somewhere else first walks there.
    pub(super) fn with_the_sheet_for(self, to: Role, role: Role, clock: Duration) -> Self {
        let then = Some(to);
        match self.called_to_work(role, clock) {
            Self::Walking {
                errand: Errand::Enter { .. },
                walk,
            } => Self::Walking {
                errand: Errand::Enter { then },
                walk,
            },
            Self::Walking {
                errand: Errand::Return { from, .. },
                walk,
            } => Self::Walking {
                errand: Errand::Return { from, then },
                walk,
            },
            _ => Self::deliver(role, to, clock),
        }
    }

    /// The activity of `role` at that moment, after every one that already ended. `None` when they left the office. With
    /// balloons, who takes the sheet to somebody also talks.
    pub(super) fn at(self, role: Role, clock: Duration, has_balloons: bool) -> Option<Self> {
        let mut current = self;
        while current.end().is_some_and(|end| end <= clock) {
            current = current.next(role, has_balloons)?;
        }
        Some(current)
    }

    /// `None` for who is at the own desk, who stays there.
    fn end(&self) -> Option<Duration> {
        match self {
            Self::AtTheDesk => None,
            Self::Walking { walk, .. } => Some(walk.end()),
            Self::HandingOver { until, .. } | Self::OnABreak { until, .. } => Some(*until),
        }
    }

    fn next(self, role: Role, has_balloons: bool) -> Option<Self> {
        let end = self.end();
        match (self, end) {
            (Self::HandingOver { to, .. }, Some(end)) => Some(Self::go_back(role, to, end)),
            (Self::OnABreak { way, .. }, Some(end)) => Some(Self::Walking {
                errand: Errand::Return {
                    from: None,
                    then: None,
                },
                walk: Walk::new(way.reversed(), end),
            }),
            (Self::Walking { errand, walk }, Some(end)) => match errand {
                Errand::Deliver { to } => Some(Self::HandingOver {
                    to,
                    since: end,
                    until: end
                        + if has_balloons {
                            CONVERSATION_TIME
                        } else {
                            HANDING_OVER_TIME
                        },
                }),
                Errand::TakeABreak { spot, until } => Some(Self::OnABreak {
                    spot,
                    since: end,
                    // A long way there does not make the break shorter than a moment.
                    until: until.max(end),
                    way: walk.route,
                }),
                Errand::Enter { then } | Errand::Return { then, .. } => {
                    Some(then.map_or(Self::AtTheDesk, |to| Self::deliver(role, to, end)))
                }
                Errand::Leave => None,
            },
            (other, _) => Some(other),
        }
    }

    /// Somebody else in whose place this happens.
    pub(super) fn visited(&self) -> Option<Role> {
        match self {
            Self::Walking {
                errand:
                    Errand::Deliver { to: other }
                    | Errand::Return {
                        from: Some(other), ..
                    },
                ..
            }
            | Self::HandingOver { to: other, .. } => Some(*other),
            _ => None,
        }
    }

    /// Who gets the sheet from them, also when they still go to the own desk for it.
    pub(super) fn receiver(&self) -> Option<Role> {
        match self {
            Self::HandingOver { to, .. }
            | Self::Walking {
                errand: Errand::Deliver { to },
                ..
            } => Some(*to),
            Self::Walking {
                errand: Errand::Enter { then } | Errand::Return { then, .. },
                ..
            } => *then,
            _ => None,
        }
    }

    /// Nobody talks to an empty chair. A messenger waits for a listener who already comes to it, and only leaves the sheet
    /// there when the listener is somewhere else.
    pub(super) fn talk_later_or_never(&mut self, is_coming: bool, clock: Duration) {
        let Self::HandingOver { since, until, .. } = self else {
            return;
        };
        if is_coming {
            *until = clock + until.saturating_sub(*since);
            *since = clock;
        } else {
            *until = (*until).min(clock.max(*since + HANDING_OVER_TIME));
        }
    }

    /// From the street or from somewhere in the office, to stay there.
    pub(super) fn is_coming_to_the_desk(&self) -> bool {
        matches!(
            self,
            Self::Walking {
                errand: Errand::Enter { then: None } | Errand::Return { then: None, .. },
                ..
            }
        )
    }

    /// Whether they are not on the way to somewhere, nor with somebody else.
    pub(super) fn is_at_rest(&self) -> bool {
        matches!(self, Self::AtTheDesk | Self::OnABreak { .. })
    }

    /// When they get up again.
    pub(super) fn end_of_the_break(&self) -> Option<Duration> {
        match self {
            Self::OnABreak { until, .. } => Some(*until),
            _ => None,
        }
    }

    pub(super) fn is_leaving(&self) -> bool {
        self.walk_out().is_some()
    }

    /// Whether every frame is another one.
    pub(super) fn is_moving(&self) -> bool {
        matches!(self, Self::Walking { .. } | Self::HandingOver { .. })
    }

    /// Whether they are on the way through the part of everybody, or have a break there. A change of the rooms moves the
    /// furniture and the door to the street, and then their way may not exist anymore.
    pub(super) fn is_in_the_part_of_everybody(&self) -> bool {
        matches!(
            self,
            Self::OnABreak { .. }
                | Self::Walking {
                    errand: Errand::Enter { .. }
                        | Errand::Return { from: None, .. }
                        | Errand::TakeABreak { .. },
                    ..
                }
        )
    }

    /// Where they have their break, or will have it: nobody else can.
    pub(super) fn spot(&self) -> Option<Tile> {
        match self {
            Self::Walking {
                errand: Errand::TakeABreak { spot, .. },
                ..
            }
            | Self::OnABreak { spot, .. } => Some(spot.at),
            _ => None,
        }
    }

    /// When this person comes or came from the street.
    pub(super) fn time_of_coming(&self) -> Option<Duration> {
        match self {
            Self::Walking {
                errand: Errand::Enter { .. },
                walk,
            } => Some(walk.since),
            _ => None,
        }
    }

    fn walk_out(&self) -> Option<&Walk> {
        match self {
            Self::Walking {
                errand: Errand::Leave,
                walk,
            } => Some(walk),
            _ => None,
        }
    }

    /// When this person gets up to go home.
    pub(super) fn start_of_leaving(&self) -> Option<Duration> {
        self.walk_out().map(|walk| walk.since)
    }

    /// Who already got up stands in the own room again. It does nothing to anybody else.
    pub(super) fn leave_later(&mut self, by: Duration) {
        if let Self::Walking {
            errand: Errand::Leave,
            walk,
        } = self
        {
            walk.put_off(by);
        }
    }

    /// When this person goes out through the door, on the way home.
    pub(super) fn time_at_the_door(&self) -> Option<Duration> {
        self.walk_out().map(Walk::time_at_the_door)
    }

    /// When nobody sees this person anymore, not even one who is called back at the last moment and hurries.
    pub(super) fn end_of_leaving(&self) -> Option<Duration> {
        self.walk_out().map(|walk| walk.end() + walk.time() / HURRY)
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
}
