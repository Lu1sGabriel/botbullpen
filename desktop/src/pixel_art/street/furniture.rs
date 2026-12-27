//! What the city put on the sidewalks, in the park and at the court.

use super::voxels::{Face, from_the_middle, lit, only_what_gives_light, scatter, turned, voxels};
use crate::office_life::Direction;
use crate::pixel_art::canvas::Canvas;
use crate::pixel_art::palette::Material;

/// How far from its pole a street lamp gives light, over the road.
pub(super) const REACH_OF_A_LAMP: i32 = 16;

/// On the screen, with its line around. The arm that goes away from who looks is higher there than the pole.
pub(super) const HEIGHT_OF_A_STREET_LAMP: i32 = 67;

/// Its arm goes over the road. The light is only in [`light_of_the_street_lamp`].
pub(super) fn street_lamp(to: Direction) -> Canvas {
    let mut lamp = shape_of_the_street_lamp(to);
    lamp.outline();
    lamp
}

pub(super) fn light_of_the_street_lamp(to: Direction) -> Canvas {
    only_what_gives_light(&shape_of_the_street_lamp(to))
}

fn shape_of_the_street_lamp(to: Direction) -> Canvas {
    const TOP: i32 = 54;
    turned(to, [22, 3, TOP + 2], |front, right, h| {
        let side = from_the_middle(right);
        let is_foot = h < 4 && (-2..2).contains(&front) && side < 2;
        let is_pole = front == 0 && right == 0 && h < TOP;
        let is_arm = right == 0 && h == TOP && (0..18).contains(&front);
        let is_lamp = side < 2 && (TOP - 4..TOP).contains(&h) && (11..20).contains(&front);
        if is_foot || is_pole || is_arm {
            Some(Material::Graphite.light())
        } else if is_lamp {
            Some(if h < TOP - 2 {
                Material::Glow.light()
            } else {
                Material::Graphite.light()
            })
        } else {
            None
        }
    })
}

pub(super) fn bench(looks_to: Direction) -> Canvas {
    let mut canvas = turned(looks_to, [6, 13, 16], |front, right, h| {
        let side = from_the_middle(right);
        let is_seat = (6..8).contains(&h) && (-3..5).contains(&front) && side < 12;
        let is_back = h >= 8 && front == -4 && side < 12 && h != 11;
        let is_leg = h < 6 && (9..11).contains(&side) && (front == -3 || front == 3);
        if is_seat || is_back {
            Some(Material::Walnut.light())
        } else {
            is_leg.then(|| Material::Graphite.base())
        }
    });
    canvas.outline();
    canvas
}

pub(super) fn bin() -> Canvas {
    let mut canvas = voxels(-3..3, -3..3, 0..12, |a, b, h, face| {
        let is_corner = from_the_middle(a) == 2 && from_the_middle(b) == 2;
        let material = if h > 9 {
            Material::Graphite
        } else {
            Material::Pine
        };
        (!is_corner).then(|| lit(material.light(), face))
    });
    canvas.outline();
    canvas
}

pub(super) fn hydrant() -> Canvas {
    let mut canvas = voxels(-3..3, -3..3, 0..12, |a, b, h, face| {
        let square = (2 * a + 1).pow(2) + (2 * b + 1).pow(2);
        let is_part = match h {
            0 | 9 => square <= 26,
            11 => square <= 4,
            5 | 6 => square <= 14 || b == 0 || b == -1,
            _ => square <= 14,
        };
        is_part.then(|| lit(Material::CarRed.light(), face))
    });
    canvas.outline();
    canvas
}

/// A roof and a bench, for who looks to the road.
pub(super) fn bus_stop(looks_to: Direction) -> Canvas {
    const ROOF: i32 = 44;
    let mut canvas = turned(looks_to, [8, 24, ROOF + 2], |front, right, h| {
        let side = from_the_middle(right);
        let is_roof = h >= ROOF;
        let is_post = h < ROOF && front == -6 && (side == 22 || side == 8);
        let is_front_post = h < ROOF && front == 5 && side == 22;
        if is_roof || is_post || is_front_post {
            return Some(Material::Graphite.light());
        }
        if (8..10).contains(&h) && (-5..0).contains(&front) && side < 17 {
            return Some(Material::Oak.light());
        }
        (h < 8 && front == -3 && side == 13).then(|| Material::Graphite.base())
    });
    canvas.outline();
    canvas
}

