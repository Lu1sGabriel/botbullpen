//! Everything where somebody sits. A chair has two pictures, and who sits on it goes between them: over the seat, and
//! behind the part of the chair that is closer to who looks at the screen.
//!
//! They have 64x32 pixels in each tile, as the desks.

use std::ops::Range;

use botbullpen::orchestration::Role;

use super::PAIR;
use super::canvas::Canvas;
use super::palette::{Ink, Material};
use super::shapes::{
    Turn, add_cushion, add_outlined, at, canvas_for, cycle, is_cut_by_the_corner, paint_sides,
};
use crate::office_life::Direction;
use crate::office_style::OfficeStyle;

/// How high the top of every seat is, in pairs of pixels.
pub(super) const SEAT_HEIGHT: i32 = 9;
/// From the middle of a seat to each of its edges, in pairs of pixels.
pub(super) const HALF_SEAT: i32 = 7;
/// The same two in pixels of the art.
const TOP: i32 = SEAT_HEIGHT * PAIR;
const HALF: i32 = HALF_SEAT * PAIR;

#[derive(Debug, Clone)]
pub(super) struct Seat {
    /// The wheels, the seat, and the back when it is behind who sits.
    pub(super) below: Canvas,
    /// The back, when it is what is seen of the chair, and the closer arm.
    pub(super) above: Canvas,
}

impl Seat {
    /// What is drawn there goes behind everything of the chair so far.
    fn put_behind(&mut self, part: Canvas) {
        let front = std::mem::replace(&mut self.below, part);
        self.below.put(&front, false);
    }
}

/// Large enough for every chair, to any side.
fn sheet() -> Canvas {
    canvas_for(-20..20, -20..20, 0..64)
}

/// How the back of a chair is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Back {
    /// Of cloth, in a white shell.
    Shell,
    /// Of leather or net, with lines across.
    Ribbed,
    /// Narrow at the head, with a pillow for the neck.
    Racing,
    /// Of leather, with buttons and a border of gold.
    Tufted,
}

struct ChairLook {
    kind: Back,
    fabric: Material,
    frame: Material,
    metal: Material,
    /// Where the back starts, and where it ends.
    back: Range<i32>,
}

fn chair_look(style: OfficeStyle) -> ChairLook {
    match style {
        OfficeStyle::Startup => ChairLook {
            kind: Back::Shell,
            fabric: Material::Lime,
            frame: Material::Chalk,
            metal: Material::Steel,
            back: 24..50,
        },
        OfficeStyle::Corporate => ChairLook {
            kind: Back::Ribbed,
            fabric: Material::Graphite,
            frame: Material::Ebony,
            metal: Material::Steel,
            back: 22..54,
        },
        OfficeStyle::GamerStudio => ChairLook {
            kind: Back::Racing,
            fabric: Material::Pearl,
            frame: Material::Foam,
            metal: Material::Ebony,
            back: 20..58,
        },
    }
}

/// The one of a desk, on wheels. Without a chosen color it has the one of the style.
pub(super) fn office_chair(
    style: OfficeStyle,
    facing: Direction,
    chosen: Option<Material>,
) -> Seat {
    let mut look = chair_look(style);
    look.fabric = chosen.unwrap_or(look.fabric);
    chair_on_wheels(&look, facing)
}

/// The one of the orchestrator: of leather, and higher, but never over the head of who has the back to the screen.
pub(super) fn armchair(style: OfficeStyle, facing: Direction, chosen: Option<Material>) -> Seat {
    let look = ChairLook {
        kind: Back::Tufted,
        fabric: chosen.unwrap_or_else(|| leather_of_the_armchair(style)),
        frame: Material::Mustard,
        metal: Material::Mustard,
        back: 20..62,
    };
    chair_on_wheels(&look, facing)
}

fn leather_of_the_armchair(style: OfficeStyle) -> Material {
    match style {
        OfficeStyle::Startup => Material::Leather,
        OfficeStyle::Corporate => Material::Espresso,
        OfficeStyle::GamerStudio => Material::Ebony,
    }
}

