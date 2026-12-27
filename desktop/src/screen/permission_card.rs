//! The permission request that the user has to decide, below the messages of who asks.
//!
//! It is the most sober part of the window: nothing in it moves, and the words of the agent are always in their own
//! boxes. The rules of a click are in [`PermissionQueue`](crate::permission_queue::PermissionQueue). What only the
//! screen can know is whether the last row of the text is really on it, which is here, and what the mouse did with
//! "Permitir", which is in [`mouse_clicks_on_allow`](super::mouse_clicks_on_allow).

use std::sync::Arc;
use std::time::Instant;

use bevy_egui::egui::accesskit::Action;
use bevy_egui::egui::text::{LayoutJob, TextFormat};
use bevy_egui::egui::{
    Align2, Color32, Event, FontId, Galley, Id, Key, Label, PointerButton, Pos2, Rect, Response,
    ScrollArea, Sense, Stroke, StrokeKind, TextStyle, Ui, UiBuilder, WidgetInfo, WidgetType, pos2,
    vec2,
};
use botbullpen::agents::{AgentKind, PermissionId};
use botbullpen::orchestration::Role;

use super::UserAction;
use super::lettering::reading_font;
use super::mouse_clicks_on_allow::LastCard;
use super::person_messages::messages;
use super::pixel_frame::{FRAME_WIDTH, FrameColors, PixelButton, pixel_frame};
use super::request_rows::{RequestRows, RowText};
use super::scroll_keys::keyboard_scroll;
use super::theme::{SMALL_TEXT_SIZE, TEXT_SIZE, Tokens};
use crate::office_state::OfficeState;
use crate::permission_queue::{PendingRequest, WhenToAllow};
use crate::texts;

const TITLE_SIZE: f32 = 17.0;
/// Between the frame of the card and what is in it.
const MARGIN: f32 = 10.0;
/// Between a box with words from outside and the words.
const MARGIN_OF_A_BOX: f32 = 7.0;
const SPACE: f32 = 6.0;
/// Above and below its letters.
const SPACE_AROUND_THE_TITLE: f32 = 4.0;
const LEAST_ROWS: usize = 3;
/// With less than this, only the end of the last message would be seen, which may be about another request.
const LEAST_HEIGHT_OF_THE_MESSAGES: f32 = 150.0;
const BUTTON_HEIGHT: f32 = 34.0;
const SPACE_BETWEEN_THE_BUTTONS: f32 = 16.0;

/// Whether the current request is of this person, and so its card is in their messages.
pub(super) fn is_of(office: &OfficeState, role: Role) -> bool {
    office
        .current_request()
        .is_some_and(|request| request.role == role)
}

