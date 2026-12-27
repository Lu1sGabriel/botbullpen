//! Who is in the office, and how the user reaches each one, whatever the office looks like.
//!
//! A drawing of the office asks for the [`people`], decides where each one is, and gives that place to
//! [`person_area`]. The click, the keyboard, the tooltip and the screen reader are done here.

use bevy_egui::egui::util::IdTypeMap;
use bevy_egui::egui::{
    CursorIcon, Event, Id, Key, PointerButton, Popup, Rect, Response, Sense, Ui, WidgetInfo,
    WidgetType,
};
use botbullpen::orchestration::Role;
use botbullpen::presentation::agent_name;
use jiff::Timestamp;
use jiff::tz::TimeZone;

use super::UserAction;
use super::agent_text::drawable;
use super::escape_key::take_the_focus_after;
use crate::clean_text::CleanText;
use crate::office_state::{DeskStatus, OfficeState, Panel};
use crate::texts;

/// What the office shows about one role.
pub(super) struct Person {
    pub(super) role: Role,
    pub(super) name: String,
    pub(super) agent: &'static str,
    /// `None` is the default one of the agent.
    model: Option<CleanText>,
    pub(super) status: DeskStatus,
    /// When the agent can work again. Only with no usage left.
    renewal: Option<String>,
    /// The same, for the plate. With it the office also offers to choose another agent:
    /// [`UserAction::ChooseAnotherAgent`].
    pub(super) renewal_lines: Option<Vec<String>>,
    /// The panel shows this person.
    pub(super) is_open: bool,
}

/// Everybody, in the order in which they work.
pub(super) fn people(office: &OfficeState) -> Vec<Person> {
    office
        .roles()
        .into_iter()
        .map(|role| Person::of(role, office))
        .collect()
}

impl Person {
    fn of(role: Role, office: &OfficeState) -> Self {
        let assignment = office.assignment_of(role);
        let status = office.status_of(role);
        let (renewal, renewal_lines) = match &status {
            DeskStatus::LimitReached { resets_at } => {
                let (time, zone, now) = (resets_at.as_ref(), TimeZone::system(), Timestamp::now());
                (
                    Some(texts::renewal_text(time, &zone, now)),
                    Some(texts::renewal_lines(time, &zone, now)),
                )
            }
            _ => (None, None),
        };
        Self {
            role,
            name: texts::role_title(role),
            agent: assignment.map_or("", |assignment| agent_name(assignment.agent)),
            model: assignment
                .and_then(|assignment| assignment.model.as_deref())
                .map(CleanText::model),
            status,
            renewal,
            renewal_lines,
            is_open: who_is_open(office) == Some(role),
        }
    }

    /// The one that the user chose.
    pub(super) fn chosen_model(&self) -> Option<&str> {
        self.model.as_ref().map(CleanText::as_str)
    }

    /// In one line.
    pub(super) fn agent_and_model(&self) -> String {
        let model = self.chosen_model().unwrap_or(texts::WITH_DEFAULT_MODEL);
        format!("{} {model}", self.agent)
    }

    fn model(&self) -> &str {
        self.chosen_model().unwrap_or(texts::DEFAULT_MODEL)
    }

    /// The same one in every frame.
    pub(super) fn id(&self) -> Id {
        Id::new(match self.role {
            Role::Orchestrator => ("person", 0, 0),
            Role::Implementer(number) => ("person", 1, number),
            Role::Reviewer(number) => ("person", 2, number),
        })
    }

    /// Everything in one text, for the tooltip and for a screen reader.
    fn whole(&self) -> String {
        let mut whole = format!(
            "{}, {}\n{}, {}",
            self.name,
            texts::desk_status(&self.status),
            self.agent,
            self.model()
        );
        if let Some(renewal) = &self.renewal {
            whole = format!("{whole}\n{}: {renewal}", texts::RENEWAL);
        }
        whole
    }
}

/// The place where a click, or Enter with the focus of the keyboard, opens the person, or closes the panel of who is
/// open. It draws nothing: the answer tells whether it has the focus or the mouse over it, and the drawing has to show
/// both.
pub(super) fn person_area(
    ui: &Ui,
    area: Rect,
    person: &Person,
    actions: &mut Vec<UserAction>,
) -> Response {
    let response = ui
        .interact(area, person.id(), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_ui_at_pointer(|ui| {
            ui.label(drawable(ui.ctx(), &person.whole()));
        });
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::Button, true, person.is_open, person.whole())
    });
    let shows_this_one = |panel| matches!(panel, Panel::Person { role, .. } if role == person.role);
    take_the_focus_after(&response, shows_this_one);
    actions.extend(click_on_person(&response, person));
    response
}

/// What a click on the desk, or on the person who is walking, does.
pub(super) fn click_on_person(response: &Response, person: &Person) -> Option<UserAction> {
    if !is_a_new_click(response) {
        return None;
    }
    let is_the_mouse = response.clicked_by(PointerButton::Primary);
    let closes = person.is_open
        && (!is_the_mouse || who_was_open_at_the_press(response) == Some(person.role));
    Some(if closes {
        UserAction::ClosePanel
    } else {
        UserAction::OpenPerson(person.role)
    })
}

/// The empty part of the office was clicked. Only a person leaves by it: the user may be reading a result or changing the
/// settings while looking at the office.
pub(super) fn click_on_nobody(response: &Response, office: &OfficeState) -> Option<UserAction> {
    let open = who_is_open(office)?;
    let closes = is_a_new_click(response) && who_was_open_at_the_press(response) == Some(open);
    closes.then_some(UserAction::ClosePanel)
}

/// Not the second one of a double click, which may already be over something else: the panel changes the space of the
/// office. Nor a key that is held, which would open and close without end.
fn is_a_new_click(response: &Response) -> bool {
    let clicks_in_a_row = if response.triple_clicked() {
        3
    } else if response.double_clicked() {
        2
    } else {
        1
    };
    let is_release = |event: &&Event| {
        matches!(
            event,
            Event::PointerButton {
                button: PointerButton::Primary,
                pressed: false,
                ..
            }
        )
    };
    let is_held = |event: &Event| {
        matches!(
            event,
            Event::Key {
                key: Key::Enter | Key::Space,
                repeat: true,
                ..
            }
        )
    };
    response.clicked()
        && response.ctx.input(|input| {
            // A slow frame receives all of them at once, and then the first one is also new.
            let has_the_first = input.events.iter().filter(is_release).count() >= clicks_in_a_row;
            (clicks_in_a_row == 1 || has_the_first) && !input.events.iter().any(is_held)
        })
}

fn who_is_open(office: &OfficeState) -> Option<Role> {
    match office.panel() {
        Panel::Person { role, .. } => Some(role),
        _ => None,
    }
}

/// Called in every frame before anybody is drawn. A permission request opens its person by itself, and a click that began
/// before must not close it. One that began with an open menu only closes the menu.
pub(super) fn remember_who_is_open_at_the_press(ui: &Ui, office: &OfficeState) {
    if ui.input(|input| input.pointer.any_pressed()) {
        let open = who_is_open(office).filter(|_| !Popup::is_any_open(ui.ctx()));
        ui.data_mut(|data| data.insert_temp(open_at_the_press(), open));
    }
}

fn who_was_open_at_the_press(response: &Response) -> Option<Role> {
    let open = |data: &IdTypeMap| data.get_temp::<Option<Role>>(open_at_the_press());
    response.ctx.data(open).flatten()
}

fn open_at_the_press() -> Id {
    Id::new("who was open at the press")
}
