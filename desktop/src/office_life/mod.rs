//! The living office: who is where, what each one does, who walks with a sheet to whom, and the sky.
//!
//! It is only a decoration over what is true. It receives the facts and the time, and says what to draw. There
//! is no Bevy, egui, image or clock here, and nothing here changes the state of the office.
//!
//! The one who draws keeps an [`OfficeLife`] and calls [`update`](OfficeLife::update) in every frame:
//!
//! ```text
//! let scene = life.update(OfficeFacts::of(&office, Timestamp::now()), &Moment { now, time_of_day, is_minimized, is_stopped_for_now });
//! // draw the scene, and draw again after scene.next_frame
//! ```

mod activity;
mod balloons;
mod break_spots;
mod code_in_a_text;
mod common_area;
mod facts;
mod floor_plan;
mod furniture;
mod look;
mod ordinary_words;
mod rhythm;
mod room_work;
mod scene;
mod sky;
mod street_life;
mod street_plan;
#[cfg(test)]
mod tests;
mod words;

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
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
pub use scene::{Balloon, Character, Door, Entrance, Occupancy, Room, Scene, Spoken, Station};
pub use sky::{Sky, SkyLight, SkyPhase, SkyPoint};
pub use street_life::{
    Passer, PasserKind, SeenPart, Street, StreetLife, StreetMoment, StreetScene,
};
pub use street_plan::{
    Block, BuildingOutline, CENTRE_LINE, CROSSING, GUTTER, HORIZON, LANE, Plot, ROAD, SIDEWALK,
    StreetArea, StreetPlan, Tenant, WALKWAY, Way, building_outline, steps_of,
};
pub use words::Words;

use self::activity::Activity;
use self::balloons::Balloons;
use self::break_spots::OpenFloor;
use self::common_area::{floor_of_the_common_area, furniture};
use self::floor_plan::{Route, corridor, place_of};
use self::look::{Habit, Look};
use self::rhythm::{
    BREAK_BEAT, CELEBRATION_TIME, FAREWELL_TIME, GAP_AT_THE_DOOR, GOODBYE_TIME, LONGEST_WALK,
    SHORTEST_BREAK, STEP_TIME,
};
use self::room_work::RoomWork;
use self::scene::{RoomNow, draw};
use crate::office_state::{OfficeState, OutcomeKind};

/// In tiles from the door of who has it. Nobody crosses a large office for a coffee: there is one closer.
const FARTHEST_BREAK: u32 = 40;

/// When a frame is drawn.
#[derive(Debug, Clone, Copy)]
pub struct Moment {
    pub now: Instant,
    /// The one of the computer, in its own time zone. Only the sky uses it.
    pub time_of_day: Time,
    pub is_minimized: bool,
    /// The office stands still only until the user is back, and then goes on: nobody leaves or disappears because of it. The
    /// facts tell of less movement meanwhile, which by itself is a choice of the user that does not end.
    pub is_stopped_for_now: bool,
}

/// What the scene remembers between two frames: who is in the office and what they do besides their work, which rooms are
/// built, since when they celebrate or have nothing to do, and the facts of the frame before, because a movement starts when a
/// fact changes.
#[derive(Debug, Default)]
pub struct OfficeLife {
    /// `None` before the first frame, so that nobody moves because the program opened.
    facts: Option<OfficeFacts>,
    last_frame: Option<Instant>,
    /// The time that passed since the first frame. It never goes back, even if the given one does.
    clock: Duration,
    /// Who is in the office. The orchestrator always is.
    people: HashMap<Role, Activity>,
    works: HashMap<Role, RoomWork>,
    celebrating_since: Option<Duration>,
    /// Since when no run goes on and the user can see the window.
    quiet_since: Option<Duration>,
    /// In the frame before.
    was_minimized: bool,
    was_stopped_for_now: bool,
    /// The last time when somebody could get up for a break, in beats.
    last_break_beat: u128,
    balloons: Balloons,
}

impl OfficeLife {
    /// Reads what the agents told since the last time, for the balloons of the next [`update`](Self::update). Without it
    /// nobody has words.
    pub fn listen(&mut self, office: &OfficeState) {
        self.balloons.listen(office);
    }

