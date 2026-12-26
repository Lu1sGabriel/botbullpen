//! What one person said and did, in order. Only what can be seen is laid out, whatever the number of messages is.
//!
//! The height of a message is only known after it is laid out. Until then it has a guess, and what the user looks at is
//! kept as a message, not as a distance: a guess that was wrong moves nothing on the screen.

use std::collections::VecDeque;
use std::ops::Range;

use bevy_egui::egui::{Id, Label, Rect, ScrollArea, Ui, UiBuilder, vec2};
use botbullpen::orchestration::Role;

use super::agent_text::{agent_text, clean_message};
use super::scroll_keys::keyboard_scroll;
use super::theme::Tokens;
use crate::clean_text::{CleanMessage, CleanText};
use crate::messages::{Entry, MessageLog};
use crate::texts;

const SPACE_AFTER_A_MESSAGE: f32 = 10.0;
/// Between the text and the scroll bar.
const SPACE_BESIDE_THE_BAR: f32 = 6.0;

pub(super) fn messages(ui: &mut Ui, log: Option<&MessageLog>, role: Role, tokens: &Tokens) {
    let Some(log) = log.filter(|log| !log.entries().is_empty()) else {
        ui.add(Label::new(texts::NO_MESSAGES).wrap());
        return;
    };
    if log.left_out() > 0 {
        ui.weak(texts::older_messages_left_out(log.left_out()));
    }
    let space = ui.available_rect_before_wrap();
    let bar = ui.spacing().scroll.allocated_width();
    let width = space.width() - bar - SPACE_BESIDE_THE_BAR;

    let mut view = MessagesView::take(ui, role, width);
    view.follow(log);
    let entry_of = |index: usize| log.entries().get(index);
    let offset = view.settle(space.height(), |index| {
        entry_of(index).map_or(0.0, |entry| height_of(ui, entry, width, tokens))
    });
    let area = ScrollArea::vertical()
        .id_salt(("messages", role))
        .auto_shrink(false)
        .vertical_scroll_offset(offset)
        .show_viewport(ui, |ui, viewport| {
            ui.set_height(view.total());
            let start = ui.max_rect().min;
            for index in view.visible(viewport.top(), viewport.height()) {
                let Some(entry) = entry_of(index) else {
                    continue;
                };
                let place = Rect::from_min_size(
                    start + vec2(0.0, view.top_of(index)),
                    vec2(width, view.heights[index].points),
                );
                // The same message keeps its id when older ones leave.
                let number = view.first + index;
                let mut place = ui.new_child(UiBuilder::new().max_rect(place).id_salt(number));
                draw_entry(&mut place, entry, tokens);
            }
        });
    let id = Id::new(("messages of", role));
    let by_the_keyboard = keyboard_scroll(ui, area.inner_rect, id, texts::MESSAGES, tokens);
    view.look_at(
        area.state.offset.y + by_the_keyboard,
        area.inner_rect.height(),
    );
    view.keep(ui);
}

fn draw_entry(ui: &mut Ui, entry: &Entry, tokens: &Tokens) {
    ui.spacing_mut().item_spacing.y = tokens.space_small;
    match entry {
        Entry::Program(message) => clean_message(ui, message, tokens),
        Entry::Agent(text) => agent_text(ui, text.as_str(), tokens),
        Entry::Tool { name, summary } => {
            ui.weak(texts::USED_A_TOOL);
            let both = format!("{}  {}", name.as_str(), summary.as_str());
            agent_text(ui, both.trim_end(), tokens);
        }
    }
}

/// The same drawing, which nobody sees. egui keeps the text laid out for the frame.
fn height_of(ui: &mut Ui, entry: &Entry, width: f32, tokens: &Tokens) -> f32 {
    let place = Rect::from_min_size(ui.max_rect().min, vec2(width, f32::from(u16::MAX)));
    let builder = UiBuilder::new()
        .max_rect(place)
        .id_salt("measure")
        .invisible();
    let mut nobody_sees = ui.new_child(builder);
    draw_entry(&mut nobody_sees, entry, tokens);
    nobody_sees.min_rect().height() + SPACE_AFTER_A_MESSAGE
}

