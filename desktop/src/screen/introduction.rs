//! The introduction: it prepares the programs that a run needs, one step at a time, with the orchestrator beside it.
//!
//! What it shows and what may happen is decided in [`office_state`](crate::office_state). Every address here comes from the
//! core as an [`OfficialAddress`], and what an installer wrote is drawn only as text from outside.

use std::path::Path;
use std::time::Instant;

use bevy_egui::egui::{
    Align, CollapsingHeader, Color32, Frame, Label, Layout, Margin, Pos2, Rect, RichText,
    ScrollArea, Stroke, Ui, UiBuilder, vec2,
};
use botbullpen::agent_installation::{
    Account, CAN_INSTALL, FoundIn, InstallFailure, OfficialAddress, SetupProgram,
    oldest_version_of_claude, recipe_of, sign_in_command_of,
};

use super::UserAction;
use super::agent_text::{agent_text, drawable};
use super::check_panel::something_to_copy;
use super::introduction_scene::{PartOfTheOffice, introduction_scene};
use super::lettering::{name_font, title_font};
use super::living_office::ShownOffice;
use super::panel_parts::{add_button, explanation, paragraph, scrolling};
use super::pixel_frame::{FrameColors, PixelButton, pixel_frame};
use super::side_panel::remember_empty_part_of_the_row;
use super::theme::{TEXT_SIZE, TITLE_SIZE, Tokens};
use crate::clean_text::CleanText;
use crate::office_state::{
    InstallProgress, InstallRefusal, InstallTask, Introduction, IntroductionStep, OfficeState,
    SetupRow, SetupState, SignInProgress, WhyNotInstalled,
};
use crate::texts;
use crate::texts::introduction as words;

const STEPS: [IntroductionStep; 5] = [
    IntroductionStep::Welcome,
    IntroductionStep::Programs,
    IntroductionStep::Installation,
    IntroductionStep::SignIn,
    IntroductionStep::End,
];
/// Of the title and the two paragraphs of the first step, in the smallest window.
const HEIGHT_OF_THE_WELCOME: f32 = 104.0;
const WIDTH_FOR_THE_BUTTON: f32 = 150.0;
const HEIGHT_OF_THE_FOOTER: f32 = 40.0;
/// Of the column with the scene, between the smallest window and a large monitor.
const PART_OF_THE_SCENE: f32 = 0.28;
const WIDTHS_OF_THE_SCENE: (f32, f32) = (280.0, 480.0);
/// Of a step with its buttons. In a higher window it stays in the middle, and the buttons are near the list.
const MOST_HEIGHT_OF_A_STEP: f32 = 640.0;
const HEIGHT_FOR_ITS_WIDTH: f32 = 0.93;
/// A longer line is hard to read.
const MOST_WIDTH_OF_THE_LIST: f32 = 960.0;
/// Of the point of the balloon, which goes up to the character.
const POINT_OF_THE_BALLOON: f32 = 12.0;
const MOST_HEIGHT_OF_THE_DETAILS: f32 = 120.0;

pub(super) fn introduction(
    ui: &mut Ui,
    office: &OfficeState,
    shown: Option<ShownOffice<'_>>,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let Some(introduction) = office.introduction() else {
        return;
    };
    let mut screen = Screen {
        office,
        introduction,
        tokens,
        actions,
    };
    // With an id of its own, no button of a step begins with the focus that one of the step before had.
    ui.push_id(introduction.step(), |ui| {
        ui.spacing_mut().item_spacing.y = tokens.space;
        screen.header(ui);
        let whole = ui.available_rect_before_wrap();
        let is_the_welcome = introduction.step() == IntroductionStep::Welcome;
        let space = if is_the_welcome {
            whole
        } else {
            place_of_a_step(whole, tokens)
        };
        let top_of_the_footer = space.bottom() - HEIGHT_OF_THE_FOOTER;
        // From the top to the bottom, which is also the way of the Tab key.
        if is_the_welcome {
            let whole = UiBuilder::new().max_rect(space);
            ui.scope_builder(whole, |ui| welcome(ui, shown, tokens));
        } else {
            let body = space.with_max_y(top_of_the_footer - tokens.space);
            ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
                screen.beside_the_orchestrator(ui, shown, width_of_the_scene(whole));
            });
        }
        let footer = UiBuilder::new()
            .max_rect(space.with_min_y(top_of_the_footer))
            .layout(Layout::right_to_left(Align::Center));
        ui.scope_builder(footer, |ui| screen.footer(ui));
    });
}

