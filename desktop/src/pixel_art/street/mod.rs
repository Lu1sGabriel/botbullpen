//! The street where the office stands: the ground, what is on it, the neighbours, and who passes.
//!
//! [`StreetComposer`] turns a [`StreetScene`] into two lists of pictures: what is behind the office and what is in front
//! of it. The places come from a [`StreetPlan`], so nothing here knows how large the office is.
//!
//! The ground is painted in square pieces, only the ones that are seen, each one with the shadows of what stands there.
//! Everything else is a picture of its own. What gives light has one more picture, which goes over it without the colors
//! of the hour.

mod animals;
mod arrangement;
mod furniture;
mod ground;
mod houses;
mod lights;
mod plants;
#[cfg(test)]
mod tests;
mod vehicles;
mod voxels;

use self::animals::{LENGTH_OF_THE_LEAD, SIZE_OF_THE_DOG};
use self::arrangement::{
    Shadow, Thing, below_the_lamp, coat_of, in_order, is_near, on_the_sidewalk, things_in,
};
use self::ground::{Ground, KERB_HEIGHT};
use self::houses::{House, LIT_STEPS};
use self::lights::LightOfTheOffice;
use self::plants::Tree;
use self::vehicles::{CARS, Car, SIZE_OF_A_BICYCLE, SIZE_OF_A_CAR, SIZE_OF_THE_BUS, ground_of};
pub(super) use self::vehicles::{HANDLEBAR, PEDALS, SEAT_OF_THE_BICYCLE, bicycle};
pub(super) use self::voxels::only_what_gives_light;
use super::canvas::{Canvas, PixelImage};
use super::composition::{Picture, PlacedPicture};
use super::palette::Material;
use super::people::{LOOKS_OF_NEIGHBOURS, cyclist, light_of_a_cyclist, neighbour};
use super::sky_view::{
    HIGHEST_OF_THE_STREET, MIST_WIDTH, SkyColors, TREE_LINE_WIDTH, TREE_LINES, mist, tree_line,
};
use crate::office_life::{
    BuildingOutline, Direction, HORIZON, Passer, PasserKind, Sky, Street, StreetArea, StreetPlan,
    StreetScene, ViewOfTheStreet,
};

/// The floor of the office is that high over the sidewalk.
pub const FOUNDATION_HEIGHT: i32 = 5;
/// Nothing of the street is over this.
const HIGHEST_PLACE: i32 = HORIZON - HIGHEST_OF_THE_STREET;
/// The side of a piece of the ground.
const PIECE: i32 = 256;
/// With less daylight than this the lights are on.
const LIGHTS_ON: f64 = 0.62;
const FULL_LIGHT: [f32; 3] = [1.0; 3];

/// One picture of the street, by what it shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StreetPicture(Kind);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    /// The columns and the rows are counted from the horizon, below the tile `(0, 0)`.
    Ground {
        building: BuildingOutline,
        column: i32,
        row: i32,
    },
    Mist(SkyColors),
    TreeLine {
        row: usize,
        colors: SkyColors,
    },
    PoolOfAStreetLamp,
    LightOfTheOffice(LightOfTheOffice),
    Headlights {
        to: Direction,
        nose: i32,
        apart: i32,
    },
    Tree {
        kind: Tree,
        number: i32,
    },
    Hedge {
        long: i32,
        is_along_a: bool,
        flowers: Option<Material>,
    },
    Pot,
    Steps {
        wide: i32,
    },
    StreetLamp(Direction),
    LightOfAStreetLamp(Direction),
    Bench(Direction),
    Bin,
    Hydrant,
    BusStop(Direction),
    Fence {
        long: i32,
        is_along_a: bool,
    },
    Goal(Direction),
    Fountain,
    House(House),
    LightsOfAHouse(House, u8),
    Car(Car, Direction),
    LightsOfACar(Car, Direction),
    Bus(Direction),
    LightsOfTheBus(Direction),
    Cyclist {
        number: usize,
        to: Direction,
        frame: u8,
    },
    LightOfACyclist {
        number: usize,
        to: Direction,
        frame: u8,
    },
    Neighbour {
        number: usize,
        to: Direction,
        frame: u8,
    },
    Dog {
        coat: Material,
        to: Direction,
        frame: u8,
    },
    Cat {
        frame: u8,
    },
}

