//! Smooth shapes that become hard pixels. There is no half pixel and no filter: a pixel is in the shape or it is not, and
//! the light has whole steps, as in the rest of the art.
//!
//! Every place is in pairs of pixels of the art, as the joints of a pose, the chairs and the desks. A half is one pixel.
//! What is seen only from close, as an eye, is drawn pixel by pixel, in letters.

use super::canvas::Canvas;
use super::palette::{Ink, Tone};

/// To the right of the middle of the person, and below the floor of it.
pub(super) type Spot = (f32, f32);

/// How many pixels of the art are in a pair.
const PIXELS: f32 = 2.0;

/// How the light falls on a shape: at which part of it, from the lit side to the dark one, each tone ends or begins.
#[derive(Debug, Clone, Copy)]
pub(super) struct Shading {
    light_until: f32,
    shade_from: f32,
    deep_from: f32,
}

pub(super) const ROUND: Shading = Shading {
    light_until: 0.2,
    shade_from: 0.68,
    deep_from: 0.9,
};
/// Without a bright side: skin with it seems to be wet.
pub(super) const SOFT: Shading = Shading {
    light_until: 0.0,
    shade_from: 0.8,
    deep_from: 2.0,
};

/// Draws in the places of a person who looks to the lower right, or to the upper left. Mirrored, the same places are of
/// who looks to the other two sides, and the light, which comes after, is right in both.
#[derive(Debug, Clone, Copy)]
pub(super) struct Brush {
    /// Added to every place: where the body is.
    origin: Spot,
    pub(super) is_mirrored: bool,
}

impl Brush {
    pub(super) fn new(is_mirrored: bool) -> Self {
        Self {
            origin: (0.0, 0.0),
            is_mirrored,
        }
    }

    pub(super) fn moved(self, by: Spot) -> Self {
        Self {
            origin: (self.origin.0 + by.0, self.origin.1 + by.1),
            ..self
        }
    }

    /// The same place, for the other brush.
    pub(super) fn seen_from(self, other: Self, (x, y): Spot) -> Spot {
        (
            x + self.origin.0 - other.origin.0,
            y + self.origin.1 - other.origin.1,
        )
    }

    /// In pixels, and between two of them.
    fn place(self, (x, y): Spot) -> Spot {
        let x = (x + self.origin.0) * PIXELS;
        let side = if self.is_mirrored { -x } else { x };
        (side, (y + self.origin.1) * PIXELS)
    }

    /// The pixel at a place.
    pub(super) fn pixel(self, (x, y): Spot) -> (i32, i32) {
        let x = whole((x + self.origin.0) * PIXELS + 0.5);
        let y = whole((y + self.origin.1) * PIXELS + 0.5);
        (if self.is_mirrored { -1 - x } else { x }, y)
    }

    /// A closed shape with straight sides.
    pub(super) fn polygon(self, layer: &mut Canvas, corners: &[Spot], ink: Ink) {
        let corners: Vec<Spot> = corners.iter().map(|corner| self.place(*corner)).collect();
        let Some(((_, top), (_, bottom))) = ends_of(&corners) else {
            return;
        };
        for y in whole(top)..=whole(bottom) {
            for (from, to) in inside(&corners, middle(y)) {
                // Every pixel whose middle is between the two.
                let (first, last) = (whole(from + 0.5), whole(to - 0.5));
                layer.fill(first, y, last + 1 - first, 1, ink);
            }
        }
    }

    /// A closed shape whose border goes smoothly through all the points. A point that is there twice is a corner.
    pub(super) fn blob(self, layer: &mut Canvas, points: &[Spot], ink: Ink) {
        self.polygon(layer, &smooth(points, true), ink);
    }

    /// An arm or a leg: round, and with the radius of each end.
    pub(super) fn limb(
        self,
        layer: &mut Canvas,
        from: Spot,
        to: Spot,
        (first, last): (f32, f32),
        ink: Ink,
    ) {
        let (from, to) = (self.place(from), self.place(to));
        let along = (to.0 - from.0, to.1 - from.1);
        let length = (along.0 * along.0 + along.1 * along.1).max(0.01);
        let reach = first.max(last) * PIXELS;
        let is_inside = |(x, y): Spot| {
            let (x, y) = (x - from.0, y - from.1);
            let part = ((x * along.0 + y * along.1) / length).clamp(0.0, 1.0);
            let away = (x - along.0 * part).hypot(y - along.1 * part);
            away <= (first + (last - first) * part) * PIXELS
        };
        fill_where(layer, &[from, to], reach, ink, is_inside);
    }

