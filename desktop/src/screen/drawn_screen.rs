//! For the tests: draws a part of the screen without Bevy or a window, and tells where each thing is.

use bevy_egui::egui::accesskit::{Node, NodeId};
use bevy_egui::egui::{
    Color32, Context, Event, FullOutput, Key, Memory, Modifiers, Order, OutputCommand,
    PointerButton, Pos2, RawInput, Rect, Shape, Ui, Vec2, ViewportId,
};

use super::lettering;
use super::prepare;
use super::theme::{ActualTheme, Tokens, tokens};

/// The smallest window.
pub(super) const LEAST_WINDOW: Vec2 = Vec2::new(1024.0, 640.0);

pub(super) struct DrawnScreen {
    context: Context,
    pub(super) tokens: Tokens,
    /// Without the zoom.
    pub(super) window: Vec2,
    /// The one that the user chooses in Windows, such as 1.25.
    pub(super) scale: f32,
}

/// What one frame drew.
#[derive(Default)]
pub(super) struct Drawn {
    /// Each text, with the part of it that can be seen.
    pub(super) texts: Vec<(String, Rect)>,
    /// The texts of which some part cannot be seen, with that part.
    pub(super) cut_texts: Vec<(String, Rect)>,
    /// Each rectangle, such as a button or a panel.
    pub(super) boxes: Vec<Rect>,
    /// Each filled piece of them, from the back to the front.
    pub(super) fills: Vec<(Rect, Color32)>,
    /// Everything that an accessibility tool finds, by its name, or by its words when it is only text.
    pub(super) nodes: Vec<(String, NodeId, Node)>,
    /// Who has the focus of the keyboard.
    focus: Option<NodeId>,
    /// What this frame put in the clipboard.
    pub(super) copied: Vec<String>,
}

impl DrawnScreen {
    pub(super) fn new() -> Self {
        let context = Context::default();
        prepare(&context);
        context.enable_accesskit();
        context.set_theme(ActualTheme::Light.of_egui());
        Self {
            context,
            tokens: tokens(ActualTheme::Light, true),
            window: LEAST_WINDOW,
            scale: 1.0,
        }
    }

    /// As Ctrl and `+` do: it counts from the next frame.
    pub(super) fn zoom(&self, factor: f32) {
        self.context.set_zoom_factor(factor);
    }

    pub(super) fn zoom_factor(&self) -> f32 {
        self.context.zoom_factor()
    }

