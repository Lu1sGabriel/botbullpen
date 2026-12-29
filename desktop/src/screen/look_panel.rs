//! Where the user chooses how somebody of the team looks: the person at the left, who changes at once, and the options at
//! the right. The office changes when it is saved.

use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::time::Duration;

use bevy_egui::egui::emath::GuiRounding;
use bevy_egui::egui::{
    Align, Align2, Color32, CursorIcon, Id, Image, Layout, Rect, Response, RichText, Sense,
    TextureHandle, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, vec2,
};
use botbullpen::orchestration::Role;

use super::UserAction;
use super::escape_key::{give_the_focus_back_after, take_the_focus_after};
use super::lettering::{name_font, title_font};
use super::panel_parts::{add_button, explanation, scrolling, title};
use super::pixel_frame::{FRAME_WIDTH, FrameColors, PixelButton, line_of, pixel_frame};
use super::side_panel::size_and_close;
use super::style_cards::texture_of;
use super::theme::{SMALL_TEXT_SIZE, TITLE_SIZE, Tokens};
use crate::office_life::FRAME;
use crate::office_state::{LookTab, OfficeState, Panel};
use crate::office_style::OfficeStyle;
use crate::pixel_art::{
    HEIGHT_OF_A_PORTRAIT, LookPart, Material, PersonLook, PixelImage, Portrait, SIDE_OF_A_CLOSEUP,
    WIDTH_OF_A_PORTRAIT, closeup, color_of_the_chair, portrait, tones_of,
};
use crate::texts;
use crate::texts::looks as words;

/// How long the fastest frame of the two portraits stays.
pub(super) const BEAT: Duration = FRAME.saturating_mul(2);
/// Then the hand is on the other side.
const BEATS_OF_A_WAVE: u64 = 3;
/// They wave twice, and then stand for a while.
const BEATS_BETWEEN_GREETINGS: u64 = 36;
const BEATS_OF_A_GREETING: u64 = 4 * BEATS_OF_A_WAVE;

/// How much of the panel the person takes, between the two limits. With the smaller one, a portrait has two pixels of a
/// usual monitor for each one of the art, and three pictures of an option fit beside it.
const PART_OF_THE_PANEL: f32 = 0.36;
const LEAST_WIDTH: f32 = 184.0;
const MOST_WIDTH: f32 = 420.0;

const GAP: f32 = 6.0;
const HEIGHT_OF_THE_BUTTONS: f32 = 32.0;
const SIZE_OF_A_COLOR: Vec2 = Vec2::splat(36.0);
#[expect(clippy::cast_precision_loss, reason = "they are small numbers")]
const SIZE_OF_A_PORTRAIT: Vec2 = vec2(WIDTH_OF_A_PORTRAIT as f32, HEIGHT_OF_A_PORTRAIT as f32);

const TABS: [LookTab; 5] = [
    LookTab::Body,
    LookTab::Hair,
    LookTab::Face,
    LookTab::Clothes,
    LookTab::Extras,
];

/// It opens the panel, and gets the focus of the keyboard when the user comes back.
pub(super) fn look_button(
    ui: &mut Ui,
    role: Role,
    button: PixelButton<'_>,
    actions: &mut Vec<UserAction>,
) {
    let response = add_button(ui, button);
    take_the_focus_after(
        &response,
        |panel| matches!(panel, Panel::Look { role: of, .. } if of == role),
    );
    if response.clicked() {
        actions.push(UserAction::OpenLook(role));
    }
}

fn parts_of(tab: LookTab) -> &'static [LookPart] {
    match tab {
        LookTab::Body => &[LookPart::Body, LookPart::Skin],
        LookTab::Hair => &[LookPart::HairStyle, LookPart::HairColor],
        LookTab::Face => &[LookPart::Beard, LookPart::Glasses],
        LookTab::Clothes => &[
            LookPart::Top,
            LookPart::TopColor,
            LookPart::Under,
            LookPart::Accent,
            LookPart::Bottom,
            LookPart::BottomColor,
            LookPart::Shoes,
        ],
        LookTab::Extras => &[LookPart::Accessory, LookPart::Chair],
    }
}