    /// `half` is how far it goes to the side and up.
    pub(super) fn ellipse(self, layer: &mut Canvas, center: Spot, half: Spot, ink: Ink) {
        let center = self.place(center);
        let (wide, high) = (half.0 * PIXELS, half.1 * PIXELS);
        let is_inside = |(x, y): Spot| {
            let (x, y) = ((x - center.0) / wide, (y - center.1) / high);
            x * x + y * y <= 1.0
        };
        fill_where(layer, &[center], wide.max(high), ink, is_inside);
    }

    /// A line of one pixel, only over what is already drawn there.
    pub(super) fn line(self, layer: &mut Canvas, points: &[Spot], ink: Ink) {
        for (x, y) in self.path(points) {
            if layer.get(x, y).is_some() {
                layer.set(x, y, ink);
            }
        }
    }

    /// The same, also where nothing is.
    pub(super) fn wire(self, layer: &mut Canvas, points: &[Spot], ink: Ink) {
        for (x, y) in self.path(points) {
            layer.set(x, y, ink);
        }
    }

    /// Pixels that touch each other, without a corner of three.
    fn path(self, points: &[Spot]) -> Vec<(i32, i32)> {
        let mut path: Vec<(i32, i32)> = Vec::new();
        for spot in without_gaps(&smooth(points, false)) {
            let at = self.pixel(spot);
            if path.last() == Some(&at) {
                continue;
            }
            if let [.., before, _] = path[..]
                && (before.0 - at.0).abs() <= 1
                && (before.1 - at.1).abs() <= 1
            {
                path.pop();
            }
            path.push(at);
        }
        path
    }

    /// A drawing of letters, one for each pixel, with its upper left corner at that place.
    pub(super) fn letters(
        self,
        layer: &mut Canvas,
        rows: &[&str],
        corner: Spot,
        ink_of: impl Fn(char) -> Option<Ink>,
    ) {
        let upright = Self {
            is_mirrored: false,
            ..self
        };
        let mut letters = layer.another();
        letters.grid(rows, upright.pixel(corner), ink_of);
        if self.is_mirrored {
            letters = letters.mirrored();
        }
        layer.put(&letters, false);
    }
}

/// No layer has more columns than this.
const WIDEST_LAYER: i32 = 1024;

/// Gives volume to a shape, with the light from the upper left. Only the base tone changes.
pub(super) fn shade(layer: &mut Canvas, shading: Shading) {
    let flat = layer.clone();
    for (x, y) in flat.positions_of_the_drawing() {
        let Some(ink) = flat.get(x, y).filter(|ink| ink.tone == Tone::Base) else {
            continue;
        };
        // One down for each two to the side.
        let run = |sign: i32| {
            (1..WIDEST_LAYER)
                .take_while(|step| flat.get(x + sign * step, y + sign * step / 2).is_some())
                .fold(0.0, |length, _| length + 1.0)
        };
        let (lit, dark) = (run(-1), run(1));
        let whole = lit + dark + 1.0;
        let part = (lit + 0.5) / whole;
        let tone = match () {
            () if whole < 4.0 => Tone::Base,
            () if part > shading.deep_from && whole > 9.0 => Tone::Deep,
            () if part > shading.shade_from => Tone::Shade,
            () if part < shading.light_until && whole > 6.0 => Tone::Light,
            () => Tone::Base,
        };
        layer.set(x, y, Ink { tone, ..ink });
    }
}

/// Only what is over the other drawing stays.
pub(super) fn keep_over(layer: &mut Canvas, other: &Canvas) {
    for (x, y) in layer.positions_of_the_drawing() {
        if other.get(x, y).is_none() {
            layer.clear(x, y);
        }
    }
}

/// Over what is there, with a line of its material around it only where the two meet.
pub(super) fn put_with_edge(canvas: &mut Canvas, layer: &Canvas, tone: Tone) {
    for (x, y) in layer.positions_of_the_drawing() {
        if let Some(ink) = layer.get(x, y) {
            canvas.set(x, y, ink);
        } else if canvas.get(x, y).is_some() {
            let around = [(-1, 0), (0, -1), (1, 0), (0, 1)];
            let neighbor = around
                .into_iter()
                .find_map(|(dx, dy)| layer.get(x + dx, y + dy));
            if let Some(Ink { material, .. }) = neighbor {
                canvas.set(x, y, Ink { material, tone });
            }
        }
    }
}

