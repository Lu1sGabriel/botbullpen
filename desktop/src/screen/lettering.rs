//! Which font each text has, and how large it is.
//!
//! There are three uses: what is read (Atkinson Hyperlegible Next), what is a short name, such as a button, a plate or the
//! title of a part (Jersey 10), and the title of a panel or a dialog (Jersey 10, larger). What an agent asks to do, a diff
//! and any code have the monospace font of egui.
//!
//! Jersey 10 is made of squares, and is sharp only when each square is a whole number of pixels of the monitor. So its
//! size is not the one that the screen asks for, but the closest one that is sharp, unless that one is too far.

use std::sync::Arc;

use bevy_egui::egui::epaint::text::{FontTweak, VariationCoords};
use bevy_egui::egui::{
    Context, FontData, FontDefinitions, FontFamily, FontId, Id, Style, TextStyle,
};

use super::theme::{TEXT_SIZE, TITLE_SIZE, Tokens};

/// The family of the names and of the titles.
const GAME_FAMILY: &str = "game";
const JERSEY: &str = "Jersey 10";
const ATKINSON: &str = "Atkinson Hyperlegible Next";
/// The file has every weight, from 200 to 800.
const WEIGHT_OF_ATKINSON: f32 = 400.0;

/// The size of Jersey 10, in pixels of the monitor, at which each of its squares is one pixel: 1400 units, in squares of
/// 75.
const ONE_PIXEL_OF_JERSEY: f32 = 1400.0 / 75.0;
/// Of the size. With more, a name would not fit in its plate, or would be too small to read: soft edges are better.
const MOST_CHANGE_TO_BE_SHARP: f32 = 0.16;

/// How the size that the screen asks for becomes the one of a font.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Letters {
    /// The letters of each font fill another part of its size.
    scale: f32,
    /// For a font made of squares: the size, in pixels of the monitor, at which each square is one pixel.
    sharp_at: Option<f32>,
}

/// A row has 1.3 of the size, so the two sizes of the screen have rows of 20 and 18 points, and not of 19.5.
const READING: Letters = Letters {
    scale: 20.0 / 19.5,
    sharp_at: None,
};
const NAME: Letters = Letters {
    scale: ONE_PIXEL_OF_JERSEY / TEXT_SIZE,
    sharp_at: Some(ONE_PIXEL_OF_JERSEY),
};
/// Twice the squares of a name: there is no sharp size between the two.
const TITLE: Letters = Letters {
    scale: 2.0 * ONE_PIXEL_OF_JERSEY / TITLE_SIZE,
    ..NAME
};

impl Letters {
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

/// The two fonts of the program, and after them the ones of egui, for the symbols that they do not have.
///
/// Hack is the last one of what is read too: only it has some of the symbols that an agent writes.
pub(super) fn fonts() -> FontDefinitions {
    const WIDE_COVERAGE: &str = "Hack";
    /// They have no squares, and they would grow together with the letters of Jersey 10.
    const ICONS: [&str; 2] = ["NotoEmoji-Regular", "emoji-icon-font"];

    let mut fonts = FontDefinitions::default();
    let mut reading = fonts
        .families
        .remove(&FontFamily::Proportional)
        .unwrap_or_default();
    reading.push(WIDE_COVERAGE.to_owned());
    fonts
        .font_data
        .insert(ATKINSON.to_owned(), Arc::new(atkinson()));
    reading.insert(0, ATKINSON.to_owned());
    let mut names = reading.clone();
    for name in &mut names {
        let Some(icons) = ICONS.iter().find(|icons| *icons == name) else {
            continue;
        };
        if let Some(data) = fonts.font_data.get(*icons) {
            let mut smaller = FontData::clone(data);
            smaller.tweak.scale /= NAME.scale;
            *name = format!("small {icons}");
            fonts.font_data.insert(name.clone(), Arc::new(smaller));
        }
    }
    fonts
        .font_data
        .insert(JERSEY.to_owned(), Arc::new(jersey()));
    names.insert(0, JERSEY.to_owned());
    fonts.families.insert(FontFamily::Proportional, reading);
    fonts.families.insert(game_family(), names);
    fonts
}

/// Its squares already are on the pixels of the monitor, and any correction would take them out.
fn jersey() -> FontData {
    const FILE: &[u8] = include_bytes!("../../fonts/jersey-10/Jersey10-Regular.ttf");
    FontData::from_static(FILE).tweak(FontTweak {
        hinting: Some(false),
        subpixel_binning: Some(false),
        ..FontTweak::default()
    })
}

fn atkinson() -> FontData {
    const FILE: &[u8] =
        include_bytes!("../../fonts/atkinson-hyperlegible-next/AtkinsonHyperlegibleNext.ttf");
    FontData::from_static(FILE).tweak(FontTweak {
        coords: VariationCoords::new([("wght", WEIGHT_OF_ATKINSON)]),
        ..FontTweak::default()
    })
}

fn game_family() -> FontFamily {
    FontFamily::Name(GAME_FAMILY.into())
}

/// What is read, from a sentence to a message.
pub(super) fn reading_font(context: &Context, size: f32) -> FontId {
    let size = READING.size(size, context.pixels_per_point());
    FontId::new(size, FontFamily::Proportional)
}

/// A button, a plate or the title of a part.
pub(super) fn name_font(context: &Context, size: f32) -> FontId {
    game_font(context, NAME, size)
}

/// The title of a panel or a dialog.
pub(super) fn title_font(context: &Context, size: f32) -> FontId {
    game_font(context, TITLE, size)
}

/// The size of a letter depends on the scale of the monitor and on the zoom, and a title waits for its font. Tells once for
/// each change that the styles have to be dressed again.
pub(super) fn has_other_letters(context: &Context) -> bool {
    let now = (
        context.pixels_per_point().to_bits(),
        knows_the_game_family(context),
    );
    let id = Id::new("what the letters depend on");
    context.data_mut(|data| {
        let last = data.get_temp_mut_or_default::<(u32, bool)>(id);
        std::mem::replace(last, now) != now
    })
}

/// New fonts are only there in the next frame of egui.
fn knows_the_game_family(context: &Context) -> bool {
    context.fonts(|fonts| fonts.definitions().families.contains_key(&game_family()))
}

/// Every widget has from now on the look of this theme, with the letters of this scale.
pub(super) fn dress(context: &Context, tokens: &Tokens) {
    let mut style = tokens.style();
    fit_the_styles(context, &mut style);
    context.set_style_of(tokens.theme.of_egui(), style);
}

/// For the texts that only say which style they have.
fn fit_the_styles(context: &Context, style: &mut Style) {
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
    // egui panics with a family that it does not know.
    let family = if knows_the_game_family(context) {
        game_family()
    } else {
        FontFamily::Proportional
    };
    FontId::new(size, family)
}

#[cfg(test)]
mod tests {
    use bevy_egui::egui::{Color32, RawInput, Ui};

