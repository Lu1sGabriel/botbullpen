//! What is there because of a state of the team, in every style: somebody needs the user, somebody has to wait for the
//! week to end, a room is being built.

use super::canvas::{Canvas, PixelImage};
use super::isometric::IsoBox;
use super::palette::Material;

/// Over the floor of somebody who needs the user, so that this part is found at a glance. `borders` tells whether it ends
/// at each side of the tile, from the upper left one in the direction of a clock.
#[must_use]
pub fn highlighted_floor(borders: [bool; 4]) -> PixelImage {
    /// Wide enough to be seen behind the low walls.
    const BORDER: i32 = 3;
    let mut floor = Canvas::new(32, 17, (16, 8));
    let tile = IsoBox {
        a: -8..8,
        b: -8..8,
        h: 0..0,
    };
    tile.paint_top(&mut floor, |a, b| {
        let from_side = [a + 8, b + 8, 7 - a, 7 - b];
        let is_border = |distance: i32| {
            borders
                .iter()
                .zip(from_side)
                .any(|(is_border, from_side)| *is_border && from_side == distance)
        };
        Some(if (0..BORDER).any(is_border) {
            Material::Glow.shade()
        } else if (a + b) % 4 == 0 {
            Material::Halo.shade()
        } else {
            Material::Halo.light()
        })
    });
    floor.into_image()
}

/// The one of a reviewer who has to wait for the week to end, while the others of the same room go on. It goes on the
/// tile of the desk, and hangs on the drawers: over the desk it would hide the screen or the lamp.
#[must_use]
pub fn padlock_of_the_desk() -> PixelImage {
    let canvas = Canvas::new(32, 40, (36, 24));
    padlock(&canvas, (-20, 6)).into_image()
}

/// Its lower middle is there. The keyhole tells what it is at the smallest size.
pub(super) fn padlock(like: &Canvas, (x, y): (i32, i32)) -> Canvas {
    const PADLOCK: [&str; 14] = [
        "...ssssss...",
        "..ssssssss..",
        "..ss....ss..",
        "..ss....ss..",
        "..ss....ss..",
        "bbbbbbbbbbbb",
        "bbbbbbbbbbbb",
        "bbbbbkkbbbbb",
        "bbbbkkkkbbbb",
        "bbbbbkkbbbbb",
        "bbbbbkkbbbbb",
        "bbbbbkkbbbbb",
        "bbbbbbbbbbbb",
        ".bbbbbbbbbb.",
    ];
    let mut padlock = like.another();
    padlock.grid(&PADLOCK, (x - 6, y - 14), |letter| match letter {
        's' => Some(Material::Steel.base()),
        'b' => Some(Material::Mustard.base()),
        'k' => Some(Material::Mustard.line()),
        _ => None,
    });
    padlock.light_from_upper_left();
    padlock.outline();
    padlock
}

/// Boxes and a cone, for the middle of a room that is being built: its furniture appears around them.
#[must_use]
pub fn building_site() -> PixelImage {
    let mut site = Canvas::new(48, 48, (24, 36));
    let paper = Material::Oak;
    let boxes = [
        IsoBox {
            a: -7..5,
            b: -7..5,
            h: 0..11,
        },
        IsoBox {
            a: -6..3,
            b: -6..3,
            h: 11..19,
        },
    ];
    for shape in boxes {
        let mut cardboard = site.another();
        shape.paint(&mut cardboard, paper);
        // The tape over the middle.
        let middle = i32::midpoint(shape.b.start, shape.b.end);
        shape.paint_top(&mut cardboard, |_, b| {
            ((b - middle).abs() <= 1).then(|| Material::Paper.light())
        });
        shape.paint_right(&mut cardboard, |b, h| {
            ((b - middle).abs() <= 1 && h > shape.h.end - 5).then(|| Material::Paper.shade())
        });
        site.put(&cardboard, true);
    }
    let mut cone = site.another();
    cone.grid(
        &[
            "...cc...", "...cc...", "..cccc..", "..wwww..", "..wwww..", ".cccccc.", ".wwwwww.",
            ".cccccc.", "cccccccc", "CCCCCCCC",
        ],
        (7, -5),
        |letter| match letter {
            'c' => Some(Material::Coral.base()),
            'C' => Some(Material::Coral.deep()),
            'w' => Some(Material::Paper.base()),
            _ => None,
        },
    );
    cone.light_from_upper_left();
    site.put(&cone, true);
    site.outline();
    site.into_image()
}
