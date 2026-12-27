//! The furniture and who is there. Somebody on a chair is one thing with it, or in two parts around a table.

use super::super::drawing_order::{Footprint, Lighting, Standing, TILE};
use super::super::picture::{PartOfThePerson, Picture};
use super::low_walls::{entrance, front_of_the_room, padlocks_and_boxes};
use super::{Composer, is_flat_on_a_wall, pictures_of, place_on_the_screen, rounded, thing_of};
use crate::office_life::{
    Character, Direction, GridPoint, Object, ObjectKind, Pose, Scene, Screen, building_outline,
};
use crate::office_style::OfficeStyle;

impl Composer<'_> {
    pub(super) fn what_stands(&self) -> Vec<Standing> {
        let scene = self.scene;
        let mut things: Vec<Standing> = Vec::new();
        for room in &scene.rooms {
            things.extend(front_of_the_room(room));
        }
        things.push(entrance(scene));
        things.extend(padlocks_and_boxes(scene));
        things.retain(|thing| self.seen.may_have(thing.at));
        things.extend(self.furniture());
        // Each of them is looked for between all the objects, so first the ones who are seen. Who is outside is drawn with
        // what stands on the street.
        let building = building_outline(scene);
        let seen_people = scene.characters.iter().filter(|who| {
            !building.is_outside(who.at) && self.seen.may_have(place_on_the_screen(who.at))
        });
        for who in seen_people {
            things.extend(legs_below_a_table(scene, self.style, who));
            // The others are on their chairs.
            if !has_a_chair(scene, who) {
                things.push(who_is_on_foot(who));
            }
        }
        things
    }

    fn furniture(&self) -> impl Iterator<Item = Standing> {
        let scene = self.scene;
        let is_dark = scene.sky.is_dark;
        // Before anything else: a large office has thousands of them, and only some are seen.
        let seen = scene
            .objects
            .iter()
            .filter(|object| self.seen.may_have(place_on_the_screen(object.tile.into())));
        seen.filter_map(move |object| {
            let pictures = match object.kind {
                // It is with the desk.
                ObjectKind::Computer(_) | ObjectKind::Laptop(_) => return None,
                kind if is_flat_on_a_wall(kind) => return None,
                ObjectKind::Desk | ObjectKind::ExecutiveDesk => {
                    desk_with_the_computer(scene, object)
                }
                kind if is_a_chair(kind) => {
                    let who = scene
                        .characters
                        .iter()
                        .find(|character| is_on_the_chair(character, object));
                    match who {
                        Some(who) => {
                            let is_lit = is_dark && who.pose == Pose::Typing;
                            let light = Picture::ScreenLightOnPerson {
                                role: who.role,
                                facing: who.facing,
                                frame: who.frame,
                            };
                            let person = |part| person(who, part);
                            if table_of(scene, who).is_some() {
                                Standing::chair_after_a_table(kind, person)
                            } else {
                                Standing::chair_with(kind, person, is_lit.then_some(light))
                            }
                        }
                        None => pictures_of(thing_of(object)),
                    }
                }
                // Nothing of them is before who sits there.
                ObjectKind::Sofa { .. } | ObjectKind::SoftSeat(_) => {
                    let mut pictures = pictures_of(thing_of(object));
                    let who = scene
                        .characters
                        .iter()
                        .find(|character| is_on_the_chair(character, object));
                    pictures.extend(
                        who.map(|who| (person(who, PartOfThePerson::Body), Lighting::OnPeople)),
                    );
                    pictures
                }
                _ => pictures_of(thing_of(object)),
            };
            Some(Standing {
                footprint: Footprint::of(self.style, object.kind, object.tile),
                at: place_on_the_screen(object.tile.into()),
                pictures,
                has_shadow: !object.kind.is_on_a_wall(),
            })
        })
    }
}