/// The card takes what it needs, from the bottom, and the messages have the rest.
pub(super) fn card_below_messages(
    ui: &mut Ui,
    office: &mut OfficeState,
    role: Role,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let space = ui.available_rect_before_wrap();
    let Some(request) = office.current_request() else {
        return;
    };
    let id = request.id;
    let agent = office.assignment_of(role).map(|role| role.agent);
    let parts = CardParts::of(ui, request, agent, office.waiting_requests(), space, tokens);
    let is_whole = parts.fits_in(space, ui.clip_rect().intersect(ui.ctx().content_rect()));
    let short = (!is_whole).then(|| {
        let is_zoomed = ui.ctx().zoom_factor() > 1.0;
        let hint = texts::how_to_make_it_fit(office.notice().is_some(), is_zoomed);
        ShortCard::of(ui, &parts, hint, space, tokens)
    });
    let height = short.as_ref().map_or(parts.height(), ShortCard::height);
    let card = space.with_min_y(space.bottom() - height);

    let above = space.with_max_y(card.top() - tokens.space);
    if above.height() >= LEAST_HEIGHT_OF_THE_MESSAGES {
        let builder = UiBuilder::new().max_rect(above).id_salt("above the card");
        messages(
            &mut ui.new_child(builder),
            office.messages_of(role),
            role,
            tokens,
        );
    }

    // The ids of everything in it are of this request: focus, hover and scrolling never pass to the next one.
    let builder = UiBuilder::new().max_rect(card).id_salt(id);
    let mut ui = ui.new_child(builder);
    let last = LastCard::take(&ui);
    let inputs = last.map_or_else(Vec::new, |last| last.inputs(&ui));
    actions.extend(inputs);

    if let Some(short) = short {
        // After the inputs of this frame, so a click that ends now finds a request that cannot be allowed.
        office.request_does_not_fit(id);
        if short.draw(&mut ui, card, tokens) {
            actions.push(UserAction::Deny(id));
        }
        return;
    }
    let mut place = parts.draw_top(&mut ui, card, tokens);
    let Some(request) = office.current_request() else {
        return;
    };
    let seen = parts.draw_details(&mut ui, &mut place, request, tokens);
    if last.is_some_and(|last| last.request == id) {
        office.request_shown(id, seen.end_is_visible, Instant::now());
    } else {
        // The user did not see it before this frame ends, so its time starts in the next one.
        ui.request_repaint();
    }
    let when = office
        .when_to_allow(Instant::now())
        .unwrap_or(WhenToAllow::WhenVisible);
    parts.draw_status(&mut ui, &mut place, request_status(&seen, when), tokens);
    parts.draw_notes(&mut ui, &mut place);

    let [deny, allow] = places_of_the_buttons(place);
    if deny_button(&mut ui, deny, tokens) {
        actions.push(UserAction::Deny(id));
    }
    let allow = allow_place(&mut ui, allow, when, tokens);
    LastCard::keep(&ui, id, allow.rect, when == WhenToAllow::Now);
}

/// In the place of a card that does not fit. A part of a request could deceive, so it shows nothing of it: only who asks,
/// what the user can do about it, and the buttons.
struct ShortCard {
    /// `None` when there is no space even for it.
    title: Option<Arc<Galley>>,
    hint: Arc<Galley>,
}

impl ShortCard {
    fn of(ui: &Ui, parts: &CardParts, hint: String, space: Rect, tokens: &Tokens) -> Self {
        let width = space.width() - 2.0 * (FRAME_WIDTH + MARGIN + SPACE);
        let font = reading_font(ui.ctx(), SMALL_TEXT_SIZE);
        let mut card = Self {
            title: Some(Arc::clone(&parts.title)),
            hint: ui
                .painter()
                .layout(hint, font, tokens.on_attention, width.max(1.0)),
        };
        if card.height() > space.height() {
            card.title = None;
        }
        card
    }

    fn height(&self) -> f32 {
        let title = self.title.as_ref().map_or(0.0, height_of_the_title);
        2.0 * FRAME_WIDTH
            + title
            + SPACE
            + self.hint.size().y
            + 2.0 * SPACE
            + BUTTON_HEIGHT
            + MARGIN
    }

    /// Tells whether the user denies it.
    fn draw(&self, ui: &mut Ui, card: Rect, tokens: &Tokens) -> bool {
        draw_frame(ui, card, tokens);
        let mut inside = card.shrink(FRAME_WIDTH);
        if let Some(title) = &self.title {
            draw_title(ui, inside, title, None, tokens);
            inside.min.y += height_of_the_title(title);
        }
        let mut place = inside.shrink2(vec2(MARGIN, 0.0));
        place.min.y += SPACE;
        let band = place.with_max_y(place.top() + self.hint.size().y);
        ui.painter().rect_filled(band, 0, tokens.attention);
        words(ui, band.min + vec2(SPACE, 0.0), &self.hint);
        place.min.y = band.bottom() + 2.0 * SPACE;
        let [deny, allow] = places_of_the_buttons(place);
        let is_denied = deny_button(ui, deny, tokens);
        allow_place(ui, allow, WhenToAllow::WhenItFits, tokens);
        is_denied
    }
}

