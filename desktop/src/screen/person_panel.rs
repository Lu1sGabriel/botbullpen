//! The panel of one person: the tabs of everybody, and the messages or the adjustments of who is open.

use bevy_egui::egui::scroll_area::ScrollBarVisibility;
use bevy_egui::egui::{Id, ScrollArea, Ui};
use botbullpen::orchestration::Role;

use super::UserAction;
use super::office_people::{Person, people};
use super::office_view::status_icon;
use super::panel_slide::content_that_arrives;
use super::permission_card;
use super::person_adjustments::adjustments;
use super::person_messages::messages;
use super::pixel_frame::PixelButton;
use super::side_panel::size_and_close;
use super::theme::Tokens;
use crate::office_state::{DeskStatus, OfficeState, PersonTab};
use crate::texts;

pub(super) fn person_panel(
    ui: &mut Ui,
    office: &mut OfficeState,
    role: Role,
    tab: PersonTab,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let people = people(office);
    role_tabs(ui, &people, tab, tokens, actions);
    tabs_and_size(ui, office, role, tab, tokens, actions);
    if tab == PersonTab::Messages && permission_card::is_of(office, role) {
        // Nothing else around it: every point of height is for what the agent asks.
        permission_card::card_below_messages(ui, office, role, tokens, actions);
        return;
    }
    if let Some(person) = people.iter().find(|person| person.role == role) {
        ui.weak(format!(
            "{} {}. {}",
            status_icon(&person.status),
            texts::desk_status(&person.status),
            person.agent_and_model()
        ));
    }
    if office.offers_another_agent(role) && tab == PersonTab::Messages {
        let text = texts::choose_another_agent(role);
        if ui.add(PixelButton::new(&text, tokens)).clicked() {
            actions.push(UserAction::ChooseAnotherAgent(role));
        }
    }
    content_that_arrives(ui, |ui| match tab {
        PersonTab::Messages => messages(ui, office.messages_of(role), role, tokens),
        PersonTab::Adjustments => adjustments(ui, office, role, tokens, actions),
    });
}

/// One for each person, in one row that scrolls, so that a large team takes no height of the messages.
fn role_tabs(
    ui: &mut Ui,
    people: &[Person],
    tab: PersonTab,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let open = people.iter().find(|person| person.is_open);
    let open = open.map(|person| person.role);
    let is_new = ui.data_mut(|data| {
        let last = data.get_temp_mut_or_default::<Option<Role>>(Id::new("last open person"));
        std::mem::replace(last, open) != open
    });
    ScrollArea::horizontal()
        .id_salt("roles")
        .auto_shrink([false, true])
        .scroll_bar_visibility(ScrollBarVisibility::VisibleWhenNeeded)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = tokens.space_small;
                for person in people {
                    let status = texts::desk_status(&person.status);
                    let name = format!("{}, {status}", person.name);
                    let text = if person.status == DeskStatus::NeedsYou {
                        format!("{} {}", status_icon(&person.status), person.name)
                    } else {
                        person.name.clone()
                    };
                    let button = PixelButton::new(&text, tokens)
                        .small()
                        .name(&name)
                        .selected(person.is_open);
                    let response = ui.add(button).on_hover_text(status);
                    if response.gained_focus() || (is_new && person.is_open) {
                        response.scroll_to_me(None);
                    }
                    if response.clicked() {
                        actions.push(UserAction::OpenTab(person.role, tab));
                    }
                }
            });
        });
}

fn tabs_and_size(
    ui: &mut Ui,
    office: &OfficeState,
    role: Role,
    open: PersonTab,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens.space_small;
        for (tab, text) in [
            (PersonTab::Messages, texts::MESSAGES),
            (PersonTab::Adjustments, texts::ADJUSTMENTS),
        ] {
            let button = PixelButton::new(text, tokens).small().selected(tab == open);
            if ui.add(button).clicked() {
                actions.push(UserAction::OpenTab(role, tab));
            }
        }
        size_and_close(ui, office, tokens, actions);
    });
}
