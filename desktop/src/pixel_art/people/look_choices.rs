//! What the user can choose of a look, part by part. Only what works together is offered: who draws the choices asks
//! [`PersonLook::clash`] for each one, and the chance and the settings file follow the same rule.
//!
//! The options have nothing to do with a role, and no part limits another one except for what cannot be drawn well.

use std::hash::{DefaultHasher, Hash, Hasher};

use botbullpen::orchestration::Role;
use serde_json::Value;

use super::looks::{Accessory, Beard, BodyShape, Bottom, Glasses, HairStyle, PersonLook, Top};
use crate::pixel_art::palette::{Ink, Material, Tone};
use crate::pixel_art::seats::fabrics_of_every_style;

const SKINS: [Material; 5] = [
    Material::Porcelain,
    Material::Honey,
    Material::Amber,
    Material::Bronze,
    Material::Umber,
];
const HAIR_COLORS: [Material; 8] = [
    Material::Raven,
    Material::Chestnut,
    Material::Copper,
    Material::Wheat,
    Material::Silver,
    Material::Berry,
    Material::Ocean,
    Material::Mint,
];
const TOP_COLORS: [Material; 10] = [
    Material::Coral,
    Material::Clay,
    Material::Mustard,
    Material::Mint,
    Material::Ocean,
    Material::Denim,
    Material::Lavender,
    Material::Plum,
    Material::Berry,
    Material::Steel,
];
const UNDER_THE_TOP: [Material; 6] = [
    Material::Linen,
    Material::Mustard,
    Material::Coral,
    Material::Mint,
    Material::Ocean,
    Material::Lavender,
];
const ACCENTS: [Material; 6] = [
    Material::Coral,
    Material::Mustard,
    Material::Mint,
    Material::Ocean,
    Material::Lavender,
    Material::Berry,
];
const COLORS_OF_THE_BOTTOM: [Material; 7] = [
    Material::Denim,
    Material::Ocean,
    Material::Slate,
    Material::Stone,
    Material::Birch,
    Material::Leather,
    Material::Berry,
];
const COLORS_OF_THE_SHOES: [Material; 6] = [
    Material::Linen,
    Material::Mustard,
    Material::Coral,
    Material::Berry,
    Material::Mint,
    Material::Leather,
];
/// Light ones, from which every color of the trousers and of the shoes stands out. `None` is the one of the style.
const CHAIRS: [Option<Material>; 5] = [
    None,
    Some(Material::Tangerine),
    Some(Material::Mustard),
    Some(Material::Mint),
    Some(Material::Plum),
];

/// One thing that the user can choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LookPart {
    Chair,
    Body,
    Skin,
    HairColor,
    HairStyle,
    Beard,
    Glasses,
    TopColor,
    Top,
    /// What is seen of the shirt below the top.
    Under,
    Accent,
    BottomColor,
    Bottom,
    Shoes,
    Accessory,
}

impl LookPart {
    /// In the order in which a look is put together. What another part depends on comes before it: the chair before the
    /// colors that have to stand out from it, the color of a dress before the dress, and the hair before the hat. So any
    /// look that works can be reached one part at a time, without a clash on the way.
    pub const IN_ORDER: [Self; 15] = [
        Self::Chair,
        Self::Body,
        Self::Skin,
        Self::HairColor,
        Self::HairStyle,
        Self::Beard,
        Self::Glasses,
        Self::TopColor,
        Self::Top,
        Self::Under,
        Self::Accent,
        Self::BottomColor,
        Self::Bottom,
        Self::Shoes,
        Self::Accessory,
    ];

    /// The name of the field of [`PersonLook`], which is also the one in the settings file.
    fn field(self) -> &'static str {
        match self {
            Self::Chair => "chair",
            Self::Body => "body",
            Self::Skin => "skin",
            Self::HairColor => "hair",
            Self::HairStyle => "hair_style",
            Self::Beard => "beard",
            Self::Glasses => "glasses",
            Self::TopColor => "top",
            Self::Top => "clothes",
            Self::Under => "under",
            Self::Accent => "accent",
            Self::BottomColor => "pants",
            Self::Bottom => "bottom",
            Self::Shoes => "shoes",
            Self::Accessory => "accessory",
        }
    }
}

/// Why two choices do not go together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookClash {
    /// The bun, or the knot of the scarf, would go through the hat.
    NoHatOverThisHair,
    /// The hair covers the ears, and nobody would see them.
    NoEarringsBelowThisHair,
    /// The legs or the shoes would be lost over the chair.
    ColorOfTheChair,
}

