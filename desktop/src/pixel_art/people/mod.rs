//! The people of the office. A person is put together from pieces: legs and arms are lines between joints, and the
//! head, the hair and the clothes are grids. So a pose is only a few points, and everybody can do all of them.

mod grids;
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
use crate::office_life::{Direction, Pose};

/// Relative to the center of the tile, or to the body.
type Point = (i32, i32);

/// How high the top of the head is, over the floor. The point of a balloon goes there.
#[must_use]
pub fn height_of_head(pose: Pose) -> i32 {
    match pose {
        Pose::Typing | Pose::Reading | Pose::Resting | Pose::Sitting => 38,
        Pose::HoldingHead => 35,
        Pose::Sleeping => 31,
        _ => 41,
    }
}

/// Every image of a person has the same size and anchor.
#[must_use]
pub fn person(role: Role, pose: Pose, facing: Direction, frame: u8) -> PixelImage {
    draw(role, pose, facing, frame).canvas.into_image()
}

/// The light of the screen on who types, for when it is dark. It goes right over the image of the person, without the
/// colors of the hour.
#[must_use]
pub fn screen_light_on_person(role: Role, frame: u8) -> PixelImage {
    let Drawing {
        canvas: person,
        look,
        ..
    } = draw(role, Pose::Typing, Direction::NorthWest, frame);
    let is_skin = |x: i32, y: i32| {
        person
            .get(x, y)
            .is_some_and(|ink| ink.material == look.skin)
    };
    let mut light = person.another();
    let is_part = |x: i32, y: i32| person.get(x, y).is_some_and(|ink| ink.tone != Tone::Line);
    for (x, y) in person.positions() {
        // Only the side that looks to the screen.
        if !is_part(x, y) || x > 1 {
            continue;
        }
        let from_edge = (1..4).take_while(|step| is_part(x - step, y)).count();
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
    let mut drawing = Drawing {
        canvas: Canvas::new(48, 64, (24, 53)),
        look: PersonLook::of(role),
        // The grids look to the south east, or to the north west.
        is_mirrored: matches!(facing, Direction::SouthWest | Direction::NorthEast),
    };
    if pose == Pose::Sleeping {
        drawing.sleeper(frame);
        return drawing;
    }
    let view = match facing {
        Direction::NorthWest | Direction::NorthEast => View::Back,
        Direction::SouthEast | Direction::SouthWest => View::Front,
    };
    drawing.person(view, &Stance::of(pose, view, frame));
    drawing
}

struct Drawing {
    canvas: Canvas,
    look: PersonLook,
    is_mirrored: bool,
}

impl Drawing {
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
            self.seated_leg((3, -7), feet[1]);
            self.seated_leg((-4, -5), feet[0]);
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
        self.canvas.outline();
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
        let breath = -i32::from(frame % 2);
        let mut back = self.canvas.another();
        self.grid(&mut back, BENT_BACK, (-8, -20 + breath));
        self.add(&back);
        self.arm([(-9, -17), (-16, -14), (-20, -17)], (0, 0));
        // The face is drawn in the mirror, so the place is too.
        self.is_mirrored = true;
        self.head(View::Front, (9, 10), Mood::Asleep);
        self.is_mirrored = false;
        self.arm([(-4, -14), (-10, -11), (-16, -13)], (0, 0));
        self.canvas.outline();
    }

    fn add(&mut self, layer: &Canvas) {
        let mut layer = if self.is_mirrored {
            layer.mirrored()
        } else {
            layer.clone()
        };
        layer.light_from_upper_left();
        self.canvas.put(&layer, true);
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

    /// To the front until the knee, and then down.
    fn seated_leg(&mut self, hip: Point, foot: Point) {
        let mut leg = self.canvas.another();
        let pants = self.look.pants.base();
        let knee = (foot.0 - 1, hip.1 + 3);
        for x in hip.0..knee.0 + 4 {
            let y = hip.1 + (x - hip.0) / 2;
            leg.fill(x, y.min(knee.1) - 2, 1, 5, pants);
        }
        leg.fill(knee.0, knee.1, 4, (foot.1 - knee.1).max(1), pants);
        let (rows, dx) = View::Front.shoe();
        self.grid(&mut leg, rows, (foot.0 - 1 + dx, foot.1 - 2));
        self.add(&leg);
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
            look,
            is_mirrored: false,
        };
        drawing.head(View::Front, (0, 0), mood);
        drawing.canvas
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
            let light = screen_light_on_person(role, 0);
            for (ink, light) in image.zip(light.rgba.as_chunks::<4>().0) {
                if ink.is_some_and(|ink| ink.material == skin) {
                    assert!(light[3] <= 40, "{role:?}: {}", light[3]);
                }
            }
        }
    }
}
