//! The furniture of a room. Everything stands on one tile, except the desk.

use super::canvas::{Canvas, PixelImage};
use super::computer::computer;
use super::isometric::IsoBox;
use super::palette::Material;
use crate::office_life::{Direction, ObjectKind};

/// How high the top of a desk is.
pub(super) const DESK_HEIGHT: i32 = 15;
const SEAT_HEIGHT: i32 = 9;

/// Both images have the same size and anchor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectPicture {
    pub image: PixelImage,
    /// What gives light. It is drawn over the image, without the colors of the hour.
    pub glow: Option<PixelImage>,
}

#[must_use]
pub fn object(kind: ObjectKind) -> ObjectPicture {
    let (image, glow) = match kind {
        ObjectKind::Desk => (desk(), None),
        ObjectKind::Chair { facing } => (chair(facing), None),
        ObjectKind::Computer(screen) => computer(screen),
        ObjectKind::Lamp { is_on } => lamp(is_on),
        ObjectKind::Plant => (plant(), None),
        ObjectKind::Board => (board(), None),
        ObjectKind::Bookshelf => (bookshelf(), None),
        ObjectKind::CoffeeMachine => coffee_machine(),
    };
    ObjectPicture {
        image: image.into_image(),
        glow: glow.map(Canvas::into_image),
    }
}

/// Room for the desk, which goes to the lower left, and for what hangs on a wall.
pub(super) fn canvas() -> Canvas {
    Canvas::new(64, 84, (40, 62))
}

/// On its own tile, and on the next one to the lower left.
fn desk() -> Canvas {
    let mut desk = canvas();
    let wood = Material::Walnut;
    // The side panels and the drawers, with the dark room for the knees between them.
    IsoBox {
        a: -6..5,
        b: -7..23,
        h: 0..DESK_HEIGHT - 2,
    }
    .paint_right(&mut desk, |b, h| {
        Some(match b {
            -7..=-6 => wood.shade(),
            -5..=9 => wood.line(),
            _ if h == 0 => wood.line(),
            _ if h % 6 == 0 || b == 10 || b == 22 => wood.deep(),
            _ if (h % 6 == 3 || h % 6 == 4) && (15..18).contains(&b) => Material::Glow.shade(),
            _ => wood.shade(),
        })
    });
    IsoBox {
        a: -6..5,
        b: -7..23,
        h: 0..DESK_HEIGHT - 2,
    }
    .paint_left(&mut desk, |a, h| {
        Some(if h == 0 || a == -6 || a == 4 {
            wood.shade()
        } else {
            wood.base()
        })
    });
    let top = IsoBox {
        a: -7..7,
        b: -8..24,
        h: DESK_HEIGHT - 2..DESK_HEIGHT,
    };
    top.paint_top(&mut desk, |a, b| {
        Some(match () {
            () if a == 6 || b == 23 => Material::Oak.light(),
            () if (a + 7) % 5 == 0 && (b + a * 3).rem_euclid(13) > 3 => Material::Oak.shade(),
            () => Material::Oak.base(),
        })
    });
    top.paint_left(&mut desk, |_, _| Some(Material::Oak.shade()));
    top.paint_right(&mut desk, |_, _| Some(Material::Oak.deep()));
    desk_things(&mut desk);
    desk.outline();
    desk
}

/// The dark mat below the keyboard, for the hands of everybody to be seen.
fn desk_things(desk: &mut Canvas) {
    let mat = IsoBox {
        a: -1..7,
        b: -6..13,
        h: DESK_HEIGHT..DESK_HEIGHT,
    };
    mat.paint_top(desk, |a, b| {
        let is_edge = a == 6 || b == 12;
        Some(if is_edge {
            Material::Night.base()
        } else {
            Material::Night.shade()
        })
    });
}

