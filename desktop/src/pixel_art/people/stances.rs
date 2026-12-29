//! Where the parts of the body are in each pose and frame.

use super::View;
use crate::office_life::Pose;
use crate::pixel_art::brush::Spot;

/// One frame of a pose, for who looks to the lower right or to the upper left. The near arm and leg are at the left of the
/// picture, closer to who looks at it. Every place is in pairs of pixels of the art.
#[derive(Debug, Clone, Copy)]
pub(super) struct Stance {
    /// How much the body is moved from the center of the tile. The arms, the head and what is held go with it.
    pub(super) body: Spot,
    /// How much the head is moved from its place on the body.
    pub(super) head: Spot,
    /// The shoulder, the elbow and the wrist, of a body of the usual width.
    pub(super) near_arm: [Spot; 3],
    pub(super) far_arm: [Spot; 3],
    pub(super) arms: Arms,
    /// The near one and the far one.
    pub(super) hands: [Hand; 2],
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

/// Each pose says it. The direction of the arm does not: a wide body and a narrow one hold the same mug with other angles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hand {
    /// It rests, or holds something, and goes on in the direction of the arm.
    Closed,
    /// With the fingers up, for everybody to see it.
    Open,
    /// It lies on the keys, whatever the direction of the arm is.
    OnTheKeys,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Legs {
    /// The near one and the far one.
    OnFoot([LegOnFoot; 2]),
    /// How far before the middle of the chair the near foot and the far one are.
    Seated { feet: [f32; 2] },
    /// Another picture has them. The pedals of a bicycle even move them, so who draws it draws them too.
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct LegOnFoot {
    /// The middle of the foot, on the floor.
    pub(super) foot: Spot,
    /// How far to the side the knee is from the line between the hip and the foot.
    pub(super) bend: f32,
}

/// What is in the hands, with the place of its middle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Held {
    Sheet(Spot),
    Mug { at: Spot, steam: usize },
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

const NEAR_SHOULDER: Spot = (-5.1, -20.4);
const FAR_SHOULDER: Spot = (4.9, -20.6);
const NEAR_LEG: LegOnFoot = LegOnFoot {
    foot: (-2.45, 1.4),
    bend: 0.1,
};
const FAR_LEG: LegOnFoot = LegOnFoot {
    foot: (3.05, -0.6),
    bend: 0.1,
};

const STANDING: Stance = Stance {
    body: (0.0, 0.0),
    head: (0.0, 0.0),
    near_arm: [NEAR_SHOULDER, (-7.0, -15.6), (-6.0, -10.8)],
    far_arm: [FAR_SHOULDER, (6.7, -16.2), (6.1, -11.6)],
    arms: Arms::Usual,
    hands: [Hand::Closed; 2],
    legs: Legs::OnFoot([NEAR_LEG, FAR_LEG]),
    held: None,
    mood: Mood::Calm,
    confetti: None,
};

/// On the chair, seen from the front. The back touches the one of the chair, and the hips are on the seat.
const SEATED: Stance = Stance {
    body: (-2.0, 1.0),
    near_arm: [NEAR_SHOULDER, (-6.8, -14.6), (-1.6, -10.4)],
    far_arm: [FAR_SHOULDER, (7.6, -15.4), (5.4, -12.0)],
    legs: Legs::Seated { feet: [8.0, 9.0] },
    ..STANDING
};

impl Stance {
    pub(super) fn of(pose: Pose, view: View, frame: u8) -> Self {
        // In a pose at rest, the second frame is a breath: the shoulders and the head go up.
        let is_second = frame % 2 == 1;
        let breath = if is_second { -1.0 } else { 0.0 };
        let index = usize::from(is_second);
        match pose {
            Pose::Walking | Pose::WalkingWithSheet => walking(pose, view, frame),
            Pose::Typing if view == View::Front => typing_behind_a_desk(is_second),
            Pose::Typing => typing(is_second),
            Pose::RaisingHand => Self {
                near_arm: [
                    NEAR_SHOULDER,
                    (-9.4, -23.4),
                    (if is_second { -12.6 } else { -9.0 }, -31.4),
                ],
                hands: [Hand::Open, Hand::Closed],
                ..STANDING
            },
            // The other hand than the one that asks for something, lower and with a smile: it has to be another picture.
            Pose::SayingGoodbye => Self {
                far_arm: [
                    FAR_SHOULDER,
                    (10.8, -20.4),
                    (if is_second { 14.4 } else { 11.0 }, -26.6),
                ],
                hands: [Hand::Closed, Hand::Open],
                mood: Mood::Happy,
                ..STANDING
            },
            Pose::Celebrating => celebrating(index),
            Pose::DrinkingCoffee => {
                // The mug goes from the chest to the mouth.
                let (elbow, hand) = if is_second {
                    ((-8.0, -17.0), (-2.0, -21.2))
                } else {
                    ((-7.4, -14.4), (-1.6, -15.6))
                };
                Self {
                    near_arm: [NEAR_SHOULDER, elbow, hand],
                    held: Some(Held::Mug {
                        at: (hand.0 + 3.6, hand.1 - 1.4),
                        steam: index,
                    }),
                    ..STANDING
                }
            }
            Pose::Reading => Self {
                near_arm: [NEAR_SHOULDER, (-6.8, -14.6), (-2.4, -13.4 + breath)],
                far_arm: [FAR_SHOULDER, (9.4, -15.4), (8.6, -14.8 + breath)],
                held: Some(Held::Sheet((3.5, -15.5 + breath))),
                mood: Mood::Focused,
                head: (0.0, -1.0),
                ..SEATED
            },
            Pose::Resting => Self {
                body: (-3.0, 1.0),
                head: (-1.0, breath),
                near_arm: [NEAR_SHOULDER, (-12.4, -24.0), (-6.4, -27.6)],
                far_arm: [FAR_SHOULDER, (12.0, -25.4), (6.4, -29.0)],
                arms: Arms::BehindTheHead,
                legs: Legs::Seated { feet: [13.0, 11.0] },
                mood: Mood::Happy,
                ..SEATED
            },
            Pose::HoldingHead => Self {
                body: (0.0, 2.0),
                head: (1.0, 4.0 + breath),
                near_arm: [NEAR_SHOULDER, (-8.2, -13.0), (-6.6, -20.4 + breath)],
                far_arm: [(6.4, -18.0), (11.0, -14.0), (9.4, -21.4 + breath)],
                arms: Arms::OverTheHead,
                hands: [Hand::Open; 2],
                mood: Mood::Worried,
                legs: Legs::Seated { feet: [7.0, 8.0] },
                ..SEATED
            },
            Pose::Sitting if view == View::Back => Self {
                body: (2.0, 2.0),
                head: (0.0, breath),
                near_arm: [NEAR_SHOULDER, (-7.8, -15.4), (-11.4, -12.6)],
                far_arm: [(3.9, -20.6), (2.0, -17.0), (0.6, -15.6)],
                legs: SEATED_FROM_BEHIND,
                ..STANDING
            },
            Pose::Sitting => Self {
                head: (0.0, breath),
                ..SEATED
            },
            // In an armchair, with the head on its back and the hands on the lap. The other way to sleep has no stance.
            Pose::Sleeping => Self {
                head: (-1.0, 1.0 + breath),
                near_arm: [NEAR_SHOULDER, (-7.0, -14.4), (0.4, -11.6)],
                far_arm: [FAR_SHOULDER, (7.6, -15.2), (4.4, -11.6)],
                mood: Mood::Asleep,
                ..SEATED
            },
            Pose::Standing => Self {
                head: (0.0, breath),
                ..STANDING
            },
        }
    }
}

impl Stance {
    /// They hold nothing and lie on nothing, so they go with the width of the body.
    pub(super) fn are_the_hands_free(&self) -> bool {
        self.held.is_none() && self.arms == Arms::Usual && matches!(self.legs, Legs::OnFoot(_))
    }
}

/// The farther foot goes more to the front, or the closer leg would hide it.
pub(super) const SEATED_FROM_BEHIND: Legs = Legs::Seated { feet: [12.5, 17.5] };

/// The hands go up and down in turns.
fn typing(is_second: bool) -> Stance {
    let (near, far) = if is_second { (-2.0, 0.0) } else { (0.0, -2.0) };
    Stance {
        body: (1.0, 2.0),
        near_arm: [(-4.3, -19.4), (-8.4, -17.4), (-14.0, -21.0 + near)],
        far_arm: [(-2.6, -20.6), (-6.0, -21.0), (-9.4, -24.2 + far)],
        hands: [Hand::OnTheKeys; 2],
        legs: SEATED_FROM_BEHIND,
        ..STANDING
    }
}

/// The same, seen from the front. The desk is drawn over this person, so the hands are at its farther edge.
fn typing_behind_a_desk(is_second: bool) -> Stance {
    let (near, far) = if is_second { (-2.0, 0.0) } else { (0.0, -2.0) };
    Stance {
        body: (0.0, 1.0),
        near_arm: [NEAR_SHOULDER, (-6.0, -14.8), (2.4, -13.0 + near)],
        far_arm: [FAR_SHOULDER, (9.6, -17.0), (11.2, -14.6 + far)],
        mood: Mood::Focused,
        ..SEATED
    }
}

/// A jump with both arms in the air.
fn celebrating(index: usize) -> Stance {
    let jump = [0.0, -6.0][index];
    let bend = [2.0, 0.0][index];
    let leg = |leg: LegOnFoot, side: f32| LegOnFoot {
        foot: (leg.foot.0 + side, leg.foot.1 + jump),
        bend: side * bend,
    };
    Stance {
        body: (0.0, jump + bend),
        near_arm: [
            NEAR_SHOULDER,
            (-10.4, -23.6),
            ([-12.2, -10.0][index], -31.6),
        ],
        far_arm: [FAR_SHOULDER, (10.6, -24.4), ([12.4, 10.4][index], -32.4)],
        hands: [Hand::Open; 2],
        legs: Legs::OnFoot([leg(NEAR_LEG, -1.0), leg(FAR_LEG, 1.0)]),
        mood: Mood::Happy,
        confetti: Some(index),
        ..STANDING
    }
}

/// One leg goes to the front while the other one stays behind, and the arms do the opposite.
fn walking(pose: Pose, view: View, frame: u8) -> Stance {
    // For the near leg: 1 is to the front.
    let swing: f32 = match frame {
        1 => 1.0,
        3 => -1.0,
        _ => 0.0,
    };
    let forward = match view {
        View::Front => 1.0,
        View::Back => -1.0,
    };
    let is_sheet_held = pose == Pose::WalkingWithSheet;
    let (near_arm, far_arm, held) = match view {
        View::Front if is_sheet_held => (
            [NEAR_SHOULDER, (-6.4, -14.8), (-1.2, -14.4)],
            [FAR_SHOULDER, (9.0, -16.2), (9.4, -15.4)],
            Some(Held::Sheet((4.5, -15.5))),
        ),
        View::Back if is_sheet_held => (
            [NEAR_SHOULDER, (-8.6, -15.8), (-10.6, -17.4)],
            [(3.9, -20.6), (4.0, -17.0), (-1.0, -17.6)],
            Some(Held::Sheet((-9.5, -18.5))),
        ),
        _ => (
            swung(STANDING.near_arm, -swing, forward),
            swung(STANDING.far_arm, swing, forward),
            None,
        ),
    };
    Stance {
        body: (0.0, swing.abs()),
        near_arm,
        far_arm,
        held,
        legs: Legs::OnFoot([
            stepped(NEAR_LEG, swing, forward, -1.0),
            stepped(FAR_LEG, -swing, forward, 1.0),
        ]),
        ..STANDING
    }
}

/// `outside` is the side of the body where this leg is.
fn stepped(leg: LegOnFoot, step: f32, forward: f32, outside: f32) -> LegOnFoot {
    let (x, y) = leg.foot;
    let side = step * forward;
    if step >= 0.0 {
        return LegOnFoot {
            foot: (x + 5.0 * side, y + 2.0 * side),
            bend: leg.bend + 0.6 * side,
        };
    }
    // The leg that stays behind passes the other one when it goes to the other side of the body. It has to go
    // farther, or nobody sees it.
    let is_outside = (side - outside).abs() < f32::EPSILON;
    let reach = if is_outside { 5.0 } else { 9.0 };
    LegOnFoot {
        foot: (x + reach * side, y + 2.0 * side - 2.0),
        bend: 1.2 * forward,
    }
}

/// An arm that goes to the front bends.
fn swung([shoulder, elbow, (x, y)]: [Spot; 3], step: f32, forward: f32) -> [Spot; 3] {
    // Behind the body only the elbow is seen: a hand that is lower would show its fingers between the legs.
    let is_behind_the_body = x > 0.0 && step * forward < 0.0;
    let (reach, rise) = match step {
        _ if is_behind_the_body => (2.4, 3.4),
        step if step < 0.0 => (3.0, 1.0),
        step if step > 0.0 => (2.4, 3.4),
        _ => (0.0, 0.0),
    };
    let hand = (x + reach * step * forward, y - rise);
    let elbow = (elbow.0 - 0.5 * step * forward, elbow.1);
    [shoulder, elbow, hand]
}
