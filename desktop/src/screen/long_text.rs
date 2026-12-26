//! Texts from outside that may be huge, such as a diff or a review, in one place that scrolls. Only the rows that can be
//! seen are laid out.
//!
//! The text is in the fixed-width font, so where each row is comes from counting: the lines are broken once for each
//! width, and the first row on the screen is found without walking the ones before it. A line that is too long goes on in
//! the next rows and never to the side: one line may have the whole 2 MiB, and nothing may stay hidden at the right.
//!
//! The words of the program (a title above each text) are outside of the boxes, as everywhere else.

use std::borrow::Cow;
use std::ops::Range;

use bevy_egui::egui::{
    Align2, Color32, Context, FontId, Id, Pos2, Rect, ScrollArea, Sense, Stroke, StrokeKind,
    TextStyle, Ui, UiBuilder, WidgetInfo, WidgetType, pos2, vec2,
};

use super::agent_text::drawable;
use super::diff_view::{DiffLine, lines_of};
use super::scroll_keys::keyboard_scroll;
use super::theme::Tokens;
use super::wrapped_rows::{Row, wrapped};
use crate::clean_text::has_new_codes;
use crate::texts;

const MARGIN_OF_A_BOX: f32 = 5.0;
const SPACE_AFTER_A_TITLE: f32 = 3.0;
const SPACE_AFTER_A_BLOCK: f32 = 8.0;
/// Between the text and the scroll bar.
const SPACE_BESIDE_THE_BAR: f32 = 4.0;
/// Before each name of a list, for its bullet.
const COLUMNS_OF_A_BULLET: usize = 2;

/// How the start or the end of a line is told from a row that is only the rest of one.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Marks {
    /// A paragraph is read the same way wherever it breaks.
    None,
    /// Each line is a name.
    Bullets,
    /// Each line is one of a file, and [`texts::BROKEN_ROW`] tells that it goes on.
    BrokenRows,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tone {
    Common,
    Muted,
    Good,
    Bad,
}

impl Tone {
    pub(super) fn color(self, tokens: &Tokens) -> Color32 {
        match self {
            Self::Common => tokens.ink,
            Self::Muted => tokens.ink_muted,
            Self::Good => tokens.good,
            Self::Bad => tokens.bad,
        }
    }
}

/// Words of the program, and then the ones from outside that they are about. One of the two may be missing.
#[derive(Clone)]
pub(super) struct Block {
    title: Option<(String, Tone)>,
    text: Option<String>,
    /// One for each line of the text, and empty when it is not a diff.
    lines: Vec<DiffLine>,
    /// The code of some character is in its place, because it could deceive or because the fonts of the window do not
    /// have it.
    has_codes: bool,
}

impl Block {
    /// Only words of the program.
    pub(super) fn title(title: impl Into<String>, tone: Tone) -> Self {
        Self {
            title: Some((title.into(), tone)),
            text: None,
            lines: Vec::new(),
            has_codes: false,
        }
    }

    /// `text` is already clean. Only [`with_codes`](Self::with_codes) tells whether the cleaning put codes in it.
    pub(super) fn text(context: &Context, text: &str) -> Self {
        // The last line break ends the last line, and does not begin another one.
        let text = text.strip_suffix('\n').unwrap_or(text);
        let shown = drawable(context, text);
        Self {
            title: None,
            has_codes: matches!(shown, Cow::Owned(_)) && has_new_codes(text, &shown),
            text: Some(shown.into_owned()),
            lines: Vec::new(),
        }
    }

    pub(super) fn diff(context: &Context, diff: &str) -> Self {
        let block = Self::text(context, diff);
        Self {
            lines: block.text.as_deref().map_or_default(lines_of),
            ..block
        }
    }

    /// Whether the text already had codes when it came.
    pub(super) fn with_codes(self, had_codes: bool) -> Self {
        Self {
            has_codes: self.has_codes || had_codes,
            ..self
        }
    }