    /// What to draw now. The facts count at once: a person whose situation changed is at the own desk in this same frame,
    /// wherever they were walking, except who begins to work, who may still have to get there.
    pub fn update(&mut self, facts: OfficeFacts, moment: &Moment) -> Scene {
        self.advance(moment.now);
        if let Some(before) = self.facts.take() {
            self.follow_rooms(&before, &facts);
            self.follow_situations(&before, &facts);
            self.follow_outcome(&before, &facts);
            self.correct_walks(&facts);
            self.follow_the_end(&facts, moment);
            self.start_breaks(&facts);
            if facts.has_balloons {
                self.correct_talks();
            }
        } else {
            self.people = facts
                .roles()
                .filter(|role| {
                    *role == Role::Orchestrator
                        || facts.situation_of(*role) != Some(Situation::Waiting)
                })
                .map(|role| (role, Activity::AtTheDesk))
                .collect();
        }
        if facts.has_less_movement {
            self.end_every_movement();
            if moment.is_stopped_for_now {
                self.call_back_who_leaves(&facts);
            } else {
                self.people.retain(|_, activity| !activity.is_leaving());
                self.works.clear();
            }
        }
        let mut scene = self.draw(&facts, moment.time_of_day);
        let next_balloon = self
            .balloons
            .put_in(&mut scene, &facts, &self.people, self.clock);
        scene.next_frame = self.next_frame(&scene, &facts, moment, next_balloon);
        self.facts = Some(facts);
        self.was_minimized = moment.is_minimized;
        self.was_stopped_for_now = moment.is_stopped_for_now;
        scene
    }

    fn advance(&mut self, now: Instant) {
        let last = self.last_frame.replace(now).unwrap_or(now);
        let passed = now.saturating_duration_since(last);
        self.clock = self.clock.saturating_add(passed);
        let clock = self.clock;
        if self.was_stopped_for_now {
            self.put_off_the_farewell(passed);
        }
        let has_balloons = self.facts.as_ref().is_some_and(|facts| facts.has_balloons);
        self.people = mem::take(&mut self.people)
            .into_iter()
            .filter_map(|(role, activity)| Some((role, activity.at(role, clock, has_balloons)?)))
            .collect();
        self.works.retain(|_, work| work.end() > clock);
    }

    /// Except of who leaves.
    fn end_every_movement(&mut self) {
        self.celebrating_since = None;
        for activity in self.people.values_mut() {
            if !activity.is_leaving() {
                *activity = Activity::AtTheDesk;
            }
        }
    }

    /// Who was leaving is at the own desk again. Only who has no room in the team anymore still leaves, from the
    /// beginning: they stand in the old room, which waits for them, until some time after the stop.
    fn call_back_who_leaves(&mut self, facts: &OfficeFacts) {
        let rooms: HashSet<Role> = facts.rooms().into_iter().collect();
        for (role, activity) in &mut self.people {
            if rooms.contains(role) {
                *activity = Activity::AtTheDesk;
            }
        }
        let first = self
            .people
            .values()
            .filter_map(Activity::start_of_leaving)
            .min();
        self.works
            .retain(|_, work| first.is_some() && matches!(work, RoomWork::TakingApart { .. }));
        if let Some(first) = first {
            self.put_off_the_farewell((self.clock + FAREWELL_TIME).saturating_sub(first));
        }
    }

    /// Everybody who leaves goes that much later, still one after the other, and the rooms wait for the last one.
    fn put_off_the_farewell(&mut self, by: Duration) {
        for activity in self.people.values_mut() {
            activity.leave_later(by);
        }
        let everybody_is_gone = self
            .people
            .values()
            .filter_map(Activity::end_of_leaving)
            .max();
        if let Some(since) = everybody_is_gone {
            for work in self.works.values_mut() {
                *work = RoomWork::TakingApart { since };
            }
        }
    }

    /// There is always one free room on each side. When somebody gets it, the next one is built, and when a role leaves the
    /// team the last one is taken apart. The facts only tell how many roles there are, so the others keep their places.
    ///
    /// Who is leaving goes on to the end of the way. For that the building may only grow meanwhile: a room is taken apart
    /// after the last one of them is gone.
    fn follow_rooms(&mut self, before: &OfficeFacts, now: &OfficeFacts) {
        let (rooms_before, rooms_now) = (before.rooms(), now.rooms());
        if rooms_before == rooms_now {
            return;
        }
        let clock = self.clock;
        let end_of_the_corridor = now.end_of_the_corridor();
        self.people = mem::take(&mut self.people)
            .into_iter()
            .map(|(role, activity)| {
                let activity = activity.with_a_longer_corridor(end_of_the_corridor, clock);
                (role, activity)
            })
            .collect();
        let everybody_is_gone = self
            .people
            .values()
            .filter_map(Activity::end_of_leaving)
            .fold(clock, Duration::max);
        for role in rooms_now.iter().filter(|role| !rooms_before.contains(role)) {
            let work = self.works.remove(role);
            if !work.is_some_and(|work| work.has_not_begun(clock)) {
                self.works
                    .insert(*role, RoomWork::Building { since: clock });
            }
        }
        for role in rooms_before.iter().filter(|role| !rooms_now.contains(role)) {
            let work = self.works.remove(role);
            let is_a_beginning = matches!(work, Some(RoomWork::Building { .. }));
            if !is_a_beginning || everybody_is_gone > clock {
                let since = everybody_is_gone;
                self.works.insert(*role, RoomWork::TakingApart { since });
            }
        }
        // The door to the street and the furniture of everybody may be somewhere else now.
        self.people
            .retain(|role, activity| rooms_now.contains(role) || activity.is_leaving());
        for activity in self.people.values_mut() {
            if activity.is_in_the_part_of_everybody() {
                *activity = Activity::AtTheDesk;
            }
        }
    }

