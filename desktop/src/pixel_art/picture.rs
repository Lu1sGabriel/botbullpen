//! Every image of the art, by what it shows: [`Picture`] is its name, and [`Picture::paint`] makes it.

use botbullpen::orchestration::Role;

use super::back_walls::{back_wall, wall_corner};
use super::balloons::balloon;
use super::desks::screen_light_on_desk;
use super::floor_lights::{FloorLight, light_on_the_floor, shadow, sun_on_the_floor};
use super::floors::{Carpet, Ground, carpet, doormat, floor, foot_of_a_wall, foundation};
use super::furniture::{object, seat};
use super::partitions_and_doors::{EndOfALowWall, door_front, door_leaf, entrance, partition};
use super::people::{over_a_table, person, screen_light_on_person};
use super::shapes::Art;
use super::shell::RoomLook;
use super::signs::{building_site, highlighted_floor, padlock_of_the_desk};
use super::sky_view::{SkyColors, cloud, moon, sky_gradient, skyline, stars, sun};
use super::street::StreetPicture;
use super::{PAIR, PixelImage};
use crate::office_life::{Balloon, Direction, ObjectKind, Pose};
use crate::office_style::OfficeStyle;

/// One image of the art, by what it shows. In one style, two equal ones have the same pixels, so it is painted once and
/// kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Picture {
    Sky {
        height: u32,
        colors: SkyColors,
    },
    Stars,
    Sun,
    Moon,
    Cloud {
        number: usize,
        colors: SkyColors,
    },
    Skyline(SkyColors),
    Street(StreetPicture),
    WallCorner,
    /// A part of the floor. `size` is how many tiles it has along `x` and `y`, and `phase` where the pattern starts.
    Floor {
        ground: Ground,
        size: (u8, u8),
        phase: (u8, u8),
    },
    Carpet {
        carpet: Carpet,
        size: (u8, u8),
    },
    Doormat,
    /// The side of the building below the floor.
    Foundation {
        side: Direction,
        tiles: u8,
    },
    /// The same below the end of a back wall, on the last tile of that wall.
    FootOfAWall {
        side: Direction,
    },
    /// One tile of the part of somebody who needs the user.
    HighlightedFloor {
        /// Whether that part ends at each side of the tile, as [`highlighted_floor`] gets it.
        borders: [bool; 4],
    },
    SunOnTheFloor {
        wall: Direction,
        tiles: u8,
    },
    LightOnTheFloor {
        light: FloorLight,
        size: (u8, u8),
        /// From the first tile, in the units of the boxes.
        center: (i32, i32),
        is_weaker: bool,
    },
    /// Of something that takes that part of the floor, from the middle of its tile.
    Shadow {
        a: (i32, i32),
        b: (i32, i32),
    },
    Thing(Thing),
    /// What gives light in it.
    LightOf(Thing),
    Chair {
        kind: ObjectKind,
        part: PartOfTheChair,
    },
    ScreenLightOnDesk,
    PadlockOfTheDesk,
    BuildingSite,
    Person {
        role: Role,
        pose: Pose,
        facing: Direction,
        frame: u8,
        part: PartOfThePerson,
    },
    ScreenLightOnPerson {
        role: Role,
        facing: Direction,
        frame: u8,
    },
    /// The open leaf. A locked door has none.
    DoorLeaf {
        side: Direction,
        /// The one of the orchestrator.
        is_fine: bool,
    },
    Balloon(Balloon),
}

/// Something with a light of its own, in some style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Thing {
    Object {
        kind: ObjectKind,
        /// Tells apart two of the same kind.
        look: u8,
    },
    BackWall {
        room: RoomLook,
        side: Direction,
        tiles: u8,
        has_window: bool,
    },
    /// Low, between two rooms or before the corridor.
    Partition {
        room: RoomLook,
        side: Direction,
        tiles: u8,
        end: EndOfALowWall,
    },
    DoorFront {
        room: RoomLook,
        side: Direction,
        is_locked: bool,
    },
    /// Of the whole office, toward the street.
    Entrance,
}

/// Who sits is between the two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PartOfTheChair {
    Below,
    Above,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PartOfThePerson {
    /// The legs that the seat covers.
    BelowTheSeat,
    Body,
    /// The body without the legs, of who sits at a table with the back to the screen: the table is between the two.
    OverATable,
}

impl Picture {
    /// Paints it, which takes some tenths of a millisecond. `None` when there is nothing to see: an office of that style
    /// may not have it.
    #[must_use]
    pub fn paint(self, style: OfficeStyle) -> Option<PixelImage> {
        let mut image = self.drawn(style)?;
        if self.is_still_of_the_old_size(style) {
            image.enlarged = PAIR.unsigned_abs();
        }
        Some(image)
    }