/// All of it until the list and the scene have the width that is good for them, and then only that, in the middle.
fn place_of_a_step(whole: Rect, tokens: &Tokens) -> Rect {
    let width = width_of_the_scene(whole) + tokens.space_large + MOST_WIDTH_OF_THE_LIST;
    let size = whole.size().min(vec2(width, MOST_HEIGHT_OF_A_STEP));
    let corner = whole.min + ((whole.size() - size) / 2.0).round();
    Rect::from_min_size(corner, size)
}

fn width_of_the_scene(whole: Rect) -> f32 {
    let (least, most) = WIDTHS_OF_THE_SCENE;
    (whole.width() * PART_OF_THE_SCENE)
        .clamp(least, most)
        .round()
}

/// The words are beside the button, and not over it, so that the office has the height to be large.
fn welcome(ui: &mut Ui, shown: Option<ShownOffice<'_>>, tokens: &Tokens) {
    let size = ui.available_size() - vec2(0.0, HEIGHT_OF_THE_WELCOME);
    let whole = PartOfTheOffice::Whole;
    introduction_scene(ui, shown, whole, size, words::PICTURE_OF_THE_OFFICE, tokens);
    ui.set_max_width(ui.available_width() - WIDTH_FOR_THE_BUTTON);
    ui.label(RichText::new(words::WELCOME_TITLE).font(title_font(ui.ctx(), TITLE_SIZE)));
    paragraph(ui, words::WELCOME);
    paragraph(ui, words::WELCOME_NEXT);
}

/// What every part of the introduction needs.
struct Screen<'a> {
    office: &'a OfficeState,
    introduction: &'a Introduction,
    tokens: &'a Tokens,
    actions: &'a mut Vec<UserAction>,
}

