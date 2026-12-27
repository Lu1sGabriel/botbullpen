//! How a person looks in each situation, and the pace of each movement.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Duration;

use botbullpen::orchestration::Role;

use super::facts::Situation;
use super::floor_plan::{Direction, Place, Tile};
use super::furniture::Screen;
use super::rhythm::{
    CELEBRATING_BEAT, HABIT_TIME, REST_BEAT, TYPING_BEAT, WALKING_BEAT, WAVING_BEAT,
};
use super::scene::Balloon;

/// What the body does. [`frames`](Self::frames) and [`directions`](Self::directions) tell every image that the
/// scene can ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pose {
    Standing,
    DrinkingCoffee,
    /// Standing.
    RaisingHand,
    /// Standing.
    Celebrating,
    /// Frame 0 has both feet on the floor: it is also who stops.
    Walking,
    /// The same, with the sheet in the hands.
    WalkingWithSheet,
    /// Standing, before leaving the office.
    SayingGoodbye,
    Typing,
    Reading,
    /// The work is done.
    Resting,
    /// The computer is off.
    Sitting,
    /// Both hands on the head.
    HoldingHead,
    /// The head on the desk, or on the back of the armchair.
    Sleeping,
}

impl Pose {
    pub const ALL: [Self; 13] = [
        Self::Standing,
        Self::DrinkingCoffee,
        Self::RaisingHand,
        Self::Celebrating,
        Self::Walking,
        Self::WalkingWithSheet,
        Self::SayingGoodbye,
        Self::Typing,
        Self::Reading,
        Self::Resting,
        Self::Sitting,
        Self::HoldingHead,
        Self::Sleeping,
    ];

    /// On the way to somewhere, or stopped there for a moment: not at the own desk. Every pose is here by name, so that
    /// a new one has to say what it is.
    #[must_use]
    pub fn is_walking(self) -> bool {
        match self {
            Self::Walking | Self::WalkingWithSheet => true,
            Self::Standing
            | Self::DrinkingCoffee
            | Self::RaisingHand
            | Self::Celebrating
            | Self::SayingGoodbye
            | Self::Typing
            | Self::Reading
            | Self::Resting
            | Self::Sitting
            | Self::HoldingHead
            | Self::Sleeping => false,
        }
    }

    /// On a chair, with the hips on the seat. Every pose is here by name, for the same reason.
    #[must_use]
    pub fn is_seated(self) -> bool {
        match self {
            Self::Typing
            | Self::Reading
            | Self::Resting
            | Self::Sitting
            | Self::HoldingHead
            | Self::Sleeping => true,
            Self::Standing
            | Self::DrinkingCoffee
            | Self::RaisingHand
            | Self::Celebrating
            | Self::Walking
            | Self::WalkingWithSheet
            | Self::SayingGoodbye => false,
        }
    }

    /// How many frames its animation has. In a pose of an office at rest each frame stays for
    /// [`REST_BEAT`], so the second one is a breath, never closed eyes.
    #[must_use]
    pub fn frames(self) -> u8 {
        match self {
            Self::Walking | Self::WalkingWithSheet => 4,
            _ => 2,
        }
    }

    /// The only directions in which the scene shows it.
    #[must_use]
    pub fn directions(self) -> &'static [Direction] {
        use Direction::{NorthEast, NorthWest, SouthEast, SouthWest};
        match self {
            Self::Standing => &[SouthEast, NorthEast, NorthWest],
            Self::Walking | Self::WalkingWithSheet => &[NorthWest, NorthEast, SouthEast, SouthWest],
            // In the office on the own chair, and in the common area as the chairs are.
            Self::Sitting => &[SouthEast, SouthWest, NorthWest, NorthEast],
            Self::Typing | Self::Sleeping => &[NorthWest, SouthEast],
            Self::DrinkingCoffee
            | Self::RaisingHand
            | Self::Celebrating
            | Self::SayingGoodbye
            | Self::Reading
            | Self::Resting
            | Self::HoldingHead => &[SouthEast],
        }
    }

    /// How long each frame stays.
    pub(super) fn beat(self) -> Duration {
        match self {
            Self::Typing => TYPING_BEAT,
            Self::Walking | Self::WalkingWithSheet => WALKING_BEAT,
            Self::Celebrating => CELEBRATING_BEAT,
            Self::RaisingHand | Self::SayingGoodbye => WAVING_BEAT,
            _ => REST_BEAT,
        }
    }

    pub(super) fn frame_at(self, clock: Duration) -> u8 {
        frame_of(self.beat(), self.frames(), clock)
    }
}

