//! How the last run ended: what happened, what nobody reviewed, and the texts of the agents.
//!
//! It draws only what [`OutcomeView`] and [`ShownEvidence`] have. The two lists are always there, right below the
//! outcome, so an approval is never seen without them. Everything that may be long has its own place that scrolls, with a
//! part of the height: neither the outcome nor the tabs leave the window because of a long list.

use std::sync::Arc;

use bevy_egui::egui::text::{LayoutJob, TextFormat};
use bevy_egui::egui::{
    Context, FontId, Galley, Id, Label, Rect, Response, RichText, ScrollArea, Sense, TextStyle, Ui,
    vec2,
};
use botbullpen::orchestration::{Role, Verdict};

use super::UserAction;
use super::long_text::{Block, LongText, Marks, Tone};
use super::pixel_frame::PixelButton;
use super::side_panel::size_and_close;
use super::theme::{SMALL_TEXT_SIZE, TITLE_SIZE, Tokens};
use crate::clean_text::{CleanMessage, CleanText};
use crate::office_state::{
    ListsState, OfficeState, OutcomeKind, OutcomeView, ResultTab, ShownEvidence,
};
use crate::texts;

/// With less than this, as with a large zoom in a small window, the whole panel scrolls.
const LEAST_HEIGHT: f32 = 350.0;
const LEAST_HEIGHT_OF_A_TAB: f32 = 60.0;
/// Of the height that the titles and the buttons leave: what the messages and the two lists can have together. What they do
/// not use goes to the tab.
const PART_ABOVE_THE_TABS: f32 = 0.65;
const SPACE_BETWEEN: f32 = 6.0;
const HEIGHT_OF_A_BUTTON: f32 = 32.0;
/// "Mandar corrigir" with "Abrir a pasta do registro", and the tabs.
const ROWS_OF_BUTTONS: f32 = 2.0;
/// Of the two lists together: in a narrow panel, the title of each one takes two.
const LINES_OF_THE_TITLES: f32 = 4.0;

const TABS: [(ResultTab, &str); 4] = [
    (ResultTab::Diff, texts::DIFF),
    (ResultTab::Plan, texts::PLAN),
    (ResultTab::Reviews, texts::REVIEWS),
    (ResultTab::Summary, texts::ANSWERS_OF_THE_IMPLEMENTERS),
];

pub(super) fn result_panel(
    ui: &mut Ui,
    office: &OfficeState,
    tab: ResultTab,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let (Some(view), Some(evidence), Some(number)) = (
        office.outcome_view(),
        office.evidence(),
        office.result_number(),
    ) else {
        return;
    };
    let mut texts = ResultTexts::take(ui, number, view);
    let height = ui.available_height().max(LEAST_HEIGHT);
    ScrollArea::vertical()
        .id_salt(("result", number))
        .auto_shrink(false)
        .show(ui, |ui| {
            let mut panel = ResultPanel {
                office,
                view,
                evidence,
                tab,
                tokens,
                texts: &mut texts,
                bottom: ui.cursor().top() + height,
            };
            panel.draw(ui, actions);
        });
    texts.keep(ui);
}

/// The texts of the last result, ready to be drawn. They are made once, when each one is seen for the first time.
///
/// It has no `Debug`, because it holds words of the agents.
#[derive(Clone)]
struct ResultTexts {
    number: u64,
    /// The state may add one after the end, when the user chooses another project.
    count_of_the_messages: usize,
    messages: LongText,
    not_shown: LongText,
    git_changes: LongText,
    /// In the order of [`TABS`].
    tabs: [Option<LongText>; TABS.len()],
    /// The tab that the last click on "Copiar" copied, while it is open.
    copied: Option<ResultTab>,
}

/// Forgets the texts of the last result, which may be huge. For when there is none anymore.
pub(super) fn forget_result(ui: &Ui) {
    ui.data_mut(|data| data.remove_temp::<Option<ResultTexts>>(ResultTexts::id()));
}

