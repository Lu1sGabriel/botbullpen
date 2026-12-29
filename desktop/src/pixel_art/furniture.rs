//! What stands on one tile: plants, shelves, lights, the water, and what only one style has. And [`object`], which knows
//! the drawing of every thing of the office.

use super::bicycle_and_printer::{bicycle, printer};
use super::canvas::Canvas;
use super::common_furniture::{kitchenette, low_table, meeting_table, standing_board};
use super::desks::{computer, desk};
use super::executive_furniture::{credenza, executive_desk, keepsake, laptop, piece_of_honour};
use super::leisure_furniture::{game_table, phone_booth, round_table, tree};
use super::palette::Material;
use super::plants::{plant, planter};
use super::seats::{Seat, armchair, meeting_chair, office_chair, sofa, soft_seat};
use super::shapes::{Art, Turn, add_grid, canvas, cuboid, cycle, on_screen};
use super::standing_lights::standing_light;
use super::storage_furniture::storage;
use super::wall_decorations::{lamp, task_board, wall_piece};
use crate::office_life::ObjectKind;
use crate::office_style::OfficeStyle;

/// `look` tells apart two things of the same kind, like two desks. `None` in a style without it.
pub(super) fn object(style: OfficeStyle, kind: ObjectKind, look: u8) -> Option<Art> {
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
            let Seat { mut below, above } = seat(style, kind)?;
            below.put(&above, false);
            below.into()
        }
    })
}

/// The two parts of a chair, for somebody to be between them. `None` for anything else.
pub(super) fn seat(style: OfficeStyle, kind: ObjectKind) -> Option<Seat> {
    match kind {
        ObjectKind::Chair { facing } => Some(office_chair(style, facing)),
        ObjectKind::Armchair { facing } => Some(armchair(style, facing)),
        ObjectKind::MeetingChair { facing, number } => {
            Some(meeting_chair(style, facing, i32::from(number)))
        }
        _ => None,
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