impl Screen<'_> {
    /// How far the user is, and the way out.
    fn header(&mut self, ui: &mut Ui) {
        let tokens = self.tokens;
        let current = self.introduction.step();
        ui.horizontal(|ui| {
            for (index, step) in STEPS.into_iter().enumerate() {
                let text = RichText::new(format!("{} {}", index + 1, words::step_name(step)));
                let text = if step == current {
                    text.strong().underline()
                } else {
                    text.color(tokens.ink_muted)
                };
                ui.label(text);
                if index + 1 < STEPS.len() {
                    ui.label(RichText::new("›").color(tokens.ink_muted));
                }
            }
            let text = if self.introduction.is_installing() || current == IntroductionStep::End {
                words::TO_THE_OFFICE
            } else {
                words::LATER
            };
            let leave = PixelButton::new(text, tokens).small();
            let left = ui.cursor().left();
            let space = ui.available_width() - leave.width(ui);
            ui.add_space(space.floor().max(0.0));
            let leave = ui.add(leave);
            let empty_part = leave.rect.with_min_x(left).with_max_x(leave.rect.left());
            remember_empty_part_of_the_row(ui, empty_part);
            if leave.clicked() {
                self.actions.push(UserAction::LeaveIntroduction);
            }
        });
    }

    /// `width` is the one of the scene.
    fn beside_the_orchestrator(&mut self, ui: &mut Ui, shown: Option<ShownOffice<'_>>, width: f32) {
        let space = ui.available_rect_before_wrap();
        let column = space.with_max_x(space.left() + width);
        let start = column.right() + self.tokens.space_large;
        let list = space.with_min_x(start);
        ui.scope_builder(UiBuilder::new().max_rect(column), |ui| {
            let size = vec2(width, (width * HEIGHT_FOR_ITS_WIDTH).round());
            let part = PartOfTheOffice::Orchestrator;
            introduction_scene(
                ui,
                shown,
                part,
                size,
                words::PICTURE_OF_THE_ORCHESTRATOR,
                self.tokens,
            );
            speech(ui, self.speech(), self.tokens);
        });
        ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
            let name = words::step_name(self.introduction.step());
            scrolling(ui, name, self.tokens, |ui| {
                ui.spacing_mut().item_spacing.y = self.tokens.space;
                self.page_that_did_not_open(ui);
                match self.introduction.step() {
                    IntroductionStep::Welcome => {}
                    IntroductionStep::Programs => self.programs(ui),
                    IntroductionStep::Installation => self.installation(ui),
                    IntroductionStep::SignIn => self.sign_in(ui),
                    IntroductionStep::End => self.end(ui),
                }
            });
        });
    }

    fn speech(&self) -> &'static str {
        use words::speech;
        let rows = self.introduction.rows();
        let is_missing = |row: &SetupRow| row.state == SetupState::NotInstalled;
        let is_usable_agent =
            |row: &SetupRow| row.program != SetupProgram::Git && row.can_be_used();
        match self.introduction.step() {
            IntroductionStep::Welcome => "",
            _ if self.introduction.signing_in().is_some() => speech::WAITING_FOR_YOU,
            IntroductionStep::Installation if self.introduction.is_cancelling() => {
                speech::CANCELLING
            }
            IntroductionStep::Installation if self.introduction.is_installing() => {
                speech::INSTALLING
            }
            IntroductionStep::Installation => {
                if rows.iter().any(SetupRow::has_failed) {
                    speech::HAS_FAILED
                } else if rows.iter().any(SetupRow::was_cancelled) {
                    speech::CANCELLED
                } else {
                    speech::INSTALLED
                }
            }
            IntroductionStep::Programs | IntroductionStep::SignIn
                if self.introduction.is_checking() =>
            {
                speech::CHECKING
            }
            IntroductionStep::Programs if rows.iter().any(is_missing) => {
                speech::SOMETHING_IS_MISSING
            }
            IntroductionStep::Programs => {
                if rows.iter().all(|row| row.account().is_some()) {
                    speech::NOTHING_IS_MISSING
                } else {
                    speech::NEEDS_YOUR_HAND
                }
            }
            IntroductionStep::SignIn => speech::SIGN_IN,
            IntroductionStep::End if rows.iter().all(SetupRow::is_ready) => speech::ALL_READY,
            IntroductionStep::End if rows.iter().all(SetupRow::can_be_used) => {
                speech::CAN_BEGIN_ANYWAY
            }
            IntroductionStep::End if rows.iter().any(is_usable_agent) => speech::PART_READY,
            IntroductionStep::End => speech::NOTHING_READY,
        }
    }

    fn page_that_did_not_open(&mut self, ui: &mut Ui) {
        if let Some(address) = self.introduction.page_not_opened() {
            paragraph(ui, words::PAGE_DID_NOT_OPEN);
            something_to_copy(ui, address.as_str(), self.tokens, self.actions);
        }
    }

    fn programs(&mut self, ui: &mut Ui) {
        if !CAN_INSTALL {
            paragraph(ui, words::INSTALL_BY_HAND);
        }
        for row in self.introduction.rows() {
            let mark = Mark::of_state(row, self.tokens);
            framed(ui, self.tokens, |ui| {
                if row.state == SetupState::NotInstalled {
                    self.missing_program(ui, row, mark);
                } else {
                    first_line(ui, row, mark, self.tokens);
                    self.about_the_state(ui, row);
                }
            });
        }
    }

    /// Everything that the user has to know before the click that installs.
    fn missing_program(&mut self, ui: &mut Ui, row: &SetupRow, mark: Mark) {
        let recipe = recipe_of(row.program);
        ui.horizontal(|ui| {
            let name = name_of(ui, row.program);
            if CAN_INSTALL {
                let mut is_marked = row.is_marked;
                let response = ui.checkbox(&mut is_marked, name);
                if response.gained_focus() {
                    response.scroll_to_me(None);
                }
                if response.changed() {
                    let action = UserAction::MarkProgram(row.program, is_marked);
                    self.actions.push(action);
                }
            } else {
                ui.label(name);
            }
            mark.at_the_right(ui);
        });
        purpose(ui, row.program, self.tokens);
        let administrator = if recipe.needs_no_administrator {
            words::NEEDS_NO_ADMINISTRATOR
        } else {
            words::MAY_ASK_FOR_ADMINISTRATOR
        };
        let origin = words::origin(recipe.maker, recipe.source.as_str());
        let origin = format!("{origin} {administrator}");
        explanation(ui, &origin, self.tokens);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 2.0);
            // A link is as high as its line, and not as a button.
            ui.spacing_mut().interact_size.y = 0.0;
            let accepts = RichText::new(words::ACCEPTS_TERMS).small();
            ui.label(accepts.color(self.tokens.ink_muted));
            for terms in recipe.terms {
                self.link(ui, terms.name, terms.address);
            }
            self.link(ui, words::OFFICIAL_PAGE, recipe.page);
        });
    }

    fn link(&mut self, ui: &mut Ui, text: &str, address: OfficialAddress) {
        let link = ui
            .link(RichText::new(text).small().underline())
            .on_hover_text(format!(
                "{} ({})",
                address.as_str(),
                words::OPENS_IN_THE_BROWSER
            ));
        if link.gained_focus() {
            link.scroll_to_me(None);
        }
        if link.clicked() {
            self.actions.push(UserAction::OpenOfficialPage(address));
        }
    }

    /// What is wrong with one that is not simply missing, and what to do.
    fn about_the_state(&mut self, ui: &mut Ui, row: &SetupRow) {
        match &row.state {
            SetupState::TooOld(_) => {
                paragraph(ui, &words::oldest_accepted(oldest_version_of_claude()));
                ui.horizontal(|ui| {
                    let action = UserAction::UpdateProgram(row.program);
                    self.button_of_an_installation(ui, words::UPDATE, row, action);
                    self.link(ui, words::OFFICIAL_PAGE, recipe_of(row.program).page);
                });
            }
            SetupState::DoesNotAnswer { .. } => self.about_the_broken_file(ui, row),
            SetupState::UnknownVersion(_) => paragraph(ui, words::UNKNOWN_VERSION_EXPLAINED),
            SetupState::NoAnswerYet => paragraph(ui, words::NO_ANSWER_YET_EXPLAINED),
            SetupState::CheckCancelled => paragraph(ui, words::CHECK_CANCELLED_EXPLAINED),
            SetupState::WrongPath => {
                paragraph(ui, texts::CORRECT_THE_PATH);
                self.open_the_settings(ui);
            }
            SetupState::CouldNotLook => paragraph(ui, words::COULD_NOT_LOOK),
            SetupState::NotChecked | SetupState::Checking | SetupState::Installed { .. } => {
                purpose(ui, row.program, self.tokens);
            }
            SetupState::NotInstalled => {}
        }
    }

    fn open_the_settings(&mut self, ui: &mut Ui) {
        let open = PixelButton::new(texts::OPEN_THE_SETTINGS, self.tokens).small();
        if add_button(ui, open).clicked() {
            self.actions.push(UserAction::OpenSettings);
        }
    }

    fn open_the_folder(&mut self, ui: &mut Ui, program: SetupProgram) {
        let name = format!(
            "{}: {}",
            words::OPEN_THE_FOLDER,
            words::program_name(program)
        );
        let open = PixelButton::new(words::OPEN_THE_FOLDER, self.tokens)
            .small()
            .name(&name);
        if add_button(ui, open).clicked() {
            self.actions.push(UserAction::OpenProgramFolder(program));
        }
    }

    /// The file that is there and does not work, and the way out of it. Only the button that names the file removes it,
    /// and only when an installation of this window left it.
    fn about_the_broken_file(&mut self, ui: &mut Ui, row: &SetupRow) {
        let SetupState::DoesNotAnswer { file, found_in } = &row.state else {
            return;
        };
        let path = &file.path;
        paragraph(ui, words::FOUND_BUT_BROKEN);
        let whole_path = CleanText::of_path(path);
        let whole_path = drawable(ui.ctx(), whole_path.as_str()).into_owned();
        ui.add(Label::new(RichText::new(whole_path).monospace()).wrap());
        if row.file_to_replace().is_some() {
            paragraph(ui, words::LEFT_BY_THE_INSTALLATION);
            let file = path
                .file_name()
                .map(|name| CleanText::of_path(Path::new(name)));
            let text = words::replace(file.as_ref().map_or("", CleanText::as_str));
            let action = UserAction::ReplaceProgram(row.program);
            self.button_of_an_installation(ui, &text, row, action);
            return;
        }
        let way_out = match found_in {
            FoundIn::TheSettings => {
                paragraph(ui, texts::CORRECT_THE_PATH);
                ui.horizontal(|ui| {
                    self.open_the_settings(ui);
                    self.open_the_folder(ui, row.program);
                });
                return;
            }
            FoundIn::TheFolderOfItsScript => words::REMOVE_BY_HAND,
            FoundIn::AnotherFolder => words::INSTALL_OVER_BY_THE_PAGE,
        };
        let is_installing = self.introduction.step() == IntroductionStep::Installation;
        let next = if is_installing {
            texts::TRY_AGAIN
        } else {
            texts::CHECK_AGAIN
        };
        paragraph(ui, &words::and_then_click(way_out, next));
        ui.horizontal(|ui| {
            self.open_the_folder(ui, row.program);
            if is_installing {
                let action = UserAction::InstallAgain(row.program);
                self.button_of_an_installation(ui, texts::TRY_AGAIN, row, action);
            }
            self.link(ui, words::OFFICIAL_PAGE, recipe_of(row.program).page);
        });
    }

    fn installation(&mut self, ui: &mut Ui) {
        if self.introduction.is_installing() {
            explanation(ui, words::MEANWHILE, self.tokens);
        }
        // Nothing has to wake the window for it: it draws a frame at least once in a minute.
        if self.introduction.is_taking_long(Instant::now()) {
            paragraph(ui, words::TAKES_LONG);
        }
        let was_asked = |row: &&SetupRow| row.install != InstallProgress::NotAsked;
        for row in self.introduction.rows().iter().filter(was_asked) {
            let is_cancelling = self.introduction.is_cancelling();
            let mark = Mark::of_install(row, is_cancelling, self.tokens);
            framed(ui, self.tokens, |ui| {
                first_line(ui, row, mark, self.tokens);
                if let InstallProgress::Failed(why) = row.install {
                    paragraph(ui, &words::why_not_installed(why));
                    if matches!(row.state, SetupState::DoesNotAnswer { .. }) {
                        self.about_the_broken_file(ui, row);
                    } else {
                        self.after_a_failure(ui, row);
                    }
                }
                if row.install == InstallProgress::NotChecked {
                    paragraph(ui, words::INSTALLED_AND_NOT_CHECKED);
                }
                if matches!(row.state, SetupState::UnknownVersion(_)) {
                    paragraph(ui, words::UNKNOWN_VERSION_EXPLAINED);
                }
                if let Some(details) = &row.details {
                    show_details(ui, row.program, details, self.tokens);
                }
            });
        }
    }

    fn after_a_failure(&mut self, ui: &mut Ui, row: &SetupRow) {
        ui.horizontal(|ui| {
            let action = UserAction::InstallAgain(row.program);
            self.button_of_an_installation(ui, texts::TRY_AGAIN, row, action);
            if !row.was_cancelled() {
                self.link(ui, words::OFFICIAL_PAGE, recipe_of(row.program).page);
            }
        });
    }

    /// One that begins something about one program. It waits while another thing is being installed or checked.
    fn button_of_an_installation(
        &mut self,
        ui: &mut Ui,
        text: &str,
        row: &SetupRow,
        action: UserAction,
    ) {
        let name = format!("{text}: {}", words::program_name(row.program));
        let button = PixelButton::new(text, self.tokens).small().name(&name);
        let response = ui.add_enabled(self.office.can_install_one(), button);
        if response.gained_focus() {
            response.scroll_to_me(None);
        }
        if response.clicked() {
            self.actions.push(action);
        }
    }

    fn sign_in(&mut self, ui: &mut Ui) {
        paragraph(ui, words::NO_PASSWORDS);
        if self.office.is_running() {
            paragraph(ui, words::WAIT_TO_SIGN_IN);
        }
        for row in self.introduction.rows() {
            let has_account = sign_in_command_of(row.program).is_some();
            let is_there = row.account().is_some() || row.has_no_answer();
            if !has_account || !(is_there || row.is_being_checked()) {
                continue;
            }
            let mark = Mark::of_sign_in(row, self.tokens);
            framed(ui, self.tokens, |ui| {
                first_line(ui, row, mark, self.tokens);
                self.about_the_sign_in(ui, row);
            });
        }
    }

    fn about_the_sign_in(&mut self, ui: &mut Ui, row: &SetupRow) {
        match row.sign_in {
            SignInProgress::InTheWindow => {
                paragraph(ui, words::WINDOW_IS_OPEN);
                return;
            }
            SignInProgress::ClosedWithoutSession => paragraph(ui, words::CLOSED_WITHOUT_SESSION),
            SignInProgress::DidNotOpen => paragraph(ui, words::WINDOW_DID_NOT_OPEN),
            SignInProgress::DidNotOpenAgain => {
                paragraph(ui, words::WINDOW_DID_NOT_OPEN_AGAIN);
                if let Some(command) = sign_in_command_of(row.program) {
                    something_to_copy(ui, command, self.tokens, self.actions);
                }
            }
            SignInProgress::NotAsked | SignInProgress::Checking | SignInProgress::Skipped => {}
        }
        let has_no_answer = row.has_no_answer();
        if has_no_answer {
            self.about_the_state(ui, row);
        }
        if !row.needs_sign_in() && !has_no_answer {
            return;
        }
        ui.horizontal(|ui| {
            let program = words::program_name(row.program);
            if !has_no_answer {
                let text = match row.sign_in {
                    SignInProgress::DidNotOpen | SignInProgress::DidNotOpenAgain => {
                        texts::TRY_AGAIN
                    }
                    _ => words::SIGN_IN,
                };
                let name = format!("{text}: {program}");
                let sign_in = PixelButton::new(text, self.tokens)
                    .colors(self.tokens.primary)
                    .name(&name);
                let response = ui.add_enabled(self.office.can_sign_in(), sign_in);
                if response.gained_focus() {
                    response.scroll_to_me(None);
                }
                if response.clicked() {
                    self.actions.push(UserAction::SignIn(row.program));
                }
            }
            let name = format!("{}: {program}", words::SKIP);
            let skip = PixelButton::new(words::SKIP, self.tokens).name(&name);
            if row.sign_in != SignInProgress::Skipped && add_button(ui, skip).clicked() {
                self.actions.push(UserAction::SkipSignIn(row.program));
            }
        });
    }

    fn end(&mut self, ui: &mut Ui) {
        for row in self.introduction.rows() {
            let mark = Mark::of_state(row, self.tokens);
            framed(ui, self.tokens, |ui| {
                first_line(ui, row, mark, self.tokens);
                purpose(ui, row.program, self.tokens);
                if matches!(row.state, SetupState::UnknownVersion(_)) {
                    paragraph(ui, words::UNKNOWN_VERSION_EXPLAINED);
                }
            });
        }
        let has_new_git = |row: &SetupRow| {
            row.program == SetupProgram::Git && row.install == InstallProgress::Installed
        };
        let rows = self.introduction.rows();
        if rows.iter().any(has_new_git) {
            paragraph(ui, words::REOPEN_AFTER_GIT);
        }
        if !rows.iter().all(SetupRow::can_be_used) {
            paragraph(ui, words::LATER_IN_THE_SETTINGS);
        }
    }

    /// From the right to the left. The button that goes on is always the first one, and the one that installs or cancels
    /// is the last one, so none takes the place of another when a check or an installation ends.
    fn footer(&mut self, ui: &mut Ui) {
        match self.introduction.step() {
            IntroductionStep::Welcome => {
                self.main_button(ui, words::BEGIN, UserAction::ContinueIntroduction);
            }
            IntroductionStep::Programs => self.footer_of_the_programs(ui),
            IntroductionStep::Installation => {
                self.continue_after_the_checks(ui, words::CONTINUE, true);
                if self.introduction.is_installing() {
                    let cancel = PixelButton::new(texts::CANCEL, self.tokens);
                    let can_cancel = !self.introduction.is_cancelling();
                    if ui.add_enabled(can_cancel, cancel).clicked() {
                        self.actions.push(UserAction::CancelInstallation);
                    }
                }
            }
            IntroductionStep::SignIn => {
                self.another_button(
                    ui,
                    words::WITHOUT_SIGNING_IN,
                    UserAction::ContinueIntroduction,
                );
                self.check_again(ui);
            }
            IntroductionStep::End => {
                let has_project = self.office.project().is_some();
                let text = if has_project {
                    words::TO_THE_OFFICE
                } else {
                    texts::CHOOSE_THE_PROJECT
                };
                let button = PixelButton::new(text, self.tokens).colors(self.tokens.primary);
                // The step may have come by itself, when the last login ended.
                let was_seen = self.introduction.was_seen(Instant::now());
                if ui.add(button).clicked() && was_seen {
                    self.actions.push(UserAction::LeaveIntroduction);
                    if !has_project {
                        // The office is behind the dialog of the system.
                        self.actions.push(UserAction::PickProject);
                    }
                }
            }
        }
    }

    fn footer_of_the_programs(&mut self, ui: &mut Ui) {
        let rows = self.introduction.rows();
        let is_missing = |row: &&SetupRow| row.state == SetupState::NotInstalled;
        let has_missing = CAN_INSTALL && rows.iter().any(|row| is_missing(&row));
        let is_checking = self.introduction.is_checking();
        let without = if has_missing {
            words::WITHOUT_INSTALLING
        } else {
            words::CONTINUE
        };
        self.continue_after_the_checks(ui, without, !has_missing && !is_checking);
        self.check_again(ui);
        // Its place is taken during the checks, before anybody knows whether something is missing.
        let has_the_button = has_missing || (is_checking && CAN_INSTALL);
        if !has_the_button {
            return;
        }
        let refusal = self.office.install_refusal();
        let is_all = rows.iter().filter(is_missing).all(|row| row.is_marked);
        let text = if is_all {
            words::INSTALL_ALL
        } else {
            words::INSTALL_MARKED
        };
        let install = PixelButton::new(text, self.tokens).colors(self.tokens.primary);
        let widest = self.widest(ui, &[words::INSTALL_ALL, words::INSTALL_MARKED]);
        let install = install.least_width(widest);
        if ui.add_enabled(refusal.is_none(), install).clicked() {
            self.actions.push(UserAction::InstallPrograms);
        }
        if let Some(refusal) =
            refusal.filter(|refusal| !is_checking && *refusal != InstallRefusal::Closing)
        {
            explanation(ui, words::install_refusal(refusal), self.tokens);
        }
    }

    /// Where it leads depends on what the checks find. It has the same width with each of its texts.
    fn continue_after_the_checks(&mut self, ui: &mut Ui, text: &str, is_main: bool) {
        let widest = self.widest(ui, &[words::CONTINUE, words::WITHOUT_INSTALLING]);
        let go_on = PixelButton::new(text, self.tokens).least_width(widest);
        let go_on = if is_main {
            go_on.colors(self.tokens.primary)
        } else {
            go_on
        };
        let is_known = !self.introduction.is_checking() && !self.introduction.is_installing();
        if ui.add_enabled(is_known, go_on).clicked() {
            self.actions.push(UserAction::ContinueIntroduction);
        }
    }

    /// It is never disabled by its own click, so it keeps the focus of the keyboard. A click during the checks does
    /// nothing.
    fn check_again(&mut self, ui: &mut Ui) {
        let text = if self.introduction.is_checking() {
            texts::CHECKING
        } else {
            texts::CHECK_AGAIN
        };
        let widest = self.widest(ui, &[texts::CHECKING, texts::CHECK_AGAIN]);
        let again = PixelButton::new(text, self.tokens).least_width(widest);
        let is_free = self.introduction.signing_in().is_none();
        if ui.add_enabled(is_free, again).clicked() {
            self.actions.push(UserAction::CheckSetupAgain);
        }
    }

    fn widest(&self, ui: &Ui, texts: &[&str]) -> f32 {
        let widths = texts
            .iter()
            .map(|text| PixelButton::new(text, self.tokens).width(ui));
        widths.fold(0.0, f32::max)
    }

    fn main_button(&mut self, ui: &mut Ui, text: &str, action: UserAction) -> bool {
        let button = PixelButton::new(text, self.tokens).colors(self.tokens.primary);
        self.button(ui, button, action)
    }

    fn another_button(&mut self, ui: &mut Ui, text: &str, action: UserAction) -> bool {
        let button = PixelButton::new(text, self.tokens);
        self.button(ui, button, action)
    }

    fn button(&mut self, ui: &mut Ui, button: PixelButton, action: UserAction) -> bool {
        let is_clicked = ui.add(button).clicked();
        if is_clicked {
            self.actions.push(action);
        }
        is_clicked
    }
}

