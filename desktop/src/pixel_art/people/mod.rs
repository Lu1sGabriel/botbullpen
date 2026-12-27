//! The people of the office. A person is put together from pieces: legs and arms are lines between joints, and the
//! head, the hair and the clothes are grids. So a pose is only a few points, and everybody can do all of them.

mod grids;
#[cfg(test)]
mod legs_on_the_chair;
mod looks;
mod neighbours;
mod stances;

use botbullpen::orchestration::Role;

use self::grids::{BENT_BACK, CONFETTI, MUG, OPEN_HAND, SHEET, SWEAT, TORSO, View};
use self::looks::PersonLook;
pub(super) use self::neighbours::{LOOKS_OF_NEIGHBOURS, cyclist, light_of_a_cyclist, neighbour};
use self::stances::{Arms, Held, Legs, Mood, Stance};
use super::canvas::{Canvas, PixelImage};
use super::palette::{Ink, Material, Tone};
use super::seats::{HALF_SEAT, SEAT_HEIGHT};
use crate::office_life::{Direction, Pose};

/// Relative to the center of the tile, or to the body.
type Point = (i32, i32);

/// How far from the middle of the chair the middle of each leg is.
const SIDE: i32 = 2;
/// From the middle of the chair to the knee. The leg bends right after the edge of the seat.
const KNEE: i32 = 8;
/// The same for who has the back to who looks at the screen. There the seat is before the shin, so the knee is farther from
/// it: otherwise nothing is seen between the seat and the shoe, and the leg looks cut.
const KNEE_FROM_BEHIND: i32 = 12;
/// How high the middle of a thigh is. Its lower side is on the seat.
const THIGH: i32 = SEAT_HEIGHT + 2;
/// The last row of the shirt, from the place of the body. The trousers start right below it.
const HEM: i32 = -14;

const BODY_OF_A_SLEEPER: Point = (2, 2);
const FEET_OF_A_SLEEPER: [i32; 2] = [KNEE_FROM_BEHIND + 2; 2];

/// The two pictures of somebody. Who stands has nothing in the first one.
#[derive(Debug, Clone)]
pub struct PersonPicture {
    /// The legs of somebody who sits with the back to who looks at the screen: the seat is over them.
    pub below_the_seat: PixelImage,
    pub body: PixelImage,
}

/// How high the top of the head is, over the floor. The point of a balloon goes there.
#[must_use]
pub fn height_of_head(pose: Pose) -> i32 {
    match pose {
        Pose::Typing | Pose::Reading | Pose::Resting | Pose::Sitting => 38,
        Pose::HoldingHead => 35,
        Pose::Sleeping => 34,
        _ => 41,
    }
}

/// Every image of a person has the same size and anchor.
#[must_use]
pub fn person(role: Role, pose: Pose, facing: Direction, frame: u8) -> PersonPicture {
    let Drawing { canvas, below, .. } = draw(role, pose, facing, frame);
    PersonPicture {
        below_the_seat: below.into_image(),
        body: canvas.into_image(),
    }
}

/// The body without the legs, of who sits at a table with the back to who looks at the screen. Where the legs begin there is
/// no line: the whole person is below it, and a line there cuts the body in two.
#[must_use]
pub fn over_a_table(role: Role, pose: Pose, facing: Direction, frame: u8) -> PixelImage {
    let view = view_of(facing);
    let stance = Stance::of(pose, view, frame);
    let mut whole = Drawing::of(role, facing);
    whole.person(view, &stance);
    let mut without_legs = Drawing::of(role, facing);
    without_legs.person(
        view,
        &Stance {
            legs: Legs::Hidden,
            ..stance
        },
    );
    let mut body = whole.canvas;
    for (x, y) in body.positions() {
        let is_line = |ink: Ink| ink.tone == Tone::Line;
        let is_body = without_legs
            .canvas
            .get(x, y)
            .is_some_and(|ink| !is_line(ink));
        let is_around_the_body = body
            .get(x, y)
            .is_some_and(|ink| is_line(ink) && ink.material != whole.look.pants);
        if !is_body && !is_around_the_body {
            body.clear(x, y);
        }
    }
    body.into_image()
}

