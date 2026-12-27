//! The ground outside, as a function of the place: what is there, and how high. Any part of it can be painted alone, and
//! two parts that touch always agree.

use super::voxels::{Face, first_hit, lit, scatter};
use crate::office_life::{
    Block, CENTRE_LINE, CROSSING, GUTTER, ROAD, SIDEWALK, StreetArea, StreetPlan, WALKWAY,
};
use crate::pixel_art::palette::{Ink, Material};

/// The sidewalk is that high over the road.
pub(super) const KERB_HEIGHT: i32 = 2;
/// Of the corners of the sidewalk.
const ROUND_CORNER: i32 = 16;
const KERB_WIDTH: i32 = 3;
/// Where the kerb goes down to a crossing, and how deep into the sidewalk.
const RAMP: std::ops::Range<i32> = WALKWAY - 7..WALKWAY + 7;
const RAMP_DEPTH: i32 = 7;
/// Of the grid of tiles on a sidewalk, the same as in the office.
const PAVING: i32 = 16;
/// The path of small stones around the office.
const PATH_AROUND_THE_OFFICE: i32 = 30;

/// From the inner corner of the sidewalk of the park.
pub(super) const FOUNTAIN: (i32, i32) = (84, 84);
const SQUARE_AROUND_THE_FOUNTAIN: i32 = 46;
/// From the inner corner of the sidewalk of the court.
pub(super) const COURT: (i32, i32) = (22, 22);
pub(super) const COURT_SIZE: (i32, i32) = (92, 150);
/// Where the places for cars start, beside the court, and how wide each one is.
pub(super) const PARKING: i32 = 200;
pub(super) const PARKING_PLACE: i32 = 32;
const PARKING_PLACES: i32 = 4;
const PARKING_LENGTH: i32 = 54;

pub(super) struct Ground<'a> {
    pub(super) plan: &'a StreetPlan,
    pub(super) office: StreetArea,
}

impl<'a> Ground<'a> {
    pub(super) fn of(plan: &'a StreetPlan) -> Self {
        Self {
            plan,
            office: plan.office(),
        }
    }

    /// What is seen at a pixel, from the point of the sidewalk that is on the step `(0, 0)`.
    pub(super) fn ink_at(&self, x: i32, y: i32) -> Option<Ink> {
        first_hit((x, y - 1), -KERB_HEIGHT..1, |a, b, h, face| {
            self.ink(a, b, h + KERB_HEIGHT, face)
        })
    }

    /// How far inside of its block. Below 0 it is the road.
    fn inside(from_b: i32, from_a: i32) -> i32 {
        let nearest = from_b.min(from_a);
        if nearest < 0 || from_b.max(from_a) >= ROUND_CORNER {
            return nearest;
        }
        let square = (ROUND_CORNER - from_b).pow(2) + (ROUND_CORNER - from_a).pow(2);
        ROUND_CORNER - square.isqrt()
    }

    fn is_ramp(from_b: i32, from_a: i32) -> bool {
        RAMP.contains(&from_b) && from_a < RAMP_DEPTH
            || RAMP.contains(&from_a) && from_b < RAMP_DEPTH
    }

    fn ink(&self, a: i32, b: i32, h: i32, face: Face) -> Option<Ink> {
        let (block, from_b, from_a) = self.plan.block_of(a, b);
        let inside = Self::inside(from_b, from_a);
        if inside < 0 {
            return (h == 0).then(|| self.road_ink(a, b, from_b, from_a));
        }
        if Self::is_ramp(from_b, from_a) {
            return (h <= inside / 3).then(|| lit(Material::Kerb.light(), face));
        }
        if inside < KERB_WIDTH || face != Face::Top {
            return Some(match face {
                Face::Top => Material::Kerb.light(),
                Face::Left => Material::Kerb.shade(),
                Face::Right => Material::Kerb.deep(),
            });
        }
        Some(if inside < SIDEWALK {
            sidewalk_ink(a, b, from_b, from_a, inside)
        } else {
            let from_the_sidewalk = (from_b - SIDEWALK, from_a - SIDEWALK);
            match block {
                Block::Buildings => self.ink_around_the_office(a, b),
                Block::Park => park_ink(a, b, from_the_sidewalk),
                Block::Court => court_ink(a, b, from_the_sidewalk),
                Block::Garden => garden_ink(a, b, from_the_sidewalk),
            }
        })
    }

