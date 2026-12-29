//! What tells whose office it is: somebody comes to one by bicycle, and in the other there is always something to print.

use super::canvas::Canvas;
use super::isometric::IsoBox;
use super::palette::{Ink, Material};
use super::shapes::{
    Art, Turn, add_outlined, canvas_for, from_the_edge, paint_round_box, paint_sides,
};

/// It is parked along the wall, so its side is what is seen. It is longer than its tile, and the one beside it is free.
/// Its front wheel is at the right end, for who looks at it.
pub(super) fn bicycle(turn: Turn) -> Canvas {
    let shape = turn.cuboid(-6..-4, -42..18, 0..52);
    let mut bicycle = canvas_for(shape.a.clone(), shape.b.clone(), shape.h.clone());
    turn.paint_front(&shape, &mut bicycle, |along, h| {
        ink_of_the_bicycle(along - 28, h)
    });
    bicycle
}

/// How high the middle of a wheel is, and where the two are.
const AXLE: i32 = 13;
const WHEELS: [i32; 2] = [-14, 18];
const CRANK: (i32, i32) = (2, 12);

/// What is closest is first.
fn ink_of_the_bicycle(x: i32, h: i32) -> Option<Ink> {
    /// Two triangles, and the fork with the front wheel.
    const FRAME: [((i32, i32), (i32, i32)); 6] = [
        ((-6, 30), (12, 31)),
        ((12, 28), CRANK),
        (CRANK, (-7, 34)),
        ((-14, AXLE), (-6, 30)),
        ((-14, AXLE), CRANK),
        ((11, 37), (18, AXLE)),
    ];
    let (color, dark, metal) = (Material::Tangerine, Material::Ebony, Material::Steel);
    basket(x, h)
        .or_else(|| pedals(x, h))
        .or_else(|| match (x, h) {
            // The saddle, higher at its back.
            (-13..=-3, 36) | (-13..=-9, 37) => Some(Material::Leather.base()),
            (-13..=0, 35) => Some(Material::Leather.shade()),
            (-9..=-4, 34) => Some(Material::Leather.deep()),
            // The handlebar, with its grip to the back, and a bell.
            (4..=8, 40..=41) => Some(dark.shade()),
            (9..=13, 40) => Some(metal.base()),
            (9..=13, 41) => Some(metal.light()),
            (11..=12, 37..=39) => Some(metal.shade()),
            (10..=11, 42..=43) => Some(Material::Mustard.base()),
            _ => None,
        })
        .or_else(|| {
            FRAME.iter().find_map(|(from, to)| {
                let side = side_of_the_line((x, h), *from, *to)?;
                Some(if side { color.light() } else { color.base() })
            })
        })
        .or_else(|| {
            WHEELS
                .iter()
                .find_map(|wheel| ink_of_a_wheel(x - wheel, h - AXLE))
        })
        .or_else(|| {
            // What it rests on.
            let stand = side_of_the_line((x, h), (-3, 0), (0, 12));
            stand.map(|_| metal.shade())
        })
}

/// For what somebody brings, before the handlebar.
fn basket(x: i32, h: i32) -> Option<Ink> {
    let wood = Material::Birch;
    if !(28..=38).contains(&h) {
        return None;
    }
    let lean = (38 - h) / 5;
    let (left, right) = (14 + lean, 25 - lean);
    (left..=right).contains(&x).then(|| match (x, h) {
        (_, 38) => wood.light(),
        (_, 28) => wood.deep(),
        _ if x == left || x == right => wood.deep(),
        _ if (x + h) % 3 == 0 => Material::Walnut.shade(),
        _ => wood.shade(),
    })
}

/// The wheel with teeth, and the two pedals.
fn pedals(x: i32, h: i32) -> Option<Ink> {
    let (dx, dy) = (x - CRANK.0, h - CRANK.1);
    match (dx, dy) {
        (2..=6, -7..=-6) | (-6..=-2, 6..=7) => Some(Material::Ebony.base()),
        _ if side_of_the_line((dx, dy), (4, -6), (-4, 6)).is_some() => {
            Some(Material::Steel.light())
        }
        _ => match dx * dx + dy * dy {
            ..=3 => Some(Material::Steel.light()),
            9..=17 => Some(Material::Steel.shade()),
            _ => None,
        },
    }
}

/// From its middle: a hub, thin spokes, a rim of metal and the tire.
fn ink_of_a_wheel(x: i32, h: i32) -> Option<Ink> {
    let distance = 4 * (x * x + h * h);
    let is_spoke = x == 0 || h == 0 || x.abs() == h.abs();
    match distance {
        ..=12 => Some(Material::Steel.base()),
        // The lit part of the tire is at the upper left.
        441..=700 if h - x > 9 => Some(Material::Ebony.base()),
        441..=700 => Some(Material::Ebony.shade()),
        330..=440 => Some(Material::Steel.light()),
        13..=329 if is_spoke => Some(Material::Steel.base()),
        _ => None,
    }
}