/// Everything that the screen shows is about this person.
struct Shown<'a> {
    role: Role,
    look: PersonLook,
    style: OfficeStyle,
    tokens: &'a Tokens,
}

pub(super) fn look_panel(
    ui: &mut Ui,
    office: &OfficeState,
    role: Role,
    tab: LookTab,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let Some(look) = office.drafted_look(role) else {
        return;
    };
    let shown = Shown {
        role,
        look,
        style: office.settings().office_style,
        tokens,
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens.space_small;
        ui.label(RichText::new(words::APPEARANCE).font(title_font(ui.ctx(), TITLE_SIZE)));
        ui.weak(texts::role_title(role));
        size_and_close(ui, office, tokens, actions);
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens.space_small;
        for other in TABS {
            let button = PixelButton::new(words::tab_name(other), tokens)
                .small()
                .selected(other == tab);
            if ui.add(button).clicked() {
                actions.push(UserAction::OpenLookTab(role, other));
            }
        }
    });
    let space = ui.available_rect_before_wrap();
    let above = space.with_max_y(space.bottom() - HEIGHT_OF_THE_BUTTONS - tokens.space);
    let width = (space.width() * PART_OF_THE_PANEL)
        .clamp(LEAST_WIDTH, MOST_WIDTH)
        .round();
    let of_the_person = above.with_max_x(above.left() + width);
    let of_the_options = above.with_min_x(of_the_person.right() + tokens.space);
    let mut textures = Textures::take(ui);
    person(ui, of_the_person, tab, &shown, &mut textures);
    ui.scope_builder(UiBuilder::new().max_rect(of_the_options), |ui| {
        scrolling(ui, words::tab_name(tab), tokens, |ui| {
            for part in parts_of(tab) {
                if look.shows(*part) {
                    // An explanation comes or goes with a choice. Without an id of its own for each part, the buttons
                    // below it would be other ones, and the keyboard would lose its place.
                    ui.push_id(part, |ui| {
                        options(ui, *part, &shown, &mut textures, actions);
                    });
                }
            }
        });
    });
    textures.give_back(ui);
    let of_the_buttons = space.with_min_y(space.bottom() - HEIGHT_OF_THE_BUTTONS);
    ui.scope_builder(UiBuilder::new().max_rect(of_the_buttons), |ui| {
        buttons(ui, tab, &shown, actions);
    });
}

fn buttons(ui: &mut Ui, tab: LookTab, shown: &Shown<'_>, actions: &mut Vec<UserAction>) {
    let Shown {
        role, look, tokens, ..
    } = *shown;
    let button = |text| PixelButton::new(text, tokens).small();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        let by_chance = ui.add(button(words::BY_CHANCE));
        if by_chance.clicked() {
            // Every `RandomState` has its own keys, so no library is needed for a chance.
            let seed = RandomState::new().hash_one(role);
            actions.push(UserAction::DraftLook(
                role,
                PersonLook::by_chance(role, seed),
            ));
        }
        let default = PersonLook::of(role);
        let use_the_default = ui.add_enabled(look != default, button(words::USE_THE_DEFAULT));
        if use_the_default.clicked() {
            // It is off now, and the keyboard would begin again at the top of the window.
            if use_the_default.has_focus() {
                by_chance.request_focus();
            }
            actions.push(UserAction::DraftLook(role, default));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // The keyboard goes through them in the order of the screen, from left to right.
            let [cancel, save] = [
                button(words::CANCEL),
                button(words::SAVE).colors(tokens.primary),
            ];
            let both = cancel.width(ui) + save.width(ui) + GAP;
            ui.allocate_ui_with_layout(
                vec2(both, HEIGHT_OF_THE_BUTTONS),
                Layout::left_to_right(Align::Center),
                |ui| {
                    for (button, action) in [
                        (cancel, UserAction::LeaveLook(role)),
                        (save, UserAction::SaveLook(role)),
                    ] {
                        let response = ui.add(button);
                        if response.clicked() {
                            give_the_focus_back_after(&response, Panel::Look { role, tab });
                            actions.push(action);
                        }
                    }
                },
            );
        });
    });
}