/// Everything in the card, laid out before anything is drawn: the text of the agent takes what is left, so the buttons
/// always have their place.
struct CardParts {
    title: Arc<Galley>,
    place_in_the_queue: Option<Arc<Galley>>,
    who: Arc<Galley>,
    /// What the mark of a broken row is, only when there is one.
    broken_rows: Option<Arc<Galley>>,
    name: NameOfTheTool,
    rows: Arc<RequestRows>,
    visible_rows: usize,
    font: FontId,
    row_height: f32,
    place_of_the_mark: f32,
    status_height: f32,
    notes: Vec<Arc<Galley>>,
}

enum NameOfTheTool {
    /// In its own box.
    Box(Vec<OwnedRow>),
    /// It is too long, and this tells where it is.
    InTheText(Arc<Galley>),
}

struct OwnedRow {
    text: String,
    goes_on: bool,
}

/// What is on the screen of the text of the request.
struct Seen {
    end_is_visible: bool,
    rows_below: usize,
    is_empty: bool,
}

impl CardParts {
    fn of(
        ui: &Ui,
        request: &PendingRequest,
        agent: Option<AgentKind>,
        waiting: usize,
        space: Rect,
        tokens: &Tokens,
    ) -> Self {
        let width = space.width() - 2.0 * (FRAME_WIDTH + MARGIN);
        let text = |text: String, size: f32, color: Color32| {
            ui.painter()
                .layout(text, reading_font(ui.ctx(), size), color, width)
        };
        let font = TextStyle::Monospace.resolve(ui.style());
        let (letter, row_height) =
            ui.fonts_mut(|fonts| (fonts.glyph_width(&font, '0'), fonts.row_height(&font)));
        let bar = ui.spacing().scroll.allocated_width();
        // One more column is for the mark of a broken line.
        let columns = whole_in(width - 2.0 * MARGIN_OF_A_BOX - bar, letter).saturating_sub(1);
        let rows = cached_rows(ui, request, columns);
        #[expect(clippy::cast_precision_loss, reason = "a row has some tens of letters")]
        let place_of_the_mark = columns as f32 * letter;

        let name = if rows.name_is_in_the_text() {
            let note = texts::tool_name_is_in_the_text(rows.rows_of_the_name());
            NameOfTheTool::InTheText(text(note, SMALL_TEXT_SIZE, tokens.ink))
        } else {
            let owned = |row: RowText<'_>| OwnedRow {
                text: row.text.to_owned(),
                goes_on: row.goes_on,
            };
            NameOfTheTool::Box(rows.name(request).into_iter().map(owned).collect())
        };
        let mut notes = Vec::new();
        if request.may_run_unprotected {
            let note = texts::MAY_RUN_UNPROTECTED.to_owned();
            notes.push(text(note, SMALL_TEXT_SIZE, tokens.ink));
        }
        if rows.has_codes() {
            let note = texts::REQUEST_HAS_CODES.to_owned();
            notes.push(text(note, SMALL_TEXT_SIZE, tokens.ink));
        }
        if agent == Some(AgentKind::Gemini) {
            let note = texts::GEMINI_STOPS_AT_A_DENIAL.to_owned();
            notes.push(text(note, SMALL_TEXT_SIZE, tokens.ink));
        }
        let who = agent.map_or_else(String::new, texts::wants_to_use);
        let queue = (waiting > 1).then(|| texts::place_in_the_queue(waiting));
        let mut parts = Self {
            title: text(
                texts::asks_for_permission(request.role),
                TITLE_SIZE,
                tokens.on_attention,
            ),
            place_in_the_queue: queue.map(|queue| text(queue, TEXT_SIZE, tokens.on_attention)),
            who: text(who, TEXT_SIZE, tokens.ink),
            broken_rows: rows.has_broken_rows().then(|| {
                ui.painter()
                    .layout_job(legend_of_a_broken_row(ui, &font, tokens))
            }),
            name,
            visible_rows: 0,
            status_height: text(
                texts::END_OF_THE_REQUEST.to_owned(),
                SMALL_TEXT_SIZE,
                tokens.ink,
            )
            .size()
            .y + 4.0,
            rows,
            font,
            row_height,
            place_of_the_mark,
            notes,
        };
        let left = space.height() - parts.height();
        let count = parts.rows.count();
        parts.visible_rows = whole_in(left, row_height).max(LEAST_ROWS).min(count);
        parts
    }

    /// `visible` is what the user can see of the panel.
    fn fits_in(&self, space: Rect, visible: Rect) -> bool {
        // Less than a pixel is only the rounding of the sums.
        const ROUNDING: f32 = 0.5;
        let card = space.with_min_y(space.bottom() - self.height());
        space.expand(ROUNDING).contains_rect(card) && visible.expand(ROUNDING).contains_rect(card)
    }

    fn height(&self) -> f32 {
        let notes: f32 = self.notes.iter().map(|note| note.size().y + SPACE).sum();
        2.0 * FRAME_WIDTH
            + height_of_the_title(&self.title)
            + SPACE
            + self.who.size().y
            + SPACE
            + self.height_of_the_name()
            + SPACE
            + self.height_of_the_details()
            + SPACE
            + self.status_height
            + SPACE
            + notes
            + BUTTON_HEIGHT
            + MARGIN
    }

    fn height_of_the_name(&self) -> f32 {
        match &self.name {
            NameOfTheTool::Box(rows) => self.height_of_a_box(rows.len()),
            NameOfTheTool::InTheText(note) => note.size().y,
        }
    }

    fn height_of_the_details(&self) -> f32 {
        self.height_of_a_box(self.visible_rows)
    }

    fn height_of_a_box(&self, rows: usize) -> f32 {
        #[expect(clippy::cast_precision_loss, reason = "only the rows on the screen")]
        let rows = rows as f32;
        rows * self.row_height + 2.0 * MARGIN_OF_A_BOX
    }

    /// Who asks and for which tool. Gives the place of what comes next.
    fn draw_top(&self, ui: &mut Ui, card: Rect, tokens: &Tokens) -> Rect {
        draw_frame(ui, card, tokens);
        let inside = card.shrink(FRAME_WIDTH);
        let queue = self.place_in_the_queue.as_ref();
        draw_title(ui, inside, &self.title, queue, tokens);
        let mut place = inside
            .shrink2(vec2(MARGIN, 0.0))
            .with_max_y(inside.bottom() - MARGIN);
        place.min.y += height_of_the_title(&self.title) + SPACE;
        words(ui, place.min, &self.who);
        if let Some(legend) = &self.broken_rows {
            // Above the column of the marks.
            let row = place.with_max_y(place.top() + self.who.size().y);
            let area = Align2::RIGHT_CENTER.align_size_within_rect(legend.size(), row);
            words(ui, area.min, legend);
        }
        place.min.y += self.who.size().y + SPACE;
        match &self.name {
            NameOfTheTool::InTheText(note) => words(ui, place.min, note),
            NameOfTheTool::Box(rows) => {
                let area = place.with_max_y(place.top() + self.height_of_the_name());
                outside_box(ui, area, tokens);
                let rows = rows.iter().map(|row| RowText {
                    text: &row.text,
                    goes_on: row.goes_on,
                });
                let text = area.shrink(MARGIN_OF_A_BOX);
                self.draw_rows(ui, text, rows.clone(), tokens);
                readable(ui, text, "name", || joined(rows.clone()));
            }
        }
        place.min.y += self.height_of_the_name() + SPACE;
        place
    }

    /// The text goes up and down by whole rows, so that a row is on the screen or is not, and never only a part of it.
    fn draw_details(
        &self,
        ui: &mut Ui,
        place: &mut Rect,
        request: &PendingRequest,
        tokens: &Tokens,
    ) -> Seen {
        let area = place.with_max_y(place.top() + self.height_of_the_details());
        place.min.y = area.bottom() + SPACE;
        outside_box(ui, area, tokens);
        let scrolled = area.shrink2(vec2(1.0, MARGIN_OF_A_BOX));
        let count = self.rows.count();
        #[expect(
            clippy::cast_precision_loss,
            reason = "a row is far larger than the error"
        )]
        let total = count as f32 * self.row_height;
        let builder = UiBuilder::new().max_rect(scrolled).id_salt("details");
        let mut inside = ui.new_child(builder);
        let mut scroll = ScrollArea::vertical()
            .auto_shrink(false)
            .min_scrolled_height(0.0)
            .show_viewport(&mut inside, |ui, _| ui.set_height(total));
        let by_the_keyboard = if count > self.visible_rows {
            let id = ui.id().with("keys of the details");
            keyboard_scroll(ui, area, id, texts::REQUEST_DETAILS, tokens)
        } else {
            0.0
        };
        let furthest = (total - scrolled.height()).max(0.0);
        let offset = (scroll.state.offset.y + by_the_keyboard).clamp(0.0, furthest);
        if by_the_keyboard != 0.0 {
            scroll.state.offset.y = offset;
            scroll.state.store(ui.ctx(), scroll.id);
        }

        let first = nearest_row(offset, self.row_height).min(count - self.visible_rows);
        let rows =
            (first..first + self.visible_rows).filter_map(|index| self.rows.row(request, index));
        let text = area.shrink(MARGIN_OF_A_BOX);
        self.draw_rows(ui, text, rows.clone(), tokens);
        // Only what is on the screen: the user hears what the others see, and the tree never gets 1 MB.
        readable(ui, text, "visible rows", || {
            format!("{}: {}", texts::REQUEST_DETAILS, joined(rows.clone()))
        });
        let rows_below = count - self.visible_rows - first;
        Seen {
            end_is_visible: rows_below == 0 && ui.clip_rect().contains_rect(text),
            rows_below,
            is_empty: request.details.as_str().is_empty(),
        }
    }

    fn draw_rows<'a>(
        &self,
        ui: &Ui,
        area: Rect,
        rows: impl Iterator<Item = RowText<'a>>,
        tokens: &Tokens,
    ) {
        let painter = ui.painter();
        let mut position = area.min;
        for row in rows {
            painter.text(
                position,
                Align2::LEFT_TOP,
                row.text,
                self.font.clone(),
                tokens.ink,
            );
            if row.goes_on {
                // In a column where the agent never writes, and in the color of what is not from it.
                painter.text(
                    position + vec2(self.place_of_the_mark, 0.0),
                    Align2::LEFT_TOP,
                    texts::BROKEN_ROW,
                    self.font.clone(),
                    tokens.ink_muted,
                );
            }
            position.y += self.row_height;
        }
    }

    fn draw_status(&self, ui: &mut Ui, place: &mut Rect, status: Status, tokens: &Tokens) {
        let area = place.with_max_y(place.top() + self.status_height);
        place.min.y = area.bottom() + SPACE;
        let color = if status.needs_the_user {
            ui.painter().rect_filled(area, 0, tokens.attention);
            tokens.on_attention
        } else {
            tokens.ink_muted
        };
        let font = reading_font(ui.ctx(), SMALL_TEXT_SIZE);
        let text = ui.painter().layout_no_wrap(status.text, font, color);
        let left = if status.needs_the_user { SPACE } else { 0.0 };
        words(ui, area.min + vec2(left, 2.0), &text);
    }

    fn draw_notes(&self, ui: &mut Ui, place: &mut Rect) {
        for note in &self.notes {
            words(ui, place.min, note);
            place.min.y += note.size().y + SPACE;
        }
    }
}

