//! Who is in the office, and how the user reaches each one, whatever the office looks like.
//!
//! A drawing of the office asks for the [`people`], decides where each one is, and gives that place to
//! [`person_area`]. The click, the keyboard, the tooltip and the screen reader are done here.

use bevy_egui::egui::{CursorIcon, Id, Rect, Response, Sense, Ui, WidgetInfo, WidgetType};
use botbullpen::orchestration::Role;
use botbullpen::presentation::agent_name;
use jiff::Timestamp;
use jiff::tz::TimeZone;

use super::UserAction;
use super::agent_text::drawable;
use crate::clean_text::CleanText;
use crate::office_life::{Occupancy, Scene};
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
    /// They wait for the work, and the room is still empty.
    is_not_here_yet: bool,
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
            is_open: matches!(office.panel(), Panel::Person { role: open, .. } if open == role),
            is_not_here_yet: false,
        }
    }

    /// The same one, with what only the scene tells.
    pub(super) fn seen_in(mut self, scene: &Scene) -> Self {
        let has_an_empty_room = scene
            .stations
            .iter()
            .any(|station| station.role == self.role && station.occupancy == Occupancy::Empty);
        self.is_not_here_yet = self.status == DeskStatus::Waiting && has_an_empty_room;
        self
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

    pub(super) fn tooltip(&self, ui: &mut Ui) {
        ui.label(drawable(ui.ctx(), &self.whole()));
    }

    /// Everything in one text, for the tooltip and for a screen reader.
    fn whole(&self) -> String {
        let status = if self.is_not_here_yet {
            texts::NOT_HERE_YET
        } else {
            texts::desk_status(&self.status)
        };
        let mut whole = format!("{}, {status}\n{}, {}", self.name, self.agent, self.model());
        if let Some(renewal) = &self.renewal {
            whole = format!("{whole}\n{}: {renewal}", texts::RENEWAL);
        }
        whole
    }
}

/// The place where a click, or Enter with the focus of the keyboard, opens the person. It draws nothing: the answer
/// tells whether it has the focus or the mouse over it, and the drawing has to show both.
pub(super) fn person_area(
    ui: &Ui,
    area: Rect,
    person: &Person,
    actions: &mut Vec<UserAction>,
) -> Response {
    let response = ui
        .interact(area, person.id(), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_ui_at_pointer(|ui| person.tooltip(ui));
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::Button, true, person.is_open, person.whole())
    });
    if response.clicked() {
        actions.push(UserAction::OpenPerson(person.role));
    }
    response
}
