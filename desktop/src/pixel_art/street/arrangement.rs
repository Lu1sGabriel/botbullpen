//! What stands in the street of a plan, and where. Every place is counted from a plot, a road or a sidewalk of the
//! [`StreetPlan`], so the whole street follows the building.

use super::animals::COATS;
use super::furniture::{
    DEPTH_OF_THE_STEPS, HEIGHT_OF_A_STREET_LAMP, RADIUS_OF_THE_FOUNTAIN, REACH_OF_A_LAMP,
    height_of_the_steps,
};
use super::ground::{COURT, COURT_SIZE, FOUNTAIN, PARKING, PARKING_PLACE, is_path_of_the_park};
use super::houses::{HIGHEST_ROOF, House};
use super::plants::{HEDGE_WIDTH, Tree};
use super::vehicles::{Body, Car, SIZE_OF_A_CAR, ground_of};
use super::voxels::scatter;
use super::{HIGHEST_PLACE, HORIZON, Kind};
use crate::office_life::{
    Block, BuildingOutline, Direction, GridPoint, ROAD, SIDEWALK, SeenPart, StreetArea, StreetPlan,
    Tenant, steps_of,
};
use crate::pixel_art::composition::place_on_the_screen;
use crate::pixel_art::palette::Material;
use crate::pixel_art::shell::FOUNDATION_HEIGHT;

/// Something that stands on the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Thing {
    pub(super) kind: Kind,
    /// The step of its anchor.
    pub(super) at: (i32, i32),
    /// What it takes of the ground.
    pub(super) ground: StreetArea,
    pub(super) shadow: Shadow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shadow {
    None,
    /// Of what has flat sides: how far it goes from the thing.
    Box(i32),
    /// Of a ball of leaves.
    Round(i32),
}

impl Thing {
    fn new(kind: Kind, at: (i32, i32), (half_a, half_b): (i32, i32), shadow: Shadow) -> Self {
        Self {
            kind,
            at,
            ground: StreetArea::around(at, half_a, half_b),
            shadow,
        }
    }

    /// Of what has its anchor at its farthest corner.
    fn from_the_corner(
        kind: Kind,
        (a, b): (i32, i32),
        (size_a, size_b): (i32, i32),
        shadow: Shadow,
    ) -> Self {
        Self {
            kind,
            at: (a, b),
            ground: StreetArea {
                a: (a, a + size_a),
                b: (b, b + size_b),
            },
            shadow,
        }
    }

    /// Where its anchor is on the screen, from the center of the tile `(0, 0)`.
    pub(super) fn place(&self) -> (i32, i32) {
        on_the_sidewalk(self.at)
    }
}

/// The pixel of a step of the sidewalk, or of a lawn.
pub(super) fn on_the_sidewalk((a, b): (i32, i32)) -> (i32, i32) {
    (a - b, (a + b).div_euclid(2) + FOUNDATION_HEIGHT)
}

/// Where somebody of the office is on the screen: on its floor, on the steps before the door or on the ground outside.
#[must_use]
pub fn place_of_somebody(at: GridPoint, building: BuildingOutline) -> (i32, i32) {
    let (x, y) = place_on_the_screen(at);
    let (a, b) = steps_of(at);
    let is_before_the_door = b >= 0;
    let below_the_floor = if !building.is_outside(at) {
        0
    } else if is_before_the_door && a < building.right + DEPTH_OF_THE_STEPS {
        FOUNDATION_HEIGHT - height_of_the_steps(a - building.right, FOUNDATION_HEIGHT)
    } else {
        FOUNDATION_HEIGHT
    };
    (x, y + below_the_floor)
}

/// How far a thing or its shadow goes on the screen from its place, for the widest house.
const REACH: i32 = 130;

pub(super) fn is_near((x, y): (i32, i32), view: SeenPart) -> bool {
    (view.left - REACH..view.right + REACH).contains(&x)
        && (view.top - REACH..view.bottom + REACH).contains(&y)
}