struct Status {
    text: String,
    needs_the_user: bool,
}

fn request_status(seen: &Seen, when: WhenToAllow) -> Status {
    let needs_the_user = seen.rows_below > 0 && when == WhenToAllow::AfterItsEnd;
    let text = if seen.rows_below > 0 {
        texts::more_of_the_request(seen.rows_below, needs_the_user)
    } else if seen.is_empty {
        texts::NO_DETAILS.to_owned()
    } else {
        texts::END_OF_THE_REQUEST.to_owned()
    };
    Status {
        text,
        needs_the_user,
    }
}

/// How many letters or rows fit.
fn whole_in(space: f32, one: f32) -> usize {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "it was limited to what a screen can have"
    )]
    let count = (space / one).floor().clamp(0.0, 10_000.0) as usize;
    count
}

fn nearest_row(offset: f32, row_height: f32) -> usize {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "it is a small positive number"
    )]
    let row = (offset / row_height).round().max(0.0) as usize;
    row
}

/// Breaking 1 MB in rows takes some milliseconds, so it is done once for each request and width.
fn cached_rows(ui: &Ui, request: &PendingRequest, columns: usize) -> Arc<RequestRows> {
    type Cached = Option<((PermissionId, usize), Arc<RequestRows>)>;
    let key = (request.id, columns);
    let place = Id::new("rows of the request");
    if let Some((_, rows)) = ui
        .data(|data| data.get_temp::<Cached>(place))
        .flatten()
        .filter(|(cached, _)| *cached == key)
    {
        return rows;
    }
    let rows = Arc::new(RequestRows::of(request, columns));
    let cached: Cached = Some((key, Arc::clone(&rows)));
    ui.data_mut(|data| data.insert_temp(place, cached));
    rows
}

