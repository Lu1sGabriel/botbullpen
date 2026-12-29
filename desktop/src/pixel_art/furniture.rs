//! What stands on one tile: plants, shelves, lights, the water, and what only one style has. And [`object`], which knows
//! the drawing of every thing of the office.

use botbullpen::orchestration::Role;

use super::canvas::Canvas;
use super::common_furniture::{kitchenette, low_table, meeting_table, planter, standing_board};
use super::desks::{computer, desk};
use super::executive_furniture::{credenza, executive_desk, keepsake, laptop, piece_of_honour};
use super::leisure_furniture::{game_table, phone_booth, round_table, tree};
use super::palette::{Ink, Material};
use super::people::TeamLooks;
use super::seats::{Seat, armchair, meeting_chair, office_chair, sofa, soft_seat};
use super::shapes::{Art, Turn, add_box, add_grid, canvas, cuboid, cycle, on_screen};
use super::wall_decorations::{lamp, task_board, wall_piece};
use crate::office_life::ObjectKind;
use crate::office_style::OfficeStyle;

/// `look` tells apart two things of the same kind, like two desks. `None` in a style without it.
pub(super) fn object(
    style: OfficeStyle,
    looks: &TeamLooks,
    kind: ObjectKind,
    look: u8,
) -> Option<Art> {
    let number = i32::from(look);
    Some(match kind {
        ObjectKind::Desk => desk(style, number),
        ObjectKind::Computer(screen) => computer(style, screen, number),
        ObjectKind::Lamp { is_on, wall } => return lamp(style, wall, is_on),
        ObjectKind::TaskBoard => task_board(style),
        ObjectKind::WallPiece(piece) => wall_piece(style, piece),
        ObjectKind::Plant => plant(style),
        ObjectKind::Storage { facing } => storage(style, Turn(facing)),
        ObjectKind::StandingLight { is_on } => standing_light(style, is_on, number),
        ObjectKind::WaterCooler => water(style),
        ObjectKind::Kitchenette => kitchenette(style),
        ObjectKind::MeetingTable => meeting_table(style),
        ObjectKind::StandingBoard => standing_board(style),
        ObjectKind::Sofa { facing } => sofa(style, facing).into(),
        ObjectKind::SoftSeat(seat) => soft_seat(style, i32::from(seat)).into(),
        ObjectKind::LowTable => low_table(style),
        ObjectKind::Planter => planter(style),
        ObjectKind::GameTable => game_table(style),
        ObjectKind::RoundTable => round_table(style).into(),
        ObjectKind::Tree => tree(style),
        ObjectKind::PhoneBooth { facing } => phone_booth(style, Turn(facing)),
        ObjectKind::Curio { facing } => curio(style, Turn(facing)),
        ObjectKind::ExecutiveDesk => executive_desk(style),
        ObjectKind::Laptop(screen) => laptop(style, screen),
        ObjectKind::Credenza => credenza(style),
        ObjectKind::Keepsake => keepsake(style),
        ObjectKind::PieceOfHonour => piece_of_honour(style),
        ObjectKind::Chair { .. }
        | ObjectKind::Armchair { .. }
        | ObjectKind::MeetingChair { .. } => {
            let Seat { mut below, above } = seat(style, looks, kind)?;
            below.put(&above, false);
            below.into()
        }
    })
}

/// The two parts of a chair, for somebody to be between them. `None` for anything else.
pub(super) fn seat(style: OfficeStyle, looks: &TeamLooks, kind: ObjectKind) -> Option<Seat> {
    match kind {
        ObjectKind::Chair { facing, role } => {
            Some(office_chair(style, facing, looks.of(role).chair))
        }
        ObjectKind::Armchair { facing } => {
            let chosen = looks.of(Role::Orchestrator).chair;
            Some(armchair(style, facing, chosen))
        }
        ObjectKind::MeetingChair { facing, number } => {
            Some(meeting_chair(style, facing, i32::from(number)))
        }
        _ => None,
    }
}