impl ResultTexts {
    fn id() -> Id {
        Id::new("texts of the result")
    }

    fn take(ui: &Ui, number: u64, view: &OutcomeView) -> Self {
        let last = ui.data_mut(|data| data.remove_temp::<Option<Self>>(Self::id()));
        let count_of_the_messages = view.messages.len();
        let mut texts = last
            .flatten()
            .filter(|last| last.number == number)
            .unwrap_or_else(|| Self {
                number,
                count_of_the_messages,
                messages: messages_of(ui.ctx(), &view.messages),
                not_shown: list_of(ui.ctx(), &view.not_shown),
                git_changes: list_of(ui.ctx(), &view.git_changes),
                tabs: Default::default(),
                copied: None,
            });
        if texts.count_of_the_messages != count_of_the_messages {
            texts.count_of_the_messages = count_of_the_messages;
            texts.messages = messages_of(ui.ctx(), &view.messages);
        }
        texts
    }

    fn keep(self, ui: &Ui) {
        ui.data_mut(|data| data.insert_temp(Self::id(), Some(self)));
    }
}

fn messages_of(context: &Context, messages: &[CleanMessage]) -> LongText {
    let blocks = messages.iter().map(|message| match message.quote() {
        Some(quote) => {
            let block = Block::text(context, quote.as_str()).with_codes(quote.has_codes());
            block.below(message.text(), Tone::Common)
        }
        None => Block::title(message.text(), Tone::Common),
    });
    LongText::new(blocks.collect(), Marks::None)
}

/// The names with the same reason are together, in the order in which the first one of each reason came.
fn list_of(context: &Context, items: &[CleanMessage]) -> LongText {
    #[derive(Default)]
    struct Names {
        lines: String,
        have_codes: bool,
    }

    let mut names_of: Vec<(&str, Names)> = Vec::new();
    for item in items {
        let reason = item.text();
        // There are few reasons, whatever the number of names is.
        let place = names_of.iter().position(|(other, _)| *other == reason);
        let place = place.unwrap_or_else(|| {
            names_of.push((reason, Names::default()));
            names_of.len() - 1
        });
        if let Some(name) = item.quote() {
            let (_, names) = &mut names_of[place];
            names.lines.push_str(name.as_str());
            names.lines.push('\n');
            names.have_codes |= name.has_codes();
        }
    }
    let blocks = names_of.into_iter().map(|(reason, names)| {
        if names.lines.is_empty() {
            Block::title(format!("{}.", texts::capitalized(reason)), Tone::Common)
        } else {
            let reason = texts::capitalized(reason.trim_end_matches(':'));
            Block::text(context, &names.lines)
                .with_codes(names.have_codes)
                .below(format!("{reason}:"), Tone::Common)
        }
    });
    LongText::new(blocks.collect(), Marks::Bullets).with_small_titles()
}

/// `None` when the tab has nothing.
fn text_of_the_tab(
    context: &Context,
    tab: ResultTab,
    evidence: &ShownEvidence,
) -> Option<LongText> {
    let (blocks, marks) = match tab {
        ResultTab::Diff => {
            let diff = evidence.diff.as_ref()?;
            let block = Block::diff(context, diff.as_str()).with_codes(diff.has_codes());
            (with_its_end(block, diff), Marks::BrokenRows)
        }
        ResultTab::Plan => (answer(context, None, evidence.plan.as_ref()?), Marks::None),
        ResultTab::Reviews if evidence.reviews.is_empty() => return None,
        ResultTab::Reviews => {
            let blocks = (1..=evidence.reviewers).flat_map(|number| {
                let mut reviews = evidence.reviews.iter();
                match reviews.find(|review| review.reviewer == number) {
                    Some(review) => {
                        let title = texts::verdict_title(number, review.verdict);
                        let title = (title, tone_of(review.verdict));
                        answer(context, Some(title), &review.text)
                    }
                    None => did_not_answer(Role::Reviewer(number)),
                }
            });
            (blocks.collect(), Marks::None)
        }
        ResultTab::Summary if evidence.implementer_answers.is_empty() => return None,
        ResultTab::Summary => {
            let blocks = (1..=evidence.implementers).flat_map(|number| {
                let role = Role::Implementer(number);
                match evidence.implementer_answers.get(number - 1) {
                    Some(text) => {
                        let title = (texts::role_title(role), Tone::Common);
                        answer(context, Some(title), text)
                    }
                    None => did_not_answer(role),
                }
            });
            (blocks.collect(), Marks::None)
        }
    };
    Some(LongText::new(blocks, marks))
}