/// Everything that may be seen in that part of the screen, or have its shadow there.
pub(super) fn things_in(
    plan: &StreetPlan,
    building: BuildingOutline,
    view: SeenPart,
) -> Vec<Thing> {
    let mut things: Vec<Thing> = houses(plan).collect();
    things.extend(before_the_office(plan, building));
    things.extend(along_the_far_sidewalks(plan));
    things.extend(in_the_park(plan));
    things.extend(at_the_court(plan));
    let trees = trees(plan, view, &things);
    things.retain(|thing| is_near(thing.place(), view));
    things.extend(trees);
    things
}

/// Only the ones that are no higher on the screen than the street may get.
fn houses(plan: &StreetPlan) -> impl Iterator<Item = Thing> {
    plan.plots.iter().filter_map(|plot| {
        let Tenant::Neighbour(number) = plot.tenant else {
            return None;
        };
        let area = plot.area;
        let size = (area.a.1 - area.a.0, area.b.1 - area.b.0);
        let kind = Kind::House(House {
            number,
            faces: plot.faces,
            size,
        });
        let corner = (area.a.0, area.b.0);
        let house = Thing::from_the_corner(kind, corner, size, Shadow::Box(22));
        let top = house.place().1 - HIGHEST_ROOF;
        (top >= HIGHEST_PLACE).then_some(house)
    })
}

/// Hedges, and the steps of the entrance between two pots.
fn before_the_office(plan: &StreetPlan, building: BuildingOutline) -> Vec<Thing> {
    const LONG: i32 = 44;
    const STEP: usize = 74;
    const FROM_THE_WALL: i32 = 2;
    let BuildingOutline {
        right,
        front,
        entrance: (door, end_of_door),
    } = building;
    let hedge = |start: i32, is_along_a: bool, flowers| {
        let kind = Kind::Hedge {
            long: LONG,
            is_along_a,
            flowers,
        };
        let (at, size) = if is_along_a {
            ((start, front + FROM_THE_WALL), (LONG, HEDGE_WIDTH))
        } else {
            ((right + FROM_THE_WALL, start), (HEDGE_WIDTH, LONG))
        };
        Thing::from_the_corner(kind, at, size, Shadow::Box(3))
    };
    let flowers = |index: usize, material| (index % 2 == 1).then_some(material);
    let mut things: Vec<Thing> = (6..right - LONG)
        .step_by(STEP)
        .enumerate()
        .map(|(index, a)| hedge(a, true, flowers(index, Material::Rose)))
        .collect();
    things.extend(
        (end_of_door + 18..front - LONG)
            .step_by(STEP)
            .enumerate()
            .map(|(index, b)| hedge(b, false, flowers(index + 1, Material::Petals))),
    );
    things.push(hedge(door - 16 - LONG, false, None));
    let wide = end_of_door - door;
    things.push(Thing::from_the_corner(
        Kind::Steps { wide },
        (right, door),
        (DEPTH_OF_THE_STEPS, wide),
        Shadow::Box(2),
    ));
    for b in [door - 7, end_of_door + 7] {
        things.push(Thing::new(
            Kind::Pot,
            (right + 7, b),
            (5, 5),
            Shadow::Round(6),
        ));
    }
    // Between two hedges, out of the way of who walks.
    let cat = Kind::Cat { frame: 0 };
    let at = (6 + LONG + 15, plan.office().b.1 + 7);
    things.push(Thing::new(cat, at, (4, 5), Shadow::Round(5)));
    things
}

