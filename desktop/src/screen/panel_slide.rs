//! How the panel beside the office comes and goes, and how the content of another tab arrives.
//!
//! In the first frame everything already is where it stays: the office gets its new space once, the texts of the panel
//! break their lines once, and each button takes its click in its last place. Only the drawing arrives later, moved by a
//! distance that ends in zero. So a frame of the slide costs the same as any other one.
//!
//! What leaves is the drawing of its last frame: nobody can click on it, and the keyboard and the screen reader do not
//! find it.
//!
//! While a permission request waits nothing here moves: the card is in its place in the first frame.

use std::sync::Arc;

use bevy_egui::egui::emath::easing::cubic_out;
use bevy_egui::egui::epaint::ClippedShape;
use bevy_egui::egui::layers::ShapeIdx;
use bevy_egui::egui::{Id, Rect, Sense, Ui, Vec2, vec2};

use super::UserAction;
use super::pixel_scene::OfficeView;
use super::side_panel;
use super::theme::{CONTENT_ARRIVES, PANEL_SLIDES, Tokens};
use crate::office_state::{OfficeState, Panel};

/// How far below its place the content of another tab begins.
const CONTENT_COMES_FROM: f32 = 10.0;

/// What one frame leaves for the next one.
#[derive(Clone)]
struct Remembered {
    panel: Panel,
    /// Of the drawing of the panel, or the end of the window without one.
    left: f32,
    office: Option<OfficeView>,
    /// Where both were when the movement began.
    left_at_the_start: f32,
    office_at_the_start: Option<OfficeView>,
    began: f64,
    content_began: f64,
    leaves: Option<Leaves>,
}

/// The drawing of a panel that is not there anymore.
#[derive(Clone)]
struct Leaves {
    shapes: Arc<Vec<ClippedShape>>,
    left: f32,
}

/// How far everything is from its place in one frame.
#[derive(Clone, Copy)]
struct Movement {
    /// How much is left of it: it goes from 1 to 0.
    left_to_go: f32,
    /// From the place of the panel to its drawing.
    panel: f32,
    office_at_the_start: Option<OfficeView>,
}

impl Movement {
    fn is_there(&self) -> bool {
        self.left_to_go > 0.0
    }

    /// From the place of the office to its drawing. With pixels of another size it is in its place at once.
    fn office(&self, ui: &Ui, now: &OfficeView) -> f32 {
        let before = self
            .office_at_the_start
            .filter(|before| before.pixel == now.pixel);
        before.map_or(0.0, |before| {
            in_pixels(ui, (before.origin.x - now.origin.x) * self.left_to_go)
        })
    }
}

/// The movement in one frame, and what is drawn with it.
pub(super) struct PanelSlide {
    now: Remembered,
    movement: Movement,
    whole_space: Rect,
    panel: Option<(ShapeIdx, ShapeIdx)>,
}