fn plant(style: OfficeStyle) -> Art {
    match style {
        OfficeStyle::Startup => round_plant(&STARTUP_POT, &STARTUP_LEAVES, 36, |letter| {
            if letter == 'b' {
                Material::Tangerine.base()
            } else {
                Material::Chalk.base()
            }
        })
        .into(),
        OfficeStyle::Corporate => straight_plant().into(),
        OfficeStyle::GamerStudio => {
            let plant = round_plant(&GAMER_POT, &GAMER_LEAVES, 26, |_| Material::Foam.base());
            let mut light = plant.another();
            light.fill(-6, -3, 10, 1, Material::Magenta.base());
            Art::with_glow(plant, light)
        }
    }
}

const STARTUP_POT: [&str; 11] = [
    "..pppppppp..",
    "pppppppppppp",
    "pppppppppppp",
    "pppppppppppp",
    "bbbbbbbbbbbb",
    "bbbbbbbbbbbb",
    ".pppppppppp.",
    ".pppppppppp.",
    ".pppppppppp.",
    "..pppppppp..",
    "...pppppp...",
];
const GAMER_POT: [&str; 7] = [
    "pppppppppp",
    "pppppppppp",
    ".pppppppp.",
    ".pppppppp.",
    ".pppppppp.",
    "..pppppp..",
    "..pppppp..",
];
/// How high each leaf starts, and whether it goes to the right.
const STARTUP_LEAVES: [(i32, bool); 8] = [
    (31, false),
    (33, true),
    (26, true),
    (24, false),
    (18, true),
    (16, false),
    (11, true),
    (10, false),
];
const GAMER_LEAVES: [(i32, bool); 6] = [
    (23, false),
    (24, true),
    (17, true),
    (15, false),
    (9, true),
    (8, false),
];

/// Wide leaves around a stem.
fn round_plant(
    pot: &[&str],
    leaves: &[(i32, bool)],
    height: i32,
    ink_of_the_pot: fn(char) -> Ink,
) -> Canvas {
    const LEAF: [&str; 7] = [
        ".....lll.",
        "...LLllvb",
        "..LLLbvbb",
        ".LLbbvbb.",
        "Lbbvvbb..",
        "bvvbdd...",
        "vdd......",
    ];
    let mut plant = canvas();
    let width = pot.first().map_or(0, |row| row.len());
    let half = i32::try_from(width / 2).unwrap_or(0);
    let rows = i32::try_from(pot.len()).unwrap_or(0);
    let top_of_the_pot = rows - 3;
    add_grid(&mut plant, pot, (-half - 1, -top_of_the_pot), |letter| {
        Some(ink_of_the_pot(letter))
    });
    let green = Material::Foliage;
    plant.fill(-1, -height, 1, height - top_of_the_pot, green.deep());
    for (y, is_right) in leaves {
        let mut leaf = plant.another();
        leaf.grid(&LEAF, (i32::from(!is_right), -y - 6), |letter| {
            Some(match letter {
                'l' if *is_right => green.base(),
                'L' | 'l' => green.light(),
                'b' => green.base(),
                'v' => green.shade(),
                _ => green.deep(),
            })
        });
        let leaf = if *is_right { leaf } else { leaf.mirrored() };
        plant.put(&leaf, true);
    }
    plant.outline();
    plant
}

/// Blades that go up from a dark box.
fn straight_plant() -> Canvas {
    const BLADES: [(i32, i32, bool); 7] = [
        (-6, 20, false),
        (4, 19, true),
        (-3, 27, false),
        (2, 25, true),
        (-1, 31, true),
        (-5, 13, false),
        (4, 12, true),
    ];
    let green = Material::Foliage;
    let mut plant = canvas();
    for (x, height, is_dark) in BLADES {
        let mut blade = plant.another();
        for up in 0..height {
            let width = match height - up {
                ..=2 => 1,
                3..=6 => 2,
                _ => 3,
            };
            let lean = if x < -1 {
                -(up / 9)
            } else if x > 1 {
                up / 9
            } else {
                0
            };
            let ink = if up % 5 == 4 {
                green.deep()
            } else {
                green.shade()
            };
            blade.fill(x + lean, -14 - up, width, 1, ink);
            let edge = if is_dark && width > 1 {
                green.base()
            } else {
                Material::Lime.base()
            };
            blade.set(x + lean, -14 - up, edge);
        }
        plant.put(&blade, true);
    }
    let mut pot = plant.another();
    cuboid(-6..6, -6..6, 0..13).paint(&mut pot, Material::Graphite);
    plant.put(&pot, false);
    // The blades come out of it.
    for (x, _, is_dark) in BLADES {
        for up in 0..8 {
            let ink = if is_dark { green.shade() } else { green.deep() };
            plant.fill(x, -13 - up, 3, 1, ink);
            plant.set(x, -13 - up, Material::Lime.base());
        }
    }
    plant.outline();
    plant
}

