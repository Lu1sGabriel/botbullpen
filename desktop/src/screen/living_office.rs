//! The life of the office inside of the window: which scene each frame shows, and when the next one is needed.
//!
//! What happens in the scene is decided in [`office_life`](crate::office_life), without a window. Here it gets the
//! facts, the hour and whether somebody can see it.

use std::time::{Duration, Instant};

use bevy::ecs::system::NonSendMarker;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy::winit::WINIT_WINDOWS;
use jiff::civil::Time;
use jiff::{Timestamp, ZonedDateTime};

use super::Office;
use super::frame_alarm::FrameAlarm;
use super::introduction_scene::facts_of;
use super::look_panel::BEAT as BEAT_OF_THE_LOOK;
use super::pixel_scene::OfficeView;
use super::program_checks::ProgramChecks;
use super::settings_saving::keep_the_settings;
use super::toasts::Toasts;
use super::when_to_animate::{Animation, WindowFacts, animation, is_covered_by};
use super::window_in_front::{place_of_monitor, window_in_front};
use super::window_rules::{Wake, follow_visibility, has_focus};
use crate::office_life::{
    Moment, OfficeFacts, OfficeLife, Scene, StreetLife, StreetMoment, StreetScene, building_outline,
};
use crate::office_state::{OfficeState, Panel, ProjectChoice};
use crate::office_style::OfficeStyle;
use crate::permission_queue::WhenToAllow;
use crate::pixel_art::TeamLooks;
use crate::settings_keeper::SettingsKeeper;

/// How long a full screen that began or ended can stay unnoticed: nothing tells the window, so it has to look.
const BETWEEN_LOOKS: Duration = Duration::from_secs(1);

/// What the sky follows. The demonstration puts its own one, to show any hour in a minute.
#[derive(Resource)]
pub struct TimeOfDay(pub Box<dyn Fn() -> Time + Send + Sync>);

impl TimeOfDay {
    /// The clock of the computer.
    #[must_use]
    pub fn of_the_computer() -> Self {
        Self(Box::new(|| ZonedDateTime::now().time()))
    }
}

#[derive(Resource, Default)]
pub(super) struct LivingOffice {
    life: OfficeLife,
    /// `None` only before the first frame.
    pub(super) scene: Option<Scene>,
    street_life: StreetLife,
    /// Around the building of the scene.
    pub(super) street: Option<StreetScene>,
    /// The other office, with invented facts, that only the introduction shows. `None` while it is not open.
    introduction: Option<OfficeOfTheIntroduction>,
    /// The one of the settings in this frame.
    pub(super) style: OfficeStyle,
    /// The ones of the settings in this frame.
    pub(super) looks: TeamLooks,
    /// Of the interface: the setting, or that the user is where nothing should move, or that nobody sees the window.
    pub(super) has_less_movement: bool,
    pub(super) next_frame: Option<Instant>,
    /// When the office of this frame was updated, before anything of it was drawn.
    updated_at: Option<Instant>,
}

impl LivingOffice {
    /// The one that the introduction shows, or else the one of the user.
    pub(super) fn shown_office(&self) -> Option<ShownOffice<'_>> {
        let (scene, street) = match &self.introduction {
            Some(introduction) => (&introduction.scene, &introduction.street),
            None => (self.scene.as_ref()?, self.street.as_ref()?),
        };
        Some(ShownOffice {
            scene,
            street,
            style: self.style,
            looks: &self.looks,
        })
    }
}

/// An office, on its street.
#[derive(Clone, Copy)]
pub(super) struct ShownOffice<'a> {
    pub(super) scene: &'a Scene,
    pub(super) street: &'a StreetScene,
    pub(super) style: OfficeStyle,
    pub(super) looks: &'a TeamLooks,
}

struct OfficeOfTheIntroduction {
    life: OfficeLife,
    scene: Scene,
    street_life: StreetLife,
    street: StreetScene,
}

