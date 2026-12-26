//! What the drawings of furniture have in common: boxes of one material, pieces with a line around them, and things that
//! turn to the four sides.

use std::ops::Range;

use super::canvas::Canvas;
use super::isometric::IsoBox;
use super::palette::{Ink, Material, Tone};
use crate::office_life::Direction;

/// A picture, and what gives light in it: that goes over the picture, without the colors of the hour. Both have the same
/// size and anchor.
#[derive(Debug, Clone)]
pub(super) struct Art {
    pub(super) image: Canvas,
    pub(super) glow: Option<Canvas>,
}

impl From<Canvas> for Art {
    fn from(image: Canvas) -> Self {
        Self { image, glow: None }
    }
}

impl Art {
    pub(super) fn with_glow(image: Canvas, glow: Canvas) -> Self {
        Self {
            image,
            glow: Some(glow),
        }
    }
}

/// Large enough for the longest piece of furniture. What is empty around a drawing is cut off at the end.
pub(super) fn canvas() -> Canvas {
    Canvas::new(150, 150, (75, 100))
}

pub(super) fn cuboid(a: Range<i32>, b: Range<i32>, h: Range<i32>) -> IsoBox {
    IsoBox { a, b, h }
}

/// Where a point of the space is on the screen.
pub(super) fn on_screen(a: i32, b: i32, h: i32) -> (i32, i32) {
    (a - b, (a + b).div_euclid(2) - h)
}

/// The one at that place, starting again after the last one.
pub(super) fn cycle<T: Copy>(list: &[T], index: i32) -> T {
    let length = i32::try_from(list.len()).unwrap_or(1);
    list[usize::try_from(index.rem_euclid(length)).unwrap_or(0)]
}

/// The one at that place, if there is one.
pub(super) fn at<T: Copy>(list: &[T], index: i32) -> Option<T> {
    list.get(usize::try_from(index).ok()?).copied()
}

/// The top, the left and the right side, with one ink each.
pub(super) fn paint_sides(canvas: &mut Canvas, shape: &IsoBox, [top, left, right]: [Ink; 3]) {
    shape.paint_top(canvas, |_, _| Some(top));
    shape.paint_left(canvas, |_, _| Some(left));
    shape.paint_right(canvas, |_, _| Some(right));
}

/// A box with a line around it.
pub(super) fn add_box(canvas: &mut Canvas, shape: &IsoBox, material: Material) {
    add_outlined(canvas, |layer| shape.paint(layer, material));
}

/// Something in a layer of its own, with a line around it.
pub(super) fn add_outlined(canvas: &mut Canvas, draw: impl FnOnce(&mut Canvas)) {
    let mut layer = canvas.another();
    draw(&mut layer);
    layer.outline();
    canvas.put(&layer, false);
}

/// Something round, drawn as letters: it gets its volume from the light, and a line only where it is over something.
pub(super) fn add_grid(
    canvas: &mut Canvas,
    rows: &[&str],
    place: (i32, i32),
    ink_of: impl Fn(char) -> Option<Ink>,
) {
    let mut layer = canvas.another();
    layer.grid(rows, place, ink_of);
    layer.light_from_upper_left();
    canvas.put(&layer, true);
}

/// Something that can look to the four sides. Its `front` and its `side` take the place of `a` and `b`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Turn(pub(super) Direction);

impl Turn {
    pub(super) fn cuboid(self, front: Range<i32>, side: Range<i32>, h: Range<i32>) -> IsoBox {
        let backwards = |range: Range<i32>| -range.end..-range.start;
        match self.0 {
            Direction::SouthEast => cuboid(front, side, h),
            Direction::SouthWest => cuboid(side, front, h),
            Direction::NorthWest => cuboid(backwards(front), side, h),
            Direction::NorthEast => cuboid(side, backwards(front), h),
        }
    }

    /// Where a point of it is, as `a` and `b`.
    pub(super) fn point(self, front: i32, side: i32) -> (i32, i32) {
        match self.0 {
            Direction::SouthEast => (front, side),
            Direction::SouthWest => (side, front),
            Direction::NorthWest => (-front - 1, side),
            Direction::NorthEast => (side, -front - 1),
        }
    }

