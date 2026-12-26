//! What the program has to tell and that no message of a person has, such as a run that could not start. It
//! stays until the user closes it.
//!
//! For now it also tells why a run ended before any work, because the panel of the result does not exist yet.

use bevy_egui::egui::{Align, Frame, Layout, Margin, Panel, RichText, ScrollArea, Ui};

use super::UserAction;
use super::agent_text::clean_message;
use super::pixel_frame::{PixelButton, border_of_a_bar};
use super::theme::Tokens;
use crate::clean_text::{CleanMessage, CleanText};
use crate::office_state::{ListsState, OfficeState, OutcomeKind, Panel as OpenPanel};
use crate::texts;

/// A longer notice scrolls, so that the office and the request always have their space.
const MOST_HEIGHT: f32 = 110.0;
/// While a permission request waits. The decision comes first, and an agent can make a notice as long as it wants: the
/// whole request has to fit in the smallest window.
const MOST_HEIGHT_WITH_A_REQUEST: f32 = 70.0;

/// Below the bar at the top, and only when there is a notice.
pub(super) fn notice_strip(
    ui: &mut Ui,
    office: &OfficeState,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let (notice, dismiss) = if let Some(notice) = office.notice() {
        (notice, UserAction::DismissNotice)
    } else if let Some(reason) = reason_of_an_early_end(office) {
        (reason, UserAction::ClosePanel)
    } else {
        return;
    };
    let most_height = if office.current_request().is_some() {
        MOST_HEIGHT_WITH_A_REQUEST
    } else {
        MOST_HEIGHT
    };
    let frame = Frame::new().fill(tokens.attention).inner_margin(Margin {
        left: 16,
        right: 16,
        top: 8,
        bottom: 12,
    });
    let strip = Panel::top("notice").frame(frame).show_separator_line(false);
    let strip = strip.show(ui, |ui| {
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            if ui.add(PixelButton::new(texts::DISMISS, tokens)).clicked() {
                actions.push(dismiss);
            }
            let others = office.waiting_notices().saturating_sub(1);
            if others > 0 {
                let text = RichText::new(texts::more_notices(others));
                ui.label(text.color(tokens.on_attention));
            }
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.visuals_mut().override_text_color = Some(tokens.on_attention);
                ScrollArea::vertical()
                    // Another notice starts from its first line.
                    .id_salt((notice.text(), notice.quote().map(CleanText::as_str)))
                    .max_height(most_height)
                    // The bar has the height of what is in it, so by itself this would stay with only two lines.
                    .min_scrolled_height(most_height)
                    .auto_shrink([false, true])
                    .show(ui, |ui| clean_message(ui, notice, tokens));
            });
        });
    });
    border_of_a_bar(ui.painter(), strip.response.rect, Align::Max, tokens);
}

/// Why the run failed, while the state says that its result is on the screen. The panel of the result takes the
/// place of this function.
///
/// Only when nothing was compared: otherwise the result has lists of what nobody reviewed, and it is never told
/// without them.
fn reason_of_an_early_end(office: &OfficeState) -> Option<&CleanMessage> {
    let result = office
        .outcome_view()
        .filter(|_| matches!(office.panel(), OpenPanel::Result(_)))?;
    let has_no_lists = result.lists == ListsState::NotMade;
    if result.kind == OutcomeKind::Failed && has_no_lists {
        result.messages.first()
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use botbullpen::agents::AgentError;
    use botbullpen::orchestration::{
        AgentFailure, Evidence, Role, RunFailure, RunOutcome, RunReport, Unreviewed,
    };
    use botbullpen::presentation::run_failure;

    use super::*;
    use crate::office_state::BridgeEvent;
    use crate::screen::drawn_screen::{Drawn, DrawnScreen, LEAST_WINDOW};
    use crate::user_settings::UserSettings;

    /// What the bar at the bottom needs, and an office that can still be used.
    const LEAST_SPACE_BELOW: f32 = 400.0;

    /// What was drawn, and the height that it left.
    fn drawn(office: &OfficeState) -> (Drawn, f32) {
        let mut left = 0.0;
        let drawn = DrawnScreen::new().drawn(|ui, tokens| {
            notice_strip(ui, office, tokens, &mut Vec::new());
            left = ui.available_height();
        });
        (drawn, left)
    }

    #[test]
    fn a_long_notice_leaves_the_office_and_its_button_on_the_screen() {
        let mut office = OfficeState::new(UserSettings::default());
        let failure = RunFailure::Other("a line of an error\n".repeat(200));
        office.start_failed(run_failure(&failure));

        let (drawn, left) = drawn(&office);
        assert!(left >= LEAST_SPACE_BELOW, "{left}");
        let button = drawn.place_of(texts::DISMISS).unwrap();
        assert!(button.bottom() < LEAST_WINDOW.y - left, "{button}");
        assert!(drawn.place_of("a line of an error").is_some());
    }

    #[test]
    fn a_run_that_ended_before_any_work_tells_why() {
        let project = PathBuf::from("C:/projects/site");
        let mut office = OfficeState::new(UserSettings {
            informed_projects: vec![project.clone()],
            ..UserSettings::default()
        });
        office.choose_project(project);
        office.request_mut().unwrap().push_str("add a greeting");
        assert!(office.start().is_ok());
        assert_eq!(drawn(&office).0.texts.len(), 0);

        let failure = RunFailure::Agent(AgentFailure {
            role: Role::Orchestrator,
            error: AgentError::ProgramNotFound,
        });
        let reason = run_failure(&failure).text;
        office.receive(BridgeEvent::Ended(Box::new(RunReport {
            outcome: RunOutcome::Failed(failure, Unreviewed::default()),
            evidence: Evidence::default(),
            baseline: None,
        })));
        assert!(drawn(&office).0.place_of(&reason).is_some());

        office.close_panel();
        assert_eq!(drawn(&office).0.texts.len(), 0);
    }
}
