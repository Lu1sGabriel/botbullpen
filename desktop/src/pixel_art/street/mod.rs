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
mod painter;
mod plants;
mod shadows;
#[cfg(test)]
mod tests;
mod vehicles;
mod voxels;

use self::animals::{LENGTH_OF_THE_LEAD, SIZE_OF_THE_DOG};
pub use self::arrangement::place_of_somebody;
use self::arrangement::{Shadow, Thing, coat_of, in_order, is_near, things_in};
use self::furniture::DEPTH_OF_THE_STEPS;
use self::ground::Ground;
use self::houses::House;
use self::lights::LightOfTheOffice;
use self::painter::{LightOfTheHour, StreetPainter};
use self::plants::Tree;
use self::shadows::{shadows_in, with_shadow};
use self::vehicles::{CARS, Car, SIZE_OF_A_BICYCLE, SIZE_OF_A_CAR, SIZE_OF_THE_BUS, ground_of};
pub(super) use self::vehicles::{
    HANDLEBAR, PEDALS, SEAT_OF_THE_BICYCLE, bicycle, bicycle_with_its_shadow,
};
pub(super) use self::voxels::only_what_gives_light;
use super::canvas::PixelImage;
use super::composition::PlacedPicture;
use super::palette::Material;
use super::people::{LOOKS_OF_NEIGHBOURS, cyclist, light_of_a_cyclist, neighbour};
use super::shell::FOUNDATION_HEIGHT;
use super::sky_view::{HIGHEST_OF_THE_STREET, SkyColors, mist, tree_line};
use crate::office_life::{
    BuildingOutline, Character, Direction, HORIZON, Passer, PasserKind, SeenPart, Sky, Street,
    StreetArea, StreetPlan, StreetScene, steps_of,
};
use crate::office_style::OfficeStyle;

/// Nothing of the street is over this.
const HIGHEST_PLACE: i32 = HORIZON - HIGHEST_OF_THE_STREET;
/// The side of a piece of the ground.
const PIECE: i32 = 256;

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
    pub fn paint(self, style: OfficeStyle) -> PixelImage {
        let canvas = match self.0 {
            Kind::Ground {
                building,
                column,
                row,
            } => return piece_of_the_ground(building, column, row),
            Kind::Mist(colors) => return mist(colors),
            Kind::TreeLine { row, colors } => return tree_line(row, colors),
            Kind::PoolOfAStreetLamp => return lights::pool_of_a_street_lamp(),
            Kind::LightOfTheOffice(part) => part.paint(style),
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
            Kind::Cyclist { number, to, frame } => cyclist(number, to, frame),
            Kind::LightOfACyclist { number, to, frame } => light_of_a_cyclist(number, to, frame),
            Kind::Neighbour { number, to, frame } => neighbour(number, to, frame),
            Kind::Dog { coat, to, frame } => {
                with_shadow(animals::dog_on_a_lead(coat, to, frame), to, SIZE_OF_THE_DOG)
            }
            Kind::Cat { frame } => animals::cat(frame),
        };
        canvas.into_image()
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

    /// Whether somebody of the street is in it, on foot or on a bicycle.
    pub(super) fn has_somebody(self) -> bool {
        matches!(
            self.0,
            Kind::Neighbour { .. } | Kind::Cyclist { .. } | Kind::LightOfACyclist { .. }
        )
    }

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

fn piece_of_the_ground(building: BuildingOutline, column: i32, row: i32) -> PixelImage {
    let plan = StreetPlan::around(building);
    let ground = Ground::of(&plan);
    let (left, top) = (column * PIECE, HORIZON + row * PIECE);
    let view = SeenPart {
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
        enlarged: 1,
    }
}

/// From what is behind to what is in front. The positions are from the center of the tile `(0, 0)` of the office.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct StreetPictures {
    pub behind_the_office: Vec<PlacedPicture>,
    pub before_the_office: Vec<PlacedPicture>,
}

/// It remembers what stands around each building that is shown, because finding it out and putting it in order takes longer
/// than all the rest of a frame.
#[derive(Debug, Default)]
pub struct StreetComposer {
    known: Vec<Known>,
}

/// How far the user scrolls before it is found out again. The whole street of a very large office has thousands of trees,
/// and to put them in order would stop the window.
const STEP_OF_WHAT_IS_KNOWN: i32 = 256;

#[derive(Debug)]
struct Known {
    building: BuildingOutline,
    plan: StreetPlan,
    /// A little larger than the one of the window.
    view: SeenPart,
    /// Everything that stands in that view, in order.
    things: Vec<Thing>,
}