    fn road_ink(&self, a: i32, b: i32, from_b: i32, from_a: i32) -> Ink {
        let (on_a, on_b) = (b - self.plan.road_along_a, a - self.plan.road_along_b);
        // Who comes to the corner is on the right half of the road.
        let marks = if from_b >= 0 && from_a < 0 {
            road_marks(on_a, from_b, (on_b < 0) == (on_a > ROAD / 2))
        } else if from_a >= 0 && from_b < 0 {
            road_marks(on_b, from_a, (on_a < 0) == (on_b < ROAD / 2))
        } else {
            None
        };
        // The gutter also goes around the corner.
        let is_at_the_corner = from_b >= 0 && from_a >= 0;
        if is_at_the_corner && Self::inside(from_b, from_a) >= -GUTTER {
            return Material::Pavement.deep();
        }
        marks
            .or_else(|| self.cover(a, b))
            .unwrap_or_else(|| match scatter(a, b) {
                0..=14 => Material::Asphalt.light(),
                15..=50 => Material::Asphalt.shade(),
                _ => Material::Asphalt.base(),
            })
    }

    /// The round covers of what is below the street, each one inside of a lane.
    fn cover(&self, a: i32, b: i32) -> Option<Ink> {
        const RADIUS: i32 = 7;
        let (right, front) = (self.office.a.1, self.office.b.1);
        let (road_a, road_b) = (self.plan.road_along_a, self.plan.road_along_b);
        let covers = [
            (right - 90, road_a + 53),
            (road_b + 19, front - 120),
            (road_b + 36, road_a + 30),
        ];
        covers.into_iter().find_map(|(middle_a, middle_b)| {
            let square = (a - middle_a).pow(2) + (b - middle_b).pow(2);
            let is_edge = square >= (RADIUS - 1).pow(2);
            (square <= RADIUS.pow(2)).then(|| match (a + b).rem_euclid(4) {
                _ if is_edge => Material::Asphalt.line(),
                0 | 1 => Material::Asphalt.deep(),
                _ => Material::Asphalt.shade(),
            })
        })
    }

    fn ink_around_the_office(&self, a: i32, b: i32) -> Ink {
        let (behind, right, front) = (self.office.a.0, self.office.a.1, self.office.b.1);
        if a >= behind && b >= behind && a < right && b < front {
            return ink_below_the_office(a, b);
        }
        let passage = self.plan.passage();
        let is_the_passage =
            (passage.a.0..passage.a.1).contains(&a) && (passage.b.0..passage.b.1).contains(&b);
        let is_around =
            a >= behind - PATH_AROUND_THE_OFFICE && b >= behind - PATH_AROUND_THE_OFFICE;
        if is_the_passage || is_around {
            return small_stones(a, b);
        }
        lawn(a, b)
    }
}

/// Bare earth, for the moment between the last piece of a room that is taken apart and the smaller building.
fn ink_below_the_office(a: i32, b: i32) -> Ink {
    match scatter(a, b) {
        0..=60 => Material::Clayground.light(),
        61..=200 => Material::Clayground.shade(),
        201..=230 => Material::Pavement.shade(),
        _ => Material::Clayground.base(),
    }
}

fn small_stones(a: i32, b: i32) -> Ink {
    match scatter(a, b) {
        0..=159 => Material::Pavement.shade(),
        160..=300 => Material::Pavement.light(),
        _ => Material::Pavement.base(),
    }
}

/// `across` is from one kerb to the other, and `along` is how far the corner is.
fn road_marks(across: i32, along: i32, is_coming: bool) -> Option<Ink> {
    const STOP_LINE: std::ops::Range<i32> = 30..33;
    const FIRST_DASH: i32 = 40;
    let is_on_the_lanes = (GUTTER..ROAD - GUTTER).contains(&across);
    if CROSSING.contains(&along) {
        let is_stripe = is_on_the_lanes && (across - 2).rem_euclid(10) < 5;
        return is_stripe.then(|| Material::RoadPaint.base());
    }
    if STOP_LINE.contains(&along) && is_coming && is_on_the_lanes {
        return Some(Material::RoadPaint.base());
    }
    let from_the_middle = across - (ROAD - CENTRE_LINE) / 2;
    if (0..CENTRE_LINE).contains(&from_the_middle)
        && along >= FIRST_DASH
        && (along - FIRST_DASH).rem_euclid(36) < 20
    {
        return Some(Material::RoadYellow.base());
    }
    (along >= ROUND_CORNER && !is_on_the_lanes).then(|| {
        if across == 0 || across == ROAD - 1 {
            Material::Asphalt.deep()
        } else {
            Material::Pavement.deep()
        }
    })
}

fn sidewalk_ink(a: i32, b: i32, from_b: i32, from_a: i32, inside: i32) -> Ink {
    let stone = Material::Pavement;
    // The tiles that are felt with the foot, before each crossing.
    let is_before_a_ramp =
        Ground::is_ramp(from_b, from_a - 4) || Ground::is_ramp(from_b - 4, from_a);
    if is_before_a_ramp && inside < RAMP_DEPTH + 4 {
        return if (a + b).rem_euclid(4) < 2 {
            Material::RoadYellow.light()
        } else {
            Material::RoadYellow.base()
        };
    }
    if a.rem_euclid(PAVING) == 0 || b.rem_euclid(PAVING) == 0 {
        return stone.shade();
    }
    if inside == SIDEWALK - 1 {
        return stone.deep();
    }
    let grain = scatter(a, b);
    match scatter(a.div_euclid(PAVING), b.div_euclid(PAVING)) % 9 {
        0 if grain < 200 => stone.shade(),
        1 | 2 if grain < 500 => stone.light(),
        _ if grain < 12 => stone.shade(),
        _ => stone.base(),
    }
}

