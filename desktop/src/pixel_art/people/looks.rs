//! Who looks like what, layer by layer: the body, the clothes, the face, the hair and an accessory. Every option goes with
//! every other one, and [`HairStyle::fits_under_a_hat`] tells the only exception.
//!
//! What a role looks like depends only on it, so that a person is the same on every day. The user may choose another look:
//! see [`super::look_choices`]. The names of the options are stored in the settings file, so none of them can change.

use botbullpen::orchestration::Role;
use serde::Serialize;

use crate::pixel_art::palette::{Ink, Material};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum BodyShape {
    Slim,
    Medium,
    Curvy,
    Broad,
    Round,
}

/// Half of the width at the shoulders, at the waist and at the hips, and the radius of the arms and of the legs.
#[derive(Debug, Clone, Copy)]
pub(super) struct Measures {
    pub(super) shoulders: f32,
    pub(super) waist: f32,
    pub(super) hips: f32,
    pub(super) arm: f32,
    pub(super) leg: f32,
}

impl BodyShape {
    pub(super) const ALL: [Self; 5] = [
        Self::Slim,
        Self::Medium,
        Self::Curvy,
        Self::Broad,
        Self::Round,
    ];

    pub(super) fn measures(self) -> Measures {
        let [shoulders, waist, hips, arm, leg] = match self {
            Self::Slim => [4.6, 3.9, 4.0, 1.45, 1.75],
            Self::Medium => [5.2, 4.6, 4.7, 1.6, 2.0],
            Self::Curvy => [4.9, 4.2, 5.5, 1.55, 2.3],
            Self::Broad => [6.2, 5.2, 5.0, 1.9, 2.15],
            Self::Round => [5.8, 7.0, 6.3, 1.8, 2.4],
        };
        Measures {
            shoulders,
            waist,
            hips,
            arm,
            leg,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum HairStyle {
    Bald,
    Cropped,
    Tousled,
    Quiff,
    Curls,
    Bob,
    Long,
    Ponytail,
    Bun,
    Braids,
    Dreads,
    /// Around the head and the neck, in the color of the accent.
    Scarf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum Beard {
    None,
    Stubble,
    Moustache,
    Full,
}

impl Beard {
    pub(super) const ALL: [Self; 4] = [Self::None, Self::Stubble, Self::Moustache, Self::Full];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum Glasses {
    None,
    Round,
    Square,
}

impl Glasses {
    pub(super) const ALL: [Self; 3] = [Self::None, Self::Round, Self::Square];
}

/// Over the body. The first three tell what an agent does, and nobody in the street wears them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum Top {
    Blazer,
    Hoodie,
    Cardigan,
    /// With something printed on it, in the color of the accent.
    PrintedTee,
    Tee,
    /// With the stripes in the color of the accent.
    StripedShirt,
    Shirt,
    Sweater,
    Dungarees,
    /// Long, and open over what is under it.
    Coat,
    /// Its skirt is the bottom, with a belt and a hem in the color of the accent.
    Dress,
}

impl Top {
    pub(super) const ALL: [Self; 11] = [
        Self::Blazer,
        Self::Hoodie,
        Self::Cardigan,
        Self::PrintedTee,
        Self::Tee,
        Self::StripedShirt,
        Self::Shirt,
        Self::Sweater,
        Self::Dungarees,
        Self::Coat,
        Self::Dress,
    ];

    /// The cloth of the top is also the one around the legs.
    #[must_use]
    pub fn is_one_piece(self) -> bool {
        matches!(self, Self::Dungarees | Self::Dress)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum Bottom {
    Trousers,
    Shorts,
    Skirt,
}

impl Bottom {
    pub(super) const ALL: [Self; 3] = [Self::Trousers, Self::Shorts, Self::Skirt];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum Accessory {
    None,
    Headphones,
    /// Its peak goes to the front.
    Cap,
    SunHat,
    Earrings,
    Badge,
    /// Two straps in front, and the whole bag behind.
    Backpack,
}

/// How somebody looks. Any other look is one of these with other options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct PersonLook {
    pub body: BodyShape,
    pub skin: Material,
    pub hair_style: HairStyle,
    pub hair: Material,
    pub beard: Beard,
    pub glasses: Glasses,
    pub clothes: Top,
    pub top: Material,
    /// What is seen of the shirt below the clothes.
    pub under: Material,
    pub accent: Material,
    pub bottom: Bottom,
    pub pants: Material,
    pub shoes: Material,
    pub accessory: Accessory,
    /// The color of the chair where they work. `None` is the one of the style of the office.
    pub chair: Option<Material>,
}

/// Somebody without the clothes of the role.
#[derive(Debug, Clone, Copy)]
struct Face {
    skin: Material,
    hair: Material,
    style: HairStyle,
    beard: Beard,
    glasses: Glasses,
}

const fn face(skin: Material, hair: Material, style: HairStyle) -> Face {
    Face {
        skin,
        hair,
        style,
        beard: Beard::None,
        glasses: Glasses::None,
    }
}

const fn with_beard(face: Face) -> Face {
    Face {
        beard: Beard::Full,
        ..face
    }
}

const fn with_glasses(face: Face) -> Face {
    Face {
        glasses: Glasses::Round,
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

/// People who share no hair, and who together show every option of every layer. No role looks like them.
pub(super) const VARIED: [PersonLook; 12] = {
    let first = PersonLook {
        body: BodyShape::Broad,
        skin: Material::Bronze,
        hair_style: HairStyle::Dreads,
        hair: Material::Raven,
        beard: Beard::Stubble,
        glasses: Glasses::None,
        clothes: Top::Hoodie,
        top: Material::Lavender,
        under: Material::Linen,
        accent: Material::Berry,
        bottom: Bottom::Shorts,
        pants: Material::Ocean,
        shoes: Material::Mustard,
        accessory: Accessory::None,
        chair: None,
    };
    [
        first,
        PersonLook {
            body: BodyShape::Curvy,
            hair_style: HairStyle::Braids,
            hair: Material::Chestnut,
            beard: Beard::None,
            glasses: Glasses::Round,
            clothes: Top::Blazer,
            top: Material::Navy,
            accent: Material::Coral,
            bottom: Bottom::Skirt,
            pants: Material::Slate,
            shoes: Material::Coral,
            accessory: Accessory::Earrings,
            ..first
        },
        PersonLook {
            body: BodyShape::Round,
            skin: Material::Umber,
            hair_style: HairStyle::Curls,
            beard: Beard::None,
            clothes: Top::PrintedTee,
            top: Material::Mustard,
            accent: Material::Coral,
            bottom: Bottom::Trousers,
            pants: Material::Denim,
            shoes: Material::Linen,
            accessory: Accessory::Cap,
            ..first
        },
        PersonLook {
            body: BodyShape::Slim,
            skin: Material::Honey,
            hair_style: HairStyle::Long,
            hair: Material::Copper,
            beard: Beard::None,
            clothes: Top::Sweater,
            top: Material::Pine,
            accent: Material::Mustard,
            bottom: Bottom::Skirt,
            pants: Material::Leather,
            shoes: Material::Linen,
            ..first
        },
        PersonLook {
            body: BodyShape::Medium,
            skin: Material::Amber,
            hair_style: HairStyle::Quiff,
            hair: Material::Chestnut,
            beard: Beard::Full,
            clothes: Top::Shirt,
            top: Material::Mint,
            bottom: Bottom::Trousers,
            pants: Material::Slate,
            shoes: Material::Leather,
            accessory: Accessory::Badge,
            ..first
        },
        PersonLook {
            body: BodyShape::Round,
            skin: Material::Umber,
            hair_style: HairStyle::Scarf,
            beard: Beard::None,
            clothes: Top::Coat,
            top: Material::Lagoon,
            bottom: Bottom::Trousers,
            pants: Material::Plum,
            ..first
        },
        PersonLook {
            body: BodyShape::Slim,
            skin: Material::Porcelain,
            hair_style: HairStyle::Bob,
            hair: Material::Berry,
            beard: Beard::None,
            glasses: Glasses::Square,
            clothes: Top::Dungarees,
            top: Material::Denim,
            under: Material::Mustard,
            accent: Material::Glow,
            bottom: Bottom::Trousers,
            pants: Material::Denim,
            shoes: Material::Coral,
            ..first
        },
        PersonLook {
            skin: Material::Porcelain,
            hair_style: HairStyle::Bald,
            hair: Material::Silver,
            beard: Beard::Moustache,
            glasses: Glasses::Square,
            clothes: Top::Cardigan,
            top: Material::Clay,
            accent: Material::Mint,
            bottom: Bottom::Trousers,
            pants: Material::Slate,
            shoes: Material::Leather,
            ..first
        },
        PersonLook {
            body: BodyShape::Medium,
            skin: Material::Honey,
            hair_style: HairStyle::Ponytail,
            beard: Beard::None,
            clothes: Top::Tee,
            top: Material::Coral,
            accent: Material::Lagoon,
            pants: Material::Denim,
            shoes: Material::Linen,
            accessory: Accessory::Backpack,
            ..first
        },
        PersonLook {
            body: BodyShape::Medium,
            skin: Material::Amber,
            hair_style: HairStyle::Cropped,
            hair: Material::Chestnut,
            beard: Beard::None,
            clothes: Top::StripedShirt,
            top: Material::Paper,
            accent: Material::Ocean,
            bottom: Bottom::Trousers,
            pants: Material::Birch,
            shoes: Material::Leather,
            accessory: Accessory::Headphones,
            ..first
        },
        PersonLook {
            body: BodyShape::Curvy,
            skin: Material::Umber,
            hair_style: HairStyle::Bun,
            hair: Material::Wheat,
            beard: Beard::None,
            clothes: Top::Dungarees,
            top: Material::Berry,
            accent: Material::Glow,
            bottom: Bottom::Skirt,
            pants: Material::Berry,
            shoes: Material::Linen,
            accessory: Accessory::Earrings,
            ..first
        },
        PersonLook {
            body: BodyShape::Medium,
            skin: Material::Porcelain,
            hair_style: HairStyle::Tousled,
            hair: Material::Silver,
            beard: Beard::None,
            clothes: Top::PrintedTee,
            top: Material::Lagoon,
            accent: Material::Mustard,
            pants: Material::Stone,
            shoes: Material::Berry,
            accessory: Accessory::SunHat,
            ..first
        },
    ]
};

impl HairStyle {
    pub(super) const ALL: [Self; 12] = [
        Self::Bald,
        Self::Cropped,
        Self::Tousled,
        Self::Quiff,
        Self::Curls,
        Self::Bob,
        Self::Long,
        Self::Ponytail,
        Self::Bun,
        Self::Braids,
        Self::Dreads,
        Self::Scarf,
    ];

    /// It falls over the shoulders, so it is in front of the arm for who looks from behind.
    pub(super) fn is_over_the_back(self) -> bool {
        matches!(
            self,
            Self::Long | Self::Ponytail | Self::Scarf | Self::Braids | Self::Dreads
        )
    }

    pub(super) fn shows_the_ear(self) -> bool {
        !matches!(self, Self::Long | Self::Scarf | Self::Bob | Self::Dreads)
    }

    /// The scarf covers it, and a bald head has none.
    #[must_use]
    pub fn is_of_hair(self) -> bool {
        !matches!(self, Self::Bald | Self::Scarf)
    }

    /// A hat would go through the bun, or over the knot of the scarf. Who offers the choice never offers the two together.
    pub(super) fn fits_under_a_hat(self) -> bool {
        !matches!(self, Self::Bun | Self::Scarf)
    }
}

impl Beard {
    /// The others are only a shadow on the skin.
    #[must_use]
    pub fn is_of_hair(self) -> bool {
        matches!(self, Self::Moustache | Self::Full)
    }
}

impl Accessory {
    pub(super) const ALL: [Self; 7] = [
        Self::None,
        Self::Headphones,
        Self::Cap,
        Self::SunHat,
        Self::Earrings,
        Self::Badge,
        Self::Backpack,
    ];

    pub(super) fn is_a_hat(self) -> bool {
        matches!(self, Self::Cap | Self::SunHat)
    }
}

impl PersonLook {
    /// The one that a role has when the user chose nothing.
    #[must_use]
    pub fn of(role: Role) -> Self {
        let (clothes, [top, under, accent, pants, shoes], face) = match role {
            Role::Orchestrator => (
                Top::Blazer,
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
                    Top::Hoodie,
                    HOODIES[index % HOODIES.len()],
                    FACES[index % FACES.len()][0],
                )
            }
            Role::Reviewer(number) => {
                let index = number.saturating_sub(1);
                (
                    Top::Cardigan,
                    CARDIGANS[index % CARDIGANS.len()],
                    FACES[index % FACES.len()][1],
                )
            }
        };
        Self {
            body: BodyShape::Medium,
            skin: face.skin,
            hair_style: face.style,
            hair: face.hair,
            beard: face.beard,
            glasses: face.glasses,
            clothes,
            top,
            under,
            accent,
            bottom: Bottom::Trousers,
            pants,
            shoes,
            accessory: Accessory::None,
            chair: None,
        }
    }

    /// As it is drawn: what is over the legs comes with a dress and with dungarees.
    pub(super) fn worn(self) -> Self {
        if !self.clothes.is_one_piece() {
            return self;
        }
        Self {
            pants: self.top,
            bottom: if self.clothes == Top::Dress {
                Bottom::Skirt
            } else {
                self.bottom
            },
            ..self
        }
    }

    /// The hat stays in the closet when the hair does not fit under it.
    pub(super) fn wears_a_hat(&self) -> bool {
        self.accessory.is_a_hat() && self.hair_style.fits_under_a_hat()
    }

    /// The sleeves of the dungarees are of the shirt below them.
    pub(super) fn sleeve(&self) -> Material {
        match self.clothes {
            Top::Dungarees => self.under,
            _ => self.top,
        }
    }

    /// What is around the head, and falls from it.
    pub(super) fn hair_or_scarf(&self) -> Material {
        match self.hair_style {
            HairStyle::Scarf => self.accent,
            _ => self.hair,
        }
    }

    /// Never as dark as the eyes, or they look like sunglasses.
    pub(super) fn frame_of_the_glasses(&self) -> Ink {
        match self.skin {
            Material::Bronze | Material::Umber => Material::Mustard.base(),
            _ => Material::Ocean.shade(),
        }
    }
}