/// What the chair of somebody of that role is covered with in each style.
pub(super) fn fabrics_of_every_style(role: Role) -> [Material; 3] {
    OfficeStyle::ALL.map(|style| fabric_of_the_chair(style, role))
}

/// The one of the style, for who chose no color.
pub(super) fn fabric_of_the_chair(style: OfficeStyle, role: Role) -> Material {
    match role {
        Role::Orchestrator => leather_of_the_armchair(style),
        Role::Implementer(_) | Role::Reviewer(_) => chair_look(style).fabric,
    }
}

fn chair_on_wheels(look: &ChairLook, facing: Direction) -> Seat {
    let turn = Turn(facing);
    let mut below = sheet();
    wheels(&mut below, look.metal);
    // The cushion is over a thin plate.
    let plate = turn.cuboid(-HALF..HALF, -HALF..HALF, TOP - 8..TOP - 4);
    add_cushion(&mut below, &plate, look.frame, HALF);
    let cushion = turn.cuboid(-HALF..HALF, -HALF..HALF, TOP - 5..TOP);
    add_cushion(&mut below, &cushion, look.fabric, 3);

    let mut chair = Seat {
        above: below.another(),
        below,
    };
    let back = back_of_the_chair(look, turn);
    if turn.is_away() {
        chair.above.put(&back, false);
    } else {
        chair.put_behind(back);
    }
    if look.kind != Back::Shell {
        // Of leather in the armchair: black ones would melt into the dark hair of who walks before it.
        let pad = if look.kind == Back::Tufted {
            look.fabric
        } else {
            Material::Ebony
        };
        arms_of_the_chair(&mut chair, (look.metal, pad), turn);
    }
    chair
}

/// A star of five arms, each one with a wheel, and the column. They look the same from every side.
fn wheels(canvas: &mut Canvas, metal: Material) {
    const HUB: i32 = -9;
    // Where each wheel touches the floor, from the farthest one to the closest one.
    const WHEELS: [(i32, i32); 5] = [(0, -1), (-15, 4), (15, 4), (-9, 12), (9, 12)];
    for (x, ground) in WHEELS {
        add_outlined(canvas, |arm| {
            let end = ground - 6;
            let length = x.abs().max((end - HUB).abs());
            for step in 0..=length {
                let (x, y) = (x * step / length, HUB + (end - HUB) * step / length);
                arm.fill(x - 1, y, 2, 1, metal.light());
                arm.fill(x - 1, y + 1, 2, 1, metal.shade());
            }
        });
        add_outlined(canvas, |wheel| {
            let rubber = Material::Ebony;
            wheel.fill(x - 2, ground - 4, 4, 4, rubber.deep());
            wheel.fill(x - 1, ground - 4, 2, 1, rubber.base());
            wheel.fill(x - 2, ground - 3, 1, 2, rubber.shade());
        });
    }
    add_outlined(canvas, |column| {
        column.fill(-2, -14, 4, 8, metal.base());
        column.fill(-2, -14, 1, 8, metal.light());
        column.fill(1, -14, 1, 8, metal.shade());
    });
}

/// How far a place of the back of a chair is from each of its edges.
#[derive(Clone, Copy)]
struct PlaceOnTheBack {
    /// From the middle.
    side: i32,
    from_bottom: i32,
    from_top: i32,
    /// From the closest one of the two ends of that row.
    from_edge: i32,
}

