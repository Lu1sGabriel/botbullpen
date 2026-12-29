//! Somebody alone, out of the office, for the user to choose how they look.

use std::iter;

use botbullpen::orchestration::Role;

use super::drawing_order::Standing;
use super::floors::Ground;
use super::palette::Material;
use super::people::{Accessory, HairStyle, LookClash, LookPart, PersonLook, TeamLooks, person};
use super::picture::{PartOfThePerson, Picture};
use super::seats::fabric_of_the_chair;
use super::style_sample::put;
use super::{PAIR, PixelImage};
use crate::office_life::{Direction, ObjectKind, Pose};
use crate::office_style::OfficeStyle;

/// In pixels of the art, as the ones below. The hand that waves goes past the tile of the floor.
pub const WIDTH_OF_A_PORTRAIT: u32 = 88;
pub const HEIGHT_OF_A_PORTRAIT: u32 = 122;
/// How far below the top the middle of the tile is.
const FLOOR_OF_A_PORTRAIT: i32 = 104;

pub const SIDE_OF_A_CLOSEUP: u32 = 56;
/// Over the floor.
const TOP_OF_THE_HEAD: i32 = 99;
const TOP_OF_THE_BODY: i32 = 53;

/// What somebody does in a portrait.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Portrait {
    Standing,
    Waving,
    /// At the own chair, with the back to who looks at the screen.
    Typing,
}

/// Somebody of that role with that look, on one tile of the floor of the style. The anchor is the upper left corner.
#[must_use]
pub fn portrait(
    style: OfficeStyle,
    role: Role,
    look: PersonLook,
    portrait: Portrait,
    frame: u8,
) -> PixelImage {
    let mut looks = TeamLooks::default();
    looks.choose(role, look);
    let (pose, facing) = match portrait {
        Portrait::Standing => (Pose::Standing, Direction::SouthEast),
        Portrait::Waving => (Pose::SayingGoodbye, Direction::SouthEast),
        Portrait::Typing => (Pose::Typing, Direction::NorthWest),
    };
    let person = |part| Picture::Person {
        role,
        pose,
        facing,
        frame,
        part,
    };
    let floor = Picture::Floor {
        ground: match role {
            Role::Orchestrator => Ground::Orchestrator,
            Role::Implementer(_) | Role::Reviewer(_) => Ground::Room,
        },
        size: (1, 1),
        phase: (0, 0),
    };
    let somebody = if portrait == Portrait::Typing {
        let chair = match role {
            Role::Orchestrator => ObjectKind::Armchair { facing },
            Role::Implementer(_) | Role::Reviewer(_) => ObjectKind::Chair { facing, role },
        };
        let pictures = Standing::chair_with(chair, person, None).into_iter();
        pictures.map(|(picture, _)| picture).collect()
    } else {
        vec![person(PartOfThePerson::Body)]
    };
    let mut image = empty(WIDTH_OF_A_PORTRAIT, HEIGHT_OF_A_PORTRAIT);
    let middle = WIDTH_OF_A_PORTRAIT.cast_signed() / 2;
    let at = (middle / PAIR, FLOOR_OF_A_PORTRAIT / PAIR);
    for picture in iter::once(floor).chain(somebody) {
        if let Some(painted) = picture.paint_for(style, &looks) {
            put(&mut image, &painted, at);
        }
    }
    image
}

/// The head or the clothes of that look, whichever tells more of that part. Nothing covers the part: the hair is without a
/// hat, and what does not go with the hair is on another one.
#[must_use]
pub fn closeup(look: PersonLook, part: LookPart, role: Role) -> PixelImage {
    let mut look = look;
    if part == LookPart::HairStyle {
        look.accessory = Accessory::None;
    }
    if matches!(
        look.clash(role),
        Some(LookClash::NoHatOverThisHair | LookClash::NoEarringsBelowThisHair)
    ) {
        look.hair_style = HairStyle::Cropped;
    }
    let is_of_the_body = match part {
        LookPart::Body | LookPart::Top | LookPart::Bottom => true,
        LookPart::Accessory => matches!(look.accessory, Accessory::Badge | Accessory::Backpack),
        _ => false,
    };
    let top = if is_of_the_body {
        TOP_OF_THE_BODY
    } else {
        TOP_OF_THE_HEAD
    };
    let mut image = empty(SIDE_OF_A_CLOSEUP, SIDE_OF_A_CLOSEUP);
    let somebody = person(look, Pose::Standing, Direction::SouthEast, 0).body;
    let middle = SIDE_OF_A_CLOSEUP.cast_signed() / 2;
    put(&mut image, &somebody, (middle / PAIR, top / PAIR));
    image
}

/// The light, the usual and the dark tone of a color: red, green and blue of each one.
#[must_use]
pub fn tones_of(color: Material) -> [[u8; 3]; 3] {
    [color.light(), color.base(), color.shade()].map(|ink| {
        let [red, green, blue, _] = ink.rgba();
        [red, green, blue]
    })
}

/// The color of the chair of somebody of that role who chose none.
#[must_use]
pub fn color_of_the_chair(style: OfficeStyle, role: Role) -> Material {
    fabric_of_the_chair(style, role)
}

fn empty(width: u32, height: u32) -> PixelImage {
    PixelImage {
        width,
        height,
        anchor: (0, 0),
        rgba: vec![0; (width * height * 4) as usize],
        enlarged: 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On each side something of the picture is empty, or the user would choose by half of a hat.
    #[test]
    fn a_portrait_has_room_for_every_look() {
        for role in [Role::Orchestrator, Role::Implementer(1)] {
            for part in [LookPart::HairStyle, LookPart::Accessory, LookPart::Body] {
                for look in PersonLook::of(role).with_each(part) {
                    for (kind, frame) in [
                        (Portrait::Standing, 0),
                        (Portrait::Waving, 0),
                        (Portrait::Waving, 1),
                        (Portrait::Typing, 0),
                    ] {
                        let image = portrait(OfficeStyle::Startup, role, look, kind, frame);
                        let width = image.width as usize;
                        let (pixels, _) = image.rgba.as_chunks::<4>();
                        let rows: Vec<_> = pixels.chunks_exact(width).collect();
                        let is_empty = |pixel: &[u8; 4]| pixel[3] == 0;
                        let of_the_person = &rows[..rows.len() - 40];
                        assert!(rows[0].iter().all(is_empty), "{look:?} {kind:?}: the top");
                        assert!(
                            of_the_person
                                .iter()
                                .all(|row| { is_empty(&row[0]) && is_empty(&row[width - 1]) }),
                            "{look:?} {kind:?}: a side"
                        );
                    }
                }
            }
        }
    }

    /// Two cards that look the same would be a choice between nothing.
    #[test]
    fn every_option_of_a_shape_has_its_own_closeup() {
        let role = Role::Implementer(1);
        for part in [
            LookPart::Body,
            LookPart::HairStyle,
            LookPart::Beard,
            LookPart::Glasses,
            LookPart::Top,
            LookPart::Bottom,
            LookPart::Accessory,
        ] {
            let options = PersonLook::of(role).with_each(part);
            let pictures: Vec<_> = options
                .iter()
                .map(|look| closeup(*look, part, role).rgba)
                .collect();
            for (index, picture) in pictures.iter().enumerate() {
                assert!(!pictures[..index].contains(picture), "{part:?} {index}");
            }
        }
    }
}