    pub(super) fn below(self, title: impl Into<String>, tone: Tone) -> Self {
        Self {
            title: Some((title.into(), tone)),
            ..self
        }
    }
}

/// It has no `Debug`, because it holds words of the agents.
#[derive(Clone)]
pub(super) struct LongText {
    blocks: Vec<Block>,
    marks: Marks,
    font_of_the_titles: TextStyle,
    layout: Option<Layout>,
}

/// Where everything is, for one width. The places are in points from the start of the text, in `f64` because 2 MiB of
/// short lines are too high for the precision of the other one.
#[derive(Clone)]
struct Layout {
    width: f32,
    pixels_per_point: f32,
    font: FontId,
    row_height: f32,
    letter: f32,
    columns: usize,
    has_broken_rows: bool,
    blocks: Vec<PlacedBlock>,
    height: f64,
}

#[derive(Clone)]
struct PlacedBlock {
    top: f64,
    /// Where the rows begin.
    top_of_the_rows: f64,
    bottom: f64,
    rows: Vec<Row>,
    /// One for each row, and empty when it is not a diff.
    kinds: Vec<DiffLine>,
}

impl LongText {
    pub(super) fn new(blocks: Vec<Block>, marks: Marks) -> Self {
        Self {
            blocks,
            marks,
            font_of_the_titles: TextStyle::Body,
            layout: None,
        }
    }

