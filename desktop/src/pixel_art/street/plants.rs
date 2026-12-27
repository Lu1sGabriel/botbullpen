//! Trees, hedges and what grows in a pot.

use super::voxels::{Face, from_the_middle, lit, scatter_in_space, voxels};
use crate::pixel_art::canvas::Canvas;
use crate::pixel_art::palette::{Ink, Material, Tone};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Tree {
    Round,
    Tall,
    Pine,
    Yellow,
    Pink,
    Small,
}

/// A ball of leaves: where its middle is on `a`, `b` and `h`, and its radius.
type Ball = (i32, i32, i32, i32);

impl Tree {
    fn leaves(self) -> (Material, &'static [Ball]) {
        match self {
            Self::Round => (
                Material::Leaves,
                &[
                    (0, 0, 36, 13),
                    (9, -4, 31, 9),
                    (-8, 6, 32, 9),
                    (2, 8, 29, 8),
                    (-6, -7, 40, 8),
                ],
            ),
            Self::Tall => (
                Material::Leaves,
                &[
                    (0, 0, 32, 10),
                    (1, -1, 41, 9),
                    (-1, 1, 49, 6),
                    (5, 4, 29, 7),
                    (-5, -3, 36, 8),
                ],
            ),
            Self::Yellow => (
                Material::Petals,
                &[
                    (0, 0, 34, 12),
                    (10, 0, 31, 8),
                    (-4, 9, 32, 9),
                    (-7, -7, 37, 8),
                    (4, -3, 42, 7),
                ],
            ),
            Self::Pink => (
                Material::Blossom,
                &[
                    (0, 0, 31, 11),
                    (8, 3, 29, 8),
                    (-6, 7, 28, 8),
                    (-5, -6, 34, 8),
                ],
            ),
            Self::Small => (
                Material::Leaves,
                &[(0, 0, 23, 8), (3, 3, 20, 6), (-3, -2, 27, 5)],
            ),
            Self::Pine => (Material::Pine, &[]),
        }
    }

    fn trunk(self) -> i32 {
        match self {
            Self::Pine => 12,
            Self::Small => 18,
            Self::Pink => 24,
            _ => 26,
        }
    }

    /// The highest that one of them is drawn, with its line around.
    pub(super) fn height(self) -> i32 {
        match self {
            Self::Small => 38,
            Self::Pink => 51,
            Self::Yellow => 56,
            Self::Tall | Self::Pine => 58,
            Self::Round => 59,
        }
    }

    /// How far its leaves go to each side.
    pub(super) fn radius(self) -> i32 {
        if self == Self::Small { 9 } else { 14 }
    }
}

/// The number changes its leaves a little.
pub(super) fn tree(kind: Tree, number: i32) -> Canvas {
    let (material, balls) = kind.leaves();
    let thick = if kind == Tree::Small { 1 } else { 2 };
    let mut canvas = voxels(-20..20, -20..20, 0..60, |a, b, h, face| {
        let third = |step: i32| step.div_euclid(3);
        let wobble = scatter_in_space(third(a) + number * 7, third(b), third(h)) % 7 - 3;
        let of_the_pine = (kind == Tree::Pine)
            .then(|| tone_of_the_pine((a, b, h), face, wobble))
            .flatten();
        let of_a_ball = || {
            balls
                .iter()
                .find_map(|ball| tone_of_a_ball(*ball, (a, b, h), wobble))
        };
        if let Some(tone) = of_the_pine.or_else(of_a_ball) {
            return Some(Ink { material, tone });
        }
        let is_trunk =
            (-thick..thick).contains(&a) && (-thick..thick).contains(&b) && h < kind.trunk();
        is_trunk.then(|| lit(Material::Walnut.base(), face))
    });
    canvas.outline();
    canvas
}

