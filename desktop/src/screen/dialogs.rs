//! The questions that need an answer before anything else in the window.

use std::time::Instant;

use bevy_egui::egui::emath::easing::cubic_out;
use bevy_egui::egui::{
    Align, Context, Frame, Id, Key, Label, Layout, Modal, Modifiers, RichText, Shape, Ui, vec2,
};
use botbullpen::agents::AgentKind;

use super::UserAction;
use super::lettering::title_font;
use super::moved_drawing::{
    Clip, in_pixels, left_to_go, move_drawing, next_shape, take_the_clicks,
};
use super::pixel_frame::{FrameColors, PixelButton, pixel_frame};
use super::theme::{DIALOG_RISES, TITLE_SIZE, Tokens};
use super::top_bar::agents_of_the_team;
use super::window_rules::Dialog;
use crate::office_state::OfficeState;
use crate::texts;

const WIDTH: f32 = 440.0;
const MARGIN: f32 = 24.0;
/// How far below its place it begins. egui makes it appear, with the dark behind it.
const COMES_FROM: f32 = 8.0;

/// Draws the open dialog, over everything else.
pub(super) fn dialog(
    context: &Context,
    open: Option<Dialog>,
    office: &OfficeState,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let LastDialog { opened, is_new, .. } = remember(context, open);
    let Some(open) = open else {
        return;
    };
    let frame = Frame::new().inner_margin(MARGIN);
    let modal = Modal::new(Id::new("dialog")).frame(frame);
    let response = modal.show(context, |ui| {
        let begin = next_shape(ui);
        // It is known only after everything is in it, and has to be behind.
        let background = ui.painter().add(Shape::Noop);
        ui.set_width(WIDTH);
        ui.spacing_mut().item_spacing.y = 12.0;
        match open {
            Dialog::FirstRunNotice => first_run(ui, office, tokens, is_new, actions),
            Dialog::CloseDuringRun if office.is_closing() => closing(ui, office, tokens, actions),
            Dialog::CloseDuringRun => {
                close_question(ui, office.is_installing(), tokens, is_new, actions);
            }
            Dialog::Connectors => connectors(ui, tokens, is_new, actions),
            Dialog::LeaveRejectedWork => leave_rejected_work(ui, tokens, is_new, actions),
        }
        let colors = FrameColors {
            outline: tokens.outline,
            edge: tokens.edge,
            fill: tokens.panel,
        };
        let painter = ui.painter();
        let area = ui.min_rect().expand(MARGIN);
        painter.set(background, pixel_frame(painter, area, colors));
        let left = left_to_go(ui, opened, tokens.time_of(DIALOG_RISES), cubic_out);
        if left > 0.0 {
            let by = vec2(0.0, in_pixels(ui, COMES_FROM * left));
            move_drawing(ui, begin, next_shape(ui), by, Clip::Follows);
            take_the_clicks(ui, area, "dialog that rises");
        }
    });
    // Esc never means yes. A click outside does nothing: it may be the second one of a double click on the
    // button that opened the dialog.
    let is_esc = response.is_top_modal
        && context.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
    if is_esc {
        actions.push(UserAction::DismissDialog);
    }
}

/// The dialog of the last frame that had one.
#[derive(Clone, Copy, Default)]
struct LastDialog {
    dialog: Option<Dialog>,
    /// In the time of egui.
    opened: f64,
    /// It opened in this frame, and its harmless button gets the focus of the keyboard.
    is_new: bool,
}

fn remember(context: &Context, open: Option<Dialog>) -> LastDialog {
    let now = context.input(|input| input.time);
    context.data_mut(|data| {
        let last = data.get_temp_mut_or_default::<LastDialog>(Id::new("last dialog"));
        last.is_new = last.dialog != open;
        last.dialog = open;
        if last.is_new {
            last.opened = now;
        }
        *last
    })
}

fn first_run(
    ui: &mut Ui,
    office: &OfficeState,
    tokens: &Tokens,
    is_new: bool,
    actions: &mut Vec<UserAction>,
) {
    title(ui, texts::FIRST_RUN_TITLE);
    paragraph(ui, &texts::first_run_notice(&agents_of_the_team(office)));
    buttons(ui, |ui| {
        let accept = PixelButton::new(texts::ACCEPT_AND_START, tokens).colors(tokens.primary);
        if ui.add(accept).clicked() {
            actions.push(UserAction::AcceptNotice);
        }
        harmless_button(ui, texts::CANCEL, tokens, is_new, actions);
    });
}