/// The person as the office will show them: standing, and also at the own chair. Where both would be small there is only one,
/// and it is on the chair while its color is chosen.
fn person(ui: &mut Ui, area: Rect, tab: LookTab, shown: &Shown<'_>, textures: &mut Textures) {
    let tokens = shown.tokens;
    let response = ui.allocate_rect(area, Sense::hover());
    let name = words::drawing_of(&texts::role_title(shown.role));
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Image, true, &name));
    let colors = FrameColors {
        outline: tokens.outline,
        edge: tokens.edge,
        fill: tokens.field,
    };
    ui.painter().add(pixel_frame(ui.painter(), area, colors));
    let inside = area.shrink(FRAME_WIDTH);
    let beat = beat_of(ui, tokens);
    let [standing, at_work] = [greeting_at(beat), (Portrait::Typing, last_bit(beat))];
    let (scale, next_one) = arrangement(inside.size() * ui.pixels_per_point());
    let size = SIZE_OF_A_PORTRAIT * scale / ui.pixels_per_point();
    let (portraits, step) = match next_one {
        Some(direction) => (vec![standing, at_work], size * direction),
        None if tab == LookTab::Extras => (vec![at_work], Vec2::ZERO),
        None => (vec![standing], Vec2::ZERO),
    };
    let all = size + step;
    let first = (inside.center() - all / 2.0).round_to_pixels(ui.pixels_per_point());
    for (index, (kind, frame)) in (0_u8..).map(f32::from).zip(portraits) {
        let texture = textures.portrait(ui, shown, kind, frame);
        let place = Rect::from_min_size(first + step * index, size);
        Image::new(&texture).paint_at(ui, place);
    }
}

/// The largest whole number of pixels of the monitor for each one of the art, and where the second portrait is, seen from
/// the first one. `None` when both would be smaller than one alone, or do not fit. In a small window with a large zoom there
/// is one of one and a half: two of the size of the art would be lost there.
fn arrangement(space: Vec2) -> (f32, Option<Vec2>) {
    let largest = (space / SIZE_OF_A_PORTRAIT).min_elem();
    if (1.5..2.0).contains(&largest) {
        return (1.5, None);
    }
    let scale_of = |across: f32, down: f32| {
        (space / (SIZE_OF_A_PORTRAIT * vec2(across, down)))
            .min_elem()
            .floor()
    };
    let alone = scale_of(1.0, 1.0).max(1.0);
    if scale_of(1.0, 2.0) >= alone {
        (alone, Some(Vec2::DOWN))
    } else if scale_of(2.0, 1.0) >= alone {
        (alone, Some(Vec2::RIGHT))
    } else {
        (alone, None)
    }
}

/// How many beats passed. Always the first one when nothing moves.
fn beat_of(ui: &Ui, tokens: &Tokens) -> u64 {
    if tokens.transition.is_zero() {
        // Standing.
        return BEATS_OF_A_GREETING;
    }
    let time = ui.input(|input| input.time) / BEAT.as_secs_f64();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the time since the window opened"
    )]
    let beat = time as u64;
    beat
}

fn greeting_at(beat: u64) -> (Portrait, u8) {
    let of_this_time = beat % BEATS_BETWEEN_GREETINGS;
    if of_this_time < BEATS_OF_A_GREETING {
        (Portrait::Waving, last_bit(of_this_time / BEATS_OF_A_WAVE))
    } else {
        (Portrait::Standing, 0)
    }
}

/// Which one of the two frames of an animation.
fn last_bit(count: u64) -> u8 {
    u8::from(count % 2 == 1)
}