/// The light of the screen on who types, for when it is dark. It goes right over the image of the person, without the
/// colors of the hour.
#[must_use]
pub fn screen_light_on_person(role: Role, facing: Direction, frame: u8) -> PixelImage {
    let Drawing {
        canvas: person,
        look,
        ..
    } = draw(role, Pose::Typing, facing, frame);
    // Where the screen is, from the person.
    let side = match facing {
        Direction::NorthWest | Direction::SouthWest => -1,
        Direction::NorthEast | Direction::SouthEast => 1,
    };
    let is_skin = |x: i32, y: i32| {
        person
            .get(x, y)
            .is_some_and(|ink| ink.material == look.skin)
    };
    let mut light = person.another();
    let is_part = |x: i32, y: i32| person.get(x, y).is_some_and(|ink| ink.tone != Tone::Line);
    for (x, y) in person.positions() {
        // Only the side that looks to the screen.
        if !is_part(x, y) || x * side < -1 {
            continue;
        }
        let from_edge = (1..4)
            .take_while(|step| is_part(x + side * step, y))
            .count();
        let ink = match from_edge {
            // A hand is so small that a strong light would leave nothing of its color, most of all of a dark one.
            0 if is_skin(x, y) => Material::ScreenLight.deep(),
            _ if is_skin(x, y) => continue,
            0 => Material::ScreenLight.base(),
            1 => Material::ScreenLight.deep(),
            _ => continue,
        };
        light.set(x, y, ink);
    }
    light.into_image()
}

fn draw(role: Role, pose: Pose, facing: Direction, frame: u8) -> Drawing {
    let mut drawing = Drawing::of(role, facing);
    let view = view_of(facing);
    if pose == Pose::Sleeping && view == View::Back {
        drawing.sleeper(frame);
    } else {
        drawing.person(view, &Stance::of(pose, view, frame));
    }
    drawing
}

fn view_of(facing: Direction) -> View {
    match facing {
        Direction::NorthWest | Direction::NorthEast => View::Back,
        Direction::SouthEast | Direction::SouthWest => View::Front,
    }
}

struct Drawing {
    canvas: Canvas,
    /// What the seat of the chair covers.
    below: Canvas,
    look: PersonLook,
    is_mirrored: bool,
}

impl Drawing {
    /// Still empty.
    fn of(role: Role, facing: Direction) -> Self {
        let empty = Canvas::new(64, 68, (32, 55));
        Self {
            below: empty.another(),
            canvas: empty,
            look: PersonLook::of(role),
            // The grids look to the south east, or to the north west.
            is_mirrored: matches!(facing, Direction::SouthWest | Direction::NorthEast),
        }
    }

    fn person(&mut self, view: View, stance: &Stance) {
        if let Legs::OnFoot([near, far]) = stance.legs {
            self.leg(view, (1, -12 + stance.body.1), far);
            self.leg(view, (-4, -12 + stance.body.1), near);
        }
        // What is in front of the body is behind it for who looks from the back.
        if view == View::Back {
            self.held(stance);
        }
        if stance.arms != Arms::OverTheHead {
            self.arm(stance.far_arm, stance.body);
        }
        self.torso(view, stance.body);
        if let Legs::Seated { feet } = stance.legs {
            self.seated_legs(view, stance.body, feet);
        }
        let head = (stance.body.0 + stance.head.0, stance.body.1 + stance.head.1);
        let is_arm_below = stance.arms == Arms::BehindTheHead
            || (view == View::Back && self.look.hair_style.is_over_the_back());
        if is_arm_below {
            self.arm(stance.near_arm, stance.body);
        }
        self.head(view, head, stance.mood);
        if view == View::Front {
            self.held(stance);
        }
        if !is_arm_below {
            self.arm(stance.near_arm, stance.body);
        }
        if stance.arms == Arms::OverTheHead {
            self.arm(stance.far_arm, stance.body);
        }
        self.outline();
        if stance.mood == Mood::Worried {
            self.loose(&SWEAT, (head.0 + 8, head.1 - 33));
        }
        if let Some(confetti) = stance.confetti {
            self.loose(&CONFETTI[confetti], (-19, -52));
        }
        if matches!(stance.legs, Legs::OnFoot(_)) {
            self.shadow();
        }
    }