    /// Whether its back is what is seen.
    pub(super) fn is_away(self) -> bool {
        matches!(self.0, Direction::NorthWest | Direction::NorthEast)
    }

    fn is_along_a(self) -> bool {
        matches!(self.0, Direction::SouthEast | Direction::NorthWest)
    }

    /// The side of a box that is across its front, seen from before or from behind. `ink_of` gets the `side` and `h`, with
    /// the inks of what looks to the lower right. The other side gets more light.
    pub(super) fn paint_across(
        self,
        shape: &IsoBox,
        canvas: &mut Canvas,
        ink_of: impl Fn(i32, i32) -> Option<Ink>,
    ) {
        if self.is_along_a() {
            shape.paint_right(canvas, ink_of);
        } else {
            shape.paint_left(canvas, |side, h| ink_of(side, h).map(lighter));
        }
    }

    /// The front of a piece of furniture. `ink_of` gets how far it is from the left end, for who looks at it, and `h`,
    /// with the inks of what looks to the lower left.
    pub(super) fn paint_front(
        self,
        shape: &IsoBox,
        canvas: &mut Canvas,
        ink_of: impl Fn(i32, i32) -> Option<Ink>,
    ) {
        if self.is_along_a() {
            let last = shape.b.end - 1;
            shape.paint_right(canvas, |b, h| ink_of(last - b, h).map(Ink::darker));
        } else {
            let first = shape.a.start;
            shape.paint_left(canvas, |a, h| ink_of(a - first, h));
        }
    }

    /// The same for what gives light, which has the same color on every side.
    pub(super) fn light_front(
        self,
        shape: &IsoBox,
        canvas: &mut Canvas,
        ink_of: impl Fn(i32, i32) -> Option<Ink>,
    ) {
        if self.is_along_a() {
            let last = shape.b.end - 1;
            shape.paint_right(canvas, |b, h| ink_of(last - b, h));
        } else {
            let first = shape.a.start;
            shape.paint_left(canvas, |a, h| ink_of(a - first, h));
        }
    }

    /// The other side that is seen.
    pub(super) fn paint_flank(
        self,
        shape: &IsoBox,
        canvas: &mut Canvas,
        ink_of: impl Fn(i32, i32) -> Option<Ink>,
    ) {
        if self.is_along_a() {
            shape.paint_left(canvas, ink_of);
        } else {
            shape.paint_right(canvas, |b, h| ink_of(b, h).map(Ink::darker));
        }
    }
}

fn lighter(ink: Ink) -> Ink {
    let tone = match ink.tone {
        Tone::Deep => Tone::Shade,
        Tone::Shade => Tone::Base,
        other => other,
    };
    Ink { tone, ..ink }
}

/// Steps of light from the middle to the outside. Where two of them meet, the pixels alternate.
pub(super) fn pool_of_light(
    (across, along): (i32, i32),
    reach: i32,
    light: Material,
    weaker: usize,
) -> Option<Ink> {
    let steps = [light.base(), light.shade(), light.deep(), light.line()];
    let distance = (across * across + along * along) * 100 / (reach * reach).max(1);
    let is_even = (across + along).rem_euclid(2) == 0;
    let step = [12, 32, 62, 100]
        .into_iter()
        .position(|limit| distance < if is_even { limit } else { limit * 9 / 10 })?;
    steps.get(step + weaker).copied()
}

/// As large as something that takes that space, with a margin for the line around it.
pub(super) fn canvas_for(a: Range<i32>, b: Range<i32>, h: Range<i32>) -> Canvas {
    const MARGIN: i32 = 4;
    let left = a.start - b.end - MARGIN;
    let right = a.end - b.start + MARGIN;
    let top = (a.start + b.start).div_euclid(2) - h.end - MARGIN;
    let bottom = (a.end + b.end).div_euclid(2) - h.start + MARGIN;
    Canvas::new(right - left, bottom - top, (-left, -top))
}

/// From the first tile to the end of the last one, in the units of the boxes.
pub(super) fn length_of(tiles: u8) -> Range<i32> {
    -8..i32::from(tiles) * 16 - 8
}