    pub(super) fn frame(
        &self,
        events: Vec<Event>,
        mut draw: impl FnMut(&mut Ui, &Tokens),
    ) -> Drawn {
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                self.window / self.context.zoom_factor(),
            )),
            events,
            ..RawInput::default()
        };
        let viewport = input.viewports.entry(ViewportId::ROOT).or_default();
        viewport.native_pixels_per_point = Some(self.scale);
        let output = self.context.run_ui(input, |ui| {
            // As the window does, before anything is drawn.
            lettering::dress(ui.ctx(), &self.tokens);
            ui.set_style(ui.ctx().global_style());
            draw(ui, &self.tokens);
        });
        let drawn = Drawn::of(&output);
        output.drop_without_applying_deltas();
        drawn
    }

    /// At once, and not only when something happens.
    pub(super) fn wants_another_frame(&self) -> bool {
        self.context.has_requested_repaint()
    }

    /// How many pictures are in the memory of the graphics card, or on the way to it.
    pub(super) fn pictures(&self) -> usize {
        self.context.tex_manager().read().num_allocated()
    }

    /// Two frames: the first one of a new area only measures it.
    pub(super) fn drawn(&self, mut draw: impl FnMut(&mut Ui, &Tokens)) -> Drawn {
        self.frame(Vec::new(), &mut draw);
        self.frame(Vec::new(), draw)
    }

    /// Who gets a click there.
    pub(super) fn layer_at(&self, position: Pos2) -> Option<Order> {
        Some(self.context.layer_id_at(position)?.order)
    }

    /// What the keyboard would use now.
    pub(super) fn place_of_the_focus(&self) -> Option<Rect> {
        let focused = self.context.memory(Memory::focused)?;
        Some(self.context.read_response(focused)?.rect)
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
    pub(super) fn of(output: &FullOutput) -> Self {
        let mut drawn = Self::default();
        for clipped in &output.shapes {
            drawn.add(&clipped.shape, clipped.clip_rect);
        }
        let commands = output.platform_output.commands.iter();
        drawn.copied = commands
            .filter_map(|command| match command {
                OutputCommand::CopyText(text) => Some(text.clone()),
                _ => None,
            })
            .collect();
        let update = output.platform_output.accesskit_update.iter();
        drawn.focus = update.clone().map(|update| update.focus).next();
        drawn.nodes = update
            .flat_map(|update| &update.nodes)
            .map(|(id, node)| {
                (
                    node.label().or(node.value()).unwrap_or_default().to_owned(),
                    *id,
                    node.clone(),
                )
            })
            .collect();
        drawn
    }

    fn add(&mut self, shape: &Shape, visible: Rect) {
        self.add_fills(shape);
        self.add_shape(shape, visible);
    }

    fn add_fills(&mut self, shape: &Shape) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| self.add_fills(shape)),
            Shape::Rect(rect) => self.fills.push((rect.rect, rect.fill)),
            _ => {}
        }
    }

    fn add_shape(&mut self, shape: &Shape, visible: Rect) {
        match shape {
            // A frame or a button of ours, which is made of several.
            Shape::Vec(shapes) if shapes.iter().all(|shape| matches!(shape, Shape::Rect(_))) => {
                let area = shapes
                    .iter()
                    .map(Shape::visual_bounding_rect)
                    .fold(Rect::NOTHING, Rect::union);
                let area = area.intersect(visible);
                // The cut corners of something of egui are over the same place.
                if !self.boxes.contains(&area) {
                    self.boxes.push(area);
                }
            }
            Shape::Vec(shapes) => {
                for shape in shapes {
                    self.add_shape(shape, visible);
                }
            }
            // Who paints its own words gives none to the button.
            Shape::Text(text) if text.galley.text().is_empty() => {}
            Shape::Text(text) => {
                let whole = text.visual_bounding_rect();
                let area = whole.intersect(visible);
                if !visible.expand(0.5).contains_rect(whole) {
                    self.cut_texts.push((text.galley.text().to_owned(), whole));
                }
                let cut = if text.galley.elided { "…" } else { "" };
                self.texts
                    .push((format!("{}{cut}", text.galley.text()), area));
            }
            Shape::Rect(rect) => self.boxes.push(rect.rect.intersect(visible)),
            _ => {}
        }
    }

    /// Of the control that the keyboard would use now.
    pub(super) fn name_of_the_focus(&self) -> Option<&str> {
        let focus = self.focus?;
        let mut nodes = self.nodes.iter();
        let (name, _, _) = nodes.find(|(_, id, _)| *id == focus)?;
        Some(name)
    }

    /// The control with this name.
    pub(super) fn node(&self, name: &str) -> Option<(NodeId, &Node)> {
        let found = self.nodes.iter().find(|(label, _, _)| label == name);
        found.map(|(_, id, node)| (*id, node))
    }

    /// The same, with what cannot be seen of it.
    pub(super) fn whole_place_of(&self, words: &str) -> Option<Rect> {
        let found = self.cut_texts.iter().find(|(text, _)| text.contains(words));
        found.map(|(_, area)| *area).or(self.place_of(words))
    }

    /// The color right behind the first text with these words.
    pub(super) fn color_behind(&self, words: &str) -> Option<Color32> {
        let place = self.place_of(words)?;
        let mut from_the_front = self.fills.iter().rev();
        from_the_front
            .find(|(area, color)| *color != Color32::TRANSPARENT && area.contains_rect(place))
            .map(|(_, color)| *color)
    }

    /// Where the first text with these words is.
    pub(super) fn place_of(&self, words: &str) -> Option<Rect> {
        self.texts
            .iter()
            .find(|(text, area)| text.contains(words) && area.is_positive())
            .map(|(_, area)| *area)
    }
}
