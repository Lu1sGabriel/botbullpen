//! The look of an old game for everything around the office: thick straight lines, a step instead of a round corner, and
//! buttons that sink.

use bevy_egui::egui::emath::GuiRounding;
use bevy_egui::egui::emath::easing::quadratic_out;
use bevy_egui::egui::text::{LayoutJob, TextFormat};
use bevy_egui::egui::{
    Align, Align2, Color32, CursorIcon, Id, Painter, Pos2, Rect, Response, Sense, Shape, Ui, Vec2,
    Widget, WidgetInfo, WidgetType, vec2,
};

use super::lettering::name_font;
use super::moved_drawing::left_to_go;
use super::theme::{
    BUTTON_ANSWERS, ButtonColors, NEW_BUTTON_LIGHTS_UP, SMALL_TEXT_SIZE, TEXT_SIZE, Tokens,
};

/// How thick each line is, in points.
const LINE: f32 = 2.0;
/// The thickness of a frame, on each side. Where a point has a part of a pixel, the frame is two of [`line_of`], which may be
/// a little more.
pub(super) const FRAME_WIDTH: f32 = 2.0 * LINE;

/// One step of a tail.
struct Step {
    /// Half of its width with everything, in lines.
    half: f32,
    /// In the shortest tail, in lines. The ones without a height are only for a longer one.
    height: f32,
    /// How much of what is longer than the shortest tail it gets.
    share: f32,
}

/// The last two have no space for the color of the inside, so they are always short: longer, they would be a dark stick.
const STEPS_OF_A_TAIL: [Step; 6] = [
    Step::new(4.0, 1.0, 0.25),
    Step::new(3.5, 0.0, 0.25),
    Step::new(3.0, 1.0, 0.25),
    Step::new(2.5, 0.0, 0.25),
    Step::new(2.0, 1.0, 0.0),
    Step::new(1.0, 1.0, 0.0),
];
/// The shortest tail, in lines.
pub(super) const SHORTEST_TAIL: f32 = 4.0;
/// How wide a frame with a tail is at least, in lines, for the tail to be between its corners.
pub(super) const LEAST_WIDTH_WITH_A_TAIL: f32 = 2.0 * (2.0 + STEPS_OF_A_TAIL[0].half);

