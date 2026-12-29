//! Everything where somebody sits. A chair has two pictures, and who sits on it goes between them: over the seat, and
//! behind the part of the chair that is closer to who looks at the screen.

use botbullpen::orchestration::Role;

use super::canvas::Canvas;
use super::palette::{Ink, Material, Tone};
use super::shapes::{Turn, add_box, add_grid, at, canvas, cycle};
use crate::office_life::Direction;
use crate::office_style::OfficeStyle;

/// How high the top of every seat is.
pub(super) const SEAT_HEIGHT: i32 = 9;
/// From the middle of a seat to each of its edges.
pub(super) const HALF_SEAT: i32 = 7;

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
    back: (i32, i32),
}

fn chair_look(style: OfficeStyle) -> ChairLook {
    match style {
        OfficeStyle::Startup => ChairLook {
            kind: Back::Shell,
            fabric: Material::Lime,
            frame: Material::Chalk,
            metal: Material::Steel,
            back: (12, 25),
        },
        OfficeStyle::Corporate => ChairLook {
            kind: Back::Ribbed,
            fabric: Material::Graphite,
            frame: Material::Ebony,
            metal: Material::Steel,
            back: (11, 27),
        },
        OfficeStyle::GamerStudio => ChairLook {
            kind: Back::Racing,
            fabric: Material::Pearl,
            frame: Material::Foam,
            metal: Material::Ebony,
            back: (10, 29),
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
        back: (10, 31),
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
    let mut below = canvas();
    wheels(&mut below, look.metal);
    below.outline();
    let mut seat = below.another();
    let cushion = turn.cuboid(
        -HALF_SEAT..HALF_SEAT,
        -HALF_SEAT..HALF_SEAT,
        SEAT_HEIGHT - 4..SEAT_HEIGHT,
    );
    cushion.paint_top(&mut seat, |_, _| Some(look.fabric.base()));
    // The cushion is over a thin plate.
    let edge = |h: i32, tone: Tone| {
        let (material, tone) = if h < SEAT_HEIGHT - 2 {
            (look.frame, tone.darker())
        } else {
            (look.fabric, tone)
        };
        Some(Ink { material, tone })
    };
    let is_rim = |h: i32| h == SEAT_HEIGHT - 1;
    cushion.paint_left(&mut seat, |_, h| {
        edge(h, if is_rim(h) { Tone::Light } else { Tone::Base })
    });
    cushion.paint_right(&mut seat, |_, h| {
        edge(h, if is_rim(h) { Tone::Base } else { Tone::Shade })
    });
    seat.outline();
    below.put(&seat, false);

    let mut chair = Seat {
        above: below.another(),
        below,
    };
    let mut back = canvas();
    back_of_the_chair(&mut back, look, turn);
    back.outline();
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

/// Five small wheels and the column.
fn wheels(canvas: &mut Canvas, metal: Material) {
    for (x, y) in [(-8, 0), (7, 0), (-5, 4), (4, 4), (0, -3)] {
        for step in 0..6 {
            canvas.fill(
                x - x * step / 6,
                y - (y + 1) * step / 6 - 1,
                1,
                2,
                metal.shade(),
            );
        }
        canvas.fill(x - 1, y, 2, 2, Material::Ebony.deep());
    }
    canvas.fill(-1, -6, 2, 6, metal.base());
    canvas.fill(0, -6, 1, 3, metal.shade());
}

fn back_of_the_chair(canvas: &mut Canvas, look: &ChairLook, turn: Turn) {
    let (low, high) = look.back;
    turn.cuboid(-8..-7, -1..1, SEAT_HEIGHT - 3..low + 3)
        .paint(canvas, look.metal);
    // Four layers, from the farthest one to the closest one.
    let layers: [i32; 4] = if turn.is_away() {
        [-6, -7, -8, -9]
    } else {
        [-9, -8, -7, -6]
    };
    for (index, layer) in layers.into_iter().enumerate() {
        let is_last = index == layers.len() - 1;
        let shape = turn.cuboid(layer - 1..layer, -HALF_SEAT..HALF_SEAT, low..high);
        turn.paint_across(&shape, canvas, |side, h| {
            let from_top = high - 1 - h;
            let from_edge = (side + HALF_SEAT).min(HALF_SEAT - 1 - side);
            let rim = from_edge - cut_of_the_back(look.kind, from_top, h == low);
            if rim < 0 {
                return None;
            }
            if !is_last {
                let is_seen = from_top < 2 || rim == 0;
                return Some(if is_seen {
                    look.frame.base()
                } else {
                    look.frame.shade()
                });
            }
            Some(ink_of_the_back(look, [side, h - low, from_top, rim]))
        });
    }
}

/// How much is cut from each side of a row.
fn cut_of_the_back(kind: Back, from_top: i32, is_lowest: bool) -> i32 {
    match kind {
        Back::Shell => at(&[3, 1, 1], from_top).unwrap_or(i32::from(is_lowest)),
        Back::Ribbed | Back::Tufted => at(&[2, 1], from_top).unwrap_or(0),
        Back::Racing => at(&[4, 3, 3, 3, 3, 2], from_top).unwrap_or(0),
    }
}

fn ink_of_the_back(look: &ChairLook, [side, from_bottom, from_top, rim]: [i32; 4]) -> Ink {
    let fabric = look.fabric;
    match look.kind {
        Back::Tufted if rim == 0 || from_top == 0 => look.frame.shade(),
        Back::Tufted if from_bottom % 6 == 3 && side.rem_euclid(5) == 2 => fabric.line(),
        Back::Tufted if from_bottom % 6 == 4 && side.rem_euclid(5) == 2 => fabric.light(),
        Back::Tufted if from_top == 7 => fabric.deep(),
        Back::Shell if rim == 0 || from_top == 0 || from_bottom == 0 => look.frame.base(),
        Back::Shell if from_bottom == 4 && rim > 2 => fabric.shade(),
        Back::Ribbed if rim == 0 || from_top == 0 => fabric.light(),
        Back::Ribbed if from_bottom % 5 == 2 => fabric.deep(),
        Back::Ribbed => fabric.shade(),
        // A pillow for the neck, dark sides, and a stripe on each side of the middle.
        Back::Racing if from_top == 5 => fabric.deep(),
        Back::Racing if from_top < 5 && rim == 0 => Material::Magenta.shade(),
        Back::Racing if from_top < 5 => Material::Magenta.base(),
        Back::Racing if rim < 2 => Material::Foam.shade(),
        Back::Racing if side == -3 || side == 2 => fabric.shade(),
        Back::Tufted | Back::Shell | Back::Racing => fabric.base(),
    }
}

/// Short, and beside the hips: longer ones cover the thighs of who has the back to who looks at the screen.
fn arms_of_the_chair(chair: &mut Seat, (metal, pad): (Material, Material), turn: Turn) {
    for (is_near, side) in [(false, -9..-7), (true, 7..9)] {
        let mut arm = canvas();
        turn.cuboid(-4..-2, side.clone(), SEAT_HEIGHT - 2..SEAT_HEIGHT + 5)
            .paint(&mut arm, metal);
        turn.cuboid(-7..-1, side, SEAT_HEIGHT + 5..SEAT_HEIGHT + 7)
            .paint(&mut arm, pad);
        arm.outline();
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
    let mut below = canvas();
    for (front, side) in [(-6, -6), (-6, 5), (5, -6), (5, 5)] {
        turn.cuboid(front..front + 1, side..side + 1, 0..SEAT_HEIGHT - 2)
            .paint(&mut below, metal);
    }
    let cushion = turn.cuboid(
        -HALF_SEAT..HALF_SEAT,
        -HALF_SEAT..HALF_SEAT,
        SEAT_HEIGHT - 2..SEAT_HEIGHT,
    );
    add_box(&mut below, &cushion, color);

    let mut shell = canvas();
    let layers = if turn.is_away() { [-7, -8] } else { [-8, -7] };
    for layer in layers {
        let shape = turn.cuboid(
            layer..layer + 1,
            -HALF_SEAT..HALF_SEAT,
            SEAT_HEIGHT + 2..SEAT_HEIGHT + 13,
        );
        turn.paint_across(&shape, &mut shell, |side, h| {
            let from_top = SEAT_HEIGHT + 12 - h;
            let from_edge = (side + HALF_SEAT).min(HALF_SEAT - 1 - side);
            let cut = at(&[3, 1, 1], from_top).unwrap_or(0);
            let is_rim = from_top == 0 || (from_top < 3 && from_edge == cut);
            (from_edge >= cut).then(|| match () {
                () if is_rim => color.light(),
                () if turn.is_away() => color.shade(),
                () => color.base(),
            })
        });
    }
    shell.outline();
    let mut back = canvas();
    for side in [-4, 3] {
        turn.cuboid(-8..-7, side..side + 1, SEAT_HEIGHT..SEAT_HEIGHT + 3)
            .paint(&mut back, metal);
    }
    back.put(&shell, false);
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

/// For two. It goes on its own tile and on the next one at its left, for who sits on it.
pub(super) fn sofa(style: OfficeStyle, facing: Direction) -> Canvas {
    let (fabric, metal) = match style {
        OfficeStyle::Startup => (Material::Lagoon, Material::Birch),
        OfficeStyle::Corporate => (Material::Graphite, Material::Steel),
        OfficeStyle::GamerStudio => (Material::Dusk, Material::Ebony),
    };
    let turn = Turn(facing);
    let mut sofa = canvas();
    for side in [-6, 20] {
        turn.cuboid(5..6, side..side + 2, 0..3)
            .paint(&mut sofa, metal);
    }
    let mut body = canvas();
    turn.cuboid(-7..-2, -7..23, 3..18).paint(&mut body, fabric);
    let seat = turn.cuboid(-2..7, -4..20, 3..SEAT_HEIGHT);
    seat.paint(&mut body, fabric);
    // Two cushions.
    let is_along_a = seat.a.len() < seat.b.len();
    seat.paint_top(&mut body, |a, b| {
        let (front, side) = if is_along_a { (a, b) } else { (b, a) };
        Some(match () {
            () if side == 8 => fabric.deep(),
            () if front == 6 => fabric.light(),
            () => fabric.base(),
        })
    });
    for side in [-7..-4, 20..23] {
        add_box(&mut body, &turn.cuboid(-7..7, side, 3..13), fabric);
    }
    body.outline();
    sofa.put(&body, false);
    sofa.outline();
    sofa
}

/// Without a back: a bag of beans, or a low cube of leather.
pub(super) fn soft_seat(style: OfficeStyle, number: i32) -> Canvas {
    let mut seat = canvas();
    let color = match style {
        OfficeStyle::Startup => cycle(&[Material::Tangerine, Material::Berry], number),
        OfficeStyle::GamerStudio => cycle(&[Material::Magenta, Material::Cyan], number),
        OfficeStyle::Corporate => {
            let cube = Turn(Direction::SouthEast).cuboid(-6..6, -6..6, 2..SEAT_HEIGHT);
            Turn(Direction::SouthEast)
                .cuboid(-4..4, -4..4, 0..2)
                .paint(&mut seat, Material::Ebony);
            add_box(&mut seat, &cube, Material::Navy);
            cube.paint_top(&mut seat, |a, b| {
                Some(if a == 0 || b == 0 {
                    Material::Navy.shade()
                } else {
                    Material::Navy.light()
                })
            });
            seat.outline();
            return seat;
        }
    };
    add_grid(
        &mut seat,
        &[
            ".....mmmmmm.......",
            "...mmmmmmmmmm.....",
            "..mmmmmmmmmmmm....",
            "..mmmmmmmmmmmmm...",
            ".mmmmmmmmmmmmmmm..",
            ".mmmmmmmmmmmmmmmm.",
            "mmmmmmMMMMMMMmmmm.",
            "mmmmMMmmmmmmmMMmmm",
            "mmmMmmmmmmmmmmmMmm",
            "mmmmmmmmmmmmmmmmmm",
            "mmmmmmmmmmmmmmmmmm",
            ".mmmmmmmmmmmmmmmm.",
            "..mmmmmmmmmmmmmm..",
            "....mmmmmmmmmm....",
        ],
        (-9, -9),
        |letter| {
            Some(if letter == 'M' {
                color.shade()
            } else {
                color.base()
            })
        },
    );
    seat.outline();
    seat
}