/// Which frame of an animation that repeats is seen at that moment.
pub(super) fn frame_of(beat: Duration, frames: u8, clock: Duration) -> u8 {
    let frame = clock.as_nanos() / beat.as_nanos() % u128::from(frames);
    u8::try_from(frame).unwrap_or_default()
}

/// Somebody at the own desk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Look {
    pub(super) pose: Pose,
    pub(super) at: Tile,
    pub(super) facing: Direction,
}

impl Look {
    /// `is_celebrating` only counts for who finished.
    pub(super) fn of(
        situation: Situation,
        place: &Place,
        habit: Habit,
        is_celebrating: bool,
    ) -> Self {
        let seated = |pose, facing| Self {
            pose,
            at: place.chair,
            facing,
        };
        let on_foot = |pose, facing| Self {
            pose,
            at: place.by_the_window,
            facing,
        };
        match situation {
            Situation::Waiting => match habit {
                Habit::Stand => on_foot(Pose::Standing, Direction::SouthEast),
                Habit::DrinkCoffee => on_foot(Pose::DrinkingCoffee, Direction::SouthEast),
                Habit::LookOutside => on_foot(Pose::Standing, place.window.side),
                Habit::Sit => seated(Pose::Sitting, Direction::SouthEast),
                Habit::LeanBack => seated(Pose::Resting, Direction::SouthEast),
            },
            Situation::Working => seated(Pose::Typing, place.desk_is_to_the),
            Situation::Reading => seated(Pose::Reading, Direction::SouthEast),
            Situation::NeedsYou => on_foot(Pose::RaisingHand, Direction::SouthEast),
            Situation::Finished if is_celebrating => {
                on_foot(Pose::Celebrating, Direction::SouthEast)
            }
            Situation::Finished => seated(Pose::Resting, Direction::SouthEast),
            Situation::Failed => seated(Pose::HoldingHead, Direction::SouthEast),
            Situation::Stopped => seated(Pose::Sitting, Direction::SouthEast),
            Situation::OutOfUsage | Situation::OutOfWeeklyUsage => {
                seated(Pose::Sleeping, place.desk_is_to_the)
            }
        }
    }
}

/// What who waits does for a while.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Habit {
    Stand,
    DrinkCoffee,
    LookOutside,
    /// Only the orchestrator, who waits for the user behind the large desk.
    Sit,
    LeanBack,
}

impl Habit {
    /// It looks like chance, and it is always the same for the same person and moment.
    pub(super) fn of(role: Role, clock: Duration) -> Self {
        let mut hasher = DefaultHasher::new();
        role.hash(&mut hasher);
        (clock.as_nanos() / HABIT_TIME.as_nanos()).hash(&mut hasher);
        match (role, hasher.finish() % 4) {
            (Role::Orchestrator, 0) => Self::LeanBack,
            (_, 0) => Self::DrinkCoffee,
            (Role::Implementer(_) | Role::Reviewer(_), 1) => Self::LookOutside,
            _ => Self::usual(role),
        }
    }

    pub(super) fn usual(role: Role) -> Self {
        match role {
            Role::Orchestrator => Self::Sit,
            Role::Implementer(_) | Role::Reviewer(_) => Self::Stand,
        }
    }
}

pub(super) fn screen_of(situation: Situation, clock: Duration) -> Screen {
    match situation {
        Situation::Working => Screen::Lines {
            frame: frame_of(TYPING_BEAT, Screen::LINES_FRAMES, clock),
        },
        Situation::Failed => Screen::Smoking {
            frame: frame_of(REST_BEAT, Screen::SMOKE_FRAMES, clock),
        },
        Situation::Stopped | Situation::OutOfUsage | Situation::OutOfWeeklyUsage => Screen::Off,
        Situation::Waiting | Situation::Reading | Situation::NeedsYou | Situation::Finished => {
            Screen::On
        }
    }
}

pub(super) fn balloon_of(situation: Situation) -> Option<Balloon> {
    match situation {
        Situation::NeedsYou => Some(Balloon::Exclamation),
        Situation::Failed => Some(Balloon::Cross),
        Situation::OutOfUsage => Some(Balloon::Sleep),
        _ => None,
    }
}