fn back_of_the_chair(look: &ChairLook, turn: Turn) -> Canvas {
    /// From the front of the back to its other side.
    const THICKNESS: Range<i32> = -20..-12;
    let (low, high) = (look.back.start, look.back.end);
    // What looks to the lower left gets more light, and there this one is of the shade too.
    let seam = if turn.looks_along_a() {
        look.fabric.shade()
    } else {
        look.fabric.deep()
    };
    let mut back = sheet();
    add_outlined(&mut back, |support| {
        turn.cuboid(-16..-13, -2..2, TOP - 6..low + 6)
            .paint(support, look.metal);
    });
    add_outlined(&mut back, |back| {
        // From the farthest layer to the closest one.
        let mut layers: Vec<i32> = THICKNESS.collect();
        if turn.is_away() {
            layers.reverse();
        }
        let last = layers.last().copied();
        for layer in layers {
            let shape = turn.cuboid(layer..layer + 1, -HALF..HALF, low..high);
            turn.paint_across(&shape, back, |side, h| {
                let place = PlaceOnTheBack {
                    side,
                    from_bottom: h - low,
                    from_top: high - 1 - h,
                    from_edge: (side + HALF).min(HALF - 1 - side) - cut_of_the_back(look, h),
                };
                if place.from_edge < 0 {
                    return None;
                }
                if Some(layer) == last {
                    return Some(ink_of_the_back(look, seam, place));
                }
                let cut_at = |h| cut_of_the_back(look, h);
                Some(ink_of_the_edge(cut_at, h, look.frame, turn))
            });
        }
    });
    back
}

/// How much is cut from each side of the row at that height. Over the top it is all of it.
fn cut_of_the_back(look: &ChairLook, h: i32) -> i32 {
    let round = |radius| cut_of_round_corners(&look.back, h, radius);
    match look.kind {
        Back::Shell => round(RADIUS_OF_A_SHELL),
        Back::Ribbed | Back::Tufted => round(5),
        // A head, and the shoulders under it.
        Back::Racing => {
            let head = [10, 8, 7, 7, 6, 6, 6, 6, 6, 6, 6, 5, 4, 2, 1];
            at(&head, look.back.end - 1 - h).unwrap_or(round(0))
        }
    }
}

const RADIUS_OF_A_SHELL: i32 = 7;

/// The same for a back whose two upper corners have that radius. The lower ones are less round.
fn cut_of_round_corners(back: &Range<i32>, h: i32, radius: i32) -> i32 {
    let (from_top, from_bottom) = (back.end - 1 - h, h - back.start);
    if from_top < 0 {
        return HALF;
    }
    let corner = |from_end: i32, radius: i32| {
        (0..radius)
            .find(|side| !is_cut_by_the_corner(*side, from_end, radius))
            .unwrap_or(0)
    };
    corner(from_top, radius).max(corner(from_bottom, 3))
}

/// The edge of a back at a height, from how much of a row is cut there. It is the top where it is more flat than steep.
fn ink_of_the_edge(cut_at: impl Fn(i32) -> i32, h: i32, material: Material, turn: Turn) -> Ink {
    match () {
        () if cut_at(h + 2) - cut_at(h) > 1 => material.light(),
        // The end that is seen looks to the lower left, or to the lower right.
        () if turn.looks_along_a() => material.base(),
        () => material.deep(),
    }
}

