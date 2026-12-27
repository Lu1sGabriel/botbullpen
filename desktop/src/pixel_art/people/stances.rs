//! Where the parts of the body are in each pose and frame.

use super::Point;
use super::grids::View;
use crate::office_life::Pose;

/// One frame of a pose, for who looks to the south east or to the north west. The near arm and leg are at the left
/// of the picture, closer to who looks at it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Stance {
    /// How much the body is moved from the center of the tile. The arms, the head and what is held go with it.
    pub(super) body: Point,
    /// How much the head is moved from its place on the body.
    pub(super) head: Point,
    /// The shoulder, the elbow and the wrist.
    pub(super) near_arm: [Point; 3],
    pub(super) far_arm: [Point; 3],
    pub(super) arms: Arms,
    pub(super) legs: Legs,
    pub(super) held: Option<Held>,
    pub(super) mood: Mood,
    /// Which of the two pictures of confetti is in the air.
    pub(super) confetti: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Arms {
    Usual,
    BehindTheHead,
    OverTheHead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Legs {
    /// Where the near foot and the far one are.
    OnFoot([Point; 2]),
    /// How far before the middle of the chair the near foot and the far one are.
    Seated { feet: [i32; 2] },
    /// Another picture has them. The pedals of a bicycle even move them, so who draws it draws them too.
    Hidden,
}

/// What is in the hands, with the place of its upper left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Held {
    Sheet(Point),
    Mug { at: Point, steam: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mood {
    Calm,
    Happy,
    Worried,
    /// The eyes look down, to what is in the hands.
    Focused,
    Asleep,
}

const STANDING: Stance = Stance {
    body: (0, 0),
    head: (0, 0),
    near_arm: [(-7, -20), (-8, -16), (-8, -12)],
    far_arm: [(5, -21), (6, -17), (6, -13)],
    arms: Arms::Usual,
    legs: Legs::OnFoot([NEAR_FOOT, FAR_FOOT]),
    held: None,
    mood: Mood::Calm,
    confetti: None,
};
const NEAR_FOOT: Point = (-4, 2);
const FAR_FOOT: Point = (1, 0);

/// On the chair, seen from the front. The back touches the one of the chair, and the hips are on the seat.
const SEATED: Stance = Stance {
    body: (-2, 1),
    near_arm: [(-7, -20), (-8, -14), (-2, -10)],
    far_arm: [(5, -21), (7, -16), (6, -12)],
    legs: Legs::Seated { feet: [8, 8] },
    ..STANDING
};

impl Stance {
    pub(super) fn of(pose: Pose, view: View, frame: u8) -> Self {
        // In a pose at rest, the second frame is a breath: the shoulders and the head go up.
        let is_second = frame % 2 == 1;
        let breath = -i32::from(is_second);
        let index = usize::from(is_second);
        match pose {
            Pose::Walking | Pose::WalkingWithSheet => walking(pose, view, frame),
            Pose::Typing if view == View::Front => typing_behind_a_desk(is_second),
            Pose::Typing => typing(is_second),
            Pose::RaisingHand => Self {
                near_arm: [
                    (-7, -20),
                    (-11, -24),
                    (if is_second { -14 } else { -10 }, -34),
                ],
                ..STANDING
            },
            // The other hand than the one that asks for something, lower and with a smile: it has to be another picture.
            Pose::SayingGoodbye => Self {
                far_arm: [(5, -21), (11, -22), (if is_second { 14 } else { 10 }, -30)],
                mood: Mood::Happy,
                ..STANDING
            },
            Pose::Celebrating => celebrating(index),
            Pose::DrinkingCoffee => {
                // The mug goes from the chest to the mouth.
                let (elbow, hand) = if is_second {
                    ((-9, -19), (-2, -22))
                } else {
                    ((-8, -14), (-2, -16))
                };
                Self {
                    near_arm: [(-7, -20), elbow, hand],
                    held: Some(Held::Mug {
                        at: (hand.0 + 3, hand.1 - 4),
                        steam: index,
                    }),
                    ..STANDING
                }
            }
            Pose::Reading => Self {
                near_arm: [(-7, -20), (-8, -15), (-3, -14 + breath)],
                far_arm: [(5, -21), (9, -16), (8, -15 + breath)],
                held: Some(Held::Sheet((-1, -21 + breath))),
                mood: Mood::Focused,
                head: (0, -1),
                ..SEATED
            },
            Pose::Resting => Self {
                body: (-3, 1),
                head: (-1, breath),
                near_arm: [(-7, -20), (-14, -24), (-8, -28)],
                far_arm: [(5, -21), (11, -26), (6, -30)],
                arms: Arms::BehindTheHead,
                legs: Legs::Seated { feet: [13, 11] },
                mood: Mood::Happy,
                ..SEATED
            },
            Pose::HoldingHead => Self {
                body: (0, 2),
                head: (1, 4 + breath),
                near_arm: [(-7, -19), (-8, -12), (-7, -21 + breath)],
                far_arm: [(5, -20), (9, -14), (7, -22 + breath)],
                arms: Arms::OverTheHead,
                mood: Mood::Worried,
                legs: Legs::Seated { feet: [7, 7] },
                ..SEATED
            },
            Pose::Sitting if view == View::Back => Self {
                body: (2, 2),
                head: (0, breath),
                near_arm: [(-7, -20), (-9, -15), (-12, -12)],
                far_arm: [(3, -21), (1, -17), (0, -16)],
                legs: Legs::Seated { feet: [14, 14] },
                ..STANDING
            },
            Pose::Sitting => Self {
                head: (0, breath),
                ..SEATED
            },
            // In an armchair, with the head on its back and the hands on the lap. The other way to sleep has no stance.
            Pose::Sleeping => Self {
                head: (-1, 1 + breath),
                near_arm: [(-7, -20), (-8, -14), (0, -12)],
                far_arm: [(5, -21), (7, -16), (4, -12)],
                mood: Mood::Asleep,
                ..SEATED
            },
            Pose::Standing => Self {
                head: (0, breath),
                ..STANDING
            },
        }
    }
}

/// The hands go up and down in turns.
fn typing(is_second: bool) -> Stance {
    let (left, right) = if is_second { (-3, 0) } else { (0, -3) };
    Stance {
        body: (1, 2),
        near_arm: [(-7, -19), (-10, -18), (-17, -20 + left)],
        far_arm: [(-2, -20), (-7, -20), (-11, -24 + right)],
        legs: Legs::Seated { feet: [14, 14] },
        ..STANDING
    }
}

/// The same, seen from the front. The desk is drawn over this person, so the hands are at its farther edge.
fn typing_behind_a_desk(is_second: bool) -> Stance {
    let (near, far) = if is_second { (-3, 0) } else { (0, -3) };
    Stance {
        body: (0, 1),
        near_arm: [(-7, -20), (-7, -15), (2, -13 + near)],
        far_arm: [(5, -21), (9, -18), (11, -16 + far)],
        mood: Mood::Focused,
        ..SEATED
    }
}

/// A jump with both arms in the air.
fn celebrating(index: usize) -> Stance {
    let jump = [0, -6][index];
    let bend = [2, 0][index];
    Stance {
        body: (0, jump + bend),
        near_arm: [(-7, -20), (-12, -24), ([-13, -11][index], -34)],
        far_arm: [(5, -21), (10, -25), ([11, 9][index], -35)],
        legs: Legs::OnFoot([
            (NEAR_FOOT.0 - 1, NEAR_FOOT.1 + jump),
            (FAR_FOOT.0 + 1, FAR_FOOT.1 + jump),
        ]),
        mood: Mood::Happy,
        confetti: Some(index),
        ..STANDING
    }
}

/// One leg goes to the front while the other one stays behind, and the arms do the opposite.
fn walking(pose: Pose, view: View, frame: u8) -> Stance {
    // For the near leg: 1 is to the front.
    let swing = match frame {
        1 => 1,
        3 => -1,
        _ => 0,
    };
    let forward = match view {
        View::Front => 1,
        View::Back => -1,
    };
    let is_sheet_held = pose == Pose::WalkingWithSheet;
    let (near_arm, far_arm, held) = match view {
        View::Front if is_sheet_held => (
            [(-7, -20), (-6, -15), (0, -15)],
            [(5, -21), (8, -17), (8, -16)],
            Some(Held::Sheet((0, -21))),
        ),
        View::Back if is_sheet_held => (
            [(-7, -20), (-10, -16), (-11, -18)],
            [(5, -21), (4, -17), (-2, -18)],
            Some(Held::Sheet((-14, -24))),
        ),
        _ => (
            swung(STANDING.near_arm, -swing, forward),
            swung(STANDING.far_arm, swing, forward),
            None,
        ),
    };
    Stance {
        body: (0, swing.abs()),
        near_arm,
        far_arm,
        held,
        legs: Legs::OnFoot([
            stepped(NEAR_FOOT, swing, forward, -1),
            stepped(FAR_FOOT, -swing, forward, 1),
        ]),
        ..STANDING
    }
}

/// `outside` is the side of the body where this leg is.
fn stepped((x, y): Point, step: i32, forward: i32, outside: i32) -> Point {
    let side = step * forward;
    if step >= 0 {
        return (x + 5 * side, y + 2 * side);
    }
    // The leg that stays behind passes the other one when it goes to the other side of the body. It has to go
    // farther, or nobody sees it.
    let reach = if side == outside { 5 } else { 9 };
    (x + reach * side, y + 2 * side - 2)
}

/// An arm that goes to the front bends.
fn swung([shoulder, elbow, (x, y)]: [Point; 3], step: i32, forward: i32) -> [Point; 3] {
    let (reach, rise) = match step {
        -1 => (3, 1),
        1 => (2, 4),
        _ => (0, 0),
    };
    [shoulder, elbow, (x + reach * step * forward, y - rise)]
}