    pub(super) fn with_small_titles(self) -> Self {
        Self {
            font_of_the_titles: TextStyle::Small,
            ..self
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    /// Whether the program put some code in the texts from outside, for the screen to tell it.
    pub(super) fn has_codes(&self) -> bool {
        self.blocks.iter().any(|block| block.has_codes)
    }

    /// Whether some line of this width goes on in the next row, for the screen to explain the mark.
    pub(super) fn has_broken_rows(&self) -> bool {
        self.marks == Marks::BrokenRows
            && self
                .layout
                .as_ref()
                .is_some_and(|layout| layout.has_broken_rows)
    }

    /// All of it, in a place with this width.
    pub(super) fn height(&mut self, ui: &Ui, width: f32) -> f32 {
        let height = self.layout(ui, width).height.ceil();
        #[expect(clippy::cast_possible_truncation, reason = "only its size matters")]
        let height = height as f32;
        height
    }

    /// Draws what fits in `area`. `id` is another one for another text, which then begins at its start.
    pub(super) fn show(&mut self, ui: &mut Ui, area: Rect, id: Id, name: &str, tokens: &Tokens) {
        let whole = self.height(ui, area.width());
        let Some(layout) = self.layout.as_ref() else {
            return;
        };
        let mut place = ui.new_child(UiBuilder::new().max_rect(area).id_salt(id));
        let output = ScrollArea::vertical()
            .id_salt(id)
            .auto_shrink(false)
            // Otherwise a low area would go over what is below it.
            .min_scrolled_height(0.0)
            .show_viewport(&mut place, |ui, viewport| {
                ui.set_height(whole);
                let view = View {
                    text: self,
                    layout,
                    // The place where the whole text begins may be too far away for an exact number.
                    top: f64::from(viewport.top()),
                    bottom: f64::from(viewport.bottom()),
                    screen: Rect::from_min_size(
                        pos2(ui.max_rect().left(), ui.max_rect().top() + viewport.top()),
                        vec2(layout.width, viewport.height()),
                    ),
                };
                view.draw(ui, tokens);
            });
        if whole <= output.inner_rect.height() + 1.0 {
            // Without anything to scroll, the Tab key does not stop here.
            return;
        }
        let keys = id.with("keys");
        let moved = keyboard_scroll(ui, output.inner_rect, keys, name, tokens);
        if ui.memory(|memory| memory.has_focus(keys) && !memory.had_focus_last_frame(keys)) {
            ui.scroll_to_rect(area, None);
        }
        if moved != 0.0 {
            let mut state = output.state;
            let furthest = (whole - output.inner_rect.height()).max(0.0);
            state.offset.y = (state.offset.y + moved).clamp(0.0, furthest);
            state.store(ui.ctx(), output.id);
        }
    }

    fn layout(&mut self, ui: &Ui, width: f32) -> &Layout {
        let pixels_per_point = ui.ctx().pixels_per_point();
        #[expect(clippy::float_cmp, reason = "the same place gives the same number")]
        let is_the_same =
            |last: &Layout| last.width == width && last.pixels_per_point == pixels_per_point;
        let last = self.layout.take().filter(is_the_same);
        let layout = last.unwrap_or_else(|| self.placed(ui, width));
        self.layout.insert(layout)
    }

    fn placed(&self, ui: &Ui, width: f32) -> Layout {
        let font = TextStyle::Monospace.resolve(ui.style());
        let (letter, row_height) =
            ui.fonts_mut(|fonts| (fonts.glyph_width(&font, '0'), fonts.row_height(&font)));
        let width_of_the_text = width_of_the_text(ui, width);
        let columns = columns_in(width_of_the_text - 2.0 * MARGIN_OF_A_BOX, letter);
        let columns = columns.saturating_sub(match self.marks {
            Marks::None => 0,
            Marks::Bullets => COLUMNS_OF_A_BULLET,
            Marks::BrokenRows => 1,
        });

        let mut top = 0.0;
        let mut blocks = Vec::with_capacity(self.blocks.len());
        for block in &self.blocks {
            let placed = self.placed_block(ui, block, top, columns, width_of_the_text, &font);
            top = placed.bottom + f64::from(SPACE_AFTER_A_BLOCK);
            blocks.push(placed);
        }
        Layout {
            width,
            pixels_per_point: ui.ctx().pixels_per_point(),
            has_broken_rows: blocks
                .iter()
                .any(|block| block.rows.iter().any(|row| row.goes_on)),
            height: blocks.last().map_or(0.0, |block| block.bottom),
            font,
            row_height,
            letter,
            columns,
            blocks,
        }
    }

    fn placed_block(
        &self,
        ui: &Ui,
        block: &Block,
        top: f64,
        columns: usize,
        width: f32,
        font: &FontId,
    ) -> PlacedBlock {
        let title = block.title.as_ref().map_or(0.0, |(title, _)| {
            let font = self.font_of_the_titles.resolve(ui.style());
            let title = ui
                .painter()
                .layout(title.clone(), font, Color32::PLACEHOLDER, width);
            f64::from(title.size().y)
        });
        let Some(text) = &block.text else {
            return PlacedBlock {
                top,
                top_of_the_rows: top + title,
                bottom: top + title,
                rows: Vec::new(),
                kinds: Vec::new(),
            };
        };
        let (rows, row_height) = ui.fonts_mut(|fonts| {
            let letter = fonts.glyph_width(font, '0');
            let columns_of = |character: char| {
                if character.is_ascii() {
                    1
                } else {
                    // A picture is wider. What has no width still counts, or a row could be endless.
                    columns_taken_by(fonts.glyph_width(font, character), letter)
                }
            };
            (wrapped(text, columns, columns_of), fonts.row_height(font))
        });
        let space = if block.title.is_some() {
            SPACE_AFTER_A_TITLE
        } else {
            0.0
        };
        let top_of_the_rows = top + title + f64::from(space + MARGIN_OF_A_BOX);
        let height = height_of_rows(rows.len(), row_height);
        PlacedBlock {
            top,
            top_of_the_rows,
            bottom: top_of_the_rows + height + f64::from(MARGIN_OF_A_BOX),
            kinds: kinds_of_the_rows(&rows, &block.lines),
            rows,
        }
    }
}

/// A row that is the rest of a line has the kind of the line.
fn kinds_of_the_rows(rows: &[Row], lines: &[DiffLine]) -> Vec<DiffLine> {
    if lines.is_empty() {
        return Vec::new();
    }
    let mut lines = lines.iter().copied();
    let mut kind = lines.next();
    rows.iter()
        .map(|row| {
            let of_this_row = kind.unwrap_or(DiffLine::Context);
            if !row.goes_on {
                kind = lines.next();
            }
            of_this_row
        })
        .collect()
}

/// What is on the screen in this frame.
struct View<'a> {
    text: &'a LongText,
    layout: &'a Layout,
    /// From the start of the text.
    top: f64,
    bottom: f64,
    /// The same place, on the screen, with the width of the text and of the bar.
    screen: Rect,
}

impl View<'_> {
    fn draw(&self, ui: &Ui, tokens: &Tokens) {
        for (block, placed) in self.visible_blocks() {
            if let Some((title, tone)) = &block.title {
                let font = self.text.font_of_the_titles.resolve(ui.style());
                let width = width_of_the_text(ui, self.layout.width);
                let title = ui
                    .painter()
                    .layout(title.clone(), font, tone.color(tokens), width);
                let position = pos2(self.screen.left(), self.on_the_screen(placed.top));
                ui.painter().galley(position, title, tokens.ink);
            }
            if let Some(text) = &block.text {
                self.draw_text(ui, text, placed, tokens);
            }
        }
        // Painted words do not exist for an accessibility tool. Only the visible ones, as they are on the screen.
        let response = ui.interact(self.screen, ui.id().with("words"), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, self.words()));
    }

    fn draw_text(&self, ui: &Ui, text: &str, placed: &PlacedBlock, tokens: &Tokens) {
        let area = self.visible_box(ui, placed);
        let edge = Stroke::new(1.0, tokens.outside_edge);
        ui.painter()
            .rect(area, 0, tokens.outside, edge, StrokeKind::Inside);
        for index in self.visible_rows(placed) {
            let Some(row) = placed.rows.get(index) else {
                break;
            };
            let top = placed.top_of_the_rows + height_of_rows(index, self.layout.row_height);
            let place = pos2(area.left() + MARGIN_OF_A_BOX, self.on_the_screen(top));
            let (ink, fill) = placed
                .kinds
                .get(index)
                .map_or((tokens.ink, None), |kind| colors_of(*kind, tokens));
            if let Some(fill) = fill {
                self.draw_band(ui, area, place.y, fill);
            }
            let words = text.get(row.place.clone()).unwrap_or_default();
            self.write(ui, place, self.column_of_the_words(), words, ink);
            if let Some((column, mark)) = self.mark_of(placed, index) {
                self.write(ui, place, column, mark, tokens.ink_muted);
            }
        }
    }

    /// Around the text, and not farther than what is seen: a box of millions of points would not be exact.
    fn visible_box(&self, ui: &Ui, placed: &PlacedBlock) -> Rect {
        let margin = f64::from(MARGIN_OF_A_BOX);
        let on_the_screen =
            |place: f64| self.on_the_screen(place.clamp(self.top - margin, self.bottom + margin));
        let left = self.screen.left();
        Rect::from_x_y_ranges(
            left..=left + width_of_the_text(ui, self.layout.width),
            on_the_screen(placed.top_of_the_rows - margin)..=on_the_screen(placed.bottom),
        )
    }

    /// Behind one row, inside the edges of the box.
    fn draw_band(&self, ui: &Ui, area: Rect, top: f32, fill: Color32) {
        let band = Rect::from_x_y_ranges(
            area.left() + 1.0..=area.right() - 1.0,
            top..=top + self.layout.row_height,
        );
        ui.painter().rect_filled(band, 0, fill);
    }

    fn write(&self, ui: &Ui, row: Pos2, column: usize, words: &str, color: Color32) {
        let position = row + vec2(width_of_columns(column, self.layout.letter), 0.0);
        let font = self.layout.font.clone();
        ui.painter()
            .text(position, Align2::LEFT_TOP, words, font, color);
    }

    fn column_of_the_words(&self) -> usize {
        match self.text.marks {
            Marks::Bullets => COLUMNS_OF_A_BULLET,
            Marks::None | Marks::BrokenRows => 0,
        }
    }

    /// What the program writes in this row, and its column, which is one where the text from outside never is.
    fn mark_of(&self, placed: &PlacedBlock, index: usize) -> Option<(usize, &'static str)> {
        let goes_on = |index: usize| placed.rows.get(index).is_some_and(|row| row.goes_on);
        match self.text.marks {
            Marks::None => None,
            Marks::Bullets => {
                let is_rest_of_a_name = index.checked_sub(1).is_some_and(goes_on);
                (!is_rest_of_a_name).then_some((0, texts::BULLET))
            }
            Marks::BrokenRows => goes_on(index).then_some((self.layout.columns, texts::BROKEN_ROW)),
        }
    }

    fn visible_blocks(&self) -> impl Iterator<Item = (&Block, &PlacedBlock)> {
        let placed = &self.layout.blocks;
        let first = placed.partition_point(|block| block.bottom <= self.top);
        self.text.blocks[first..]
            .iter()
            .zip(&placed[first..])
            .take_while(|(_, placed)| placed.top < self.bottom)
    }

    fn visible_rows(&self, placed: &PlacedBlock) -> Range<usize> {
        let row_height = f64::from(self.layout.row_height);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "it is limited to the number of rows"
        )]
        let row_at = |place: f64| {
            let row = (place - placed.top_of_the_rows) / row_height;
            row.max(0.0) as usize
        };
        let end = (row_at(self.bottom) + 1).min(placed.rows.len());
        row_at(self.top).min(end)..end
    }

    fn on_the_screen(&self, place: f64) -> f32 {
        #[expect(clippy::cast_possible_truncation, reason = "what is drawn is near")]
        let from_the_top = (place - self.top) as f32;
        self.screen.top() + from_the_top
    }

    fn words(&self) -> String {
        let mut words = String::new();
        for (block, placed) in self.visible_blocks() {
            if let Some((title, _)) = &block.title {
                words.push_str(title);
                words.push('\n');
            }
            let Some(text) = &block.text else {
                continue;
            };
            for row in &placed.rows[self.visible_rows(placed)] {
                words.push_str(text.get(row.place.clone()).unwrap_or_default());
                if !row.goes_on {
                    words.push('\n');
                }
            }
        }
        words
    }
}

