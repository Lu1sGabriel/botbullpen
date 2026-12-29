//! The street around the office as data: who owns each plot, and where the roads, the lanes and the sidewalks are.
//!
//! A plan is made from the outline of the building on the corner, so it grows with it. What is drawn and who passes read
//! everything here, and nothing of them knows where the office is. A plan is only a value: there may be more than one.
//!
//! Places are in steps, 16 for each tile of the floor. `a` grows to the lower right of the screen, like the `x` of a
//! tile, and `b` to the lower left. The step `(0, 0)` is the center of the tile `(0, 0)`.
//!
//! ```text
//!              neighbours |  |
//!                         |  | <- the road along b
//!    neighbours  OFFICE   |  |  court
//!   ----------------------+  +--------
//!      the road along a
//!   ----------------------+  +--------
//!                 park    |  |  garden
//! ```

use std::ops::Range;

use super::floor_plan::{Direction, GridPoint};
use super::scene::Scene;

const STEPS_OF_A_TILE: i32 = 16;

/// Where the ground ends in the mist and the sky starts, in pairs of pixels of the art under the center of the tile
/// `(0, 0)`. The roads go on behind it, but nobody is seen there.
pub const HORIZON: i32 = -30;
/// From the edge of a plot to the kerb.
pub const SIDEWALK: i32 = 36;
/// From one kerb to the other: a gutter, a lane for each direction, and a gutter.
pub const ROAD: i32 = 72;
pub const GUTTER: i32 = 3;
/// The line between the two lanes is this wide.
pub const CENTRE_LINE: i32 = 2;
pub const LANE: i32 = (ROAD - 2 * GUTTER - CENTRE_LINE) / 2;
/// From the kerb to the middle of where people walk. It is straight before a zebra crossing.
pub const WALKWAY: i32 = 15;
/// The same before the door: who comes to the office walks between them and the building.
const WALKWAY_BEFORE_THE_DOOR: i32 = 9;
/// How far from the kerb of the other road a crossing starts and ends.
pub const CROSSING: Range<i32> = 5..26;

/// The space behind the walls at the back of the office, up to who is beside it.
const YARD: i32 = 44;
const BETWEEN_HOUSES: i32 = 44;
const DEPTH_OF_A_HOUSE: i32 = 62;
const WIDTHS_OF_HOUSES: [i32; 4] = [76, 104, 88, 92];
/// How far from the wall on the side of the door who comes and goes walks: after the steps, the pots and the hedges.
const FROM_THE_WALL: i32 = 17;
/// In the passage between the first two houses on that side, behind the first one: how far from the line of the wall, and
/// the `b`.
const OUT_OF_SIGHT: (i32, i32) = (-35, -130);
/// How deep the passage is.
const PASSAGE: i32 = 110;
/// How long the park and the court are, from the corner. After them there are houses again.
const PARK_LENGTH: i32 = 210;
const COURT_LENGTH: i32 = 345;

/// Where the building of the office ends, with every room. Behind, it ends at the walls of the tile `(0, 0)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BuildingOutline {
    pub right: i32,
    pub front: i32,
    /// Where one enters, at the right side: the first step of it on `b`, and the one after the last.
    pub entrance: (i32, i32),
}

/// The only thing that the street knows about the office.
#[must_use]
pub fn building_outline(scene: &Scene) -> BuildingOutline {
    let end_of = |tiles: i32| tiles * STEPS_OF_A_TILE - STEPS_OF_A_TILE / 2;
    // It is always on the right side.
    let entrance = scene.entrance().tiles;
    BuildingOutline {
        right: end_of(scene.bounds.right()),
        front: end_of(scene.bounds.front()),
        entrance: (end_of(entrance.y), end_of(entrance.front())),
    }
}