fn answer(context: &Context, title: Option<(String, Tone)>, text: &CleanText) -> Vec<Block> {
    if text.as_str().trim().is_empty() {
        let title = title.map(|(title, tone)| Block::title(title, tone));
        return title
            .into_iter()
            .chain([Block::title(texts::ANSWER_WITHOUT_TEXT, Tone::Muted)])
            .collect();
    }
    let block = Block::text(context, text.as_str()).with_codes(text.has_codes());
    let block = match title {
        Some((title, tone)) => block.below(title, tone),
        None => block,
    };
    with_its_end(block, text)
}

/// A text that was cut tells it where the user finds the end of it.
fn with_its_end(block: Block, text: &CleanText) -> Vec<Block> {
    let end = text
        .was_cut()
        .then(|| Block::title(texts::ENTRY_WAS_CUT, Tone::Muted));
    [block].into_iter().chain(end).collect()
}

fn did_not_answer(role: Role) -> Vec<Block> {
    vec![Block::title(texts::did_not_answer(role), Tone::Common)]
}

fn tone_of(verdict: Verdict) -> Tone {
    match verdict {
        Verdict::Approved => Tone::Good,
        Verdict::Rejected => Tone::Bad,
        Verdict::Missing => Tone::Common,
    }
}

/// The texts from outside in the tab, as they are kept.
fn sources_of(tab: ResultTab, evidence: &ShownEvidence) -> Vec<&CleanText> {
    match tab {
        ResultTab::Diff => evidence.diff.iter().collect(),
        ResultTab::Plan => evidence.plan.iter().collect(),
        ResultTab::Reviews => evidence.reviews.iter().map(|review| &review.text).collect(),
        ResultTab::Summary => evidence.implementer_answers.iter().collect(),
    }
}

/// What "Copiar" gives: the texts without what the screen adds, except whose each one is.
fn copy_of(tab: ResultTab, evidence: &ShownEvidence) -> String {
    let below = |title: String, text: &CleanText| format!("{title}\n{}", text.as_str());
    let parts: Vec<String> = match tab {
        ResultTab::Diff | ResultTab::Plan => sources_of(tab, evidence)
            .into_iter()
            .map(|text| text.as_str().to_owned())
            .collect(),
        ResultTab::Reviews => evidence
            .reviews
            .iter()
            .map(|review| {
                let title = texts::verdict_title(review.reviewer, review.verdict);
                below(title, &review.text)
            })
            .collect(),
        ResultTab::Summary => (1..)
            .zip(&evidence.implementer_answers)
            .map(|(number, text)| below(texts::role_title(Role::Implementer(number)), text))
            .collect(),
    };
    parts.join("\n\n")
}

fn icon_and_tone(kind: OutcomeKind) -> (char, Tone) {
    match kind {
        OutcomeKind::Approved => ('✔', Tone::Good),
        OutcomeKind::Rejected | OutcomeKind::Failed => ('✖', Tone::Bad),
        OutcomeKind::NotReviewed => ('⚠', Tone::Common),
        OutcomeKind::NothingChanged => ('◻', Tone::Common),
        OutcomeKind::Stopped => ('⏹', Tone::Common),
    }
}

