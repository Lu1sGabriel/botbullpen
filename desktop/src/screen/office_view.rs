//! The office on the screen: how large it is, which part of it is seen, the name plates, and who is clicked.
//!
//! The pictures are drawn by [`pixel_scene`](super::pixel_scene), behind what is here, in the place that this module
//! tells. Who is there and how to reach each person are in [`office_people`](super::office_people).

use std::collections::HashSet;
use std::sync::Arc;

use bevy_egui::egui::scroll_area::{DragScroll, ScrollSource};
use bevy_egui::egui::style::{ScrollAnimation, ScrollStyle};
use bevy_egui::egui::text::{LayoutJob, TextWrapping};
use bevy_egui::egui::{
    Align, Align2, CentralPanel, Color32, CursorIcon, FontId, Frame, Galley, Id, Key, Pos2, Rect,
    Response, ScrollArea, Sense, Ui, Vec2, pos2, vec2,
};
use botbullpen::orchestration::Role;

use super::UserAction;
use super::agent_text::drawable;
use super::office_map::{OfficeMap, PixelSize};
use super::office_people::{Person, click_on_nobody, click_on_person, people, person_area};
use super::pixel_frame::{FRAME_WIDTH, FrameColors, PixelButton, pixel_frame};
use super::pixel_scene::OfficeView;
use super::theme::{TEXT_SIZE, Tokens};
use crate::office_life::{Character, GridPoint, Scene};
use crate::office_state::{DeskStatus, OfficeState};
use crate::pixel_art::place_on_the_screen;
use crate::texts;

/// At the sides, 3 points inside of the frame.
const PADDING_OF_A_PLATE: Vec2 = vec2(FRAME_WIDTH + 3.0, 5.0);
/// Of everything but the name. A little less than the small text of the bars, for the longest state to fit.
const TEXT_SIZE_OF_A_PLATE: f32 = 13.0;
const HEIGHT_OF_THE_STATUS: f32 = 20.0;
const HEIGHT_OF_CHANGE: f32 = 24.0;
const PADDING_OF_CHANGE: Vec2 = vec2(5.0, 2.0);
/// Between the button and the text beside it.
const SPACE_BESIDE_CHANGE: f32 = 5.0;
/// How far one touch on an arrow moves the office.
const STEP_OF_AN_ARROW: f32 = 48.0;

/// Draws the plates in what is left of `ui`, and tells in `view` where the pictures go.
pub(super) fn office(
    ui: &mut Ui,
    office: &OfficeState,
    scene: &Scene,
    tokens: &Tokens,
    view: &mut OfficeView,
    actions: &mut Vec<UserAction>,
) {
    CentralPanel::default().frame(Frame::NONE).show(ui, |ui| {
        let space = ui.max_rect();
        let plates: Vec<Plate> = people(office)
            .into_iter()
            .map(|person| Plate::of(ui, person.seen_in(scene), tokens))
            .collect();
        let map_with = |pixel, height_of: fn(&Plate) -> f32| {
            OfficeMap::of(scene, pixel, |role| {
                let plate = plates.iter().find(|plate| plate.person.role == role);
                plate.map_or(0.0, height_of)
            })
        };
        let pixel = PixelSize::that_fits(space.size(), ui.pixels_per_point(), |pixel| {
            // Not as the plates are now, or the office would get smaller in the middle of a run.
            map_with(pixel, |plate| plate.height_at_rest).size
        });
        let map = map_with(pixel, |plate| plate.height);
        ui.spacing_mut().scroll = scroll_bars_over_the_sky();
        ScrollArea::both()
            .id_salt("office")
            .auto_shrink(false)
            .animated(!tokens.transition.is_zero())
            .scroll_source(ScrollSource {
                drag: DragScroll::Always,
                ..ScrollSource::default()
            })
            .show(ui, |ui| {
                // Everything has its own place. A space after each thing would only make the office scroll.
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let map = put_in_the_middle(ui, map);
                *view = OfficeView {
                    space,
                    pixel,
                    origin: map.origin,
                };
                move_with_the_arrows(ui);
                start_at_the_orchestrator(ui, &map);
                show_who_is_new(ui, &plates, &map);
                show_who_matters_now(ui, &plates, &map);
                // Before everybody and the buttons, which are over it.
                empty_part(ui, office, &map, actions);
                for plate in &plates {
                    plate_and_desk(ui, plate, &map, pixel, tokens, actions);
                }
                for character in &scene.characters {
                    who_is_away(ui, character, scene, &plates, &map, pixel, actions);
                }
                for room in &map.free_rooms {
                    let (text, action) = match room.role {
                        Role::Reviewer(_) => (texts::ADD_REVIEWER, UserAction::AddReviewer),
                        _ => (texts::ADD_IMPLEMENTER, UserAction::AddImplementer),
                    };
                    legs(ui, room.button, &map, pixel, tokens);
                    // The team cannot change during a run.
                    if add_button(ui, room.button, text, tokens, !office.is_running()) {
                        actions.push(action);
                    }
                }
            });
    });
}

/// They take no space, or they would appear and push each other, and they are always seen: that is what tells that there
/// is more office.
fn scroll_bars_over_the_sky() -> ScrollStyle {
    ScrollStyle {
        floating_width: 6.0,
        dormant_handle_opacity: 0.7,
        active_handle_opacity: 0.8,
        dormant_background_opacity: 0.3,
        ..ScrollStyle::floating()
    }
}

/// An office that is smaller than the space stays in the middle of it. A larger one takes its own size, and scrolls.
fn put_in_the_middle(ui: &mut Ui, map: OfficeMap) -> OfficeMap {
    let size = map.size.max(ui.available_size());
    let (_, area) = ui.allocate_space(size);
    let corner = area.min + (size - map.size) / 2.0;
    let origin = corner + map.origin.to_vec2();
    // Between two pixels of the monitor every line of the art would be blurred.
    let pixels_per_point = ui.pixels_per_point();
    let rounded = (origin * pixels_per_point).round() / pixels_per_point;
    let by = rounded - map.origin;
    map.translate(by)
}

/// With the focus in a field or on a person the arrows already mean something else.
fn move_with_the_arrows(ui: &Ui) {
    if ui.memory(|memory| memory.focused().is_some()) {
        return;
    }
    let steps = ui.input(|input| {
        let count = |key| f32::from(u8::from(input.key_pressed(key)));
        vec2(
            count(Key::ArrowLeft) - count(Key::ArrowRight),
            count(Key::ArrowUp) - count(Key::ArrowDown),
        )
    });
    if steps != Vec2::ZERO {
        ui.scroll_with_delta(steps * STEP_OF_AN_ARROW);
    }
}

