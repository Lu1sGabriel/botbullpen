//! The look of the window: every color, space, radius and duration is chosen here, once for each theme.
//!
//! The office is seen from above. The desks have the green linoleum and the oak edge of old office
//! furniture, and are the same in both themes: only the room around them gets darker.

use std::time::Duration;

use bevy::prelude::Resource;
use bevy_egui::egui::style::{
    ScrollAnimation, ScrollStyle, Selection, TextCursorStyle, WidgetVisuals, Widgets,
};
use bevy_egui::egui::{
    Button, Color32, CornerRadius, FontDefinitions, FontFamily, FontId, Margin, Response, RichText,
    Shadow, Stroke, Style, TextStyle, Ui, Visuals, vec2,
};

/// The theme on the screen, after what the user chose and what the system says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActualTheme {
    Light,
    Dark,
}

/// The values of one theme.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct Tokens {
    pub theme: ActualTheme,

    /// The room, behind everything.
    pub floor: Color32,
    /// Holds the desks of the same kind together.
    pub rug: Color32,
    /// The bars and the dialogs.
    pub panel: Color32,
    pub button: Color32,
    pub button_hovered: Color32,
    /// Where the user writes.
    pub field: Color32,
    pub field_edge: Color32,

    pub ink: Color32,
    pub ink_muted: Color32,

    /// The action that a bar or a dialog is about.
    pub primary: ButtonColors,
    /// An action that interrupts the agents.
    pub danger: ButtonColors,
    /// Something waits for the user.
    pub attention: Color32,
    pub on_attention: Color32,
    pub focus: Color32,
    /// Behind what is selected, whose text has the color of the focus.
    pub selected: Color32,

    /// Behind words from outside of the program, so that they never look like its own.
    pub outside: Color32,
    pub outside_edge: Color32,

    pub desk: DeskColors,

    pub space_small: f32,
    pub space: f32,
    pub space_large: f32,
    pub radius_small: u8,
    pub radius: u8,
    pub focus_width: f32,

    /// Zero when the user asked for less movement.
    pub transition: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonColors {
    pub fill: Color32,
    pub hovered: Color32,
    pub ink: Color32,
}

impl ButtonColors {
    pub fn button(self, ui: &mut Ui, text: &str) -> Response {
        ui.scope(|ui| {
            let widgets = &mut ui.visuals_mut().widgets;
            widgets.inactive.weak_bg_fill = self.fill;
            widgets.inactive.bg_stroke = Stroke::NONE;
            widgets.hovered.weak_bg_fill = self.hovered;
            widgets.hovered.bg_stroke = Stroke::NONE;
            widgets.active.weak_bg_fill = self.hovered;
            ui.add(Button::new(RichText::new(text).color(self.ink)))
        })
        .inner
    }
}

/// The desk and what is on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeskColors {
    pub top: Color32,
    pub edge: Color32,
    pub chair: Color32,
    pub chair_back: Color32,
    pub object: Color32,
    pub screen_off: Color32,

    pub ink: Color32,
    pub ink_muted: Color32,
    pub working: Color32,
    pub finished: Color32,
    pub failed: Color32,
    pub stopped: Color32,
    pub limit_reached: Color32,
}

/// Within the 200 to 400 ms of the design.
const TRANSITION: Duration = Duration::from_millis(240);

pub const TEXT_SIZE: f32 = 15.0;
pub const SMALL_TEXT_SIZE: f32 = 13.5;
pub const TITLE_SIZE: f32 = 20.0;

#[must_use]
pub fn tokens(theme: ActualTheme, reduce_motion: bool) -> Tokens {
    let transition = if reduce_motion {
        Duration::ZERO
    } else {
        TRANSITION
    };
    match theme {
        ActualTheme::Light => light(transition),
        ActualTheme::Dark => dark(transition),
    }
}