fn ink_of_the_back(look: &ChairLook, seam: Ink, place: PlaceOnTheBack) -> Ink {
    let PlaceOnTheBack {
        side,
        from_bottom,
        from_top,
        from_edge,
    } = place;
    let (fabric, frame) = (look.fabric, look.frame);
    // From the closest one of all the edges.
    let rim = from_edge.min(from_top).min(from_bottom);
    match look.kind {
        Back::Shell => match rim {
            0 if from_top == 0 || side < 0 => frame.light(),
            0..=2 => frame.base(),
            3 => seam,
            _ if from_top == 4 => fabric.light(),
            // Where the back of who sits there rests.
            _ if from_bottom == 9 && rim > 5 => seam,
            _ if from_bottom == 8 && rim > 5 => fabric.light(),
            _ => fabric.base(),
        },
        Back::Ribbed => match from_bottom % 5 {
            _ if rim == 0 => fabric.light(),
            _ if rim == 1 => fabric.deep(),
            0 => fabric.deep(),
            4 => fabric.base(),
            _ => fabric.shade(),
        },
        Back::Tufted => {
            // Rows of buttons, each one in a dimple. Every second row starts at the middle of the one before it.
            let row = from_bottom - 6;
            let shift = if row.div_euclid(7) % 2 == 0 { 0 } else { 4 };
            let across = (side + 1 + shift).rem_euclid(8);
            match (rim, row.rem_euclid(7), across) {
                (0, ..) => frame.base(),
                (1, ..) => frame.shade(),
                (4.., 1, 0 | 1) => fabric.line(),
                (4.., 0, 0 | 1) => fabric.light(),
                (2, ..) | (4.., 2, 0 | 1) | (4.., 1, 2 | 7) => fabric.deep(),
                _ => fabric.base(),
            }
        }
        Back::Racing => {
            let pillow = Material::Magenta;
            match (from_top, from_edge) {
                (0, _) | (_, 0) => frame.base(),
                (1..=10, 1) => pillow.shade(),
                (1, _) => pillow.light(),
                (10, _) => pillow.deep(),
                (1..=9, _) => pillow.base(),
                // Dark at the sides, with a line of color, and two stripes at the middle.
                (_, 1..=2) => frame.shade(),
                _ if from_bottom < 2 => frame.shade(),
                (_, 3) => pillow.shade(),
                (11, _) => fabric.deep(),
                _ if matches!(side, -6 | 5) => seam,
                _ if from_bottom % 9 == 5 && (-5..5).contains(&side) => seam,
                _ => fabric.base(),
            }
        }
    }
}

/// Short, and beside the hips: longer ones cover the thighs of who has the back to who looks at the screen.
fn arms_of_the_chair(chair: &mut Seat, (metal, pad): (Material, Material), turn: Turn) {
    for (is_near, side) in [(false, -18..-14), (true, 14..18)] {
        let mut arm = sheet();
        add_outlined(&mut arm, |post| {
            turn.cuboid(-8..-4, side.start + 1..side.end - 1, TOP - 4..TOP + 10)
                .paint(post, metal);
        });
        add_outlined(&mut arm, |rest| {
            let shape = turn.cuboid(-14..-2, side, TOP + 10..TOP + 14);
            paint_sides(rest, &shape, [pad.base(), pad.shade(), pad.deep()]);
            let (last_a, last_b) = (shape.a.end - 1, shape.b.end - 1);
            shape.paint_top(rest, |a, b| {
                (a == last_a || b == last_b).then(|| pad.light())
            });
        });
        if is_near {
            chair.above.put(&arm, false);
        } else {
            chair.put_behind(arm);
        }
    }
}

/// The one of the meeting table: a shell on four thin legs. `number` tells its color.
pub(super) fn meeting_chair(style: OfficeStyle, facing: Direction, number: i32) -> Seat {
    let turn = Turn(facing);
    let (colors, metal) = match style {
        OfficeStyle::Startup => (
            [Material::Tangerine, Material::Lagoon, Material::Mustard],
            Material::Ebony,
        ),
        OfficeStyle::Corporate => (
            [Material::Navy, Material::Ocean, Material::Navy],
            Material::Steel,
        ),
        OfficeStyle::GamerStudio => (
            [Material::Pearl, Material::Magenta, Material::Cyan],
            Material::Ebony,
        ),
    };
    let color = cycle(&colors, number);
    let mut below = sheet();
    for (front, side) in [(-12, -12), (-12, 10), (10, -12), (10, 10)] {
        let leg = turn.cuboid(front..front + 2, side..side + 2, 0..TOP - 3);
        paint_sides(
            &mut below,
            &leg,
            [metal.light(), metal.base(), metal.deep()],
        );
    }
    let seat = turn.cuboid(-HALF..HALF, -HALF..HALF, TOP - 4..TOP);
    add_cushion(&mut below, &seat, color, 4);

    let back = shell_of_the_meeting_chair(color, metal, turn);
    let mut chair = Seat {
        above: below.another(),
        below,
    };
    if turn.is_away() {
        chair.above.put(&back, false);
    } else {
        chair.put_behind(back);
    }
    chair
}