/// A run and an installation are never at the same time.
fn close_question(
    ui: &mut Ui,
    is_installing: bool,
    tokens: &Tokens,
    is_new: bool,
    actions: &mut Vec<UserAction>,
) {
    use texts::introduction;
    let [question, explained, stop, keep] = if is_installing {
        [
            introduction::CLOSE_TITLE,
            introduction::CLOSE_EXPLAINED,
            introduction::CANCEL_AND_CLOSE,
            introduction::KEEP_INSTALLING,
        ]
    } else {
        [
            texts::CLOSE_TITLE,
            texts::CLOSE_EXPLAINED,
            texts::STOP_AND_CLOSE,
            texts::KEEP_RUNNING,
        ]
    };
    title(ui, question);
    paragraph(ui, explained);
    buttons(ui, |ui| {
        let stop = PixelButton::new(stop, tokens).colors(tokens.danger);
        if ui.add(stop).clicked() {
            actions.push(UserAction::ConfirmClose);
        }
        harmless_button(ui, keep, tokens, is_new, actions);
    });
}

fn connectors(ui: &mut Ui, tokens: &Tokens, is_new: bool, actions: &mut Vec<UserAction>) {
    title(ui, texts::CONNECTORS_TITLE);
    paragraph(ui, texts::CONNECTORS_EXPLAINED);
    paragraph(ui, texts::CONNECTORS_COST);
    buttons(ui, |ui| {
        let accept = PixelButton::new(texts::TURN_CONNECTORS_ON, tokens).colors(tokens.primary);
        if ui.add(accept).clicked() {
            actions.push(UserAction::TurnConnectorsOn);
        }
        harmless_button(ui, texts::CANCEL, tokens, is_new, actions);
    });
}

fn leave_rejected_work(ui: &mut Ui, tokens: &Tokens, is_new: bool, actions: &mut Vec<UserAction>) {
    title(ui, texts::LEAVE_REJECTED_WORK_TITLE);
    paragraph(ui, texts::LEAVE_REJECTED_WORK_EXPLAINED);
    buttons(ui, |ui| {
        let change = PixelButton::new(texts::CHANGE_PROJECT, tokens).colors(tokens.primary);
        if ui.add(change).clicked() {
            actions.push(UserAction::ConfirmChoice);
        }
        harmless_button(ui, texts::KEEP_PROJECT, tokens, is_new, actions);
    });
}

/// The user confirmed, and the program waits for the agents, or for an installation.
fn closing(ui: &mut Ui, office: &OfficeState, tokens: &Tokens, actions: &mut Vec<UserAction>) {
    title(ui, texts::CLOSING_TITLE);
    let is_installing = office.is_installing();
    if !office.is_running() && !is_installing {
        paragraph(ui, texts::SAVING_BEFORE_CLOSING);
        return;
    }
    let explained = if is_installing {
        texts::introduction::CLOSING_EXPLAINED
    } else {
        texts::CLOSING_EXPLAINED
    };
    paragraph(ui, explained);
    if !office.can_force_close(Instant::now()) {
        return;
    }
    let forced = if is_installing {
        texts::introduction::FORCE_CLOSE_EXPLAINED
    } else {
        texts::FORCE_CLOSE_EXPLAINED
    };
    paragraph(ui, forced);
    if office.is_working(AgentKind::Gemini) {
        paragraph(ui, texts::GEMINI_MAY_GO_ON);
    }
    buttons(ui, |ui| {
        let force = PixelButton::new(texts::FORCE_CLOSE, tokens).colors(tokens.danger);
        if ui.add(force).clicked() {
            actions.push(UserAction::ForceClose);
        }
    });
}

fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(title_font(ui.ctx(), TITLE_SIZE)));
}

fn paragraph(ui: &mut Ui, text: &str) {
    ui.add(Label::new(text).wrap());
}

/// At the right, with the first one at the end. The row asks for its own height only: the place that the dialog still has
/// may be from a taller one before it.
fn buttons(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    let size = vec2(ui.available_width(), ui.spacing().interact_size.y);
    let layout = Layout::right_to_left(Align::Center);
    ui.allocate_ui_with_layout(size, layout, content);
}

fn harmless_button(
    ui: &mut Ui,
    text: &str,
    tokens: &Tokens,
    is_new: bool,
    actions: &mut Vec<UserAction>,
) {
    let response = ui.add(PixelButton::new(text, tokens));
    if is_new {
        response.request_focus();
    }
    if response.clicked() {
        actions.push(UserAction::DismissDialog);
    }
}

#[cfg(test)]
mod tests {
    use bevy_egui::egui::{Pos2, Rect};

    use super::*;
    use crate::screen::drawn_screen::DrawnScreen;
    use crate::screen::theme::{ActualTheme, tokens};
    use crate::user_settings::UserSettings;