    /// Bent over the desk, with the head on the arms and the face to who looks at the screen: closed eyes tell more
    /// than the back of a head.
    fn sleeper(&mut self, frame: u8) {
        self.bent_back(frame);
        // The arms are above the thighs, or they would hide them.
        self.arm([(-9, -20), (-16, -17), (-20, -20)], (0, 0));
        // The face is drawn in the mirror, so the place is too.
        self.is_mirrored = true;
        self.head(View::Front, (9, 7), Mood::Asleep);
        self.is_mirrored = false;
        // After the head: the end of a head scarf would cut the thighs.
        self.seated_legs(View::Back, BODY_OF_A_SLEEPER, FEET_OF_A_SLEEPER);
        self.arm([(-4, -19), (-10, -16), (-16, -17)], (0, 0));
        self.outline();
    }

    /// Around both parts, but never between a thigh and its shin: a line there cuts the leg at the knee.
    fn outline(&mut self) {
        self.canvas.outline();
        self.below.outline();
        for (x, y) in self.canvas.positions() {
            let is_line_of_the_leg = self
                .canvas
                .get(x, y)
                .is_some_and(|ink| ink.tone == Tone::Line && ink.material == self.look.pants);
            let has_the_shin = self
                .below
                .get(x, y)
                .is_some_and(|ink| ink.tone != Tone::Line);
            if is_line_of_the_leg && has_the_shin {
                self.canvas.clear(x, y);
            }
        }
    }

    fn bent_back(&mut self, frame: u8) {
        let breath = -i32::from(frame % 2);
        let mut back = self.canvas.another();
        self.grid(&mut back, BENT_BACK, (-7, -21 + breath));
        self.add(&back);
    }

    fn add(&mut self, layer: &Canvas) {
        let mut layer = layer.clone();
        self.mirror_and_light(&mut layer);
        self.canvas.put(&layer, true);
    }

    fn mirror_and_light(&self, layer: &mut Canvas) {
        if self.is_mirrored {
            *layer = layer.mirrored();
        }
        layer.light_from_upper_left();
    }

    fn grid(&self, layer: &mut Canvas, rows: &[&str], at: Point) {
        layer.grid(rows, at, |letter| self.look.ink_of(letter));
    }

    fn leg(&mut self, view: View, hip: Point, foot: Point) {
        let mut leg = self.canvas.another();
        for y in hip.1..foot.1 {
            let x = hip.0 + (foot.0 - hip.0) * (y - hip.1) / (foot.1 - hip.1).max(1);
            leg.fill(x, y, 4, 1, self.look.pants.base());
        }
        let (rows, dx) = view.shoe();
        self.grid(&mut leg, rows, (foot.0 + dx, foot.1 - 2));
        self.add(&leg);
    }

    /// Both legs come out of one hip, right below the shirt: the thighs lie on the seat, the knees bend at its edge and
    /// the feet are on the floor. The farther one is in the shadow of the other, and that is all that separates them: a
    /// line there, or at the hip, looks like a cut.
    fn seated_legs(&mut self, view: View, body: Point, [near, far]: [i32; 2]) {
        let pants = self.look.pants;
        let mut thighs = self.canvas.another();
        let mut shins = self.canvas.another();
        for (side, foot, ink) in [(-SIDE, far, pants.shade()), (SIDE, near, pants.base())] {
            self.seated_leg((&mut thighs, &mut shins), view, (side, foot), ink);
        }
        let (mut over, mut below) = match view {
            // One piece, for the light to leave no mark at the knee.
            View::Front => {
                shins.put(&thighs, false);
                (shins, thighs.another())
            }
            View::Back => (thighs, shins),
        };
        close_holes(&mut over, pants.shade());
        self.mirror_and_light(&mut over);
        self.mirror_and_light(&mut below);
        for (x, y) in self.canvas.positions() {
            let is_over_the_shirt = self
                .canvas
                .get(x, y)
                .is_some_and(|ink| ink.material != pants);
            // Who is seen from the back has the thighs before the body, and they rise on the screen.
            let is_above_the_hip = view == View::Front && y <= body.1 + HEM;
            if is_over_the_shirt && view == View::Back || is_above_the_hip {
                over.clear(x, y);
            }
        }
        self.below.put(&below, false);
        self.canvas.put(&over, false);
    }

