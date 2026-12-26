//! The look of an old game for everything around the office: thick straight lines, a step instead of a round corner, and
//! buttons that sink.

use bevy_egui::egui::text::{LayoutJob, TextFormat};
use bevy_egui::egui::{
    Align, Align2, Color32, CursorIcon, FontId, Painter, Pos2, Rect, Response, Sense, Shape, Ui,
    Vec2, Widget, WidgetInfo, WidgetType, vec2,
};

use super::theme::{ButtonColors, SMALL_TEXT_SIZE, TEXT_SIZE, Tokens};

/// How thick each line is, in points.
const LINE: f32 = 2.0;
/// The thickness of a frame, on each side.
pub(super) const FRAME_WIDTH: f32 = 2.0 * LINE;

/// The colors of a frame, from the outside to the inside.
#[derive(Debug, Clone, Copy)]
pub(super) struct FrameColors {
    pub(super) outline: Color32,
    pub(super) edge: Color32,
    pub(super) fill: Color32,
}

/// Two lines around the inside. It is one shape, so that a dialog can put it behind what was already drawn.
pub(super) fn pixel_frame(painter: &Painter, area: Rect, colors: FrameColors) -> Shape {
    let line = line_of(painter);
    let mut shapes = Vec::from(without_corners(area, line, colors.outline));
    shapes.extend(without_corners(area.shrink(line), line, colors.edge));
    shapes.push(filled(area.shrink(2.0 * line), colors.fill));
    Shape::Vec(shapes)
}

/// The tail of a balloon that has this frame: steps that go down to `point`, below the frame and as near to its middle as
/// the corners allow. The two lines of the frame go around it, so it is drawn after the frame.
pub(super) fn tail_of_a_frame(
    painter: &Painter,
    area: Rect,
    point: Pos2,
    colors: FrameColors,
) -> Shape {
    /// Half of the width of each step with everything, in lines.
    const STEPS: [f32; 4] = [4.0, 3.0, 2.0, 1.0];
    let line = line_of(painter);
    let farthest = 2.0 * line + STEPS[0] * line;
    let x = point
        .x
        .clamp(area.left() + farthest, area.right() - farthest);
    // Longer steps when the point is farther.
    let height = ((point.y - area.bottom()) / 4.0).max(line);
    let layer = |lines_around: f32, color| {
        let mut top = area.bottom() - lines_around.max(1.0) * line;
        let mut bottom = area.bottom();
        STEPS.map(|step| {
            bottom += height;
            let half = (step - lines_around).max(0.0) * line;
            let row = Rect::from_x_y_ranges(x - half..=x + half, top..=bottom);
            top = bottom;
            filled(row, color)
        })
    };
    let layers = [
        layer(0.0, colors.outline),
        layer(1.0, colors.edge),
        layer(2.0, colors.fill),
    ];
    let rows = layers.into_iter().flatten();
    Shape::Vec(
        rows.filter(|row| row.visual_bounding_rect().is_positive())
            .collect(),
    )
}

/// Makes the straight corners of something of egui into steps, with the color that is behind it.
pub(super) fn cut_corners(painter: &Painter, area: Rect, behind: Color32) {
    let size = Vec2::splat(line_of(painter));
    let corners = [
        Align2::LEFT_TOP,
        Align2::RIGHT_TOP,
        Align2::LEFT_BOTTOM,
        Align2::RIGHT_BOTTOM,
    ]
    .map(|corner| filled(corner.align_size_within_rect(size, area), behind));
    painter.add(Shape::Vec(corners.into()));
}

/// The same as [`border_of_a_bar`], at the left of a panel.
pub(super) fn border_of_a_panel(painter: &Painter, panel: Rect, tokens: &Tokens) {
    let line = line_of(painter);
    let dark = panel.with_max_x(panel.left() + line);
    painter.add(filled(dark, tokens.outline));
    let material = dark.translate(vec2(line, 0.0));
    painter.add(filled(material, tokens.edge));
}