    /// Whether it still has one pixel where the art of today has four. This is the only place that says it: a picture that is
    /// drawn again, with 64x32 pixels in each tile, leaves the list here. With the last one this function goes away, and
    /// `PixelImage::enlarged` with it.
    fn is_still_of_the_old_size(self, style: OfficeStyle) -> bool {
        match self {
            Self::Chair { .. }
            | Self::ScreenLightOnDesk
            | Self::Shadow { .. }
            | Self::LightOnTheFloor { .. }
            | Self::SunOnTheFloor { .. }
            | Self::Floor { .. }
            | Self::Carpet { .. }
            | Self::Doormat
            | Self::Foundation { .. }
            | Self::FootOfAWall { .. }
            | Self::HighlightedFloor { .. }
            | Self::WallCorner
            | Self::DoorLeaf { .. }
            | Self::PadlockOfTheDesk
            | Self::BuildingSite
            | Self::Thing(
                Thing::BackWall { .. }
                | Thing::Partition { .. }
                | Thing::DoorFront { .. }
                | Thing::Entrance,
            )
            | Self::LightOf(
                Thing::BackWall { .. }
                | Thing::Partition { .. }
                | Thing::DoorFront { .. }
                | Thing::Entrance,
            ) => false,
            Self::Thing(Thing::Object { kind, .. }) | Self::LightOf(Thing::Object { kind, .. }) => {
                let is_the_arcade = style == OfficeStyle::GamerStudio;
                let is_new = matches!(
                    kind,
                    ObjectKind::Desk
                        | ObjectKind::Computer(_)
                        | ObjectKind::Chair { .. }
                        | ObjectKind::Armchair { .. }
                        | ObjectKind::MeetingChair { .. }
                        | ObjectKind::Sofa { .. }
                        | ObjectKind::SoftSeat(_)
                        | ObjectKind::Plant
                        | ObjectKind::Planter
                        | ObjectKind::Storage { .. }
                        | ObjectKind::StandingLight { .. }
                        | ObjectKind::Curio { .. }
                        | ObjectKind::WaterCooler
                        | ObjectKind::Kitchenette
                        | ObjectKind::MeetingTable
                        | ObjectKind::RoundTable
                        | ObjectKind::LowTable
                        | ObjectKind::StandingBoard
                        | ObjectKind::ExecutiveDesk
                        | ObjectKind::Laptop(_)
                        | ObjectKind::Credenza
                        | ObjectKind::Keepsake
                        | ObjectKind::PieceOfHonour
                        | ObjectKind::TaskBoard
                        | ObjectKind::WallPiece(_)
                        | ObjectKind::Lamp { .. }
                );
                !is_new || (matches!(kind, ObjectKind::Curio { .. }) && is_the_arcade)
            }
            _ => true,
        }
    }

    fn drawn(self, style: OfficeStyle) -> Option<PixelImage> {
        let image = match self {
            Self::Sky { height, colors } => return Some(sky_gradient(height, colors)),
            Self::Stars => return Some(stars()),
            Self::Skyline(colors) => return Some(skyline(colors)),
            Self::Street(picture) => picture.paint(style),
            Self::Sun => sun(),
            Self::Moon => moon(),
            Self::Cloud { number, colors } => cloud(number, colors),
            Self::WallCorner => wall_corner(style).into_image(),
            Self::Floor {
                ground,
                size,
                phase,
            } => floor(style, ground, size, phase).into_image(),
            Self::Carpet { carpet: kind, size } => carpet(style, kind, size)?.into_image(),
            Self::Doormat => doormat(style).into_image(),
            Self::Foundation { side, tiles } => foundation(style, side, tiles).into_image(),
            Self::FootOfAWall { side } => foot_of_a_wall(style, side).into_image(),
            Self::HighlightedFloor { borders } => highlighted_floor(borders),
            Self::SunOnTheFloor { wall, tiles } => {
                sun_on_the_floor(style, wall, tiles).into_image()
            }
            Self::LightOnTheFloor {
                light,
                size,
                center,
                is_weaker,
            } => light_on_the_floor(style, light, size, center, is_weaker).into_image(),
            Self::Shadow { a, b } => shadow(&(a.0..a.1), &(b.0..b.1)).into_image(),
            Self::Thing(thing) => thing.paint(style)?.image.into_image(),
            Self::LightOf(thing) => thing.paint(style)?.glow?.into_image(),
            Self::Chair { kind, part } => {
                let seat = seat(style, kind)?;
                match part {
                    PartOfTheChair::Below => seat.below.into_image(),
                    PartOfTheChair::Above => seat.above.into_image(),
                }
            }
            Self::ScreenLightOnDesk => screen_light_on_desk().into_image(),
            Self::PadlockOfTheDesk => padlock_of_the_desk(),
            Self::BuildingSite => building_site(),
            Self::Person {
                role,
                pose,
                facing,
                frame,
                part,
            } => match part {
                PartOfThePerson::BelowTheSeat => person(role, pose, facing, frame).below_the_seat,
                PartOfThePerson::Body => person(role, pose, facing, frame).body,
                PartOfThePerson::OverATable => over_a_table(role, pose, facing, frame),
            },
            Self::ScreenLightOnPerson {
                role,
                facing,
                frame,
            } => screen_light_on_person(role, facing, frame),
            Self::DoorLeaf { side, is_fine } => door_leaf(style, side, is_fine).into_image(),
            Self::Balloon(kind) => balloon(kind),
        };
        // Many are drawn on a sheet with a lot of space, and all of it would go to the memory of the graphics card.
        image.cropped()
    }

    /// The colors of the hour that the sky already has. When the hour changes, this picture is not needed anymore.
    #[must_use]
    pub fn sky_colors(self) -> Option<SkyColors> {
        match self {
            Self::Sky { colors, .. } | Self::Cloud { colors, .. } | Self::Skyline(colors) => {
                Some(colors)
            }
            _ => None,
        }
    }
}

impl Thing {
    fn paint(self, style: OfficeStyle) -> Option<Art> {
        Some(match self {
            Self::Object { kind, look } => return object(style, kind, look),
            Self::BackWall {
                room,
                side,
                tiles,
                has_window,
            } => back_wall(style, room, side, tiles, has_window),
            Self::Partition {
                room,
                side,
                tiles,
                end,
            } => partition(style, room, side, tiles, end),
            Self::DoorFront {
                room,
                side,
                is_locked,
            } => door_front(style, room, side, is_locked),
            Self::Entrance => entrance(style),
        })
    }
}