/// A lamp, a small tree, a lamp, and so on, at the edge of the two sidewalks that are on the other side of the roads.
/// Nothing is on the line where people walk.
fn along_the_far_sidewalks(plan: &StreetPlan) -> Vec<Thing> {
    const FROM_THE_KERB: i32 = 6;
    const FROM_THE_CORNER: i32 = 52;
    const BETWEEN: i32 = 104;
    const AFTER_THE_CORNER: i32 = 10;
    let (beyond_a, beyond_b) = (plan.road_along_a + ROAD, plan.road_along_b + ROAD);
    let mut things = Vec::new();
    let up_to_the_mist = (plan.road_along_a + plan.road_along_b) / BETWEEN;
    let is_low_enough =
        |at: (i32, i32)| on_the_sidewalk(at).1 - HEIGHT_OF_A_STREET_LAMP >= HIGHEST_PLACE;
    for number in 0..up_to_the_mist + AFTER_THE_CORNER {
        let along = FROM_THE_CORNER + number * BETWEEN;
        let places = [
            (plan.road_along_b - along, Direction::NorthEast),
            (beyond_b + along, Direction::NorthEast),
            (plan.road_along_a - along, Direction::NorthWest),
            (beyond_a + along, Direction::NorthWest),
        ];
        for (place, to) in places {
            let at = if to == Direction::NorthEast {
                (place, beyond_a + FROM_THE_KERB)
            } else {
                (beyond_b + FROM_THE_KERB, place)
            };
            if !is_low_enough(at) {
                continue;
            }
            things.push(if number % 2 == 0 {
                Thing::new(Kind::StreetLamp(to), at, (2, 2), Shadow::Round(3))
            } else {
                Thing::new(tree(Tree::Small, number), at, (4, 4), Shadow::Round(9))
            });
        }
    }
    // Behind the line of who walks, with the back to the park.
    let bus_stop = (plan.road_along_b - 204, beyond_a + 29);
    things.push(Thing::new(
        Kind::BusStop(Direction::NorthEast),
        bus_stop,
        (24, 8),
        Shadow::Box(5),
    ));
    let bin = (bus_stop.0 + 32, bus_stop.1 + 1);
    things.push(Thing::new(Kind::Bin, bin, (3, 3), Shadow::Round(4)));
    let hydrant = (beyond_b + FROM_THE_KERB, plan.road_along_a - 104);
    things.push(Thing::new(Kind::Hydrant, hydrant, (3, 3), Shadow::Round(4)));
    things
}

/// The point on the road that is below the lamp of a pole.
pub(super) fn below_the_lamp((a, b): (i32, i32), to: Direction) -> (i32, i32) {
    match to {
        Direction::SouthEast => (a + REACH_OF_A_LAMP, b),
        Direction::SouthWest => (a, b + REACH_OF_A_LAMP),
        Direction::NorthWest => (a - REACH_OF_A_LAMP, b),
        Direction::NorthEast => (a, b - REACH_OF_A_LAMP),
    }
}

/// How many drawings each kind of tree has.
pub(super) const TREES_OF_A_KIND: i32 = 5;

fn tree(kind: Tree, number: i32) -> Kind {
    Kind::Tree {
        kind,
        number: number.rem_euclid(TREES_OF_A_KIND),
    }
}

/// The place that is that far from the inner corner of the sidewalk of the park.
fn of_the_park(plan: &StreetPlan, (x, y): (i32, i32)) -> (i32, i32) {
    (
        plan.road_along_b - 1 - SIDEWALK - x,
        plan.road_along_a + ROAD + SIDEWALK + y,
    )
}

fn of_the_court(plan: &StreetPlan, (x, y): (i32, i32)) -> (i32, i32) {
    (
        plan.road_along_b + ROAD + SIDEWALK + x,
        plan.road_along_a - 1 - SIDEWALK - y,
    )
}

fn in_the_park(plan: &StreetPlan) -> Vec<Thing> {
    let middle = of_the_park(plan, FOUNTAIN);
    let half = (RADIUS_OF_THE_FOUNTAIN, RADIUS_OF_THE_FOUNTAIN);
    let mut things = vec![Thing::new(
        Kind::Fountain,
        middle,
        half,
        Shadow::Round(RADIUS_OF_THE_FOUNTAIN + 1),
    )];
    // All of them look to the water.
    for (from_the_middle, to, half) in [
        ((-4, -36), Direction::SouthWest, (13, 6)),
        ((36, 2), Direction::NorthWest, (6, 13)),
        ((-36, 2), Direction::SouthEast, (6, 13)),
    ] {
        let at = (middle.0 + from_the_middle.0, middle.1 + from_the_middle.1);
        things.push(Thing::new(Kind::Bench(to), at, half, Shadow::Box(4)));
    }
    for (x, flowers) in [(67, Material::Rose), (137, Material::Petals)] {
        const LONG: i32 = 52;
        let (a, b) = of_the_park(plan, (x + LONG, 4));
        let kind = Kind::Hedge {
            long: LONG,
            is_along_a: true,
            flowers: Some(flowers),
        };
        let size = (LONG, HEDGE_WIDTH);
        things.push(Thing::from_the_corner(kind, (a, b), size, Shadow::Box(3)));
    }
    things
}