impl PanelSlide {
    /// Before the panel is drawn. `whole_space` is of the panel and the office together.
    pub(super) fn of(ui: &Ui, office: &OfficeState, whole_space: Rect, tokens: &Tokens) -> Self {
        let place = side_panel::left_of_the_panel(office, whole_space);
        let is_still = tokens.transition.is_zero() || office.current_request().is_some();
        let (time, next_frame) = ui.input(|input| (input.time, input.predicted_dt));
        let mut now = ui
            .data(|data| data.get_temp::<Remembered>(id()))
            .unwrap_or_else(|| Remembered::at_rest(office.panel(), place));

        let was_open = now.panel != Panel::Closed;
        let is_open = office.panel() != Panel::Closed;
        // It may close without a click on "Fechar", as when its person leaves the team.
        let has_nothing_to_show = was_open && !is_open && now.leaves.is_none();
        if is_still || has_nothing_to_show {
            now = Remembered::at_rest(office.panel(), place);
        } else if was_open != is_open && !side_panel::is_the_whole_space(office) {
            // One that takes the place of the whole office would come over nothing.
            now.left_at_the_start = now.left;
            now.office_at_the_start = now.office;
            now.began = time;
            // It came with the content that it has.
            now.content_began = f64::NEG_INFINITY;
        } else if now.panel != office.panel() {
            now.content_began = time;
        }
        now.panel = office.panel();

        let left_to_go = |began: f64, time_of_all: f32| {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a time of seconds, and of a movement that ended long ago only that matters"
            )]
            // The first frame already moves, or the click would seem to do nothing.
            let passed = (time - began) as f32 + next_frame;
            1.0 - cubic_out((passed / time_of_all).clamp(0.0, 1.0))
        };
        let of_the_panel = left_to_go(now.began, PANEL_SLIDES.as_secs_f32());
        let of_the_content = left_to_go(now.content_began, CONTENT_ARRIVES.as_secs_f32());
        let distance = in_pixels(ui, (now.left_at_the_start - place) * of_the_panel);
        let below = in_pixels(ui, CONTENT_COMES_FROM * of_the_content);
        let movement = Movement {
            left_to_go: of_the_panel,
            panel: distance,
            office_at_the_start: now.office_at_the_start,
        };
        ui.data_mut(|data| {
            data.insert_temp(id_of_the_content(), below);
            data.insert_temp(id_of_the_movement(), movement);
        });
        if of_the_panel > 0.0 || of_the_content > 0.0 {
            ui.ctx().request_repaint();
        } else {
            now.leaves = None;
        }
        now.left = place + distance;
        Self {
            now,
            movement,
            whole_space,
            panel: None,
        }
    }

    /// Draws the panel, which the caller puts in its last place.
    pub(super) fn panel(&mut self, ui: &mut Ui, draw: impl FnOnce(&mut Ui)) {
        let begin = next_shape(ui);
        draw(ui);
        let end = next_shape(ui);
        self.panel = Some((begin, end));
        if self.movement.is_there() {
            let by = vec2(self.movement.panel, 0.0);
            move_drawing(ui, begin, end, by, Clip::Follows);
            // All of its place, also where the office is still seen: the buttons are already there.
            let place = self.now.left - self.movement.panel;
            let place = self.whole_space.with_min_x(place);
            take_the_clicks(ui, place, "panel that arrives");
        }
    }

    /// Draws the office in the space that is left. It goes to its new place together with the panel, when its pixels have
    /// the same size as before: otherwise it is there at once.
    pub(super) fn office(
        &mut self,
        ui: &mut Ui,
        view: &mut OfficeView,
        draw: impl FnOnce(&mut Ui, &mut OfficeView),
    ) {
        let begin = next_shape(ui);
        let place = ui.available_rect_before_wrap();
        draw(ui, view);
        if self.movement.is_there() {
            let by = vec2(self.movement.office(ui, view), 0.0);
            // What the panel did not cover yet, or not anymore.
            view.space = self.whole_space;
            view.origin += by;
            // The panel was drawn before, and nothing goes over it.
            let seen = self.whole_space.with_max_x(self.now.left);
            move_drawing(ui, begin, next_shape(ui), by, Clip::Is(seen));
            take_the_clicks(ui, place, "office that moves");
        }
        self.now.office = Some(*view);
        // Over the plates.
        if let Some(leaves) = &self.now.leaves
            && self.now.panel == Panel::Closed
        {
            let by = vec2(self.now.left - leaves.left, 0.0);
            ui.ctx().graphics_mut(|graphics| {
                let list = graphics.entry(ui.layer_id());
                for shape in leaves.shapes.iter() {
                    let mut shape = shape.clone();
                    shape.shape.translate(by);
                    list.add(shape.clip_rect.translate(by), shape.shape);
                }
            });
        }
    }

    /// After everything is drawn, because any part of the window can close the panel.
    pub(super) fn end(mut self, ui: &Ui, actions: &[UserAction]) {
        let closes = actions.contains(&UserAction::ClosePanel);
        if let Some((begin, end)) = self.panel.filter(|_| closes) {
            let shapes = ui.ctx().graphics(|graphics| {
                let list = graphics.get(ui.layer_id())?;
                let shapes = list.all_entries().skip(begin.0).take(end.0 - begin.0);
                Some(shapes.cloned().collect())
            });
            self.now.leaves = shapes.map(|shapes| Leaves {
                shapes: Arc::new(shapes),
                left: self.now.left,
            });
        }
        ui.data_mut(|data| data.insert_temp(id(), self.now));
    }
}