/// One part, with a picture or a color for each option.
fn options(
    ui: &mut Ui,
    part: LookPart,
    shown: &Shown<'_>,
    textures: &mut Textures,
    actions: &mut Vec<UserAction>,
) {
    let Shown {
        role, look, tokens, ..
    } = *shown;
    let part_name = words::part_name(part, &look);
    title(
        ui,
        &format!("{part_name}: {}", words::choice_name(&look, part)),
    );
    let mut why_some_are_off = Vec::new();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(GAP);
        for option in look.with_each(part) {
            let clash = option.clash(role);
            if let Some(clash) = clash
                && !why_some_are_off.contains(&clash)
            {
                why_some_are_off.push(clash);
            }
            let name = words::option_name(part, &option, clash);
            let is_chosen = option == look;
            let add = |ui: &mut Ui| {
                let is_a_color = part == LookPart::Chair || option.color_of(part).is_some();
                if is_a_color {
                    let color = option
                        .color_of(part)
                        .unwrap_or_else(|| color_of_the_chair(shown.style, role));
                    let (place, response) = card(ui, SIZE_OF_A_COLOR, &name, is_chosen, tokens);
                    paint_color(ui, place, color);
                    response
                } else {
                    let size = Vec2::splat(side_of_a_card(ui) + 2.0 * FRAME_WIDTH);
                    let (place, response) = card(ui, size, &name, is_chosen, tokens);
                    if ui.is_rect_visible(place) {
                        let texture = textures.closeup(ui, option, part, role);
                        Image::new(&texture).paint_at(ui, place);
                    }
                    response
                }
            };
            // Not `add_enabled_ui`: what is inside another `Ui` does not go to the next row.
            let response = ui.add_enabled(clash.is_none(), add);
            if is_chosen {
                mark_the_chosen_one(ui, response.rect, tokens);
            }
            if response.clicked() && !is_chosen {
                actions.push(UserAction::DraftLook(role, option));
            }
        }
    });
    for clash in why_some_are_off {
        explanation(ui, words::why_some_are_off(clash, part, &look), tokens);
    }
}

/// A whole number of pixels of the monitor for each one of the art.
#[expect(clippy::cast_precision_loss, reason = "it is a small number")]
fn side_of_a_card(ui: &Ui) -> f32 {
    let pixels_per_point = ui.pixels_per_point();
    SIDE_OF_A_CLOSEUP as f32 * pixels_per_point.floor().max(1.0) / pixels_per_point
}

/// A button without words. Gives the place for its picture.
fn card(ui: &mut Ui, size: Vec2, name: &str, is_chosen: bool, tokens: &Tokens) -> (Rect, Response) {
    let (area, response) = ui.allocate_exact_size(size, Sense::click());
    response
        .widget_info(|| WidgetInfo::selected(WidgetType::Button, ui.is_enabled(), is_chosen, name));
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    let (outline, edge) = if response.has_focus() || response.hovered() {
        (tokens.focus, tokens.focus)
    } else if is_chosen {
        (tokens.ink, tokens.ink)
    } else {
        (tokens.field_edge, tokens.panel)
    };
    let colors = FrameColors {
        outline,
        edge,
        fill: match () {
            () if is_chosen => tokens.selected,
            () if ui.is_enabled() => tokens.field,
            () => tokens.panel,
        },
    };
    // Only the picture of one that is off is faint: through a faint frame its own layers would be seen.
    let mut painter = ui.painter().clone();
    painter.set_opacity(1.0);
    painter.add(pixel_frame(&painter, area, colors));
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    (area.shrink(FRAME_WIDTH), response)
}

/// With the light from above, as everything in the office.
fn paint_color(ui: &Ui, place: Rect, color: Material) {
    let [light, base, shade] =
        tones_of(color).map(|[red, green, blue]| Color32::from_rgb(red, green, blue));
    let line = line_of(ui.painter());
    let place = place.shrink(line);
    let painter = ui.painter();
    painter.rect_filled(place, 0, base);
    painter.rect_filled(place.with_max_y(place.top() + 2.0 * line), 0, light);
    painter.rect_filled(place.with_min_y(place.bottom() - 2.0 * line), 0, shade);
}

