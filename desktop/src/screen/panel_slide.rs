//! How the panel beside the office comes, goes, grows over the office and shrinks back, and how the content of another tab
//! arrives.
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
use std::time::Duration;

use bevy_egui::egui::emath::easing::cubic_out;
use bevy_egui::egui::epaint::ClippedShape;
use bevy_egui::egui::layers::ShapeIdx;
use bevy_egui::egui::{Color32, Id, Rect, Ui, vec2};

use super::UserAction;
use super::moved_drawing::{
    Clip, in_pixels, left_to_go, move_drawing, next_shape, take_the_clicks,
};
use super::pixel_scene::OfficeView;
use super::side_panel;
use super::theme::{CONTENT_ARRIVES, PANEL_GROWS, PANEL_SLIDES, Tokens};
use crate::office_state::{OfficeState, Panel};

/// How far below its place the content of another tab begins.
const CONTENT_COMES_FROM: f32 = 10.0;

/// What one frame leaves for the next one.
#[derive(Clone)]
struct Remembered {
    panel: Panel,
    is_the_whole_space: bool,
    /// Of the drawing of the panel, or the end of the window without one.
    left: f32,
    office: Option<OfficeView>,
    /// Where both were when the movement began.
    left_at_the_start: f32,
    office_at_the_start: Option<OfficeView>,
    began: f64,
    takes: Duration,
    content_began: f64,
    leaves: Option<Leaves>,
}

/// The drawing of a panel that is not there anymore, or of the office that the panel is covering.
#[derive(Clone)]
struct Leaves {
    shapes: Arc<Vec<ClippedShape>>,
    /// Where the panel was in it.
    left: f32,
}

/// From the first shape of a drawing to the one after it.
type Drawing = (ShapeIdx, ShapeIdx);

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
    fn office(&self, now: &OfficeView) -> f32 {
        let before = self
            .office_at_the_start
            .filter(|before| before.pixel == now.pixel);
        before.map_or(0.0, |before| {
            let distance = (before.origin.x - now.origin.x) * self.left_to_go;
            let step = now.pixel.step();
            (distance / step).round() * step
        })
    }
}

/// The movement in one frame, and what is drawn with it.
pub(super) struct PanelSlide {
    now: Remembered,
    movement: Movement,
    whole_space: Rect,
    color_of_the_panel: Color32,
    panel: Option<Drawing>,
    office: Option<Drawing>,
}

impl PanelSlide {
    /// Before the panel is drawn. `whole_space` is of the panel and the office together.
    pub(super) fn of(ui: &Ui, office: &OfficeState, whole_space: Rect, tokens: &Tokens) -> Self {
        let place = side_panel::left_of_the_panel(office, whole_space);
        let time = ui.input(|input| input.time);
        let mut now = ui
            .data(|data| data.get_temp::<Remembered>(id()))
            .unwrap_or_else(|| Remembered::at_rest(office, place));

        let is_the_whole_space = side_panel::is_the_whole_space(office);
        let was_open = now.panel != Panel::Closed;
        let is_open = office.panel() != Panel::Closed;
        let has_another_size =
            now.panel == office.panel() && now.is_the_whole_space != is_the_whole_space;
        // It may close without a click on "Fechar", as when its person leaves the team.
        let leaves_something = !is_open || (has_another_size && is_the_whole_space);
        let has_nothing_to_show = was_open && leaves_something && now.leaves.is_none();
        if tokens.transition.is_zero() || has_nothing_to_show {
            now = Remembered::at_rest(office, place);
        } else if has_another_size || (was_open != is_open && !is_the_whole_space) {
            // One that takes the place of the whole office at once would come over nothing.
            now.left_at_the_start = now.left;
            // The one that the panel covered did not move.
            now.office_at_the_start = now.office.filter(|_| !has_another_size);
            now.began = time;
            now.takes = if has_another_size {
                PANEL_GROWS
            } else {
                PANEL_SLIDES
            };
            now.leaves = now.leaves.filter(|_| leaves_something);
            // It came with the content that it has.
            now.content_began = f64::NEG_INFINITY;
        } else if now.panel != office.panel() {
            now.content_began = time;
        }
        now.panel = office.panel();
        now.is_the_whole_space = is_the_whole_space;

        let left = |began, movement| left_to_go(ui, began, tokens.time_of(movement), cubic_out);
        let of_the_panel = left(now.began, now.takes);
        let of_the_content = left(now.content_began, CONTENT_ARRIVES);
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
        if !movement.is_there() {
            now.leaves = None;
        }
        now.left = place + distance;
        Self {
            now,
            movement,
            whole_space,
            color_of_the_panel: tokens.panel,
            panel: None,
            office: None,
        }
    }

    /// Draws the panel, which the caller puts in its last place.
    pub(super) fn panel(&mut self, ui: &mut Ui, draw: impl FnOnce(&mut Ui)) {
        if self.movement.is_there() {
            if let Some(office) = &self.now.leaves {
                office.draw(ui, 0.0);
            }
            // While it shrinks, the drawing is narrower than what it leaves.
            let end = self.whole_space.right() + self.movement.panel;
            let behind = self.whole_space.with_min_x(end);
            if behind.is_positive() {
                ui.painter().rect_filled(behind, 0, self.color_of_the_panel);
            }
        }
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
            let by = vec2(self.movement.office(view), 0.0);
            // What the panel did not cover yet, or not anymore. It was drawn before, and nothing goes over it. The sky is
            // measured by this space too, so the sun and the moon go with the edge of the panel. The corner of the space
            // stays: the grid of the pixels starts there.
            let seen = self.whole_space.with_max_x(self.now.left);
            view.space = seen;
            view.origin += by;
            move_drawing(ui, begin, next_shape(ui), by, Clip::Is(seen));
            take_the_clicks(ui, place, "office that moves");
        }
        self.now.office = Some(*view);
        self.office = Some((begin, next_shape(ui)));
        // Over the plates.
        if let Some(panel) = &self.now.leaves
            && self.now.panel == Panel::Closed
        {
            panel.draw(ui, self.now.left - panel.left);
        }
    }

    /// After everything is drawn, because any part of the window can close the panel.
    pub(super) fn end(mut self, ui: &Ui, actions: &[UserAction]) {
        let leaves = if actions.contains(&UserAction::ClosePanel) {
            self.panel
        } else if actions.contains(&UserAction::EnlargePanel(true)) {
            self.office
        } else {
            None
        };
        if let Some((begin, end)) = leaves {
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

impl Leaves {
    /// Moved to the side by that distance.
    fn draw(&self, ui: &Ui, distance: f32) {
        let by = vec2(distance, 0.0);
        ui.ctx().graphics_mut(|graphics| {
            let list = graphics.entry(ui.layer_id());
            for shape in self.shapes.iter() {
                let mut shape = shape.clone();
                shape.shape.translate(by);
                list.add(shape.clip_rect.translate(by), shape.shape);
            }
        });
    }
}

impl Remembered {
    fn at_rest(office: &OfficeState, left: f32) -> Self {
        Self {
            panel: office.panel(),
            is_the_whole_space: side_panel::is_the_whole_space(office),
            left,
            office: None,
            left_at_the_start: left,
            office_at_the_start: None,
            began: f64::NEG_INFINITY,
            takes: Duration::ZERO,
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
        let by = vec2(-movement.office(view), 0.0);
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

fn id() -> Id {
    Id::new("slide of the panel")
}

fn id_of_the_movement() -> Id {
    Id::new("the panel comes or goes")
}

fn id_of_the_content() -> Id {
    Id::new("how far the content of the panel is")
}