fn draw_frame(ui: &Ui, card: Rect, tokens: &Tokens) {
    let colors = FrameColors {
        outline: tokens.outline,
        edge: tokens.edge,
        fill: tokens.panel,
    };
    let frame = pixel_frame(ui.painter(), card, colors);
    ui.painter().add(frame);
}

fn height_of_the_title(title: &Arc<Galley>) -> f32 {
    title.size().y + 2.0 * SPACE_AROUND_THE_TITLE
}

/// The band at the top of the card, with who asks and the place in the queue.
fn draw_title(
    ui: &mut Ui,
    inside: Rect,
    title: &Arc<Galley>,
    queue: Option<&Arc<Galley>>,
    tokens: &Tokens,
) {
    let band = inside.with_max_y(inside.top() + height_of_the_title(title));
    ui.painter().rect_filled(band, 0, tokens.attention);
    words(ui, band.min + vec2(MARGIN, SPACE_AROUND_THE_TITLE), title);
    if let Some(queue) = queue {
        let area = Align2::RIGHT_CENTER.align_size_within_rect(queue.size(), band);
        words(ui, area.translate(vec2(-MARGIN, 0.0)).min, queue);
    }
}

/// Words of the program, already laid out.
fn words(ui: &mut Ui, position: Pos2, text: &Arc<Galley>) {
    let label = Label::new(Arc::clone(text)).selectable(false);
    ui.put(Rect::from_min_size(position, text.size()), label);
}