fn lawn(a: i32, b: i32) -> Ink {
    let grass = Material::Lawn;
    let is_patch = scatter(a.div_euclid(24) + 5, b.div_euclid(20)) % 4 == 0;
    match scatter(a, b) {
        0..=18 => grass.light(),
        19..=46 => grass.shade(),
        grain if is_patch && grain % 5 == 0 => grass.light(),
        _ => grass.base(),
    }
}

/// Waves of small dark and pale stones, as on many sidewalks of Brazil.
fn waves(a: i32, b: i32) -> Ink {
    const WAVE: [i32; 20] = [
        0, 1, 3, 4, 5, 5, 5, 4, 3, 1, 0, -1, -3, -4, -5, -5, -5, -4, -3, -1,
    ];
    let along = (a + b).div_euclid(2).rem_euclid(20);
    let wave = usize::try_from(along).map_or(0, |index| WAVE[index]);
    if (a - b + wave * 2).rem_euclid(26) < 9 {
        Material::Pavement.shade()
    } else {
        Material::Pavement.light()
    }
}

/// Whether a place of the park is on a path that is wider by `more` on each side: from the corner to the fountain, around
/// it, and out on two sides.
pub(super) fn is_path_of_the_park((x, y): (i32, i32), more: i32) -> bool {
    let (right, front) = (x - FOUNTAIN.0, y - FOUNTAIN.1);
    let square = right.pow(2) + front.pow(2);
    square < (SQUARE_AROUND_THE_FOUNTAIN + more).pow(2)
        || (right - front).abs() < 13 + more && right < 0
        || front.abs() < 10 + more && right > 0
        || right.abs() < 10 + more && front > 0
}

fn park_ink(a: i32, b: i32, at: (i32, i32)) -> Ink {
    if is_path_of_the_park(at, 0) {
        waves(a, b)
    } else if is_path_of_the_park(at, 2) {
        Material::Kerb.shade()
    } else {
        lawn(a, b)
    }
}

fn garden_ink(a: i32, b: i32, (x, y): (i32, i32)) -> Ink {
    match (x - y).abs() {
        0..=8 => waves(a, b),
        9 | 10 => Material::Kerb.shade(),
        _ => lawn(a, b),
    }
}

fn court_ink(a: i32, b: i32, (x, y): (i32, i32)) -> Ink {
    let (across, along) = (x - COURT.0, y - COURT.1);
    let (width, length) = COURT_SIZE;
    if (0..width).contains(&across) && (0..length).contains(&along) {
        return ink_of_the_court(across, along).unwrap_or_else(|| {
            if scatter(a, b) < 40 {
                Material::Clayground.light()
            } else {
                Material::Clayground.base()
            }
        });
    }
    let place = y - PARKING;
    if (0..PARKING_LENGTH + 16).contains(&x) && (0..PARKING_PLACE * PARKING_PLACES).contains(&place)
    {
        let is_line = place % PARKING_PLACE < 2 && x < PARKING_LENGTH || x == PARKING_LENGTH;
        return if is_line {
            Material::RoadPaint.base()
        } else if scatter(a, b) < 40 {
            Material::Asphalt.shade()
        } else {
            Material::Asphalt.light()
        };
    }
    lawn(a, b)
}

/// The green around it and the white lines. `None` for the rest.
fn ink_of_the_court(across: i32, along: i32) -> Option<Ink> {
    const EDGE: i32 = 6;
    let (width, length) = COURT_SIZE;
    let is_inside =
        (EDGE..width - EDGE).contains(&across) && (EDGE..length - EDGE).contains(&along);
    if !is_inside {
        return Some(Material::Pine.base());
    }
    let (from_middle_across, from_middle_along) = (across - width / 2, along - length / 2);
    let is_ring = |radius: i32, along: i32| {
        let square = from_middle_across.pow(2) + along.pow(2);
        (radius.pow(2)..=(radius + 1).pow(2)).contains(&square)
    };
    let is_line = across == EDGE
        || across == width - EDGE - 1
        || along == EDGE
        || along == length - EDGE - 1
        || from_middle_along == 0
        || is_ring(15, from_middle_along)
        || is_ring(26, along - EDGE)
        || is_ring(26, along - length + EDGE + 1);
    is_line.then(|| Material::RoadPaint.base())
}