impl StreetPicture {
    #[must_use]
    pub fn paint(self) -> PixelImage {
        let canvas = match self.0 {
            Kind::Ground {
                building,
                column,
                row,
            } => return piece_of_the_ground(building, column, row),
            Kind::Mist(colors) => return mist(colors),
            Kind::TreeLine { row, colors } => return tree_line(row, colors),
            Kind::PoolOfAStreetLamp => return lights::pool_of_a_street_lamp(),
            Kind::LightOfTheOffice(part) => part.paint(),
            Kind::Headlights { to, nose, apart } => lights::headlights(to, nose, apart),
            Kind::Tree { kind, number } => plants::tree(kind, number),
            Kind::Hedge {
                long,
                is_along_a,
                flowers,
            } => plants::hedge(long, is_along_a, flowers),
            Kind::Pot => plants::pot(),
            Kind::Steps { wide } => furniture::steps(wide, FOUNDATION_HEIGHT),
            Kind::StreetLamp(to) => furniture::street_lamp(to),
            Kind::LightOfAStreetLamp(to) => furniture::light_of_the_street_lamp(to),
            Kind::Bench(to) => furniture::bench(to),
            Kind::Bin => furniture::bin(),
            Kind::Hydrant => furniture::hydrant(),
            Kind::BusStop(to) => furniture::bus_stop(to),
            Kind::Fence { long, is_along_a } => furniture::fence(long, is_along_a),
            Kind::Goal(to) => furniture::goal(to),
            Kind::Fountain => furniture::fountain(),
            Kind::House(house) => house.paint(),
            Kind::LightsOfAHouse(house, step) => house.paint_lights(step),
            Kind::Car(car, to) => with_shadow(vehicles::car(car, to), to, SIZE_OF_A_CAR),
            Kind::LightsOfACar(car, to) => vehicles::lights_of_a_car(car, to),
            Kind::Bus(to) => with_shadow(vehicles::bus(to), to, SIZE_OF_THE_BUS),
            Kind::LightsOfTheBus(to) => vehicles::lights_of_the_bus(to),
            Kind::Cyclist { number, to, frame } => {
                let (long, wide) = SIZE_OF_A_BICYCLE;
                with_shadow(cyclist(number, to, frame), to, (long, wide - 3))
            }
            Kind::LightOfACyclist { number, to, frame } => light_of_a_cyclist(number, to, frame),
            Kind::Neighbour { number, to, frame } => neighbour(number, to, frame),
            Kind::Dog { coat, to, frame } => {
                with_shadow(animals::dog_on_a_lead(coat, to, frame), to, SIZE_OF_THE_DOG)
            }
            Kind::Cat { frame } => animals::cat(frame),
        };
        canvas.trimmed().into_image()
    }

    /// The same for all the frames of somebody who moves. While one of them is on the screen the other ones are worth
    /// their memory, and nothing else of the street is: it is painted again when it comes back.
    #[must_use]
    pub fn in_any_frame(self) -> Self {
        let mut kind = self.0;
        if let Kind::Cyclist { frame, .. }
        | Kind::LightOfACyclist { frame, .. }
        | Kind::Neighbour { frame, .. }
        | Kind::Dog { frame, .. }
        | Kind::Cat { frame } = &mut kind
        {
            *frame = 0;
        }
        Self(kind)
    }

    #[cfg(test)]
    #[must_use]
    pub fn is_ground(self) -> bool {
        matches!(self.0, Kind::Ground { .. })
    }

