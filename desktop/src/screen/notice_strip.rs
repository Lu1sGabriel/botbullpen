//! What the program has to tell and that no message of a person has, such as a run that could not start. It
//! stays until the user closes it.

use bevy_egui::egui::emath::easing::cubic_out;
use bevy_egui::egui::{
    Align, Frame, Id, Layout, Margin, RichText, ScrollArea, Shape, Ui, UiBuilder, vec2,
};

use super::UserAction;
use super::agent_text::clean_message;
use super::moved_drawing::{
    Clip, in_pixels, left_to_go, move_drawing, next_shape, take_the_clicks,
};
use super::pixel_frame::{PixelButton, border_of_a_bar};
use super::theme::{NOTICE_OPENS, Tokens};
use crate::clean_text::CleanText;
use crate::office_state::{NoticeAction, OfficeState};
use crate::texts;

/// A longer notice scrolls, so that the office and the request always have their space.
const MOST_HEIGHT: f32 = 110.0;
/// While a permission request waits. The decision comes first, and an agent can make a notice as long as it wants: the
/// whole request has to fit in the smallest window. It has three lines.
const MOST_HEIGHT_WITH_A_REQUEST: f32 = 60.0;

/// Below the bar at the top, and only when there is a notice. It has its height at once, so the office is measured only once.
pub(super) fn notice_strip(
    ui: &mut Ui,
    office: &OfficeState,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let id = Id::new("notice opened");
    let Some(notice) = office.notice() else {
        ui.data_mut(|data| data.remove::<f64>(id));
        return;
    };
    let now = ui.input(|input| input.time);
    // The next one takes the place of the one before, and only the first one opens the strip.
    let opened = ui.data_mut(|data| *data.get_temp_mut_or(id, now));
    let left = left_to_go(ui, opened, tokens.time_of(NOTICE_OPENS), cubic_out);
    let behind = ui.painter().add(Shape::Noop);
    let begin = next_shape(ui);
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
    // A panel of egui would cut its first frame by a height that it only learns there.
    let space = ui.available_rect_before_wrap();
    let mut whole_width = ui.new_child(UiBuilder::new().id_salt("notice").max_rect(space));
    let strip = frame.show(&mut whole_width, |ui| {
        ui.set_min_width(ui.available_width());
        // Another notice starts from its first line, and does not get a click that began on the one before.
        ui.push_id(
            (notice.text(), notice.quote().map(CleanText::as_str)),
            |ui| {
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    if ui.add(PixelButton::new(texts::DISMISS, tokens)).clicked() {
                        actions.push(UserAction::DismissNotice);
                    }
                    if let Some(action) = office.notice_action() {
                        action_button(ui, office, action, tokens, actions);
                    }
                    let others = office.waiting_notices().saturating_sub(1);
                    if others > 0 {
                        let text = RichText::new(texts::more_notices(others));
                        ui.label(text.color(tokens.on_attention));
                    }
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        ui.visuals_mut().override_text_color = Some(tokens.on_attention);
                        ScrollArea::vertical()
                            .id_salt("words")
                            .max_height(most_height)
                            // Without it the least of egui, which is 64, wins over the 60 of a request.
                            .min_scrolled_height(most_height)
                            .auto_shrink([false, true])
                            .show(ui, |ui| clean_message(ui, notice, tokens));
                    });
                });
            },
        );
    });
    let place = strip.response.rect;
    ui.advance_cursor_after_rect(place);
    // What comes next touches it.
    ui.add_space(-ui.spacing().item_spacing.y);
    border_of_a_bar(ui.painter(), place, Align::Max, tokens);
    if left > 0.0 {
        // It looks as if the bar at the top grew first.
        ui.painter()
            .set(behind, Shape::rect_filled(place, 0, tokens.panel));
        let by = vec2(0.0, -in_pixels(ui, place.height() * left));
        move_drawing(ui, begin, next_shape(ui), by, Clip::Inside(place));
        take_the_clicks(ui, place, "notice that opens");
    }
}

fn action_button(
    ui: &mut Ui,
    office: &OfficeState,
    action: &NoticeAction,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let text = match action {
        NoticeAction::SaveAgain | NoticeAction::ReadSettingsAgain => texts::TRY_AGAIN,
        NoticeAction::ForgetProject(_) => texts::TAKE_OUT_OF_THE_LIST,
    };
    // What a run uses never changes in the middle of it.
    let is_free = *action != NoticeAction::ReadSettingsAgain || !office.is_running();
    let button = PixelButton::new(text, tokens);
    let response = ui
        .add_enabled(is_free, button)
        .on_disabled_hover_text(texts::ONLY_AFTER_THE_RUN);
    if response.clicked() {
        actions.push(UserAction::ActOnNotice(action.clone()));
    }
}

#[cfg(test)]
mod tests {
    use botbullpen::orchestration::RunFailure;
    use botbullpen::presentation::run_failure;

    use super::*;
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
}
