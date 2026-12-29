//! The look of the window: every color, space, radius and duration is chosen here, once for each theme.
//!
//! The office itself is not here: its colors are the ones of the art, and its light is the one of the hour.

use std::time::Duration;

use bevy::prelude::Resource;
use bevy_egui::egui;
use bevy_egui::egui::style::{
    ScrollAnimation, ScrollStyle, Selection, TextCursorStyle, WidgetVisuals, Widgets,
};
use bevy_egui::egui::{
    Color32, CornerRadius, FontFamily, FontId, Margin, Shadow, Stroke, Style, TextStyle, Visuals,
    vec2,
};

/// The theme on the screen, after what the user chose and what the system says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActualTheme {
    Light,
    Dark,
}

impl ActualTheme {
    pub(super) fn of_egui(self) -> egui::Theme {
        match self {
            Self::Light => egui::Theme::Light,
            Self::Dark => egui::Theme::Dark,
        }
    }
}

/// The values of one theme.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct Tokens {
    pub theme: ActualTheme,

    /// The bars and the dialogs.
    pub panel: Color32,
    /// The two lines around them: a dark one, and one of the material.
    pub outline: Color32,
    pub edge: Color32,
    /// Any button that is not one of the two below.
    pub common: ButtonColors,
    /// Of what cannot be used now, on a bar. It is quiet, but the mode and the names still have to be read.
    pub ink_disabled: Color32,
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

    /// How a run or a review ended, on a bar or a panel. An icon and the words tell the same.
    pub good: Color32,
    pub bad: Color32,
    /// Behind a line of a diff, which has the color of any other text.
    pub added_line: Color32,
    pub removed_line: Color32,
    pub file_line: Color32,

    pub plate: PlateColors,

    pub space_small: f32,
    pub space: f32,
    pub space_large: f32,
    pub focus_width: f32,

    /// Zero when the user asked for less movement.
    pub transition: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonColors {
    pub fill: Color32,
    pub hovered: Color32,
    /// With the finger on it, or the one that is chosen among others.
    pub down: Color32,
    pub ink: Color32,
}

/// The signs with the name of each person. They are of dark wood in both themes, because what is behind them is the sky,
/// which follows the hour and not the theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlateColors {
    pub fill: Color32,
    pub edge: Color32,
    /// Around the frame, so that the sign is seen in front of any sky.
    pub outline: Color32,
    pub focus: Color32,

    pub ink: Color32,
    pub ink_muted: Color32,
    pub working: Color32,
    pub finished: Color32,
    pub failed: Color32,
    pub stopped: Color32,
    pub limit_reached: Color32,
}

/// The office scrolls by itself to somebody. Within the 200 to 400 ms of the design.
const TRANSITION: Duration = Duration::from_millis(240);
/// A menu falls to its place. egui also gives this time to everything that appears over the window, such as a hint of the
/// mouse.
pub const SOMETHING_APPEARS: Duration = Duration::from_millis(120);

/// The panel beside the office comes or goes.
pub const PANEL_SLIDES: Duration = Duration::from_millis(180);
/// The panel takes the place of the office, or gives it back.
pub const PANEL_GROWS: Duration = Duration::from_millis(200);
/// What is below the tabs of a panel, when another one is chosen.
pub const CONTENT_ARRIVES: Duration = Duration::from_millis(140);
/// A dialog rises to its place.
pub const DIALOG_RISES: Duration = Duration::from_millis(160);
/// The short words about what the user did rise to their place.
pub const TOAST_RISES: Duration = Duration::from_millis(180);
/// They only fade.
pub const TOAST_LEAVES: Duration = Duration::from_millis(120);
/// The strip of a notice comes out of the bar at the top.
pub const NOTICE_OPENS: Duration = Duration::from_millis(180);
/// Behind the state of a person, when it changes. The words change at once.
pub const STATE_LIGHTS_UP: Duration = Duration::from_millis(200);
/// A button that was not in the bar before.
pub const NEW_BUTTON_LIGHTS_UP: Duration = Duration::from_millis(160);
/// A button answers to the mouse. It goes down at once, and this is the time to come back.
pub const BUTTON_ANSWERS: Duration = Duration::from_millis(120);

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