fn light(transition: Duration) -> Tokens {
    Tokens {
        theme: ActualTheme::Light,
        floor: color(0xDC_E2_DD),
        rug: color(0xC9_D4_CC),
        panel: color(0xF5_F7_F4),
        button: color(0xE3_E9_E4),
        button_hovered: color(0xD3_DC_D5),
        field: color(0xFF_FF_FF),
        field_edge: color(0x65_75_6D),
        ink: color(0x17_23_1E),
        ink_muted: color(0x47_56_50),
        primary: ButtonColors {
            fill: color(0x1F_6B_52),
            hovered: color(0x18_56_3F),
            ink: color(0xFF_FF_FF),
        },
        danger: ButtonColors {
            fill: color(0xA8_32_2D),
            hovered: color(0x8C_26_22),
            ink: color(0xFF_FF_FF),
        },
        focus: color(0x1D_5F_D0),
        selected: color(0xDC_E7_FA),
        outside: color(0xE9_ED_F4),
        outside_edge: color(0x5B_6F_92),
        desk: desk(color(0x2F_51_45), color(0xB9_84_4A)),
        ..dark(transition)
    }
}

fn dark(transition: Duration) -> Tokens {
    Tokens {
        theme: ActualTheme::Dark,
        floor: color(0x18_21_1D),
        rug: color(0x22_2E_28),
        panel: color(0x28_33_2D),
        button: color(0x36_44_3C),
        button_hovered: color(0x3F_4E_46),
        field: color(0x1A_23_1F),
        field_edge: color(0x83_96_8C),
        ink: color(0xE9_EF_EA),
        ink_muted: color(0xB3_C1_B8),
        primary: ButtonColors {
            fill: color(0x7C_CB_A8),
            hovered: color(0x97_DB_BC),
            ink: color(0x0E_24_1A),
        },
        danger: ButtonColors {
            fill: color(0xF0_92_8A),
            hovered: color(0xF7_AD_A6),
            ink: color(0x3A_0B_08),
        },
        attention: color(0xFF_C1_45),
        on_attention: color(0x2B_1D_00),
        focus: color(0x8A_B8_FF),
        selected: color(0x2A_3D_5A),
        outside: color(0x2A_33_42),
        outside_edge: color(0x8F_A6_CC),
        desk: desk(color(0x35_59_4C), color(0xB8_8A_54)),
        space_small: 4.0,
        space: 8.0,
        space_large: 16.0,
        radius_small: 4,
        radius: 8,
        focus_width: 3.0,
        transition,
    }
}

fn desk(top: Color32, edge: Color32) -> DeskColors {
    DeskColors {
        top,
        edge,
        chair: color(0x1B_2A_24),
        chair_back: color(0x7E_92_87),
        object: color(0xDD_E3_DA),
        screen_off: color(0x12_1C_18),
        ink: color(0xF2_F6_F1),
        ink_muted: color(0xC6_D5_CC),
        working: color(0xA8_D8_FF),
        finished: color(0xAE_E7_A8),
        failed: color(0xFF_BD_B2),
        stopped: color(0xD9_DD_D6),
        limit_reached: color(0xFF_D9_95),
    }
}

/// `0xRR_GG_BB`.
const fn color(code: u32) -> Color32 {
    let [_, red, green, blue] = code.to_be_bytes();
    Color32::from_rgb(red, green, blue)
}

/// The fonts of egui. The common one also gets the characters of the other, such as arrows, tables and Cyrillic,
/// which the agents write and it does not have.
#[must_use]
pub fn fonts() -> FontDefinitions {
    const WIDE_COVERAGE: &str = "Hack";
    let mut fonts = FontDefinitions::default();
    if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
        family.push(WIDE_COVERAGE.to_owned());
    }
    fonts
}