/// What is turned away from the light, as the leg behind the other one.
pub(super) fn in_the_shadow(layer: &mut Canvas) {
    for (x, y) in layer.positions_of_the_drawing() {
        if let Some(ink) = layer.get(x, y) {
            layer.set(x, y, ink.darker());
        }
    }
}

fn fill_where(
    layer: &mut Canvas,
    around: &[Spot],
    reach: f32,
    ink: Ink,
    is_inside: impl Fn(Spot) -> bool,
) {
    let Some(((left, top), (right, bottom))) = ends_of(around) else {
        return;
    };
    let columns = whole(left - reach)..whole(right + reach) + 1;
    let rows = whole(top - reach)..whole(bottom + reach) + 1;
    for (x, y) in layer.positions_in(columns, rows) {
        if is_inside((middle(x), middle(y))) {
            layer.set(x, y, ink);
        }
    }
}

/// The upper left corner and the lower right one of all of them.
fn ends_of(spots: &[Spot]) -> Option<(Spot, Spot)> {
    let mut all = spots.iter().copied();
    let first = all.next()?;
    Some(all.fold((first, first), |(least, most), (x, y)| {
        (
            (least.0.min(x), least.1.min(y)),
            (most.0.max(x), most.1.max(y)),
        )
    }))
}

/// From where to where that row is inside of the shape.
fn inside(corners: &[Spot], y: f32) -> Vec<(f32, f32)> {
    let next = corners.iter().skip(1).chain(corners.first());
    let mut crossings: Vec<f32> = corners
        .iter()
        .zip(next)
        .filter(|(from, to)| (from.1 > y) != (to.1 > y))
        .map(|(from, to)| from.0 + (to.0 - from.0) * (y - from.1) / (to.1 - from.1))
        .collect();
    crossings.sort_by(f32::total_cmp);
    let (pairs, _) = crossings.as_chunks::<2>();
    pairs.iter().map(|[from, to]| (*from, *to)).collect()
}

/// A curve through all the points.
fn smooth(points: &[Spot], is_closed: bool) -> Vec<Spot> {
    /// Enough for no straight part to be seen between two points.
    const STEPS: u8 = 12;
    let count = points.len();
    // `by` counts from the point before.
    let point = |index: usize, by: usize| {
        if is_closed {
            points[(index + count + by - 1) % count]
        } else {
            points[(index + by).saturating_sub(1).min(count - 1)]
        }
    };
    let parts = if is_closed { count } else { count - 1 };
    let last = (!is_closed).then(|| points[count - 1]);
    (0..parts)
        .flat_map(|index| {
            let [before, from, to, after] = [0, 1, 2, 3].map(|by| point(index, by));
            (0..STEPS).map(move |step| {
                let part = f32::from(step) / f32::from(STEPS);
                // Catmull-Rom.
                let along = |before: f32, from: f32, to: f32, after: f32| {
                    let first = to - before;
                    let second = 2.0 * before - 5.0 * from + 4.0 * to - after;
                    let third = 3.0 * from - before - 3.0 * to + after;
                    from + 0.5 * part * (first + part * (second + part * third))
                };
                (
                    along(before.0, from.0, to.0, after.0),
                    along(before.1, from.1, to.1, after.1),
                )
            })
        })
        .chain(last)
        .collect()
}

/// With places between two of them that are more than a pixel away from each other.
fn without_gaps(spots: &[Spot]) -> Vec<Spot> {
    let mut all = Vec::with_capacity(spots.len());
    all.extend(spots.first());
    for ends in spots.windows(2) {
        let (from, to) = (ends[0], ends[1]);
        let (x, y) = (to.0 - from.0, to.1 - from.1);
        let steps = whole(x.abs().max(y.abs()) * PIXELS) + 1;
        #[expect(clippy::cast_precision_loss, reason = "a line in a small drawing")]
        let part = |step: i32| step as f32 / steps as f32;
        all.extend((1..=steps).map(|step| (from.0 + x * part(step), from.1 + y * part(step))));
    }
    all
}

#[expect(clippy::cast_precision_loss, reason = "a place in a small drawing")]
fn middle(pixel: i32) -> f32 {
    pixel as f32 + 0.5
}

#[expect(clippy::cast_possible_truncation, reason = "a drawing is small")]
fn whole(place: f32) -> i32 {
    place.floor() as i32
}