    /// The foot is `foot` units before the middle of the chair, and `side` is from the middle to the lower left.
    fn seated_leg(
        &self,
        (thighs, shins): (&mut Canvas, &mut Canvas),
        view: View,
        (side, foot): (i32, i32),
        ink: Ink,
    ) {
        let (thigh, shin) = bones(view, side, foot);
        for (x, y) in thigh {
            thighs.fill(x - 2, y - 1, 4, 4, ink);
        }
        for (x, y) in &shin {
            shins.fill(x - 2, *y, 4, 1, ink);
        }
        let ground = on_the_chair(view, side, foot, 0);
        let (rows, dx) = view.shoe();
        self.grid(shins, rows, (ground.0 - 2 + dx, ground.1 - 2));
    }

    fn arm(&mut self, [shoulder, elbow, hand]: [Point; 3], (x, y): Point) {
        let mut arm = self.canvas.another();
        let sleeve = self.look.top.base();
        let moved = |point: Point| (point.0 + x, point.1 + y);
        line(&mut arm, moved(shoulder), moved(elbow), sleeve);
        line(
            &mut arm,
            moved(elbow),
            moved(hand),
            self.look.lower_sleeve().base(),
        );
        let (hand_x, hand_y) = moved(hand);
        let is_up = hand.1 < elbow.1 - 2;
        let reach = if (hand.0 - elbow.0).abs() > 2 {
            (hand.0 - elbow.0).signum()
        } else {
            0
        };
        if hand.1 <= -33 {
            // Open, for everybody to see it.
            self.grid(&mut arm, OPEN_HAND, (hand_x - 1, hand_y - 4));
        } else {
            // It goes on in the direction of the arm.
            let rise = if is_up { -3 } else { 1 - reach.abs() };
            let skin = self.look.skin.base();
            arm.fill(hand_x + reach * 2, hand_y + rise, 3, 3, skin);
        }
        self.add(&arm);
    }

    fn torso(&mut self, view: View, (x, y): Point) {
        let mut torso = self.canvas.another();
        let at = (x - 5, y - 23);
        self.grid(&mut torso, TORSO, at);
        self.grid(&mut torso, self.look.clothes_detail(view), at);
        self.add(&torso);
    }

    fn head(&mut self, view: View, (x, y): Point, mood: Mood) {
        let mut head = self.canvas.another();
        self.grid(&mut head, view.head(), (x - 6, y - 34));
        if view == View::Front {
            self.grid(&mut head, mood.face(), (x - 6, y - 29));
        }
        self.add(&head);
        if self.look.has_beard {
            let (rows, dx, dy) = view.beard(mood);
            self.on_the_face(rows, (x + dx, y + dy));
        }
        let (rows, dx, dy) = self.look.hair_style.rows(view);
        self.piece(rows, (x + dx, y + dy));
        if view == View::Front && self.look.has_glasses {
            self.on_the_face(mood.glasses(), (x - 6, y - 30));
        }
        if view == View::Back && self.look.hair_style.shows_the_ear() {
            let (rows, dx, dy) = grids::EAR;
            self.piece(rows, (x + dx, y + dy));
        }
    }

    fn piece(&mut self, rows: &[&str], at: Point) {
        let mut piece = self.canvas.another();
        self.grid(&mut piece, rows, at);
        self.add(&piece);
    }

    /// Without a line around it, which would cover the eyes.
    fn on_the_face(&mut self, rows: &[&str], at: Point) {
        let mut piece = self.canvas.another();
        self.grid(&mut piece, rows, at);
        if self.is_mirrored {
            piece = piece.mirrored();
        }
        self.canvas.put(&piece, false);
    }

    fn held(&mut self, stance: &Stance) {
        match stance.held {
            Some(Held::Sheet(at)) => self.piece(&SHEET, at),
            Some(Held::Mug { at, steam }) => {
                self.piece(MUG, at);
                self.loose(grids::STEAM[steam], (at.0 + 1, at.1 - 7));
            }
            None => {}
        }
    }

