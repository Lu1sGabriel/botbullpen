//! Which font each text has, and how large it is.
//!
//! There are three uses: what is read, what is a short name (a button, a plate, the title of a part), and the title of a
//! panel or a dialog. What an agent asks to do, a diff and any code have the monospace font of egui, whatever is chosen.
//!
//! A font made of squares is sharp only when each square is a whole number of pixels of the monitor. So its size is not
//! the one that the screen asks for, but the closest one that is sharp, unless that one is too far.
//!
//! This is a study: the program still has the fonts of egui, and only the demonstration puts others here.

use std::sync::Arc;

use bevy::prelude::Resource;
use bevy_egui::egui::{Context, FontDefinitions, FontFamily, FontId, Id, Style, TextStyle};

use super::theme::fonts;

/// The family of the names and of the titles.
pub const GAME_FAMILY: &str = "game";

/// Of the size. With more, a name would not fit in its plate, or would be too small to read: soft edges are better.
const MOST_CHANGE_TO_BE_SHARP: f32 = 0.16;

/// How the size that the screen asks for becomes the one of a font.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Letters {
    /// The letters of each font fill another part of its size.
    pub scale: f32,
    /// For a font made of squares: the size, in pixels of the monitor, at which each square is one pixel.
    pub sharp_at: Option<f32>,
}

impl Letters {
    pub const AS_ASKED: Self = Self {
        scale: 1.0,
        sharp_at: None,
    };

    /// In points.
    fn size(self, asked: f32, pixels_per_point: f32) -> f32 {
        let wanted = asked * self.scale;
        let Some(one_pixel) = self.sharp_at else {
            return wanted;
        };
        let pixels_of_a_square = (wanted * pixels_per_point / one_pixel).round().max(1.0);
        let sharp = pixels_of_a_square * one_pixel / pixels_per_point;
        if (sharp / wanted - 1.0).abs() <= MOST_CHANGE_TO_BE_SHARP {
            sharp
        } else {
            wanted
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sizes {
    pub reading: Letters,
    pub name: Letters,
    pub title: Letters,
}

/// The fonts of the window. The definitions need the family [`GAME_FAMILY`].
#[derive(Resource, Debug, Clone)]
pub struct Lettering {
    pub definitions: FontDefinitions,
    pub sizes: Sizes,
}

impl Default for Lettering {
    fn default() -> Self {
        Self {
            definitions: fonts(),
            sizes: Sizes {
                reading: Letters::AS_ASKED,
                name: Letters::AS_ASKED,
                title: Letters::AS_ASKED,
            },
        }
    }
}

impl Lettering {
    /// Once, before the first text is drawn.
    pub(super) fn install(&self, context: &Context) {
        context.set_fonts(self.definitions.clone());
        context.data_mut(|data| data.insert_temp(id(), self.sizes));
    }
}

/// What is read, from a sentence to a message.
pub(super) fn reading_font(context: &Context, size: f32) -> FontId {
    let size = sizes(context)
        .reading
        .size(size, context.pixels_per_point());
    FontId::new(size, FontFamily::Proportional)
}

/// A button, a plate or the title of a part.
pub(super) fn name_font(context: &Context, size: f32) -> FontId {
    game_font(context, sizes(context).name, size)
}

/// The title of a panel or a dialog.
pub(super) fn title_font(context: &Context, size: f32) -> FontId {
    game_font(context, sizes(context).title, size)
}

/// The size of a letter depends on the scale of the monitor and on the zoom. Tells it once for each change.
pub(super) fn has_a_new_scale(context: &Context) -> bool {
    let scale = context.pixels_per_point().to_bits();
    let id = Id::new("scale of the letters");
    context.data_mut(|data| {
        let last = data.get_temp_mut_or_default::<u32>(id);
        std::mem::replace(last, scale) != scale
    })
}

/// For the texts that only say which style they have.
pub(super) fn fit_the_styles(context: &Context, style: &mut Style) {
    for (name, font) in &mut style.text_styles {
        match name {
            TextStyle::Monospace => {}
            TextStyle::Heading => *font = title_font(context, font.size),
            _ => *font = reading_font(context, font.size),
        }
    }
}

fn game_font(context: &Context, letters: Letters, size: f32) -> FontId {
    let size = letters.size(size, context.pixels_per_point());
    let family = FontFamily::Name(Arc::from(GAME_FAMILY));
    // New fonts are only there in the next frame of egui, and it panics with a family that it does not know.
    let is_there = context.fonts(|fonts| fonts.definitions().families.contains_key(&family));
    let family = if is_there {
        family
    } else {
        FontFamily::Proportional
    };
    FontId::new(size, family)
}

fn sizes(context: &Context) -> Sizes {
    context
        .data(|data| data.get_temp(id()))
        .unwrap_or_else(|| Lettering::default().sizes)
}

fn id() -> Id {
    Id::new("sizes of the letters")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Jersey 10: 1400 units, in squares of 75.
    const SQUARES: Letters = Letters {
        scale: 1.244,
        sharp_at: Some(1400.0 / 75.0),
    };

    #[test]
    fn each_square_is_a_whole_number_of_pixels_when_that_is_close_to_the_size_that_was_asked_for() {
        for pixels_per_point in [1.0, 1.75, 2.0] {
            let pixels = SQUARES.size(15.0, pixels_per_point) * pixels_per_point;
            let square = pixels * 75.0 / 1400.0;
            assert!(
                (square - square.round()).abs() < 0.001,
                "at {pixels_per_point}: {square}"
            );
        }
    }

    /// A name that grows does not fit in its plate anymore.
    #[test]
    fn no_letter_is_much_larger_or_smaller_than_in_the_other_scales() {
        for pixels_per_point in [1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0] {
            for asked in [13.5, 15.0, 20.0] {
                let change = SQUARES.size(asked, pixels_per_point) / (asked * SQUARES.scale);
                assert!(
                    (change - 1.0).abs() <= MOST_CHANGE_TO_BE_SHARP,
                    "{asked} at {pixels_per_point}: {change}"
                );
            }
        }
    }

    #[test]
    fn any_other_font_has_the_size_that_was_asked_for() {
        for pixels_per_point in [1.0, 1.25, 2.0] {
            let size = Letters::AS_ASKED.size(15.0, pixels_per_point);
            assert!((size - 15.0).abs() < f32::EPSILON);
        }
    }
}