/// A color alone would not tell it to everybody.
fn mark_the_chosen_one(ui: &Ui, card: Rect, tokens: &Tokens) {
    const SIDE: f32 = 15.0;
    let place = Align2::RIGHT_TOP.align_size_within_rect(Vec2::splat(SIDE), card);
    let painter = ui.painter();
    painter.rect_filled(place, 0, tokens.primary.fill);
    painter.text(
        place.center(),
        Align2::CENTER_CENTER,
        "✔",
        name_font(ui.ctx(), SMALL_TEXT_SIZE),
        tokens.primary.ink,
    );
}

/// What was painted, and it stays only while it is on the screen: with another look every picture is another one.
#[derive(Clone, Default)]
struct Textures {
    of_the_last_frame: HashMap<Subject, TextureHandle>,
    of_this_frame: HashMap<Subject, TextureHandle>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Subject {
    Person(OfficeStyle, Role, PersonLook, Portrait, u8),
    Part(PersonLook, LookPart),
}

/// Releases every picture of this screen. For when it is closed.
pub(super) fn forget_the_look(ui: &Ui) {
    ui.data_mut(|data| data.remove_temp::<Textures>(Textures::id()));
}

impl Textures {
    fn id() -> Id {
        Id::new("pictures of a look")
    }

    fn take(ui: &Ui) -> Self {
        let last = ui.data_mut(|data| data.remove_temp::<Self>(Self::id()));
        Self {
            of_the_last_frame: last.unwrap_or_default().of_this_frame,
            of_this_frame: HashMap::new(),
        }
    }

    fn give_back(mut self, ui: &Ui) {
        self.of_the_last_frame.clear();
        ui.data_mut(|data| data.insert_temp(Self::id(), self));
    }

    fn portrait(&mut self, ui: &Ui, shown: &Shown<'_>, kind: Portrait, frame: u8) -> TextureHandle {
        let Shown {
            role, look, style, ..
        } = *shown;
        let subject = Subject::Person(style, role, look, kind, frame);
        self.of(ui, subject, || {
            portrait(style, role, look, kind, frame).with_doubled_pixels()
        })
    }

    fn closeup(&mut self, ui: &Ui, look: PersonLook, part: LookPart, role: Role) -> TextureHandle {
        let subject = Subject::Part(look, part);
        self.of(ui, subject, || closeup(look, part, role))
    }

    fn of(
        &mut self,
        ui: &Ui,
        subject: Subject,
        paint: impl FnOnce() -> PixelImage,
    ) -> TextureHandle {
        let painted = self.of_this_frame.entry(subject).or_insert_with(|| {
            let last = self.of_the_last_frame.remove(&subject);
            last.unwrap_or_else(|| texture_of(ui, "part of a look", &paint()))
        });
        painted.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Also in the smallest window with a large zoom, where not even one fits twice.
    #[test]
    fn the_portraits_are_never_larger_than_their_place() {
        let one = SIZE_OF_A_PORTRAIT;
        for down in (0_u8..60).map(f32::from) {
            for across in (0_u8..60).map(f32::from) {
                let space = one + vec2(across, down) * 10.0;
                let (scale, next_one) = arrangement(space);
                let all = one * scale * (Vec2::splat(1.0) + next_one.unwrap_or_default());
                assert!(
                    scale >= 1.0 && all.x <= space.x && all.y <= space.y,
                    "{space}"
                );
            }
        }
        assert_eq!(arrangement(one * vec2(1.4, 1.9)), (1.0, None));
        assert_eq!(arrangement(one * vec2(2.5, 1.4)), (1.0, Some(Vec2::RIGHT)));
        assert_eq!(arrangement(one * vec2(1.4, 2.1)), (1.0, Some(Vec2::DOWN)));
        assert_eq!(arrangement(one * vec2(2.5, 1.6)), (1.5, None));
        assert_eq!(arrangement(one * vec2(2.5, 2.1)), (2.0, None));
    }
}