    /// Whether it is on the ground, and nothing can be behind it.
    #[cfg(test)]
    fn is_flat(self) -> bool {
        matches!(
            self.0,
            Kind::Ground { .. }
                | Kind::Mist(_)
                | Kind::TreeLine { .. }
                | Kind::PoolOfAStreetLamp
                | Kind::LightOfTheOffice(_)
                | Kind::Headlights { .. }
        )
    }
}

/// The light comes from the left, so a shadow goes to the right of what stands on the ground.
fn is_in_the_shadow(ground: StreetArea, reach: i32, a: i32, b: i32) -> bool {
    (0..=reach).any(|out| {
        (ground.a.0..ground.a.1).contains(&(a - out))
            && (ground.b.0..ground.b.1).contains(&(b - out / 3))
    })
}

/// For what moves: its shadow goes with it, where the picture is still empty.
fn with_shadow(mut canvas: Canvas, to: Direction, size: (i32, i32)) -> Canvas {
    const REACH: i32 = 6;
    let ground = ground_of((0, 0), to, size);
    for (x, y) in canvas.positions() {
        if canvas.get(x, y).is_none() {
            let (a, b) = step_at(x, y);
            if is_in_the_shadow(ground, REACH, a, b) {
                canvas.set(x, y, Material::Shadow.shade());
            }
        }
    }
    canvas
}

/// The step whose upper side is on that pixel, for the ground that has its step `(0, 0)` there.
fn step_at(x: i32, y: i32) -> (i32, i32) {
    (y + (x + 1).div_euclid(2), y + (-x).div_euclid(2))
}

fn piece_of_the_ground(building: BuildingOutline, column: i32, row: i32) -> PixelImage {
    let plan = StreetPlan::around(building);
    let ground = Ground::of(&plan);
    let (left, top) = (column * PIECE, HORIZON + row * PIECE);
    let view = ViewOfTheStreet {
        left,
        top,
        right: left + PIECE,
        bottom: top + PIECE,
    };
    let shadows = shadows_in(view, building, &things_in(&plan, building, view));
    let [shadow_red, shadow_green, shadow_blue, opacity] = Material::Shadow.shade().rgba();
    let mix = |own: u8, shadow: u8| {
        let (whole, part) = (u16::from(u8::MAX), u16::from(opacity));
        let mixed = (u16::from(own) * (whole - part) + u16::from(shadow) * part) / whole;
        u8::try_from(mixed).unwrap_or(own)
    };
    let mut rgba = Vec::with_capacity(shadows.len() * 4);
    let places = (top..view.bottom).flat_map(|y| (left..view.right).map(move |x| (x, y)));
    for ((x, y), is_dark) in places.zip(shadows) {
        // The road is below every pixel.
        let ink = ground
            .ink_at(x, y - FOUNDATION_HEIGHT)
            .unwrap_or(Material::Asphalt.base());
        let [red, green, blue, _] = ink.rgba();
        rgba.extend(if is_dark {
            [
                mix(red, shadow_red),
                mix(green, shadow_green),
                mix(blue, shadow_blue),
                u8::MAX,
            ]
        } else {
            [red, green, blue, u8::MAX]
        });
    }
    PixelImage {
        width: PIECE.unsigned_abs(),
        height: PIECE.unsigned_abs(),
        anchor: (-left, -top),
        rgba,
    }
}

/// Which pixels are in a shadow, row by row.
struct ShadowMap {
    view: ViewOfTheStreet,
    is_dark: Vec<bool>,
}

impl ShadowMap {
    /// Where two shadows meet it is not darker.
    fn darken(&mut self, area: StreetArea, is_shadow: impl Fn(i32, i32) -> bool) {
        let ViewOfTheStreet {
            left,
            top,
            right,
            bottom,
        } = self.view;
        for (a, b) in (area.a.0..area.a.1).flat_map(|a| (area.b.0..area.b.1).map(move |b| (a, b))) {
            // Every pixel shows one of these steps, and the other half of them has the same places.
            if (a + b) % 2 != 0 || !is_shadow(a, b) {
                continue;
            }
            let (x, y) = on_the_sidewalk((a, b));
            for x in [x - 1, x] {
                if (left..right).contains(&x) && (top..bottom).contains(&y) {
                    let index = (y - top) * (right - left) + x - left;
                    if let Ok(index) = usize::try_from(index) {
                        self.is_dark[index] = true;
                    }
                }
            }
        }
    }
}