impl PersonLook {
    /// This look once with each option of that part, the one that it has now too.
    #[must_use]
    pub fn with_each(self, part: LookPart) -> Vec<Self> {
        let of_a_color = |colors: &[Material], change: fn(&mut Self, Material)| {
            let changed = colors.iter().map(|color| {
                let mut look = self;
                change(&mut look, *color);
                look
            });
            changed.collect()
        };
        match part {
            LookPart::Chair => CHAIRS.map(|chair| Self { chair, ..self }).into(),
            LookPart::Body => BodyShape::ALL.map(|body| Self { body, ..self }).into(),
            LookPart::Skin => of_a_color(&SKINS, |look, color| look.skin = color),
            LookPart::HairColor => of_a_color(&HAIR_COLORS, |look, color| look.hair = color),
            LookPart::HairStyle => HairStyle::ALL
                .map(|hair_style| Self { hair_style, ..self })
                .into(),
            LookPart::Beard => Beard::ALL.map(|beard| Self { beard, ..self }).into(),
            LookPart::Glasses => Glasses::ALL.map(|glasses| Self { glasses, ..self }).into(),
            LookPart::TopColor => of_a_color(&TOP_COLORS, |look, color| look.top = color),
            LookPart::Top => Top::ALL.map(|clothes| Self { clothes, ..self }).into(),
            LookPart::Under => of_a_color(&UNDER_THE_TOP, |look, color| look.under = color),
            LookPart::Accent => of_a_color(&ACCENTS, |look, color| look.accent = color),
            LookPart::BottomColor => {
                of_a_color(&COLORS_OF_THE_BOTTOM, |look, color| look.pants = color)
            }
            LookPart::Bottom => Bottom::ALL.map(|bottom| Self { bottom, ..self }).into(),
            LookPart::Shoes => of_a_color(&COLORS_OF_THE_SHOES, |look, color| look.shoes = color),
            LookPart::Accessory => Accessory::ALL
                .map(|accessory| Self { accessory, ..self })
                .into(),
        }
    }

    /// Whether the top is open enough for the shirt below it to be seen. A scarf covers the neck.
    #[must_use]
    pub fn shows_the_shirt_below(&self) -> bool {
        match self.clothes {
            Top::Cardigan | Top::Dungarees | Top::Coat => true,
            Top::Blazer | Top::Hoodie => self.hair_style != HairStyle::Scarf,
            Top::PrintedTee
            | Top::Tee
            | Top::StripedShirt
            | Top::Shirt
            | Top::Sweater
            | Top::Dress => false,
        }
    }

    /// The ribbon of the hat has the color of the shirt below, also with a top that covers the shirt.
    #[must_use]
    pub fn has_a_ribbon_on_the_hat(&self) -> bool {
        self.accessory == Accessory::SunHat && self.wears_a_hat()
    }

    /// Whether another option of that part would be seen in this look: a dress has no trousers.
    #[must_use]
    pub fn shows(&self, part: LookPart) -> bool {
        match part {
            LookPart::Under => self.shows_the_shirt_below() || self.has_a_ribbon_on_the_hat(),
            LookPart::Bottom => self.clothes != Top::Dress,
            LookPart::BottomColor => !self.clothes.is_one_piece(),
            _ => true,
        }
    }

    /// Of a part that is a color. `None` for a shape, and for the chair of the style.
    #[must_use]
    pub fn color_of(&self, part: LookPart) -> Option<Material> {
        match part {
            LookPart::Chair => self.chair,
            LookPart::Skin => Some(self.skin),
            LookPart::HairColor => Some(self.hair),
            LookPart::TopColor => Some(self.top),
            LookPart::Under => Some(self.under),
            LookPart::Accent => Some(self.accent),
            LookPart::BottomColor => Some(self.pants),
            LookPart::Shoes => Some(self.shoes),
            LookPart::Body
            | LookPart::HairStyle
            | LookPart::Beard
            | LookPart::Glasses
            | LookPart::Top
            | LookPart::Bottom
            | LookPart::Accessory => None,
        }
    }

    /// Why somebody of that role cannot look like this. `None` when everything goes together.
    ///
    /// The chair of the style is judged in all the styles, because the user can choose another one later.
    #[must_use]
    pub fn clash(&self, role: Role) -> Option<LookClash> {
        if self.accessory.is_a_hat() && !self.hair_style.fits_under_a_hat() {
            return Some(LookClash::NoHatOverThisHair);
        }
        if self.accessory == Accessory::Earrings && !self.hair_style.shows_the_ear() {
            return Some(LookClash::NoEarringsBelowThisHair);
        }
        // What a dress hides does not count: nobody sees it.
        let around_the_legs = self.worn().pants;
        let is_lost_on = |fabric: Material| {
            !stands_out_from_the_seat(around_the_legs, fabric)
                || !stands_out_from_the_dark(self.shoes, fabric)
        };
        let is_lost = match self.chair {
            Some(fabric) => is_lost_on(fabric),
            None => fabrics_of_every_style(role).into_iter().any(is_lost_on),
        };
        is_lost.then_some(LookClash::ColorOfTheChair)
    }