impl BuildingOutline {
    /// The corridor and the floor of everybody, from where the light goes out to the street. The free room at the end of each
    /// side is dark. The corridor starts as far from one wall at the back as from the other, and the door is at its end.
    #[must_use]
    pub fn lit_part(&self) -> StreetArea {
        let (door, _) = self.entrance;
        StreetArea {
            a: (door, self.right),
            b: (door, self.front),
        }
    }

    /// Whether somebody there is on the street, or in the passage from which people come. Between the posts of the door
    /// they already are.
    #[must_use]
    pub fn is_outside(&self, at: GridPoint) -> bool {
        const DEPTH_OF_THE_DOOR: i32 = 4;
        let (a, b) = steps_of(at);
        a >= self.right - DEPTH_OF_THE_DOOR || b < -STEPS_OF_A_TILE / 2
    }
}

/// The step of a place of the office.
#[must_use]
pub fn steps_of(GridPoint { x, y }: GridPoint) -> (i32, i32) {
    let steps = |tiles: f64| {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a place in the street is far from the limits"
        )]
        let steps = (tiles * f64::from(STEPS_OF_A_TILE)).round() as i32;
        steps
    };
    (steps(x), steps(y))
}

/// The corners of the way of who leaves, after the door: straight out, along the building, and into the passage where
/// nobody sees them anymore. `y` is the one of the tile where they go through the door.
pub(super) fn way_out_of_sight(end_of_the_corridor: i32, y: i32) -> [GridPoint; 3] {
    let right = end_of_the_corridor * STEPS_OF_A_TILE - STEPS_OF_A_TILE / 2;
    let of_the_passage = OUT_OF_SIGHT.1;
    [
        (right + FROM_THE_WALL, y * STEPS_OF_A_TILE),
        (right + FROM_THE_WALL, of_the_passage),
        (right + OUT_OF_SIGHT.0, of_the_passage),
    ]
    .map(|(a, b)| GridPoint {
        x: f64::from(a) / f64::from(STEPS_OF_A_TILE),
        y: f64::from(b) / f64::from(STEPS_OF_A_TILE),
    })
}

/// A part of the ground, on both sides from the first step to the one after the last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StreetArea {
    pub a: (i32, i32),
    pub b: (i32, i32),
}

impl StreetArea {
    #[must_use]
    pub fn around((a, b): (i32, i32), half_a: i32, half_b: i32) -> Self {
        Self {
            a: (a - half_a, a + half_a),
            b: (b - half_b, b + half_b),
        }
    }

    #[must_use]
    pub fn touches(&self, other: &Self) -> bool {
        let is_apart = self.a.1 <= other.a.0
            || other.a.1 <= self.a.0
            || self.b.1 <= other.b.0
            || other.b.1 <= self.b.0;
        !is_apart
    }

    /// Whether it is farther from who looks at the screen, and so has to be drawn before the other one. Two things of
    /// which none is behind the other one do not meet on the screen.
    #[must_use]
    pub fn is_behind(&self, other: &Self) -> bool {
        let (before_on_a, before_on_b) = (self.a.1 <= other.a.0, self.b.1 <= other.b.0);
        let (after_on_a, after_on_b) = (other.a.1 <= self.a.0, other.b.1 <= self.b.0);
        (before_on_a && !after_on_b) || (before_on_b && !after_on_a)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tenant {
    Office,
    /// A house or a shop. The number says which one.
    Neighbour(i32),
}

/// A place for a building.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plot {
    pub tenant: Tenant,
    pub area: StreetArea,
    /// The side of the street.
    pub faces: Direction,
}

/// What each of the four parts that the two roads leave is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Block {
    Buildings,
    Park,
    Court,
    Garden,
}

/// A line that somebody follows along the whole street.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Way {
    pub heading: Direction,
    /// Where it is across: a `b` for who goes along `a`, and the other way around.
    pub across: i32,
    /// The point of the way in front of the corner of the office, where a passage is in the middle of its time.
    pub middle: i32,
}

