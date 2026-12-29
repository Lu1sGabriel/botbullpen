//! What the parts of the building have in common: the colors of each room, and marks that are scattered without an order. The
//! drawings are in `back_walls.rs`, `partitions_and_doors.rs` and `floors.rs`.

use super::palette::Material;
use super::shapes::cycle;
use crate::office_life::RoomKind;

/// From the floor of the office down to the ground of the street, in pairs of pixels.
pub const FOUNDATION_HEIGHT: i32 = 5;

/// The colors of a room. After the fourth implementer they start again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoomLook {
    Orchestrator,
    Implementer(u8),
    Review,
}

impl RoomLook {
    const IMPLEMENTERS: usize = 4;
}

impl From<RoomKind> for RoomLook {
    fn from(room: RoomKind) -> Self {
        match room {
            RoomKind::Orchestrator => Self::Orchestrator,
            RoomKind::Implementer(number) => {
                let look = number.saturating_sub(1) % Self::IMPLEMENTERS;
                Self::Implementer(u8::try_from(look).unwrap_or_default())
            }
            RoomKind::Review => Self::Review,
        }
    }
}

/// The strong color of a room, and the pale one of its carpet.
pub(super) fn colors_of(room: RoomLook) -> (Material, Material) {
    match room {
        RoomLook::Orchestrator => (Material::Plum, Material::Lavender),
        RoomLook::Implementer(look) => cycle(
            &[
                (Material::Ocean, Material::Mist),
                (Material::Mint, Material::Sage),
                (Material::Tangerine, Material::Blush),
                (Material::Lagoon, Material::Aqua),
            ],
            i32::from(look),
        ),
        RoomLook::Review => (Material::Mustard, Material::Butter),
    }
}

/// The tube of light of a room in the studio of games, and the light around it.
pub(super) fn neon_of(room: RoomLook) -> (Material, Material) {
    match room {
        RoomLook::Orchestrator => (Material::Glow, Material::Halo),
        RoomLook::Implementer(0 | 2) => (Material::Cyan, Material::CyanLight),
        _ => (Material::Magenta, Material::MagentaLight),
    }
}

/// From 0 to 996, without any order that can be seen, and always the same at the same place.
pub(super) fn scattered(a: i32, b: i32) -> i32 {
    (a.wrapping_mul(7349) ^ b.wrapping_mul(9151))
        .wrapping_mul(2749)
        .rem_euclid(997)
}