    /// Every part by chance, among what works together. The same seed gives the same look. What is not seen stays as the
    /// role has it: trousers that the chair does not take would leave the user with nothing to wear instead of a dress.
    #[must_use]
    pub fn by_chance(role: Role, seed: u64) -> Self {
        LookPart::IN_ORDER
            .into_iter()
            .fold(Self::of(role), |look, part| {
                if !look.shows(part) {
                    return look;
                }
                let mut options = look.with_each(part);
                options.retain(|option| option.clash(role).is_none());
                let mut hasher = DefaultHasher::new();
                (seed, part).hash(&mut hasher);
                let count = options.len().max(1) as u64;
                let chosen = usize::try_from(hasher.finish() % count).unwrap_or_default();
                options.get(chosen).copied().unwrap_or(look)
            })
    }

    /// What the settings file says of somebody. A part that is missing, unknown or that does not go with the others is the
    /// one of the role, and the rest stays. `None` when there is no look there.
    pub(super) fn read(role: Role, stored: &Value) -> Option<Self> {
        let stored = stored.as_object()?;
        let look = LookPart::IN_ORDER
            .into_iter()
            .fold(Self::of(role), |look, part| {
                let field = part.field();
                let is_stored = |option: &Self| {
                    serde_json::to_value(option)
                        .is_ok_and(|option| option.get(field) == stored.get(field))
                };
                look.with_each(part)
                    .into_iter()
                    .find(|option| option.clash(role).is_none() && is_stored(option))
                    .unwrap_or(look)
            });
        Some(look)
    }
}

/// Trousers of the color of the seat are a leg that nobody sees.
fn stands_out_from_the_seat(trousers: Material, fabric: Material) -> bool {
    // The top of the seat, and its side that is closer to who looks at the screen.
    [fabric.base(), fabric.shade()]
        .into_iter()
        .all(|seat| is_seen_on_the_seat(trousers, seat))
}

pub(super) fn is_seen_on_the_seat(trousers: Material, seat: Ink) -> bool {
    const LEAST_DISTANCE: i32 = 50;
    // What is before the seat is the closer leg, and it is of the base tone.
    trousers.base().distance_to(seat) >= LEAST_DISTANCE
}

/// The line around a person is dark. It separates a shoe from what is light, but not from what is as dark as the shoe.
fn stands_out_from_the_dark(shoes: Material, fabric: Material) -> bool {
    [fabric.light(), fabric.base(), fabric.shade(), fabric.deep()]
        .into_iter()
        .all(|behind| shoe_is_seen_before(shoes, behind))
}