struct ResultPanel<'a> {
    office: &'a OfficeState,
    view: &'a OutcomeView,
    evidence: &'a ShownEvidence,
    tab: ResultTab,
    tokens: &'a Tokens,
    texts: &'a mut ResultTexts,
    /// Where the panel ends. The tab takes everything until there.
    bottom: f32,
}

impl ResultPanel<'_> {
    fn draw(&mut self, ui: &mut Ui, actions: &mut Vec<UserAction>) {
        ui.spacing_mut().item_spacing.y = SPACE_BETWEEN;
        self.outcome(ui, actions);
        self.messages_and_lists(ui);
        self.what_to_do(ui, actions);
        self.tabs(ui, actions);
        self.open_tab(ui);
    }

    fn outcome(&self, ui: &mut Ui, actions: &mut Vec<UserAction>) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = self.tokens.space_small;
            let (icon, tone) = icon_and_tone(self.view.kind);
            let title = format!("{icon} {}", texts::outcome_title(self.view.kind));
            let title = RichText::new(title).size(TITLE_SIZE);
            ui.add(Label::new(title.color(tone.color(self.tokens))).extend());
            size_and_close(ui, self.office, self.tokens, actions);
        });
    }

    fn messages_and_lists(&mut self, ui: &mut Ui) {
        let note = self.note_about_the_names(ui);
        let height_of_the_note = note
            .as_ref()
            .map_or(0.0, |note| note.size().y + SPACE_BETWEEN);
        let [of_the_messages, of_not_shown, of_git] =
            self.heights_above_the_tabs(ui, height_of_the_note);

        self.messages(ui, of_the_messages);
        if let Some(warning) = texts::lists_warning(self.view.lists) {
            let warning = RichText::new(format!("⚠ {warning}")).small();
            ui.add(Label::new(warning.color(self.tokens.ink)).wrap());
        }
        if let Some(note) = note {
            ui.add(Label::new(note));
        }
        if self.has_lists() {
            self.lists(ui, [of_not_shown, of_git]);
        }
    }

    /// Of the messages, of what nobody reviewed and of the changes in Git. Each one gets what it needs, until its part of
    /// the height. It does not depend on the open tab, or the tabs would move under the mouse.
    fn heights_above_the_tabs(&mut self, ui: &Ui, height_of_the_note: f32) -> [f32; 3] {
        let width = ui.available_width();
        let height_of_a_line = ui.text_style_height(&TextStyle::Small) + SPACE_BETWEEN;
        let left = self.bottom
            - ui.cursor().top()
            - ROWS_OF_BUTTONS * (HEIGHT_OF_A_BUTTON + SPACE_BETWEEN)
            - LINES_OF_THE_TITLES * height_of_a_line;
        let wanted = [
            &mut self.texts.messages,
            &mut self.texts.not_shown,
            &mut self.texts.git_changes,
        ]
        .map(|text| text.height(ui, width));
        // The note is of the texts here, so it takes nothing from the tab.
        shares(wanted, left * PART_ABOVE_THE_TABS - height_of_the_note)
    }

    /// One for the messages and the two lists, when a name in any of them has codes.
    fn note_about_the_names(&self, ui: &Ui) -> Option<Arc<Galley>> {
        let texts = &self.texts;
        let has_codes = [&texts.messages, &texts.not_shown, &texts.git_changes]
            .into_iter()
            .any(LongText::has_codes);
        has_codes.then(|| {
            let mut note = notes_about(ui, false, true, self.tokens);
            note.wrap.max_width = ui.available_width();
            ui.painter().layout_job(note)
        })
    }

    fn messages(&mut self, ui: &mut Ui, height: f32) {
        let area = place_with(ui, height);
        let id = Id::new(("messages of the result", self.texts.number));
        let messages = &mut self.texts.messages;
        messages.show(ui, area, id, texts::WHAT_HAPPENED, self.tokens);
    }

    /// Without them, the warning already tells that they were not made.
    fn has_lists(&self) -> bool {
        self.view.lists != ListsState::NotMade
            || !self.view.not_shown.is_empty()
            || !self.view.git_changes.is_empty()
    }

    fn lists(&mut self, ui: &mut Ui, [of_not_shown, of_git]: [f32; 2]) {
        let view = self.view;
        let not_shown = self.title_of_the_list(texts::NOT_SHOWN_TITLE, &view.not_shown, false);
        let git_changes = self.title_of_the_list(
            texts::GIT_CHANGES_TITLE,
            &view.git_changes,
            view.is_git_unsafe,
        );
        for (name, title, list, height) in [
            (
                texts::NOT_SHOWN_TITLE,
                not_shown,
                &mut self.texts.not_shown,
                of_not_shown,
            ),
            (
                texts::GIT_CHANGES_TITLE,
                git_changes,
                &mut self.texts.git_changes,
                of_git,
            ),
        ] {
            ui.add(Label::new(title).wrap());
            if list.is_empty() {
                continue;
            }
            let area = place_with(ui, height);
            let id = Id::new((name, self.texts.number));
            list.show(ui, area, id, name, self.tokens);
        }
    }

    /// With how many there are, because the list may scroll. An empty one only says that there is nothing when it is known.
    fn title_of_the_list(&self, title: &str, items: &[CleanMessage], is_unsafe: bool) -> LayoutJob {
        let font = FontId::proportional(SMALL_TEXT_SIZE);
        let format = |tone: Tone| TextFormat::simple(font.clone(), tone.color(self.tokens));
        let count = match (items.len(), self.view.lists) {
            (0, ListsState::Complete) => texts::NOTHING.to_owned(),
            (0, ListsState::MayBeIncomplete | ListsState::NotMade) => {
                texts::LIST_IS_NOT_KNOWN.to_owned()
            }
            (count, _) => texts::count_of_items(count),
        };
        let mut job = LayoutJob::default();
        job.append(&format!("{title} {count}"), 0.0, format(Tone::Common));
        if is_unsafe {
            let warning = format!("  ⚠ {}", texts::CHECK_BEFORE_USING_GIT);
            job.append(&warning, 0.0, format(Tone::Bad));
        }
        job
    }

    fn what_to_do(&self, ui: &mut Ui, actions: &mut Vec<UserAction>) {
        if self.office.request_under_correction().is_some() {
            let text = RichText::new(texts::CORRECTION_IS_IN_THE_BAR).small();
            ui.add(Label::new(text.color(self.tokens.ink)).wrap());
        }
        ui.horizontal(|ui| {
            if self.office.can_correct() {
                let button = PixelButton::new(texts::CORRECT, self.tokens)
                    .colors(self.tokens.primary)
                    .small();
                if add(ui, button).clicked() {
                    actions.push(UserAction::PrepareCorrection);
                }
            }
            if self.office.record_folder().is_some() {
                let button = PixelButton::new(texts::OPEN_RECORD_FOLDER, self.tokens).small();
                if add(ui, button).clicked() {
                    actions.push(UserAction::OpenRecordFolder);
                }
            }
        });
    }

    fn tabs(&mut self, ui: &mut Ui, actions: &mut Vec<UserAction>) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = self.tokens.space_small;
            for (tab, text) in TABS {
                let button = PixelButton::new(text, self.tokens).small();
                if add(ui, button.selected(tab == self.tab)).clicked() {
                    actions.push(UserAction::OpenResultTab(tab));
                }
            }
            if sources_of(self.tab, self.evidence).is_empty() {
                return;
            }
            if self.texts.copied.is_some_and(|tab| tab != self.tab) {
                self.texts.copied = None;
            }
            // The button keeps its place when its words change.
            let button = |text| PixelButton::new(text, self.tokens).small();
            let width = button(texts::COPY)
                .width(ui)
                .max(button(texts::COPIED).width(ui));
            let place = vec2(width.ceil(), HEIGHT_OF_A_BUTTON);
            let text = if self.texts.copied.is_some() {
                texts::COPIED
            } else {
                texts::COPY
            };
            let left = ui.available_size_before_wrap().x - place.x;
            ui.add_space((left - 1.0).max(0.0));
            if add(ui, button(text).fills(place)).clicked() {
                ui.ctx().copy_text(copy_of(self.tab, self.evidence));
                self.texts.copied = Some(self.tab);
                // The words of this frame were already drawn.
                ui.ctx().request_repaint();
            }
        });
    }

    fn open_tab(&mut self, ui: &mut Ui) {
        let place = TABS.iter().position(|(tab, _)| *tab == self.tab);
        let Some((place, name)) = place.map(|place| (place, TABS[place].1)) else {
            return;
        };
        let text = &mut self.texts.tabs[place];
        if text.is_none() {
            *text = text_of_the_tab(ui.ctx(), self.tab, self.evidence);
        }
        let Some(text) = text else {
            let why = texts::why_tab_is_empty(self.tab, self.view.kind);
            ui.add(Label::new(why).wrap());
            return;
        };
        // The rows are broken before anything is drawn, because the notes above depend on them.
        text.height(ui, ui.available_width());
        let notes = notes_about(ui, text.has_broken_rows(), text.has_codes(), self.tokens);
        if !notes.is_empty() {
            ui.add(Label::new(notes).wrap());
        }
        let height = (self.bottom - ui.cursor().top()).max(LEAST_HEIGHT_OF_A_TAB);
        let area = place_with(ui, height);
        let id = Id::new((name, self.texts.number));
        text.show(ui, area, id, name, self.tokens);
    }
}

