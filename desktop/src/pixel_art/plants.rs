//! What is green in the office: the plant in a pot, the small one on a shelf, and the long box with bushes.
//!
//! They have 64x32 pixels in each tile, as the desks.

use super::canvas::Canvas;
use super::palette::{Ink, Material};
use super::shapes::{
    Art, add_outlined, canvas_for, cuboid, from_the_edge, is_in_the_round, on_screen, paint_sides,
    paint_turned,
};
use crate::office_style::OfficeStyle;

const GREEN: Material = Material::Foliage;

pub(super) fn plant(style: OfficeStyle) -> Art {
    let mut plant = canvas_for(-16..16, -16..16, 0..86);
    match style {
        OfficeStyle::Startup => {
            let (white, band) = (Material::Chalk, Material::Tangerine);
            round_pot(&mut plant, white, 19, |h| {
                (6..=10).contains(&h).then_some(band)
            });
            wide_leaves(&mut plant, &STARTUP_LEAVES, 70);
            plant.into()
        }
        OfficeStyle::Corporate => {
            straight_plant(&mut plant);
            plant.into()
        }
        OfficeStyle::GamerStudio => {
            // A line of light goes around the rim.
            let (foam, light) = (Material::Foam, Material::Magenta);
            round_pot(&mut plant, foam, 15, |h| {
                (12..=13).contains(&h).then_some(light)
            });
            wide_leaves(&mut plant, &STUDIO_LEAVES, 50);
            Art::lit_by(plant, &[light])
        }
    }
}

/// Wider at the top, with a rim and soil. `band_at` tells where it has another material.
fn round_pot(
    plant: &mut Canvas,
    material: Material,
    height: i32,
    band_at: impl Fn(i32) -> Option<Material>,
) {
    const RIM: i32 = 4;
    let widest = 8 + height / 4;
    let half_at = |h: i32| {
        if h < height - RIM {
            8 + h / 5
        } else {
            widest + 1
        }
    };
    add_outlined(plant, |pot| {
        paint_turned(
            pot,
            (0, 0),
            0..height,
            half_at,
            |h, tone| {
                if h == height - RIM - 1 {
                    // The shadow of the rim.
                    return material.deep();
                }
                band_at(h).unwrap_or(material).with(tone)
            },
            |across, down| match () {
                () if !is_in_the_round((across, down), widest - 1) => material.light(),
                () if (across * 3 + down * 5).rem_euclid(7) == 0 => Material::Leather.shade(),
                () => Material::Leather.deep(),
            },
        );
    });
}

/// How high a leaf starts on the stem, how far its point is from there, and half of its width.
type Leaf = (i32, (i32, i32), i32);

/// From the farthest one to the closest one.
const STARTUP_LEAVES: [Leaf; 10] = [
    (68, (-5, -11), 4),
    (64, (8, -13), 4),
    (58, (-18, -11), 5),
    (55, (19, -12), 5),
    (46, (-20, -9), 6),
    (43, (20, -10), 6),
    (34, (-20, -7), 6),
    (32, (19, -8), 6),
    (24, (-18, -4), 5),
    (23, (18, -6), 5),
];
const STUDIO_LEAVES: [Leaf; 8] = [
    (49, (-5, -9), 4),
    (47, (8, -11), 4),
    (41, (-18, -10), 5),
    (38, (19, -11), 5),
    (30, (-20, -8), 6),
    (28, (19, -9), 6),
    (20, (-17, -5), 5),
    (19, (17, -6), 5),
];

/// Around a stem of that height, each one with its own.
fn wide_leaves(plant: &mut Canvas, leaves: &[Leaf], height: i32) {
    add_outlined(plant, |stem| {
        stem.fill(-1, -height, 2, height - 16, GREEN.shade());
        stem.fill(0, -height, 1, height - 16, GREEN.deep());
    });
    for (h, (across, up), half) in leaves {
        add_outlined(plant, |leaf| {
            let start = (across.signum() * 2, -h);
            leaf.fill(start.0.min(0), -h, 3, 1, GREEN.shade());
            paint_leaf(leaf, start, (*across, *up), *half);
        });
    }
}

/// From where it starts to its point, with a line in the middle. The half of it that looks up gets the light.
fn paint_leaf(canvas: &mut Canvas, start: (i32, i32), (to_x, to_y): (i32, i32), half: i32) {
    /// How wide it is along its length, in parts of 16.
    const WIDTHS: [i32; 17] = [2, 6, 10, 12, 14, 15, 16, 16, 16, 15, 14, 12, 10, 8, 6, 4, 2];
    let square = to_x * to_x + to_y * to_y;
    let length = square.isqrt().max(1);
    for (x, y) in canvas.positions() {
        let (dx, dy) = (x - start.0, y - start.1);
        let along = dx * to_x + dy * to_y;
        // How far it is from the line in the middle, times the length.
        let across = dx * to_y - dy * to_x;
        if !(0..=square).contains(&along) {
            continue;
        }
        let step = usize::try_from(along * 16 / square.max(1)).unwrap_or(0);
        if across.abs() * 16 > WIDTHS[step.min(16)] * half * length {
            continue;
        }
        let is_lit = (across > 0) == (to_x > 0);
        let vein = (along / length + across.abs() / length).rem_euclid(5) == 0;
        let ink = match (is_lit, vein) {
            _ if across.abs() * 2 <= length => GREEN.deep(),
            (true, false) => GREEN.light(),
            (true, true) | (false, false) => GREEN.base(),
            (false, true) => GREEN.shade(),
        };
        canvas.set(x, y, ink);
    }
}