fn shadows_in(view: ViewOfTheStreet, building: BuildingOutline, things: &[Thing]) -> Vec<bool> {
    let area = (view.right - view.left) * (view.bottom - view.top);
    let mut map = ShadowMap {
        view,
        is_dark: vec![false; usize::try_from(area).unwrap_or(0)],
    };
    let of_a_box = |ground: StreetArea, reach: i32| StreetArea {
        a: (ground.a.0, ground.a.1 + reach),
        b: (ground.b.0, ground.b.1 + reach / 3 + 1),
    };
    for thing in things {
        let ground = thing.ground;
        match thing.shadow {
            Shadow::None => {}
            Shadow::Box(reach) => map.darken(of_a_box(ground, reach), |a, b| {
                is_in_the_shadow(ground, reach, a, b)
            }),
            Shadow::Round(radius) => {
                let middle = (thing.at.0 + radius / 2, thing.at.1 + radius / 6);
                map.darken(StreetArea::around(middle, radius, radius), |a, b| {
                    (a - middle.0).pow(2) + (b - middle.1).pow(2) <= radius.pow(2)
                });
            }
        }
    }
    // At the right side the building ends with the corridor. After it the yard is open to the sun.
    let side = StreetArea {
        a: (building.right - 1, building.right),
        b: (0, building.entrance.1),
    };
    map.darken(of_a_box(side, 7), |a, b| {
        a >= building.right && is_in_the_shadow(side, 7, a, b)
    });
    map.is_dark
}

/// From what is behind to what is in front. The positions are from the center of the tile `(0, 0)` of the office.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct StreetPictures {
    pub behind_the_office: Vec<PlacedPicture>,
    pub before_the_office: Vec<PlacedPicture>,
}

/// It remembers what stands around each building that is shown, because finding it out takes longer than all the rest
/// of a frame.
#[derive(Debug, Default)]
pub struct StreetComposer {
    known: Vec<Known>,
}

#[derive(Debug)]
struct Known {
    building: BuildingOutline,
    view: ViewOfTheStreet,
    plan: StreetPlan,
    /// In order.
    things: Vec<Thing>,
}

impl StreetComposer {
    pub fn pictures(
        &mut self,
        scene: &StreetScene,
        sky: &Sky,
        view: ViewOfTheStreet,
    ) -> StreetPictures {
        let light = LightOfTheHour::of(sky);
        let streets = || scene.before.iter().chain([&scene.now]);
        self.known.retain(|known| {
            known.view == view && streets().any(|street| street.building == known.building)
        });
        let mut pictures = StreetPictures::default();
        for street in streets() {
            // The ground of before stays whole under the new one, or the sky would be seen through both.
            let is_ground_whole = scene.before.as_ref() == Some(street);
            let known = self.known(street.building, view);
            let things = with_who_passes(known, street, scene.slow_frame);
            let mut scene = StreetPainter {
                plan: &known.plan,
                building: street.building,
                view,
                light: &light,
                presence: street.presence,
                pictures: &mut pictures,
            };
            scene.ground(if is_ground_whole {
                1.0
            } else {
                street.presence
            });
            if light.are_lights_on {
                scene.lights_on_the_ground(&things);
            }
            for standing in &things {
                scene.thing(standing);
            }
        }
        pictures
    }

    fn known(&mut self, building: BuildingOutline, view: ViewOfTheStreet) -> &Known {
        let position = self
            .known
            .iter()
            .position(|known| known.building == building)
            .unwrap_or_else(|| {
                let plan = StreetPlan::around(building);
                let things = in_order(&things_in(&plan, building, view));
                self.known.push(Known {
                    building,
                    view,
                    plan,
                    things,
                });
                self.known.len() - 1
            });
        &self.known[position]
    }
}

