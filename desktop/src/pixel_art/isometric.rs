//! Boxes seen from above in the 2:1 view of the office.
//!
//! Three numbers say where something is: `a` along the `x` of the grid (to the lower right), `b` along its `y` (to
//! the lower left), and `h` above the floor. A tile has 16 of each side, from -8 to 8, and one `h` is one pixel.
//! On the screen that is `(a - b, (a + b) / 2 - h)`. Everything is in whole numbers, so the lines are always the
//! clean steps of two pixels that pixel art needs.

use std::ops::Range;

use super::canvas::Canvas;
use super::palette::{Ink, Material};

/// The three sides of a box that are seen: the top, the one to the lower left and the one to the lower right.
#[derive(Debug, Clone)]
pub(super) struct IsoBox {
    pub(super) a: Range<i32>,
    pub(super) b: Range<i32>,
    pub(super) h: Range<i32>,
}

impl IsoBox {
    /// One material, with the light from the upper left and a bright edge around the top.
    pub(super) fn paint(&self, canvas: &mut Canvas, material: Material) {
        let (last_a, last_b) = (self.a.end - 1, self.b.end - 1);
        self.paint_top(canvas, |a, b| {
            let is_edge = a == last_a || b == last_b;
            Some(if is_edge {
                material.light()
            } else {
                material.base()
            })
        });
        self.paint_left(canvas, |_, _| Some(material.shade()));
        self.paint_right(canvas, |_, _| Some(material.deep()));
    }

    /// `ink_of` gets `a` and `b`.
    pub(super) fn paint_top(&self, canvas: &mut Canvas, ink_of: impl Fn(i32, i32) -> Option<Ink>) {
        let across = self.a.start - self.b.end..self.a.end - self.b.start + 1;
        let down = (self.a.start + self.b.start).div_euclid(2) - self.h.end - 1
            ..(self.a.end + self.b.end).div_euclid(2) - self.h.end + 1;
        for (x, y) in canvas.positions_in(across, down) {
            let row = 2 * (y + self.h.end);
            let a = (row + x + 1).div_euclid(2);
            let b = (row - x).div_euclid(2);
            if self.a.contains(&a)
                && self.b.contains(&b)
                && let Some(ink) = ink_of(a, b)
            {
                canvas.set(x, y, ink);
            }
        }
    }

    /// Where its two sides are on the screen, from the highest to the lowest.
    fn rows(&self) -> Range<i32> {
        (self.a.start + self.b.start).div_euclid(2) - self.h.end - 1
            ..(self.a.end + self.b.end).div_euclid(2) - self.h.start + 1
    }

    /// The side to the lower left. `ink_of` gets `a` and `h`.
    pub(super) fn paint_left(&self, canvas: &mut Canvas, ink_of: impl Fn(i32, i32) -> Option<Ink>) {
        let across = self.a.start - self.b.end..self.a.end - self.b.end;
        for (x, y) in canvas.positions_in(across, self.rows()) {
            let a = x + self.b.end;
            let h = (x + 2 * self.b.end - 2 * y - 1).div_euclid(2);
            if self.a.contains(&a)
                && self.h.contains(&h)
                && let Some(ink) = ink_of(a, h)
            {
                canvas.set(x, y, ink);
            }
        }
    }

    /// The side to the lower right. `ink_of` gets `b` and `h`.
    pub(super) fn paint_right(
        &self,
        canvas: &mut Canvas,
        ink_of: impl Fn(i32, i32) -> Option<Ink>,
    ) {
        let across = self.a.end - self.b.end..self.a.end - self.b.start;
        for (x, y) in canvas.positions_in(across, self.rows()) {
            let b = self.a.end - x - 1;
            let h = (2 * self.a.end - x - 2 * y - 2).div_euclid(2);
            if self.b.contains(&b)
                && self.h.contains(&h)
                && let Some(ink) = ink_of(b, h)
            {
                canvas.set(x, y, ink);
            }
        }
    }
    /// The last row where one of its two sides is, in a column that has one.
    pub(super) fn lowest_row_at(&self, x: i32) -> i32 {
        let of_the_left = x + 2 * self.b.end - 1;
        let of_the_right = 2 * self.a.end - x - 2;
        of_the_left.min(of_the_right).div_euclid(2) - self.h.start
    }
}

#[cfg(test)]
mod tests {
    use super::super::shapes::{canvas_for, cuboid};
    use super::*;

    #[test]
    fn the_lowest_row_is_the_last_one_that_is_painted() {
        let shape = cuboid(-5..9, -4..13, 3..7);
        let mut canvas = canvas_for(shape.a.clone(), shape.b.clone(), 0..7);
        shape.paint(&mut canvas, Material::Birch);
        for x in shape.a.start - shape.b.end..shape.a.end - shape.b.start - 1 {
            let is_seen =
                |(across, down): &(i32, i32)| *across == x && canvas.get(*across, *down).is_some();
            let last = canvas.positions().filter(is_seen).map(|(_, y)| y).max();
            assert_eq!(last, Some(shape.lowest_row_at(x)), "{x}");
        }
    }

    /// Only the part of the canvas around the box is visited, and nothing of the box is outside of it.
    #[test]
    fn every_pixel_of_a_box_is_painted() {
        for shape in [
            IsoBox {
                a: -7..7,
                b: -8..24,
                h: 13..15,
            },
            IsoBox {
                a: 5..6,
                b: -3..4,
                h: -6..0,
            },
            IsoBox {
                a: -8..88,
                b: -12..-8,
                h: 0..56,
            },
        ] {
            let mut painted = Canvas::new(300, 300, (150, 150));
            shape.paint(&mut painted, Material::Oak);
            let mut expected = 0;
            for (x, y) in painted.positions() {
                let row = 2 * (y + shape.h.end);
                let is_top = shape.a.contains(&(row + x + 1).div_euclid(2))
                    && shape.b.contains(&(row - x).div_euclid(2));
                let is_left = shape.a.contains(&(x + shape.b.end))
                    && shape
                        .h
                        .contains(&(x + 2 * shape.b.end - 2 * y - 1).div_euclid(2));
                let is_right = shape.b.contains(&(shape.a.end - x - 1))
                    && shape
                        .h
                        .contains(&(2 * shape.a.end - x - 2 * y - 2).div_euclid(2));
                let is_part = is_top || is_left || is_right;
                expected += i32::from(is_part);
                assert_eq!(
                    painted.get(x, y).is_some(),
                    is_part,
                    "{x}, {y} of {shape:?}"
                );
            }
            assert!(expected > 0);
        }
    }
}