/// The back, on two thin bars.
fn shell_of_the_meeting_chair(color: Material, metal: Material, turn: Turn) -> Canvas {
    let height = TOP + 4..TOP + 26;
    let cut_at = |h| cut_of_round_corners(&height, h, RADIUS_OF_A_SHELL);
    let mut back = sheet();
    for side in [-8, 6] {
        turn.cuboid(-16..-14, side..side + 2, TOP - 1..TOP + 6)
            .paint(&mut back, metal);
    }
    let layers = if turn.is_away() {
        [-13, -14, -15, -16]
    } else {
        [-16, -15, -14, -13]
    };
    add_outlined(&mut back, |shell| {
        for (index, layer) in layers.into_iter().enumerate() {
            let shape = turn.cuboid(layer..layer + 1, -HALF..HALF, height.clone());
            turn.paint_across(&shape, shell, |side, h| {
                let (from_top, from_bottom) = (height.end - 1 - h, h - height.start);
                let from_edge = (side + HALF).min(HALF - 1 - side);
                let is_front = index == layers.len() - 1;
                let is_at_the_corner = from_edge.min(from_top) < 3
                    && is_cut_by_the_corner(from_edge, from_top, RADIUS_OF_A_SHELL + 1);
                (from_edge >= cut_at(h)).then(|| match () {
                    () if !is_front => ink_of_the_edge(cut_at, h, color, turn),
                    () if from_top == 0 || is_at_the_corner => color.light(),
                    // What looks to the lower left gets more light from `paint_across`.
                    () if from_bottom < 3 => color.deep(),
                    () => color.shade(),
                })
            });
        }
    });
    back
}

/// For two. It goes on its own tile and on the next one at its left, for who sits on it.
pub(super) fn sofa(style: OfficeStyle, facing: Direction) -> Canvas {
    let (fabric, metal) = match style {
        OfficeStyle::Startup => (Material::Lagoon, Material::Birch),
        OfficeStyle::Corporate => (Material::Graphite, Material::Steel),
        OfficeStyle::GamerStudio => (Material::Dusk, Material::Ebony),
    };
    let turn = Turn(facing);
    let mut sofa = canvas_for(-18..50, -18..50, 0..40);
    for (front, side) in [(-12, -12), (-12, 41), (9, -12), (9, 41)] {
        turn.cuboid(front..front + 3, side..side + 3, 0..6)
            .paint(&mut sofa, metal);
    }
    let back = turn.cuboid(-14..-4, -14..46, 5..36);
    add_cushion(&mut sofa, &back, fabric, 20);
    // The two halves of the back, over the cushions.
    turn.paint_across(&back, &mut sofa, |side, h| {
        let is_seam = side == 16 || (h == 33 && (-6..38).contains(&side));
        is_seam.then(|| fabric.deep())
    });
    add_cushion(&mut sofa, &turn.cuboid(-14..14, -14..-7, 5..26), fabric, 20);
    add_cushion(&mut sofa, &turn.cuboid(-4..13, -8..40, 5..12), fabric, 20);
    for side in [-8..16, 16..40] {
        add_cushion(&mut sofa, &turn.cuboid(-4..14, side, 11..TOP), fabric, 3);
    }
    add_cushion(&mut sofa, &turn.cuboid(-14..14, 39..46, 5..26), fabric, 20);
    sofa
}

/// Without a back: a bag of beans, or a low cube of leather.
pub(super) fn soft_seat(style: OfficeStyle, number: i32) -> Canvas {
    let color = match style {
        OfficeStyle::Startup => cycle(&[Material::Tangerine, Material::Berry], number),
        OfficeStyle::GamerStudio => cycle(&[Material::Magenta, Material::Cyan], number),
        OfficeStyle::Corporate => return cube_of_leather(),
    };
    bag_of_beans(color)
}