    /// Who begins to work comes to the own desk, and who has something to tell the user is there at once. One who just
    /// finished takes the work to the next one, walking from wherever they are. That is only while the run goes on: after it,
    /// nobody waits for a sheet.
    fn follow_situations(&mut self, before: &OfficeFacts, now: &OfficeFacts) {
        for role in now.roles() {
            let Some(new) = now.situation_of(role) else {
                continue;
            };
            let old = before.situation_of(role).unwrap_or(Situation::Waiting);
            if old == new {
                continue;
            }
            match new {
                // Another run: who is here waits for it, maybe on a break.
                Situation::Waiting => {
                    let clock = self.clock;
                    if let Some(activity) = self.people.get_mut(&role)
                        && activity.receiver().is_some()
                    {
                        *activity = activity.clone().called_to_work(role, clock);
                    }
                }
                Situation::Working | Situation::Reading => self.call_to_work(role, now),
                Situation::Finished
                    if now.is_running
                        && let Some(to) = now.next_after(role)
                        && now.situation_of(to).is_some_and(can_receive) =>
                {
                    self.send_with_the_sheet(role, to);
                }
                Situation::Finished if self.people.contains_key(&role) => {
                    self.call_to_work(role, now);
                }
                _ => {
                    self.people.insert(role, Activity::AtTheDesk);
                }
            }
        }
    }

    /// Who was not in the office did everything between two frames, and starts at the own desk.
    fn send_with_the_sheet(&mut self, role: Role, to: Role) {
        let activity = self.people.remove(&role).unwrap_or(Activity::AtTheDesk);
        let activity = activity.with_the_sheet_for(to, role, self.clock);
        self.people.insert(role, activity);
    }

    fn call_to_work(&mut self, role: Role, now: &OfficeFacts) {
        let clock = self.clock;
        let activity = if let Some(activity) = self.people.remove(&role) {
            activity.called_to_work(role, clock)
        } else {
            let last_one = self
                .people
                .values()
                .filter_map(Activity::time_of_coming)
                .max();
            let since = last_one
                .map_or(clock, |last| last + GAP_AT_THE_DOOR)
                .max(self.end_of_the_works());
            let step = step_to_the_street(now);
            Activity::enter(role, now.end_of_the_corridor(), step, since)
        };
        self.people.insert(role, activity);
    }

    /// The door has its place only when no room is built or taken apart anymore.
    fn end_of_the_works(&self) -> Duration {
        let ends = self.works.values().map(|work| work.end());
        ends.fold(self.clock, Duration::max)
    }

    fn follow_outcome(&mut self, before: &OfficeFacts, now: &OfficeFacts) {
        if before.outcome == now.outcome {
            return;
        }
        self.celebrating_since = (now.outcome == Some(OutcomeKind::Approved)).then_some(self.clock);
        // The end is of everybody, so who has a break comes back for it.
        if now.outcome.is_some() {
            let clock = self.clock;
            self.people = mem::take(&mut self.people)
                .into_iter()
                .map(|(role, activity)| {
                    let comes_back = activity.spot().is_some();
                    let next = if comes_back {
                        activity.called_to_work(role, clock)
                    } else {
                        activity
                    };
                    (role, next)
                })
                .collect();
        }
        if now.outcome == Some(OutcomeKind::Rejected)
            && let Some(reviewer) = now.rejected_by.first().copied().map(Role::Reviewer)
            && now.situation_of(reviewer) == Some(Situation::Finished)
        {
            self.send_with_the_sheet(reviewer, now.last_implementer());
        }
    }

