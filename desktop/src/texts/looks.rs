//! The words of the screen where the user chooses how somebody looks. No name says that an option is for men, for women or
//! for a role.

use crate::office_state::LookTab;
use crate::pixel_art::{
    Accessory, Beard, BodyShape, Bottom, Glasses, HairStyle, LookClash, LookPart, Material,
    PersonLook, Top,
};

pub const APPEARANCE: &str = "Aparência";
pub const LOOKS: &str = "Aparência das pessoas";
pub const LOOKS_EXPLAINED: &str =
    "Só o desenho muda: o agente, o modelo e as instruções de cada um ficam como estão.";
pub const CHANGE_THE_LOOK: &str = "Mudar a aparência";
pub const BY_CHANCE: &str = "Sortear";
pub const USE_THE_DEFAULT: &str = "Usar o padrão";
pub const CANCEL: &str = "Cancelar";
pub const SAVE: &str = "Salvar";

/// What a screen reader says about the drawing.
#[must_use]
pub fn drawing_of(name: &str) -> String {
    format!("Desenho de como fica o {name}")
}

/// What a screen reader says of the button that has only the name of the person.
#[must_use]
pub fn change_the_look_of(name: &str) -> String {
    format!("{name}: mudar a aparência")
}

#[must_use]
pub fn tab_name(tab: LookTab) -> &'static str {
    match tab {
        LookTab::Body => "Corpo",
        LookTab::Hair => "Cabelo",
        LookTab::Face => "Rosto",
        LookTab::Clothes => "Roupa",
        LookTab::Extras => "Extras",
    }
}

#[must_use]
pub fn part_name(part: LookPart, look: &PersonLook) -> &'static str {
    match part {
        LookPart::Body => "Corpo",
        LookPart::Skin => "Tom de pele",
        LookPart::HairStyle => "Cabelo",
        LookPart::HairColor if look.hair_style.is_of_hair() => "Cor do cabelo",
        LookPart::HairColor if look.beard.is_of_hair() => "Cor da barba",
        LookPart::HairColor => "Cor das sobrancelhas",
        LookPart::Beard => "Barba",
        LookPart::Glasses => "Óculos",
        LookPart::Top if look.clothes == Top::Dress => "Roupa",
        LookPart::Top => "Parte de cima",
        LookPart::TopColor => "Cor da roupa",
        LookPart::Under if !look.has_a_ribbon_on_the_hat() => "Camisa de baixo",
        LookPart::Under if look.shows_the_shirt_below() => "Camisa de baixo e fita do chapéu",
        LookPart::Under => "Cor da fita do chapéu",
        LookPart::Accent if look.hair_style == HairStyle::Scarf => "Cor do lenço e dos detalhes",
        LookPart::Accent => "Cor dos detalhes",
        LookPart::Bottom => "Parte de baixo",
        LookPart::BottomColor => "Cor da parte de baixo",
        LookPart::Shoes => "Calçado",
        LookPart::Accessory => "Acessório",
        LookPart::Chair => "Cor da cadeira",
    }
}

/// What this look has in that part.
#[must_use]
pub fn choice_name(look: &PersonLook, part: LookPart) -> &'static str {
    match part {
        LookPart::Body => match look.body {
            BodyShape::Slim => "Estreito",
            BodyShape::Medium => "Médio",
            BodyShape::Curvy => "Com curvas",
            BodyShape::Broad => "Largo",
            BodyShape::Round => "Redondo",
        },
        LookPart::HairStyle => match look.hair_style {
            HairStyle::Bald => "Sem cabelo",
            HairStyle::Cropped => "Curto",
            HairStyle::Tousled => "Bagunçado",
            HairStyle::Quiff => "Topete",
            HairStyle::Curls => "Cachos",
            HairStyle::Bob => "Reto, no queixo",
            HairStyle::Long => "Longo",
            HairStyle::Ponytail => "Rabo de cavalo",
            HairStyle::Bun => "Coque",
            HairStyle::Braids => "Tranças",
            HairStyle::Dreads => "Dreads",
            HairStyle::Scarf => "Lenço",
        },
        LookPart::Beard => match look.beard {
            Beard::None => "Sem barba",
            Beard::Stubble => "Por fazer",
            Beard::Moustache => "Bigode",
            Beard::Full => "Cheia",
        },
        LookPart::Glasses => match look.glasses {
            Glasses::None => "Sem óculos",
            Glasses::Round => "Redondos",
            Glasses::Square => "Quadrados",
        },
        LookPart::Top => match look.clothes {
            Top::Blazer => "Blazer",
            Top::Hoodie => "Moletom com capuz",
            Top::Cardigan => "Cardigã",
            Top::PrintedTee => "Camiseta com estampa",
            Top::Tee => "Camiseta",
            Top::StripedShirt => "Camisa listrada",
            Top::Shirt => "Camisa",
            Top::Sweater => "Suéter",
            Top::Dungarees => "Jardineira",
            Top::Coat => "Casaco longo",
            Top::Dress => "Vestido",
        },
        LookPart::Bottom => match look.bottom {
            Bottom::Trousers => "Calça",
            Bottom::Shorts => "Short",
            Bottom::Skirt => "Saia",
        },
        LookPart::Accessory => match look.accessory {
            Accessory::None => "Sem acessório",
            Accessory::Headphones => "Fones",
            Accessory::Cap => "Boné",
            Accessory::SunHat => "Chapéu de sol",
            Accessory::Earrings => "Brincos",
            Accessory::Badge => "Crachá",
            Accessory::Backpack => "Mochila",
        },
        LookPart::HairColor => hair_color_name(look.hair),
        LookPart::Chair
        | LookPart::Skin
        | LookPart::TopColor
        | LookPart::Under
        | LookPart::Accent
        | LookPart::BottomColor
        | LookPart::Shoes => look.color_of(part).map_or("Do estilo", color_name),
    }
}