/// The border between a bar and the office: a line of the material and a dark one, on the side of the office.
pub(super) fn border_of_a_bar(painter: &Painter, bar: Rect, side: Align, tokens: &Tokens) {
    let line = line_of(painter);
    let (dark, material) = if side == Align::Max {
        (
            bar.with_min_y(bar.bottom() - line),
            Rect::from_x_y_ranges(
                bar.x_range(),
                bar.bottom() - 2.0 * line..=bar.bottom() - line,
            ),
        )
    } else {
        (
            bar.with_max_y(bar.top() + line),
            Rect::from_x_y_ranges(bar.x_range(), bar.top() + line..=bar.top() + 2.0 * line),
        )
    };
    painter.add(filled(dark, tokens.outline));
    painter.add(filled(material, tokens.edge));
}

/// The same number of pixels of the monitor everywhere, or the steps would have different sizes.
fn line_of(painter: &Painter) -> f32 {
    let pixels_per_point = painter.pixels_per_point();
    (LINE * pixels_per_point).round().max(1.0) / pixels_per_point
}

fn without_corners(area: Rect, step: f32, color: Color32) -> [Shape; 2] {
    [
        filled(area.shrink2(vec2(step, 0.0)), color),
        filled(area.shrink2(vec2(0.0, step)), color),
    ]
}

fn filled(area: Rect, color: Color32) -> Shape {
    Shape::rect_filled(area, 0, color)
}

/// A key that is higher than the bar, and goes down while it is pressed. It is a widget of egui as any other, for the
/// keyboard and the screen reader.
pub(super) struct PixelButton<'a> {
    text: &'a str,
    /// What the screen reader says, when it is not the text.
    name: Option<&'a str>,
    colors: ButtonColors,
    tokens: &'a Tokens,
    text_size: f32,
    padding: Vec2,
    /// The whole place, and then the text goes to a second line where it has to.
    place: Option<Vec2>,
    is_selected: bool,
    /// Flat, and it never sinks.
    is_still: bool,
    sense: Sense,
}

impl<'a> PixelButton<'a> {
    pub(super) fn new(text: &'a str, tokens: &'a Tokens) -> Self {
        Self {
            text,
            name: None,
            colors: tokens.common,
            tokens,
            text_size: TEXT_SIZE,
            padding: vec2(12.0, 6.0),
            place: None,
            is_selected: false,
            is_still: false,
            sense: Sense::click(),
        }
    }

    pub(super) fn colors(self, colors: ButtonColors) -> Self {
        Self { colors, ..self }
    }

    pub(super) fn name(self, name: &'a str) -> Self {
        Self {
            name: Some(name),
            ..self
        }
    }

    /// For a tab, and for what is beside one.
    pub(super) fn small(self) -> Self {
        self.text_size(SMALL_TEXT_SIZE).padding(vec2(8.0, 5.0))
    }

    pub(super) fn text_size(self, text_size: f32) -> Self {
        Self { text_size, ..self }
    }

    pub(super) fn padding(self, padding: Vec2) -> Self {
        Self { padding, ..self }
    }

    pub(super) fn fills(self, place: Vec2) -> Self {
        Self {
            place: Some(place),
            ..self
        }
    }

    pub(super) fn selected(self, is_selected: bool) -> Self {
        Self {
            is_selected,
            ..self
        }
    }

    /// The sober one, for what has to be decided with calm.
    pub(super) fn still(self) -> Self {
        Self {
            is_still: true,
            ..self
        }
    }

    /// It takes no focus and answers to no click of egui: who draws it follows the mouse.
    pub(super) fn without_clicks(self) -> Self {
        Self {
            sense: Sense::hover(),
            ..self
        }
    }

    /// Without drawing it, for a bar to keep its place.
    pub(super) fn width(&self, ui: &Ui) -> f32 {
        ui.painter().layout_job(self.job()).size().x + 2.0 * self.padding.x
    }

    fn job(&self) -> LayoutJob {
        let format = TextFormat::simple(FontId::proportional(self.text_size), self.colors.ink);
        let mut job = LayoutJob::single_section(self.text.to_owned(), format);
        job.halign = Align::Center;
        if let Some(place) = self.place {
            job.wrap.max_width = place.x - 2.0 * self.padding.x;
        }
        job
    }
}