/// Whether a shoe is seen with that behind it.
pub(super) fn shoe_is_seen_before(shoes: Material, behind: Ink) -> bool {
    // Up to the base of `Walnut`, which is close to the shoes of `Leather`.
    const DARK: i32 = 125;
    // On the screen 39 (`Leather` before `Walnut`) is one dark spot, and 43 (before the side of an orange chair) is a shoe.
    const LEAST_DISTANCE: i32 = 41;
    behind.tone == Tone::Line
        || behind.light_to_the_eye() >= DARK
        || shoes.base().distance_to(behind) >= LEAST_DISTANCE
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use serde_json::json;

    use super::super::tests::every_role;
    use super::*;

    const SEEDS: std::ops::Range<u64> = 0..200;

    fn looks_by_chance() -> impl Iterator<Item = (Role, PersonLook)> {
        every_role()
            .flat_map(|role| SEEDS.map(move |seed| (role, PersonLook::by_chance(role, seed))))
    }

    fn stored(look: PersonLook) -> Value {
        serde_json::to_value(look).unwrap()
    }

    fn with(look: PersonLook, field: &str, value: Value) -> Value {
        let mut stored = stored(look);
        stored[field] = value;
        stored
    }

    #[test]
    fn the_look_of_every_role_can_be_chosen_again() {
        for role in every_role() {
            let look = PersonLook::of(role);
            assert_eq!(look.clash(role), None, "{role:?}");
            for part in LookPart::IN_ORDER {
                let options = look.with_each(part);
                assert!(options.contains(&look), "{role:?}: {part:?}");
                let different: HashSet<PersonLook> = options.iter().copied().collect();
                assert_eq!(different.len(), options.len(), "{part:?}");
            }
        }
    }

    /// Nor earrings with a hair that covers the ears.
    #[test]
    fn a_hat_does_not_go_with_a_bun_or_with_a_scarf() {
        let role = Role::Implementer(1);
        for look in PersonLook::of(role).with_each(LookPart::HairStyle) {
            for look in look.with_each(LookPart::Accessory) {
                let has_a_hat = matches!(look.accessory, Accessory::Cap | Accessory::SunHat);
                let is_high = matches!(look.hair_style, HairStyle::Bun | HairStyle::Scarf);
                let covers_the_ears = matches!(
                    look.hair_style,
                    HairStyle::Bob | HairStyle::Long | HairStyle::Dreads | HairStyle::Scarf
                );
                let clash = if has_a_hat && is_high {
                    Some(LookClash::NoHatOverThisHair)
                } else if look.accessory == Accessory::Earrings && covers_the_ears {
                    Some(LookClash::NoEarringsBelowThisHair)
                } else {
                    None
                };
                assert_eq!(look.clash(role), clash, "{look:?}");
            }
        }
    }

    /// In any style of the office, because the user can change it later.
    #[test]
    fn trousers_of_the_color_of_the_chair_are_not_an_option() {
        let with_pants = |role, pants| PersonLook {
            pants,
            ..PersonLook::of(role)
        };
        let implementer = Role::Implementer(1);
        let light = with_pants(implementer, Material::Stone);
        assert_eq!(light.clash(implementer), Some(LookClash::ColorOfTheChair));
        let on_another_chair = PersonLook {
            chair: Some(Material::Plum),
            ..light
        };
        assert_eq!(on_another_chair.clash(implementer), None);
        let brown = with_pants(Role::Orchestrator, Material::Leather);
        let clash = brown.clash(Role::Orchestrator);
        assert_eq!(clash, Some(LookClash::ColorOfTheChair));
        assert_eq!(brown.clash(implementer), None);
    }

    /// Its cloth is over the legs too, and what it hides does not count.
    #[test]
    fn a_dress_of_the_color_of_the_chair_is_not_an_option() {
        let role = Role::Reviewer(1);
        let dress = PersonLook {
            clothes: Top::Dress,
            top: Material::Mint,
            ..PersonLook::of(role)
        };
        assert_eq!(dress.clash(role), None);
        let hidden = PersonLook {
            chair: Some(Material::Mint),
            ..dress
        };
        assert_eq!(hidden.clash(role), Some(LookClash::ColorOfTheChair));
        assert!(!dress.shows(LookPart::Bottom) && !dress.shows(LookPart::BottomColor));
        let over_light_trousers = PersonLook {
            pants: Material::Stone,
            ..dress
        };
        assert_eq!(over_light_trousers.clash(role), None);
        let without_the_dress = PersonLook {
            clothes: Top::Tee,
            ..over_light_trousers
        };
        let clash = without_the_dress.clash(role);
        assert_eq!(clash, Some(LookClash::ColorOfTheChair));
    }

    /// Otherwise a color of the chair would lock most of the wardrobe.
    #[test]
    fn every_trousers_and_shoes_go_with_every_chair_that_is_offered() {
        let role = Role::Orchestrator;
        for look in PersonLook::of(role).with_each(LookPart::Chair) {
            if look.chair.is_none() {
                continue;
            }
            for look in look.with_each(LookPart::BottomColor) {
                for look in look.with_each(LookPart::Shoes) {
                    assert_eq!(look.clash(role), None, "{look:?}");
                }
            }
        }
    }

    #[test]
    fn chance_gives_only_what_works_and_the_same_again_for_a_seed() {
        for (role, look) in looks_by_chance() {
            assert_eq!(look.clash(role), None, "{role:?}: {look:?}");
        }
        let role = Role::Reviewer(2);
        assert_eq!(
            PersonLook::by_chance(role, 7),
            PersonLook::by_chance(role, 7)
        );
        let different: HashSet<PersonLook> = SEEDS
            .map(|seed| PersonLook::by_chance(role, seed))
            .collect();
        assert!(different.len() > 195, "{}", different.len());
    }

    /// Another top is always there for who takes a dress off.
    #[test]
    fn a_dress_by_chance_can_be_taken_off() {
        let dresses = looks_by_chance().filter(|(_, look)| look.clothes == Top::Dress);
        let mut count = 0;
        for (role, look) in dresses {
            count += 1;
            for look in look.with_each(LookPart::Top) {
                if !look.clothes.is_one_piece() {
                    assert_eq!(look.clash(role), None, "{role:?}: {look:?}");
                }
            }
        }
        assert!(count > 50, "{count}");
    }

    #[test]
    fn chance_reaches_every_option_that_works() {
        for role in [Role::Orchestrator, Role::Implementer(1)] {
            let looks: Vec<PersonLook> = (0..2000)
                .map(|seed| PersonLook::by_chance(role, seed))
                .collect();
            for part in LookPart::IN_ORDER {
                let seen: HashSet<String> = looks
                    .iter()
                    .map(|look| stored(*look)[part.field()].to_string())
                    .collect();
                let all = PersonLook::of(role).with_each(part).len();
                assert_eq!(seen.len(), all, "{role:?}: {part:?}");
            }
        }
    }

    #[test]
    fn what_was_stored_is_read_again() {
        for (role, look) in looks_by_chance() {
            assert_eq!(PersonLook::read(role, &stored(look)), Some(look));
        }
    }

    #[test]
    fn a_value_that_nobody_knows_costs_only_its_part() {
        let role = Role::Implementer(2);
        let look = PersonLook::by_chance(role, 3);
        let usual = PersonLook::of(role);
        for unknown in [json!("Neon"), json!(7), json!(null), json!({"a": [1]})] {
            let stored = with(look, "hair", unknown.clone());
            let expected = PersonLook {
                hair: usual.hair,
                ..look
            };
            assert_eq!(PersonLook::read(role, &stored), Some(expected), "{unknown}");
        }
        // A material of the art that is no color of hair.
        let stored = with(look, "hair", json!("Asphalt"));
        assert_eq!(PersonLook::read(role, &stored).unwrap().hair, usual.hair);
        assert_eq!(PersonLook::read(role, &json!({})), Some(usual));
        for nothing in [json!(null), json!("Bun"), json!([1, 2])] {
            assert_eq!(PersonLook::read(role, &nothing), None);
        }
    }

    #[test]
    fn a_stored_clash_costs_only_the_part_that_does_not_go_with_the_others() {
        let role = Role::Implementer(1);
        let look = PersonLook {
            hair_style: HairStyle::Bun,
            ..PersonLook::of(role)
        };
        let read = PersonLook::read(role, &with(look, "accessory", json!("Cap")));
        assert_eq!(read, Some(look));
        let read = PersonLook::read(role, &with(look, "pants", json!("Stone")));
        assert_eq!(read, Some(look));
        // Version 0.1 let somebody have both.
        let long = PersonLook {
            hair_style: HairStyle::Long,
            glasses: Glasses::Square,
            ..look
        };
        let read = PersonLook::read(role, &with(long, "accessory", json!("Earrings")));
        assert_eq!(read, Some(long));
    }

    /// They are in the files of the users: another name here would take the choice of somebody away.
    #[test]
    fn the_stored_names_never_change() {
        let names = |part: LookPart| -> String {
            let options = PersonLook::of(Role::Implementer(1)).with_each(part);
            let names: Vec<String> = options
                .into_iter()
                .map(|look| {
                    stored(look)[part.field()]
                        .as_str()
                        .unwrap_or("-")
                        .to_owned()
                })
                .collect();
            format!("{}: {}", part.field(), names.join(" "))
        };
        assert_eq!(
            LookPart::IN_ORDER.map(names),
            [
                "chair: - Tangerine Mustard Mint Plum",
                "body: Slim Medium Curvy Broad Round",
                "skin: Porcelain Honey Amber Bronze Umber",
                "hair: Raven Chestnut Copper Wheat Silver Berry Ocean Mint",
                "hair_style: Bald Cropped Tousled Quiff Curls Bob Long Ponytail Bun Braids Dreads Scarf",
                "beard: None Stubble Moustache Full",
                "glasses: None Round Square",
                "top: Coral Clay Mustard Mint Ocean Denim Lavender Plum Berry Steel",
                "clothes: Blazer Hoodie Cardigan PrintedTee Tee StripedShirt Shirt Sweater Dungarees Coat Dress",
                "under: Linen Mustard Coral Mint Ocean Lavender",
                "accent: Coral Mustard Mint Ocean Lavender Berry",
                "pants: Denim Ocean Slate Stone Birch Leather Berry",
                "bottom: Trousers Shorts Skirt",
                "shoes: Linen Mustard Coral Berry Mint Leather",
                "accessory: None Headphones Cap SunHat Earrings Badge Backpack",
            ]
        );
    }
}