impl Tokens {
    /// How egui draws every widget that says nothing else.
    #[must_use]
    pub fn style(&self) -> Style {
        let font = |size| FontId::new(size, FontFamily::Proportional);
        let mut style = Style {
            text_styles: [
                (TextStyle::Small, font(SMALL_TEXT_SIZE)),
                (TextStyle::Body, font(TEXT_SIZE)),
                (TextStyle::Button, font(TEXT_SIZE)),
                (TextStyle::Heading, font(TITLE_SIZE)),
                (
                    TextStyle::Monospace,
                    FontId::new(SMALL_TEXT_SIZE, FontFamily::Monospace),
                ),
            ]
            .into(),
            animation_time: self.transition.as_secs_f32(),
            scroll_animation: if self.transition.is_zero() {
                ScrollAnimation::none()
            } else {
                ScrollAnimation::duration(self.transition.as_secs_f32())
            },
            visuals: self.visuals(),
            ..Style::default()
        };
        style.spacing.item_spacing = vec2(self.space, self.space);
        style.spacing.button_padding = vec2(12.0, 7.0);
        style.spacing.interact_size = vec2(32.0, 32.0);
        style.spacing.window_margin = Margin::same(20);
        style.spacing.menu_margin = Margin::same(6);
        style.spacing.tooltip_width = 360.0;
        style.spacing.scroll = ScrollStyle::solid();
        style
    }

