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
use winit::monitor::MonitorHandle;

use super::Office;
use super::frame_alarm::FrameAlarm;
use super::program_checks::ProgramChecks;
use super::settings_saving::keep_the_settings;
use super::toasts::Toasts;
use super::when_to_animate::{Animation, WindowFacts, animation, is_covered_by};
use super::window_in_front::window_in_front;
use super::window_rules::{Wake, follow_visibility, has_focus};
use crate::office_life::{Moment, OfficeFacts, OfficeLife, Scene};
use crate::office_state::{OfficeState, ProjectChoice};
use crate::office_style::OfficeStyle;
use crate::permission_queue::WhenToAllow;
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
    /// The one of the settings in this frame.
    pub(super) style: OfficeStyle,
    next_frame: Option<Instant>,
    /// When the office of this frame was updated, before anything of it was drawn.
    updated_at: Option<Instant>,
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
        window.current_monitor()
    });
    if let Some(monitor) = monitor {
        full_screen.is_there =
            window_in_front().is_some_and(|front| is_covered_by(front, place_of(&monitor)));
    }
}

fn place_of(monitor: &MonitorHandle) -> IRect {
    let corner = monitor.position();
    let size = monitor.size();
    let min = IVec2::new(corner.x, corner.y);
    IRect {
        min,
        max: min + UVec2::new(size.width, size.height).as_ivec2(),
    }
}

/// The dialog where a folder is picked takes the focus too, and it is of this program.
fn is_in_another_program(entity: Entity, window: &Window, office: &OfficeState) -> bool {
    !(window.focused && has_focus(entity)) && *office.project_choice() != ProjectChoice::InTheDialog
}

/// Also while it is minimized: when the window comes back, everybody is already where they belong.
fn live(
    office: Res<Office>,
    window: Single<(Entity, &Window), With<PrimaryWindow>>,
    (is_minimized, full_screen): (Res<IsMinimized>, Res<FullScreenOverTheWindow>),
    time_of_day: Res<TimeOfDay>,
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
    let mut facts = OfficeFacts::of(&office.0, Timestamp::now());
    // As with less movement, everybody stays at the own desk: a run that goes on draws frames too, and somebody who
    // stopped in the middle of a walk would jump at each one.
    facts.has_less_movement |= animation == Animation::StandsStill;
    let scene = living.life.update(
        facts,
        &Moment {
            now,
            time_of_day: (time_of_day.0)(),
            is_minimized: is_minimized.0,
        },
    );
    living.next_frame = scene.next_frame.map(|wait| now + wait);
    if animation == Animation::WaitsForTheFullScreen {
        // Never sooner than the scene asks: at rest it changes only once in some seconds.
        let next_look = full_screen.next_look(now);
        living.next_frame = living.next_frame.map(|moment| moment.max(next_look));
    }
    living.updated_at = Some(now);
    living.scene = Some(scene);
    living.style = settings.office_style;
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
