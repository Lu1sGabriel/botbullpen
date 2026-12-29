//! Cars, the bus and the bicycle. Each one is a model that looks to its front, so its lights, its doors and its wheels are
//! right whatever its direction.

use super::shadows::with_shadow;
use super::voxels::{from_the_middle, only_what_gives_light, turned};
use crate::office_life::{Direction, StreetArea};
use crate::pixel_art::canvas::Canvas;
use crate::pixel_art::palette::{Ink, Material};

/// Half of the length and half of the width of each one, on the ground.
pub(super) const SIZE_OF_A_CAR: (i32, i32) = (24, 11);
pub(super) const SIZE_OF_THE_BUS: (i32, i32) = (48, 12);
pub(super) const SIZE_OF_A_BICYCLE: (i32, i32) = (17, 5);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Body {
    Hatch,
    Van,
    Taxi,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Car {
    pub(super) paint: Material,
    pub(super) body: Body,
}

const fn car_of(paint: Material, body: Body) -> Car {
    Car { paint, body }
}

/// The ones that pass.
pub(super) const CARS: [Car; 7] = [
    car_of(Material::CarRed, Body::Hatch),
    car_of(Material::Chalk, Body::Van),
    car_of(Material::RoadYellow, Body::Taxi),
    car_of(Material::CarBlue, Body::Hatch),
    car_of(Material::Sage, Body::Hatch),
    car_of(Material::PaleBlue, Body::Van),
    car_of(Material::Steel, Body::Hatch),
];

/// What a vehicle that goes there takes of the ground.
pub(super) fn ground_of(at: (i32, i32), to: Direction, (long, wide): (i32, i32)) -> StreetArea {
    match to {
        Direction::SouthEast | Direction::NorthWest => StreetArea::around(at, long, wide),
        Direction::SouthWest | Direction::NorthEast => StreetArea::around(at, wide, long),
    }
}

enum PartOfAWheel {
    Tire(Ink),
    /// That the body leaves around it.
    Hole,
}

impl PartOfAWheel {
    fn ink(self) -> Option<Ink> {
        match self {
            Self::Tire(ink) => Some(ink),
            Self::Hole => None,
        }
    }
}

fn wheel_at(
    front: i32,
    side: i32,
    h: i32,
    axles: [i32; 2],
    radius: i32,
    edge: i32,
) -> Option<PartOfAWheel> {
    // The wheels are only at the two sides, and what is between them is dark anyway.
    if side < edge - 3 {
        return None;
    }
    axles.into_iter().find_map(|axle| {
        // In halves of a step, from the middle of the wheel.
        let (x, y) = (2 * (front - axle) + 1, 2 * (h - radius) + 1);
        let square = x * x + y * y;
        let is_within = |radius: i32| square <= (2 * radius).pow(2) + 2;
        if is_within(radius) {
            Some(PartOfAWheel::Tire(
                if is_within(radius / 3) && side == edge {
                    Material::Steel.light()
                } else {
                    Material::Ebony.shade()
                },
            ))
        } else {
            is_within(radius + 1).then_some(PartOfAWheel::Hole)
        }
    })
}

pub(super) fn car(car: Car, to: Direction) -> Canvas {
    let mut image = shape_of_a_car(car, to);
    image.outline();
    image
}

pub(super) fn lights_of_a_car(car: Car, to: Direction) -> Canvas {
    only_what_gives_light(&shape_of_a_car(car, to))
}

fn shape_of_a_car(car: Car, to: Direction) -> Canvas {
    let (long, wide) = SIZE_OF_A_CAR;
    turned(to, [long, wide, 34], |front, right, h| {
        let side = from_the_middle(right);
        if let Some(wheel) = wheel_at(front, side, h, [-14, 13], 5, wide - 1) {
            return wheel.ink();
        }
        if h < BELT {
            lower_part_of_a_car(car, front, side, h)
        } else {
            cabin_of_a_car(car, front, side, h - BELT)
        }
    })
}

/// Where the windows of a car start.
const BELT: i32 = 14;

fn lower_part_of_a_car(car: Car, front: i32, side: i32, h: i32) -> Option<Ink> {
    const BACK: i32 = -22;
    // The hood is a little shorter than the bumper.
    let nose = if h >= 11 { 20 } else { 22 };
    let corner = i32::from(from_the_middle(front) >= 20) + i32::from(h == BELT - 1);
    if h < 3 || !(BACK..nose).contains(&front) || side + corner > 10 {
        return None;
    }
    let is_nose = front == nose - 1;
    let is_back = front == BACK;
    if is_nose && (8..11).contains(&h) && side >= 5 {
        return Some(Material::Glow.light());
    }
    if is_back && (8..12).contains(&h) && side >= 6 {
        return Some(Material::TailLight.base());
    }
    if h < 5 {
        return Some(Material::Graphite.light());
    }
    // A plate without any letter.
    if (is_nose || is_back) && (5..7).contains(&h) && side < 3 {
        return Some(Material::Chalk.light());
    }
    if is_nose && (8..10).contains(&h) {
        return Some(Material::Graphite.base());
    }
    let is_handle = h == 11 && side == 10 && (front == -4 || front == 6);
    Some(if is_handle {
        car.paint.shade()
    } else {
        car.paint.light()
    })
}

fn cabin_of_a_car(car: Car, front: i32, side: i32, up: i32) -> Option<Ink> {
    let is_van = car.body == Body::Van;
    let top = if is_van { 16 } else { 12 };
    let is_sign = car.body == Body::Taxi
        && (top..top + 3).contains(&up)
        && (-5..1).contains(&front)
        && side < 4;
    if is_sign {
        return Some(Material::Glow.light());
    }
    let (back, nose) = if is_van {
        (-21, 15 - up / 2)
    } else {
        (-19 + up / 3, 11 - up * 2 / 3)
    };
    let wide = 9 - up / 7;
    if up >= top || !(back..nose).contains(&front) || side > wide {
        return None;
    }
    let is_side = side == wide;
    let is_pillar =
        is_side && (front - back < 2 || nose - front < 3 || !is_van && (-4..-2).contains(&front));
    // A van carries things: only who drives has a window at the side.
    let is_closed = is_van && (is_side && front < 1 || front == back && side > 6);
    let is_glass = (1..top - 2).contains(&up) && !is_pillar && !is_closed;
    Some(if !is_glass {
        car.paint.light()
    } else if (front + up).rem_euclid(11) < 2 {
        Material::Panes.light()
    } else {
        Material::Panes.shade()
    })
}

pub(super) fn bus(to: Direction) -> Canvas {
    let mut image = shape_of_the_bus(to, false);
    image.outline();
    image
}

/// The light inside of it is on too.
pub(super) fn lights_of_the_bus(to: Direction) -> Canvas {
    only_what_gives_light(&shape_of_the_bus(to, true))
}

fn shape_of_the_bus(to: Direction, is_lit_inside: bool) -> Canvas {
    const ROOF: i32 = 42;
    let (long, wide) = SIZE_OF_THE_BUS;
    let edge = wide - 1;
    let window = |front: i32, h: i32| {
        if is_lit_inside {
            Material::Glow.base()
        } else if (front + h).rem_euclid(16) < 3 {
            Material::Panes.light()
        } else {
            Material::Panes.shade()
        }
    };
    turned(to, [long, wide, ROOF + 4], |front, right, h| {
        let side = from_the_middle(right);
        if let Some(wheel) = wheel_at(front, side, h, [-27, 28], 6, edge) {
            return wheel.ink();
        }
        if h > ROOF {
            // The machine for the cold air.
            let is_machine = (-22..-6).contains(&front) && side < 7 && h < ROOF + 3;
            return is_machine.then(|| Material::Chalk.base());
        }
        let is_end = from_the_middle(front) >= long - 2;
        let corner = i32::from(is_end) + i32::from(h == ROOF);
        if h < 4 || side + corner > edge || h == ROOF && is_end {
            return None;
        }
        if h < 6 {
            return Some(Material::Graphite.light());
        }
        let color = Material::Lagoon.light();
        if front == long - 1 {
            return Some(match h {
                9..=11 if side >= 6 => Material::Glow.light(),
                19..=35 if side < 10 => window(right, h),
                // Where the name of the line would be, there is only light.
                37..=39 if side < 7 => Material::Glow.light(),
                _ => color,
            });
        }
        if front == -long {
            return Some(match h {
                9..=13 if side >= 8 => Material::TailLight.base(),
                22..=34 if side < 9 => window(right, h),
                11..=17 if side < 6 && h % 2 == 0 => Material::Graphite.light(),
                _ => color,
            });
        }
        if side == edge {
            // The doors are at its right hand, where the sidewalk is.
            let is_door = (33..43).contains(&front) || (-5..7).contains(&front);
            if right > 0 && is_door && h < 36 {
                let middle = if front > 20 { 37 } else { 0 };
                let is_frame = h < 8 || front == middle || front == middle + 1;
                return Some(if is_frame {
                    Material::Graphite.light()
                } else {
                    window(front, h)
                });
            }
            if (21..35).contains(&h) {
                let is_pillar = (front + long).rem_euclid(14) < 2 || is_end;
                return Some(if is_pillar { color } else { window(front, h) });
            }
        }
        Some(match h {
            14..=16 | ROOF => Material::Chalk.light(),
            _ => color,
        })
    })
}

/// How high the seat of the bicycle is, and where it is along it.
pub(in crate::pixel_art) const SEAT_OF_THE_BICYCLE: (i32, i32) = (-4, 18);
/// Where the pedals turn.
pub(in crate::pixel_art) const PEDALS: (i32, i32) = (1, 7);
pub(in crate::pixel_art) const HANDLEBAR: (i32, i32) = (8, 21);

/// Without who rides it. The spokes turn with the frame.
pub(in crate::pixel_art) fn bicycle(to: Direction, frame: u8) -> Canvas {
    const AXLES: [i32; 2] = [-10, 11];
    const RADIUS: i32 = 7;
    let (seat, pedals, handlebar) = (SEAT_OF_THE_BICYCLE, PEDALS, HANDLEBAR);
    let tubes = [
        ((AXLES[0], RADIUS), pedals),
        (pedals, (seat.0, seat.1 - 1)),
        ((AXLES[0], RADIUS), (seat.0, seat.1 - 3)),
        ((seat.0, seat.1 - 3), (handlebar.0 - 1, handlebar.1 - 4)),
        (pedals, (handlebar.0 - 1, handlebar.1 - 4)),
        (handlebar, (AXLES[1], RADIUS)),
    ];
    let (long, wide) = SIZE_OF_A_BICYCLE;
    turned(to, [long + 2, wide, 26], |front, right, h| {
        let side = from_the_middle(right);
        if h == handlebar.1 && side <= 3 && (handlebar.0 - 1..=handlebar.0).contains(&front) {
            return Some(Material::Ebony.light());
        }
        let is_seat = (seat.0 - 3..seat.0 + 3).contains(&front) && h == seat.1 && side <= 1;
        if is_seat {
            return Some(Material::Ebony.light());
        }
        if right != 0 {
            return None;
        }
        if (handlebar.0 + 1..handlebar.0 + 3).contains(&front) && (17..19).contains(&h) {
            return Some(Material::Glow.light());
        }
        if (-15..-13).contains(&front) && (15..17).contains(&h) {
            return Some(Material::TailLight.base());
        }
        if tubes
            .iter()
            .any(|(from, to)| is_on_the_line((front, h), *from, *to))
        {
            return Some(Material::CarBlue.light());
        }
        AXLES.into_iter().find_map(|axle| {
            let (x, y) = (front - axle, h - RADIUS);
            let square = x * x + y * y;
            let is_spoke = if frame.is_multiple_of(2) {
                x == 0 || y == 0
            } else {
                x == y || x == -y
            };
            if (38..=56).contains(&square) {
                Some(Material::Ebony.base())
            } else {
                (square < 38 && is_spoke).then(|| Material::Steel.shade())
            }
        })
    })
}

pub(in crate::pixel_art) fn bicycle_with_its_shadow(to: Direction, frame: u8) -> Canvas {
    let (long, wide) = SIZE_OF_A_BICYCLE;
    with_shadow(bicycle(to, frame), to, (long, wide - 3))
}

/// A thin line between two points.
fn is_on_the_line((x, y): (i32, i32), from: (i32, i32), to: (i32, i32)) -> bool {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let square = (dx * dx + dy * dy).max(1);
    let (px, py) = (x - from.0, y - from.1);
    let (along, across) = (px * dx + py * dy, px * dy - py * dx);
    (0..=square).contains(&along) && across * across * 5 <= square * 2
}