/// Cream paper and wood, bright without being white: it is in front of somebody for the whole day.
fn light(transition: Duration) -> Tokens {
    let ink = color(0x2E_1F_1A);
    Tokens {
        theme: ActualTheme::Light,
        panel: color(0xF3_E7_CF),
        outline: color(0x4A_31_28),
        edge: color(0xC6_97_5C),
        common: ButtonColors {
            fill: color(0xE6_D2_AC),
            hovered: color(0xDB_C2_94),
            down: color(0xCB_A8_6E),
            ink,
        },
        field: color(0xFF_FB_F1),
        field_edge: color(0x7A_5A_46),
        ink,
        ink_muted: color(0x5E_48_3C),
        ink_disabled: color(0x72_5E_4F),
        primary: ButtonColors {
            fill: color(0x2B_6E_4C),
            hovered: color(0x22_5A_3D),
            down: color(0x22_5A_3D),
            ink: color(0xFF_FF_FF),
        },
        danger: ButtonColors {
            fill: color(0xAE_36_2C),
            hovered: color(0x92_2A_22),
            down: color(0x92_2A_22),
            ink: color(0xFF_FF_FF),
        },
        focus: color(0x1D_5F_D0),
        selected: color(0xDC_E7_FA),
        outside: color(0xE8_EC_F2),
        outside_edge: color(0x5B_6F_92),
        good: color(0x1F_62_40),
        bad: color(0x9A_2A_21),
        added_line: color(0xC9_E8_CF),
        removed_line: color(0xF8_D3_CD),
        file_line: color(0xCD_D7_E8),
        ..dark(transition)
    }
}

/// The same room with the lights off.
fn dark(transition: Duration) -> Tokens {
    let ink = color(0xF4_E9_D8);
    Tokens {
        theme: ActualTheme::Dark,
        panel: color(0x2F_24_24),
        outline: color(0x14_0E_10),
        edge: color(0x7D_5B_41),
        common: ButtonColors {
            fill: color(0x4B_39_33),
            hovered: color(0x5B_46_3D),
            down: color(0x7A_58_40),
            ink,
        },
        field: color(0x20_18_19),
        field_edge: color(0xA6_8A_74),
        ink,
        ink_muted: color(0xCD_BB_A7),
        ink_disabled: color(0xA6_97_88),
        primary: ButtonColors {
            fill: color(0x86_CB_97),
            hovered: color(0xA0_DB_AE),
            down: color(0xA0_DB_AE),
            ink: color(0x0F_25_18),
        },
        danger: ButtonColors {
            fill: color(0xF0_92_82),
            hovered: color(0xF7_AD_A0),
            down: color(0xF7_AD_A0),
            ink: color(0x3A_0B_08),
        },
        attention: color(0xFF_C1_45),
        on_attention: color(0x2B_1D_00),
        focus: color(0x8A_C4_FF),
        selected: color(0x2A_3D_5A),
        outside: color(0x2A_31_40),
        outside_edge: color(0x8F_A6_CC),
        good: color(0x8E_D6_A0),
        bad: color(0xF5_A0_92),
        added_line: color(0x1F_4A_36),
        removed_line: color(0x5C_2A_2E),
        file_line: color(0x3D_4A_65),
        plate: PLATE,
        space_small: 4.0,
        space: 8.0,
        space_large: 16.0,
        focus_width: 3.0,
        transition,
    }
}

const PLATE: PlateColors = PlateColors {
    fill: color(0x3A_29_24),
    edge: color(0xB5_86_4F),
    outline: color(0x17_10_12),
    focus: color(0x8A_C4_FF),
    ink: color(0xFB_F3_E2),
    ink_muted: color(0xD9_C7_B0),
    working: color(0xA8_D8_FF),
    finished: color(0xB4_E8_9C),
    failed: color(0xFF_B9_AC),
    stopped: color(0xDC_D8_D0),
    limit_reached: color(0xFF_D9_95),
};

impl PlateColors {
    /// Behind a state that just changed. `light` goes from 1 to 0, and with all of it the words can still be read.
    #[must_use]
    pub fn lit(&self, color_of_the_state: Color32, light: f32) -> Color32 {
        const MOST: f32 = 0.25;
        self.fill.lerp_to_gamma(color_of_the_state, MOST * light)
    }
}

/// `0xRR_GG_BB`.
const fn color(code: u32) -> Color32 {
    let [_, red, green, blue] = code.to_be_bytes();
    Color32::from_rgb(red, green, blue)
}

impl Tokens {
    #[must_use]
    pub fn without_movement(&self) -> Self {
        Self {
            transition: Duration::ZERO,
            ..self.clone()
        }
    }