/// `None` away from the line between the two places, and else whether it is on its upper side.
fn side_of_the_line((x, y): (i32, i32), from: (i32, i32), to: (i32, i32)) -> Option<bool> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length = dx * dx + dy * dy;
    let along = (x - from.0) * dx + (y - from.1) * dy;
    let across = (x - from.0) * dy - (y - from.1) * dx;
    let is_near = (0..=length).contains(&along) && across * across * 2 <= length * 3;
    let is_above = if dx == 0 {
        across > 0
    } else {
        across * dx.signum() < 0
    };
    is_near.then_some(is_above)
}

/// It stands on the floor, with paper that comes out at its front.
pub(super) fn printer(turn: Turn) -> Art {
    let (body, dark) = (Material::Fog, Material::Graphite);
    let mut printer = canvas_for(-16..16, -16..16, 0..52);
    let low = turn.cuboid(-14..14, -12..12, 0..28);
    add_outlined(&mut printer, |layer| {
        paint_sides(layer, &low, [body.light(), body.base(), body.shade()]);
        turn.paint_front(&low, layer, |along, h| Some(trays_of_paper(along, h)));
        turn.paint_flank(&low, layer, |along, h| {
            Some(match (along, h) {
                (_, 0..=1) => dark.shade(),
                // Slits for the air.
                (-8..=2, 12 | 15 | 18) => body.deep(),
                (_, 27) => body.light(),
                _ => body.base(),
            })
        });
    });
    // The dark gap where the paper comes out.
    turn.cuboid(-14..8, -12..12, 28..34)
        .paint(&mut printer, dark);
    paper_that_comes_out(&mut printer, turn);
    let head = turn.cuboid(-16..12, -14..14, 34..44);
    add_outlined(&mut printer, |layer| {
        paint_round_box(
            layer,
            &head,
            2,
            |h, is_left| match (h, is_left) {
                (43, true) => body.light(),
                (43, false) | (35..=42, true) => body.base(),
                (34, _) => body.deep(),
                _ => body.shade(),
            },
            |_, _, _| body.light(),
        );
    });
    glass_with_its_lid(&mut printer, turn);
    let mut light = printer.another();
    turn.light_front(&head, &mut light, |along, h| match (along, h) {
        (5..=10, 40) => Some(Material::CodeGreen.light()),
        (5..=10, 38..=41) => Some(Material::CodeGreen.shade()),
        (21, 40) => Some(Material::CodeGreen.base()),
        _ => None,
    });
    turn.paint_front(&head, &mut printer, |along, h| match (along, h) {
        (4 | 11, 37..=42) | (4..=11, 37 | 42) => Some(dark.base()),
        (13..=19, 38 | 40) if along % 2 == 1 => Some(dark.light()),
        _ => None,
    });
    Art::with_glow(printer, light)
}

/// Two drawers, with a mark that tells how much is left. 24 pixels wide.
fn trays_of_paper(along: i32, h: i32) -> Ink {
    let (body, dark) = (Material::Fog, Material::Graphite);
    if h < 2 {
        return dark.shade();
    }
    match ((h - 2) % 13, along) {
        (0, _) => body.line(),
        (12, _) => body.light(),
        (5..=6, 8..=15) => dark.base(),
        (7, 8..=15) | (3..=8, 20) => body.deep(),
        (3..=5, 21) => Material::Ocean.base(),
        (6..=8, 21) => Material::Paper.light(),
        (1, _) => body.shade(),
        _ => body.base(),
    }
}

/// Some sheets on a tray, the last one with what was just printed.
fn paper_that_comes_out(printer: &mut Canvas, turn: Turn) {
    let paper = Material::Paper;
    let tray = turn.cuboid(8..16, -9..9, 28..30);
    add_outlined(printer, |layer| tray.paint(layer, Material::Graphite));
    let sheets = turn.cuboid(4..15, -7..7, 30..32);
    add_outlined(printer, |layer| {
        sheets.paint(layer, paper);
        sheets.paint_top(layer, |a, b| {
            let (row, along) = if turn.looks_along_a() { (a, b) } else { (b, a) };
            Some(match (row, along) {
                (12, -5..=-1) => Material::Ocean.base(),
                (8 | 10, -5..=4) => paper.deep(),
                _ => paper.light(),
            })
        });
    });
}

/// What is copied goes below the lid.
fn glass_with_its_lid(printer: &mut Canvas, turn: Turn) {
    let body = Material::Fog;
    let lid: IsoBox = turn.cuboid(-14..6, -11..11, 44..47);
    add_outlined(printer, |layer| {
        paint_sides(layer, &lid, [body.base(), body.shade(), body.deep()]);
        lid.paint_top(layer, |a, b| {
            Some(match from_the_edge(&lid, (a, b), 0)? {
                0 => body.light(),
                3 => body.shade(),
                _ => body.base(),
            })
        });
    });
}