/// How far one program is: never only the color.
#[derive(Clone, Copy)]
struct Mark {
    icon: char,
    words: &'static str,
    color: Color32,
}

impl Mark {
    fn of_state(row: &SetupRow, tokens: &Tokens) -> Self {
        let (icon, words, color) = match &row.state {
            SetupState::NotChecked | SetupState::Checking => {
                ('⌛', texts::CHECKING, tokens.ink_muted)
            }
            SetupState::NotInstalled => ('◻', words::MISSING, tokens.ink),
            SetupState::WrongPath => ('✖', words::WRONG_PATH, tokens.bad),
            SetupState::CouldNotLook | SetupState::UnknownVersion(_) => {
                ('⚠', texts::COULD_NOT_CHECK, tokens.ink)
            }
            SetupState::TooOld(_) => ('✖', words::TOO_OLD, tokens.bad),
            SetupState::DoesNotAnswer { .. } => ('✖', words::DOES_NOT_ANSWER, tokens.bad),
            SetupState::NoAnswerYet => ('⚠', words::NO_ANSWER_YET, tokens.ink),
            SetupState::CheckCancelled => ('◻', words::NOT_CHECKED, tokens.ink),
            SetupState::Installed { account, .. } => {
                return Self::of_account(*account, texts::READY, tokens);
            }
        };
        Self { icon, words, color }
    }

