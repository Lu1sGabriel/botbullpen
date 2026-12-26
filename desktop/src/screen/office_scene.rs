//! The office: one desk for each role, in the space that the bars leave.
//!
//! Bevy draws the furniture ([`Drawing`]), and egui writes over it and receives the clicks. This is only one way
//! to draw the office: who is there and how to reach each person are in [`office_people`](super::office_people).

use bevy_egui::egui::text::{LayoutJob, TextWrapping};
use bevy_egui::egui::{
    Align2, Button, CentralPanel, Color32, CornerRadius, FontId, Frame, Galley, Rect, Response,
    RichText, ScrollArea, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo, WidgetType, pos2, vec2,
};
use botbullpen::orchestration::Role;

use super::UserAction;
use super::agent_text::drawable;
use super::office_layout::{Group, arrange};
use super::office_people::{Person, people, person_area};
use super::office_shapes::{DeskLook, Drawing, text_area};
use super::theme::{SMALL_TEXT_SIZE, Tokens};
use crate::office_state::{DeskStatus, OfficeState};
use crate::texts;

const NAME_SIZE: f32 = 17.0;

/// Draws the office in what is left of `ui`.
pub(super) fn office(
    ui: &mut Ui,
    office: &OfficeState,
    tokens: &Tokens,
    drawing: &mut Drawing,
    actions: &mut Vec<UserAction>,
) {
    drawing.clear();
    CentralPanel::default().frame(Frame::NONE).show(ui, |ui| {
        ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| furnish(ui, office, tokens, drawing, actions));
    });
}

fn furnish(
    ui: &mut Ui,
    office: &OfficeState,
    tokens: &Tokens,
    drawing: &mut Drawing,
    actions: &mut Vec<UserAction>,
) {
    let space = ui.available_size();
    let people = people(office);
    let roles: Vec<Role> = people.iter().map(|person| person.role).collect();
    let layout = arrange(&roles, space);
    let (_, area) = ui.allocate_space(layout.size);
    let start = area.min.to_vec2();

    for rug in &layout.rugs {
        drawing.rug(rug.translate(start), tokens);
    }
    for arrow in &layout.arrows {
        drawing.arrow(*arrow + start, layout.direction, tokens);
    }
    // The layout keeps the order of the roles.
    for (person, (_, rect)) in people.iter().zip(&layout.desks) {
        desk(ui, rect.translate(start), person, tokens, drawing, actions);
    }
    for (group, rect) in &layout.add_buttons {
        add_button(ui, rect.translate(start), *group, office, tokens, actions);
    }
}

fn desk(
    ui: &mut Ui,
    rect: Rect,
    person: &Person,
    tokens: &Tokens,
    drawing: &mut Drawing,
    actions: &mut Vec<UserAction>,
) {
    let look = desk_look(ui, person, tokens);
    // Also out of the visible part, for the keyboard to get there.
    let response = person_area(ui, rect, person, actions);
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    if !ui.is_rect_visible(rect) {
        return;
    }
    drawing.desk(rect, look, tokens);
    write_on_desk(ui, rect, person, tokens);
    show_focus(ui, &response, rect, tokens);
    if person.offers_another_agent {
        another_agent_button(ui, rect, person.role, actions);
    }
}

fn desk_look(ui: &Ui, person: &Person, tokens: &Tokens) -> DeskLook {
    let seconds = tokens.transition.as_secs_f32();
    let part = |name: &str, value| {
        ui.ctx()
            .animate_bool_with_time(person.id().with(name), value, seconds)
    };
    let needs_you = person.status == DeskStatus::NeedsYou;
    DeskLook {
        is_working: part("working", needs_you || person.status == DeskStatus::Working),
        needs_you: part("needs you", needs_you),
        is_open: part("open", person.is_open),
    }
}

fn write_on_desk(ui: &Ui, desk: Rect, person: &Person, tokens: &Tokens) {
    let area = text_area(desk);
    let colors = &tokens.desk;
    let small = FontId::proportional(SMALL_TEXT_SIZE);
    let name = line(
        ui,
        &person.name,
        FontId::proportional(NAME_SIZE),
        colors.ink,
        area.width(),
    );
    let agent = line(
        ui,
        person.agent,
        small.clone(),
        colors.ink_muted,
        area.width(),
    );
    let detail = person.renewal.as_deref().unwrap_or_else(|| person.model());
    let detail = line(ui, detail, small, colors.ink_muted, area.width());

    let painter = ui.painter();
    let mut top = area.top();
    for galley in [name, agent, detail] {
        let height = galley.size().y;
        painter.galley(pos2(area.left(), top), galley, colors.ink);
        top += height + 2.0;
    }
    write_status(ui, area, &person.status, tokens);
}

/// At the bottom of the desk, where the eye finds it in every desk. The one that needs the user is filled.
fn write_status(ui: &Ui, area: Rect, status: &DeskStatus, tokens: &Tokens) {
    let needs_you = *status == DeskStatus::NeedsYou;
    let color = if needs_you {
        tokens.on_attention
    } else {
        status_color(status, tokens)
    };
    let text = format!("{}  {}", status_icon(status), texts::desk_status(status));
    let galley = line(ui, &text, FontId::proportional(15.0), color, area.width());
    let position = Align2::LEFT_BOTTOM
        .anchor_size(area.left_bottom(), galley.size())
        .min;
    if needs_you {
        let chip = Rect::from_min_size(position, galley.size()).expand2(vec2(8.0, 4.0));
        ui.painter().rect_filled(
            chip.translate(vec2(8.0, 0.0)),
            CornerRadius::same(tokens.radius_small),
            tokens.attention,
        );
        ui.painter()
            .galley(position + vec2(8.0, 0.0), galley, color);
    } else {
        ui.painter().galley(position, galley, color);
    }
}