fn storage(style: OfficeStyle, turn: Turn) -> Art {
    match style {
        OfficeStyle::Startup => cubes(turn).into(),
        OfficeStyle::Corporate => filing_cabinet(turn).into(),
        OfficeStyle::GamerStudio => trophies(turn),
    }
}

/// Two rows of open cubes, with a plant on top.
fn cubes(turn: Turn) -> Canvas {
    const INSIDE: [Material; 4] = [
        Material::Tangerine,
        Material::Chalk,
        Material::Lime,
        Material::Ocean,
    ];
    let mut cubes = canvas();
    let shape = turn.cuboid(-7..7, -7..7, 0..25);
    let wood = Material::Birch;
    shape.paint(&mut cubes, wood);
    turn.paint_front(&shape, &mut cubes, |along, h| {
        let (across, up) = (along % 7, h % 12);
        if across == 0 || along == 13 || up == 0 || h == 24 {
            return Some(wood.base());
        }
        let cube = along / 7 + h / 12 * 2;
        let is_full = (up < 7 && across > 1) || (cube % 3 == 0 && up < 9);
        Some(if is_full {
            cycle(&INSIDE, cube).base()
        } else {
            wood.line()
        })
    });
    // Its closed side.
    turn.paint_flank(&shape, &mut cubes, |along, h| {
        let is_edge = along == -7 || along == 6 || h == 0 || h == 24;
        Some(if is_edge { wood.shade() } else { wood.base() })
    });
    let plant = [
        "g..g..g..g",
        "gg.gg.gg.g",
        ".gggggggg.",
        "gggggggggg",
        "g.gggggg.g",
        "..wwwwww..",
        "..wwwwww..",
        "...wwww...",
    ];
    add_grid(&mut cubes, &plant, (-6, -31), |letter| {
        Some(if letter == 'g' {
            Material::Foliage.base()
        } else {
            Material::Chalk.base()
        })
    });
    cubes.outline();
    cubes
}

/// Three drawers of metal, and a folder on top.
fn filing_cabinet(turn: Turn) -> Canvas {
    let mut cabinet = canvas();
    let shape = turn.cuboid(-7..6, -6..6, 0..27);
    let metal = Material::Steel;
    shape.paint(&mut cabinet, metal);
    turn.paint_front(&shape, &mut cabinet, |along, h| {
        let is_handle = (3..8).contains(&along);
        Some(match (h - 1).rem_euclid(9) {
            8 => metal.line(),
            4 if is_handle => Material::Graphite.line(),
            5 if is_handle => Material::Fog.light(),
            _ => metal.base(),
        })
    });
    let folder = turn.cuboid(-5..1, -4..3, 27..28);
    add_box(&mut cabinet, &folder, Material::Paper);
    cabinet.outline();
    cabinet
}

/// Open shelves with cups that were won and small toys, lit from below.
fn trophies(turn: Turn) -> Art {
    const THINGS: [(i32, i32, Material); 6] = [
        (2, 2, Material::Mustard),
        (2, -4, Material::Cyan),
        (12, 3, Material::Coral),
        (12, -3, Material::Mustard),
        (22, 2, Material::Mint),
        (22, -4, Material::Pearl),
    ];
    let mut shelf = canvas();
    let shape = turn.cuboid(-6..6, -7..7, 0..32);
    let foam = Material::Foam;
    shape.paint(&mut shelf, foam);
    turn.paint_front(&shape, &mut shelf, |along, h| {
        let is_board = h % 10 < 2 || along == 0 || along == 13 || h == 31;
        Some(if is_board { foam.light() } else { foam.line() })
    });
    for (h, side, color) in THINGS {
        let (a, b) = turn.point(5, side);
        let (x, y) = on_screen(a, b, h);
        let thing = if color == Material::Mustard {
            ["mmmm", "mmmm", ".mm.", ".mm.", "mmmm"]
        } else {
            [".mm.", "mmmm", "mmmm", ".mm.", "mmmm"]
        };
        add_grid(&mut shelf, &thing, (x - 2, y - 4), |_| Some(color.base()));
    }
    shelf.outline();
    let mut light = shelf.another();
    turn.light_front(&shape, &mut light, |along, h| {
        (h % 10 == 1 && h > 9 && (1..13).contains(&along)).then(|| Material::Cyan.base())
    });
    Art::with_glow(shelf, light)
}