impl StreetComposer {
    /// Of the people of the office, the ones who are outside are here, between what stands on the street.
    pub fn pictures(
        &mut self,
        scene: &StreetScene,
        sky: &Sky,
        people: &[Character],
        view: SeenPart,
    ) -> StreetPictures {
        let light = LightOfTheHour::of(sky);
        let streets = || scene.before.iter().chain([&scene.now]);
        self.known
            .retain(|known| streets().any(|street| street.building == known.building));
        // The office on the screen is always the one of now.
        let office = self.known(scene.now.building, view).plan.office();
        let mut pictures = StreetPictures::default();
        for street in streets() {
            // The ground of before stays whole under the new one, or the sky would be seen through both.
            let is_ground_whole = scene.before.as_ref() == Some(street);
            let known = self.known(street.building, view);
            let mut things = with_who_passes(known, street, view, scene.slow_frame);
            // Who comes or leaves does it at the door of now.
            if street == &scene.now {
                things = with_the_people(things, people, street.building, view);
            }
            let mut scene = StreetPainter {
                plan: &known.plan,
                office,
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
            // Where a new room is, what stood there before is gone at once.
            let is_outside = |standing: &&Standing| !standing.ground().touches(&office);
            for standing in things.iter().filter(is_outside) {
                scene.standing(standing);
            }
        }
        pictures
    }

    fn known(&mut self, building: BuildingOutline, view: SeenPart) -> &Known {
        let view = view.in_steps_of(STEP_OF_WHAT_IS_KNOWN);
        let position = self
            .known
            .iter()
            .position(|known| known.building == building && known.view == view)
            .unwrap_or_else(|| {
                self.known.retain(|known| known.building != building);
                let plan = StreetPlan::around(building);
                let things = in_order(&things_in(&plan, building, view));
                self.known.push(Known {
                    building,
                    plan,
                    view,
                    things,
                });
                self.known.len() - 1
            });
        &self.known[position]
    }
}

enum Standing {
    /// What never moves.
    Thing(Thing),
    Passer(Thing),
    Person(PersonOutside),
}

impl Standing {
    fn ground(&self) -> StreetArea {
        match self {
            Self::Thing(thing) | Self::Passer(thing) => thing.ground,
            Self::Person(person) => person.ground,
        }
    }
}

/// Somebody of the office who comes to work or leaves.
struct PersonOutside {
    who: Character,
    place: (i32, i32),
    ground: StreetArea,
}

impl PersonOutside {
    fn of(who: &Character, building: BuildingOutline) -> Self {
        const HALF: i32 = 4;
        let (a, b) = steps_of(who.at);
        // On the steps they are over them, and so closer.
        let after_the_steps = building.right + DEPTH_OF_THE_STEPS;
        let is_before_the_door = b >= 0;
        let a = if is_before_the_door {
            a.max(after_the_steps + HALF)
        } else {
            a
        };
        Self {
            who: *who,
            place: place_of_somebody(who.at, building),
            ground: StreetArea::around((a, b), HALF, HALF),
        }
    }
}

fn with_the_people(
    things: Vec<Standing>,
    people: &[Character],
    building: BuildingOutline,
    view: SeenPart,
) -> Vec<Standing> {
    people
        .iter()
        .filter(|who| building.is_outside(who.at))
        .map(|who| PersonOutside::of(who, building))
        .filter(|person| is_near(person.place, view))
        .fold(things, |things, person| {
            put_in_order(things, Standing::Person(person))
        })
}

/// Everything that stands and who passes, in order.
fn with_who_passes(
    known: &Known,
    street: &Street,
    view: SeenPart,
    slow_frame: u8,
) -> Vec<Standing> {
    let mut things: Vec<Standing> = known
        .things
        .iter()
        .filter(|thing| is_near(thing.place(), view))
        .map(|thing| {
            let mut thing = *thing;
            if let Kind::Cat { frame } = &mut thing.kind {
                *frame = slow_frame;
            }
            Standing::Thing(thing)
        })
        .collect();
    for passer in street.passers.iter().flat_map(things_of_a_passer) {
        let place = passer.place();
        if is_near(place, view) && place.1 > HORIZON {
            things = put_in_order(things, Standing::Passer(passer));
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
        let ground = standing.ground();
        if behind.iter().any(|other| ground.is_behind(&other.ground())) {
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

/// Who walks with a dog is two things: the dog goes before. Whoever has one is not who walked alone right before.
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
            let owner = walker(number + LOOKS_OF_NEIGHBOURS / 2);
            vec![owner, thing(dog, ahead, SIZE_OF_THE_DOG)]
        }
    }
}
