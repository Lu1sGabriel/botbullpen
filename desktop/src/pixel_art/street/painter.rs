//! What one street gives to the two lists of a frame: each picture with its place, its light and how much of it is seen.

use super::arrangement::{Thing, below_the_lamp, is_near, on_the_sidewalk};
use super::ground::KERB_HEIGHT;
use super::houses::LIT_STEPS;
use super::lights::{self, LightOfTheOffice};
use super::vehicles::{SIZE_OF_A_BICYCLE, SIZE_OF_A_CAR, SIZE_OF_THE_BUS};
use super::{Kind, PIECE, PersonOutside, Standing, StreetPicture, StreetPictures};
use crate::office_life::{
    BuildingOutline, Direction, HORIZON, SeenPart, Sky, StreetArea, StreetPlan,
};
use crate::pixel_art::composition::{PlacedPicture, light_on_people, whole_person};
use crate::pixel_art::picture::Picture;
use crate::pixel_art::sky_view::{MIST_WIDTH, SkyColors, TREE_LINE_WIDTH, TREE_LINES};

/// With less daylight than this the lights are on.
const LIGHTS_ON: f64 = 0.62;
pub(super) const FULL_LIGHT: [f32; 3] = [1.0; 3];

/// Which part of a length somebody has already gone, from 0 to 1, in only a few levels: each different light or opacity
/// needs a square of its own (`pixel_scene`), and who moves would need a new one in each frame.
fn part_in_levels(steps: i32, length: i32) -> f32 {
    const LEVELS: i32 = 8;
    #[expect(clippy::cast_precision_loss, reason = "both are small numbers")]
    let part = (steps.clamp(0, length) * LEVELS / length) as f32 / LEVELS as f32;
    part
}

/// Who goes away gets lost in the mist, a little before the line where the ground ends.
fn clearness(place: (i32, i32)) -> f32 {
    const FULL_FROM: i32 = 36;
    part_in_levels(place.1 - HORIZON, FULL_FROM)
}

pub(super) struct LightOfTheHour {
    colors: SkyColors,
    light: [f32; 3],
    /// Beside the lit part of the office, which gives some of its own.
    beside_the_office: [f32; 3],
    pub(super) are_lights_on: bool,
    /// How many of the windows of the neighbours are lit.
    pub(super) step_of_the_windows: u8,
}

impl LightOfTheHour {
    pub(super) fn of(sky: &Sky) -> Self {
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

    /// For something that is that far from the lit part of the office.
    fn at(&self, steps: i32) -> [f32; 3] {
        const REACH: i32 = 48;
        let part = part_in_levels(REACH - steps, REACH);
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
pub(super) struct StreetPainter<'a> {
    pub(super) plan: &'a StreetPlan,
    /// The one that is on the screen, also for the street of before.
    pub(super) office: StreetArea,
    pub(super) building: BuildingOutline,
    pub(super) view: SeenPart,
    pub(super) light: &'a LightOfTheHour,
    pub(super) presence: f32,
    pub(super) pictures: &'a mut StreetPictures,
}

/// Where each copy of something as wide as that starts, to fill the view.
fn copies(view: SeenPart, width: i32) -> impl Iterator<Item = i32> {
    (view.left.div_euclid(width)..=(view.right - 1).div_euclid(width))
        .map(move |column| column * width)
}

fn on_the_road(at: (i32, i32)) -> (i32, i32) {
    let (x, y) = on_the_sidewalk(at);
    (x, y + KERB_HEIGHT)
}

impl StreetPainter<'_> {
    pub(super) fn ground(&mut self, opacity: f32) {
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
    pub(super) fn lights_on_the_ground(&mut self, things: &[Standing]) {
        const TILE: usize = 16;
        let presence = self.presence;
        let view = self.view;
        let mut place = |kind, at, part: f32| {
            // A very large office has hundreds of them.
            if !is_near(at, view) {
                return;
            }
            self.pictures.behind_the_office.push(PlacedPicture {
                picture: Picture::Street(StreetPicture(kind)),
                at,
                light: FULL_LIGHT,
                opacity: presence * part,
            });
        };
        let BuildingOutline { right, front, .. } = self.building;
        let first = self.building.lit_part().a.0;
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
        for standing in things {
            let (Standing::Thing(thing) | Standing::Passer(thing)) = standing else {
                continue;
            };
            let is_passing = matches!(standing, Standing::Passer(_));
            let (to, (nose, _), apart) = match thing.kind {
                Kind::StreetLamp(to) => {
                    let below = on_the_sidewalk(below_the_lamp(thing.at, to));
                    // Close to the line it would light the sky.
                    if below.1 - lights::REACH_OF_A_POOL >= HORIZON {
                        place(Kind::PoolOfAStreetLamp, below, 1.0);
                    }
                    continue;
                }
                Kind::Car(_, to) if is_passing => (to, SIZE_OF_A_CAR, 7),
                Kind::Bus(to) => (to, SIZE_OF_THE_BUS, 8),
                Kind::Cyclist { to, .. } => (to, SIZE_OF_A_BICYCLE, 0),
                _ => continue,
            };
            let at = on_the_road(thing.at);
            place(Kind::Headlights { to, nose, apart }, at, clearness(at));
        }
    }

    pub(super) fn standing(&mut self, standing: &Standing) {
        match standing {
            Standing::Thing(thing) => self.thing(thing, false),
            Standing::Passer(thing) => self.thing(thing, true),
            Standing::Person(person) => self.person(person),
        }
    }

    fn is_before_the_office(&self, ground: StreetArea) -> bool {
        ground.a.0 >= self.office.a.1 || ground.b.0 >= self.office.b.1
    }

    fn light_on(&self, ground: StreetArea) -> [f32; 3] {
        if self.is_before_the_office(ground) {
            self.light
                .at(steps_between(ground, self.building.lit_part()))
        } else {
            self.light.light
        }
    }

    fn list_of(&mut self, ground: StreetArea) -> &mut Vec<PlacedPicture> {
        if self.is_before_the_office(ground) {
            &mut self.pictures.before_the_office
        } else {
            &mut self.pictures.behind_the_office
        }
    }

    /// As inside: the user looks for them, so they are never as dark as the night.
    fn person(&mut self, person: &PersonOutside) {
        let light = light_on_people(self.light_on(person.ground));
        let picture = PlacedPicture {
            picture: whole_person(&person.who),
            at: person.place,
            light,
            opacity: 1.0,
        };
        self.list_of(person.ground).push(picture);
    }

    fn thing(&mut self, thing: &Thing, is_passing: bool) {
        let light = self.light_on(thing.ground);
        let (_, from_b, from_a) = self.plan.block_of(thing.at.0, thing.at.1);
        let at = if from_a.min(from_b) < 0 {
            on_the_road(thing.at)
        } else {
            thing.place()
        };
        let opacity = if is_passing {
            self.presence * clearness(at)
        } else {
            self.presence
        };
        let (are_lights_on, lit_windows) =
            (self.light.are_lights_on, self.light.step_of_the_windows);
        let list = self.list_of(thing.ground);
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
            Kind::House(house) => Kind::LightsOfAHouse(house, lit_windows),
            Kind::StreetLamp(to) => Kind::LightOfAStreetLamp(to),
            // Who parked the car turned its lights off.
            Kind::Car(car, to) if is_passing => Kind::LightsOfACar(car, to),
            Kind::Bus(to) => Kind::LightsOfTheBus(to),
            Kind::Cyclist { number, to, frame } => Kind::LightOfACyclist { number, to, frame },
            _ => return,
        };
        if are_lights_on {
            place(own_light, FULL_LIGHT);
        }
    }
}