fn standing_light(style: OfficeStyle, is_on: bool, look: i32) -> Art {
    let mut lamp = canvas();
    let mut light = canvas();
    match style {
        // A shade of cloth on three legs.
        OfficeStyle::Startup => {
            let wood = Material::Birch;
            for step in 0..24 {
                let away = 6 - step / 4;
                lamp.fill(-away - 1, 3 - step, 2, 1, wood.shade());
                lamp.fill(away - 1, 3 - step, 2, 1, wood.base());
            }
            lamp.fill(-1, -27, 2, 24, wood.deep());
            let shade = [
                "...mmmmmmmm...",
                "..mmmmmmmmmm..",
                "..mmmmmmmmmm..",
                "..mmmmmmmmmm..",
                ".mmmmmmmmmmmm.",
                ".mmmmmmmmmmmm.",
                ".mmmmmmmmmmmm.",
                "mmmmmmmmmmmmmm",
                "mmmmmmmmmmmmmm",
                "mmmmmmmmmmmmmm",
                "..mmmmmmmmmm..",
            ];
            let place = (-7, -39);
            add_grid(&mut lamp, &shade, place, |_| Some(Material::Chalk.base()));
            lamp.outline();
            light.grid(&shade, place, |letter| {
                (letter == 'm').then(|| Material::Glow.base())
            });
            light.fill(-6, -39 + 9, 12, 1, Material::Glow.shade());
        }
        // A thin column of metal with a plate of light at the top.
        OfficeStyle::Corporate => {
            let foot = ["..ssssss..", "ssssssssss", "ssssssssss", "..ssssss.."];
            add_grid(&mut lamp, &foot, (-5, -2), |_| {
                Some(Material::Graphite.base())
            });
            lamp.fill(-1, -42, 2, 42, Material::Graphite.base());
            lamp.fill(-1, -42, 1, 42, Material::Graphite.light());
            let plate = ["ssssssssssss", "ssssssssssss", ".ssssssssss."];
            add_grid(&mut lamp, &plate, (-6, -44), |_| {
                Some(Material::Graphite.base())
            });
            lamp.outline();
            light.fill(-5, -45, 10, 1, Material::Paper.light());
            light.fill(-4, -46, 8, 1, Material::CoolLight.light());
        }
        // A tube of light, which is never off.
        OfficeStyle::GamerStudio => {
            let (tube, shine) = cycle(
                &[
                    (Material::Magenta, Material::MagentaLight),
                    (Material::Cyan, Material::CyanLight),
                ],
                look,
            );
            let foot = ["..ffff..", "ffffffff", "ffffffff", "..ffff.."];
            add_grid(&mut lamp, &foot, (-4, -2), |_| Some(Material::Foam.base()));
            lamp.fill(-1, -44, 3, 43, tube.shade());
            lamp.outline();
            light.fill(-3, -44, 7, 42, shine.deep());
            light.fill(-1, -44, 1, 42, tube.light());
            light.fill(0, -44, 2, 42, tube.base());
        }
    }
    let is_on = is_on || style == OfficeStyle::GamerStudio;
    Art {
        image: lamp,
        glow: is_on.then_some(light),
    }
}

fn water(style: OfficeStyle) -> Art {
    match style {
        OfficeStyle::Startup => water_cooler(Material::Chalk, Material::Steel).into(),
        OfficeStyle::Corporate => water_cooler(Material::Fog, Material::Graphite).into(),
        OfficeStyle::GamerStudio => fridge(),
    }
}