/// The keyboard brings to the screen what it reaches, when the whole panel scrolls.
fn add(ui: &mut Ui, button: PixelButton) -> Response {
    let response = ui.add(button);
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    response
}

/// Divides a height: who needs less than an equal part leaves the rest to the others.
fn shares(wanted: [f32; 3], height: f32) -> [f32; 3] {
    let mut order = [0, 1, 2];
    order.sort_by(|one, other| wanted[*one].total_cmp(&wanted[*other]));
    let mut shares = [0.0; 3];
    let mut left = height.max(0.0);
    for (index, parts) in order.into_iter().zip([3.0, 2.0, 1.0]) {
        shares[index] = wanted[index].min((left / parts).floor());
        left -= shares[index];
    }
    shares
}

fn place_with(ui: &mut Ui, height: f32) -> Rect {
    let size = vec2(ui.available_width(), height);
    ui.allocate_exact_size(size, Sense::hover()).0
}

/// What the marks of the program in the text below are.
fn notes_about(ui: &Ui, has_broken_rows: bool, has_codes: bool, tokens: &Tokens) -> LayoutJob {
    let color = tokens.ink_muted;
    let words = TextFormat::simple(FontId::proportional(SMALL_TEXT_SIZE), color);
    let mut notes = LayoutJob::default();
    if has_broken_rows {
        // In the font of the rows: in another one it has another shape, and it would not explain what is seen.
        let font = TextStyle::Monospace.resolve(ui.style());
        notes.append(texts::BROKEN_ROW, 0.0, TextFormat::simple(font, color));
        notes.append(texts::WHAT_A_BROKEN_ROW_IS, 0.0, words.clone());
        notes.append(if has_codes { ".  " } else { "." }, 0.0, words.clone());
    }
    if has_codes {
        notes.append(texts::TEXT_HAS_CODES, 0.0, words);
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_needs_less_leaves_the_rest_to_the_others() {
        assert_eq!(shares([10.0, 20.0, 30.0], 100.0), [10.0, 20.0, 30.0]);
        assert_eq!(shares([500.0, 20.0, 500.0], 100.0), [40.0, 20.0, 40.0]);
        assert_eq!(shares([500.0, 500.0, 0.0], 100.0), [50.0, 50.0, 0.0]);
        assert_eq!(shares([500.0; 3], -10.0), [0.0; 3]);
    }
}