impl Step {
    const fn new(half: f32, height: f32, share: f32) -> Self {
        Self {
            half,
            height,
            share,
        }
    }
}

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
    let line = line_of(painter);
    let pixels_per_point = painter.pixels_per_point();
    let farthest = LEAST_WIDTH_WITH_A_TAIL / 2.0 * line;
    // Not with `clamp`, which panics in a frame that is narrower than the tail.
    let x = point
        .x
        .min(area.right() - farthest)
        .max(area.left() + farthest)
        .round_to_pixels(pixels_per_point);
    let longer = (point.y - area.bottom() - SHORTEST_TAIL * line).max(0.0);
    let in_pixels = |points: f32| points.round_to_pixels(pixels_per_point);
    let layer = |lines_around: f32, color| {
        let mut top = area.bottom() - lines_around.max(1.0) * line;
        let mut bottom = area.bottom();
        STEPS_OF_A_TAIL.map(|step| {
            bottom += in_pixels(step.height * line + step.share * longer);
            let half = (in_pixels(step.half * line) - lines_around * line).max(0.0);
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
pub(super) fn line_of(painter: &Painter) -> f32 {
    let pixels_per_point = painter.pixels_per_point();
    (LINE * pixels_per_point).round().max(1.0) / pixels_per_point
}

/// A part of a pixel would blur the straight lines.
fn in_pixels(painter: &Painter, length: f32) -> f32 {
    let pixels_per_point = painter.pixels_per_point();
    (length * pixels_per_point).round() / pixels_per_point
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
    least_width: f32,
    is_selected: bool,
    /// Flat, and it never sinks.
    is_still: bool,
    lights_up_when_new: bool,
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
            least_width: 0.0,
            is_selected: false,
            is_still: false,
            lights_up_when_new: false,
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

    /// So that another text does not move what is beside it.
    pub(super) fn least_width(self, least_width: f32) -> Self {
        Self {
            least_width,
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

    /// In the first moment it has the color that the mouse gives.
    pub(super) fn lights_up_when_new(self) -> Self {
        Self {
            lights_up_when_new: true,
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
        ui.painter().layout_job(self.job(ui)).size().x + 2.0 * self.padding.x
    }

    fn job(&self, ui: &Ui) -> LayoutJob {
        let format = TextFormat::simple(name_font(ui.ctx(), self.text_size), self.colors.ink);
        let mut job = LayoutJob::single_section(self.text.to_owned(), format);
        job.halign = Align::Center;
        if let Some(place) = self.place {
            job.wrap.max_width = place.x - 2.0 * self.padding.x;
        }
        job
    }
}

impl PixelButton<'_> {
    /// How much of the color of the mouse it has, how far down it is, and how far down its words are, each from 0 to 1. It
    /// goes down in the same frame as the finger: only the way back takes its time. The words follow only the finger: the
    /// ones of who is chosen stay in line with the others.
    fn how_far(&self, ui: &Ui, response: &Response) -> [f32; 3] {
        let time = if self.is_still {
            0.0
        } else {
            self.tokens.time_of(BUTTON_ANSWERS)
        };
        let animate = |name: &str, is_so: bool, time: f32| {
            let id = response.id.with(name);
            ui.ctx()
                .animate_bool_with_time_and_easing(id, is_so, time, quadratic_out)
        };
        let lit = animate("lit", response.hovered(), time);
        let lit = if self.lights_up_when_new {
            lit.max(self.light_when_new(ui))
        } else {
            lit
        };
        let is_pressed = response.is_pointer_button_down_on();
        let down = |name, is_down| animate(name, is_down, if is_down { 0.0 } else { time });
        [
            lit,
            down("down", is_pressed || self.is_selected),
            down("words down", is_pressed),
        ]
    }
}

impl PixelButton<'_> {
    /// From 1 to 0, since the first frame after one without it.
    fn light_when_new(&self, ui: &Ui) -> f32 {
        let (now, frame) = (ui.input(|input| input.time), ui.ctx().cumulative_pass_nr());
        let came = ui.data_mut(|data| {
            // Another button may have been in the same place.
            let id = Id::new(("came", self.text));
            let (last_frame, came) = data.get_temp_mut_or(id, (0, now));
            if *last_frame + 1 < frame {
                *came = now;
            }
            *last_frame = frame;
            *came
        });
        left_to_go(
            ui,
            came,
            self.tokens.time_of(NEW_BUTTON_LIGHTS_UP),
            quadratic_out,
        )
    }
}

impl Widget for PixelButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let text = ui.painter().layout_job(self.job(ui));
        let size = self.place.unwrap_or_else(|| {
            let least = ui.spacing().interact_size.y;
            let size = text.size() + 2.0 * self.padding;
            vec2(size.x.max(self.least_width), size.y.max(least))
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
        let [lit, down, words_down] = self.how_far(ui, &response);
        let fill = self
            .colors
            .fill
            .lerp_to_gamma(self.colors.hovered, lit)
            .lerp_to_gamma(self.colors.down, down);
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
        } else {
            // The higher it is, the more of its side is seen below. Down, only its shadow is left at the top.
            let sunk = in_pixels(&painter, line * down);
            let key = face
                .with_min_y(face.top() + sunk)
                .with_max_y(face.bottom() - (line - sunk));
            shapes.push(filled(key, light.lerp_to_gamma(fill, down)));
            shapes.push(filled(key.with_min_y(key.top() + line - sunk), fill));
        }
        painter.add(Shape::Vec(shapes));

        let sunk = in_pixels(
            &painter,
            if self.is_still {
                0.0
            } else {
                line * words_down
            },
        );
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
    use bevy_egui::egui::{Event, Key, Modifiers, PointerButton, pos2};

    use super::*;
    use crate::screen::drawn_screen::DrawnScreen;

    /// Also of a frame that is too narrow for it, and with the point far to a side: it stays inside, and it never gets
    /// wider on the way to the point.
    #[test]
    fn the_tail_of_a_frame_fits_at_every_scale() {
        let mut screen = DrawnScreen::new();
        for scale in [0.2, 1.0, 1.25, 1.3, 1.5, 1.75, 2.0, 2.25, 2.5, 3.0, 4.2] {
            screen.scale = scale;
            for width in [1.0, 20.0, 26.0, 30.0, 140.0] {
                for (x, height) in [(-900.0, 8.0), (0.3, 8.0), (13.0, 70.0), (900.0, -5.0)] {
                    screen.frame(Vec::new(), |ui, tokens| {
                        let colors = FrameColors {
                            outline: tokens.outline,
                            edge: tokens.edge,
                            fill: tokens.panel,
                        };
                        let area = Rect::from_min_size(Pos2::ZERO, vec2(width, 30.0));
                        let point = pos2(x, area.bottom() + height);
                        let tail = tail_of_a_frame(ui.painter(), area, point, colors);
                        let Shape::Vec(rows) = tail else {
                            panic!("it has rows");
                        };
                        let rows: Vec<Rect> =
                            rows.iter().map(Shape::visual_bounding_rect).collect();
                        // The outline comes first, and the next color begins wide again.
                        let steps = rows
                            .windows(2)
                            .take_while(|pair| pair[1].width() <= pair[0].width())
                            .count();
                        assert!(steps >= 3, "{steps}");
                        let line = line_of(ui.painter());
                        assert!((rows[steps].width() - 2.0 * line).abs() < 0.01);
                        assert!(rows[steps].height() < 1.5 * line);
                        let all = rows.iter().copied().fold(Rect::NOTHING, Rect::union);
                        if width >= LEAST_WIDTH_WITH_A_TAIL * line {
                            assert!(area.x_range().contains(all.left()), "{all} in {area}");
                            assert!(area.x_range().contains(all.right()), "{all} in {area}");
                        }
                    });
                }
            }
        }
    }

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

    /// The one that is chosen is down for the whole time, and a word out of the line would look like a mistake.
    #[test]
    fn the_words_of_a_chosen_one_stay_in_line_with_the_others() {
        for scale in [1.0, 1.25, 1.5, 1.75] {
            let mut screen = DrawnScreen::new();
            screen.scale = scale;
            let mut draw = |ui: &mut Ui, tokens: &Tokens| {
                ui.horizontal(|ui| {
                    ui.add(PixelButton::new("Claro", tokens));
                    ui.add(PixelButton::new("Clara", tokens).selected(true));
                });
            };
            let drawn = screen.drawn(&mut draw);
            let [other, chosen] = ["Claro", "Clara"].map(|name| drawn.place_of(name).unwrap());
            assert!((other.top() - chosen.top()).abs() < 0.01, "{scale}");

            // With the finger on it, everything goes down.
            let finger = Event::PointerButton {
                pos: other.center(),
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            };
            screen.frame(vec![Event::PointerMoved(other.center())], &mut draw);
            screen.frame(vec![finger], &mut draw);
            let pressed = screen.frame(Vec::new(), &mut draw);
            assert!(pressed.place_of("Claro").unwrap().top() > other.top());
        }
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