    /// Something in the air, without a line around it.
    fn loose(&mut self, rows: &[&str], at: Point) {
        let mut loose = self.canvas.another();
        self.grid(&mut loose, rows, at);
        for (x, y) in loose.positions() {
            if let Some(ink) = loose.get(x, y)
                && self.canvas.get(x, y).is_none()
            {
                self.canvas.set(x, y, ink);
            }
        }
    }

    /// On the floor, only where the person is not.
    fn shadow(&mut self) {
        for (x, y) in self.canvas.positions() {
            let (dx, dy) = (2 * x + 1, 2 * (2 * y - 1) + 1);
            if self.canvas.get(x, y).is_none() && dx * dx + dy * dy <= 19 * 19 {
                self.canvas.set(x, y, Material::Shadow.shade());
            }
        }
    }
}

/// Where a point over the floor is on the picture: that far before the middle of the chair, and to the lower left of it.
fn on_the_chair(view: View, side: i32, forward: i32, h: i32) -> Point {
    match view {
        View::Front => (forward - side, (forward + side).div_euclid(2) - h),
        View::Back => (-forward - side - 1, (side - forward).div_euclid(2) - h),
    }
}

/// Where the two knees part, one pixel may be of none of them. The line around the person would make a dark spot of it.
fn close_holes(layer: &mut Canvas, ink: Ink) {
    let is_painted = |(x, y): Point| layer.get(x, y).is_some();
    let is_hole = |(x, y): &Point| {
        let around = [(x - 1, *y), (x + 1, *y), (*x, y - 1), (*x, y + 1)];
        !is_painted((*x, *y)) && around.into_iter().all(is_painted)
    };
    let holes: Vec<Point> = layer.positions().filter(is_hole).collect();
    for (x, y) in holes {
        layer.set(x, y, ink);
    }
}

/// The middle of a thigh, from the hip to the knee, and of its shin, from the knee to the floor.
fn bones(view: View, side: i32, foot: i32) -> (Vec<Point>, Vec<Point>) {
    let knee = match view {
        View::Front => KNEE,
        View::Back => KNEE_FROM_BEHIND,
    };
    let thigh = (-HALF_SEAT / 2..=knee).map(|forward| on_the_chair(view, side, forward, THIGH));
    let (bend, ground) = (
        on_the_chair(view, side, knee, THIGH),
        on_the_chair(view, side, foot, 0),
    );
    let shin = (bend.1..=ground.1).map(|y| {
        let x = bend.0 + (ground.0 - bend.0) * (y - bend.1) / (ground.1 - bend.1).max(1);
        (x, y)
    });
    (thigh.collect(), shin.collect())
}