    use super::*;
    use crate::screen::drawn_screen::DrawnScreen;

    #[test]
    fn each_square_is_a_whole_number_of_pixels_when_that_is_close_to_the_size_that_was_asked_for() {
        for pixels_per_point in [1.0, 1.75, 2.0] {
            let pixels = NAME.size(15.0, pixels_per_point) * pixels_per_point;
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
                let change = NAME.size(asked, pixels_per_point) / (asked * NAME.scale);
                assert!(
                    (change - 1.0).abs() <= MOST_CHANGE_TO_BE_SHARP,
                    "{asked} at {pixels_per_point}: {change}"
                );
            }
        }
    }

    #[test]
    fn what_is_read_has_the_size_that_was_asked_for_in_every_scale() {
        for pixels_per_point in [1.0, 1.25, 1.5, 1.75, 2.0] {
            let size = READING.size(15.0, pixels_per_point);
            assert!((size - 15.0).abs() < 0.5, "at {pixels_per_point}: {size}");
        }
    }

    #[test]
    fn each_use_has_its_font_and_code_keeps_the_one_of_egui() {
        let fonts = fonts();
        assert_eq!(fonts.families[&game_family()][0], JERSEY);
        assert_eq!(fonts.families[&FontFamily::Proportional][0], ATKINSON);
        let of_egui = FontDefinitions::default();
        assert_eq!(
            fonts.families[&FontFamily::Monospace],
            of_egui.families[&FontFamily::Monospace]
        );
    }

    /// Another font would draw the letters that are missing, in the middle of a word.
    #[test]
    fn both_fonts_have_every_letter_of_portuguese() {
        const LETTERS: &str =
            "abcdefghijklmnopqrstuvwxyzáàâãéêíóôõúüç0123456789.,:;!?()\"'-–—…“”ºª%/+·•";
        for name in [JERSEY, ATKINSON] {
            let mut alone = fonts();
            for family in alone.families.values_mut() {
                *family = vec![name.to_owned()];
            }
            let context = Context::default();
            context.set_fonts(alone);
            context
                .run_ui(RawInput::default(), |ui| {
                    let font = reading_font(ui.ctx(), 15.0);
                    for letter in format!("{LETTERS}{}", LETTERS.to_uppercase()).chars() {
                        let is_there = ui.fonts_mut(|fonts| {
                            let mut font = fonts.fonts.font(&font.family);
                            font.characters().contains_key(&letter)
                        });
                        assert!(is_there, "{name}: {letter}");
                    }
                })
                .drop_without_applying_deltas();
        }
    }

    /// Next to a letter that is larger in its font, an icon would be larger than the word.
    #[test]
    fn an_icon_has_the_same_size_beside_a_name_and_in_what_is_read() {
        let screen = DrawnScreen::new();
        screen.drawn(|ui: &mut Ui, _: &Tokens| {
            for icon in ["⌛", "▶", "✔", "⏸"] {
                let height = |font| {
                    let galley = ui
                        .painter()
                        .layout_no_wrap(icon.to_owned(), font, Color32::BLACK);
                    galley.mesh_bounds.height()
                };
                let beside_a_name = height(name_font(ui.ctx(), TEXT_SIZE));
                let in_a_sentence = height(reading_font(ui.ctx(), TEXT_SIZE));
                assert!(
                    (beside_a_name / in_a_sentence - 1.0).abs() < 0.12,
                    "{icon}: {beside_a_name} and {in_a_sentence}"
                );
            }
        });
    }
}
