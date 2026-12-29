//! The button of the project in the top bar, with the menu that changes it: any folder, or one of the last ones.

use std::path::Path;

use bevy_egui::egui::text::{LayoutJob, TextWrapping};
use bevy_egui::egui::{
    Align2, Color32, FontId, Popup, Response, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2,
};

use super::UserAction;
use super::agent_text::drawable;
use super::lettering::{name_font, reading_font};
use super::moved_drawing::fall_into_place;
use super::pixel_frame::PixelButton;
use super::theme::{SMALL_TEXT_SIZE, Tokens};
use crate::clean_text::CleanText;
use crate::office_state::{OfficeState, ProjectChoice};
use crate::texts;

const TITLE_OF_THE_BUTTON: f32 = 16.0;
const PATH_OF_THE_BUTTON: f32 = 12.5;
const SIDE_PADDING: f32 = 10.0;
const WIDTH_OF_THE_ARROW: f32 = 14.0;
const WIDTH_OF_THE_MENU: f32 = 420.0;
const HEIGHT_OF_A_ROW: f32 = 40.0;

/// The first thing of the top bar. During a run it only tells where the agents work.
pub(super) fn project_button(
    ui: &mut Ui,
    office: &OfficeState,
    size: Vec2,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let lines = lines_of_the_button(ui, office);
    let can_choose = office.can_choose_project();
    let button = TwoLines {
        lines: [&lines[0], &lines[1]],
        sizes: [TITLE_OF_THE_BUTTON, PATH_OF_THE_BUTTON],
        has_arrow: can_choose,
        is_selected: false,
    };
    let name = format!("{}: {}", texts::PROJECT, lines.join(", "));
    let response = ui
        .add_enabled_ui(can_choose, |ui| button.show(ui, size, &name, tokens))
        .inner
        .on_disabled_hover_text(format!("{}\n{}", lines[1], texts::PROJECT_IS_LOCKED));
    if !can_choose {
        return;
    }
    Popup::menu(&response).show(|ui| {
        fall_into_place(ui, tokens);
        ui.set_width(WIDTH_OF_THE_MENU);
        ui.spacing_mut().item_spacing.y = tokens.space_small;
        menu(ui, office, tokens, actions);
    });
    if !Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response)) {
        response.on_hover_text(&lines[1]);
    }
}

fn lines_of_the_button(ui: &Ui, office: &OfficeState) -> [String; 2] {
    let shown = |text: &CleanText| drawable(ui.ctx(), text.as_str()).into_owned();
    if let ProjectChoice::Checking(folder) = office.project_choice() {
        let folder = CleanText::of_path(folder);
        return [texts::CHECKING_THE_FOLDER.to_owned(), shown(&folder)];
    }
    match (office.project_name(), office.project_text()) {
        (Some(name), Some(path)) => [shown(name), shown(path)],
        _ => [
            texts::NO_PROJECT.to_owned(),
            texts::CLICK_TO_CHOOSE.to_owned(),
        ],
    }
}

fn menu(ui: &mut Ui, office: &OfficeState, tokens: &Tokens, actions: &mut Vec<UserAction>) {
    if matches!(office.project_choice(), ProjectChoice::Checking(_))
        && ui
            .add(PixelButton::new(texts::GIVE_UP_CHOICE, tokens))
            .clicked()
    {
        actions.push(UserAction::GiveUpChoice);
    }
    let choose = PixelButton::new(texts::CHOOSE_FOLDER, tokens).colors(tokens.primary);
    if ui.add(choose).clicked() {
        actions.push(UserAction::PickProject);
    }
    let recent = &office.settings().recent_projects;
    if recent.is_empty() {
        return;
    }
    ui.label(texts::RECENT_PROJECTS);
    for folder in recent {
        if recent_project(ui, office, folder, tokens).clicked() {
            actions.push(UserAction::ChooseProject(folder.clone()));
        }
    }
}

/// Whether it still exists is only known after the click: looking at a lost network drive would stop the window.
fn recent_project(ui: &mut Ui, office: &OfficeState, folder: &Path, tokens: &Tokens) -> Response {
    let path = CleanText::of_path(folder);
    let path = drawable(ui.ctx(), path.as_str()).into_owned();
    let name = folder.file_name().map_or_else(
        || path.clone(),
        |name| {
            let name = CleanText::of_path(Path::new(name));
            drawable(ui.ctx(), name.as_str()).into_owned()
        },
    );
    let button = TwoLines {
        lines: [&name, &path],
        sizes: [SMALL_TEXT_SIZE + 1.0, PATH_OF_THE_BUTTON],
        has_arrow: false,
        is_selected: office.project() == Some(folder),
    };
    let size = vec2(ui.available_width(), HEIGHT_OF_A_ROW);
    button.show(ui, size, &path, tokens).on_hover_text(&path)
}

/// A button with a name and, below it, where it is. Each line is cut at the end when it does not fit.
struct TwoLines<'a> {
    lines: [&'a str; 2],
    sizes: [f32; 2],
    /// It opens a menu.
    has_arrow: bool,
    is_selected: bool,
}

impl TwoLines<'_> {
    fn show(self, ui: &mut Ui, size: Vec2, name: &str, tokens: &Tokens) -> Response {
        let is_enabled = ui.is_enabled();
        let response = ui.add(
            PixelButton::new("", tokens)
                .name(name)
                .fills(size)
                .selected(self.is_selected)
                .still(),
        );
        if self.has_arrow {
            // What a screen reader calls a button with a menu.
            response.widget_info(|| WidgetInfo::labeled(WidgetType::ComboBox, true, name));
        }
        let (ink, muted) = if is_enabled {
            (tokens.common.ink, tokens.common.ink)
        } else {
            (tokens.ink_disabled, tokens.ink_disabled)
        };
        let arrow = if self.has_arrow {
            WIDTH_OF_THE_ARROW
        } else {
            0.0
        };
        let width = size.x - 2.0 * SIDE_PADDING - arrow;
        let mut painter = ui.painter().clone();
        // The same as the button: what is behind never mixes with the words.
        painter.set_opacity(1.0);
        let line = |text: &str, font: FontId, color: Color32| {
            let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
            job.wrap = TextWrapping::truncate_at_width(width);
            painter.layout_job(job)
        };
        let [first, second] = [
            line(self.lines[0], name_font(ui.ctx(), self.sizes[0]), ink),
            line(self.lines[1], reading_font(ui.ctx(), self.sizes[1]), muted),
        ];
        let height = first.size().y + second.size().y;
        let left = response.rect.left() + SIDE_PADDING;
        let top = (response.rect.center().y - height / 2.0).round();
        let place = pos2(left, top);
        let below = place + vec2(0.0, first.size().y);
        painter.galley(place, first, ink);
        painter.galley(below, second, muted);
        if self.has_arrow {
            let place = response.rect.right_center() - vec2(SIDE_PADDING, 0.0);
            let font = reading_font(ui.ctx(), SMALL_TEXT_SIZE);
            painter.text(place, Align2::RIGHT_CENTER, "⏷", font, ink);
        }
        response
    }
}