impl OfficeOfTheIntroduction {
    fn follow(before: Option<Self>, facts: OfficeFacts, moment: &Moment) -> Self {
        let (mut life, mut street_life) =
            before.map_or_default(|before| (before.life, before.street_life));
        let scene = life.update(facts, moment);
        // Its picture is put together by the CPU, so nobody passes: a car would have the whole of it made again in each frame.
        let still = StreetMoment {
            now: moment.now,
            is_still: true,
            view: None,
        };
        let street = street_life.update(building_outline(&scene), &still);
        Self {
            life,
            scene,
            street_life,
            street,
        }
    }
}

/// Bevy does not tell it, so it is asked to the system. Without a window of the system, as in the tests, it stays as it
/// is.
#[derive(Resource, Default)]
pub(super) struct IsMinimized(pub(super) bool);

/// Whether a full screen of another program is over the window, as the last look at the system found.
#[derive(Resource, Default)]
pub(super) struct FullScreenOverTheWindow {
    pub(super) is_there: bool,
    looked_at: Option<Instant>,
}

impl FullScreenOverTheWindow {
    fn next_look(&self, now: Instant) -> Instant {
        self.looked_at
            .map_or(now, |looked_at| looked_at + BETWEEN_LOOKS)
    }
}

pub(super) fn add_living_office(app: &mut App, wake: Wake) {
    app.insert_resource(TimeOfDay::of_the_computer())
        .init_resource::<LivingOffice>()
        .init_resource::<OfficeView>()
        .init_resource::<IsMinimized>()
        .init_resource::<FullScreenOverTheWindow>()
        .add_systems(
            Update,
            // The scene is the one of what this frame already received.
            (
                (follow_minimized, look_for_a_full_screen).before(follow_visibility),
                live.after(follow_visibility),
            ),
        )
        // What the user saw and did in this frame may be what the next one waits for.
        .add_systems(PostUpdate, set_the_alarm.after(keep_the_settings));
    // Without another thread the window still changes with everything that happens, and only does not change alone.
    if let Ok(alarm) = FrameAlarm::start(wake) {
        app.insert_resource(alarm);
    }
}

fn follow_minimized(
    window: Single<Entity, With<PrimaryWindow>>,
    mut is_minimized: ResMut<IsMinimized>,
    _main_thread: NonSendMarker,
) {
    let now = WINIT_WINDOWS.with_borrow(|windows| windows.get_window(*window)?.is_minimized());
    if let Some(now) = now {
        is_minimized.0 = now;
    }
}

/// In the frames that are drawn anyway, and at most once in each [`BETWEEN_LOOKS`]. While it is covered, [`live`] asks for a
/// frame at the time of the next look.
fn look_for_a_full_screen(
    window: Single<Entity, With<PrimaryWindow>>,
    mut full_screen: ResMut<FullScreenOverTheWindow>,
    _main_thread: NonSendMarker,
) {
    let now = Instant::now();
    if now < full_screen.next_look(now) {
        return;
    }
    full_screen.looked_at = Some(now);
    let monitor = WINIT_WINDOWS.with_borrow(|windows| {
        let window = windows.get_window(*window)?;
        Some(window.current_monitor())
    });
    // Without a window of the system, as in the tests, it stays as it is.
    if let Some(monitor) = monitor {
        let monitor = monitor.as_ref().and_then(place_of_monitor);
        full_screen.is_there = is_covered_by(window_in_front(), monitor);
    }
}

/// The dialog where a folder is picked takes the focus too, and it is of this program.
fn is_in_another_program(entity: Entity, window: &Window, office: &OfficeState) -> bool {
    !(window.focused && has_focus(entity)) && *office.project_choice() != ProjectChoice::InTheDialog
}

/// As with less movement, everybody stays at the own desk: a run that goes on draws frames too, and somebody who stopped in
/// the middle of a walk would jump at each one.
fn for_the_eyes_of_the_user(mut facts: OfficeFacts, animation: Animation) -> OfficeFacts {
    facts.has_less_movement |= animation.is_still();
    facts
}