fn chair(facing: Direction) -> Canvas {
    let mut chair = canvas();
    let metal = Material::Charcoal;
    // Five little wheels and the column.
    for (x, y) in [(-7, 0), (6, 0), (-4, 3), (3, 3), (0, -2)] {
        chair.fill(x - 1, y - 1, 2, 2, metal.deep());
        for step in 1..5 {
            chair.set(x - x * step / 5, y - (y + 2) * step / 5, metal.base());
        }
    }
    chair.fill(-1, -7, 2, 6, metal.shade());
    chair.set(-1, -5, metal.light());
    let fabric = Material::Lagoon;
    IsoBox {
        a: -6..6,
        b: -6..6,
        h: SEAT_HEIGHT - 3..SEAT_HEIGHT,
    }
    .paint(&mut chair, fabric);
    let faces_away = matches!(facing, Direction::NorthWest | Direction::NorthEast);
    let back = if faces_away { 6 } else { -6 };
    IsoBox {
        a: back - 1..back,
        b: -1..1,
        h: SEAT_HEIGHT..SEAT_HEIGHT + 5,
    }
    .paint(&mut chair, metal);
    let mut cushion = chair.another();
    let bottom = SEAT_HEIGHT + 3;
    // The corners are round: how much is cut from each side of a row, from the top.
    let cut_of = |h: i32| {
        [3, 1, 1, 0, 0, 0, 0, 0, 0, 1]
            .get(usize::try_from(bottom + 9 - h).unwrap_or(usize::MAX))
            .copied()
    };
    for thickness in 0..2 {
        IsoBox {
            a: back - 1..back + thickness,
            b: -7..7,
            h: bottom..bottom + 10,
        }
        .paint_right(&mut cushion, |b, h| {
            let cut = cut_of(h)?;
            let from_edge = (b + 7).min(6 - b);
            (from_edge >= cut).then(|| match () {
                () if thickness == 0 => fabric.light(),
                () if h == bottom + 4 && from_edge > 2 => fabric.deep(),
                () => fabric.shade(),
            })
        });
    }
    chair.put(&cushion, true);
    chair.outline();
    chair
}

/// A round lamp of glass, on a foot of brass.
fn lamp(is_on: bool) -> (Canvas, Option<Canvas>) {
    let mut lamp = canvas();
    // At the end of the desk, away from the screen.
    let (x, table) = (-4, 2 - DESK_HEIGHT);
    let brass = Material::Mustard;
    lamp.grid(
        &[".bbbbbb.", "bbbbbbbb", ".bbbbbb."],
        (x - 4, table - 1),
        |letter| (letter == 'b').then_some(brass.shade()),
    );
    lamp.fill(x - 1, table - 7, 2, 7, brass.base());
    let mut shade = lamp.another();
    let material = if is_on {
        Material::Glow
    } else {
        Material::Coral
    };
    shade.grid(
        &[
            "....ssss....",
            "..ssssssss..",
            ".ssssssssss.",
            "ssssssssssss",
            "ssssssssssss",
            "ssssssssssss",
        ],
        (x - 6, table - 13),
        |letter| (letter == 's').then_some(material.base()),
    );
    shade.light_from_upper_left();
    let glow = is_on.then(|| {
        let mut glow = lamp.another();
        paint_halo(&mut glow, (x, table - 6));
        glow.put(&shade, false);
        glow
    });
    lamp.put(&shade, true);
    lamp.outline();
    (lamp, glow)
}

/// Rings of light, wider than high like everything on the floor.
fn paint_halo(glow: &mut Canvas, center: (i32, i32)) {
    for (x, y) in glow.positions() {
        let (dx, dy) = (x - center.0, y - center.1);
        let distance = dx * dx + dy * dy * 2;
        let ink = match distance {
            0..=110 => Material::Halo.base(),
            111..=280 => Material::Halo.shade(),
            281..=560 => Material::Halo.deep(),
            _ => continue,
        };
        glow.set(x, y, ink);
    }
}