    /// Who is with somebody that left the team, whose room goes away, is at the own desk again. Who walks to a locked room
    /// turns around, and a messenger whose sheet is late hurries.
    fn correct_walks(&mut self, now: &OfficeFacts) {
        let clock = self.clock;
        for (role, activity) in &mut self.people {
            let is_gone = |other| now.situation_of(other).is_none();
            if activity.visited().is_some_and(is_gone) {
                *activity = Activity::AtTheDesk;
            }
            let Some(to) = activity.receiver() else {
                continue;
            };
            let situation = now.situation_of(to);
            // The rejected work goes back after the end of the run, and nobody waits for it.
            let is_rejection = matches!(role, Role::Reviewer(_));
            if !is_rejection && (!now.is_running || situation != Some(Situation::Waiting)) {
                activity.hurry(clock);
            }
            if situation == Some(Situation::OutOfWeeklyUsage) {
                *activity = activity.clone().called_to_work(*role, clock);
            }
        }
    }

    /// For the messengers whose listener is not at the own desk.
    fn correct_talks(&mut self) {
        let who = |does_it: fn(&Activity) -> bool| -> HashSet<Role> {
            let people = self.people.iter();
            people
                .filter(|(_, activity)| does_it(activity))
                .map(|(role, _)| *role)
                .collect()
        };
        let at_the_desk = who(|activity| *activity == Activity::AtTheDesk);
        let coming = who(Activity::is_coming_to_the_desk);
        for activity in self.people.values_mut() {
            if let Some(listener) = activity.visited()
                && !at_the_desk.contains(&listener)
            {
                activity.talk_later_or_never(coming.contains(&listener), self.clock);
            }
        }
    }

    /// Some time after the end of a run, everybody who waits for nothing says goodbye and leaves, one after the other. The
    /// time does not pass while nobody can see the window, or while the office is stopped for now: the user would only find
    /// an empty office.
    ///
    /// All of them have the same pace, and each one gets up at the moment that lets them go through the door some time after
    /// the one before. So nobody covers another one on the way there either. The ones who sit closer to it go first.
    fn follow_the_end(&mut self, now: &OfficeFacts, moment: &Moment) {
        let clock = self.clock;
        if now.is_running {
            self.quiet_since = None;
            return;
        }
        let quiet_since = *self.quiet_since.get_or_insert(clock);
        // The clock went on until this frame, also when it is the first one that is seen again.
        let waits = moment.is_minimized || moment.is_stopped_for_now;
        if waits || self.was_minimized || self.was_stopped_for_now {
            self.quiet_since = Some(clock);
            return;
        }
        let is_over = clock >= quiet_since + FAREWELL_TIME;
        let mut who = now.rooms();
        who.retain(|role| {
            // Also somebody whose role left the team, who waits for nothing.
            let is_out_of_the_team = now.situation_of(*role).is_none();
            !now.has_to_stay(*role)
                && (is_over || is_out_of_the_team)
                && self.people.get(role) == Some(&Activity::AtTheDesk)
        });
        if who.is_empty() {
            return;
        }
        let step = step_to_the_street(now);
        let mut ways: Vec<(Duration, Role, Route)> = who
            .into_iter()
            .map(|role| {
                let own = place_of(role);
                let end = now.end_of_the_corridor();
                let way = Route::to_the_street(&own, own.by_the_window, end);
                (way.time_to_the_door(step), role, way)
            })
            .collect();
        ways.sort_by_key(|(time, ..)| *time);
        let last_one = self
            .people
            .values()
            .filter_map(Activity::time_at_the_door)
            .max();
        let mut next = last_one
            .map_or(clock, |last| last + GAP_AT_THE_DOOR)
            .max(self.end_of_the_works());
        for (time, role, way) in ways {
            let since = next.saturating_sub(time).max(clock + GOODBYE_TIME);
            self.people.insert(role, Activity::leave(way, step, since));
            next = since + time + GAP_AT_THE_DOOR;
        }
    }

