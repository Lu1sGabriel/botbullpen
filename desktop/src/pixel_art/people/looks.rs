//! Who looks like what. It depends only on the role, so that a person is the same on every day.

use botbullpen::orchestration::Role;

use super::grids::{
    BLAZER_BACK, BLAZER_FRONT, BOB_BACK, BOB_FRONT, BUN_BACK, BUN_FRONT, CARDIGAN_BACK,
    CARDIGAN_FRONT, CROPPED_BACK, CROPPED_FRONT, CURLS_BACK, CURLS_FRONT, HOODIE_BACK,
    HOODIE_FRONT, LONG_BACK, LONG_FRONT, PONYTAIL_BACK, PONYTAIL_FRONT, Placed, QUIFF_BACK,
    QUIFF_FRONT, Rows, SCARF_BACK, SCARF_FRONT, TOUSLED_BACK, TOUSLED_FRONT, View,
};
use crate::pixel_art::palette::{Ink, Material};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HairStyle {
    Tousled,
    Long,
    Curls,
    Bun,
    Cropped,
    Ponytail,
    Scarf,
    Bob,
    Quiff,
    /// Only in the street: with the hair that is seen below it.
    Hat {
        front: Placed,
        back: Placed,
    },
}

/// The clothes tell what somebody does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Clothes {
    Blazer,
    Hoodie,
    Cardigan,
    /// Only in the street, for nobody there to look like an agent.
    Casual(Casual),
}

/// The grids go over the torso, and down over the legs if they are longer than it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Casual {
    pub(super) front: Rows,
    pub(super) back: Rows,
    pub(super) has_short_sleeves: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PersonLook {
    pub(super) skin: Material,
    pub(super) hair: Material,
    pub(super) hair_style: HairStyle,
    pub(super) has_beard: bool,
    pub(super) has_glasses: bool,
    pub(super) clothes: Clothes,
    pub(super) top: Material,
    pub(super) under: Material,
    pub(super) accent: Material,
    pub(super) pants: Material,
    pub(super) shoes: Material,
}

/// Somebody without the clothes of the role.
#[derive(Debug, Clone, Copy)]
struct Face {
    skin: Material,
    hair: Material,
    style: HairStyle,
    has_beard: bool,
    has_glasses: bool,
}

const fn face(skin: Material, hair: Material, style: HairStyle) -> Face {
    Face {
        skin,
        hair,
        style,
        has_beard: false,
        has_glasses: false,
    }
}

const fn with_beard(face: Face) -> Face {
    Face {
        has_beard: true,
        ..face
    }
}

const fn with_glasses(face: Face) -> Face {
    Face {
        has_glasses: true,
        ..face
    }
}

/// The implementers take the first column and the reviewers the second one, so nobody of a team has the face of
/// somebody else until there are more than this of one role.
const FACES: [[Face; 2]; 7] = [
    [
        face(Material::Porcelain, Material::Copper, HairStyle::Tousled),
        face(Material::Honey, Material::Chestnut, HairStyle::Long),
    ],
    [
        face(Material::Umber, Material::Raven, HairStyle::Curls),
        with_glasses(with_beard(face(
            Material::Porcelain,
            Material::Silver,
            HairStyle::Cropped,
        ))),
    ],
    [
        face(Material::Honey, Material::Raven, HairStyle::Ponytail),
        face(Material::Umber, Material::Raven, HairStyle::Scarf),
    ],
    [
        with_beard(face(Material::Amber, Material::Chestnut, HairStyle::Quiff)),
        with_glasses(face(Material::Bronze, Material::Raven, HairStyle::Curls)),
    ],
    [
        with_glasses(face(Material::Porcelain, Material::Berry, HairStyle::Bob)),
        face(Material::Honey, Material::Raven, HairStyle::Quiff),
    ],
    [
        with_glasses(face(Material::Umber, Material::Raven, HairStyle::Cropped)),
        face(Material::Porcelain, Material::Wheat, HairStyle::Bun),
    ],
    [
        face(Material::Amber, Material::Chestnut, HairStyle::Scarf),
        with_beard(face(Material::Bronze, Material::Raven, HairStyle::Cropped)),
    ],
];

/// Cold colors for who implements and warm ones for who reviews: the top, what is under it, the accent, the pants
/// and the shoes. Their numbers share nothing with the one of the faces, so that a face that comes back has other
/// clothes. None is like the chairs, where most of them sit, and no trousers or shoes are dark: they would be lost before
/// the darker desks.
const HOODIES: [[Material; 5]; 5] = [
    [
        Material::Ocean,
        Material::Linen,
        Material::Mustard,
        Material::Denim,
        Material::Linen,
    ],
    [
        Material::Mint,
        Material::Linen,
        Material::Coral,
        Material::Denim,
        Material::Linen,
    ],
    [
        Material::Lavender,
        Material::Linen,
        Material::Mustard,
        Material::Slate,
        Material::Coral,
    ],
    [
        Material::Steel,
        Material::Linen,
        Material::Ocean,
        Material::Denim,
        Material::Mustard,
    ],
    [
        Material::Denim,
        Material::Mustard,
        Material::Mint,
        Material::Slate,
        Material::Linen,
    ],
];
const CARDIGANS: [[Material; 5]; 4] = [
    [
        Material::Coral,
        Material::Linen,
        Material::Ocean,
        Material::Leather,
        Material::Linen,
    ],
    [
        Material::Mustard,
        Material::Linen,
        Material::Coral,
        Material::Slate,
        Material::Leather,
    ],
    [
        Material::Clay,
        Material::Linen,
        Material::Mustard,
        Material::Birch,
        Material::Leather,
    ],
    [
        Material::Berry,
        Material::Linen,
        Material::Mustard,
        Material::Denim,
        Material::Leather,
    ],
];