/// The scroll bar has its place also when there is none, so that nothing moves when it appears.
fn width_of_the_text(ui: &Ui, width: f32) -> f32 {
    let bar = ui.spacing().scroll.allocated_width();
    (width - bar - SPACE_BESIDE_THE_BAR).max(0.0)
}

/// The signs `+` and `-` are in the text of the line, so the color only repeats them.
fn colors_of(kind: DiffLine, tokens: &Tokens) -> (Color32, Option<Color32>) {
    match kind {
        DiffLine::Added => (tokens.ink, Some(tokens.added_line)),
        DiffLine::Removed => (tokens.ink, Some(tokens.removed_line)),
        DiffLine::File => (tokens.ink, Some(tokens.file_line)),
        DiffLine::Hunk => (tokens.ink_muted, None),
        DiffLine::Context => (tokens.ink, None),
    }
}

fn columns_in(width: f32, letter: f32) -> usize {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "it was limited to what a screen can have"
    )]
    let columns = (width / letter).floor().clamp(1.0, 10_000.0) as usize;
    columns
}

fn columns_taken_by(width: f32, letter: f32) -> usize {
    // The same letter of another font may be wider by the last digit.
    const ROUNDING: f32 = 0.01;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a character has few columns"
    )]
    let columns = (width / letter - ROUNDING).ceil().clamp(1.0, 100.0) as usize;
    columns
}