impl Remembered {
    fn at_rest(panel: Panel, left: f32) -> Self {
        Self {
            panel,
            left,
            office: None,
            left_at_the_start: left,
            office_at_the_start: None,
            began: f64::NEG_INFINITY,
            content_began: f64::NEG_INFINITY,
            leaves: None,
        }
    }
}

/// The panel comes or goes in this frame.
pub(super) fn is_moving(ui: &Ui) -> bool {
    movement(ui).is_some()
}

/// The part of the office that can be seen when its drawing is where [`PanelSlide::office`] takes it, measured in the
/// places of before that.
pub(super) fn seen_part_of_the_office(ui: &Ui, view: &OfficeView) -> Rect {
    let area = ui.clip_rect();
    movement(ui).map_or(area, |movement| {
        let end = area.right() + movement.panel;
        let by = vec2(-movement.office(ui, view), 0.0);
        area.with_max_x(end).translate(by)
    })
}

fn movement(ui: &Ui) -> Option<Movement> {
    let movement = ui.data(|data| data.get_temp::<Movement>(id_of_the_movement()));
    movement.filter(Movement::is_there)
}

/// Draws what is below the tabs of a panel. The content of another tab comes from a little below, and it can be read since
/// the first frame. The tabs stay still and take their clicks, because the mouse is over them.
pub(super) fn content_that_arrives(ui: &mut Ui, draw: impl FnOnce(&mut Ui)) {
    let below = ui.data(|data| data.get_temp::<f32>(id_of_the_content()));
    let begin = next_shape(ui);
    let area = ui.clip_rect();
    let top = ui.cursor().top().max(area.top());
    draw(ui);
    if let Some(below) = below.filter(|below| *below > 0.0) {
        move_drawing(
            ui,
            begin,
            next_shape(ui),
            vec2(0.0, below),
            Clip::Inside(area),
        );
        take_the_clicks(ui, area.with_min_y(top), "content that arrives");
    }
}

/// The part of the window where the drawing is seen.
#[derive(Clone, Copy)]
enum Clip {
    Follows,
    /// It follows too, as a field does with its text, but never out of this area.
    Inside(Rect),
    Is(Rect),
}

fn move_drawing(ui: &Ui, begin: ShapeIdx, end: ShapeIdx, by: Vec2, clip: Clip) {
    ui.ctx().graphics_mut(|graphics| {
        let list = graphics.entry(ui.layer_id());
        for index in begin.0..end.0 {
            list.mutate_shape(ShapeIdx(index), |shape| {
                shape.shape.translate(by);
                match clip {
                    Clip::Follows => shape.clip_rect = shape.clip_rect.translate(by),
                    Clip::Inside(area) => {
                        shape.clip_rect = shape.clip_rect.translate(by).intersect(area);
                    }
                    Clip::Is(place) => shape.clip_rect = place,
                }
            });
        }
    });
}

/// What is drawn is not where the click would go, so for this moment it goes nowhere.
fn take_the_clicks(ui: &Ui, place: Rect, name: &str) {
    ui.interact(place, Id::new(name), Sense::CLICK | Sense::DRAG);
}

fn next_shape(ui: &Ui) -> ShapeIdx {
    ui.ctx()
        .graphics_mut(|graphics| graphics.entry(ui.layer_id()).next_idx())
}

/// Between two pixels of the monitor every letter would be blurred.
fn in_pixels(ui: &Ui, length: f32) -> f32 {
    let pixels_per_point = ui.pixels_per_point();
    (length * pixels_per_point).round() / pixels_per_point
}

fn id() -> Id {
    Id::new("slide of the panel")
}

fn id_of_the_movement() -> Id {
    Id::new("the panel comes or goes")
}

fn id_of_the_content() -> Id {
    Id::new("how far the content of the panel is")
}