/// People walk right behind it, so it is lower than a real one.
fn water_cooler(body: Material, dark: Material) -> Canvas {
    let mut cooler = canvas();
    let shape = cuboid(-5..5, -5..5, 0..18);
    shape.paint(&mut cooler, body);
    shape.paint_left(&mut cooler, |a, h| {
        let is_hole = (-3..3).contains(&a);
        Some(match (a, h) {
            (_, 0) => body.deep(),
            (-2, 13..=14) => Material::Ocean.base(),
            (1, 13..=14) => Material::Coral.base(),
            (_, 8..=14) if is_hole => dark.base(),
            (-4, 11..=12) => Material::Coral.base(),
            (_, 7) => body.light(),
            _ => body.base(),
        })
    });
    let bottle = [
        "..wwwwww..",
        ".wwwwwwww.",
        "wwwwwwwwww",
        "wwwwwwwwww",
        "WWWWWWWWWW",
        "wwwwwwwwww",
        "wwwwwwwwww",
        ".wwwwwwww.",
        "...wwww...",
    ];
    add_grid(&mut cooler, &bottle, (-5, -27), |letter| {
        Some(if letter == 'W' {
            Material::Ocean.light()
        } else {
            Material::Mist.shade()
        })
    });
    for y in -24..-20 {
        cooler.set(-3, y, Material::Paper.light());
    }
    cooler.outline();
    cooler
}

/// A glass door with cans, lit from the inside.
fn fridge() -> Art {
    const HEIGHT: i32 = 25;
    const CANS: [Material; 4] = [
        Material::Cyan,
        Material::Coral,
        Material::Lime,
        Material::Magenta,
    ];
    let mut fridge = canvas();
    let shape = cuboid(-6..6, -6..6, 0..HEIGHT);
    shape.paint(&mut fridge, Material::Foam);
    fridge.outline();
    let mut light = fridge.another();
    shape.paint_left(&mut light, |a, h| {
        let is_glass = (-5..5).contains(&a) && (2..HEIGHT - 2).contains(&h);
        let (up, across) = ((h - 2) % 7, (a + 5) % 3);
        is_glass.then(|| match (up, across) {
            (0, _) => Material::Steel.shade(),
            (4, 0..=1) => Material::Steel.light(),
            (1..=3, 0..=1) => cycle(&CANS, (a + 5) / 3 + h / 7).base(),
            _ => Material::Mist.base(),
        })
    });
    Art::with_glow(fridge, light)
}

/// The one thing that tells whose office it is.
fn curio(style: OfficeStyle, turn: Turn) -> Art {
    match style {
        OfficeStyle::Startup => bicycle(turn).into(),
        OfficeStyle::Corporate => printer(turn),
        OfficeStyle::GamerStudio => arcade(turn),
    }
}

/// It is parked along the wall, so its side is what is seen. It is longer than its tile, and the one beside it is free.
fn bicycle(turn: Turn) -> Canvas {
    /// The two wheels, the saddle and the handlebar.
    const FRAME: [((i32, i32), (i32, i32)); 6] = [
        ((-7, 6), (-3, 15)),
        ((-3, 15), (6, 15)),
        ((1, 6), (-3, 15)),
        ((-7, 6), (1, 6)),
        ((1, 6), (6, 15)),
        ((6, 18), (9, 6)),
    ];
    let mut bicycle = canvas();
    let shape = turn.cuboid(-3..-2, -21..9, 0..26);
    turn.paint_front(&shape, &mut bicycle, |along, h| {
        let along = along - 14;
        for wheel in [-7, 9] {
            // Doubled, for the middle to be between two pixels.
            let (x, y) = (2 * (along - wheel) - 1, 2 * (h - 6) - 1);
            match x * x + y * y {
                ..6 => return Some(Material::Steel.light()),
                106..=170 => return Some(Material::Ebony.base()),
                _ => {}
            }
        }
        let is_frame = FRAME
            .iter()
            .any(|(from, to)| is_near_the_line((along, h), *from, *to));
        let is_saddle = (17..=18).contains(&h) && (-6..=-1).contains(&along);
        let is_handlebar = h == 19 && (5..=9).contains(&along);
        match () {
            () if is_frame => Some(Material::Tangerine.base()),
            () if is_saddle || is_handlebar => Some(Material::Ebony.shade()),
            () => None,
        }
    });
    bicycle
}

fn is_near_the_line((x, y): (i32, i32), from: (i32, i32), to: (i32, i32)) -> bool {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length = dx * dx + dy * dy;
    let along = (x - from.0) * dx + (y - from.1) * dy;
    let across = (x - from.0) * dy - (y - from.1) * dx;
    (0..=length).contains(&along) && across * across * 3 <= length * 2
}

