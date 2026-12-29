//! The sign over the room of each person: the name, the agent and the state, and what is left to do when the usage ended.

use std::sync::Arc;

use bevy_egui::egui::emath::easing::quadratic_out;
use bevy_egui::egui::text::{LayoutJob, TextWrapping};
use bevy_egui::egui::{
    Align2, Color32, CursorIcon, FontId, Galley, Id, Rect, Response, Sense, Ui, Vec2, WidgetInfo,
    WidgetType, pos2, vec2,
};
use botbullpen::orchestration::Role;

use crate::office_state::{DeskStatus, OfficeState};
use crate::screen::UserAction;
use crate::screen::agent_text::drawable;
use crate::screen::lettering::name_font;
use crate::screen::moved_drawing::left_to_go;
use crate::screen::office_map::{FreeRoom, OfficeMap, PixelSize};
use crate::screen::office_people::{Person, id_of, person_area};
use crate::screen::pixel_frame::{FRAME_WIDTH, FrameColors, PixelButton, pixel_frame};
use crate::screen::theme::{STATE_LIGHTS_UP, TEXT_SIZE, Tokens};
use crate::texts;

/// At the sides, 3 points inside of the frame.
pub(super) const PADDING_OF_A_PLATE: Vec2 = vec2(FRAME_WIDTH + 3.0, 5.0);
/// Of everything but the name. A little less than the small text of the bars, for the longest state to fit.
pub(super) const TEXT_SIZE_OF_A_PLATE: f32 = 13.0;
const HEIGHT_OF_THE_STATUS: f32 = 20.0;
pub(super) const HEIGHT_OF_CHANGE: f32 = 24.0;
const PADDING_OF_CHANGE: Vec2 = vec2(5.0, 2.0);
/// Between the button and the text beside it.
pub(super) const SPACE_BESIDE_CHANGE: f32 = 5.0;

/// What is written about one person, on a sign over the wall of their part of the office.
pub(super) struct Plate {
    pub(super) person: Person,
    pub(super) lines: Vec<Line>,
    limit: Option<Limit>,
    pub(super) height: f32,
    /// Without a limit. It only changes with the team.
    pub(super) height_at_rest: f32,
}

/// What a plate has below the status while the agent has no usage left: when that ends, and then the agent beside the
/// button to change it. Only the model leaves, to the tooltip and the screen reader.
struct Limit {
    renewal: Vec<Line>,
    agent: Line,
}

pub(super) struct Line {
    pub(super) text: String,
    font: FontId,
    color: Color32,
}

pub(super) fn small_line(ui: &Ui, text: &str, color: Color32) -> Line {
    Line {
        text: text.to_owned(),
        font: name_font(ui.ctx(), TEXT_SIZE_OF_A_PLATE),
        color,
    }
}

/// The icon of the state is here and not beside its words: the longest ones take the whole width of a plate.
pub(super) fn name_line(ui: &Ui, name: &str, status: &DeskStatus, color: Color32) -> Line {
    Line {
        text: format!("{} {name}", status_icon(status)),
        font: name_font(ui.ctx(), TEXT_SIZE),
        color,
    }
}

impl Plate {
    pub(super) fn of(ui: &Ui, person: Person, tokens: &Tokens) -> Self {
        let colors = &tokens.plate;
        let small = |text: &str| small_line(ui, text, colors.ink_muted);
        let name = name_line(ui, &person.name, &person.status, colors.ink);
        let agent = if let Some(model) = person.chosen_model() {
            vec![small(person.agent), small(model)]
        } else {
            vec![small(&person.agent_and_model())]
        };
        let limit = person.renewal_lines.as_ref().map(|lines| Limit {
            renewal: lines.iter().map(|line| small(line)).collect(),
            agent: small(person.agent),
        });

        let height_of = |line: &Line| ui.fonts_mut(|fonts| fonts.row_height(&line.font));
        let always = 2.0 * PADDING_OF_A_PLATE.y + height_of(&name) + HEIGHT_OF_THE_STATUS;
        let height_at_rest = always + agent.iter().map(height_of).sum::<f32>();
        let height = limit.as_ref().map_or(height_at_rest, |limit| {
            always + limit.renewal.iter().map(height_of).sum::<f32>() + HEIGHT_OF_CHANGE
        });
        let mut lines = vec![name];
        if limit.is_none() {
            lines.extend(agent);
        }
        Self {
            person,
            lines,
            limit,
            height: height.ceil(),
            height_at_rest: height_at_rest.ceil(),
        }
    }
}

pub(super) fn change_button_width(ui: &Ui) -> f32 {
    let text = small_line(ui, texts::CHANGE, Color32::PLACEHOLDER);
    (one_line(ui, &text, f32::INFINITY).size().x + 2.0 * PADDING_OF_CHANGE.x).ceil() + 1.0
}