/// What is on the desk is always over it, so the two are one thing.
fn desk_with_the_computer(scene: &Scene, desk: &Object) -> Vec<(Picture, Lighting)> {
    let mut pictures = pictures_of(thing_of(desk));
    let computer = scene.objects.iter().find(|object| {
        let is_a_computer = matches!(object.kind, ObjectKind::Computer(_) | ObjectKind::Laptop(_));
        is_a_computer && object.tile == desk.tile
    });
    if let Some(computer) = computer {
        // The light of the laptop goes to the other side.
        let lights_the_desk = matches!(
            computer.kind,
            ObjectKind::Computer(screen) if screen != Screen::Off
        );
        if lights_the_desk && scene.sky.is_dark {
            pictures.push((Picture::ScreenLightOnDesk, Lighting::Full));
        }
        pictures.extend(pictures_of(thing_of(computer)));
    }
    pictures
}

pub(super) fn is_a_chair(kind: ObjectKind) -> bool {
    matches!(
        kind,
        ObjectKind::Chair { .. } | ObjectKind::Armchair { .. } | ObjectKind::MeetingChair { .. }
    )
}

fn is_on_the_chair(character: &Character, chair: &Object) -> bool {
    character.pose.is_seated() && character.at == chair.tile.into()
}

/// The table before somebody who sits with the back to the screen. Before anybody else it is closer than the whole person.
fn table_of<'a>(scene: &'a Scene, who: &Character) -> Option<&'a Object> {
    let has_the_back = matches!(who.facing, Direction::NorthWest | Direction::NorthEast);
    if !has_the_back || !who.pose.is_seated() {
        return None;
    }
    let ahead = who.at.tile().next_to(who.facing);
    scene.objects.iter().find(|object| {
        let is_a_table = matches!(
            object.kind,
            ObjectKind::MeetingTable | ObjectKind::RoundTable | ObjectKind::ExecutiveDesk
        );
        is_a_table && object.kind.tiles_from(object.tile).contains(ahead)
    })
}

/// The chair is closer than the table, and the legs of who sits there are below it. So they go before the table, right after
/// what is on its other side.
fn legs_below_a_table(scene: &Scene, style: OfficeStyle, who: &Character) -> Option<Standing> {
    let table = table_of(scene, who)?;
    let chair = scene
        .objects
        .iter()
        .find(|object| is_a_chair(object.kind) && is_on_the_chair(who, object))?;
    let Footprint { a, b } = Footprint::of(style, table.kind, table.tile);
    Some(Standing {
        footprint: Footprint {
            a: (a.0, a.0),
            b: (b.0, b.0),
        },
        at: place_on_the_screen(who.at),
        pictures: Standing::legs_on_the_chair(chair.kind, |part| person(who, part)),
        has_shadow: false,
    })
}

fn has_a_chair(scene: &Scene, character: &Character) -> bool {
    scene.objects.iter().any(|object| {
        let is_a_seat = is_a_chair(object.kind)
            || matches!(
                object.kind,
                ObjectKind::Sofa { .. } | ObjectKind::SoftSeat(_)
            );
        is_a_seat && is_on_the_chair(character, object)
    })
}

fn person(who: &Character, part: PartOfThePerson) -> Picture {
    Picture::Person {
        role: who.role,
        pose: who.pose,
        facing: who.facing,
        frame: who.frame,
        part,
    }
}

pub(in crate::pixel_art) fn whole_person(who: &Character) -> Picture {
    person(who, PartOfThePerson::Body)
}

fn who_is_on_foot(who: &Character) -> Standing {
    let tile = GridPoint {
        x: who.at.x * f64::from(TILE),
        y: who.at.y * f64::from(TILE),
    };
    let around = |place: f64| (rounded(place) - 4, rounded(place) + 4);
    Standing {
        footprint: Footprint {
            a: around(tile.x),
            b: around(tile.y),
        },
        at: place_on_the_screen(who.at),
        pictures: vec![(whole_person(who), Lighting::OnPeople)],
        has_shadow: false,
    }
}
