//! What lies on the floor and has a border of its own: the rug of the boss, and the ones before the shelves, the sofas and the
//! games. A color that only tells where a room is belongs to the floor, in `shell.rs`.
//!
//! They have 64x32 pixels in each tile, as the desks.

use std::ops::Range;

use super::canvas::Canvas;
use super::palette::{Ink, Material};
use super::shapes::{canvas_for, cuboid};
use super::shell::{Carpet, RoomLook};
use crate::office_life::AreaKind;
use crate::office_style::OfficeStyle;

const GOLD: Material = Material::Mustard;

/// One pixel of a rug.
#[derive(Clone, Copy)]
struct Spot {
    a: i32,
    b: i32,
    /// How far it is from the closest edge along `a`, and along `b`.
    from_edge: (i32, i32),
    /// How far it is from the middle, along `a` and along `b`.
    from_middle: (i32, i32),
}

impl Spot {
    fn distance_to_the_closest_edge(self) -> i32 {
        self.from_edge.0.min(self.from_edge.1)
    }

    /// Along the edge that is the closest one.
    fn along_the_edge(self) -> i32 {
        if self.from_edge.0 < self.from_edge.1 {
            self.b
        } else {
            self.a
        }
    }
}

type InkOfARug = fn(Spot) -> Option<Ink>;

/// Which rug lies there. `None` where the color is part of the floor.
fn ink_of(style: OfficeStyle, carpet: Carpet) -> Option<InkOfARug> {
    match (style, carpet) {
        (_, Carpet::Room(RoomLook::Orchestrator)) => Some(rug_of_the_boss),
        (OfficeStyle::Startup, Carpet::OfEverybody(AreaKind::Library)) => Some(woven_rug),
        (OfficeStyle::Corporate, Carpet::OfEverybody(AreaKind::Library)) => {
            Some(rug_with_thin_lines)
        }
        (OfficeStyle::GamerStudio, Carpet::OfEverybody(AreaKind::Lounge)) => {
            Some(rug_with_a_lattice)
        }
        (OfficeStyle::GamerStudio, Carpet::OfEverybody(AreaKind::Games)) => Some(rug_of_the_games),
        _ => None,
    }
}

pub(super) fn is_a_rug(style: OfficeStyle, carpet: Carpet) -> bool {
    ink_of(style, carpet).is_some()
}

/// Over that part of the floor, in pixels.
pub(super) fn rug(
    style: OfficeStyle,
    carpet: Carpet,
    (a, b): (Range<i32>, Range<i32>),
) -> Option<Canvas> {
    let ink_of = ink_of(style, carpet)?;
    let middle = (i32::midpoint(a.start, a.end), i32::midpoint(b.start, b.end));
    let mut rug = canvas_for(a.clone(), b.clone(), 0..0);
    cuboid(a.clone(), b.clone(), 0..0).paint_top(&mut rug, |x, y| {
        ink_of(Spot {
            a: x,
            b: y,
            from_edge: (
                (x - a.start).min(a.end - 1 - x),
                (y - b.start).min(b.end - 1 - y),
            ),
            from_middle: ((x - middle.0).abs(), (y - middle.1).abs()),
        })
    });
    Some(rug)
}

/// Thick, with threads at its two ends, a border of gold, a band with diamonds and a large figure in the middle.
fn rug_of_the_boss(spot: Spot) -> Option<Ink> {
    let plum = Material::Plum;
    let from_edge = spot.distance_to_the_closest_edge();
    // On the line in the middle of the band there is one every 16 pixels.
    let from_a_diamond = (spot.along_the_edge().rem_euclid(16) - 8).abs() + (from_edge - 15).abs();
    let from_the_middle = spot.from_middle.0 * 2 / 3 + spot.from_middle.1;
    match from_edge {
        4..=5 if is_a_thread(spot, 6) => Some(plum.base()),
        ..=5 => None,
        8 => Some(GOLD.light()),
        9..=10 => Some(GOLD.base()),
        11 => Some(plum.line()),
        12..=18 if from_a_diamond <= 1 => Some(GOLD.light()),
        12..=18 if from_a_diamond <= 3 => Some(GOLD.shade()),
        6..=7 | 12..=18 => Some(plum.deep()),
        19 => Some(GOLD.shade()),
        _ => Some(match from_the_middle {
            ..=5 => GOLD.base(),
            6..=13 => plum.base(),
            14..=15 | 23 => GOLD.shade(),
            16..=22 => plum.deep(),
            _ => flowers_in_lines(spot),
        }),
    }
}

/// Only the two ends along `a` have them. The rug itself starts that far from the edge.
fn is_a_thread(spot: Spot, start: i32) -> bool {
    spot.from_edge.0 < start && spot.from_edge.1 > start && spot.b.rem_euclid(3) != 0
}