/// Drawn when it is in the part of the office that is `seen`.
pub(super) fn plate_and_desk(
    ui: &mut Ui,
    what: &Plate,
    map: &OfficeMap,
    pixel: PixelSize,
    seen: Rect,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let person = &what.person;
    let Some(place) = map.place_of(person.role) else {
        return;
    };
    // Also out of the visible part, for the keyboard to get there.
    let response = person_area(ui, place.column, person, actions);
    if response.gained_focus() {
        ui.scroll_to_rect(place.column, None);
    }
    if !seen.intersects(place.column) {
        return;
    }
    legs(ui, place.plate, map, pixel, tokens);
    let colors = FrameColors {
        outline: tokens.plate.outline,
        edge: edge_of(person, &response, tokens),
        fill: tokens.plate.fill,
    };
    ui.painter()
        .add(pixel_frame(ui.painter(), place.plate, colors));
    let inside = place.plate.shrink(FRAME_WIDTH);

    let area = place.plate.shrink2(PADDING_OF_A_PLATE);
    let mut top = area.top();
    for line in &what.lines {
        top = write_line(ui, line, area.with_min_y(top));
    }
    let mut status = inside.with_min_y(top);
    if what.limit.is_some() {
        status.max.y = top + HEIGHT_OF_THE_STATUS;
    }
    write_status(ui, status, person, tokens);
    if let Some(limit) = &what.limit {
        let mut top = status.bottom();
        for line in &limit.renewal {
            top = write_line(ui, line, area.with_min_y(top));
        }
        let row = area.with_min_y(top);
        write_agent_to_change(ui, &limit.agent, row, person.role, tokens, actions);
    }
}

/// In the middle of the first row of that place. Tells where the next one starts.
fn write_line(ui: &Ui, line: &Line, area: Rect) -> f32 {
    let galley = one_line(ui, line, area.width());
    let size = galley.size();
    let top = area.top();
    // In the middle by what is seen: an icon has more empty space at its left than the text at its right.
    let left = area.center().x - galley.mesh_bounds.center().x;
    ui.painter().galley(pos2(left, top), galley, line.color);
    top + size.y
}

/// Both together in the middle of the row.
fn write_agent_to_change(
    ui: &mut Ui,
    agent: &Line,
    row: Rect,
    role: Role,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let button = change_button_width(ui);
    let galley = one_line(ui, agent, row.width() - button - SPACE_BESIDE_CHANGE);
    let width = galley.size().x + SPACE_BESIDE_CHANGE + button;
    let both = Align2::CENTER_CENTER.anchor_size(row.center(), vec2(width, row.height()));
    let text = Align2::LEFT_CENTER.anchor_size(both.left_center(), galley.size());
    ui.painter().galley(text.min, galley, agent.color);
    let button = both.with_min_x(both.right() - button);
    another_agent_button(ui, button, role, tokens, actions);
}

/// The same sign as the one of who works beside it. Tells whether the user wants somebody there.
pub(super) fn plate_of_a_free_room(
    ui: &mut Ui,
    room: &FreeRoom,
    map: &OfficeMap,
    pixel: PixelSize,
    seen: Rect,
    tokens: &Tokens,
    is_enabled: bool,
) -> bool {
    let what_it_does = match room.role {
        Role::Reviewer(_) => texts::ADD_REVIEWER,
        _ => texts::ADD_IMPLEMENTER,
    };
    let name = format!("{}: {what_it_does}", texts::FREE_ROOM);
    let sense = |ui: &mut Ui| {
        let response = ui.allocate_rect(room.button, Sense::click());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, is_enabled, &name));
        response
    };
    let response = ui
        .add_enabled_ui(is_enabled, sense)
        .inner
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_disabled_hover_text(texts::ONLY_AFTER_THE_RUN);
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    if !seen.intersects(room.button) {
        return response.clicked();
    }
    let plate = &tokens.plate;
    let edge = if response.has_focus() {
        plate.focus
    } else if response.hovered() && is_enabled {
        plate.ink
    } else {
        plate.edge
    };
    legs(ui, room.button, map, pixel, tokens);
    let painter = ui.painter();
    let colors = FrameColors {
        outline: plate.outline,
        edge,
        fill: plate.fill,
    };
    painter.add(pixel_frame(painter, room.button, colors));
    let color = if is_enabled {
        plate.ink
    } else {
        plate.ink_muted
    };
    let area = room.button.shrink2(PADDING_OF_A_PLATE);
    let next = write_line(ui, &small_line(ui, texts::FREE_ROOM, plate.ink_muted), area);
    write_line(
        ui,
        &small_line(ui, what_it_does, color),
        area.with_min_y(next),
    );
    response.clicked()
}

/// What the frame of a plate tells. The keyboard comes first: without it nobody knows where Enter goes.
fn edge_of(person: &Person, response: &Response, tokens: &Tokens) -> Color32 {
    let colors = &tokens.plate;
    if response.has_focus() {
        colors.focus
    } else if person.status == DeskStatus::NeedsYou {
        tokens.attention
    } else if person.is_open || response.hovered() {
        colors.ink
    } else {
        colors.edge
    }
}

