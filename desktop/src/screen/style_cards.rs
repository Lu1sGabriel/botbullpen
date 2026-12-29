//! The styles of the office to choose from, each one with a small picture of it.

use bevy_egui::egui::{
    Color32, ColorImage, CursorIcon, Id, Image, Sense, TextureFilter, TextureHandle,
    TextureOptions, Ui, Vec2, vec2,
};

use super::panel_parts::add_button;
use super::pixel_frame::{FRAME_WIDTH, FrameColors, PixelButton, pixel_frame};
use super::theme::Tokens;
use crate::office_style::OfficeStyle;
use crate::pixel_art::{PAIR, PixelImage, style_sample};
use crate::texts;

const HEIGHT_OF_A_NAME: f32 = 32.0;
const GAP: f32 = 6.0;

/// Gives another one when the user chooses it, with a click on the picture or with the button below it. Only the button
/// takes the focus of the keyboard: the two do the same.
pub(super) fn one_of_the_styles(
    ui: &mut Ui,
    chosen: OfficeStyle,
    tokens: &Tokens,
) -> Option<OfficeStyle> {
    let mut another = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(GAP);
        for style in OfficeStyle::ALL {
            let is_chosen = style == chosen;
            if card(ui, style, is_chosen, tokens) && !is_chosen {
                another = Some(style);
            }
        }
    });
    another
}

/// Whether it was clicked.
fn card(ui: &mut Ui, style: OfficeStyle, is_chosen: bool, tokens: &Tokens) -> bool {
    let sample = sample_of(ui, style);
    // A whole number of pixels of the monitor for each pair of the art, as in the office.
    let pixels_per_point = ui.pixels_per_point();
    #[expect(clippy::cast_precision_loss, reason = "it is a small number")]
    let pairs = sample.size_vec2() / PAIR as f32;
    let picture = pairs * pixels_per_point.round().max(1.0) / pixels_per_point;
    let frame = picture + Vec2::splat(2.0 * FRAME_WIDTH);
    let whole = vec2(frame.x, frame.y + GAP + HEIGHT_OF_A_NAME);
    ui.allocate_ui(whole, |ui| {
        ui.vertical(|ui| {
            let (area, response) = ui.allocate_exact_size(frame, Sense::CLICK);
            let edge = if is_chosen || response.hovered() {
                tokens.focus
            } else {
                tokens.edge
            };
            let colors = FrameColors {
                outline: tokens.outline,
                edge,
                fill: tokens.panel,
            };
            ui.painter().add(pixel_frame(ui.painter(), area, colors));
            Image::new(&sample).paint_at(ui, area.shrink(FRAME_WIDTH));
            let is_picture_clicked = response.on_hover_cursor(CursorIcon::PointingHand).clicked();
            let button = PixelButton::new(name_of(style), tokens)
                .selected(is_chosen)
                .fills(vec2(frame.x, HEIGHT_OF_A_NAME));
            add_button(ui, button).clicked() || is_picture_clicked
        })
        .inner
    })
    .inner
}

fn name_of(style: OfficeStyle) -> &'static str {
    match style {
        OfficeStyle::Startup => texts::STARTUP_STYLE,
        OfficeStyle::Corporate => texts::CORPORATE_STYLE,
        OfficeStyle::GamerStudio => texts::GAMER_STYLE,
    }
}

/// Painted when the panel opens for the first time, and then kept by egui.
fn sample_of(ui: &Ui, style: OfficeStyle) -> TextureHandle {
    let id = Id::new(("sample of a style", style));
    if let Some(texture) = ui.data(|data| data.get_temp::<TextureHandle>(id)) {
        return texture;
    }
    let texture = texture_of(ui, name_of(style), &style_sample(style));
    ui.data_mut(|data| data.insert_temp(id, texture.clone()));
    texture
}

/// For a picture of the art that is seen with a whole number of pixels of the monitor for each pair.
pub(super) fn texture_of(ui: &Ui, name: &str, picture: &PixelImage) -> TextureHandle {
    let pixels = picture.rgba.as_chunks::<4>().0.iter();
    let image = ColorImage::new(
        [picture.width as usize, picture.height as usize],
        pixels
            .map(|[red, green, blue, opacity]| {
                Color32::from_rgba_unmultiplied(*red, *green, *blue, *opacity)
            })
            .collect(),
    );
    let options = TextureOptions {
        // In a monitor without scale each pixel has a whole pair, and this is the middle of it.
        minification: TextureFilter::Linear,
        ..TextureOptions::NEAREST
    };
    ui.ctx().load_texture(name, image, options)
}
