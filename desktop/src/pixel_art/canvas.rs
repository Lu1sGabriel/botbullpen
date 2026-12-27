//! Where a picture is drawn, pixel by pixel, before it becomes an image.

use super::palette::{Ink, Material, Tone};

/// A picture in memory, ready to become a texture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PixelImage {
    pub width: u32,
    pub height: u32,
    /// The pixel that stands on the center of the tile, from the upper left corner. It may be outside of the image.
    pub anchor: (i32, i32),
    /// Four bytes for each pixel, row by row: red, green, blue and opacity.
    pub rgba: Vec<u8>,
}

/// Every position is relative to the anchor, so that all the drawings of one thing agree without sums.
#[derive(Debug, Clone)]
pub(super) struct Canvas {
    width: i32,
    height: i32,
    anchor: (i32, i32),
    pixels: Vec<Option<Ink>>,
}

const NEIGHBORS: [(i32, i32); 4] = [(-1, 0), (0, -1), (1, 0), (0, 1)];

impl Canvas {
    pub(super) fn new(width: i32, height: i32, anchor: (i32, i32)) -> Self {
        let area = usize::try_from(width * height).unwrap_or_default();
        Self {
            width,
            height,
            anchor,
            pixels: vec![None; area],
        }
    }

    /// Empty, with the same size and anchor.
    pub(super) fn another(&self) -> Self {
        Self::new(self.width, self.height, self.anchor)
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let (column, row) = (x + self.anchor.0, y + self.anchor.1);
        let is_inside = (0..self.width).contains(&column) && (0..self.height).contains(&row);
        is_inside
            .then(|| usize::try_from(row * self.width + column).ok())
            .flatten()
    }

    pub(super) fn get(&self, x: i32, y: i32) -> Option<Ink> {
        self.index(x, y).and_then(|index| self.pixels[index])
    }

    /// What is outside of the canvas is not drawn.
    pub(super) fn set(&mut self, x: i32, y: i32, ink: Ink) {
        if let Some(index) = self.index(x, y) {
            self.pixels[index] = Some(ink);
        }
    }

    pub(super) fn positions(&self) -> impl Iterator<Item = (i32, i32)> + use<> {
        let (left, top) = (-self.anchor.0, -self.anchor.1);
        let (width, height) = (self.width, self.height);
        (top..top + height).flat_map(move |y| (left..left + width).map(move |x| (x, y)))
    }

    pub(super) fn fill(&mut self, x: i32, y: i32, width: i32, height: i32, ink: Ink) {
        for row in y..y + height {
            for column in x..x + width {
                self.set(column, row, ink);
            }
        }
    }

    /// Draws a grid of letters with its upper left corner there. `ink_of` gives the ink of each letter, and `None`
    /// leaves what is below. A dot is always empty.
    ///
    /// The grids are written by hand, so in a debug build a row of another width or a letter without ink stops the
    /// program. The tests draw every picture.
    pub(super) fn grid(
        &mut self,
        rows: &[&str],
        (x, y): (i32, i32),
        ink_of: impl Fn(char) -> Option<Ink>,
    ) {
        debug_assert!(
            rows.iter().all(|row| row.len() == rows[0].len()),
            "a grid with rows of different widths: {rows:?}"
        );
        for (row, letters) in (y..).zip(rows) {
            for (column, letter) in (x..).zip(letters.chars()) {
                if letter == '.' {
                    continue;
                }
                let ink = ink_of(letter);
                debug_assert!(ink.is_some(), "a letter without ink: {letter}");
                if let Some(ink) = ink {
                    self.set(column, row, ink);
                }
            }
        }
    }

    /// Left becomes right, around the middle of the anchor.
    pub(super) fn mirrored(&self) -> Self {
        let mut mirrored = self.another();
        for (x, y) in self.positions() {
            if let Some(ink) = self.get(x, y) {
                mirrored.set(-1 - x, y, ink);
            }
        }
        mirrored
    }