/// The plate stands on the wall, which goes down to the sides.
pub(super) fn legs(ui: &Ui, sign: Rect, map: &OfficeMap, pixel: PixelSize, tokens: &Tokens) {
    for part in [0.2, 0.8] {
        let x = map.origin.x
            + ((sign.left() + sign.width() * part - map.origin.x) / pixel.points).round()
                * pixel.points;
        let top_of_the_wall = map.top_of_the_wall(x, pixel);
        if top_of_the_wall > sign.bottom() {
            let leg = Rect::from_min_max(
                pos2(x - pixel.points, sign.bottom() - 1.0),
                pos2(x + pixel.points, top_of_the_wall),
            );
            ui.painter().rect_filled(leg, 0, tokens.plate.outline);
        }
    }
}

/// The one that needs the user is filled. Any other one lights up when it changes.
fn write_status(ui: &Ui, area: Rect, person: &Person, tokens: &Tokens) {
    let status = &person.status;
    let light = light_of_a_new_state(ui, person.role, tokens);
    let color = if *status == DeskStatus::NeedsYou {
        ui.painter().rect_filled(area, 0, tokens.attention);
        tokens.on_attention
    } else {
        let color = status_color(status, tokens);
        if light > 0.0 {
            let lit = tokens.plate.lit(color, light);
            ui.painter().rect_filled(area, 0, lit);
        }
        color
    };
    let galley = one_line(
        ui,
        &small_line(ui, texts::desk_status(status), color),
        area.width(),
    );
    let position = Align2::CENTER_CENTER.anchor_size(area.center(), galley.size());
    ui.painter().galley(position.min, galley, color);
}

/// The state of somebody, by its icon, and since when, in the time of egui.
#[derive(Clone, Copy)]
struct StateSince {
    icon: char,
    since: f64,
}

/// In every frame, also in the ones without the office: a plate that is seen again does not light up for what changed
/// behind the panel. Nobody is new in the first frame, so there is nothing to tell then.
pub(in crate::screen) fn remember_new_states(ui: &Ui, office: &OfficeState) {
    let now = ui.input(|input| input.time);
    for role in office.roles() {
        let icon = status_icon(&office.status_of(role));
        ui.data_mut(|data| {
            let first = StateSince {
                icon,
                since: f64::NEG_INFINITY,
            };
            let state = data.get_temp_mut_or(id_of_the_state(role), first);
            if state.icon != icon {
                *state = StateSince { icon, since: now };
            }
        });
    }
}

fn id_of_the_state(role: Role) -> Id {
    id_of(role).with("state")
}

/// From 1 to 0.
fn light_of_a_new_state(ui: &Ui, role: Role, tokens: &Tokens) -> f32 {
    let state = ui.data(|data| data.get_temp::<StateSince>(id_of_the_state(role)));
    state.map_or(0.0, |state| {
        let time = tokens.time_of(STATE_LIGHTS_UP);
        left_to_go(ui, state.since, time, quadratic_out)
    })
}

fn status_color(status: &DeskStatus, tokens: &Tokens) -> Color32 {
    let colors = &tokens.plate;
    match status {
        DeskStatus::Waiting => colors.ink_muted,
        DeskStatus::Working => colors.working,
        DeskStatus::NeedsYou => tokens.attention,
        DeskStatus::Finished => colors.finished,
        DeskStatus::Failed => colors.failed,
        DeskStatus::Stopped => colors.stopped,
        DeskStatus::LimitReached { .. } => colors.limit_reached,
    }
}

pub(in crate::screen) fn status_icon(status: &DeskStatus) -> char {
    match status {
        DeskStatus::Waiting => '⏸',
        DeskStatus::Working => '▶',
        DeskStatus::NeedsYou => '✋',
        DeskStatus::Finished => '✔',
        DeskStatus::Failed => '✖',
        DeskStatus::Stopped => '⏹',
        DeskStatus::LimitReached { .. } => '⌛',
    }
}

/// Cut with an ellipsis where the space ends. The tooltip and the screen reader have the whole text.
pub(super) fn one_line(ui: &Ui, line: &Line, width: f32) -> Arc<Galley> {
    let text = drawable(ui.ctx(), &line.text).into_owned();
    let mut job = LayoutJob::simple_singleline(text, line.font.clone(), line.color);
    job.wrap = TextWrapping::truncate_at_width(width);
    ui.painter().layout_job(job)
}

/// Its text is short to fit there, and its tooltip and its accessible name say the rest.
pub(super) fn another_agent_button(
    ui: &mut Ui,
    place: Rect,
    role: Role,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let explanation = texts::choose_another_agent(role);
    let button = PixelButton::new(texts::CHANGE, tokens)
        .name(&explanation)
        .text_size(TEXT_SIZE_OF_A_PLATE)
        .padding(PADDING_OF_CHANGE)
        .fills(place.size());
    if ui.put(place, button).on_hover_text(&explanation).clicked() {
        actions.push(UserAction::ChooseAnotherAgent(role));
    }
}