fn status_color(status: &DeskStatus, tokens: &Tokens) -> Color32 {
    let colors = &tokens.desk;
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

fn status_icon(status: &DeskStatus) -> char {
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

/// One line, cut with an ellipsis where the space ends.
fn line(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32) -> std::sync::Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(drawable(ui.ctx(), text).into_owned(), font, color);
    job.wrap = TextWrapping::truncate_at_width(width);
    ui.painter().layout_job(job)
}

fn show_focus(ui: &Ui, response: &Response, rect: Rect, tokens: &Tokens) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(tokens.radius),
            Stroke::new(tokens.focus_width, tokens.focus),
            StrokeKind::Outside,
        );
    } else if response.hovered() {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(tokens.radius),
            Stroke::new(1.5, tokens.ink),
            StrokeKind::Outside,
        );
    }
}

/// Beside the state. It is short to fit there, and its tooltip and its accessible name say the rest.
fn another_agent_button(ui: &mut Ui, desk: Rect, role: Role, actions: &mut Vec<UserAction>) {
    const WIDTH: f32 = 62.0;
    let area = text_area(desk);
    let place = Rect::from_min_max(pos2(area.right() - WIDTH, area.bottom() - 25.0), area.max);
    let explanation = texts::choose_another_agent(role);
    let response = ui
        .put(
            place,
            Button::new(RichText::new(texts::CHANGE).size(SMALL_TEXT_SIZE)),
        )
        .on_hover_text(&explanation);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &explanation));
    if response.clicked() {
        actions.push(UserAction::ChooseAnotherAgent(role));
    }
}

fn add_button(
    ui: &mut Ui,
    rect: Rect,
    group: Group,
    office: &OfficeState,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let (text, action) = match group {
        // It never has this button.
        Group::Orchestrator => return,
        Group::Implementers => (texts::ADD_IMPLEMENTER, UserAction::AddImplementer),
        Group::Reviewers => (texts::ADD_REVIEWER, UserAction::AddReviewer),
    };
    let button = Button::new(format!("+  {text}"))
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::new(1.0, tokens.field_edge))
        .min_size(rect.size());
    // The team cannot change during a run.
    let ui = &mut ui.new_child(UiBuilder::new().max_rect(rect));
    if ui.add_enabled(!office.is_running(), button).clicked() {
        actions.push(action);
    }
}

#[cfg(test)]
mod tests {
    use bevy_egui::egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Vec2};

    use super::*;
    use crate::screen::theme::{ActualTheme, fonts, tokens};
    use crate::user_settings::UserSettings;

    const SIZE: Vec2 = vec2(1024.0, 456.0);

    /// The office alone, without Bevy: each call is a frame with these events.
    struct TestOffice {
        context: Context,
        state: OfficeState,
    }

    impl TestOffice {
        fn new() -> Self {
            let context = Context::default();
            context.set_fonts(fonts());
            let mut office = Self {
                context,
                state: OfficeState::new(UserSettings::default()),
            };
            office.frame(Vec::new());
            office
        }

        fn frame(&mut self, events: Vec<Event>) -> Vec<UserAction> {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
                events,
                ..RawInput::default()
            };
            let mut actions = Vec::new();
            let tokens = tokens(ActualTheme::Light, true);
            let mut drawing = Drawing::default();
            self.context
                .run_ui(input, |ui| {
                    office(ui, &self.state, &tokens, &mut drawing, &mut actions);
                })
                .drop_without_applying_deltas();
            assert_ne!(drawing, Drawing::default());
            actions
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
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }])
        }
    }

    #[test]
    fn a_click_on_a_desk_opens_its_person() {
        let mut office = TestOffice::new();
        let layout = arrange(&office.state.roles(), SIZE);
        for (role, desk) in layout.desks {
            assert_eq!(office.click(desk.center()), [UserAction::OpenPerson(role)]);
        }
    }

    #[test]
    fn a_click_below_a_group_adds_one_more() {
        let mut office = TestOffice::new();
        let layout = arrange(&office.state.roles(), SIZE);
        let clicks: Vec<UserAction> = layout
            .add_buttons
            .iter()
            .flat_map(|(_, button)| office.click(button.center()))
            .collect();
        assert_eq!(
            clicks,
            [UserAction::AddImplementer, UserAction::AddReviewer]
        );
    }

    #[test]
    fn a_desk_opens_with_the_keyboard() {
        let mut office = TestOffice::new();
        office.press(Key::Tab);
        office.frame(Vec::new());
        assert_eq!(
            office.press(Key::Enter),
            [UserAction::OpenPerson(Role::Orchestrator)]
        );
    }

    /// An empty square would leave the state only in the color.
    #[test]
    fn every_status_has_its_own_icon() {
        let office = TestOffice::new();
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