impl HairStyle {
    pub(super) fn rows(self, view: View) -> Placed {
        let (front, back) = match self {
            Self::Tousled => (TOUSLED_FRONT, TOUSLED_BACK),
            Self::Long => (LONG_FRONT, LONG_BACK),
            Self::Curls => (CURLS_FRONT, CURLS_BACK),
            Self::Bun => (BUN_FRONT, BUN_BACK),
            Self::Cropped => (CROPPED_FRONT, CROPPED_BACK),
            Self::Ponytail => (PONYTAIL_FRONT, PONYTAIL_BACK),
            Self::Scarf => (SCARF_FRONT, SCARF_BACK),
            Self::Bob => (BOB_FRONT, BOB_BACK),
            Self::Quiff => (QUIFF_FRONT, QUIFF_BACK),
            Self::Hat { front, back } => (front, back),
        };
        match view {
            View::Front => front,
            View::Back => back,
        }
    }

    /// It falls over the shoulders, so it is in front of the arm for who looks from behind.
    pub(super) fn is_over_the_back(self) -> bool {
        matches!(self, Self::Long | Self::Scarf | Self::Ponytail)
    }

    pub(super) fn shows_the_ear(self) -> bool {
        !matches!(self, Self::Long | Self::Scarf | Self::Bob)
    }
}

impl PersonLook {
    pub(super) fn of(role: Role) -> Self {
        let (clothes, [top, under, accent, pants, shoes], face) = match role {
            Role::Orchestrator => (
                Clothes::Blazer,
                [
                    Material::Plum,
                    Material::Linen,
                    Material::Mustard,
                    Material::Stone,
                    Material::Berry,
                ],
                face(Material::Bronze, Material::Raven, HairStyle::Bun),
            ),
            // The roles count from 1.
            Role::Implementer(number) => {
                let index = number.saturating_sub(1);
                (
                    Clothes::Hoodie,
                    HOODIES[index % HOODIES.len()],
                    FACES[index % FACES.len()][0],
                )
            }
            Role::Reviewer(number) => {
                let index = number.saturating_sub(1);
                (
                    Clothes::Cardigan,
                    CARDIGANS[index % CARDIGANS.len()],
                    FACES[index % FACES.len()][1],
                )
            }
        };
        Self {
            skin: face.skin,
            hair: face.hair,
            hair_style: face.style,
            has_beard: face.has_beard,
            has_glasses: face.has_glasses,
            clothes,
            top,
            under,
            accent,
            pants,
            shoes,
        }
    }

    pub(super) fn clothes_detail(&self, view: View) -> &'static [&'static str] {
        match (self.clothes, view) {
            (Clothes::Blazer, View::Front) => BLAZER_FRONT,
            (Clothes::Blazer, View::Back) => BLAZER_BACK,
            (Clothes::Hoodie, View::Front) => HOODIE_FRONT,
            (Clothes::Hoodie, View::Back) => HOODIE_BACK,
            (Clothes::Cardigan, View::Front) => CARDIGAN_FRONT,
            (Clothes::Cardigan, View::Back) => CARDIGAN_BACK,
            (Clothes::Casual(casual), View::Front) => casual.front,
            (Clothes::Casual(casual), View::Back) => casual.back,
        }
    }

    /// What covers the arm below the elbow.
    pub(super) fn lower_sleeve(&self) -> Material {
        match self.clothes {
            Clothes::Casual(casual) if casual.has_short_sleeves => self.skin,
            _ => self.top,
        }
    }

    pub(super) fn ink_of(&self, letter: char) -> Option<Ink> {
        let material = match letter.to_ascii_lowercase() {
            's' => self.skin,
            'h' => self.hair,
            't' => self.top,
            'u' => self.under,
            'a' => self.accent,
            'p' => self.pants,
            'f' => self.shoes,
            'w' => Material::Paper,
            'c' => Material::Linen,
            'g' => return Some(self.glasses()),
            'e' => return Some(Material::Raven.line()),
            'b' => return Some(self.skin.shade()),
            'm' => return Some(self.skin.deep()),
            'y' => return Some(Material::Mustard.base()),
            'k' => return Some(Material::CodePink.base()),
            'd' => return Some(Material::Mist.light()),
            'o' => return Some(Material::Paper.shade()),
            _ => return None,
        };
        Some(if letter.is_ascii_uppercase() {
            material.shade()
        } else {
            material.base()
        })
    }

    /// Never as dark as the eyes, or they look like sunglasses.
    fn glasses(&self) -> Ink {
        match self.skin {
            Material::Bronze | Material::Umber => Material::Mustard.base(),
            _ => Material::Ocean.shade(),
        }
    }
}