/// For the scene, a window under a full screen is as a minimized one.
fn moment_of(now: Instant, time_of_day: Time, animation: Animation) -> Moment {
    Moment {
        now,
        time_of_day,
        is_minimized: animation.is_out_of_sight(),
        is_stopped_for_now: animation.is_stopped_for_now(),
    }
}

/// Also while it is minimized: when the window comes back, everybody is already where they belong.
fn live(
    office: Res<Office>,
    window: Single<(Entity, &Window), With<PrimaryWindow>>,
    (is_minimized, full_screen): (Res<IsMinimized>, Res<FullScreenOverTheWindow>),
    time_of_day: Res<TimeOfDay>,
    view: Res<OfficeView>,
    mut living: ResMut<LivingOffice>,
    _main_thread: NonSendMarker,
) {
    let now = Instant::now();
    let (entity, window) = *window;
    let settings = office.0.settings();
    let animation = animation(WindowFacts {
        is_minimized: is_minimized.0,
        is_in_another_program: is_in_another_program(entity, window, &office.0),
        is_covered: full_screen.is_there,
        stops_in_another_program: settings.stop_animations_in_another_program,
        has_less_movement: settings.reduce_motion,
    });
    let moment = moment_of(now, (time_of_day.0)(), animation);
    living.life.listen(&office.0);
    // From here on nothing reads the setting: everything that moves follows these facts.
    let facts = for_the_eyes_of_the_user(OfficeFacts::of(&office.0, Timestamp::now()), animation);
    let is_street_still = facts.has_less_movement || animation.is_out_of_sight();
    living.has_less_movement = is_street_still;
    let facts_of_the_introduction = office
        .0
        .introduction()
        .filter(|_| office.0.panel() == Panel::Introduction)
        .map(|introduction| facts_of(introduction, &facts));
    let scene = living.life.update(facts, &moment);
    let street = living.street_life.update(
        building_outline(&scene),
        &StreetMoment {
            now,
            is_still: is_street_still,
            view: view.seen_part(),
        },
    );
    living.introduction = facts_of_the_introduction.map(|facts| {
        let before = living.introduction.take();
        OfficeOfTheIntroduction::follow(before, facts, &moment)
    });
    // The other one is behind the panel, and catches up when it is seen again.
    let of_the_look = (matches!(office.0.panel(), Panel::Look { .. }) && !is_street_still)
        .then_some(BEAT_OF_THE_LOOK);
    let waits = match &living.introduction {
        Some(introduction) => [introduction.scene.next_frame, None, None],
        None => [scene.next_frame, street.next_frame, of_the_look],
    };
    living.next_frame = if animation == Animation::WaitsForTheFullScreen {
        Some(full_screen.next_look(now))
    } else {
        waits.into_iter().flatten().min().map(|wait| now + wait)
    };
    living.street = Some(street);
    living.updated_at = Some(now);
    living.scene = Some(scene);
    living.style = settings.office_style;
    living.looks.clone_from(&settings.looks);
}

/// The first of the things that change only because of the time: the scene, a permission request that was on the screen
/// for long enough, and what begins after a pause: to save the settings, to check another path
/// and to take a toast away.
fn set_the_alarm(
    living: Res<LivingOffice>,
    office: Res<Office>,
    keeper: NonSend<SettingsKeeper>,
    checks: NonSend<ProgramChecks>,
    toasts: Res<Toasts>,
    alarm: Option<Res<FrameAlarm>>,
) {
    let Some(alarm) = alarm else {
        return;
    };
    // Not the time of now: a moment that passed after the button was drawn disabled still needs its frame.
    let drawn_after = living.updated_at.unwrap_or_else(Instant::now);
    let can_allow_at = match office.0.when_to_allow(drawn_after) {
        Some(WhenToAllow::At(moment)) => Some(moment),
        _ => None,
    };
    let moments = [
        living.next_frame,
        can_allow_at,
        keeper.next_moment(),
        checks.next_moment(),
        toasts.next_moment(drawn_after),
    ];
    alarm.set(moments.into_iter().flatten().min());
}

