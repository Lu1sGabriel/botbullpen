//! The living office: who is where, what each one does, who walks with a sheet to whom, and the sky.
//!
//! It is only a decoration over what is true. It receives the facts and the time, and says what to draw. There
//! is no Bevy, egui, image or clock here, and nothing here changes the state of the office.
//!
//! The one who draws keeps an [`OfficeLife`] and calls [`update`](OfficeLife::update) in every frame:
//!
//! ```text
//! let scene = life.update(OfficeFacts::of(&office, Timestamp::now()), &Moment { now, time_of_day, is_minimized });
//! // draw the scene, and draw again after scene.next_frame
//! ```

mod activity;
mod balloons;
mod code_in_a_text;
mod common_area;
mod facts;
mod floor_plan;
mod furniture;
mod look;
mod ordinary_words;
mod rhythm;
mod scene;
mod sky;
mod street_life;
mod street_plan;
#[cfg(test)]
mod tests;
mod words;

use std::collections::HashMap;
use std::mem;
use std::time::{Duration, Instant};

use botbullpen::orchestration::Role;
use jiff::civil::{Time, time};

pub use common_area::{Area, AreaKind};
pub use facts::{OfficeFacts, Situation};
pub use floor_plan::{Direction, GridPoint, GridRect, RoomKind, Tile, Window};
pub use furniture::{Object, ObjectKind, Screen};
pub use look::Pose;
pub use rhythm::{FRAME, REST_BEAT};
pub use scene::{Balloon, Character, Door, Entrance, Room, Scene, Spoken, Station};
pub use sky::{Sky, SkyLight, SkyPhase, SkyPoint};
pub use street_life::{
    Passer, PasserKind, Street, StreetLife, StreetMoment, StreetScene, ViewOfTheStreet,
};
pub use street_plan::{
    Block, BuildingOutline, CENTRE_LINE, CROSSING, GUTTER, HORIZON, LANE, Plot, ROAD, SIDEWALK,
    StreetArea, StreetPlan, Tenant, WALKWAY, Way, building_outline,
};
pub use words::Words;

use self::activity::Activity;
use self::balloons::Balloons;
use self::look::Habit;
use self::rhythm::CELEBRATION_TIME;
use self::scene::{Occupant, draw};
use crate::office_state::{OfficeState, OutcomeKind};

/// When a frame is drawn.
#[derive(Debug, Clone, Copy)]
pub struct Moment {
    pub now: Instant,
    /// The one of the computer, in its own time zone. Only the sky uses it.
    pub time_of_day: Time,
    pub is_minimized: bool,
}

/// What the scene remembers between two frames: only who is not at the own desk, since when they celebrate, and
/// the facts of the frame before, because a movement starts when a fact changes.
#[derive(Debug, Default)]
pub struct OfficeLife {
    /// `None` before the first frame, so that nobody moves because the program opened.
    facts: Option<OfficeFacts>,
    last_frame: Option<Instant>,
    /// The time that passed since the first frame. It never goes back, even if the given one does.
    clock: Duration,
    /// Who is not here is at the own desk, or is not in the office.
    activities: HashMap<Role, Activity>,
    celebrating_since: Option<Duration>,
    balloons: Balloons,
}

impl OfficeLife {
    /// Reads what the agents told since the last time, for the balloons of the next [`update`](Self::update). Without it
    /// nobody has words.
    pub fn listen(&mut self, office: &OfficeState) {
        self.balloons.listen(office);
    }

    /// What to draw now. The facts count at once: a person whose situation changed is at the own desk in this
    /// same frame, wherever they were walking.
    pub fn update(&mut self, facts: OfficeFacts, moment: &Moment) -> Scene {
        self.advance(moment.now);
        if facts.has_less_movement {
            self.activities.clear();
            self.celebrating_since = None;
        } else if let Some(before) = self.facts.take() {
            self.follow_team(&before, &facts);
            self.follow_situations(&before, &facts);
            self.follow_outcome(&before, &facts);
            self.correct_walks(&facts);
            if facts.has_balloons {
                self.correct_talks();
            }
        }
        let mut scene = self.draw(&facts, moment.time_of_day);
        let next_balloon = self
            .balloons
            .put_in(&mut scene, &facts, &self.activities, self.clock);
        scene.next_frame = self.next_frame(&scene, &facts, moment, next_balloon);
        self.facts = Some(facts);
        scene
    }

    fn advance(&mut self, now: Instant) {
        let last = self.last_frame.replace(now).unwrap_or(now);
        self.clock = self
            .clock
            .saturating_add(now.saturating_duration_since(last));
        let has_balloons = self.facts.as_ref().is_some_and(|facts| facts.has_balloons);
        self.activities = mem::take(&mut self.activities)
            .into_iter()
            .filter_map(|(role, activity)| {
                Some((role, activity.at(role, self.clock, has_balloons)?))
            })
            .collect();
    }

    /// Builds the room of who is new, and takes apart the one of who left. The facts only tell how many there
    /// are, so the last room is the one that goes away, and the others keep their places.
    fn follow_team(&mut self, before: &OfficeFacts, now: &OfficeFacts) {
        let clock = self.clock;
        for role in now.roles() {
            if before.situation_of(role).is_some() {
                continue;
            }
            // Another one with the same number may still be on the way out.
            self.activities.remove(&role);
            // Somebody who already works is not kept out by a room that is being built.
            if now.situation_of(role) == Some(Situation::Waiting) {
                self.activities
                    .insert(role, Activity::Building { since: clock });
            }
        }
        for role in before.roles() {
            if now.situation_of(role).is_none() {
                let was_building = matches!(
                    self.activities.remove(&role),
                    Some(Activity::Building { .. })
                );
                if !was_building {
                    self.activities.insert(role, Activity::leave(role, clock));
                }
            }
        }
    }

