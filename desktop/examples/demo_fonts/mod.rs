//! The options of the study of the fonts, for `--fonts`. The files are read when the demonstration opens, and none of them
//! is in the program: `--fonts-from` tells their folder.

use std::fs;
use std::io;
use std::path::Path;
use std::sync::Arc;

use bevy_egui::egui::epaint::text::{FontTweak, VariationCoords};
use bevy_egui::egui::{FontData, FontDefinitions, FontFamily};
use botbullpen_desktop::screen::{GAME_FAMILY, Lettering, Letters, Sizes, fonts};

/// The size of the letters of Jersey 10 at which each square of them is one pixel: 1400 units, in squares of 75.
const JERSEY_PIXEL: f32 = 1400.0 / 75.0;
/// The one of Pixelify Sans: about 11 squares in its size.
const PIXELIFY_PIXEL: f32 = 11.0;
/// Its rows have 1.3 of its size. So the two sizes of the screen have rows of 20 and 18 points, and not of 19.5.
const ATKINSON: Letters = Letters {
    scale: 20.0 / 19.5,
    sharp_at: None,
};
/// Of the size that the screen asks for the common texts.
const TEXT_SIZE: f32 = 15.0;
/// The same, for the title of a panel.
const TITLE_SIZE: f32 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontOption {
    /// The fonts of egui.
    Today,
    /// Jersey 10 with Atkinson Hyperlegible Next.
    A,
    /// Pixelify Sans with Nunito.
    B,
    /// Jersey 10 for everything but code.
    C,
}

impl FontOption {
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "hoje" => Some(Self::Today),
            "a" => Some(Self::A),
            "b" => Some(Self::B),
            "c" => Some(Self::C),
            _ => None,
        }
    }

    pub fn read(self, folder: &Path) -> io::Result<Lettering> {
        let jersey = Letters {
            scale: JERSEY_PIXEL / TEXT_SIZE,
            sharp_at: Some(JERSEY_PIXEL),
        };
        // Twice the squares of a name: there is no sharp size between the two.
        let large_jersey = Letters {
            scale: 2.0 * JERSEY_PIXEL / TITLE_SIZE,
            ..jersey
        };
        let (game, reading, sizes) = match self {
            Self::Today => return Ok(Lettering::default()),
            Self::A => (
                squares("jersey10/Jersey10-Regular.ttf"),
                Some(outlines(
                    "atkinsonhyperlegiblenext/AtkinsonHyperlegibleNext.ttf",
                    400.0,
                )),
                Sizes {
                    reading: ATKINSON,
                    name: jersey,
                    title: large_jersey,
                },
            ),
            Self::B => {
                let pixelify = Letters {
                    scale: 1.07,
                    sharp_at: None,
                };
                let title = Letters {
                    scale: 1.1,
                    sharp_at: Some(PIXELIFY_PIXEL),
                };
                (
                    outlines("pixelifysans/PixelifySans.ttf", 500.0),
                    Some(outlines("nunito/Nunito.ttf", 500.0)),
                    Sizes {
                        reading: Letters::AS_ASKED,
                        name: pixelify,
                        title,
                    },
                )
            }
            Self::C => (
                squares("jersey10/Jersey10-Regular.ttf"),
                None,
                Sizes {
                    reading: jersey,
                    name: jersey,
                    title: large_jersey,
                },
            ),
        };

        let mut definitions = fonts();
        let mut put_first =
            |name: &str, (file, tweak): (&str, FontTweak), families: &[FontFamily]| {
                // As the ones inside of a program: they stay in one place, and nobody makes a copy of them.
                let bytes: &'static [u8] = fs::read(folder.join(file))?.leak();
                let font = FontData::from_static(bytes).tweak(tweak);
                definitions
                    .font_data
                    .insert(name.to_owned(), Arc::new(font));
                for family in families {
                    if let Some(fonts) = definitions.families.get_mut(family) {
                        fonts.insert(0, name.to_owned());
                    }
                }
                io::Result::Ok(())
            };
        let names = FontFamily::Name(GAME_FAMILY.into());
        if let Some(reading) = reading {
            put_first("game", game, &[names])?;
            put_first("reading", reading, &[FontFamily::Proportional])?;
        } else {
            put_first("game", game, &[names, FontFamily::Proportional])?;
        }
        if sizes.name == jersey {
            // They have no squares, and they would grow together with the letters.
            for icons in ["NotoEmoji-Regular", "emoji-icon-font"] {
                make_smaller(&mut definitions, icons, 1.0 / jersey.scale);
            }
        }
        Ok(Lettering { definitions, sizes })
    }
}

/// Only among the names. The bytes are the same ones.
fn make_smaller(definitions: &mut FontDefinitions, font: &str, by: f32) {
    let names = FontFamily::Name(GAME_FAMILY.into());
    let Some(data) = definitions.font_data.get(font) else {
        return;
    };
    let mut smaller = FontData::clone(data);
    smaller.tweak.scale *= by;
    let its_name = format!("small {font}");
    let families = definitions.families.get_mut(&names);
    for name in families.into_iter().flatten() {
        if name == font {
            name.clone_from(&its_name);
        }
    }
    definitions.font_data.insert(its_name, Arc::new(smaller));
}

/// Its squares already are on the pixels of the monitor, and any correction would take them out.
fn squares(file: &str) -> (&str, FontTweak) {
    let tweak = FontTweak {
        hinting: Some(false),
        subpixel_binning: Some(false),
        ..FontTweak::default()
    };
    (file, tweak)
}

fn outlines(file: &str, weight: f32) -> (&str, FontTweak) {
    let tweak = FontTweak {
        coords: VariationCoords::new([("wght", weight)]),
        ..FontTweak::default()
    };
    (file, tweak)
}