impl Widget for PixelButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let text = ui.painter().layout_job(self.job());
        let size = self.place.unwrap_or_else(|| {
            let least = ui.spacing().interact_size.y;
            let size = text.size() + 2.0 * self.padding;
            vec2(size.x, size.y.max(least))
        });
        let (area, response) = ui.allocate_exact_size(size, self.sense);
        response.widget_info(|| {
            let name = self.name.unwrap_or(self.text);
            if self.is_selected {
                WidgetInfo::selected(WidgetType::Button, ui.is_enabled(), true, name)
            } else {
                WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), name)
            }
        });
        if !ui.is_rect_visible(area) {
            return response;
        }

        let mut painter = ui.painter().clone();
        let line = line_of(&painter);
        if !ui.is_enabled() {
            // egui would make it translucent, and what is behind, maybe the city, would mix with the text.
            painter.set_opacity(1.0);
            let tokens = self.tokens;
            let edge = tokens.field_edge.lerp_to_gamma(tokens.panel, 0.5);
            let mut shapes = Vec::from(without_corners(area, line, edge));
            shapes.push(filled(area.shrink(line), tokens.panel));
            painter.add(Shape::Vec(shapes));
            let position = Align2::CENTER_CENTER.anchor_size(area.center(), text.size());
            painter.galley_with_override_text_color(
                position.center_top(),
                text,
                tokens.ink_disabled,
            );
            return response;
        }
        let is_down = response.is_pointer_button_down_on() || self.is_selected;
        let fill = if response.hovered() || is_down {
            self.colors.hovered
        } else {
            self.colors.fill
        };
        let outline = if response.has_focus() {
            self.tokens.focus
        } else {
            self.tokens.field_edge
        };
        let mut shapes = Vec::from(without_corners(area, line, outline));
        let mut face = area.shrink(line);
        if response.has_focus() {
            // Thicker, because a color alone is easy to miss.
            shapes.push(filled(face, outline));
            face = face.shrink(line / 2.0);
        }
        let (shade, light) = (
            fill.lerp_to_gamma(Color32::BLACK, 0.28),
            fill.lerp_to_gamma(Color32::WHITE, 0.35),
        );
        shapes.push(filled(face, if self.is_still { fill } else { shade }));
        if self.is_still {
            // Without the light and the shade.
        } else if is_down {
            // Only its shadow is left at the top.
            shapes.push(filled(face.with_min_y(face.top() + line), fill));
        } else {
            let top = face.with_max_y(face.bottom() - line);
            shapes.push(filled(top, light));
            shapes.push(filled(top.with_min_y(top.top() + line), fill));
        }
        painter.add(Shape::Vec(shapes));

        let sunk = if is_down && !self.is_still { line } else { 0.0 };
        let position = Align2::CENTER_CENTER.anchor_size(area.center(), text.size());
        // A centered text counts from its middle.
        painter.galley(
            position.center_top() + vec2(0.0, sunk),
            text,
            self.colors.ink,
        );
        response.on_hover_cursor(CursorIcon::PointingHand)
    }
}

#[cfg(test)]
mod tests {
    use bevy_egui::egui::Key;

    use super::*;
    use crate::screen::drawn_screen::DrawnScreen;

    /// It is drawn by us, so what egui gives to every button has to be asked again.
    #[test]
    fn it_is_a_button_for_the_mouse_and_for_the_keyboard() {
        let screen = DrawnScreen::new();
        let mut clicks = 0;
        let mut draw = |ui: &mut Ui, tokens: &Tokens| {
            if ui.add(PixelButton::new("Salvar", tokens)).clicked() {
                clicks += 1;
            }
        };
        let place = screen.drawn(&mut draw).place_of("Salvar").unwrap();
        screen.click(place.center(), &mut draw);
        screen.press(Key::Tab, &mut draw);
        screen.press(Key::Enter, &mut draw);
        assert_eq!(clicks, 2);
    }

    #[test]
    fn a_disabled_one_does_nothing() {
        let screen = DrawnScreen::new();
        let mut clicks = 0;
        let mut draw = |ui: &mut Ui, tokens: &Tokens| {
            let button = PixelButton::new("Salvar", tokens);
            if ui.add_enabled(false, button).clicked() {
                clicks += 1;
            }
        };
        let place = screen.drawn(&mut draw).place_of("Salvar").unwrap();
        screen.click(place.center(), &mut draw);
        screen.press(Key::Tab, &mut draw);
        screen.press(Key::Enter, &mut draw);
        assert_eq!(clicks, 0);
    }
}