/// Where the two sides of a large office meet.
fn start_at_the_orchestrator(ui: &Ui, map: &OfficeMap) {
    let was_drawn = ui.data_mut(|data| {
        let was_drawn = data.get_temp_mut_or_default(Id::new("office was drawn"));
        std::mem::replace(was_drawn, true)
    });
    if !was_drawn && let Some(place) = map.place_of(Role::Orchestrator) {
        ui.scroll_to_rect_animation(place.column, Some(Align::Center), ScrollAnimation::none());
    }
}

/// Their room is put together at the end of the corridor, which the user may not be looking at.
fn show_who_is_new(ui: &Ui, plates: &[Plate], map: &OfficeMap) {
    let everybody: HashSet<Role> = plates.iter().map(|plate| plate.person.role).collect();
    let before = ui.data_mut(|data| {
        let before = data.get_temp_mut_or_default::<HashSet<Role>>(Id::new("everybody"));
        std::mem::replace(before, everybody)
    });
    // Nobody is new in the first frame.
    if before.is_empty() {
        return;
    }
    let is_new = |role: &Role| !before.contains(role);
    let who = plates.iter().map(|plate| plate.person.role).rfind(is_new);
    if let Some(place) = who.and_then(|role| map.place_of(role)) {
        ui.scroll_to_rect(place.column, Some(Align::Center));
    }
}

/// Who needs the user, or else who is open in the panel, which may have covered them. Once for each one, and again when
/// a panel takes a part of the space. After that the user looks wherever they want.
fn show_who_matters_now(ui: &Ui, plates: &[Plate], map: &OfficeMap) {
    let needs_the_user = |plate: &Plate| plate.person.status == DeskStatus::NeedsYou;
    let who = plates
        .iter()
        .filter(|plate| needs_the_user(plate) || plate.person.is_open)
        .max_by_key(|plate| (needs_the_user(plate), plate.person.is_open))
        // Only the width: a notice that comes and goes would pull the view each time.
        .map(|plate| (plate.person.role, ui.clip_rect().width()));
    let is_new = ui.data_mut(|data| {
        let shown = data.get_temp_mut_or_default::<Option<(Role, f32)>>(Id::new("matters now"));
        std::mem::replace(shown, who) != who
    });
    if let Some((role, _)) = who.filter(|_| is_new)
        && let Some(place) = map.place_of(role)
    {
        ui.scroll_to_rect(place.column, Some(Align::Center));
    }
}

/// What is written about one person, on a sign over the wall of their part of the office.
struct Plate {
    person: Person,
    lines: Vec<Line>,
    limit: Option<Limit>,
    height: f32,
    /// Without a limit. It only changes with the team.
    height_at_rest: f32,
}

/// What a plate has below the status while the agent has no usage left: when that ends, and then the agent beside the
/// button to change it. Only the model leaves, to the tooltip and the screen reader.
struct Limit {
    renewal: Vec<Line>,
    agent: Line,
}

struct Line {
    text: String,
    font: FontId,
    color: Color32,
}

fn small_line(text: &str, color: Color32) -> Line {
    Line {
        text: text.to_owned(),
        font: FontId::proportional(TEXT_SIZE_OF_A_PLATE),
        color,
    }
}