#[cfg(test)]
mod tests {
    use botbullpen::orchestration::Role;
    use jiff::civil::time;

    use super::*;
    use crate::office_life::Situation;

    /// The run ended, and nobody waits for anything.
    fn end_of_a_run() -> OfficeFacts {
        OfficeFacts {
            orchestrator: Situation::Finished,
            implementers: vec![Situation::Finished],
            reviewers: vec![Situation::Finished],
            is_running: false,
            outcome: None,
            rejected_by: Vec::new(),
            may_be_corrected: false,
            has_less_movement: false,
            has_balloons: false,
        }
    }

    /// The scene of that second, as [`live`] asks for it.
    fn at(life: &mut OfficeLife, start: Instant, second: u64, animation: Animation) -> Scene {
        let now = start + Duration::from_secs(second);
        let facts = for_the_eyes_of_the_user(end_of_a_run(), animation);
        life.update(facts, &moment_of(now, time(12, 0, 0, 0), animation))
    }

    fn who_walks(scene: &Scene) -> Vec<Role> {
        let people = scene.characters.iter();
        people
            .filter(|person| person.pose.is_walking())
            .map(|person| person.role)
            .collect()
    }

    /// Or the user would come back to an empty office, without knowing who worked. The stop comes at each moment of the
    /// farewell: before it, when they wave, and with one of them on the way.
    #[test]
    fn nobody_leaves_while_the_user_is_away() {
        for animation in [
            Animation::StandsStillForNow,
            Animation::WaitsForTheFullScreen,
        ] {
            for before in 0..30 {
                for away in [3, 600] {
                    let mut life = OfficeLife::default();
                    let start = Instant::now();
                    let mut seen = 3;
                    for second in 0..=before {
                        let scene = at(&mut life, start, second, Animation::Moves);
                        seen = scene.characters.len();
                    }
                    let end = before + away;
                    for second in before..=end {
                        let scene = at(&mut life, start, second, animation);
                        assert_eq!(scene.characters.len(), seen, "{animation:?} at {second}");
                        assert_eq!(who_walks(&scene), [], "{animation:?} at {second}");
                    }
                    for second in end + 1..end + 15 {
                        let back = at(&mut life, start, second, Animation::Moves);
                        assert_eq!(back.characters.len(), seen, "{animation:?} at {second}");
                        assert_eq!(who_walks(&back), [], "{animation:?} at {second}");
                    }
                    let mut last = 0;
                    for second in end + 15..end + 60 {
                        last = at(&mut life, start, second, Animation::Moves)
                            .characters
                            .len();
                    }
                    assert_eq!(last, 1, "the farewell begins again");
                }
            }
        }
    }

    #[test]
    fn a_minimized_window_does_not_begin_the_farewell() {
        let mut life = OfficeLife::default();
        let start = Instant::now();
        for second in 0..600 {
            at(&mut life, start, second, Animation::WaitsForTheWindow);
        }
        let back = at(&mut life, start, 600, Animation::Moves);
        assert_eq!(back.characters.len(), 3);
        assert_eq!(who_walks(&back), []);
    }

    /// The one who chose less movement sees nobody walk, and nobody waits for a goodbye either.
    #[test]
    fn with_less_movement_they_leave_without_a_goodbye() {
        let mut life = OfficeLife::default();
        let start = Instant::now();
        let mut left = 3;
        for second in 0..=60 {
            let scene = at(&mut life, start, second, Animation::StandsStill);
            assert_eq!(who_walks(&scene), [], "at {second}");
            left = scene.characters.len();
        }
        assert_eq!(left, 1, "only the orchestrator");
    }
}