    /// Once in a while somebody who only waits goes for a coffee, to a chair or to look at something, and comes back. It
    /// looks like chance, and it is always the same for the same person and moment.
    fn start_breaks(&mut self, now: &OfficeFacts) {
        let beat = self.clock.as_nanos() / BREAK_BEAT.as_nanos();
        if mem::replace(&mut self.last_break_beat, beat) == beat || !self.works.is_empty() {
            return;
        }
        let who: Vec<(Role, usize)> = now
            .roles()
            .filter(|role| self.may_have_a_break(*role, now))
            .map(|role| (role, chance_of(role, beat)))
            .filter(|(_, chance)| chance % 4 == 0)
            .collect();
        if who.is_empty() {
            return;
        }
        let (width, depth) = (now.end_of_the_corridor(), now.end_of_the_reviews());
        let common_area = floor_of_the_common_area(width, depth);
        let furniture = furniture(common_area, false);
        let floor = OpenFloor::of(corridor(width, depth), common_area, &furniture);
        let mut spots = floor.spots(&furniture);
        let taken: HashSet<Tile> = self.people.values().filter_map(Activity::spot).collect();
        spots.retain(|spot| !taken.contains(&spot.at));
        for (role, chance) in who {
            let own = place_of(role);
            let situation = now.situation_of(role).unwrap_or(Situation::Waiting);
            let from = Look::of(situation, &own, Habit::usual(role), false).at;
            let to_the_corridor = Route::to_the_corridor(&own, from);
            let Some(door) = to_the_corridor.last() else {
                continue;
            };
            let near: Vec<usize> = (0..spots.len())
                .filter(|index| spots[*index].at.steps_from(door) <= FARTHEST_BREAK)
                .collect();
            if near.is_empty() {
                continue;
            }
            let spot = spots.swap_remove(near[chance / 4 % near.len()]);
            let Some(way) = floor.way_to(door, &spot) else {
                continue;
            };
            let time = SHORTEST_BREAK + REST_BEAT * u32::try_from(chance % 7).unwrap_or_default();
            let until = self.clock + time;
            let way = to_the_corridor.then(way);
            let activity = Activity::take_a_break(way, spot, until, self.clock);
            self.people.insert(role, activity);
        }
    }

    /// The orchestrator only while the others work: at any other time the user may want to tell them something.
    fn may_have_a_break(&self, role: Role, now: &OfficeFacts) -> bool {
        let is_idle = matches!(
            now.situation_of(role),
            Some(Situation::Waiting | Situation::Finished)
        );
        let is_free = now.is_running || (role != Role::Orchestrator && now.has_to_stay(role));
        is_idle && is_free && self.people.get(&role) == Some(&Activity::AtTheDesk)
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
        let mut roles = facts.rooms();
        let mut taken_apart: Vec<Role> = self
            .works
            .keys()
            .copied()
            .filter(|role| !roles.contains(role))
            .collect();
        taken_apart.sort_by_key(|role| match role {
            Role::Orchestrator => (0, 0),
            Role::Implementer(number) => (1, *number),
            Role::Reviewer(number) => (2, *number),
        });
        roles.extend(taken_apart);
        let rooms: Vec<RoomNow> = roles
            .into_iter()
            .map(|role| RoomNow {
                role,
                situation: facts.situation_of(role),
                activity: self.people.get(&role),
                work: self.works.get(&role).copied(),
                habit: if facts.has_less_movement {
                    Habit::usual(role)
                } else {
                    Habit::of(role, clock)
                },
                is_celebrating,
            })
            .collect();
        draw(&rooms, clock, Sky::at(sky_time))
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
        if !self.works.is_empty() || self.people.values().any(Activity::is_moving) {
            return Some(FRAME);
        }
        let next = scene
            .characters
            .iter()
            .map(|character| character.pose.beat())
            .chain([REST_BEAT])
            .map(|beat| self.until_next(beat))
            // Without it the first steps of the way back would be over before anybody sees them.
            .chain(
                self.people
                    .values()
                    .filter_map(Activity::end_of_the_break)
                    .map(|end| end.saturating_sub(self.clock)),
            )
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

/// For one tile of the building, on the way in and on the way out. It is the one of who sits farthest from the door, for
/// everybody: with the same pace nobody catches up with the one before.
fn step_to_the_street(facts: &OfficeFacts) -> Duration {
    let the_farthest = [
        Role::Implementer(1),
        Role::Reviewer(facts.reviewers.len() + 1),
    ];
    the_farthest
        .into_iter()
        .map(|role| {
            let own = place_of(role);
            Route::to_the_street(&own, own.chair, facts.end_of_the_corridor())
                .step_within(LONGEST_WALK)
        })
        .fold(STEP_TIME, Duration::min)
}

fn chance_of(role: Role, beat: u128) -> usize {
    let mut hasher = DefaultHasher::new();
    (role, beat).hash(&mut hasher);
    usize::try_from(hasher.finish() % 1_000_003).unwrap_or_default()
}

/// Whether taking the work to somebody still means something. With many events in one frame, the next one may
/// already have ended too.
fn can_receive(situation: Situation) -> bool {
    matches!(
        situation,
        Situation::Waiting | Situation::Working | Situation::Reading | Situation::NeedsYou
    )
}