fn at_the_court(plan: &StreetPlan) -> Vec<Thing> {
    const FENCE: i32 = 4;
    let (width, length) = COURT_SIZE;
    let middle = COURT.0 + width / 2;
    let mut things = Vec::new();
    for (y, to) in [
        (COURT.1 + 4, Direction::NorthEast),
        (COURT.1 + length - 4, Direction::SouthWest),
    ] {
        let at = of_the_court(plan, (middle, y));
        things.push(Thing::new(Kind::Goal(to), at, (17, 6), Shadow::None));
    }
    // On the two sides that are farther.
    let corner = of_the_court(plan, (COURT.0 - FENCE, COURT.1 + length + FENCE));
    let (long, deep) = (width + 2 * FENCE, length + 2 * FENCE);
    for (is_along_a, long, size) in [(false, deep, (1, deep)), (true, long, (long, 1))] {
        let kind = Kind::Fence { long, is_along_a };
        let at = if is_along_a {
            (corner.0 + 1, corner.1)
        } else {
            corner
        };
        things.push(Thing::from_the_corner(kind, at, size, Shadow::None));
    }
    for (place, paint, body, to) in [
        (0, Material::CarBlue, Body::Hatch, Direction::NorthWest),
        (1, Material::Chalk, Body::Van, Direction::SouthEast),
        (3, Material::Sage, Body::Hatch, Direction::NorthWest),
    ] {
        let y = PARKING + PARKING_PLACE / 2 + 1 + PARKING_PLACE * place;
        let at = of_the_court(plan, (28, y));
        things.push(Thing {
            kind: Kind::Car(Car { paint, body }, to),
            at,
            ground: ground_of(at, to, SIZE_OF_A_CAR),
            // It is in the picture of the car.
            shadow: Shadow::None,
        });
    }
    things
}

/// One for each square of a grid without an end, moved a little, where there is nothing else. The grid starts at the corner of the
/// office, so that the trees go with the street.
fn trees(plan: &StreetPlan, view: SeenPart, others: &[Thing]) -> Vec<Thing> {
    const STEP: i32 = 46;
    let (office, passage) = (plan.office(), plan.passage());
    // Only the squares that may be seen, or the ones of a very large office would take longer than a frame.
    let (left, right) = (view.left - REACH, view.right + REACH);
    let (top, bottom) = (view.top - REACH, view.bottom + REACH);
    let squares = |first: i32, last: i32| first.div_euclid(STEP) - 1..=last.div_euclid(STEP);
    let along_a = squares(top + left / 2 - office.a.1, bottom + right / 2 - office.a.1);
    let along_b = squares(top - right / 2 - office.b.1, bottom - left / 2 - office.b.1);
    let mut trees = Vec::new();
    for (i, j) in along_a.flat_map(|i| along_b.clone().map(move |j| (i, j))) {
        let turn = scatter(i * 3 + 1, j * 5 + 2);
        let at = (
            office.a.1 + i * STEP + turn % 19,
            office.b.1 + j * STEP + turn / 19 % 19,
        );
        let place = on_the_sidewalk(at);
        if !is_near(place, view) || place.1 < HORIZON + 13 {
            continue;
        }
        let Some(kinds) = trees_of(plan, at, turn) else {
            continue;
        };
        let room = StreetArea::around(at, 13, 13);
        let is_taken = |other: &Thing| other.ground.touches(&room);
        if passage.touches(&room) || others.iter().any(is_taken) {
            continue;
        }
        let wanted = kinds[usize::try_from(turn / 7).unwrap_or(0) % kinds.len()];
        // Close to the line only a low one stays below the sun.
        let is_low_enough = |kind: Tree| place.1 - kind.height() >= HIGHEST_PLACE;
        let kind = if is_low_enough(wanted) {
            wanted
        } else {
            Tree::Small
        };
        if is_low_enough(kind) {
            let shadow = Shadow::Round(kind.radius());
            trees.push(Thing::new(tree(kind, turn), at, (5, 5), shadow));
        }
    }
    trees
}