/// A thing, and whether it moves.
struct Standing {
    thing: Thing,
    is_passing: bool,
}

/// Everything that stands and who passes, in order.
fn with_who_passes(known: &Known, street: &Street, slow_frame: u8) -> Vec<Standing> {
    let mut things: Vec<Standing> = known
        .things
        .iter()
        .map(|thing| {
            let mut thing = *thing;
            if let Kind::Cat { frame } = &mut thing.kind {
                *frame = slow_frame;
            }
            Standing {
                thing,
                is_passing: false,
            }
        })
        .collect();
    for passer in street.passers.iter().flat_map(things_of_a_passer) {
        let place = passer.place();
        if is_near(place, known.view) && place.1 > HORIZON {
            let standing = Standing {
                thing: passer,
                is_passing: true,
            };
            things = put_in_order(things, standing);
        }
    }
    things
}

/// Before the new one goes everything that is behind it, and all that has to be before one of these. The rest follows.
/// Both parts keep their order, so nothing else has to be compared again.
fn put_in_order(things: Vec<Standing>, new: Standing) -> Vec<Standing> {
    let mut behind = vec![new];
    let mut rest = Vec::with_capacity(things.len() + 1);
    for standing in things.into_iter().rev() {
        let ground = standing.thing.ground;
        if behind
            .iter()
            .any(|other| ground.is_behind(&other.thing.ground))
        {
            behind.push(standing);
        } else {
            rest.push(standing);
        }
    }
    // Both are from the front to the back, but the new one is the last of what is behind.
    let new = behind.remove(0);
    behind.reverse();
    behind.push(new);
    behind.extend(rest.into_iter().rev());
    behind
}

/// Who walks with a dog is two things: the dog goes before.
fn things_of_a_passer(passer: &Passer) -> Vec<Thing> {
    let Passer {
        kind,
        heading: to,
        at,
        frame,
    } = *passer;
    let thing = |kind, at, size| Thing {
        kind,
        at,
        ground: ground_of(at, to, size),
        shadow: Shadow::None,
    };
    let walker = |number: usize| {
        let number = number % LOOKS_OF_NEIGHBOURS;
        thing(Kind::Neighbour { number, to, frame }, at, (6, 5))
    };
    match kind {
        PasserKind::Car(number) => {
            let car = CARS[number % CARS.len()];
            vec![thing(Kind::Car(car, to), at, SIZE_OF_A_CAR)]
        }
        PasserKind::Bus => vec![thing(Kind::Bus(to), at, SIZE_OF_THE_BUS)],
        PasserKind::Cyclist(number) => {
            let number = number % LOOKS_OF_NEIGHBOURS;
            let kind = Kind::Cyclist { number, to, frame };
            vec![thing(kind, at, SIZE_OF_A_BICYCLE)]
        }
        PasserKind::Walker(number) => vec![walker(number)],
        PasserKind::WalkerWithADog(number) => {
            let ahead = match to {
                Direction::SouthEast => (at.0 + LENGTH_OF_THE_LEAD, at.1),
                Direction::NorthWest => (at.0 - LENGTH_OF_THE_LEAD, at.1),
                Direction::SouthWest => (at.0, at.1 + LENGTH_OF_THE_LEAD),
                Direction::NorthEast => (at.0, at.1 - LENGTH_OF_THE_LEAD),
            };
            let coat = coat_of(number);
            let dog = Kind::Dog { coat, to, frame };
            vec![walker(number), thing(dog, ahead, SIZE_OF_THE_DOG)]
        }
    }
}

/// Who goes away gets lost in the mist, a little before the line where the ground ends.
fn clearness(place: (i32, i32)) -> f32 {
    const FULL_FROM: i32 = 36;
    #[expect(clippy::cast_precision_loss, reason = "both are small numbers")]
    let part = (place.1 - HORIZON) as f32 / FULL_FROM as f32;
    part.clamp(0.0, 1.0)
}