/// Small ones, each one between two of the next line.
fn flowers_in_lines(spot: Spot) -> Ink {
    let plum = Material::Plum;
    let line = spot.b.div_euclid(14);
    let (across, along) = (
        (spot.a + line * 7).rem_euclid(14) - 7,
        spot.b.rem_euclid(14) - 7,
    );
    match across.abs() + along.abs() {
        0..=1 => GOLD.shade(),
        2..=3 if across == 0 || along == 0 => plum.light(),
        _ if (spot.a * 3 + spot.b * 5).rem_euclid(16) == 0 => plum.deep(),
        _ => plum.shade(),
    }
}

/// Of thick wool, with threads at its two ends and two lines inside of its border.
fn woven_rug(spot: Spot) -> Option<Ink> {
    let wool = Material::Butter;
    match spot.distance_to_the_closest_edge() {
        13..=15 if is_a_thread(spot, 16) => Some(wool.light()),
        ..=15 => None,
        16..=17 | 24..=25 | 28 => Some(wool.shade()),
        // One knot over every second one of the line before.
        _ if spot.b % 4 == 0 && (spot.a + spot.b / 4 * 2).rem_euclid(4) == 0 => Some(wool.light()),
        _ => Some(wool.base()),
    }
}

fn rug_with_thin_lines(spot: Spot) -> Option<Ink> {
    let wool = Material::Slate;
    match spot.distance_to_the_closest_edge() {
        ..=15 => None,
        16..=18 => Some(wool.base()),
        22 => Some(wool.light()),
        23.. if spot.b.rem_euclid(8) == 0 => Some(wool.deep()),
        _ => Some(wool.shade()),
    }
}

/// Below the sofas of the studio, with a line of the color of its lights.
fn rug_with_a_lattice(spot: Spot) -> Option<Ink> {
    let (color, plum) = (Material::Magenta, Material::Plum);
    let is_on = |place: i32| place.rem_euclid(16) == 0;
    match spot.distance_to_the_closest_edge() {
        ..=5 => None,
        7 => Some(color.shade()),
        6 | 8 => Some(color.deep()),
        9..=11 => Some(plum.line()),
        _ => Some(match (is_on(spot.a + spot.b), is_on(spot.a - spot.b)) {
            (true, true) => plum.base(),
            (true, false) | (false, true) => plum.deep(),
            (false, false) => plum.line(),
        }),
    }
}

/// Around the table of the studio: a line of light at its border, and a corner of another one inside of it.
fn rug_of_the_games(spot: Spot) -> Option<Ink> {
    let (color, navy) = (Material::Cyan, Material::Navy);
    let is_near_a_corner = spot.from_edge.0.max(spot.from_edge.1) < 36;
    match spot.distance_to_the_closest_edge() {
        ..=5 => None,
        7 => Some(color.shade()),
        6 | 8 => Some(color.deep()),
        14 if is_near_a_corner => Some(color.deep()),
        _ if (spot.a * 2 + spot.b).rem_euclid(32) < 2 => Some(navy.deep()),
        _ => Some(navy.line()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whoever walks steps from it to the floor: nothing of it is outside of its tiles, and it is the same from both sides.
    #[test]
    fn a_rug_is_in_the_middle_of_its_tiles() {
        let kinds = [
            Carpet::Room(RoomLook::Orchestrator),
            Carpet::OfEverybody(AreaKind::Library),
            Carpet::OfEverybody(AreaKind::Lounge),
            Carpet::OfEverybody(AreaKind::Games),
        ];
        let mut rugs = 0;
        for style in OfficeStyle::ALL {
            for kind in kinds {
                let Some(ink_of) = ink_of(style, kind) else {
                    continue;
                };
                rugs += 1;
                let is_seen = |from_edge| {
                    let spot = Spot {
                        a: 1,
                        b: 1,
                        from_edge,
                        from_middle: (90, 90),
                    };
                    ink_of(spot).is_some()
                };
                assert!(
                    !is_seen((0, 60)) && !is_seen((60, 0)),
                    "{style:?}, {kind:?}"
                );
                assert!(
                    is_seen((60, 16)) && is_seen((16, 60)),
                    "{style:?}, {kind:?}"
                );
                let picture = rug(style, kind, (-16..112, -16..80)).unwrap();
                let bounds = picture
                    .positions()
                    .filter(|(x, y)| picture.get(*x, *y).is_some());
                let (mut left, mut right) = (i32::MAX, i32::MIN);
                for (x, _) in bounds {
                    (left, right) = (left.min(x), right.max(x));
                }
                // The middle of these tiles is at `a` 48 and `b` 32.
                assert!(
                    (left + right - 2 * (48 - 32)).abs() <= 2,
                    "{style:?}, {kind:?}: {left}, {right}"
                );
            }
        }
        assert_eq!(rugs, 7, "the boss has one in each style");
    }
}