/// Which trees may be at that place, and `None` where there has to be none.
fn trees_of(plan: &StreetPlan, (a, b): (i32, i32), turn: i32) -> Option<&'static [Tree]> {
    /// From the path around the office.
    const FROM_THE_OFFICE: i32 = 54;
    let (block, from_b, from_a) = plan.block_of(a, b);
    let (x, y) = (from_b - SIDEWALK, from_a - SIDEWALK);
    if x < 14 || y < 14 {
        return None;
    }
    let (is_free, of_ten, kinds): (bool, i32, &[Tree]) = match block {
        Block::Buildings => (
            a < -FROM_THE_OFFICE || b < -FROM_THE_OFFICE,
            8,
            &[
                Tree::Round,
                Tree::Tall,
                Tree::Small,
                Tree::Pine,
                Tree::Yellow,
            ],
        ),
        Block::Park => (
            !is_path_of_the_park((x, y), 14) && !hides_the_fountain((x, y)) && y > 24,
            7,
            &[
                Tree::Round,
                Tree::Yellow,
                Tree::Tall,
                Tree::Round,
                Tree::Pink,
                Tree::Pine,
            ],
        ),
        Block::Court => (
            x > 24 && !hides_the_court((x, y)),
            6,
            &[Tree::Round, Tree::Tall, Tree::Small, Tree::Pink],
        ),
        Block::Garden => (
            (x - y).abs() > 26 && x > 30 && y > 30,
            5,
            &[Tree::Small, Tree::Round],
        ),
    };
    (is_free && turn % 10 < of_ten).then_some(kinds)
}

/// Who is right before it on the screen is closer by the same on both ways.
fn hides_the_fountain((x, y): (i32, i32)) -> bool {
    let (before_a, before_b) = (FOUNTAIN.0 - x, y - FOUNTAIN.1);
    (before_a - before_b).abs() < 44 && (0..140).contains(&(before_a + before_b))
}

/// Up to two trees deep before it on the screen.
fn hides_the_court((x, y): (i32, i32)) -> bool {
    [0, 20, 40]
        .into_iter()
        .any(|before| is_part_of_the_court((x - before, y + before), 14))
}

fn is_part_of_the_court((x, y): (i32, i32), more: i32) -> bool {
    let is_court = x < COURT.0 + COURT_SIZE.0 + more && y < COURT.1 + COURT_SIZE.1 + more;
    let is_parking =
        x < 70 + more && (PARKING - more..PARKING + 4 * PARKING_PLACE + more).contains(&y);
    is_court || is_parking
}

/// Each dog has another coat than the one that passed before.
pub(super) fn coat_of(number: usize) -> Material {
    COATS[number % COATS.len()]
}

/// From what is behind to what is in front. The ones of which nothing says who is first go by their distance.
pub(super) fn in_order(things: &[Thing]) -> Vec<Thing> {
    let count = things.len();
    let mut waits: Vec<usize> = things
        .iter()
        .map(|thing| {
            let is_before = |other: &&Thing| other.ground.is_behind(&thing.ground);
            things.iter().filter(is_before).count()
        })
        .collect();
    let distance = |thing: &Thing| {
        let StreetArea { a, b } = thing.ground;
        a.0 + a.1 + b.0 + b.1
    };
    let mut left: Vec<usize> = (0..count).collect();
    let mut ordered = Vec::with_capacity(count);
    while let Some(position) = (0..left.len()).min_by_key(|position| {
        let index = left[*position];
        (waits[index], distance(&things[index]))
    }) {
        let next = left.swap_remove(position);
        for index in &left {
            if things[next].ground.is_behind(&things[*index].ground) {
                waits[*index] = waits[*index].saturating_sub(1);
            }
        }
        ordered.push(things[next]);
    }
    ordered
}