    fn of_account(account: Account, when_ready: &'static str, tokens: &Tokens) -> Self {
        let (icon, words, color) = match account {
            Account::SignedIn | Account::NotNeeded => ('✔', when_ready, tokens.good),
            Account::SignedOut => ('⚠', words::WITHOUT_SESSION, tokens.ink),
            Account::Unknown => ('⚠', words::UNKNOWN_SESSION, tokens.ink),
        };
        Self { icon, words, color }
    }

    fn of_install(row: &SetupRow, is_cancelling: bool, tokens: &Tokens) -> Self {
        let is_update = row.task == InstallTask::Update;
        let (icon, words, color) = match row.install {
            InstallProgress::NotAsked => ('◻', words::MISSING, tokens.ink_muted),
            InstallProgress::Waiting => ('◻', words::WAITS_ITS_TURN, tokens.ink_muted),
            InstallProgress::Installing | InstallProgress::Checking if is_cancelling => {
                ('⌛', words::CANCELLING, tokens.ink)
            }
            InstallProgress::Installing if is_update => ('⌛', words::UPDATING, tokens.ink),
            InstallProgress::Installing => ('⌛', words::INSTALLING, tokens.ink),
            InstallProgress::Checking => ('⌛', texts::CHECKING, tokens.ink),
            InstallProgress::NotChecked => ('◻', words::NOT_CHECKED, tokens.ink),
            InstallProgress::Installed if is_update => ('✔', words::UPDATED, tokens.good),
            InstallProgress::Installed => ('✔', words::INSTALLED, tokens.good),
            InstallProgress::Failed(WhyNotInstalled::Installer(InstallFailure::Cancelled)) => {
                ('◻', words::CANCELLED, tokens.ink)
            }
            InstallProgress::Failed(_) if is_update => ('✖', words::NOT_UPDATED, tokens.bad),
            InstallProgress::Failed(_) => ('✖', words::NOT_INSTALLED, tokens.bad),
        };
        Self { icon, words, color }
    }

