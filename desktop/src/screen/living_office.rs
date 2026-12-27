//! The life of the office inside of the window: which scene each frame shows, and when the next one is needed.
//!
//! What happens in the scene is decided in [`office_life`](crate::office_life), without a window. Here it gets the
//! facts, the hour and whether somebody can see it.

use std::time::Instant;

use bevy::ecs::system::NonSendMarker;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy::winit::WINIT_WINDOWS;
use jiff::civil::Time;
use jiff::{Timestamp, ZonedDateTime};

use super::Office;
use super::frame_alarm::FrameAlarm;
use super::introduction_scene::facts_of;
use super::pixel_scene::OfficeView;
use super::program_checks::ProgramChecks;
use super::settings_saving::keep_the_settings;
use super::toasts::Toasts;
use super::window_rules::{Wake, follow_visibility};
use crate::office_life::{
    Moment, OfficeFacts, OfficeLife, Scene, StreetLife, StreetMoment, StreetScene, building_outline,
};
use crate::office_state::Panel;
use crate::office_style::OfficeStyle;
use crate::permission_queue::WhenToAllow;
use crate::settings_keeper::SettingsKeeper;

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
    next_frame: Option<Instant>,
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
        })
    }
}

/// An office, on its street.
#[derive(Clone, Copy)]
pub(super) struct ShownOffice<'a> {
    pub(super) scene: &'a Scene,
    pub(super) street: &'a StreetScene,
    pub(super) style: OfficeStyle,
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

pub(super) fn add_living_office(app: &mut App, wake: Wake) {
    app.insert_resource(TimeOfDay::of_the_computer())
        .init_resource::<LivingOffice>()
        .init_resource::<OfficeView>()
        .init_resource::<IsMinimized>()
        .add_systems(
            Update,
            // The scene is the one of what this frame already received.
            (
                follow_minimized.before(follow_visibility),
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

/// Also while it is minimized: when the window comes back, everybody is already where they belong.
fn live(
    office: Res<Office>,
    is_minimized: Res<IsMinimized>,
    time_of_day: Res<TimeOfDay>,
    view: Res<OfficeView>,
    mut living: ResMut<LivingOffice>,
) {
    let now = Instant::now();
    let moment = Moment {
        now,
        time_of_day: (time_of_day.0)(),
        is_minimized: is_minimized.0,
    };
    living.life.listen(&office.0);
    let facts = OfficeFacts::of(&office.0, Timestamp::now());
    let is_street_still = facts.has_less_movement || is_minimized.0;
    let scene = living.life.update(facts, &moment);
    let street = living.street_life.update(
        building_outline(&scene),
        &StreetMoment {
            now,
            is_still: is_street_still,
            view: view.seen_part(),
        },
    );
    let introduction = office
        .0
        .introduction()
        .filter(|_| office.0.panel() == Panel::Introduction);
    living.introduction = introduction.map(|introduction| {
        let facts = facts_of(introduction, office.0.settings());
        let before = living.introduction.take();
        OfficeOfTheIntroduction::follow(before, facts, &moment)
    });
    // The other one is behind the panel, and catches up when it is seen again.
    let waits = match &living.introduction {
        Some(introduction) => [introduction.scene.next_frame, None],
        None => [scene.next_frame, street.next_frame],
    };
    living.next_frame = waits.into_iter().flatten().min().map(|wait| now + wait);
    living.street = Some(street);
    living.updated_at = Some(now);
    living.scene = Some(scene);
    living.style = office.0.settings().office_style;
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