fn hair_color_name(color: Material) -> &'static str {
    match color {
        Material::Chestnut => "Castanho",
        Material::Copper => "Ruivo",
        Material::Silver => "Grisalho",
        _ => color_name(color),
    }
}

fn color_name(color: Material) -> &'static str {
    match color {
        Material::Porcelain => "Tom 1",
        Material::Honey => "Tom 2",
        Material::Amber => "Tom 3",
        Material::Bronze => "Tom 4",
        Material::Umber => "Tom 5",
        Material::Raven => "Preto",
        Material::Wheat => "Loiro",
        Material::Berry => "Rosa",
        Material::Ocean => "Azul",
        Material::Mint => "Verde",
        Material::Coral => "Coral",
        Material::Clay => "Terracota",
        Material::Mustard => "Mostarda",
        Material::Denim => "Azul jeans",
        Material::Lavender => "Lilás",
        Material::Plum => "Roxo",
        Material::Steel => "Cinza-azulado",
        Material::Linen => "Branco",
        Material::Slate => "Cinza",
        Material::Stone => "Cinza claro",
        Material::Birch => "Bege",
        Material::Leather => "Marrom",
        Material::Tangerine => "Laranja",
        // Nothing else is offered, which a test checks.
        _ => "",
    }
}

/// Below the options of a part of this look where some cannot be chosen.
#[must_use]
pub fn why_some_are_off(clash: LookClash, part: LookPart, look: &PersonLook) -> &'static str {
    match (clash, part) {
        (LookClash::NoHatOverThisHair, LookPart::Accessory) => {
            "Boné e chapéu não cabem com o coque nem com o lenço."
        }
        (LookClash::NoHatOverThisHair, _) => "O coque e o lenço não cabem com boné nem chapéu.",
        (LookClash::NoEarringsBelowThisHair, LookPart::Accessory) => {
            "Os brincos não aparecem com este cabelo."
        }
        (LookClash::NoEarringsBelowThisHair, _) => "Os cabelos apagados cobrem os brincos.",
        (LookClash::ColorOfTheChair, LookPart::Chair) => {
            "As cores apagadas somem com a roupa de agora."
        }
        // Another top brings back what the dress or the dungarees hide.
        (LookClash::ColorOfTheChair, LookPart::Top) if look.clothes.is_one_piece() => {
            match look.bottom {
                Bottom::Trousers => "Com elas, a calça some na cor da cadeira.",
                Bottom::Shorts => "Com elas, o short some na cor da cadeira.",
                Bottom::Skirt => "Com elas, a saia some na cor da cadeira.",
            }
        }
        (LookClash::ColorOfTheChair, LookPart::Top) => "As peças apagadas somem na cor da cadeira.",
        (LookClash::ColorOfTheChair, _) => "As cores apagadas somem na cor da cadeira.",
    }
}

/// What a screen reader says of an option.
#[must_use]
pub fn option_name(part: LookPart, look: &PersonLook, clash: Option<LookClash>) -> String {
    let (part_name, choice) = (part_name(part, look), choice_name(look, part));
    match clash {
        None => format!("{choice}, {part_name}"),
        Some(LookClash::NoHatOverThisHair) => {
            format!("{choice}, {part_name}: não cabe com o que foi escolhido")
        }
        Some(LookClash::NoEarringsBelowThisHair) => {
            format!("{choice}, {part_name}: não aparece com o que foi escolhido")
        }
        Some(LookClash::ColorOfTheChair) => format!("{choice}, {part_name}: some na cadeira"),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use botbullpen::orchestration::Role;

    use super::*;

    /// The dress itself is seen. What is lost with another top is what the dress hides.
    #[test]
    fn the_reason_names_what_is_lost_over_the_chair() {
        let role = Role::Reviewer(1);
        let dress = PersonLook {
            clothes: Top::Dress,
            top: Material::Mint,
            pants: Material::Stone,
            ..PersonLook::of(role)
        };
        let reason_of = |look: PersonLook| {
            assert_eq!(look.clash(role), None);
            let mut options = look.with_each(LookPart::Top).into_iter();
            let clash = options.find_map(|look| look.clash(role)).unwrap();
            why_some_are_off(clash, LookPart::Top, &look)
        };
        assert_eq!(
            reason_of(dress),
            "Com elas, a calça some na cor da cadeira."
        );
        let of_the_color_of_the_chair = PersonLook {
            chair: Some(Material::Mint),
            clothes: Top::Tee,
            pants: Material::Denim,
            ..dress
        };
        assert_eq!(
            reason_of(of_the_color_of_the_chair),
            "As peças apagadas somem na cor da cadeira."
        );
    }

    #[test]
    fn every_option_of_a_part_has_its_own_name() {
        let look = PersonLook::of(Role::Implementer(1));
        for part in LookPart::IN_ORDER {
            let options = look.with_each(part);
            let names: HashSet<_> = options
                .iter()
                .map(|option| choice_name(option, part))
                .collect();
            assert_eq!(names.len(), options.len(), "{part:?}");
            assert!(!names.contains(""), "{part:?}");
        }
    }
}
