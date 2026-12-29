//! Words from outside of the program: of an agent, of git or a file name.
//!
//! They come already clean ([`CleanText`](crate::clean_text::CleanText)), and are drawn only as text, visibly
//! apart from the words of the program: no link, image or command.

use std::borrow::Cow;

use bevy_egui::egui::{Context, Frame, Label, Margin, Stroke, TextStyle, Ui};

use super::theme::Tokens;
use crate::clean_text::CleanMessage;

const EMOJI_SELECTOR: char = '\u{fe0f}';

/// Draws words from outside in a box of their own.
///
/// It looks at every character and lays out every line, so a long text is only given in parts: the ones that
/// can be seen.
pub fn agent_text(ui: &mut Ui, text: &str, tokens: &Tokens) {
    Frame::new()
        .fill(tokens.outside)
        .stroke(Stroke::new(1.0, tokens.outside_edge))
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ui.visuals_mut().override_text_color = Some(tokens.ink);
            ui.add(Label::new(drawable(ui.ctx(), text)).wrap());
        });
}

/// Draws words of the program, and then the ones from outside that they are about.
pub(super) fn clean_message(ui: &mut Ui, message: &CleanMessage, tokens: &Tokens) {
    ui.add(Label::new(message.text()).wrap());
    if let Some(quote) = message.quote() {
        agent_text(ui, quote.as_str(), tokens);
    }
}

/// The text with the code of each character that the fonts of the window do not have, which would appear as an
/// empty square.
#[must_use]
pub fn drawable<'a>(context: &Context, text: &'a str) -> Cow<'a, str> {
    if text.is_ascii() {
        return Cow::Borrowed(text);
    }
    let font = TextStyle::Body.resolve(&context.global_style());
    context.fonts_mut(|fonts| {
        let mut font = fonts.fonts.font(&font.family);
        // `has_glyph` alone is not enough: it also says no for each character of the font that has the empty
        // square, where many symbols are.
        let mut is_drawn = |character: char| {
            // Every font has them, and almost all of a long text is made of them.
            character.is_ascii()
                || font.has_glyph(character)
                || font.characters().contains_key(&character)
        };
        if text.chars().all(&mut is_drawn) {
            return Cow::Borrowed(text);
        }
        let mut shown = String::with_capacity(text.len());
        for character in text.chars() {
            if character == EMOJI_SELECTOR {
                // It only asks for the colored form of the symbol before it, which these fonts do not have.
                // What the user approves never has one: it is already a code there.
            } else if is_drawn(character) {
                shown.push(character);
            } else {
                shown.extend(character.escape_unicode());
            }
        }
        Cow::Owned(shown)
    })
}

#[cfg(test)]
mod tests {
    use bevy_egui::egui::RawInput;

    use super::*;
    use crate::screen::lettering::fonts;

    fn drawn(text: &str) -> String {
        let context = Context::default();
        context.set_fonts(fonts());
        let mut result = String::new();
        context
            .run_ui(RawInput::default(), |ui| {
                result = drawable(ui.ctx(), text).into_owned();
            })
            .drop_without_applying_deltas();
        result
    }

    #[test]
    fn a_character_that_the_font_lacks_becomes_its_code() {
        assert_eq!(drawn("olá 漢 fim"), "olá \\u{6f22} fim");
        assert_eq!(drawn("\u{3000}"), "\\u{3000}");
    }

    #[test]
    fn what_the_fonts_have_stays() {
        let text = "Ação: “ótimo” — é isso…\n    → ✔ ✖ ⚠ 🚀 ❤ ◻ └── Привет";
        assert_eq!(drawn(text), text);
    }

    /// `⚠` and `⚠` with the selector are the same drawing here, and agents write the second one all the time.
    #[test]
    fn a_color_that_the_font_lacks_is_not_a_code() {
        assert_eq!(drawn("⚠\u{fe0f} cuidado"), "⚠ cuidado");
    }
}