    fn of_sign_in(row: &SetupRow, tokens: &Tokens) -> Self {
        let (icon, words, color) = match row.sign_in {
            SignInProgress::InTheWindow => ('⌛', words::IN_THE_WINDOW, tokens.ink),
            SignInProgress::Skipped if row.needs_sign_in() => {
                ('◻', words::SKIPPED, tokens.ink_muted)
            }
            _ => {
                return match row.account() {
                    Some(account) => Self::of_account(account, words::SIGNED_IN, tokens),
                    None => Self::of_state(row, tokens),
                };
            }
        };
        Self { icon, words, color }
    }

    fn at_the_right(self, ui: &mut Ui) {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let text = format!("{} {}", self.icon, self.words);
            ui.label(RichText::new(text).color(self.color));
        });
    }
}

fn framed(ui: &mut Ui, tokens: &Tokens, content: impl FnOnce(&mut Ui)) {
    Frame::new()
        .stroke(Stroke::new(2.0, tokens.edge))
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = tokens.space_small;
            content(ui);
        });
}

fn name_of(ui: &Ui, program: SetupProgram) -> RichText {
    RichText::new(words::program_name(program))
        .strong()
        .font(name_font(ui.ctx(), TEXT_SIZE))
}

fn first_line(ui: &mut Ui, row: &SetupRow, mark: Mark, tokens: &Tokens) {
    let version = match &row.state {
        SetupState::TooOld(version) | SetupState::Installed { version, .. } => Some(version),
        _ => None,
    };
    ui.horizontal(|ui| {
        ui.label(name_of(ui, row.program));
        if let Some(version) = version {
            let version = drawable(ui.ctx(), version.as_str()).into_owned();
            ui.label(RichText::new(version).color(tokens.ink_muted));
        }
        mark.at_the_right(ui);
    });
}