struct LightOfTheHour {
    colors: SkyColors,
    light: [f32; 3],
    /// Beside the open sides of the office, which give some of theirs.
    beside_the_office: [f32; 3],
    are_lights_on: bool,
    /// How many of the windows of the neighbours are lit.
    step_of_the_windows: u8,
}

impl LightOfTheHour {
    fn of(sky: &Sky) -> Self {
        const FROM_THE_OFFICE: [f32; 3] = [0.62, 0.56, 0.68];
        let colors = SkyColors::of(sky);
        let light = colors.light_outside();
        let daylight = sky.daylight();
        let are_lights_on = daylight < LIGHTS_ON;
        let beside_the_office = if are_lights_on {
            [0, 1, 2].map(|part| f32::max(light[part], FROM_THE_OFFICE[part]))
        } else {
            light
        };
        let part = (1.0 - daylight / LIGHTS_ON).max(0.0);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "from 0 to the number of the steps"
        )]
        let step_of_the_windows = (part * f64::from(LIT_STEPS)).ceil() as u8;
        Self {
            colors,
            light,
            beside_the_office,
            are_lights_on,
            step_of_the_windows,
        }
    }

    /// For something that is that far from an open side of the office.
    fn at(&self, steps: i32) -> [f32; 3] {
        const REACH: i32 = 48;
        #[expect(clippy::cast_precision_loss, reason = "both are small numbers")]
        let part = (REACH - steps).max(0) as f32 / REACH as f32;
        [0, 1, 2].map(|color| {
            let (outside, beside) = (self.light[color], self.beside_the_office[color]);
            outside + (beside - outside) * part
        })
    }
}

/// How far one is from the other, on the side on which they are farther.
fn steps_between(one: StreetArea, other: StreetArea) -> i32 {
    [
        one.a.0 - other.a.1,
        other.a.0 - one.a.1,
        one.b.0 - other.b.1,
        other.b.0 - one.b.1,
    ]
    .into_iter()
    .fold(0, i32::max)
}

/// Puts the pictures of one street in the two lists.
struct StreetPainter<'a> {
    plan: &'a StreetPlan,
    building: BuildingOutline,
    view: ViewOfTheStreet,
    light: &'a LightOfTheHour,
    presence: f32,
    pictures: &'a mut StreetPictures,
}

/// Where each copy of something as wide as that starts, to fill the view.
fn copies(view: ViewOfTheStreet, width: i32) -> impl Iterator<Item = i32> {
    (view.left.div_euclid(width)..=(view.right - 1).div_euclid(width))
        .map(move |column| column * width)
}

fn on_the_road(at: (i32, i32)) -> (i32, i32) {
    let (x, y) = on_the_sidewalk(at);
    (x, y + KERB_HEIGHT)
}