    /// Gives volume to a flat shape: light from the upper left, shadow at the right side. Only the base tone
    /// changes, so what a grid already shaded stays.
    pub(super) fn light_from_upper_left(&mut self) {
        let flat = self.clone();
        for (x, y) in flat.positions() {
            let Some(ink) = flat.get(x, y).filter(|ink| ink.tone == Tone::Base) else {
                continue;
            };
            let run = |step: (i32, i32)| flat.run_of(ink.material, (x, y), step);
            let (left, right, above) = (run((-1, 0)), run((1, 0)), run((0, -1)));
            let width = left + right + 1;
            let shadow = if width >= 7 { 2 } else { i32::from(width >= 3) };
            let tone = if right < shadow {
                Tone::Shade
            } else if above == 1 && left >= 1 && left * 5 < width * 3 && width >= 5 {
                Tone::Light
            } else {
                Tone::Base
            };
            self.set(x, y, Ink { tone, ..ink });
        }
    }

    /// How many pixels of the same material follow in that direction.
    fn run_of(&self, material: Material, (x, y): (i32, i32), (dx, dy): (i32, i32)) -> i32 {
        (1..self.width.max(self.height))
            .take_while(|step| {
                self.get(x + dx * step, y + dy * step)
                    .is_some_and(|ink| ink.material == material)
            })
            .last()
            .unwrap_or(0)
    }

    /// Puts another drawing over this one. With `edge`, a line separates it from what is below.
    pub(super) fn put(&mut self, layer: &Self, edge: bool) {
        for (x, y) in layer.positions() {
            if let Some(ink) = layer.get(x, y) {
                self.set(x, y, ink);
            } else if edge
                && self.get(x, y).is_some()
                && let Some(neighbor) = layer.solid_neighbor(x, y)
            {
                self.set(x, y, neighbor.material.line());
            }
        }
    }

    /// Takes away what is behind another drawing.
    pub(super) fn cut_out(&mut self, other: &Self) {
        for (x, y) in other.positions() {
            if other.get(x, y).is_some()
                && let Some(index) = self.index(x, y)
            {
                self.pixels[index] = None;
            }
        }
    }

    /// A dark line around everything, with the tint of what it surrounds.
    pub(super) fn outline(&mut self) {
        let shape = self.clone();
        for (x, y) in shape.positions() {
            if shape.get(x, y).is_none_or(|ink| !ink.is_solid())
                && let Some(neighbor) = shape.solid_neighbor(x, y)
            {
                self.set(x, y, neighbor.material.line());
            }
        }
    }

    fn solid_neighbor(&self, x: i32, y: i32) -> Option<Ink> {
        NEIGHBORS
            .into_iter()
            .filter_map(|(dx, dy)| self.get(x + dx, y + dy))
            .find(|ink| ink.is_solid())
    }

    /// The same picture without its empty edges, which would only take memory of the graphics card.
    pub(super) fn trimmed(&self) -> Self {
        let mut seen = self.positions().filter(|(x, y)| self.get(*x, *y).is_some());
        let Some((x, y)) = seen.next() else {
            return Self::new(1, 1, (0, 0));
        };
        let edges = (x, y, x, y);
        let (left, top, right, bottom) = seen.fold(edges, |(left, top, right, bottom), (x, y)| {
            (left.min(x), top.min(y), right.max(x), bottom.max(y))
        });
        let mut trimmed = Self::new(right - left + 1, bottom - top + 1, (-left, -top));
        trimmed.put(self, false);
        trimmed
    }

    pub(super) fn into_image(self) -> PixelImage {
        self.into_image_with(Ink::rgba)
    }

    /// With other colors than the ones of the palette.
    pub(super) fn into_image_with(self, rgba_of: impl Fn(Ink) -> [u8; 4]) -> PixelImage {
        PixelImage {
            width: self.width.unsigned_abs(),
            height: self.height.unsigned_abs(),
            anchor: self.anchor,
            rgba: self
                .pixels
                .into_iter()
                .flat_map(|ink| ink.map_or([0; 4], &rgba_of))
                .collect(),
        }
    }
}