fn cube_of_leather() -> Canvas {
    let turn = Turn(Direction::SouthEast);
    let leather = Material::Navy;
    let mut seat = sheet();
    add_outlined(&mut seat, |foot| {
        turn.cuboid(-9..9, -9..9, 0..4).paint(foot, Material::Ebony);
    });
    let cube = turn.cuboid(-12..12, -12..12, 3..TOP);
    add_cushion(&mut seat, &cube, leather, 20);
    cube.paint_top(&mut seat, |a, b| {
        let (from_a, from_b) = (a.abs_diff(0), b.abs_diff(0));
        Some(match (from_a, from_b) {
            // A button, and seams that go from it to the four sides.
            (0..=1, 0..=1) => leather.line(),
            (0, 0..=10) | (0..=10, 0) => leather.shade(),
            (1, 0..=10) | (0..=10, 1) => leather.light(),
            _ => return None,
        })
    });
    seat
}

/// Round and low, with the hollow that somebody left in it.
fn bag_of_beans(color: Material) -> Canvas {
    /// Where each row starts and ends, from the middle of the seat.
    const ROWS: [(i32, i32); 28] = [
        (-6, 3),
        (-9, 6),
        (-11, 8),
        (-13, 9),
        (-14, 10),
        (-14, 11),
        (-15, 12),
        (-15, 13),
        (-16, 14),
        (-16, 14),
        (-17, 15),
        (-17, 15),
        (-17, 16),
        (-18, 16),
        (-18, 17),
        (-18, 17),
        (-18, 18),
        (-18, 18),
        (-18, 18),
        (-18, 18),
        (-18, 18),
        (-18, 17),
        (-17, 17),
        (-16, 16),
        (-15, 15),
        (-13, 13),
        (-11, 11),
        (-7, 8),
    ];
    let mut bag = sheet();
    for (row, (start, end)) in (0..).zip(ROWS) {
        for x in start..end {
            // Twice as far from the brightest place, that is up and to the left.
            let (across, down) = (x + 6, row - 7);
            let distance = across * across + down * down * 3;
            let hollow = 13 + (x + 1) * (x + 1) / 28;
            let is_in_the_hollow = (-12..11).contains(&x);
            let ink = match distance {
                _ if is_in_the_hollow && row == hollow => color.shade(),
                _ if is_in_the_hollow && row == hollow + 1 => color.light(),
                ..30 => color.light(),
                30..420 => color.base(),
                420..760 => color.shade(),
                _ => color.deep(),
            };
            bag.set(x, row - 18, ink);
        }
    }
    bag.outline();
    bag
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixel_art::palette::Tone;
    use crate::pixel_art::shapes::on_screen;

    const DIRECTIONS: [Direction; 4] = [
        Direction::NorthEast,
        Direction::SouthEast,
        Direction::SouthWest,
        Direction::NorthWest,
    ];

    fn chairs_of(style: OfficeStyle, facing: Direction) -> [(&'static str, Seat); 3] {
        [
            ("office", office_chair(style, facing, None)),
            ("armchair", armchair(style, facing, None)),
            ("meeting", meeting_chair(style, facing, 0)),
        ]
    }

    /// Every chair of every style, with its name.
    fn chairs() -> Vec<(String, Direction, Seat)> {
        let mut chairs = Vec::new();
        for style in OfficeStyle::ALL {
            for facing in DIRECTIONS {
                for (kind, chair) in chairs_of(style, facing) {
                    chairs.push((format!("{style:?} {kind} {facing:?}"), facing, chair));
                }
            }
        }
        chairs
    }

    /// The people are drawn for a seat of this height and size.
    #[test]
    fn the_seat_is_where_the_people_sit() {
        for (name, facing, chair) in chairs() {
            for (front, side) in [(0, 0), (11, 0), (11, -10), (11, 10), (-8, 0)] {
                let (a, b) = Turn(facing).point(front, side);
                let (x, y) = on_screen(a, b, TOP);
                let is_there = |y: i32| {
                    chair
                        .below
                        .get(x, y)
                        .is_some_and(|ink| ink.tone != Tone::Line)
                };
                assert!(is_there(y), "{name}: no seat at {front}, {side}");
            }
        }
    }

    /// Four legs, or the wheels. In the air, one of them would be seen as cut.
    #[test]
    fn what_a_seat_stands_on_touches_the_floor() {
        for (name, _, chair) in chairs() {
            let is_there = |(x, y): (i32, i32)| chair.below.get(x, y).is_some();
            if name.contains("meeting") {
                for (a, b) in [(10, 10), (-12, 10), (10, -12)] {
                    assert!(is_there(on_screen(a, b, 0)), "{name}: the leg at {a}, {b}");
                }
            } else {
                for (x, ground) in [(-15, 4), (15, 4), (-9, 12), (9, 12)] {
                    assert!(is_there((x, ground)), "{name}: the wheel at {x}");
                    assert!(!is_there((x, ground + 1)), "{name}: the wheel at {x}");
                }
            }
        }
        for style in OfficeStyle::ALL {
            for facing in [Direction::SouthEast, Direction::SouthWest] {
                let sofa = sofa(style, facing);
                for (front, side) in [(10, -11), (10, 42)] {
                    let (a, b) = Turn(facing).point(front, side);
                    let (x, y) = on_screen(a, b, 0);
                    assert!(
                        sofa.get(x, y).is_some(),
                        "{style:?} {facing:?}: {front}, {side}"
                    );
                }
            }
        }
    }

    /// The light comes from the upper left.
    #[test]
    fn the_left_side_of_a_cushion_is_brighter_than_the_right_one() {
        for (name, _, chair) in chairs()
            .into_iter()
            .filter(|(_, facing, _)| !Turn(*facing).is_away())
        {
            let (left, right) = (
                on_screen(4, HALF - 1, TOP - 3),
                on_screen(HALF - 1, 4, TOP - 3),
            );
            let light_at = |(x, y): (i32, i32)| light_of(chair.below.get(x, y).unwrap());
            assert!(light_at(left) > light_at(right), "{name}");
        }
    }

    /// The end of a back is thin, and it is seen from every side: at the left in two directions, at the right in the others.
    #[test]
    fn the_end_of_a_back_is_brighter_at_the_left_and_never_as_bright_as_its_top() {
        // Behind the front of every back, over the arms, and below the round corners.
        const BEHIND: i32 = -15;
        const HEIGHT: i32 = 34;
        let lights_of = |chair: &Seat, facing: Direction| {
            let turn = Turn(facing);
            let back = if turn.is_away() {
                &chair.above
            } else {
                &chair.below
            };
            let (a, b) = turn.point(BEHIND, 0);
            let (end_a, end_b) = if turn.looks_along_a() {
                (a, HALF - 1)
            } else {
                (HALF - 1, b)
            };
            let (x, y) = on_screen(end_a, end_b, HEIGHT);
            let end = light_of(back.get(x, y).unwrap());
            let middle = a - b;
            let top = (-80..0)
                .filter_map(|y| back.get(middle, y))
                .find(|ink| ink.tone != Tone::Line)
                .unwrap();
            (end, light_of(top))
        };
        for style in OfficeStyle::ALL {
            for (left, right) in [
                (Direction::SouthEast, Direction::SouthWest),
                (Direction::NorthWest, Direction::NorthEast),
            ] {
                let pairs = chairs_of(style, left)
                    .into_iter()
                    .zip(chairs_of(style, right));
                for ((kind, at_the_left), (_, at_the_right)) in pairs {
                    let (left_end, top) = lights_of(&at_the_left, left);
                    let (right_end, _) = lights_of(&at_the_right, right);
                    let name = format!("{style:?} {kind} {left:?}: {right_end} {left_end} {top}");
                    assert!(right_end < left_end && left_end < top, "{name}");
                }
            }
        }
    }

    fn light_of(ink: Ink) -> i32 {
        let [red, green, blue, _] = ink.rgba();
        i32::from(red) + i32::from(green) + i32::from(blue)
    }
}