/// The mark has the font of the rows: in another one it has another shape, and it would not explain what is seen.
fn legend_of_a_broken_row(ui: &Ui, font_of_the_rows: &FontId, tokens: &Tokens) -> LayoutJob {
    let color = tokens.ink_muted;
    let mark = TextFormat::simple(font_of_the_rows.clone(), color);
    let words = TextFormat::simple(reading_font(ui.ctx(), SMALL_TEXT_SIZE), color);
    let mut legend = LayoutJob::default();
    legend.append(texts::BROKEN_ROW, 0.0, mark);
    legend.append(texts::WHAT_A_BROKEN_ROW_IS, 0.0, words);
    legend
}

/// Painted words do not exist for an accessibility tool. This gives them to it as text, which has no action: a tool can
/// read a request and deny it, and never allow it.
fn readable(ui: &Ui, area: Rect, id: &str, words: impl Fn() -> String) {
    let response = ui.interact(area, ui.id().with(id), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, words()));
}

/// As the agent wrote it: the rows of one line are together again.
fn joined<'a>(rows: impl Iterator<Item = RowText<'a>>) -> String {
    let mut text = String::new();
    for row in rows {
        text.push_str(row.text);
        if !row.goes_on {
            text.push('\n');
        }
    }
    text.truncate(text.trim_end_matches('\n').len());
    text
}