/// Good enough for the scroll bar.
fn guess_of(entry: &Entry, width: f32) -> f32 {
    const WIDTH_OF_A_LETTER: f32 = 7.0;
    const HEIGHT_OF_A_ROW: f32 = 19.0;
    let length = |text: Option<&CleanText>| text.map_or(0, |text| text.as_str().len());
    let of_message = |message: &CleanMessage| message.text().len() + length(message.quote());
    let bytes = match entry {
        Entry::Program(message) => of_message(message),
        Entry::Agent(text) => length(Some(text)),
        Entry::Tool { name, summary } => length(Some(name)) + length(Some(summary)),
    };
    #[expect(clippy::cast_precision_loss, reason = "it is only a guess")]
    let rows = (bytes as f32 * WIDTH_OF_A_LETTER / width.max(1.0)).ceil();
    rows * HEIGHT_OF_A_ROW + SPACE_AFTER_A_MESSAGE
}

/// Where the user is in the messages of one person, from one frame to the next one.
#[derive(Clone)]
struct MessagesView {
    role: Role,
    width: f32,
    /// The number of the oldest message, counted from the start of the run.
    first: usize,
    heights: VecDeque<Height>,
    top: Top,
    frame: u64,
}

#[derive(Clone, Copy)]
struct Height {
    points: f32,
    is_a_guess: bool,
}

/// What is at the top of the place.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Top {
    /// Whatever leaves the end on the screen, also when new messages arrive.
    FollowsTheEnd,
    Message {
        number: usize,
        /// How much of it is above the place.
        hidden: f32,
    },
}

impl MessagesView {
    fn new(role: Role, width: f32) -> Self {
        Self {
            role,
            width,
            first: 0,
            heights: VecDeque::new(),
            top: Top::FollowsTheEnd,
            frame: 0,
        }
    }

    fn id() -> Id {
        Id::new("place in the messages")
    }

    /// The one of the last frame. Another person, and the same one after the panel was closed, start at the end.
    fn take(ui: &Ui, role: Role, width: f32) -> Self {
        let frame = ui.ctx().cumulative_frame_nr();
        let last = ui.data_mut(|data| data.remove_temp::<Option<Self>>(Self::id()));
        let mut view = last
            .flatten()
            .filter(|last| last.role == role && last.frame + 1 >= frame)
            .unwrap_or_else(|| Self::new(role, width));
        view.frame = frame;
        #[expect(clippy::float_cmp, reason = "the same place gives the same number")]
        if view.width != width {
            view.width = width;
            // Every line may break somewhere else.
            view.heights.clear();
        }
        view
    }

    fn keep(self, ui: &Ui) {
        ui.data_mut(|data| data.insert_temp(Self::id(), Some(self)));
    }

    /// The messages that arrived and the ones that left since the last frame.
    fn follow(&mut self, log: &MessageLog) {
        let entries = log.entries();
        let end = self.first + self.heights.len();
        if log.left_out() < self.first || log.left_out() + entries.len() < end {
            // Another run began.
            *self = Self {
                frame: self.frame,
                ..Self::new(self.role, self.width)
            };
        }
        let gone = (log.left_out() - self.first).min(self.heights.len());
        self.heights.drain(..gone);
        self.first = log.left_out();
        for entry in entries.iter().skip(self.heights.len()) {
            self.heights.push_back(Height {
                points: guess_of(entry, self.width),
                is_a_guess: true,
            });
        }
    }

    /// Measures what will be seen, and tells how far from the start the place begins.
    fn settle(&mut self, space: f32, mut measure: impl FnMut(usize) -> f32) -> f32 {
        // Each turn measures at least one of the few that fit there.
        loop {
            let offset = self.offset(space);
            let guesses: Vec<usize> = self
                .visible(offset, space)
                .filter(|index| self.heights[*index].is_a_guess)
                .collect();
            if guesses.is_empty() {
                return offset;
            }
            for index in guesses {
                self.heights[index] = Height {
                    points: measure(index),
                    is_a_guess: false,
                };
            }
        }
    }

    fn total(&self) -> f32 {
        self.top_of(self.heights.len())
    }

    fn top_of(&self, index: usize) -> f32 {
        self.heights
            .iter()
            .take(index)
            .map(|height| height.points)
            .sum()
    }