    const DIALOGS: [(Dialog, &str); 4] = [
        (Dialog::FirstRunNotice, texts::CANCEL),
        (Dialog::CloseDuringRun, texts::KEEP_RUNNING),
        (Dialog::LeaveRejectedWork, texts::KEEP_PROJECT),
        (Dialog::Connectors, texts::CANCEL),
    ];

    fn draw(open: Dialog, actions: &mut Vec<UserAction>) -> impl FnMut(&mut Ui, &Tokens) {
        let office = OfficeState::new(UserSettings::default());
        move |ui, tokens| dialog(ui.ctx(), Some(open), &office, tokens, actions)
    }

    /// The second click of a double click on "Começar" falls outside.
    #[test]
    fn a_click_outside_dismisses_nothing() {
        for (open, _) in DIALOGS {
            let screen = DrawnScreen::new();
            let mut actions = Vec::new();
            screen.drawn(draw(open, &mut actions));
            screen.click(Pos2::new(960.0, 560.0), draw(open, &mut actions));
            assert_eq!(actions, [], "{open:?}");
        }
    }

    fn that_moves() -> DrawnScreen {
        let mut screen = DrawnScreen::new();
        screen.tokens = tokens(ActualTheme::Light, false);
        screen
    }

    /// What is behind is dark everywhere since the beginning, also where the dialog comes from.
    #[test]
    fn it_rises_to_its_place_and_rests() {
        let mut actions = Vec::new();
        for (open, button) in DIALOGS {
            let screen = that_moves();
            let window = Rect::from_min_size(Pos2::ZERO, screen.window);
            let mut tops = Vec::new();
            for _ in 0..20 {
                let drawn = screen.frame(Vec::new(), draw(open, &mut actions));
                // egui measures the first one in a frame that is not drawn.
                let Some(place) = drawn.place_of(button) else {
                    assert!(tops.is_empty(), "{open:?}");
                    continue;
                };
                tops.push(place.top());
                assert!(drawn.boxes.contains(&window), "{open:?}");
            }
            let last = tops[tops.len() - 1];
            assert!(tops[0] > last + 2.0, "{open:?}: {tops:?}");
            assert!(tops[0] < last + 9.0, "{open:?}: {tops:?}");
            assert!(tops.is_sorted_by(|one, next| one >= next), "{tops:?}");
            assert!(!screen.wants_another_frame(), "{open:?}");
        }
    }

    #[test]
    fn its_buttons_count_when_it_stands_still() {
        for (open, button) in DIALOGS {
            let mut actions = Vec::new();
            let screen = that_moves();
            let drawn = screen.drawn(draw(open, &mut actions));
            let button = drawn.place_of(button).unwrap().center();
            screen.click(button, draw(open, &mut actions));
            assert_eq!(actions, [], "{open:?}");
            for _ in 0..20 {
                screen.frame(Vec::new(), draw(open, &mut actions));
            }
            screen.click(button, draw(open, &mut actions));
            assert_eq!(actions, [UserAction::DismissDialog], "{open:?}");
        }
    }

    /// The one before may have been taller.
    #[test]
    fn the_buttons_stay_close_to_the_words_whatever_dialog_came_before() {
        let distance = |before: Option<Dialog>| {
            let screen = DrawnScreen::new();
            let mut actions = Vec::new();
            for open in before.into_iter().chain([Dialog::LeaveRejectedWork; 3]) {
                screen.drawn(draw(open, &mut actions));
            }
            let drawn = screen.drawn(draw(Dialog::LeaveRejectedWork, &mut actions));
            let words = drawn
                .place_of(texts::LEAVE_REJECTED_WORK_EXPLAINED)
                .unwrap();
            drawn.place_of(texts::KEEP_PROJECT).unwrap().top() - words.bottom()
        };
        let alone = distance(None);
        assert!(alone < 40.0, "{alone}");
        for before in [Dialog::FirstRunNotice, Dialog::Connectors] {
            assert!(
                (distance(Some(before)) - alone).abs() < 0.5,
                "after {before:?}"
            );
        }
    }

    #[test]
    fn esc_and_the_harmless_button_dismiss_it() {
        for (open, button) in DIALOGS {
            let screen = DrawnScreen::new();
            let mut actions = Vec::new();
            let drawn = screen.drawn(draw(open, &mut actions));
            screen.press(Key::Escape, draw(open, &mut actions));
            assert_eq!(actions, [UserAction::DismissDialog], "{open:?}");

            let button = drawn.place_of(button).unwrap().center();
            screen.click(button, draw(open, &mut actions));
            assert_eq!(
                actions,
                [const { UserAction::DismissDialog }; 2],
                "{open:?}"
            );
        }
    }
}