/// The same look as every word from outside.
fn outside_box(ui: &Ui, area: Rect, tokens: &Tokens) {
    let edge = Stroke::new(1.0, tokens.outside_edge);
    ui.painter()
        .rect(area, 0, tokens.outside, edge, StrokeKind::Inside);
}

/// "Negar" and "Permitir", with the same size and far from each other.
fn places_of_the_buttons(place: Rect) -> [Rect; 2] {
    let size = vec2(
        ((place.width() - SPACE_BETWEEN_THE_BUTTONS) / 2.0).floor(),
        BUTTON_HEIGHT,
    );
    let right = pos2(place.right() - size.x, place.top());
    [place.min, right].map(|position| Rect::from_min_size(position, size))
}

/// Tells whether the user asked for it. Denying is always safe, so the mouse, the keyboard and an accessibility tool can
/// do it. Only a key that is held does not count: it may have been pressed for something else.
fn deny_button(ui: &mut Ui, place: Rect, tokens: &Tokens) -> bool {
    let button = PixelButton::new(texts::DENY, tokens)
        .still()
        .fills(place.size());
    // The automatic id counts what was drawn before it, and the short card draws less: the focus and a click would be lost
    // when one card takes the place of the other. This one still has the id of the request inside.
    let own_id = UiBuilder::new().id(ui.id().with("deny")).max_rect(place);
    let response = ui.scope_builder(own_id, |ui| ui.add(button)).inner;
    let is_key = |event: &Event| {
        matches!(
            event,
            Event::Key {
                key: Key::Enter | Key::Space,
                pressed: true,
                repeat: false,
                ..
            }
        )
    };
    let by_the_keyboard = response.has_focus() && ui.input(|input| input.events.iter().any(is_key));
    let by_a_tool =
        ui.input(|input| input.has_accesskit_action_request(response.id, Action::Click));
    response.clicked_by(PointerButton::Primary) || by_the_keyboard || by_a_tool
}

/// It only looks like a button: see [`LastCard::inputs`].
fn allow_place(ui: &mut Ui, place: Rect, when: WhenToAllow, tokens: &Tokens) -> Response {
    let why_not = texts::why_not_allow(when);
    let button = PixelButton::new(texts::ALLOW, tokens)
        .colors(tokens.primary)
        .still()
        .without_clicks()
        .fills(place.size());
    let response = ui
        .add_enabled_ui(why_not.is_none(), |ui| ui.put(place, button))
        .inner;
    match why_not {
        Some(why_not) => response.on_disabled_hover_text(why_not),
        None => response,
    }
}

#[cfg(test)]
mod tests {
    use botbullpen::presentation::CUT_MARK;

    use super::*;
    use crate::clean_text::CleanText;
    use crate::screen::drawn_screen::DrawnScreen;

    /// The rows are counted by characters. One that is wider, or that the font does not have, would push the end of a
    /// row out of the box.
    #[test]
    fn every_character_that_may_appear_has_the_same_width() {
        DrawnScreen::new().drawn(|ui, _| {
            let font = TextStyle::Monospace.resolve(ui.style());
            let possible = ('!'..='\u{2fff}').filter(|character| {
                let text = character.to_string();
                *character == CUT_MARK
                    || texts::BROKEN_ROW.contains(*character)
                    || CleanText::request_details(&text).as_str() == text
            });
            ui.fonts_mut(|fonts| {
                let width = fonts.glyph_width(&font, '0');
                for character in possible {
                    let found = fonts.glyph_width(&font, character);
                    assert!((found - width).abs() < 0.001, "{character}: {found}");
                    let mut font = fonts.fonts.font(&font.family);
                    assert!(font.characters().contains_key(&character), "{character}");
                }
            });
        });
    }
}
