//! The people of the office. A person is put together in layers over the joints of a pose: the legs, the body with its
//! clothes, the head with its face, the hair and an accessory. So a pose is only a few points, and everybody can do all of
//! them.

mod accessories;
mod body;
mod clothes;
mod face;
mod hair;
mod held;
#[cfg(test)]
mod legs_on_the_chair;
mod look_choices;
mod looks;
mod neighbours;
mod stances;
mod team_looks;
#[cfg(test)]
mod tests;

pub use self::look_choices::{LookClash, LookPart};
use self::looks::VARIED;
pub use self::looks::{Accessory, Beard, BodyShape, Bottom, Glasses, HairStyle, PersonLook, Top};
pub(super) use self::neighbours::{LOOKS_OF_NEIGHBOURS, cyclist, light_of_a_cyclist, neighbour};
use self::stances::{Arms, Legs, Mood, SEATED_FROM_BEHIND, Stance};
pub use self::team_looks::TeamLooks;
use super::brush::Brush;
use super::canvas::{Canvas, PixelImage};
use super::palette::{Ink, Material, Tone};
use crate::office_life::{Direction, Pose};

/// How many [`varied_person`] has.
pub const VARIED_PEOPLE: usize = VARIED.len();

/// From where a person is seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    /// Who looks to the lower right.
    Front,
    /// Who looks to the upper left.
    Back,
}

/// The two pictures of somebody. Who stands has nothing in the first one.
#[derive(Debug, Clone)]
pub struct PersonPicture {
    /// The legs of somebody who sits with the back to who looks at the screen: the seat is over them.
    pub below_the_seat: PixelImage,
    pub body: PixelImage,
}

/// How high the top of the head is, over the floor, in pairs of pixels of the art. The point of a balloon goes there.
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
pub fn person(look: PersonLook, pose: Pose, facing: Direction, frame: u8) -> PersonPicture {
    draw(look, pose, facing, frame).into_picture()
}

/// The body without the legs, of who sits at a table with the back to who looks at the screen. Where the legs begin there is
/// no line: the whole person is below it, and a line there cuts the body in two.
#[must_use]
pub fn over_a_table(look: PersonLook, pose: Pose, facing: Direction, frame: u8) -> PixelImage {
    let look = look.worn();
    let view = view_of(facing);
    let stance = Stance::of(pose, view, frame);
    let mut whole = Drawing::of(look, facing);
    whole.person(view, &stance);
    let mut without_legs = Drawing::of(look, facing);
    let legs = Legs::Hidden;
    without_legs.person(view, &Stance { legs, ..stance });
    let mut body = whole.canvas;
    for (x, y) in body.positions_of_the_drawing() {
        let is_line = |ink: Ink| ink.tone == Tone::Line;
        let is_body = without_legs
            .canvas
            .get(x, y)
            .is_some_and(|ink| !is_line(ink));
        let is_around_the_body = body
            .get(x, y)
            .is_some_and(|ink| is_line(ink) && ink.material != look.pants);
        if !is_body && !is_around_the_body {
            body.clear(x, y);
        }
    }
    body.into_image()
}

/// Somebody of whom no role has the look. Together they show every option of the hair, of the clothes and of the accessories.
#[must_use]
pub fn varied_person(number: usize, pose: Pose, facing: Direction, frame: u8) -> PersonPicture {
    let look = VARIED[number % VARIED.len()];
    draw(look, pose, facing, frame).into_picture()
}

/// The light of the screen on who types, for when it is dark. It goes right over the image of the person, without the
/// colors of the hour.
#[must_use]
pub fn screen_light_on_person(look: PersonLook, facing: Direction, frame: u8) -> PixelImage {
    let Drawing {
        canvas: person,
        look,
        ..
    } = draw(look, Pose::Typing, facing, frame);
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
    for (x, y) in person.positions_of_the_drawing() {
        // Only the side that looks to the screen.
        if !is_part(x, y) || x * side < -2 {
            continue;
        }
        let from_edge = (1..6)
            .take_while(|step| is_part(x + side * step, y))
            .count();
        let ink = match from_edge {
            // A hand is so small that a strong light would leave nothing of its color, most of all of a dark one.
            0 | 1 if is_skin(x, y) => Material::ScreenLight.deep(),
            _ if is_skin(x, y) => continue,
            0 | 1 => Material::ScreenLight.base(),
            2 | 3 => Material::ScreenLight.deep(),
            _ => continue,
        };
        light.set(x, y, ink);
    }
    light.into_image()
}

fn draw(look: PersonLook, pose: Pose, facing: Direction, frame: u8) -> Drawing {
    let mut drawing = Drawing::of(look, facing);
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
    brush: Brush,
}

/// Right below the arms of who sleeps on a desk, in pixels.
const EDGE_OF_THE_DESK: i32 = -26;

impl Drawing {
    /// Still empty.
    fn of(look: PersonLook, facing: Direction) -> Self {
        Self::on(Canvas::new(128, 136, (64, 110)), look, facing)
    }

    fn on(empty: Canvas, look: PersonLook, facing: Direction) -> Self {
        // The places are of who looks to the lower right, or to the upper left.
        let is_mirrored = matches!(facing, Direction::SouthWest | Direction::NorthEast);
        Self {
            below: empty.another(),
            canvas: empty,
            look: look.worn(),
            brush: Brush::new(is_mirrored),
        }
    }