impl Way {
    /// Where somebody is who is `steps` after the middle.
    #[must_use]
    pub fn at(&self, steps: i32) -> (i32, i32) {
        match self.heading {
            Direction::SouthEast => (self.middle + steps, self.across),
            Direction::NorthWest => (self.middle - steps, self.across),
            Direction::SouthWest => (self.across, self.middle + steps),
            Direction::NorthEast => (self.across, self.middle - steps),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreetPlan {
    /// The one of the office is the first.
    pub plots: Vec<Plot>,
    /// The first step of each road: a `b` for the one along `a`, and an `a` for the one along `b`.
    pub road_along_a: i32,
    pub road_along_b: i32,
    /// One for each direction. Each vehicle keeps to its right.
    pub lanes: [Way; 4],
    pub walkways: [Way; 8],
}

impl StreetPlan {
    #[must_use]
    pub fn around(building: BuildingOutline) -> Self {
        let (road_along_a, road_along_b) = (building.front + SIDEWALK, building.right + SIDEWALK);
        let mut plots = vec![Plot {
            tenant: Tenant::Office,
            area: StreetArea {
                a: (-STEPS_OF_A_TILE / 2, building.right),
                b: (-STEPS_OF_A_TILE / 2, building.front),
            },
            faces: Direction::SouthEast,
        }];
        let beyond_a = road_along_a + ROAD + SIDEWALK + 6;
        let beyond_b = road_along_b + ROAD + SIDEWALK + 6;
        plots.extend(row(
            Direction::SouthWest,
            -YARD,
            building.front - 4 - DEPTH_OF_A_HOUSE,
            0,
        ));
        plots.extend(row(
            Direction::SouthEast,
            -YARD,
            building.right - 4 - DEPTH_OF_A_HOUSE,
            1,
        ));
        plots.extend(row(
            Direction::NorthEast,
            building.right - PARK_LENGTH,
            beyond_a,
            2,
        ));
        plots.extend(row(
            Direction::NorthWest,
            building.front - COURT_LENGTH,
            beyond_b,
            3,
        ));

        let from_the_corner = |edge: i32| edge - 60;
        let way = |heading, across| Way {
            heading,
            across,
            middle: from_the_corner(match heading {
                Direction::SouthEast | Direction::NorthWest => building.right,
                Direction::SouthWest | Direction::NorthEast => building.front,
            }),
        };
        let lane_at_the_start = GUTTER + LANE / 2;
        let lane_at_the_end = ROAD - GUTTER - LANE / 2;
        let walkways = |road: i32| [road - WALKWAY, road + ROAD + WALKWAY];
        let [near_a, far_a] = walkways(road_along_a);
        let [_, far_b] = walkways(road_along_b);
        let near_b = road_along_b - WALKWAY_BEFORE_THE_DOOR;
        Self {
            plots,
            road_along_a,
            road_along_b,
            // The right hand of who goes to the lower right is at the lower left, and so on around.
            lanes: [
                way(Direction::SouthEast, road_along_a + lane_at_the_end),
                way(Direction::NorthWest, road_along_a + lane_at_the_start),
                way(Direction::SouthWest, road_along_b + lane_at_the_start),
                way(Direction::NorthEast, road_along_b + lane_at_the_end),
            ],
            walkways: [
                way(Direction::SouthEast, near_a),
                way(Direction::NorthWest, far_a),
                way(Direction::SouthWest, near_b),
                way(Direction::NorthEast, far_b),
                way(Direction::NorthWest, near_a),
                way(Direction::SouthEast, far_a),
                way(Direction::NorthEast, near_b),
                way(Direction::SouthWest, far_b),
            ],
        }
    }

    /// The part of the street of a place, and how far that place is inside of it from each of the two kerbs: the one of
    /// the road along `b`, and the one of the road along `a`. Below 0 it is on that road.
    #[must_use]
    pub fn block_of(&self, a: i32, b: i32) -> (Block, i32, i32) {
        let from = |place: i32, road: i32| {
            let is_beyond = place >= road + ROAD / 2;
            let inside = if is_beyond {
                place - road - ROAD
            } else {
                road - 1 - place
            };
            (is_beyond, inside)
        };
        let (is_beyond_b, from_b) = from(a, self.road_along_b);
        let (is_beyond_a, from_a) = from(b, self.road_along_a);
        let block = match (is_beyond_b, is_beyond_a) {
            (false, false) => Block::Buildings,
            (false, true) => Block::Park,
            (true, false) => Block::Court,
            (true, true) => Block::Garden,
        };
        (block, from_b, from_a)
    }

    #[must_use]
    pub fn office(&self) -> StreetArea {
        self.plots[0].area
    }

    /// Between the first two houses on the side of the door, from where the people of the office come.
    #[must_use]
    pub fn passage(&self) -> StreetArea {
        let right = self.office().a.1;
        let end = -YARD - WIDTHS_OF_HOUSES[0];
        StreetArea {
            a: (right - PASSAGE, right),
            b: (end - BETWEEN_HOUSES, end),
        }
    }

    /// How many steps from the middle of a [`Way`] nobody can be on the screen anymore: they are behind the line of the
    /// ground, or farther than a window shows after the corner.
    #[must_use]
    pub fn reach(&self) -> i32 {
        const AFTER_THE_CORNER: i32 = 1200;
        self.road_along_a + self.road_along_b + AFTER_THE_CORNER
    }
}

/// Houses side by side up to the line where the ground ends, each one farther than the one before. `start` is where the
/// first one ends, and `line` is the first step of all of them on the other side.
fn row(faces: Direction, start: i32, line: i32, number_of_row: i32) -> impl Iterator<Item = Plot> {
    let mut end = start;
    let houses = (0..).map(move |index: i32| {
        let turn = usize::try_from(index).unwrap_or(0) % WIDTHS_OF_HOUSES.len();
        let wide = WIDTHS_OF_HOUSES[turn];
        let along = (end - wide, end);
        end -= wide + BETWEEN_HOUSES;
        let across = (line, line + DEPTH_OF_A_HOUSE);
        let area = match faces {
            Direction::SouthWest | Direction::NorthEast => StreetArea {
                a: along,
                b: across,
            },
            Direction::SouthEast | Direction::NorthWest => StreetArea {
                a: across,
                b: along,
            },
        };
        Plot {
            tenant: Tenant::Neighbour(index * 4 + number_of_row),
            area,
            faces,
        }
    });
    houses.take_while(|plot| i32::midpoint(plot.area.a.1, plot.area.b.1) > HORIZON)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALLEST: BuildingOutline = BuildingOutline {
        right: 248,
        front: 184,
        entrance: (56, 88),
    };
    /// Of teams of every size, with the free room of each side.
    fn outlines() -> impl Iterator<Item = BuildingOutline> {
        let sizes = [1, 2, 3, 4, 5, 8, 25, 50];
        sizes.into_iter().flat_map(move |implementers| {
            sizes.into_iter().map(move |reviewers| BuildingOutline {
                right: (11 + 5 * implementers) * 16 - 8,
                front: (8 + 4 * reviewers) * 16 - 8,
                ..SMALLEST
            })
        })
    }

    /// The last one before the mist, and not a street that ends in the middle of the screen.
    #[test]
    fn there_are_houses_along_the_whole_street() {
        for outline in outlines() {
            let plan = StreetPlan::around(outline);
            for faces in [
                Direction::SouthWest,
                Direction::SouthEast,
                Direction::NorthEast,
                Direction::NorthWest,
            ] {
                let farthest = plan
                    .plots
                    .iter()
                    .filter(|plot| plot.tenant != Tenant::Office && plot.faces == faces)
                    .map(|plot| i32::midpoint(plot.area.a.0, plot.area.b.0))
                    .min()
                    .unwrap();
                assert!(
                    farthest < HORIZON + 40,
                    "{outline:?}, {faces:?}: {farthest}"
                );
            }
        }
    }

    #[test]
    fn the_street_grows_with_the_building_and_no_plot_meets_another_one_or_a_road() {
        for outline in outlines() {
            let plan = StreetPlan::around(outline);
            assert_eq!(plan.office().a.1, outline.right);
            assert_eq!(plan.office().b.1, outline.front);
            for (index, plot) in plan.plots.iter().enumerate() {
                for (a, b) in [
                    (plot.area.a.0, plot.area.b.0),
                    (plot.area.a.1 - 1, plot.area.b.1 - 1),
                ] {
                    let (_, from_b, from_a) = plan.block_of(a, b);
                    assert!(
                        from_a.min(from_b) >= SIDEWALK - 1,
                        "{plot:?} is on the sidewalk"
                    );
                }
                for other in &plan.plots[index + 1..] {
                    assert!(!plot.area.touches(&other.area), "{plot:?} and {other:?}");
                }
            }
        }
    }

    /// As in Brazil: the other direction is always at the left hand.
    #[test]
    fn everybody_drives_on_the_right() {
        let plan = StreetPlan::around(SMALLEST);
        for lane in plan.lanes {
            let opposite = plan
                .lanes
                .into_iter()
                .find(|other| other.heading == opposite_of(lane.heading))
                .unwrap();
            let (now, next, beside) = (lane.at(0), lane.at(1), opposite.at(0));
            let forward = (next.0 - now.0, next.1 - now.1);
            // On the screen, with `a` to the lower right and `b` to the lower left, a quarter to the right goes from `a`
            // to `b`.
            let right_hand = (-forward.1, forward.0);
            let to_the_other = (beside.0 - now.0, beside.1 - now.1);
            let across = match lane.heading {
                Direction::SouthEast | Direction::NorthWest => (0, to_the_other.1),
                _ => (to_the_other.0, 0),
            };
            let is_at_the_right = across.0 * right_hand.0 + across.1 * right_hand.1 > 0;
            assert!(!is_at_the_right, "{lane:?} drives on the left");
        }
    }

    fn opposite_of(heading: Direction) -> Direction {
        match heading {
            Direction::SouthEast => Direction::NorthWest,
            Direction::NorthWest => Direction::SouthEast,
            Direction::SouthWest => Direction::NorthEast,
            Direction::NorthEast => Direction::SouthWest,
        }
    }

    #[test]
    fn who_walks_is_on_a_sidewalk_or_on_a_crossing() {
        for outline in outlines() {
            let plan = StreetPlan::around(outline);
            for way in plan.walkways {
                for steps in -900..900 {
                    let (a, b) = way.at(steps);
                    let (_, from_b, from_a) = plan.block_of(a, b);
                    let (road, along) = (from_a.min(from_b), from_a.max(from_b));
                    let is_on_a_crossing = road < 0 && CROSSING.contains(&along);
                    let is_on_a_sidewalk = (0..SIDEWALK).contains(&road);
                    assert!(is_on_a_crossing || is_on_a_sidewalk, "{way:?} at {steps}");
                }
            }
        }
    }

    #[test]
    fn what_is_farther_is_behind() {
        let here = StreetArea::around((0, 0), 5, 5);
        for (place, is_behind) in [
            ((-20, 0), true),
            ((0, -20), true),
            ((20, 0), false),
            ((0, 20), false),
        ] {
            let other = StreetArea::around(place, 5, 5);
            assert_eq!(other.is_behind(&here), is_behind);
            assert_eq!(here.is_behind(&other), !is_behind);
        }
        // Side by side on the screen.
        let beside = StreetArea::around((20, -20), 5, 5);
        assert!(!beside.is_behind(&here) && !here.is_behind(&beside));
    }
}