    fn visuals(&self) -> Visuals {
        let base = match self.theme {
            ActualTheme::Light => Visuals::light(),
            ActualTheme::Dark => Visuals::dark(),
        };
        let edge = Stroke::new(1.0, self.field_edge);
        let widget = |fill, edge| WidgetVisuals {
            bg_fill: fill,
            weak_bg_fill: fill,
            bg_stroke: edge,
            corner_radius: CornerRadius::same(self.radius),
            fg_stroke: Stroke::new(1.0, self.ink),
            expansion: 0.0,
        };
        let shadow = Shadow {
            offset: [0, 6],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(70),
        };
        Visuals {
            override_text_color: None,
            weak_text_color: Some(self.ink_muted),
            widgets: Widgets {
                noninteractive: widget(self.panel, Stroke::new(1.0, self.button_hovered)),
                inactive: widget(self.button, edge),
                hovered: widget(self.button_hovered, edge),
                // Also what has the focus of the keyboard.
                active: widget(
                    self.button_hovered,
                    Stroke::new(self.focus_width, self.focus),
                ),
                open: widget(self.button_hovered, edge),
            },
            selection: Selection {
                bg_fill: self.selected,
                // The text of what is selected, and also the ring of a field with the focus.
                stroke: Stroke::new(self.focus_width, self.focus),
            },
            hyperlink_color: self.focus,
            faint_bg_color: self.button,
            extreme_bg_color: self.field,
            text_edit_bg_color: Some(self.field),
            code_bg_color: self.outside,
            warn_fg_color: self.ink,
            error_fg_color: self.ink,
            window_corner_radius: CornerRadius::same(self.radius),
            window_shadow: shadow,
            window_fill: self.panel,
            window_stroke: edge,
            menu_corner_radius: CornerRadius::same(self.radius),
            panel_fill: self.panel,
            popup_shadow: shadow,
            text_cursor: TextCursorStyle {
                stroke: Stroke::new(2.0, self.ink),
                // While it blinks, `bevy_egui` keeps drawing the window, and the request field has the
                // focus most of the time.
                blink: false,
                ..TextCursorStyle::default()
            },
            ..base
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THEMES: [ActualTheme; 2] = [ActualTheme::Light, ActualTheme::Dark];

    /// The relative luminance of WCAG 2.
    fn luminance(color: Color32) -> f64 {
        let linear = |channel: u8| {
            let value = f64::from(channel) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
    }

    fn contrast(one: Color32, other: Color32) -> f64 {
        let (one, other) = (luminance(one), luminance(other));
        (one.max(other) + 0.05) / (one.min(other) + 0.05)
    }

    fn assert_contrast(least: f64, theme: ActualTheme, pairs: &[(&str, Color32, Color32)]) {
        for (name, front, back) in pairs {
            let found = contrast(*front, *back);
            assert!(found >= least, "{theme:?}, {name}: {found:.2}");
        }
    }

    #[test]
    fn the_contrast_is_the_one_of_wcag() {
        assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.001);
        assert!((contrast(color(0x76_76_76), Color32::WHITE) - 4.54).abs() < 0.01);
    }

    #[test]
    fn every_text_can_be_read_on_its_background() {
        for theme in THEMES {
            let tokens = tokens(theme, false);
            let desk = tokens.desk;
            let selection = tokens.style().visuals.selection;
            assert!(
                selection.bg_fill.is_opaque(),
                "the contrast would depend on what is behind it"
            );
            let mut pairs = vec![
                ("selected", selection.stroke.color, selection.bg_fill),
                ("primary", tokens.primary.ink, tokens.primary.fill),
                (
                    "primary hovered",
                    tokens.primary.ink,
                    tokens.primary.hovered,
                ),
                ("danger", tokens.danger.ink, tokens.danger.fill),
                ("danger hovered", tokens.danger.ink, tokens.danger.hovered),
                ("attention", tokens.on_attention, tokens.attention),
                ("desk", desk.ink, desk.top),
                ("desk muted", desk.ink_muted, desk.top),
                ("working", desk.working, desk.top),
                ("finished", desk.finished, desk.top),
                ("failed", desk.failed, desk.top),
                ("stopped", desk.stopped, desk.top),
                ("limit reached", desk.limit_reached, desk.top),
            ];
            for (name, back) in [
                ("floor", tokens.floor),
                ("rug", tokens.rug),
                ("panel", tokens.panel),
                ("button", tokens.button),
                ("button hovered", tokens.button_hovered),
                ("field", tokens.field),
                ("outside", tokens.outside),
            ] {
                pairs.push((name, tokens.ink, back));
                pairs.push((name, tokens.ink_muted, back));
            }
            assert_contrast(4.5, theme, &pairs);
        }
    }

    /// WCAG 1.4.11: what tells where a control is, or that it has the focus.
    #[test]
    fn every_edge_that_matters_can_be_seen() {
        for theme in THEMES {
            let tokens = tokens(theme, false);
            let field_ring = tokens.style().visuals.selection.stroke.color;
            assert_contrast(
                3.0,
                theme,
                &[
                    ("ring of the field on a bar", field_ring, tokens.panel),
                    ("ring of the field", field_ring, tokens.field),
                    ("focus on a bar", tokens.focus, tokens.panel),
                    ("focus around a desk", tokens.focus, tokens.rug),
                    ("focus around a field", tokens.focus, tokens.field),
                    ("field on a bar", tokens.field_edge, tokens.panel),
                    ("field", tokens.field_edge, tokens.field),
                    ("button on a rug", tokens.field_edge, tokens.rug),
                ],
            );
            // The desk is seen by its edge, or by its top where the edge is close to the rug.
            let desk = tokens.desk;
            assert!(
                contrast(desk.edge, tokens.rug).max(contrast(desk.top, tokens.rug)) >= 3.0,
                "{theme:?}"
            );
        }
    }

    #[test]
    fn less_movement_makes_every_duration_zero() {
        for theme in THEMES {
            let still = tokens(theme, true);
            assert_eq!(still.transition, Duration::ZERO);
            let style = still.style();
            assert!(style.animation_time.abs() < f32::EPSILON);
            assert_eq!(style.scroll_animation, ScrollAnimation::none());

            let moving = tokens(theme, false);
            assert!((200..=400).contains(&moving.transition.as_millis()));
            assert!(
                (moving.style().animation_time - moving.transition.as_secs_f32()).abs() < 0.001
            );
        }
    }

    /// A blinking cursor would keep the window drawing while the request has the focus.
    #[test]
    fn the_text_cursor_does_not_blink() {
        for theme in THEMES {
            assert!(!tokens(theme, false).style().visuals.text_cursor.blink);
        }
    }
}