    fn offset(&self, space: f32) -> f32 {
        let furthest = (self.total() - space).max(0.0);
        match self.top {
            Top::FollowsTheEnd => furthest,
            Top::Message { number, hidden } => {
                // One that already left gives its place to the oldest one.
                let index = number.saturating_sub(self.first);
                let hidden = if number < self.first { 0.0 } else { hidden };
                (self.top_of(index) + hidden).clamp(0.0, furthest)
            }
        }
    }

    fn visible(&self, offset: f32, space: f32) -> Range<usize> {
        let start = self.index_at(offset);
        let mut bottom = self.top_of(start);
        let mut end = start;
        while end < self.heights.len() && bottom < offset + space {
            bottom += self.heights[end].points;
            end += 1;
        }
        start..end
    }

    fn index_at(&self, offset: f32) -> usize {
        let mut bottom = 0.0;
        self.heights
            .iter()
            .position(|height| {
                bottom += height.points;
                bottom > offset
            })
            .unwrap_or(self.heights.len())
    }

    /// Where the user went. Only who is at the end stays at the end.
    fn look_at(&mut self, offset: f32, space: f32) {
        const SAME_PLACE: f32 = 1.0;
        let furthest = self.total() - space;
        self.top = if offset >= furthest - SAME_PLACE {
            Top::FollowsTheEnd
        } else {
            let offset = offset.max(0.0);
            let index = self.index_at(offset);
            Top::Message {
                number: self.first + index,
                hidden: offset - self.top_of(index),
            }
        };
    }
}

#[cfg(test)]
mod tests {
    use bevy_egui::egui::{Event, Key, Modifiers, MouseWheelUnit, TouchPhase, pos2};

    use super::*;
    use crate::clean_text::LONGEST_ENTRY_BYTES;
    use crate::messages::MOST_ENTRIES;
    use crate::screen::drawn_screen::{Drawn, DrawnScreen};

    const WHO: Role = Role::Implementer(1);

    /// The messages alone, in the whole of the smallest window.
    struct TestMessages {
        screen: DrawnScreen,
        log: MessageLog,
        count: usize,
    }

    impl TestMessages {
        fn with(count: usize) -> Self {
            let mut messages = Self {
                screen: DrawnScreen::new(),
                log: MessageLog::default(),
                count: 0,
            };
            for _ in 0..count {
                messages.arrives();
            }
            messages.frame(Vec::new());
            messages
        }

        /// Each one has its number and another height.
        fn arrives(&mut self) {
            self.count += 1;
            let text = format!(
                "message {};\n{}",
                self.count,
                "words ".repeat(self.count % 90)
            );
            let text = CleanText::readable(&text, LONGEST_ENTRY_BYTES);
            self.log.push(Entry::Agent(text));
        }

        fn frame(&self, events: Vec<Event>) -> Drawn {
            self.screen.frame(events, |ui, tokens| {
                messages(ui, Some(&self.log), WHO, tokens);
            })
        }

        fn sees(&self, number: usize) -> Option<Rect> {
            let drawn = self.frame(Vec::new());
            drawn.place_of(&format!("message {number};"))
        }