/// Some skirts of needles, one over the other.
fn tone_of_the_pine((a, b, h): (i32, i32, i32), face: Face, wobble: i32) -> Option<Tone> {
    const LOWEST: i32 = 9;
    let up = h - LOWEST;
    if !(0..47).contains(&up) {
        return None;
    }
    let into_the_skirt = up % 12;
    let reach = 17 - up / 4 - into_the_skirt / 2;
    if a * a + b * b + a + b > (reach * reach).max(2) + wobble {
        return None;
    }
    Some(match (face, wobble) {
        (Face::Right, _) => Tone::Deep,
        _ if into_the_skirt < 2 => Tone::Deep,
        (_, 2..) => Tone::Light,
        (_, ..=-2) => Tone::Shade,
        _ => Tone::Base,
    })
}

fn tone_of_a_ball(
    (ball_a, ball_b, ball_h, radius): Ball,
    (a, b, h): (i32, i32, i32),
    wobble: i32,
) -> Option<Tone> {
    let (on_a, on_b, up) = (a - ball_a, b - ball_b, h - ball_h);
    let square = on_a * on_a + on_b * on_b + up * up;
    if square > radius * radius + wobble * radius / 2 {
        return None;
    }
    // How much the leaves there look to the light, which comes from above and from the left. The lowest ones get little.
    let to_the_light = (8 * up + 3 * on_b - 5 * on_a) * 10 / (radius * 8);
    Some(match to_the_light + wobble + (h - 32).min(0) / 3 {
        7.. => Tone::Light,
        0..=6 => Tone::Base,
        -6..=-1 => Tone::Shade,
        _ => Tone::Deep,
    })
}

/// How wide a hedge is, and how high it gets.
pub(super) const HEDGE_WIDTH: i32 = 9;
const HEDGE_HEIGHT: i32 = 10;

pub(super) fn hedge(long: i32, is_along_a: bool, flowers: Option<Material>) -> Canvas {
    let (a, b) = if is_along_a {
        (0..long, 0..HEDGE_WIDTH)
    } else {
        (0..HEDGE_WIDTH, 0..long)
    };
    let mut canvas = voxels(a, b, 0..HEDGE_HEIGHT, |a, b, h, face| {
        let (along, across) = if is_along_a { (a, b) } else { (b, a) };
        let third = |step: i32| step.div_euclid(3);
        let wobble = scatter_in_space(third(a), third(b), third(h) + long) % 5;
        let is_end = !(1..long - 1).contains(&along);
        let is_side = across == 0 || across == HEDGE_WIDTH - 1;
        if h > 6 + wobble / 2 || (is_end || is_side) && h > 6 {
            return None;
        }
        let is_flower =
            h > 3 && face != Face::Right && scatter_in_space(a / 2, b / 2, h / 2) % 9 == 0;
        if let Some(material) = flowers.filter(|_| is_flower) {
            return Some(material.light());
        }
        Some(leaf(face, wobble > 2))
    });
    canvas.outline();
    canvas
}

fn leaf(face: Face, is_bright: bool) -> Ink {
    let leaves = Material::Leaves;
    match face {
        Face::Top if is_bright => leaves.light(),
        Face::Top => leaves.base(),
        Face::Left if is_bright => leaves.base(),
        Face::Left => leaves.shade(),
        Face::Right => leaves.deep(),
    }
}

/// A round plant in a square pot, for the two sides of the entrance.
pub(super) fn pot() -> Canvas {
    const POT_HEIGHT: i32 = 8;
    let mut canvas = voxels(-6..6, -6..6, 0..22, |a, b, h, face| {
        if h < POT_HEIGHT {
            let is_pot = from_the_middle(a) < 4 && from_the_middle(b) < 4;
            return is_pot.then(|| lit(Material::Graphite.light(), face));
        }
        let half = |step: i32| step.div_euclid(2);
        let wobble = scatter_in_space(half(a), half(b), half(h)) % 5;
        let square = (2 * a + 1).pow(2) + (2 * b + 1).pow(2) + (2 * (h - 13)).pow(2);
        (square <= 110 + wobble * 6).then(|| leaf(face, wobble > 1))
    });
    canvas.outline();
    canvas
}