fn plant() -> Canvas {
    let mut plant = canvas();
    let mut pot = plant.another();
    pot.grid(
        &[
            "pppppppppppp",
            "pppppppppppp",
            ".dddddddddd.",
            ".pppppppppp.",
            ".pppppppppp.",
            ".pppppppppp.",
            ".pppppppppp.",
            "..pppppppp..",
            "..pppppppp..",
            "..pppppppp..",
            "...pppppp...",
        ],
        (-7, -10),
        |letter| match letter {
            'p' => Some(Material::Clay.base()),
            'd' => Some(Material::Clay.deep()),
            _ => None,
        },
    );
    pot.light_from_upper_left();
    plant.put(&pot, false);
    for y in -34..-10 {
        plant.set(-1, y, Material::Foliage.deep());
    }
    // From the back to the front: where each leaf leaves the stem, and whether it goes to the right.
    let leaves = [
        (-33, false),
        (-34, true),
        (-28, true),
        (-26, false),
        (-20, true),
        (-18, false),
        (-13, true),
    ];
    for (y, goes_right) in leaves {
        plant.put(&leaf(&plant, y, goes_right), true);
    }
    plant.outline();
    plant
}

/// Wide leaves with a vein in the middle, which grow up and away from the stem.
fn leaf(plant: &Canvas, y: i32, goes_right: bool) -> Canvas {
    const LEAF: [&str; 7] = [
        ".....lll.",
        "...llllvb",
        "..lllbvbb",
        ".llbbvbb.",
        "lbbvvbb..",
        "bvvbdd...",
        "vdd......",
    ];
    let mut leaf = plant.another();
    let green = Material::Foliage;
    for (row, letters) in (y - 6..).zip(LEAF) {
        for (column, letter) in (0..).zip(letters.chars()) {
            // The upper side of a leaf gets the light on both sides of the plant, but less on the right one.
            let ink = match letter {
                'l' if goes_right => green.base(),
                'l' => green.light(),
                'b' => green.base(),
                'v' => green.shade(),
                'd' => green.deep(),
                _ => continue,
            };
            let ink = if goes_right && letter == 'l' && column < 5 {
                green.light()
            } else {
                ink
            };
            leaf.set(if goes_right { column } else { -2 - column }, row, ink);
        }
    }
    leaf
}

/// A tower with books on both sides that are seen, so that it is good at any of the two walls.
fn bookshelf() -> Canvas {
    const HEIGHT: i32 = 36;
    let mut shelf = canvas();
    let wood = Material::Walnut;
    let tower = IsoBox {
        a: -7..6,
        b: -7..6,
        h: 0..HEIGHT,
    };
    // `along` starts at 0.
    let ink_of = |along: i32, h: i32| {
        let on_shelf = (h - 2) % 11;
        let is_wood = along == 0 || along == 12 || h < 2 || on_shelf < 2;
        if is_wood {
            return if on_shelf == 1 {
                wood.light()
            } else {
                wood.base()
            };
        }
        let book = (along - 1) / 2 + (h - 2) / 11 * 7;
        let color = [
            Material::Coral,
            Material::Ocean,
            Material::Mustard,
            Material::Mint,
            Material::Plum,
            Material::Linen,
        ][usize::try_from(book * 5 % 6).unwrap_or(0)];
        let top = 7 + book * 3 % 4;
        match on_shelf {
            _ if on_shelf > top => wood.line(),
            4 => color.light(),
            _ if along % 2 == 0 => color.shade(),
            _ => color.base(),
        }
    };
    tower.paint_top(&mut shelf, |a, b| {
        Some(if a == 5 || b == 5 {
            wood.light()
        } else {
            wood.base()
        })
    });
    tower.paint_left(&mut shelf, |a, h| Some(ink_of(a + 7, h)));
    tower.paint_right(&mut shelf, |b, h| Some(ink_of(b + 7, h).darker()));
    // A small globe on the top.
    let mut globe = shelf.another();
    globe.grid(
        &[
            ".ooo.", "oogoo", "oggoo", "ogooo", ".ooo.", "..b..", ".bbb.",
        ],
        (-3, -HEIGHT - 7),
        |letter| match letter {
            'o' => Some(Material::Ocean.base()),
            'g' => Some(Material::Mint.base()),
            'b' => Some(Material::Mustard.shade()),
            _ => None,
        },
    );
    globe.light_from_upper_left();
    shelf.put(&globe, true);
    shelf.outline();
    shelf
}