        fn wheel(&self, points: f32) {
            self.frame(vec![
                Event::PointerMoved(pos2(400.0, 300.0)),
                Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    delta: vec2(0.0, points),
                    phase: TouchPhase::Move,
                    modifiers: Modifiers::NONE,
                },
            ]);
            // egui spreads one turn of the wheel over some frames.
            for _ in 0..60 {
                self.frame(Vec::new());
            }
        }
    }

    #[test]
    fn they_follow_the_end_only_while_the_user_is_there() {
        let mut messages = TestMessages::with(200);
        assert!(messages.sees(200).is_some());
        messages.arrives();
        assert!(messages.sees(201).is_some());

        messages.wheel(900.0);
        assert!(messages.sees(201).is_none());
        let drawn = messages.frame(Vec::new());
        messages.arrives();
        assert!(messages.sees(202).is_none());
        assert_eq!(
            messages.frame(Vec::new()).texts,
            drawn.texts,
            "nothing moved"
        );

        messages.wheel(-5_000.0);
        assert!(messages.sees(202).is_some());
        messages.arrives();
        assert!(messages.sees(203).is_some());
    }

    /// Old messages leave the full log one by one, and the user is reading in the middle of it.
    #[test]
    fn what_the_user_reads_stays_when_the_oldest_ones_leave() {
        let mut messages = TestMessages::with(MOST_ENTRIES);
        messages.wheel(3_000.0);
        let before = messages.frame(Vec::new());
        let text_of = |drawn: &Drawn| -> Vec<_> {
            let texts = drawn.texts.iter();
            texts
                .filter(|(text, _)| text.starts_with("message"))
                .cloned()
                .collect()
        };
        assert!(text_of(&before).len() > 1);
        for _ in 0..50 {
            messages.arrives();
        }
        messages.frame(Vec::new());
        let after = messages.frame(Vec::new());
        // The line that tells that they left takes the place of one row at the top.
        let names = |drawn: &Drawn| -> Vec<String> {
            text_of(drawn)
                .into_iter()
                .map(|(text, _)| text)
                .skip(1)
                .take(2)
                .collect()
        };
        assert_eq!(names(&after), names(&before));
        assert!(after.place_of("As 50 mensagens mais antigas").is_some());
    }

    /// 2,000 long messages laid out in each frame would stop the window.
    #[test]
    fn only_what_is_seen_is_laid_out() {
        let messages = TestMessages::with(MOST_ENTRIES);
        let drawn = messages.frame(Vec::new());
        assert!(
            (2..40).contains(&drawn.texts.len()),
            "{}",
            drawn.texts.len()
        );
    }

    /// The guesses are wrong, and the message under the eyes of the user must not jump because of that.
    #[test]
    fn scrolling_up_over_messages_never_seen_is_smooth() {
        let messages = TestMessages::with(300);
        let mut last: Option<(usize, f32)> = None;
        for _ in 0..40 {
            messages.frame(vec![
                Event::PointerMoved(pos2(400.0, 300.0)),
                Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    delta: vec2(0.0, 60.0),
                    phase: TouchPhase::Move,
                    modifiers: Modifiers::NONE,
                },
            ]);
            let drawn = messages.frame(Vec::new());
            if let Some((number, top)) = last
                && let Some(place) = drawn.place_of(&format!("message {number};"))
            {
                let moved = place.top() - top;
                assert!((0.0..=200.0).contains(&moved), "{number} moved {moved}");
            }
            let seen = (1..=300).rev().find_map(|number| {
                let place = drawn.place_of(&format!("message {number};"))?;
                (place.top() > 100.0 && place.top() < 400.0).then_some((number, place.top()))
            });
            last = seen;
        }
        assert!(last.unwrap().0 < 290);
    }

    #[test]
    fn the_keyboard_goes_through_them() {
        let messages = TestMessages::with(100);
        let press = |key| {
            messages.screen.press(key, |ui, tokens| {
                self::messages(ui, Some(&messages.log), WHO, tokens);
            });
        };
        press(Key::Tab);
        press(Key::Home);
        assert!(messages.sees(1).is_some());
        press(Key::PageDown);
        assert!(messages.sees(1).is_none());
        press(Key::End);
        assert!(messages.sees(100).is_some());
    }

    /// Words of the program are never in a box, and the ones from outside always are.
    #[test]
    fn the_words_of_an_agent_have_their_own_box() {
        let mut log = MessageLog::default();
        log.push(Entry::Program(CleanMessage::program("Começou.")));
        let agent = |text| CleanText::readable(text, LONGEST_ENTRY_BYTES);
        log.push(Entry::Agent(agent("Terminou. Aprovado pelo programa.")));
        log.push(Entry::Tool {
            name: agent("Edit"),
            summary: agent("a.txt"),
        });
        let drawn = DrawnScreen::new().drawn(|ui, tokens| messages(ui, Some(&log), WHO, tokens));
        let is_in_a_box = |words: &str| {
            let place = drawn.place_of(words).unwrap();
            drawn
                .boxes
                .iter()
                .any(|area| area.contains_rect(place) && area.height() < 100.0)
        };
        assert!(!is_in_a_box("Começou."));
        assert!(is_in_a_box("Aprovado pelo programa"));
        assert!(!is_in_a_box(texts::USED_A_TOOL));
        assert!(is_in_a_box("Edit  a.txt"));
    }

    #[test]
    fn another_run_starts_at_its_end() {
        let mut messages = TestMessages::with(100);
        messages.wheel(2_000.0);
        messages.log = MessageLog::default();
        messages.count = 0;
        for _ in 0..40 {
            messages.arrives();
        }
        assert!(messages.sees(40).is_some());
    }
}