    /// A person whose situation changed is at the own desk at once, and one who just finished takes the work to
    /// the next one. That is only while the run goes on: after it, nobody waits for a sheet.
    fn follow_situations(&mut self, before: &OfficeFacts, now: &OfficeFacts) {
        for role in now.roles() {
            let situation = now.situation_of(role);
            if before
                .situation_of(role)
                .is_none_or(|old| Some(old) == situation)
            {
                continue;
            }
            self.activities.remove(&role);
            if now.is_running
                && situation == Some(Situation::Finished)
                && let Some(to) = now.next_after(role)
                && now.situation_of(to).is_some_and(can_receive)
            {
                self.activities
                    .insert(role, Activity::deliver(role, to, self.clock));
            }
        }
    }

    fn follow_outcome(&mut self, before: &OfficeFacts, now: &OfficeFacts) {
        if before.outcome == now.outcome {
            return;
        }
        self.celebrating_since = (now.outcome == Some(OutcomeKind::Approved)).then_some(self.clock);
        if now.outcome == Some(OutcomeKind::Rejected)
            && let Some(reviewer) = now.rejected_by.map(Role::Reviewer)
            && now.situation_of(reviewer) == Some(Situation::Finished)
        {
            let work = Activity::deliver(reviewer, now.last_implementer(), self.clock);
            self.activities.insert(reviewer, work);
        }
    }

    /// Who walks to somebody that is not there anymore, or into a locked room, is at the own desk again. A
    /// messenger whose sheet is late hurries.
    fn correct_walks(&mut self, now: &OfficeFacts) {
        let clock = self.clock;
        self.activities.retain(|role, activity| {
            let Some(other) = activity.visited() else {
                return true;
            };
            let situation = now.situation_of(other);
            // The rejected work goes back after the end of the run, and nobody waits for it.
            let is_rejection = matches!(role, Role::Reviewer(_));
            if !is_rejection && (!now.is_running || situation != Some(Situation::Waiting)) {
                activity.hurry(clock);
            }
            situation.is_some_and(|situation| situation != Situation::OutOfWeeklyUsage)
        });
    }

    /// For the messengers whose listener is not at the own desk.
    fn correct_talks(&mut self) {
        let away: HashMap<Role, bool> = self
            .activities
            .iter()
            .map(|(role, activity)| (*role, activity.is_coming_back()))
            .collect();
        for activity in self.activities.values_mut() {
            let listener = activity.visited().and_then(|to| away.get(&to));
            if let Some(is_coming_back) = listener {
                activity.talk_later_or_never(*is_coming_back, self.clock);
            }
        }
    }

    fn draw(&self, facts: &OfficeFacts, time_of_day: Time) -> Scene {
        // With less movement, no animation leaves its first frame, and the sky moves once in a minute.
        let (clock, sky_time) = if facts.has_less_movement {
            let minute = time(time_of_day.hour(), time_of_day.minute(), 0, 0);
            (Duration::ZERO, minute)
        } else {
            (self.clock, time_of_day)
        };
        let is_celebrating = self
            .celebrating_since
            .is_some_and(|since| self.clock < since + CELEBRATION_TIME);
        let mut leaving: Vec<Role> = self
            .activities
            .keys()
            .copied()
            .filter(|role| facts.situation_of(*role).is_none())
            .collect();
        leaving.sort_by_key(|role| match role {
            Role::Orchestrator => (0, 0),
            Role::Implementer(number) => (1, *number),
            Role::Reviewer(number) => (2, *number),
        });
        let occupants: Vec<Occupant> = facts
            .roles()
            .chain(leaving)
            .map(|role| Occupant {
                role,
                situation: facts.situation_of(role),
                activity: self.activities.get(&role),
                habit: if facts.has_less_movement {
                    Habit::Stand
                } else {
                    Habit::of(role, clock)
                },
                is_celebrating,
            })
            .collect();
        draw(&occupants, clock, Sky::at(sky_time))
    }

    /// When something of the scene changes by itself. It is never sooner than a [`FRAME`], also when the last
    /// frame came a little before its time.
    fn next_frame(
        &self,
        scene: &Scene,
        facts: &OfficeFacts,
        moment: &Moment,
        next_balloon: Option<Duration>,
    ) -> Option<Duration> {
        if moment.is_minimized {
            return None;
        }
        if facts.has_less_movement {
            let second = moment.time_of_day.second().unsigned_abs();
            let next_minute = Duration::from_secs(60 - u64::from(second));
            let next = next_balloon.map_or(next_minute, |next| next.min(next_minute));
            return Some(next.max(FRAME));
        }
        if !self.activities.is_empty() {
            return Some(FRAME);
        }
        let next = scene
            .characters
            .iter()
            .map(|character| character.pose.beat())
            .chain([REST_BEAT])
            .map(|beat| self.until_next(beat))
            .chain(next_balloon)
            .min()
            .unwrap_or(REST_BEAT);
        Some(next.max(FRAME))
    }

    fn until_next(&self, beat: Duration) -> Duration {
        let passed = self.clock.as_nanos() % beat.as_nanos();
        beat.saturating_sub(Duration::from_nanos(
            u64::try_from(passed).unwrap_or_default(),
        ))
    }
}

/// Whether taking the work to somebody still means something. With many events in one frame, the next one may
/// already have ended too.
fn can_receive(situation: Situation) -> bool {
    matches!(
        situation,
        Situation::Waiting | Situation::Working | Situation::Reading | Situation::NeedsYou
    )
}