    /// In seconds. Zero when nothing moves.
    #[must_use]
    pub fn time_of(&self, movement: Duration) -> f32 {
        if self.transition.is_zero() {
            0.0
        } else {
            movement.as_secs_f32()
        }
    }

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
            animation_time: self.time_of(SOMETHING_APPEARS),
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
        // No gradient at the ends: nothing else here has one, and it would darken a row of a permission request.
        style.spacing.scroll.fade.strength = 0.0;
        style
    }

    fn visuals(&self) -> Visuals {
        let base = match self.theme {
            ActualTheme::Light => Visuals::light(),
            ActualTheme::Dark => Visuals::dark(),
        };
        let edge = Stroke::new(2.0, self.field_edge);
        let widget = |fill, edge| WidgetVisuals {
            bg_fill: fill,
            weak_bg_fill: fill,
            bg_stroke: edge,
            corner_radius: CornerRadius::ZERO,
            fg_stroke: Stroke::new(1.0, self.ink),
            expansion: 0.0,
        };
        // Without a blur, as everything else.
        let shadow = Shadow {
            offset: [4, 4],
            blur: 0,
            spread: 0,
            color: Color32::from_black_alpha(90),
        };
        Visuals {
            override_text_color: None,
            weak_text_color: Some(self.ink_muted),
            widgets: Widgets {
                noninteractive: widget(self.panel, Stroke::new(1.0, self.common.hovered)),
                inactive: widget(self.common.fill, edge),
                hovered: widget(self.common.hovered, edge),
                // Also what has the focus of the keyboard.
                active: widget(
                    self.common.hovered,
                    Stroke::new(self.focus_width, self.focus),
                ),
                open: widget(self.common.hovered, edge),
            },
            selection: Selection {
                bg_fill: self.selected,
                // The text of what is selected, and also the ring of a field with the focus.
                stroke: Stroke::new(self.focus_width, self.focus),
            },
            hyperlink_color: self.focus,
            faint_bg_color: self.common.fill,
            extreme_bg_color: self.field,
            text_edit_bg_color: Some(self.field),
            code_bg_color: self.outside,
            warn_fg_color: self.ink,
            error_fg_color: self.ink,
            window_corner_radius: CornerRadius::ZERO,
            window_shadow: shadow,
            window_fill: self.panel,
            window_stroke: Stroke::new(2.0, self.outline),
            menu_corner_radius: CornerRadius::ZERO,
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
            let plate = tokens.plate;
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
                ("disabled on a bar", tokens.ink_disabled, tokens.panel),
                ("good on a panel", tokens.good, tokens.panel),
                ("bad on a panel", tokens.bad, tokens.panel),
                ("plate", plate.ink, plate.fill),
                ("plate muted", plate.ink_muted, plate.fill),
                ("working", plate.working, plate.fill),
                ("finished", plate.finished, plate.fill),
                ("failed", plate.failed, plate.fill),
                ("stopped", plate.stopped, plate.fill),
                ("limit reached", plate.limit_reached, plate.fill),
            ];
            for (name, state) in [
                ("lit muted", plate.ink_muted),
                ("lit working", plate.working),
                ("lit finished", plate.finished),
                ("lit failed", plate.failed),
                ("lit stopped", plate.stopped),
                ("lit limit reached", plate.limit_reached),
            ] {
                pairs.push((name, state, plate.lit(state, 1.0)));
            }
            for (name, back) in [
                ("panel", tokens.panel),
                ("button", tokens.common.fill),
                ("button hovered", tokens.common.hovered),
                ("field", tokens.field),
                ("outside", tokens.outside),
                ("added line", tokens.added_line),
                ("removed line", tokens.removed_line),
                ("line of a file", tokens.file_line),
            ] {
                pairs.push((name, tokens.ink, back));
                pairs.push((name, tokens.ink_muted, back));
            }
            pairs.push(("chosen button", tokens.common.ink, tokens.common.down));
            assert_contrast(4.5, theme, &pairs);
        }
    }

    /// Its words are in line with the others, so the color has to tell it. It was almost the same in the dark theme.
    #[test]
    fn the_chosen_button_is_not_like_the_others() {
        for theme in THEMES {
            let common = tokens(theme, false).common;
            assert_contrast(1.5, theme, &[("chosen button", common.down, common.fill)]);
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
                    ("focus of a plate", tokens.plate.focus, tokens.plate.fill),
                    ("focus around a field", tokens.focus, tokens.field),
                    ("field on a bar", tokens.field_edge, tokens.panel),
                    ("field", tokens.field_edge, tokens.field),
                    ("button on a bar", tokens.field_edge, tokens.panel),
                    ("edge of a plate", tokens.plate.edge, tokens.plate.fill),
                    ("who needs the user", tokens.attention, tokens.plate.fill),
                ],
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
            let appears = SOMETHING_APPEARS.as_secs_f32();
            assert!((moving.style().animation_time - appears).abs() < 0.001);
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