/// A red machine on a cabinet, with a cup below the coffee.
fn coffee_machine() -> (Canvas, Option<Canvas>) {
    const CABINET: i32 = 15;
    let mut machine = canvas();
    let cabinet = IsoBox {
        a: -7..6,
        b: -7..6,
        h: 0..CABINET,
    };
    cabinet.paint(&mut machine, Material::Linen);
    let door = |along: i32, h: i32| {
        let is_line = along == 0 || along == 12 || h == 0 || h == CABINET - 1;
        if h == 9 && (5..8).contains(&along) {
            Material::Steel.shade()
        } else if is_line {
            Material::Linen.deep()
        } else {
            Material::Linen.shade()
        }
    };
    cabinet.paint_left(&mut machine, |a, h| Some(door(a + 7, h)));
    cabinet.paint_right(&mut machine, |b, h| Some(door(b + 7, h).darker()));
    let red = Material::Coral;
    let body = IsoBox {
        a: -5..4,
        b: -6..5,
        h: CABINET..CABINET + 18,
    };
    body.paint_top(&mut machine, |_, _| Some(red.light()));
    body.paint_left(&mut machine, |a, h| {
        let is_vent = h > CABINET + 9 && h % 2 == 0 && (-3..2).contains(&a);
        Some(if is_vent { red.deep() } else { red.base() })
    });
    let front = |b: i32, h: i32| match (b, h - CABINET) {
        (-3..=2, 1..=2) => Material::Steel.shade(),
        (-1..=1, 3..=5) => Material::Paper.light(),
        (0, 6..=8) => Material::Leather.shade(),
        (-1..=1, 9..=10) => Material::Steel.base(),
        (-4..=3, 1..=10) => Material::Charcoal.line(),
        (-4..=3, 13..=15) => Material::Charcoal.shade(),
        _ => red.shade(),
    };
    body.paint_right(&mut machine, |b, h| Some(front(b, h)));
    // Clean cups wait on the top.
    let mut cups = machine.another();
    for x in [-5, 0] {
        cups.fill(x, -CABINET - 22, 4, 3, Material::Paper.base());
    }
    cups.light_from_upper_left();
    machine.put(&cups, true);
    machine.outline();
    let mut lights = machine.another();
    body.paint_right(&mut lights, |b, h| match (b, h - CABINET) {
        (2, 14) => Some(Material::CodeGreen.base()),
        (0, 14) => Some(Material::Glow.shade()),
        _ => None,
    });
    (machine, Some(lights))
}

/// A cork board with the plan of the work: notes of all colors. It hangs on the wall behind its tile.
fn board() -> Canvas {
    let mut board = canvas();
    let frame = IsoBox {
        a: -9..5,
        b: -9..-7,
        h: 22..43,
    };
    frame.paint_top(&mut board, |_, _| Some(Material::Oak.light()));
    frame.paint_right(&mut board, |_, _| Some(Material::Walnut.deep()));
    frame.paint_left(&mut board, |a, h| {
        let is_frame = a == -9 || a == 4 || h == 22 || h == 42;
        if is_frame {
            return Some(Material::Walnut.shade());
        }
        let note = [
            (-7..-4, 34..40, Material::Mustard),
            (-3..0, 35..40, Material::CodePink),
            (1..3, 34..39, Material::Mint),
            (-7..-4, 26..31, Material::Ocean),
            (-2..2, 25..32, Material::Paper),
        ]
        .into_iter()
        .find(|(columns, rows, _)| columns.contains(&a) && rows.contains(&h));
        Some(match note {
            Some((_, rows, material)) if h == rows.start => material.shade(),
            Some((_, _, material)) => material.base(),
            None if (a * 5 + h * 3) % 7 == 0 => Material::Leather.light(),
            None => Material::Oak.deep(),
        })
    });
    board.outline();
    board
}