impl StreetPainter<'_> {
    fn ground(&mut self, opacity: f32) {
        let (view, building, light) = (self.view, self.building, self.light);
        let mut place = |kind, at, light| {
            self.pictures.behind_the_office.push(PlacedPicture {
                picture: Picture::Street(StreetPicture(kind)),
                at,
                light,
                opacity,
            });
        };
        let row_of = |y: i32| (y - HORIZON).div_euclid(PIECE);
        for row in row_of(view.top).max(0)..=row_of(view.bottom - 1) {
            for left in copies(view, PIECE) {
                let column = left / PIECE;
                let kind = Kind::Ground {
                    building,
                    column,
                    row,
                };
                place(kind, (0, 0), light.light);
            }
        }
        let colors = light.colors;
        for left in copies(view, MIST_WIDTH.cast_signed()) {
            place(Kind::Mist(colors), (left, HORIZON), FULL_LIGHT);
        }
        for row in 0..TREE_LINES {
            for left in copies(view, TREE_LINE_WIDTH.cast_signed()) {
                let kind = Kind::TreeLine { row, colors };
                place(kind, (left, HORIZON + 5), FULL_LIGHT);
            }
        }
    }

    /// What the lights of the night paint on it.
    fn lights_on_the_ground(&mut self, things: &[Standing]) {
        const TILE: usize = 16;
        let presence = self.presence;
        let mut place = |kind, at, part: f32| {
            self.pictures.behind_the_office.push(PlacedPicture {
                picture: Picture::Street(StreetPicture(kind)),
                at,
                light: FULL_LIGHT,
                opacity: presence * part,
            });
        };
        let BuildingOutline { right, front, .. } = self.building;
        let first = self.plan.office().a.0;
        let (left_side, right_side) = (Direction::SouthWest, Direction::SouthEast);
        let along_a = (first..right).step_by(TILE).map(|a| (a, front));
        let along_b = (first..front).step_by(TILE).map(|b| (right, b));
        for (part, at) in along_a
            .map(|at| (LightOfTheOffice::Side(left_side), at))
            .chain(along_b.map(|at| (LightOfTheOffice::Side(right_side), at)))
            .chain([
                (LightOfTheOffice::End(left_side), (first, front)),
                (LightOfTheOffice::End(right_side), (right, first)),
                (LightOfTheOffice::Corner, (right, front)),
            ])
        {
            place(Kind::LightOfTheOffice(part), on_the_sidewalk(at), 1.0);
        }
        for Standing { thing, is_passing } in things {
            let (to, (nose, _), apart) = match thing.kind {
                Kind::StreetLamp(to) => {
                    let below = on_the_sidewalk(below_the_lamp(thing.at, to));
                    // Close to the line it would light the sky.
                    if below.1 - lights::REACH_OF_A_POOL >= HORIZON {
                        place(Kind::PoolOfAStreetLamp, below, 1.0);
                    }
                    continue;
                }
                Kind::Car(_, to) if *is_passing => (to, SIZE_OF_A_CAR, 7),
                Kind::Bus(to) => (to, SIZE_OF_THE_BUS, 8),
                Kind::Cyclist { to, .. } => (to, SIZE_OF_A_BICYCLE, 0),
                _ => continue,
            };
            let at = on_the_road(thing.at);
            place(Kind::Headlights { to, nose, apart }, at, clearness(at));
        }
    }

    fn thing(&mut self, Standing { thing, is_passing }: &Standing) {
        let BuildingOutline { right, front, .. } = self.building;
        let ground = thing.ground;
        let is_before_the_office = ground.a.0 >= right || ground.b.0 >= front;
        let light = if is_before_the_office {
            self.light.at(steps_between(ground, self.plan.office()))
        } else {
            self.light.light
        };
        let (_, from_b, from_a) = self.plan.block_of(thing.at.0, thing.at.1);
        let at = if from_a.min(from_b) < 0 {
            on_the_road(thing.at)
        } else {
            thing.place()
        };
        let list = if is_before_the_office {
            &mut self.pictures.before_the_office
        } else {
            &mut self.pictures.behind_the_office
        };
        let opacity = if *is_passing {
            self.presence * clearness(at)
        } else {
            self.presence
        };
        let mut place = |kind, light| {
            list.push(PlacedPicture {
                picture: Picture::Street(StreetPicture(kind)),
                at,
                light,
                opacity,
            });
        };
        place(thing.kind, light);
        let own_light = match thing.kind {
            Kind::House(house) => Kind::LightsOfAHouse(house, self.light.step_of_the_windows),
            Kind::StreetLamp(to) => Kind::LightOfAStreetLamp(to),
            // Who parked the car turned its lights off.
            Kind::Car(car, to) if *is_passing => Kind::LightsOfACar(car, to),
            Kind::Bus(to) => Kind::LightsOfTheBus(to),
            Kind::Cyclist { number, to, frame } => Kind::LightOfACyclist { number, to, frame },
            _ => return,
        };
        if self.light.are_lights_on {
            place(own_light, FULL_LIGHT);
        }
    }
}