    fn into_picture(self) -> PersonPicture {
        PersonPicture {
            below_the_seat: self.below.into_image(),
            body: self.canvas.into_image(),
        }
    }

    fn person(&mut self, view: View, stance: &Stance) {
        let feet = self.brush;
        let body = feet.moved(stance.body);
        let head = body.moved(stance.head);
        let [near_arm, far_arm] = self.arms_of(stance);
        let is_over_the_head = stance.arms == Arms::OverTheHead;
        let are_on_the_keys = stance.arms == Arms::OnTheKeys;
        let is_arm_below = stance.arms == Arms::BehindTheHead
            || (view == View::Back && self.look.hair_style.is_over_the_back());

        // What is in front of the body is behind it for who looks from the back.
        if view == View::Back {
            self.held(body, stance);
        }
        match stance.legs {
            Legs::OnFoot(legs) => self.legs_on_foot(view, body, legs),
            Legs::Seated { feet } => self.seated_legs(view, feet),
            Legs::Hidden => {}
        }
        if !is_over_the_head {
            self.arm(body, far_arm, are_on_the_keys, true);
        }
        self.torso(view, body, matches!(stance.legs, Legs::Seated { .. }));
        if is_arm_below {
            self.arm(body, near_arm, are_on_the_keys, false);
        }
        self.head(view, head, stance.mood);
        if view == View::Front {
            self.held(body, stance);
        }
        if !is_arm_below {
            self.arm(body, near_arm, are_on_the_keys, false);
        }
        if is_over_the_head {
            self.arm(body, far_arm, are_on_the_keys, false);
        }
        self.outline();
        if stance.mood == Mood::Worried {
            self.sweat(head);
        }
        if let Some(confetti) = stance.confetti {
            self.confetti(confetti);
        }
        if matches!(stance.legs, Legs::OnFoot(_)) {
            self.shadow();
        }
    }

    /// Bent over the desk, with the head on the arms and the face to who looks at the screen: closed eyes tell more
    /// than the back of a head.
    fn sleeper(&mut self, frame: u8) {
        let brush = self.brush;
        let Legs::Seated { feet } = SEATED_FROM_BEHIND else {
            return;
        };
        self.seated_legs(View::Back, feet);
        self.bent_back(frame);
        self.arm(
            brush,
            [(-6.5, -19.0), (-14.0, -16.4), (-18.4, -19.4)],
            true,
            true,
        );
        // The face looks to the other side, so the place of the head is mirrored too.
        let mirrored = Brush::new(!brush.is_mirrored).moved((9.0, 7.0));
        let without_the_head = self.canvas.clone();
        self.head(View::Front, mirrored, Mood::Asleep);
        // Long hair and a scarf lie on the desk. Nothing of them goes on below the arm, to the lap.
        for (x, y) in self.canvas.positions_of_the_drawing() {
            if y >= EDGE_OF_THE_DESK {
                match without_the_head.get(x, y) {
                    // The line that the cut took away: brown hair and brown trousers would be one thing.
                    Some(ink) if y == EDGE_OF_THE_DESK => {
                        let hair = self.canvas.get(x, y).filter(|above| *above != ink);
                        let line = hair.map(|hair| hair.material.line());
                        self.canvas.set(x, y, line.unwrap_or(ink));
                    }
                    Some(ink) => self.canvas.set(x, y, ink),
                    None => self.canvas.clear(x, y),
                }
            }
        }
        self.arm(
            brush,
            [(-3.0, -18.0), (-8.6, -15.0), (-14.6, -16.4)],
            true,
            false,
        );
        self.outline();
    }

    /// Around both parts, but never between a thigh and its shin: a line there cuts the leg at the knee.
    fn outline(&mut self) {
        let shins = self.below.clone();
        self.canvas.outline();
        self.below.outline();
        for (x, y) in self.canvas.positions_of_the_drawing() {
            let is_line_of_the_leg = self
                .canvas
                .get(x, y)
                .is_some_and(|ink| ink.tone == Tone::Line && ink.material == self.look.pants);
            if is_line_of_the_leg && shins.get(x, y).is_some() {
                self.canvas.clear(x, y);
            } else if is_line_of_the_leg && self.is_inside_the_trousers(x, y) {
                self.canvas.set(x, y, self.look.pants.deep());
            }
        }
    }

    /// Where the space between the two legs ends: the line of one pixel there looks like a spot.
    fn is_inside_the_trousers(&self, x: i32, y: i32) -> bool {
        [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]
            .into_iter()
            .all(|(x, y)| {
                let ink = self.canvas.get(x, y);
                ink.is_some_and(|ink| ink.material == self.look.pants && ink.tone != Tone::Line)
            })
    }

    /// Something in the air, without a line around it.
    fn loose(&mut self, layer: &Canvas) {
        for (x, y) in layer.positions_of_the_drawing() {
            if let Some(ink) = layer.get(x, y)
                && self.canvas.get(x, y).is_none()
            {
                self.canvas.set(x, y, ink);
            }
        }
    }

    /// On the floor, only where the person is not.
    fn shadow(&mut self) {
        let mut shadow = self.canvas.another();
        let middle = (0.0, 0.75);
        let (edge, inside) = (Material::Shadow.base(), Material::Shadow.shade());
        self.brush.ellipse(&mut shadow, middle, (9.5, 4.75), edge);
        self.brush.ellipse(&mut shadow, middle, (8.0, 4.0), inside);
        self.loose(&shadow);
    }
}