/// It stands on the floor, with paper that comes out at its front.
fn printer(turn: Turn) -> Art {
    let mut printer = canvas();
    let (body, dark) = (Material::Fog, Material::Graphite);
    let low = turn.cuboid(-7..7, -6..6, 0..14);
    low.paint(&mut printer, body);
    turn.paint_front(&low, &mut printer, |along, h| {
        Some(match h {
            0 => body.line(),
            _ if h % 6 == 0 => body.deep(),
            _ if h % 6 == 3 && (4..9).contains(&along) => dark.base(),
            _ => body.base(),
        })
    });
    turn.cuboid(-7..5, -6..6, 14..17).paint(&mut printer, dark);
    let head = turn.cuboid(-8..7, -7..7, 17..23);
    head.paint(&mut printer, body);
    let glass = turn.cuboid(-6..3, -4..5, 23..23);
    glass.paint_top(&mut printer, |_, _| Some(body.shade()));
    printer.outline();
    let mut sheet = printer.another();
    let paper = turn.cuboid(3..10, -3..4, 15..15);
    paper.paint_top(&mut sheet, |_, _| Some(Material::Paper.light()));
    printer.put(&sheet, true);
    let mut light = printer.another();
    turn.light_front(&head, &mut light, |along, h| {
        let is_screen = (2..6).contains(&along) && (19..21).contains(&h);
        is_screen.then(|| Material::CodeGreen.base())
    });
    Art::with_glow(printer, light)
}

/// A cabinet of games: a wall of bricks, a ball and a paddle. Its colors and the game are its own.
fn arcade(turn: Turn) -> Art {
    let mut cabinet = canvas();
    let dark = Material::Abyss;
    let base = turn.cuboid(-7..5, -6..6, 0..15);
    let body = turn.cuboid(-7..0, -6..6, 15..37);
    let controls = turn.cuboid(-1..7, -6..6, 13..16);
    let head = turn.cuboid(-7..5, -6..6, 31..38);
    base.paint(&mut cabinet, dark);
    body.paint(&mut cabinet, dark);
    controls.paint(&mut cabinet, Material::Foam);
    head.paint(&mut cabinet, dark);
    cabinet.outline();

    let mut light = cabinet.another();
    // Not over the shelf with the controls, which is before the lower part.
    let legs = turn.cuboid(-7..5, -6..6, 0..11);
    turn.light_front(&legs, &mut light, |along, h| match (along, h) {
        (_, 2) => Some(Material::Magenta.base()),
        (5..=6, 5..=8) => Some(Material::Glow.shade()),
        _ => None,
    });
    turn.light_front(&head, &mut light, |along, h| {
        let is_border = along == 0 || along == 11 || h == 31 || h == 37;
        Some(match () {
            () if is_border => Material::Magenta.shade(),
            () if (along + h) % 5 < 2 => Material::Magenta.light(),
            () => Material::Magenta.base(),
        })
    });
    turn.light_front(&body, &mut light, |along, h| {
        const BRICKS: [Material; 3] = [Material::Glow, Material::Coral, Material::CodeGreen];
        let is_glass = (1..11).contains(&along) && (19..31).contains(&h);
        is_glass.then(|| match h {
            27 | 28 => cycle(&BRICKS, (along - 1) / 2).base(),
            20 if (3..7).contains(&along) => Material::Cyan.light(),
            24 if along == 7 => Material::Paper.light(),
            _ => Material::Night.deep(),
        })
    });
    for (side, color) in [
        (-1, Material::Coral),
        (2, Material::Glow),
        (4, Material::Cyan),
    ] {
        let (a, b) = turn.point(4, side);
        let (x, y) = on_screen(a, b, 16);
        light.fill(x, y, 2, 1, color.base());
    }
    let (a, b) = turn.point(3, -4);
    let (x, y) = on_screen(a, b, 16);
    let mut stick = cabinet.another();
    stick.fill(x, y - 4, 1, 4, Material::Steel.base());
    stick.fill(x - 1, y - 6, 2, 2, Material::Coral.base());
    cabinet.put(&stick, false);
    light.cut_out(&stick);
    Art::with_glow(cabinet, light)
}