/// A round pen of three pixels, from one point to the other.
fn line(canvas: &mut Canvas, from: Point, to: Point, ink: Ink) {
    let steps = (to.0 - from.0).abs().max((to.1 - from.1).abs()).max(1);
    let between = |from: i32, to: i32, step: i32| {
        from + ((to - from) * step * 2 + steps).div_euclid(2 * steps)
    };
    for step in 0..=steps {
        let x = between(from.0, to.0, step);
        let y = between(from.1, to.1, step);
        canvas.fill(x, y - 1, 3, 3, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOODS: [Mood; 5] = [
        Mood::Calm,
        Mood::Happy,
        Mood::Worried,
        Mood::Focused,
        Mood::Asleep,
    ];

    fn head_of(look: PersonLook, mood: Mood) -> Canvas {
        let mut drawing = Drawing {
            canvas: Canvas::new(48, 64, (24, 53)),
            below: Canvas::new(48, 64, (24, 53)),
            look,
            is_mirrored: false,
        };
        drawing.head(View::Front, (0, 0), mood);
        drawing.canvas
    }

    /// The body and the legs of who sits, without the arms, which may be over them. What the seat covers is there too.
    struct Seated {
        shape: Canvas,
        view: View,
        body: Point,
        feet: [i32; 2],
        look: PersonLook,
        is_mirrored: bool,
    }

    impl Seated {
        fn of(role: Role, pose: Pose, facing: Direction, frame: u8) -> Self {
            let empty = Canvas::new(64, 68, (32, 55));
            let mut drawing = Drawing {
                below: empty.another(),
                canvas: empty,
                look: PersonLook::of(role),
                is_mirrored: matches!(facing, Direction::SouthWest | Direction::NorthEast),
            };
            let view = match facing {
                Direction::NorthWest | Direction::NorthEast => View::Back,
                Direction::SouthEast | Direction::SouthWest => View::Front,
            };
            let (body, feet) = if pose == Pose::Sleeping && view == View::Back {
                drawing.bent_back(frame);
                (BODY_OF_A_SLEEPER, FEET_OF_A_SLEEPER)
            } else {
                let stance = Stance::of(pose, view, frame);
                drawing.torso(view, stance.body);
                let Legs::Seated { feet } = stance.legs else {
                    panic!("{pose:?} has no legs on a chair");
                };
                (stance.body, feet)
            };
            drawing.seated_legs(view, body, feet);
            drawing.outline();
            let mut shape = drawing.below.another();
            shape.put(&drawing.below, false);
            shape.put(&drawing.canvas, false);
            Self {
                shape,
                view,
                body,
                feet,
                look: drawing.look,
                is_mirrored: drawing.is_mirrored,
            }
        }

        fn get(&self, (x, y): Point) -> Option<Ink> {
            let x = if self.is_mirrored { -x - 1 } else { x };
            self.shape.get(x, y)
        }

        /// `None` also for the line around something.
        fn inside(&self, at: Point) -> Option<Material> {
            let ink = self.get(at).filter(|ink| ink.tone != Tone::Line)?;
            Some(ink.material)
        }

        fn legs(&self) -> [(i32, i32); 2] {
            [(SIDE, self.feet[0]), (-SIDE, self.feet[1])]
        }
    }

    /// Everybody who looks different.
    pub(super) fn everybody() -> impl Iterator<Item = Role> {
        std::iter::once(Role::Orchestrator)
            .chain((1..=7).flat_map(|number| [Role::Implementer(number), Role::Reviewer(number)]))
    }

    fn everybody_who_sits() -> impl Iterator<Item = (String, Seated)> {
        everybody().flat_map(|role| {
            let poses = Pose::ALL.into_iter().filter(|pose| pose.is_seated());
            poses.flat_map(move |pose| {
                pose.directions().iter().flat_map(move |facing| {
                    (0..pose.frames()).map(move |frame| {
                        let name = format!("{role:?} {pose:?} {facing:?} {frame}");
                        (name, Seated::of(role, pose, *facing, frame))
                    })
                })
            })
        })
    }

    /// The body, the hip, the thigh, the shin and the shoe are one shape, for each of the two legs: no line and no hole
    /// is on the way from the shirt to the floor.
    #[test]
    fn both_legs_of_who_sits_are_joined_to_the_body() {
        for (name, seated) in everybody_who_sits() {
            for (side, foot) in seated.legs() {
                let (thigh, shin) = bones(seated.view, side, foot);
                // From the last rows of the shirt (who sleeps breathes) down to the hip, and then along the bones.
                let hip = thigh[0];
                let from_the_shirt: Vec<_> = (seated.body.1 + HEM - 1..hip.1)
                    .map(|y| (hip.0, y))
                    .collect();
                let materials: Vec<_> = from_the_shirt
                    .iter()
                    .chain(&thigh)
                    .chain(&shin)
                    .map(|at| {
                        let material = seated.inside(*at);
                        material.unwrap_or_else(|| panic!("{name}, leg {side}: cut at {at:?}"))
                    })
                    .collect();
                let pants = seated.look.pants;
                assert_ne!(materials[0], pants, "{name}, leg {side}: above the hem");
                assert!(materials.contains(&pants), "{name}, leg {side}");
                assert_ne!(
                    materials.last(),
                    Some(&pants),
                    "{name}, leg {side}: no shoe"
                );
                // From the knee on nothing is before the leg: trousers, and then the shoe.
                let from_the_knee = &materials[materials.len() - shin.len() - 1..];
                let changes = from_the_knee.windows(2).filter(|pair| pair[0] != pair[1]);
                assert_eq!(from_the_knee[0], pants, "{name}, leg {side}: no knee");
                assert_eq!(changes.count(), 1, "{name}, leg {side}: {materials:?}");
                // From behind the body is before the start of the thigh. From the front nothing is, from the hip on.
                if seated.view == View::Front {
                    let changes = materials.windows(2).filter(|pair| pair[0] != pair[1]);
                    let of_the_trousers = changes.filter(|pair| pair.contains(&pants)).count();
                    assert_eq!(of_the_trousers, 2, "{name}, leg {side}: {materials:?}");
                }
            }
        }
    }

    /// The two thighs start at the same height, right below the shirt.
    #[test]
    fn the_trousers_start_right_below_the_shirt() {
        for (name, seated) in everybody_who_sits() {
            if seated.view == View::Back {
                continue;
            }
            let hem = seated.body.1 + HEM;
            let pants = seated.look.pants;
            for (side, _) in seated.legs() {
                let x = seated.body.0 - side;
                let above = seated.inside((x, hem));
                assert!(
                    above.is_some_and(|above| above != pants),
                    "{name}: {above:?}"
                );
                assert_eq!(
                    seated.inside((x, hem + 1)),
                    Some(pants),
                    "{name}, leg {side}"
                );
            }
        }
    }

    #[test]
    fn who_sits_has_the_hips_on_the_seat_and_the_feet_on_the_floor() {
        for (name, seated) in everybody_who_sits() {
            for (side, foot) in seated.legs() {
                // Right over the top of the seat, before the body.
                let (x, y) = on_the_chair(seated.view, side, HALF_SEAT - 1, SEAT_HEIGHT);
                let pants = Some(seated.look.pants);
                assert_eq!(
                    seated.inside((x, y)),
                    pants,
                    "{name}: the thigh is in the air"
                );
                let (x, y) = on_the_chair(seated.view, side, foot, 0);
                assert!(
                    seated.get((x, y)).is_some(),
                    "{name}: the foot is in the air"
                );
                // The point of a shoe is before the foot.
                assert!(
                    seated.get((x, y + 6)).is_none(),
                    "{name}: the foot is in the floor"
                );
            }
        }
    }

    /// Not even its line, or the person seems to wear a mask.
    #[test]
    fn no_beard_covers_an_eye() {
        let bearded: Vec<_> = (1..=7)
            .flat_map(|number| [Role::Implementer(number), Role::Reviewer(number)])
            .filter(|role| PersonLook::of(*role).has_beard)
            .collect();
        assert_eq!(bearded.len(), 3);
        for role in bearded {
            let look = PersonLook::of(role);
            let mut shaved = look;
            shaved.has_beard = false;
            for mood in MOODS {
                let (with_beard, without) = (head_of(look, mood), head_of(shaved, mood));
                for (y, row) in (-29..).zip(mood.face()) {
                    for (x, letter) in (-6..).zip(row.chars()) {
                        if matches!(letter, 'w' | 'e' | 'S') {
                            assert_eq!(
                                with_beard.get(x, y),
                                without.get(x, y),
                                "{role:?} {mood:?} at {x}, {y}"
                            );
                        }
                    }
                }
            }
        }
    }

    /// Or the stripes of it are all that is seen of a dark hand.
    #[test]
    fn the_light_of_the_screen_is_weak_on_the_skin() {
        for role in [Role::Orchestrator, Role::Implementer(2), Role::Reviewer(3)] {
            let drawing = draw(role, Pose::Typing, Direction::NorthWest, 0);
            let skin = drawing.look.skin;
            let image = drawing
                .canvas
                .positions()
                .map(|(x, y)| drawing.canvas.get(x, y));
            let light = screen_light_on_person(role, Direction::NorthWest, 0);
            for (ink, light) in image.zip(light.rgba.as_chunks::<4>().0) {
                if ink.is_some_and(|ink| ink.material == skin) {
                    assert!(light[3] <= 40, "{role:?}: {}", light[3]);
                }
            }
        }
    }
}