/// Blades that go up from a dark box to a point, each one with a light border and darker bands.
fn straight_plant(plant: &mut Canvas) {
    /// Where each one leaves the soil, as `a` and `b`, how high it is, and how far its point is to the right.
    const BLADES: [(i32, i32, i32, i32); 8] = [
        (-8, -6, 44, -4),
        (-4, -8, 50, 5),
        (-7, 6, 36, -8),
        (6, -7, 40, 8),
        (-1, -1, 55, 0),
        (-1, 6, 42, -5),
        (6, 0, 44, 4),
        (5, 5, 28, -1),
    ];
    const TOP: i32 = 26;
    let metal = Material::Graphite;
    add_outlined(plant, |pot| {
        let shape = cuboid(-12..12, -12..12, 0..TOP);
        paint_sides(pot, &shape, [metal.light(), metal.shade(), metal.deep()]);
        shape.paint_top(pot, |a, b| {
            let from_edge = from_the_edge(&shape, (a, b), 0)?;
            let is_stone = (a * 5 + b * 3).rem_euclid(7) < 2;
            Some(match from_edge {
                0 => metal.light(),
                1 => metal.base(),
                2 => metal.line(),
                _ if is_stone => Material::Leather.shade(),
                _ => Material::Leather.deep(),
            })
        });
        // A groove above the floor.
        shape.paint_left(pot, |_, h| (h == 3).then(|| metal.line()));
        shape.paint_right(pot, |_, h| (h == 3).then(|| metal.line()));
        shape.paint_left(pot, |_, h| (h == TOP - 1).then(|| metal.base()));
    });
    for (number, (a, b, height, lean)) in (0..).zip(BLADES) {
        let (x, y) = on_screen(a, b, TOP);
        add_outlined(plant, |blade| {
            for up in 0..height {
                let from_point = height - 1 - up;
                let half: i32 = match from_point {
                    ..=2 => 1,
                    3..=8 => 2,
                    9..=18 => 3,
                    _ => 4,
                };
                // It bends more the higher it is.
                let middle = x + lean * up * up / (height * height);
                for across in -half..half {
                    let place = (up + number * 5 + across.abs() / 2).rem_euclid(9);
                    let ink = match () {
                        () if across == -half => Material::Lime.base(),
                        () if across == half - 1 => Material::Lime.deep(),
                        () if place == 0 || (place == 4 && across < 1) => GREEN.deep(),
                        () if across < 0 => GREEN.base(),
                        () => GREEN.shade(),
                    };
                    blade.set(middle + across, y - up, ink);
                }
            }
        });
    }
}

/// Short leaves in a small white pot. The place is the middle of its lower end.
pub(super) fn plant_on_a_shelf(canvas: &mut Canvas, (x, y): (i32, i32)) {
    const LEAVES: [((i32, i32), i32); 9] = [
        ((-7, -11), 3),
        ((7, -11), 3),
        ((0, -14), 3),
        ((-12, -6), 3),
        ((12, -6), 3),
        ((-10, 1), 3),
        ((10, 1), 3),
        ((-4, -8), 3),
        ((5, -7), 3),
    ];
    let white = Material::Chalk;
    add_outlined(canvas, |pot| {
        paint_turned(
            pot,
            (x, y),
            0..9,
            |h| 4 + h / 4,
            |_, tone| white.with(tone),
            |_, _| Material::Leather.deep(),
        );
    });
    for (point, half) in LEAVES {
        add_outlined(canvas, |leaf| paint_leaf(leaf, (x, y - 9), point, half));
    }
}