/// Around two sides of the court. Its wires do not hide what is behind.
pub(super) fn fence(long: i32, is_along_a: bool) -> Canvas {
    const HEIGHT: i32 = 15;
    let (a, b) = if is_along_a {
        (0..long, 0..1)
    } else {
        (0..1, 0..long)
    };
    voxels(a, b, 0..HEIGHT, |a, b, h, _| {
        let along = if is_along_a { a } else { b };
        if h == HEIGHT - 1 || along % 24 == 0 || along == long - 1 {
            return Some(Material::Graphite.light());
        }
        let is_wire = (along + h) % 6 == 0 || (along - h).rem_euclid(6) == 0;
        is_wire.then(|| Material::Glass.light())
    })
}

pub(super) fn goal(looks_to: Direction) -> Canvas {
    const SIZE: [i32; 3] = [6, 17, 20];
    let mut frame = turned(looks_to, SIZE, |front, right, h| {
        let side = from_the_middle(right);
        let is_post = (14..16).contains(&side) && h < 18;
        let is_bar = (16..18).contains(&h) && side < 16;
        (front >= 4 && (is_post || is_bar)).then(|| Material::Chalk.light())
    });
    frame.outline();
    let net = turned(looks_to, SIZE, |front, right, h| {
        let is_net = h < 16 && from_the_middle(right) < 14 && front == -4 + h / 3;
        let is_thread = (h + right).rem_euclid(3) == 0 || (h - right).rem_euclid(3) == 0;
        is_net.then(|| {
            if is_thread {
                Material::Glass.light()
            } else {
                Material::Glass.line()
            }
        })
    });
    // For who looks into the goal the net is behind the posts.
    let is_net_in_front = matches!(looks_to, Direction::NorthWest | Direction::NorthEast);
    let (mut lower, upper) = if is_net_in_front {
        (frame, net)
    } else {
        (net, frame)
    };
    for (x, y) in upper.positions() {
        if let Some(ink) = upper.get(x, y)
            && (!is_net_in_front || lower.get(x, y).is_none())
        {
            lower.set(x, y, ink);
        }
    }
    lower
}

/// Two bowls of stone, one over the other.
pub(super) const RADIUS_OF_THE_FOUNTAIN: i32 = 26;

pub(super) fn fountain() -> Canvas {
    let stone = Material::Pavement.light();
    let reach = -RADIUS_OF_THE_FOUNTAIN..RADIUS_OF_THE_FOUNTAIN;
    let mut canvas = voxels(reach.clone(), reach, 0..24, |a, b, h, face| {
        // Twice the distance from the middle.
        let square = (2 * a + 1).pow(2) + (2 * b + 1).pow(2);
        let is_closer = |twice: i32| square < twice * twice;
        if h < 6 && is_closer(52) && !is_closer(44) {
            return Some(lit(stone, face));
        }
        if h < 3 && is_closer(44) {
            return Some(match scatter(a / 3, b / 2) % 6 {
                0 => Material::Water.light(),
                _ if is_closer(36) => Material::Water.base(),
                _ => Material::Water.shade(),
            });
        }
        if h < 14 && square <= 40 {
            return Some(lit(stone, face));
        }
        if (12..15).contains(&h) && is_closer(21) {
            let is_water = h == 14 && is_closer(16);
            return Some(if is_water {
                Material::Water.light()
            } else {
                lit(stone, face)
            });
        }
        (h < 21 && square <= 8).then(|| Material::Water.light())
    });
    canvas.outline();
    canvas
}

/// How far the steps before the entrance go out of the building.
pub(super) const DEPTH_OF_THE_STEPS: i32 = 10;

/// How high they are that far from the building: two steps, the first one as high as the floor.
pub(super) fn height_of_the_steps(from_the_wall: i32, high: i32) -> i32 {
    if from_the_wall < DEPTH_OF_THE_STEPS / 2 {
        high
    } else {
        high / 2
    }
}

/// Up to the floor of the office.
pub(super) fn steps(wide: i32, high: i32) -> Canvas {
    let mut canvas = voxels(0..DEPTH_OF_THE_STEPS, 0..wide, 0..high, |a, _, h, face| {
        (h < height_of_the_steps(a, high)).then(|| match face {
            Face::Top => Material::Pavement.light(),
            Face::Left => Material::Pavement.shade(),
            Face::Right => Material::Pavement.deep(),
        })
    });
    canvas.outline();
    canvas
}