fn purpose(ui: &mut Ui, program: SetupProgram, tokens: &Tokens) {
    let purpose = words::purpose(program);
    if program == SetupProgram::Codex {
        explanation(
            ui,
            &format!("{purpose} {}", texts::CODEX_IS_NOT_TESTED),
            tokens,
        );
    } else {
        explanation(ui, purpose, tokens);
    }
}

/// Closed until the user wants it. These are words from outside.
fn show_details(ui: &mut Ui, program: SetupProgram, details: &CleanText, tokens: &Tokens) {
    CollapsingHeader::new(RichText::new(words::DETAILS).small())
        .id_salt(program)
        .show(ui, |ui| {
            explanation(ui, words::DETAILS_EXPLAINED, tokens);
            ScrollArea::vertical()
                .id_salt("details")
                .max_height(MOST_HEIGHT_OF_THE_DETAILS)
                .show(ui, |ui| agent_text(ui, details.as_str(), tokens));
        });
}

/// What the character says, in a balloon whose point goes up to the picture.
fn speech(ui: &mut Ui, text: &str, tokens: &Tokens) {
    let colors = FrameColors {
        outline: tokens.field_edge,
        edge: tokens.field,
        fill: tokens.field,
    };
    ui.add_space(POINT_OF_THE_BALLOON - ui.spacing().item_spacing.y / 2.0);
    let background = ui.painter().add(bevy_egui::egui::Shape::Noop);
    let place = Frame::new()
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(Label::new(text).wrap());
        });
    let area = place.response.rect;
    ui.painter()
        .set(background, pixel_frame(ui.painter(), area, colors));
    // Three steps of two pixels, over the line at the top of the balloon.
    let step = POINT_OF_THE_BALLOON / 3.0;
    let middle = area.center().x;
    for (index, half) in [3.0, 2.0, 1.0].into_iter().enumerate() {
        #[expect(clippy::cast_precision_loss, reason = "there are three")]
        let bottom = area.top() - index as f32 * step;
        let bar = |half: f32, more: f32| {
            Rect::from_min_max(
                Pos2::new(middle - half * step, bottom - step),
                Pos2::new(middle + half * step, bottom + more),
            )
        };
        ui.painter()
            .rect_filled(bar(half + 0.5, 0.0), 0.0, tokens.field_edge);
        ui.painter()
            .rect_filled(bar(half - 0.5, 2.0), 0.0, tokens.field);
    }
}
