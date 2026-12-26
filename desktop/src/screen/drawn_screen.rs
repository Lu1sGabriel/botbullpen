//! For the tests: draws a part of the screen without Bevy or a window, and tells where each thing is.

use bevy_egui::egui::{
    Context, Event, FullOutput, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, Ui,
    Vec2,
};

use super::theme::{ActualTheme, Tokens, fonts, tokens};

/// The smallest window.
pub(super) const LEAST_WINDOW: Vec2 = Vec2::new(1024.0, 640.0);

pub(super) struct DrawnScreen {
    context: Context,
    pub(super) tokens: Tokens,
}

/// What one frame drew.
#[derive(Default)]
pub(super) struct Drawn {
    /// Each text, with the part of it that can be seen.
    pub(super) texts: Vec<(String, Rect)>,
    /// Each rectangle, such as a button or a panel.
    pub(super) boxes: Vec<Rect>,
}

impl DrawnScreen {
    pub(super) fn new() -> Self {
        let context = Context::default();
        context.set_fonts(fonts());
        let tokens = tokens(ActualTheme::Light, true);
        context.all_styles_mut(|style| *style = tokens.style());
        Self { context, tokens }
    }

    pub(super) fn frame(
        &self,
        events: Vec<Event>,
        mut draw: impl FnMut(&mut Ui, &Tokens),
    ) -> Drawn {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, LEAST_WINDOW)),
            events,
            ..RawInput::default()
        };
        let output = self.context.run_ui(input, |ui| draw(ui, &self.tokens));
        let drawn = Drawn::of(&output);
        output.drop_without_applying_deltas();
        drawn
    }

    /// Two frames: the first one of a new area only measures it.
    pub(super) fn drawn(&self, mut draw: impl FnMut(&mut Ui, &Tokens)) -> Drawn {
        self.frame(Vec::new(), &mut draw);
        self.frame(Vec::new(), draw)
    }

    pub(super) fn click(&self, position: Pos2, mut draw: impl FnMut(&mut Ui, &Tokens)) {
        let button = |pressed| Event::PointerButton {
            pos: position,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        for event in [Event::PointerMoved(position), button(true), button(false)] {
            self.frame(vec![event], &mut draw);
        }
    }

    pub(super) fn press(&self, key: Key, draw: impl FnMut(&mut Ui, &Tokens)) {
        let event = Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![event], draw);
    }
}

impl Drawn {
    fn of(output: &FullOutput) -> Self {
        let mut drawn = Self::default();
        for clipped in &output.shapes {
            drawn.add(&clipped.shape, clipped.clip_rect);
        }
        drawn
    }

    fn add(&mut self, shape: &Shape, visible: Rect) {
        match shape {
            Shape::Vec(shapes) => {
                for shape in shapes {
                    self.add(shape, visible);
                }
            }
            Shape::Text(text) => {
                let area = text.visual_bounding_rect().intersect(visible);
                self.texts.push((text.galley.text().to_owned(), area));
            }
            Shape::Rect(rect) => self.boxes.push(rect.rect.intersect(visible)),
            _ => {}
        }
    }

    /// Where the first text with these words is.
    pub(super) fn place_of(&self, words: &str) -> Option<Rect> {
        self.texts
            .iter()
            .find(|(text, area)| text.contains(words) && area.is_positive())
            .map(|(_, area)| *area)
    }
}
