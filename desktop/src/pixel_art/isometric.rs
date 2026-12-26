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
        for (x, y) in canvas.positions() {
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

    /// The side to the lower left. `ink_of` gets `a` and `h`.
    pub(super) fn paint_left(&self, canvas: &mut Canvas, ink_of: impl Fn(i32, i32) -> Option<Ink>) {
        for (x, y) in canvas.positions() {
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
        for (x, y) in canvas.positions() {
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
}