/// Three tiles of green along the right side, low enough for the light to pass.
pub(super) fn planter(style: OfficeStyle) -> Art {
    const TOP: i32 = 18;
    /// The number of the closest plant.
    const LAST: i32 = 9;
    let material = match style {
        OfficeStyle::Startup => Material::Birch,
        OfficeStyle::Corporate => Material::Graphite,
        OfficeStyle::GamerStudio => Material::Foam,
    };
    let shape = cuboid(-8..10, -12..78, 0..TOP);
    let mut planter = canvas_for(shape.a.clone(), shape.b.clone(), 0..36);
    add_outlined(&mut planter, |planter| {
        shape.paint(planter, material);
        shape.paint_top(planter, |a, b| {
            let from_edge = from_the_edge(&shape, (a, b), 0)?;
            Some(match from_edge {
                0 => material.light(),
                1 => material.base(),
                _ => Material::Leather.deep(),
            })
        });
        shape.paint_left(planter, |a, h| Some(side_of_the_planter(style, a + 8, h)));
        shape.paint_right(planter, |b, h| {
            let ink = side_of_the_planter(style, 77 - b, h);
            Some(match ink.material {
                Material::Cyan => Material::Magenta.base(),
                _ => ink.darker(),
            })
        });
    });
    // From the farthest to the closest one.
    for number in 0..=LAST {
        // From one end to the other one.
        let b = -6 + number * 77 / LAST;
        let (x, y) = on_screen(1 + (number * 7) % 3, b, TOP);
        if style == OfficeStyle::Corporate {
            tuft(&mut planter, (x, y), number);
        } else {
            bush(&mut planter, (x, y), number, style == OfficeStyle::Startup);
        }
    }
    match style {
        OfficeStyle::GamerStudio => Art::lit_by(planter, &[Material::Cyan, Material::Magenta]),
        _ => planter.into(),
    }
}

/// With the inks of what looks to the lower left. `along` is from the left end.
fn side_of_the_planter(style: OfficeStyle, along: i32, h: i32) -> Ink {
    match style {
        // Boards that stand side by side, with a nail at each end.
        OfficeStyle::Startup => {
            let wood = Material::Birch;
            let (board, place) = (along / 9, along % 9);
            let is_nail = place == 4 && (h == 3 || h == 14);
            let is_grain = (h * 2 + board * 5) % 9 == 0 && (2..7).contains(&place);
            match () {
                () if h == 0 || place == 8 => wood.deep(),
                () if is_nail => wood.line(),
                () if h == 17 || place == 0 => wood.light(),
                () if is_grain => wood.shade(),
                () => wood.base(),
            }
        }
        OfficeStyle::Corporate => {
            let metal = Material::Graphite;
            match h {
                0 => metal.line(),
                3 => metal.deep(),
                17 => metal.light(),
                16 => metal.base(),
                _ if along % 30 == 29 => metal.deep(),
                _ => metal.shade(),
            }
        }
        OfficeStyle::GamerStudio => {
            let foam = Material::Foam;
            match h {
                4 | 5 => Material::Cyan.base(),
                3 | 6 => foam.line(),
                17 => foam.light(),
                _ if along % 22 == 21 => foam.deep(),
                _ => foam.base(),
            }
        }
    }
}

/// Round, of many small leaves. Every third one has flowers.
fn bush(canvas: &mut Canvas, (x, y): (i32, i32), number: i32, has_flowers: bool) {
    let half = 9 + number % 2;
    add_outlined(canvas, |bush| {
        for down in -half..5 {
            for across in -half..half {
                // Rough at the edge, as leaves are.
                let rough = (across * 5 + down * 3 + number).rem_euclid(5);
                let distance = across * across + down * down * 5 / 4;
                if distance <= half * half - rough * 4 {
                    let ink = small_leaves((across, down), half, number);
                    bush.set(x + across, y + down, ink);
                }
            }
        }
    });
    if has_flowers && number % 3 == 1 {
        for (across, down) in [(-4, -5), (3, -3), (-1, 0)] {
            canvas.fill(x + across, y + down, 2, 2, Material::Paper.light());
            canvas.set(x + across + 1, y + down + 1, Material::Glow.shade());
        }
    }
}

/// The light comes from the upper left, and each leaf of four by three pixels is lighter at its own upper left.
fn small_leaves((across, down): (i32, i32), half: i32, number: i32) -> Ink {
    let row = down.div_euclid(3);
    let place = across + row.rem_euclid(2) * 2 + number;
    let of_the_leaf = match (place.rem_euclid(4), down.rem_euclid(3)) {
        (0 | 1, 0) | (0, 1) => 2,
        (3, _) | (_, 2) => -2,
        _ => 0,
    };
    let of_the_bush = -(across + down * 2) * 4 / half;
    match of_the_bush + of_the_leaf {
        5.. => GREEN.light(),
        0..=4 => GREEN.base(),
        -5..=-1 => GREEN.shade(),
        _ => GREEN.deep(),
    }
}

/// Pointed leaves that open to all sides.
fn tuft(canvas: &mut Canvas, (x, y): (i32, i32), number: i32) {
    let turn = number % 2 * 2;
    for (point, half) in [
        ((-9 + turn, -11), 2),
        ((8 + turn, -12), 2),
        ((-1 - turn, -15), 2),
        ((-11, -5 - turn), 2),
        ((11, -6 + turn), 2),
        ((-5 + turn, -9), 2),
        ((5 - turn, -8), 2),
    ] {
        add_outlined(canvas, |leaf| paint_leaf(leaf, (x, y), point, half));
    }
}