fn width_of_columns(columns: usize, letter: f32) -> f32 {
    #[expect(clippy::cast_precision_loss, reason = "a row has some tens of letters")]
    let columns = columns as f32;
    columns * letter
}

fn height_of_rows(count: usize, row_height: f32) -> f64 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "there are at most some millions"
    )]
    let count = count as f64;
    count * f64::from(row_height)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use bevy_egui::egui::{Event, Key, Modifiers, MouseWheelUnit, TouchPhase, pos2};

    use super::*;
    use crate::clean_text::LONGEST_EVIDENCE_BYTES;
    use crate::screen::drawn_screen::{Drawn, DrawnScreen};

    const AREA: Rect = Rect::from_min_max(pos2(20.0, 20.0), pos2(460.0, 320.0));

    struct Shown {
        screen: DrawnScreen,
        text: RefCell<Option<LongText>>,
        make: Box<dyn Fn(&Context) -> LongText>,
    }

    impl Shown {
        fn new(make: impl Fn(&Context) -> LongText + 'static) -> Self {
            Self {
                screen: DrawnScreen::new(),
                text: RefCell::new(None),
                make: Box::new(make),
            }
        }

        fn draw(&self, ui: &mut Ui, tokens: &Tokens) {
            let mut text = self.text.borrow_mut();
            let text = text.get_or_insert_with(|| (self.make)(ui.ctx()));
            text.show(ui, AREA, Id::new("long text"), "Texto", tokens);
        }

        fn frame(&self, events: Vec<Event>) -> Drawn {
            self.screen
                .frame(events, |ui, tokens| self.draw(ui, tokens))
        }

        fn press(&self, key: Key) -> Drawn {
            self.screen.press(key, |ui, tokens| self.draw(ui, tokens));
            self.frame(Vec::new())
        }
    }

    fn one_block(text: String) -> Shown {
        Shown::new(move |context| {
            LongText::new(vec![Block::text(context, &text)], Marks::BrokenRows)
        })
    }

    fn rows_on(drawn: &Drawn) -> Vec<&(String, Rect)> {
        let rows = drawn.texts.iter();
        rows.filter(|(text, area)| text != texts::BROKEN_ROW && area.is_positive())
            .collect()
    }

    /// The largest text that is kept, laid out in each frame, would stop the window.
    #[test]
    fn only_what_is_seen_is_laid_out() {
        let lines = LONGEST_EVIDENCE_BYTES / "+line 1234567\n".len();
        let text: Vec<String> = (0..lines).map(|line| format!("+line {line:07}")).collect();
        let shown = one_block(text.join("\n"));
        let drawn = shown.frame(Vec::new());
        assert!(drawn.place_of("+line 0000000").is_some());
        assert!((10..30).contains(&drawn.texts.len()));

        shown.press(Key::Tab);
        let drawn = shown.press(Key::End);
        assert!(drawn.place_of(&format!("+line {:07}", lines - 1)).is_some());
        assert!((10..30).contains(&drawn.texts.len()));
    }

    /// A minified file is one line. It never needs the other direction, and its end can be reached.
    #[test]
    fn one_enormous_line_is_broken_in_rows() {
        let shown = one_block(format!("{}THE END", "0123456789".repeat(200_000)));
        let drawn = shown.frame(Vec::new());
        assert!(drawn.texts.len() < 80, "{}", drawn.texts.len());
        for (row, area) in rows_on(&drawn) {
            assert!(row.len() < 80 && area.right() < AREA.right(), "{row}");
        }
        assert!(drawn.place_of(texts::BROKEN_ROW).is_some());
        shown.press(Key::Tab);
        let drawn = shown.press(Key::End);
        assert!(drawn.place_of("THE END").is_some());
    }

    /// Far from the start, a place in `f32` jumps by whole points, and the rows would be one over the other.
    #[test]
    fn the_rows_have_the_same_distance_also_after_two_million_lines() {
        let shown = one_block(format!("{}end", "\n".repeat(LONGEST_EVIDENCE_BYTES - 3)));
        shown.frame(Vec::new());
        shown.press(Key::Tab);
        shown.press(Key::End);
        shown
            .screen
            .press(Key::ArrowUp, |ui, tokens| shown.draw(ui, tokens));

        let text = shown.text.borrow();
        let layout = text.as_ref().unwrap().layout.as_ref().unwrap();
        let last = layout.blocks[0].rows.len();
        let top = layout.height - 200.0;
        let view = View {
            text: text.as_ref().unwrap(),
            layout,
            top,
            bottom: top + 300.0,
            screen: AREA,
        };
        let place = |row| {
            let top = layout.blocks[0].top_of_the_rows + height_of_rows(row, layout.row_height);
            view.on_the_screen(top)
        };
        for row in last - 8..last - 1 {
            let distance = place(row + 1) - place(row);
            assert!((distance - layout.row_height).abs() < 0.01, "{distance}");
        }
    }

    /// The words of the program are never in a box, and the ones from outside always are.
    #[test]
    fn a_title_is_outside_of_the_box() {
        let shown = Shown::new(|context| {
            let text = Block::text(context, "✔ Revisor 9: APROVADO");
            let blocks = vec![
                text.below("✖ Revisor 1: REPROVADO", Tone::Bad),
                Block::title("O revisor 2 não respondeu.", Tone::Common),
            ];
            LongText::new(blocks, Marks::None)
        });
        let drawn = shown.frame(Vec::new());
        let is_in_a_box = |words: &str| {
            let place = drawn.place_of(words).unwrap();
            drawn.boxes.iter().any(|area| area.contains_rect(place))
        };
        assert!(is_in_a_box("Revisor 9"));
        assert!(!is_in_a_box("Revisor 1"));
        assert!(!is_in_a_box("O revisor 2"));
        let (_, words) = drawn
            .nodes
            .iter()
            .find_map(|(name, id, _)| name.contains("Revisor 9").then_some((id, name)))
            .unwrap();
        assert!(words.contains("✖ Revisor 1: REPROVADO\n"));
    }

    /// Wide characters of any language stay in the box, whatever the zoom is.
    #[test]
    fn no_row_passes_the_box() {
        let text = "漢字 🚀🚀🚀 ação ❤ Привет, мир! e\u{301} W ".repeat(60);
        for zoom in [1.0, 1.25, 1.4] {
            let copy = text.clone();
            let shown = one_block(copy);
            shown.screen.zoom(zoom);
            shown.frame(Vec::new());
            let drawn = shown.frame(Vec::new());
            for (row, area) in rows_on(&drawn) {
                assert!(area.right() < AREA.right() - 5.0, "{zoom}: {row}");
            }
        }
    }

    /// A name that is broken in two rows is still one name.
    #[test]
    fn each_name_of_a_list_has_one_bullet() {
        let shown = Shown::new(|context| {
            let names = format!("{}.png\nb.png\n", "long name ".repeat(12));
            LongText::new(vec![Block::text(context, &names)], Marks::Bullets)
        });
        let drawn = shown.frame(Vec::new());
        let bullets = drawn.texts.iter().filter(|(text, _)| text == texts::BULLET);
        assert_eq!(bullets.count(), 2);
        assert!(rows_on(&drawn).len() > 4);
    }

    #[test]
    fn the_wheel_moves_it_and_a_text_that_fits_takes_no_focus() {
        let lines: Vec<String> = (0..100).map(|line| format!("line {line};")).collect();
        let shown = one_block(lines.join("\n"));
        shown.frame(vec![Event::PointerMoved(AREA.center())]);
        shown.frame(vec![Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, -400.0),
            phase: TouchPhase::Move,
            modifiers: Modifiers::NONE,
        }]);
        for _ in 0..60 {
            shown.frame(Vec::new());
        }
        assert!(shown.frame(Vec::new()).place_of("line 1;").is_none());

        let short = one_block("one line".to_owned());
        short.press(Key::Tab);
        assert_eq!(short.screen.place_of_the_focus(), None);
    }
}