impl Plate {
    fn of(ui: &Ui, person: Person, tokens: &Tokens) -> Self {
        let colors = &tokens.plate;
        let small = |text: &str| small_line(text, colors.ink_muted);
        let name = Line {
            text: person.name.clone(),
            font: FontId::proportional(TEXT_SIZE),
            color: colors.ink,
        };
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

fn change_button_width(ui: &Ui) -> f32 {
    let text = small_line(texts::CHANGE, Color32::PLACEHOLDER);
    (one_line(ui, &text, f32::INFINITY).size().x + 2.0 * PADDING_OF_CHANGE.x).ceil() + 1.0
}

fn plate_and_desk(
    ui: &mut Ui,
    what: &Plate,
    map: &OfficeMap,
    pixel: PixelSize,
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
    if !ui.is_rect_visible(place.column) {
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
    write_status(ui, status, &person.status, tokens);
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
    let position = Align2::CENTER_TOP.anchor_size(area.center_top(), size);
    ui.painter().galley(position.min, galley, line.color);
    area.top() + size.y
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
fn legs(ui: &Ui, sign: Rect, map: &OfficeMap, pixel: PixelSize, tokens: &Tokens) {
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

/// The one that needs the user is filled.
fn write_status(ui: &Ui, area: Rect, status: &DeskStatus, tokens: &Tokens) {
    let needs_you = *status == DeskStatus::NeedsYou;
    let color = if needs_you {
        ui.painter().rect_filled(area, 0, tokens.attention);
        tokens.on_attention
    } else {
        status_color(status, tokens)
    };
    let galley = one_line(ui, &small_line(&status_text(status), color), area.width());
    let position = Align2::CENTER_CENTER.anchor_size(area.center(), galley.size());
    // In the middle by what is seen: an icon has more empty space at its left than the text at its right.
    let left = area.center().x - galley.mesh_bounds.center().x;
    ui.painter()
        .galley(pos2(left, position.top()), galley, color);
}

fn status_text(status: &DeskStatus) -> String {
    format!("{} {}", status_icon(status), texts::desk_status(status))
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

pub(super) fn status_icon(status: &DeskStatus) -> char {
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
fn one_line(ui: &Ui, line: &Line, width: f32) -> Arc<Galley> {
    let text = drawable(ui.ctx(), &line.text).into_owned();
    let mut job = LayoutJob::simple_singleline(text, line.font.clone(), line.color);
    job.wrap = TextWrapping::truncate_at_width(width);
    ui.painter().layout_job(job)
}

/// Its text is short to fit there, and its tooltip and its accessible name say the rest.
fn another_agent_button(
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

/// Somebody who carries a sheet or has a coffee is far from the own desk, and is clicked where they are seen. Only the desk
/// gets the focus of the keyboard, so nobody is there twice.
fn who_is_away(
    ui: &Ui,
    character: &Character,
    scene: &Scene,
    plates: &[Plate],
    map: &OfficeMap,
    pixel: PixelSize,
    actions: &mut Vec<UserAction>,
) {
    let is_at_home = scene
        .stations
        .iter()
        .any(|station| station.role == character.role && station.has(character.at));
    if is_at_home && !character.pose.is_walking() {
        return;
    }
    let Some(plate) = plates
        .iter()
        .find(|plate| plate.person.role == character.role)
    else {
        return;
    };
    let area = area_of(character.at, map.origin, pixel);
    let response = ui
        .interact(area, plate.person.id().with("away"), Sense::CLICK)
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_ui_at_pointer(|ui| plate.person.tooltip(ui));
    actions.extend(click_on_person(&response, &plate.person));
}

/// The sky, the floor and the city. It has no focus and nothing for a screen reader: Esc and "Fechar" do the same.
fn empty_part(ui: &Ui, office: &OfficeState, map: &OfficeMap, actions: &mut Vec<UserAction>) {
    let response = ui.interact(ui.clip_rect(), Id::new("empty office"), Sense::CLICK);
    // A button that is off takes no click, and it is still a button for who clicks on it.
    let is_on_a_button = response.interact_pointer_pos().is_some_and(|place| {
        map.free_rooms
            .iter()
            .any(|room| room.button.contains(place))
    });
    if !is_on_a_button {
        actions.extend(click_on_nobody(&response, office));
    }
}

/// Around a person who stands there.
fn area_of(at: GridPoint, origin: Pos2, pixel: PixelSize) -> Rect {
    const SIZE: Vec2 = vec2(24.0, 48.0);
    let (x, y) = place_on_the_screen(at);
    #[expect(
        clippy::cast_precision_loss,
        reason = "a place in the office is far from the limits"
    )]
    let feet = origin + vec2(x as f32, y as f32) * pixel.points;
    Align2::CENTER_BOTTOM.anchor_size(feet, SIZE * pixel.points)
}

fn add_button(ui: &mut Ui, place: Rect, text: &str, tokens: &Tokens, is_enabled: bool) -> bool {
    let text = format!("+ {text}");
    let button = PixelButton::new(&text, tokens)
        .padding(vec2(6.0, 4.0))
        .fills(place.size());
    ui.add_enabled_ui(is_enabled, |ui| ui.put(place, button))
        .inner
        .clicked()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::mpsc::{Receiver, sync_channel};
    use std::time::{Duration, Instant};

    use bevy_egui::egui::{
        Context, Event, Modifiers, MouseWheelUnit, PointerButton, RawInput, accesskit,
    };
    use botbullpen::agents::{
        AgentError, AgentEvent, Decision, PermissionRequest, QuotaWindow, ResetTime, WindowKind,
    };
    use botbullpen::orchestration::RunEvent;
    use jiff::civil::time;
    use jiff::tz::TimeZone;

    use super::*;
    use crate::office_life::{Moment, OfficeFacts, OfficeLife, Pose};
    use crate::office_state::{BridgeEvent, Panel, PersonTab};
    use crate::screen::drawn_screen::{Drawn, DrawnScreen};
    use crate::screen::prepare;
    use crate::screen::request_bar::request_bar;
    use crate::screen::seen_panel::remember_what_is_seen;
    use crate::screen::theme::{ActualTheme, tokens};
    use crate::screen::top_bar::top_bar;
    use crate::user_settings::UserSettings;

    /// What the bars leave in the smallest window, and half of it, beside an open panel.
    const SPACES: [Vec2; 2] = [vec2(1024.0, 480.0), vec2(512.0, 480.0)];
    const IN_THE_SMALLEST_WINDOW: Vec2 = vec2(1024.0, 492.0);

    fn key_event(key: Key, pressed: bool) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }

    /// The office alone, without Bevy: each call is a frame with these events.
    struct TestOffice {
        context: Context,
        state: OfficeState,
        life: OfficeLife,
        view: OfficeView,
        size: Vec2,
        requests: Vec<Receiver<Decision>>,
        heights: HashMap<Role, f32>,
        drawn: Drawn,
        seconds: f64,
        between_frames: f64,
        /// Of who walks. It stays still while a test clicks.
        now: Instant,
    }

    impl TestOffice {
        /// Where nobody walks.
        fn new(implementers: usize, reviewers: usize, size: Vec2) -> Self {
            Self::with(implementers, reviewers, size, true)
        }

        fn with_movement(implementers: usize, reviewers: usize, size: Vec2) -> Self {
            Self::with(implementers, reviewers, size, false)
        }

        fn with(implementers: usize, reviewers: usize, size: Vec2, reduce_motion: bool) -> Self {
            let context = Context::default();
            prepare(&context);
            context.all_styles_mut(|style| *style = tokens(ActualTheme::Light, true).style());
            let project = PathBuf::from("C:/projects/site");
            let mut state = OfficeState::new(UserSettings {
                informed_projects: vec![project.clone()],
                reduce_motion,
                ..UserSettings::default()
            });
            state.choose_project(project);
            while state.settings().team.implementers.len() < implementers {
                assert!(state.add_implementer());
            }
            while state.settings().team.reviewers.len() < reviewers {
                assert!(state.add_reviewer());
            }
            let mut office = Self {
                context,
                state,
                life: OfficeLife::default(),
                view: OfficeView::default(),
                size,
                requests: Vec::new(),
                heights: HashMap::new(),
                drawn: Drawn::default(),
                seconds: 0.0,
                // Slow enough for the office not to go on after a drag, and a click still is one.
                between_frames: 0.3,
                now: Instant::now(),
            };
            office.frame(Vec::new());
            office
        }

        fn scene(&mut self) -> Scene {
            self.life.update(
                OfficeFacts::of(&self.state, jiff::Timestamp::now()),
                &Moment {
                    now: self.now,
                    time_of_day: time(12, 0, 0, 0),
                    is_minimized: false,
                },
            )
        }

        fn frame(&mut self, events: Vec<Event>) -> Vec<UserAction> {
            self.seconds += self.between_frames;
            let input = RawInput {
                screen_rect: Some(self.space()),
                time: Some(self.seconds),
                events,
                ..RawInput::default()
            };
            let scene = self.scene();
            let mut actions = Vec::new();
            let tokens = tokens(ActualTheme::Light, true);
            let mut heights = HashMap::new();
            let output = self.context.run_ui(input, |ui| {
                remember_what_is_seen(ui, &self.state);
                for person in people(&self.state) {
                    let plate = Plate::of(ui, person, &tokens);
                    heights.insert(plate.person.role, plate.height);
                }
                office(
                    ui,
                    &self.state,
                    &scene,
                    &tokens,
                    &mut self.view,
                    &mut actions,
                );
            });
            self.drawn = Drawn::of(&output);
            output.drop_without_applying_deltas();
            self.heights = heights;
            actions
        }

        fn space(&self) -> Rect {
            Rect::from_min_size(Pos2::ZERO, self.size)
        }

        /// Where everything was in the last frame.
        fn map(&mut self) -> OfficeMap {
            let scene = self.scene();
            let map = OfficeMap::of(&scene, self.view.pixel, |role| self.heights[&role]);
            let by = self.view.origin - map.origin;
            map.translate(by)
        }

        fn click(&mut self, position: Pos2) -> Vec<UserAction> {
            let button = |pressed| Event::PointerButton {
                pos: position,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            let mut actions = self.frame(vec![Event::PointerMoved(position)]);
            actions.extend(self.frame(vec![button(true)]));
            actions.extend(self.frame(vec![button(false)]));
            actions
        }

        fn press(&mut self, key: Key) -> Vec<UserAction> {
            self.frame(vec![key_event(key, true), key_event(key, false)])
        }

        fn drag(&mut self, from: Pos2, to: Pos2) -> Vec<UserAction> {
            let button = |pos, pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            let frames = [
                Event::PointerMoved(from),
                button(from, true),
                Event::PointerMoved(to),
                button(to, false),
            ];
            let actions = frames.map(|event| self.frame(vec![event]));
            actions.concat()
        }

        fn open(&mut self, panel: Panel) {
            self.state.show_panel(panel);
            assert_eq!(self.state.panel(), panel);
            // Two for the office to be where it stays.
            self.frame(Vec::new());
            self.frame(Vec::new());
        }

        fn open_person(&mut self, role: Role) {
            let tab = PersonTab::Adjustments;
            self.open(Panel::Person { role, tab });
        }

        /// Far from everybody and from the buttons: in the sky, over the floor and below it.
        fn empty_places(&mut self) -> Vec<Pos2> {
            let map = self.map();
            let columns = map.people.iter().map(|person| person.column);
            let taken: Vec<Rect> = columns
                .chain(map.free_rooms.iter().map(|room| room.button))
                .map(|place| place.expand(8.0))
                .collect();
            let space = self.space().shrink(16.0);
            let mut places = Vec::new();
            for row in 0..12_u8 {
                for column in 0..12_u8 {
                    let part = vec2(f32::from(column), f32::from(row)) / 11.0;
                    let place = space.min + part * space.size();
                    if !taken.iter().any(|taken| taken.contains(place)) {
                        places.push(place);
                    }
                }
            }
            assert!(places.len() > 20, "{}", places.len());
            places
        }

        fn start(&mut self) {
            self.state.request_mut().unwrap().push_str("add");
            assert!(self.state.start().is_ok());
        }

        fn receive(&mut self, role: Role, event: AgentEvent) {
            let event = RunEvent::Agent { role, event };
            self.state.receive(BridgeEvent::Run(event));
        }

        fn ask_for_permission(&mut self, role: Role) {
            let (reply, decision) = sync_channel(1);
            let request = PermissionRequest::new("Bash".to_owned(), "rm".to_owned(), reply);
            self.receive(role, AgentEvent::Permission(request));
            self.requests.push(decision);
        }

        /// Whether the plate and the desk are seen, as much as they fit.
        fn sees(&mut self, role: Role) -> bool {
            let space = self.space();
            let column = self.map().place_of(role).unwrap().column;
            space.contains_rect(column)
        }
    }

    /// By the mouse alone, wherever they are: the office is dragged until each one is in the middle.
    #[test]
    fn a_click_on_each_person_of_the_largest_team_opens_them() {
        for size in SPACES {
            for (implementers, reviewers) in [(1, 1), (3, 3), (8, 8)] {
                let mut office = TestOffice::new(implementers, reviewers, size);
                for role in office.state.roles() {
                    let middle = office.space().center();
                    for _ in 0..12 {
                        let place = office.map().place_of(role).unwrap().column.center();
                        let way = (middle - place).clamp(vec2(-200.0, -200.0), vec2(200.0, 200.0));
                        office.drag(middle, middle + way);
                    }
                    let place = office.map().place_of(role).unwrap().column;
                    for point in [place.center_top() + vec2(0.0, 12.0), place.center()] {
                        assert_eq!(
                            office.click(point),
                            [UserAction::OpenPerson(role)],
                            "{implementers}+{reviewers} in {size}"
                        );
                    }
                }
            }
        }
    }

    /// Wherever they are: with the sheet in the corridor and beside the desk of who gets it, and on the way back.
    #[test]
    fn a_click_on_who_walks_opens_who_walks() {
        let mut office = TestOffice::with_movement(1, 1, vec2(1300.0, 900.0));
        office.start();
        let role = Role::Orchestrator;
        office.receive(role, AgentEvent::Started { model: None });
        // The other one is already there, or the two would cross at the door, one over the other.
        office.receive(Role::Implementer(1), AgentEvent::Started { model: None });
        for _ in 0..100 {
            office.now += Duration::from_millis(100);
            office.frame(Vec::new());
        }
        office.receive(role, AgentEvent::Finished);

        let desk = office.map().place_of(Role::Implementer(1)).unwrap().column;
        let (mut in_the_corridor, mut beside_the_desk, mut on_the_way_back) = (0, 0, 0);
        for _ in 0..200 {
            office.now += Duration::from_millis(100);
            let scene = office.scene();
            let character = scene.characters.iter().find(|one| one.role == role);
            let character = character.unwrap();
            if !character.pose.is_walking() {
                continue;
            }
            let place = area_of(character.at, office.view.origin, office.view.pixel).center();
            assert_eq!(
                office.click(place),
                [UserAction::OpenPerson(role)],
                "{character:?}"
            );
            office.open_person(role);
            assert_eq!(office.click(place), [UserAction::ClosePanel]);
            office.state.close_panel();
            match (character.pose, desk.contains(place)) {
                (Pose::Walking, _) => on_the_way_back += 1,
                (_, true) => beside_the_desk += 1,
                (_, false) => in_the_corridor += 1,
            }
        }
        assert!(in_the_corridor > 5, "{in_the_corridor}");
        assert!(beside_the_desk > 5, "{beside_the_desk}");
        assert!(on_the_way_back > 5, "{on_the_way_back}");
    }

    /// On the sofa, at the coffee machine or before the board, and also by the empty room.
    #[test]
    fn who_has_a_break_opens_by_a_click_on_them_and_on_the_own_room() {
        let mut office = TestOffice::with_movement(1, 1, vec2(1300.0, 900.0));
        office.start();
        let role = Role::Orchestrator;
        office.receive(role, AgentEvent::Started { model: None });
        office.receive(role, AgentEvent::Finished);
        office.receive(Role::Implementer(1), AgentEvent::Started { model: None });

        let room = office.map().place_of(role).unwrap().column;
        let mut places = std::collections::HashSet::new();
        for _ in 0..1_000 {
            office.now += Duration::from_secs(5);
            let scene = office.scene();
            let mut people = scene.characters.iter();
            let who = people.find(|one| one.role == role).unwrap();
            if who.pose.is_walking() || !scene.common_area.contains(who.at.tile()) {
                continue;
            }
            let place = area_of(who.at, office.view.origin, office.view.pixel).center();
            assert_eq!(
                office.click(place),
                [UserAction::OpenPerson(role)],
                "{who:?}"
            );
            assert_eq!(
                office.click(room.center()),
                [UserAction::OpenPerson(role)],
                "{who:?}"
            );
            places.insert(who.at.tile());
        }
        assert!(places.len() > 5, "{}", places.len());
    }

    #[test]
    fn each_person_opens_with_the_keyboard_and_is_brought_into_view() {
        for size in SPACES {
            let mut office = TestOffice::new(5, 5, size);
            for role in office.state.roles() {
                office.press(Key::Tab);
                office.frame(Vec::new());
                office.frame(Vec::new());
                assert!(office.sees(role), "{role:?} in {size}");
                assert_eq!(office.press(Key::Enter), [UserAction::OpenPerson(role)]);
            }
        }
    }

    /// The plate says that they wait, and the room is dark: without this nobody knows why.
    #[test]
    fn who_did_not_come_in_yet_is_told_by_the_tooltip_and_by_the_screen_reader() {
        let mut office = TestOffice::with_movement(1, 1, vec2(1300.0, 900.0));
        office.context.enable_accesskit();
        office.start();
        let role = Role::Implementer(1);
        let name = |office: &TestOffice, words: &str| {
            let title = texts::role_title(role);
            let nodes = office.drawn.nodes.iter();
            nodes
                // The tooltip has the same words.
                .filter(|(_, _, node)| node.role() == accesskit::Role::Button)
                .filter(|(name, _, _)| name.contains(&title) && name.contains(words))
                .count()
        };
        let room = office.map().place_of(role).unwrap().column.center();
        office.frame(vec![Event::PointerMoved(room)]);
        for _ in 0..5 {
            office.frame(Vec::new());
        }
        assert_eq!(name(&office, texts::NOT_HERE_YET), 1);
        assert!(office.drawn.place_of(texts::NOT_HERE_YET).is_some());

        office.receive(role, AgentEvent::Started { model: None });
        office.now += Duration::from_secs(20);
        office.frame(Vec::new());
        office.frame(Vec::new());
        assert_eq!(name(&office, texts::NOT_HERE_YET), 0);
        assert_eq!(name(&office, texts::desk_status(&DeskStatus::Working)), 1);
        assert_eq!(office.drawn.place_of(texts::NOT_HERE_YET), None);
    }

    #[test]
    fn a_click_over_a_free_room_adds_one_more() {
        let mut office = TestOffice::new(1, 1, vec2(1300.0, 700.0));
        let map = office.map();
        let [implementer, reviewer] = [0, 1].map(|side| map.free_rooms[side].button.center());
        assert_eq!(office.click(implementer), [UserAction::AddImplementer]);
        assert_eq!(office.click(reviewer), [UserAction::AddReviewer]);
        office.start();
        assert_eq!(office.click(implementer), []);
        assert_eq!(office.click(reviewer), []);
    }

    #[test]
    fn a_click_on_who_is_open_closes_and_on_somebody_else_changes() {
        let (open, other) = (Role::Implementer(1), Role::Reviewer(1));
        let mut office = TestOffice::new(1, 1, vec2(1300.0, 700.0));
        office.open_person(open);
        let place = *office.map().place_of(open).unwrap();
        for point in [place.plate.center(), place.column.center_bottom()] {
            let point = point - vec2(0.0, 12.0);
            assert_eq!(office.click(point), [UserAction::ClosePanel]);
        }
        let another = office.map().place_of(other).unwrap().plate.center();
        assert_eq!(office.click(another), [UserAction::OpenPerson(other)]);

        office.state.close_panel();
        office.frame(Vec::new());
        let same = office.map().place_of(open).unwrap().plate.center();
        assert_eq!(office.click(same), [UserAction::OpenPerson(open)]);
    }

    /// The first click may move the office, and then the second one is over something else. Windows waits 500 ms for it.
    #[test]
    fn the_second_click_of_a_double_one_does_nothing() {
        let role = Role::Implementer(1);
        // Three frames from one click to the next one.
        for (between_clicks, is_double) in [(0.12, true), (0.30, true), (0.45, true), (0.52, false)]
        {
            let second = |action| if is_double { Vec::new() } else { vec![action] };
            let mut office = TestOffice::new(1, 1, vec2(1300.0, 700.0));
            office.between_frames = between_clicks / 3.0;
            let place = office.map().place_of(role).unwrap().plate.center();
            assert_eq!(office.click(place), [UserAction::OpenPerson(role)]);
            office.state.open_person(role);
            let actions = office.click(place);
            assert_eq!(actions, second(UserAction::ClosePanel), "{between_clicks}");

            office.size.x = 640.0;
            let place = office.empty_places()[0];
            for _ in 0..40 {
                office.frame(Vec::new());
            }
            assert_eq!(office.click(place), [UserAction::ClosePanel]);
            let actions = office.click(place);
            assert_eq!(actions, second(UserAction::ClosePanel), "{between_clicks}");
        }
    }

    /// For egui it is the third one of a triple click, whose time is twice as long.
    #[test]
    fn a_click_some_time_after_a_double_one_counts() {
        let role = Role::Implementer(1);
        let mut office = TestOffice::new(1, 1, vec2(1300.0, 700.0));
        office.between_frames = 0.04;
        let place = office.map().place_of(role).unwrap().plate.center();
        assert_eq!(office.click(place), [UserAction::OpenPerson(role)]);
        office.state.open_person(role);
        assert_eq!(office.click(place), []);
        for _ in 0..10 {
            office.frame(Vec::new());
        }
        assert_eq!(office.click(place), [UserAction::ClosePanel]);
    }

    /// A slow frame receives both clicks. The first one still counts.
    #[test]
    fn a_double_click_in_a_single_frame_is_one_click() {
        let role = Role::Implementer(1);
        let mut office = TestOffice::new(1, 1, vec2(1300.0, 700.0));
        let place = office.map().place_of(role).unwrap().plate.center();
        let button = |pressed| Event::PointerButton {
            pos: place,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let both = || vec![button(true), button(false), button(true), button(false)];
        office.frame(vec![Event::PointerMoved(place)]);
        assert_eq!(office.frame(both()), [UserAction::OpenPerson(role)]);
        office.open_person(role);
        for _ in 0..5 {
            office.frame(Vec::new());
        }
        assert_eq!(office.frame(both()), [UserAction::ClosePanel]);
    }

    #[test]
    fn a_click_where_nobody_is_closes_only_the_panel_of_a_person() {
        let mut office = TestOffice::new(1, 2, vec2(1300.0, 800.0));
        let places = office.empty_places();
        office.open_person(Role::Reviewer(2));
        for place in &places {
            assert_eq!(office.click(*place), [UserAction::ClosePanel], "{place}");
        }
        for panel in [Panel::Closed, Panel::Settings, Panel::Check] {
            office.open(panel);
            for place in places.iter().step_by(7) {
                assert_eq!(office.click(*place), [], "{panel:?} at {place}");
            }
        }
    }

    /// In a large office, where they really move it.
    #[test]
    fn moving_the_office_never_closes_the_panel() {
        let mut office = TestOffice::new(6, 6, SPACES[0]);
        office.open_person(Role::Orchestrator);
        let places = office.empty_places();
        let start = office.view.origin;
        for place in places.iter().step_by(5) {
            for by in [vec2(40.0, 0.0), vec2(-8.0, 3.0)] {
                assert_eq!(office.drag(*place, *place + by), [], "{place} by {by}");
            }
            // It comes back to where it began.
            let way = [vec2(30.0, 0.0), Vec2::ZERO].map(|by| Event::PointerMoved(*place + by));
            let button = |pressed| Event::PointerButton {
                pos: *place,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            let mut events = vec![button(true)];
            events.extend(way);
            events.push(button(false));
            for event in events {
                assert_eq!(office.frame(vec![event]), [], "{place}");
            }
        }
        assert_ne!(office.view.origin, start);

        let place = places[0];
        let wheel = |modifiers| Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: vec2(0.0, -1.0),
            phase: bevy_egui::egui::TouchPhase::Move,
            modifiers,
        };
        let turn = Event::PointerMoved(place);
        for event in [
            wheel(Modifiers::NONE),
            wheel(Modifiers::CTRL),
            Event::Zoom(1.2),
        ] {
            assert_eq!(office.frame(vec![turn.clone(), event]), []);
            assert_eq!(office.frame(Vec::new()), []);
        }
    }

    /// Also one that is off: it still looks like a button.
    #[test]
    fn a_button_over_the_office_does_not_close_the_panel() {
        let role = Role::Implementer(1);
        let mut office = TestOffice::new(1, 1, vec2(1300.0, 700.0));
        office.open_person(role);
        let map = office.map();
        let [add_implementer, add_reviewer] = [0, 1].map(|side| map.free_rooms[side].button);
        let add = add_implementer.center();
        assert_eq!(office.click(add), [UserAction::AddImplementer]);
        office.start();
        office.open_person(role);
        for place in [add_implementer, add_reviewer] {
            assert_eq!(office.click(place.center()), []);
        }

        reach_the_limit(&mut office, role, None);
        let change = office.drawn.place_of(texts::CHANGE).unwrap().center();
        let choose = UserAction::ChooseAnotherAgent(role);
        assert_eq!(office.click(change), [choose]);
    }

    /// A permission request opens its person by itself, and the user may be in the middle of a click.
    #[test]
    fn what_opens_during_a_click_is_not_closed_by_it() {
        let role = Role::Implementer(1);
        for on_the_person in [true, false] {
            let mut office = TestOffice::new(1, 1, vec2(1300.0, 700.0));
            office.start();
            office.open_person(Role::Reviewer(1));
            let place = if on_the_person {
                office.map().place_of(role).unwrap().plate.center()
            } else {
                office.empty_places()[0]
            };
            let button = |pressed| Event::PointerButton {
                pos: place,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            office.frame(vec![Event::PointerMoved(place)]);
            office.frame(vec![button(true)]);
            office.ask_for_permission(role);
            let actions = office.frame(vec![button(false)]);
            assert!(!actions.contains(&UserAction::ClosePanel), "{actions:?}");
        }
    }

    #[test]
    fn enter_on_who_is_open_closes_once() {
        let role = Role::Orchestrator;
        let mut office = TestOffice::new(1, 1, vec2(1300.0, 700.0));
        office.press(Key::Tab);
        assert_eq!(office.press(Key::Enter), [UserAction::OpenPerson(role)]);
        office.open_person(role);
        assert_eq!(office.press(Key::Enter), [UserAction::ClosePanel]);
        // The system repeats a key that stays down.
        let enter = || vec![key_event(Key::Enter, true)];
        assert_eq!(office.frame(enter()), [UserAction::ClosePanel]);
        assert_eq!(office.frame(enter()), []);
        assert_eq!(office.frame(enter()), []);
    }

    /// A person at work whose usage ends, with the time of the renewal.
    fn reach_the_limit(office: &mut TestOffice, role: Role, resets_at: Option<&str>) {
        let weekly = QuotaWindow {
            kind: WindowKind::Weekly,
            used_percent: 100,
            resets_at: resets_at.map(|time| ResetTime::Iso8601(time.to_owned())),
        };
        office.receive(role, AgentEvent::Quota(vec![weekly]));
        let error = AgentError::LimitReached("words".to_owned());
        office.receive(role, AgentEvent::Failed(error));
        office.frame(Vec::new());
        assert!(office.state.offers_another_agent(role));
    }

    /// The pixels of the art would jump in front of the user in the middle of a run.
    #[test]
    fn a_reached_limit_does_not_change_the_enlargement() {
        for (implementers, reviewers, size) in [
            (1, 1, vec2(1440.0, 720.0)),
            (2, 2, vec2(1920.0, 853.0)),
            (1, 2, IN_THE_SMALLEST_WINDOW),
        ] {
            // Also one pixel less than what an enlargement needs, where any growth counts.
            for less in 0..60_u8 {
                let size = size - vec2(0.0, f32::from(less) * 4.0);
                let mut office = TestOffice::new(implementers, reviewers, size);
                office.start();
                let before = office.view.pixel;
                for role in office.state.roles() {
                    reach_the_limit(&mut office, role, Some("2999-01-02T14:25:38Z"));
                    assert_eq!(office.view.pixel, before, "{role:?} in {size}");
                }
            }
        }
    }

    /// The plates of the sides start lower than the one of the orchestrator, and have that space to grow.
    #[test]
    fn the_limit_of_a_reviewer_or_of_an_implementer_takes_no_space_of_the_office() {
        for (implementers, reviewers) in [(1, 1), (1, 2), (3, 3)] {
            let mut office = TestOffice::new(implementers, reviewers, IN_THE_SMALLEST_WINDOW);
            office.start();
            let before = office.map().size;
            for role in office.state.roles().into_iter().skip(1) {
                reach_the_limit(&mut office, role, Some("2999-01-02T14:25:38Z"));
                assert_eq!(office.map().size, before, "{role:?}");
            }
        }
    }

    /// At the start, without the wheel of the mouse. Only a part of the common area, where nobody works, may be cut.
    #[test]
    fn everybody_of_a_new_user_is_seen_in_the_smallest_window() {
        for reviewers in [1, 2] {
            let mut office = TestOffice::new(1, reviewers, IN_THE_SMALLEST_WINDOW);
            office.frame(Vec::new());
            let (map, space) = (office.map(), office.space());
            let of_people = map.people.iter().map(|person| person.column);
            for place in of_people.chain(map.free_rooms.iter().map(|room| room.button)) {
                assert!(
                    space.contains_rect(place),
                    "{reviewers}: {place} in {space}"
                );
            }
        }
        let space = IN_THE_SMALLEST_WINDOW;
        let mut office = TestOffice::new(1, 2, space);

        let screen = DrawnScreen::new();
        screen.drawn(|ui: &mut Ui, tokens: &Tokens| {
            let window = ui.max_rect().height();
            top_bar(ui, &office.state, tokens, &mut Vec::new());
            request_bar(ui, &mut office.state, tokens, &mut Vec::new());
            let left = ui.available_rect_before_wrap().height();
            assert!(left >= space.y, "{left} of {window}");
        });
    }

    /// The user has to know which agent ran out, right where another one is chosen.
    #[test]
    fn with_a_reached_limit_the_plate_tells_the_agent_and_every_text_is_whole() {
        const MARGIN: f32 = 3.0;
        let now = jiff::Timestamp::now();
        let hours = |hours: i64| (now + jiff::SignedDuration::from_hours(hours)).to_string();
        for time in [
            None,
            Some(hours(2)),
            Some(hours(-2)),
            Some("2999-08-28T08:58:00Z".to_owned()),
            Some("2020-08-28T08:58:00Z".to_owned()),
        ] {
            let mut office = TestOffice::new(1, 2, IN_THE_SMALLEST_WINDOW);
            office.start();
            for role in office.state.roles() {
                reach_the_limit(&mut office, role, time.as_deref());
                let plate = office.map().place_of(role).unwrap().plate;
                let inside = plate.shrink(FRAME_WIDTH).shrink2(vec2(MARGIN, 0.0));
                let texts = office.drawn.texts.iter();
                let texts: Vec<_> = texts.filter(|(_, area)| plate.intersects(*area)).collect();
                let case = format!("{role:?}, {time:?}: {texts:?} in {inside}");

                let agent = people(&office.state)
                    .into_iter()
                    .find(|one| one.role == role);
                let agent = agent.unwrap().agent;
                assert!(texts.iter().any(|(text, _)| text == agent), "{case}");
                assert!(
                    texts.iter().any(|(text, _)| text == texts::CHANGE),
                    "{case}"
                );
                for (index, (text, area)) in texts.iter().enumerate() {
                    assert!(!text.ends_with('…'), "{text}: {case}");
                    assert!(inside.contains_rect(*area), "{text}: {case}");
                    for (other, its_area) in &texts[..index] {
                        assert!(!its_area.intersects(*area), "{text}, {other}: {case}");
                    }
                }
            }
        }
    }

    /// Every text of a plate about a limit is whole, with the widths of the real letters, in the narrowest plate.
    #[test]
    fn the_renewal_is_never_cut() {
        let screen = DrawnScreen::new();
        screen.drawn(|ui: &mut Ui, tokens: &Tokens| {
            let zone = TimeZone::UTC;
            let now = "2026-12-31T20:00:00Z".parse().unwrap();
            for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
                let scene = OfficeLife::default().update(
                    OfficeFacts::of(&OfficeState::new(UserSettings::default()), now),
                    &Moment {
                        now: Instant::now(),
                        time_of_day: time(12, 0, 0, 0),
                        is_minimized: false,
                    },
                );
                let pixel = PixelSize::that_fits(Vec2::ZERO, scale, |_| Vec2::splat(1.0));
                let map = OfficeMap::of(&scene, pixel, |_| 0.0);
                for person in &map.people {
                    let width = person.plate.width() - 2.0 * PADDING_OF_A_PLATE.x;
                    for time in [
                        None,
                        Some("2026-12-28T08:58:00Z"),
                        Some("2026-12-31T08:58:00Z"),
                        Some("2027-01-02T00:00:00Z"),
                        Some("2028-08-28T08:58:00Z"),
                        Some("2888-08-28T08:58:00Z"),
                        Some("2025-08-28T08:58:00Z"),
                    ] {
                        let time = time.map(|time| ResetTime::Iso8601(time.to_owned()));
                        for text in texts::renewal_lines(time.as_ref(), &zone, now) {
                            let line = small_line(&text, tokens.plate.ink);
                            let galley = one_line(ui, &line, width);
                            assert!(!galley.elided, "{text} at {scale} for {:?}", person.role);
                        }
                    }
                    let status = DeskStatus::LimitReached { resets_at: None };
                    let status = small_line(&status_text(&status), tokens.plate.ink);
                    assert!(!one_line(ui, &status, width).elided, "at {scale}");
                    let beside_the_button = width - SPACE_BESIDE_CHANGE - change_button_width(ui);
                    for agent in ["Claude", "Gemini", "Codex"] {
                        let agent = small_line(agent, tokens.plate.ink);
                        let galley = one_line(ui, &agent, beside_the_button);
                        assert!(!galley.elided, "{} at {scale}", agent.text);
                    }
                }
            }
        });
    }

    #[test]
    fn the_button_to_change_the_agent_has_one_line() {
        let screen = DrawnScreen::new();
        let drawn = screen.drawn(|ui: &mut Ui, tokens: &Tokens| {
            let place = vec2(change_button_width(ui), HEIGHT_OF_CHANGE);
            let place = Rect::from_min_size(pos2(50.0, 50.0), place);
            another_agent_button(ui, place, Role::Reviewer(1), tokens, &mut Vec::new());
        });
        let text = drawn.place_of(texts::CHANGE).unwrap();
        assert!(text.height() < 1.5 * TEXT_SIZE_OF_A_PLATE, "{text}");
    }

    #[test]
    fn a_model_that_the_user_chose_has_its_own_line() {
        let mut settings = UserSettings::default();
        settings.team.implementers[0].model = Some("claude-opus".to_owned());
        let office = OfficeState::new(settings);
        let screen = DrawnScreen::new();
        screen.drawn(|ui: &mut Ui, tokens: &Tokens| {
            for person in people(&office) {
                let role = person.role;
                let plate = Plate::of(ui, person, tokens);
                let texts: Vec<&str> = plate.lines.iter().map(|line| line.text.as_str()).collect();
                if role == Role::Implementer(1) {
                    assert_eq!(texts[1..], ["Claude", "claude-opus"]);
                } else {
                    assert_eq!(texts.len(), 2, "{texts:?}");
                    assert!(texts[1].ends_with(" (padrão)"), "{texts:?}");
                }
            }
        });
    }

    #[test]
    fn a_large_office_opens_at_the_orchestrator() {
        for size in SPACES {
            let mut office = TestOffice::new(8, 8, size);
            office.frame(Vec::new());
            assert!(office.sees(Role::Orchestrator), "{size}");
            assert!(!office.sees(Role::Reviewer(8)), "{size}");
        }
    }

    #[test]
    fn who_starts_to_need_the_user_is_brought_into_view_once() {
        for size in SPACES {
            let mut office = TestOffice::new(6, 6, size);
            office.start();
            let mut answered = Instant::now();
            for role in [Role::Reviewer(6), Role::Implementer(6)] {
                office.requests.clear();
                assert!(!office.sees(role), "{role:?}");
                office.ask_for_permission(role);
                office.frame(Vec::new());
                office.frame(Vec::new());
                assert!(office.sees(role), "{role:?} in {size}");

                // The user looks somewhere else, and nothing pulls them back.
                let middle = office.space().center();
                let away = if matches!(role, Role::Reviewer(_)) {
                    -1.0
                } else {
                    1.0
                };
                for _ in 0..12 {
                    office.drag(middle, middle + vec2(away * 200.0, 0.0));
                }
                office.frame(Vec::new());
                assert!(!office.sees(role), "{role:?} in {size}");
                let request = office.state.current_request().unwrap().id;
                // Two answers one right after the other are a double click.
                answered += Duration::from_secs(1);
                assert!(office.state.deny(request, answered).is_some());
            }
        }
    }

    /// The panel takes the right side, where the clicked person may be. Afterwards the view is of the user: a notice that
    /// appears does not take it away.
    #[test]
    fn who_was_opened_is_seen_beside_the_panel_and_then_the_view_stays() {
        let mut office = TestOffice::new(1, 6, SPACES[0]);
        let role = Role::Reviewer(6);
        office.state.open_person(role);
        office.size = SPACES[1];
        office.frame(Vec::new());
        office.frame(Vec::new());
        assert!(office.sees(role));

        let middle = office.space().center();
        for _ in 0..12 {
            office.drag(middle, middle - vec2(200.0, 0.0));
        }
        assert!(!office.sees(role));
        office.size.y -= 90.0;
        office.frame(Vec::new());
        office.frame(Vec::new());
        assert!(!office.sees(role));
        // Now somebody needs the user, whoever is open.
        office.start();
        office.ask_for_permission(Role::Reviewer(5));
        office.frame(Vec::new());
        office.frame(Vec::new());
        assert!(office.sees(Role::Reviewer(5)));
    }

    #[test]
    fn an_office_that_fits_does_not_scroll() {
        let mut office = TestOffice::new(2, 2, vec2(1600.0, 1000.0));
        assert!(office.map().size.x <= 1600.0 && office.map().size.y <= 1000.0);
        let before = office.view.origin;
        for key in [Key::ArrowDown, Key::ArrowRight] {
            office.press(key);
            office.frame(Vec::new());
            assert_eq!(office.view.origin, before);
        }
    }

    /// Their room is put together where the user can watch it.
    #[test]
    fn who_was_just_added_is_brought_into_view() {
        let mut office = TestOffice::new(5, 5, SPACES[0]);
        assert!(office.state.add_implementer());
        office.frame(Vec::new());
        office.frame(Vec::new());
        assert!(office.sees(Role::Implementer(6)));
        assert!(office.state.add_reviewer());
        office.frame(Vec::new());
        office.frame(Vec::new());
        assert!(office.sees(Role::Reviewer(6)));
    }

    #[test]
    fn the_wheel_and_the_arrows_move_the_office() {
        let mut office = TestOffice::new(6, 6, SPACES[0]);
        let before = office.view.origin;
        office.press(Key::ArrowRight);
        office.frame(Vec::new());
        assert!(office.view.origin.x < before.x);

        let before = office.view.origin;
        office.frame(vec![
            Event::PointerMoved(office.space().center()),
            Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0.0, -40.0),
                phase: bevy_egui::egui::TouchPhase::Move,
                modifiers: Modifiers::NONE,
            },
        ]);
        for _ in 0..30 {
            office.frame(Vec::new());
        }
        assert!(office.view.origin.y < before.y);
    }

    #[test]
    fn the_pictures_start_on_a_whole_pixel_of_the_monitor() {
        for scale in [1.0, 1.25, 1.5, 1.75] {
            let mut office = TestOffice::new(2, 3, vec2(701.0, 433.0));
            office.context.set_zoom_factor(scale);
            office.frame(Vec::new());
            office.frame(Vec::new());
            let ppp = office.context.pixels_per_point();
            assert!((ppp - scale).abs() < 0.001);
            for length in [
                office.view.origin.x,
                office.view.origin.y,
                office.view.pixel.points,
            ] {
                let pixels = length * ppp;
                assert!((pixels - pixels.round()).abs() < 0.01, "{scale}: {pixels}");
            }
        }
    }

    /// An empty square would leave the state only in the color.
    #[test]
    fn every_status_has_its_own_icon() {
        let office = TestOffice::new(1, 1, SPACES[0]);
        let icons = [
            DeskStatus::Waiting,
            DeskStatus::Working,
            DeskStatus::NeedsYou,
            DeskStatus::Finished,
            DeskStatus::Failed,
            DeskStatus::Stopped,
            DeskStatus::LimitReached { resets_at: None },
        ]
        .map(|status| status_icon(&status));
        for (index, icon) in icons.iter().enumerate() {
            assert!(!icons[..index].contains(icon));
            let icon = icon.to_string();
            assert_eq!(drawable(&office.context, &icon), icon);
        }
    }
}
