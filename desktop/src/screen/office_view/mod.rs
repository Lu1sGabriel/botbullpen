//! The office on the screen: how large it is and who is clicked. The signs are in [`name_plates`], and which part of it is
//! seen in [`scrolling`].
//!
//! The pictures are drawn by [`pixel_scene`](super::pixel_scene), behind what is here, in the place that this module
//! tells. Who is there and how to reach each person are in [`office_people`](super::office_people).

mod name_plates;
mod scrolling;

use bevy_egui::egui::scroll_area::{DragScroll, ScrollSource};
use bevy_egui::egui::{
    Align2, CentralPanel, CursorIcon, Frame, Id, Pos2, Rect, ScrollArea, Sense, Ui, Vec2, vec2,
};

pub(super) use self::name_plates::status_icon;
use self::name_plates::{Plate, legs, plate_and_desk};
use self::scrolling::{
    STREET_BELOW, move_with_the_arrows, put_in_the_street, scroll_bars_over_the_sky,
    show_who_is_new, show_who_matters_now, start_at_the_orchestrator, without_drawing,
};
use botbullpen::orchestration::Role;

use super::UserAction;
use super::office_map::{OfficeMap, PixelSize};
use super::office_people::{click_on_nobody, click_on_person, people};
use super::panel_slide;
use super::pixel_frame::PixelButton;
use super::pixel_scene::OfficeView;
use super::speech_balloons::speech_balloons;
use super::theme::Tokens;
use crate::office_life::{Character, Scene, building_outline};
use crate::office_state::OfficeState;
use crate::pixel_art::place_of_somebody;
use crate::texts;

/// Draws the plates in what is left of `ui`, and tells in `view` where the pictures go.
pub(super) fn office(
    ui: &mut Ui,
    office: &OfficeState,
    scene: &Scene,
    tokens: &Tokens,
    view: &mut OfficeView,
    actions: &mut Vec<UserAction>,
) {
    CentralPanel::default().frame(Frame::NONE).show(ui, |ui| {
        let space = ui.max_rect();
        let plates: Vec<Plate> = people(office)
            .into_iter()
            .map(|person| Plate::of(ui, person.seen_in(scene), tokens))
            .collect();
        let map_with = |pixel, height_of: fn(&Plate) -> f32| {
            OfficeMap::of(scene, pixel, |role| {
                let plate = plates.iter().find(|plate| plate.person.role == role);
                plate.map_or(0.0, height_of)
            })
        };
        let pixel = PixelSize::that_fits(space.size(), ui.pixels_per_point(), |pixel| {
            // Not as the plates are now, or the office would get smaller in the middle of a run.
            let size = map_with(pixel, |plate| plate.height_at_rest).size;
            size + vec2(0.0, STREET_BELOW * pixel.points)
        });
        let map = map_with(pixel, |plate| plate.height);
        ui.spacing_mut().scroll = if panel_slide::is_moving(ui) {
            // They would travel with the office.
            without_drawing(scroll_bars_over_the_sky())
        } else {
            scroll_bars_over_the_sky()
        };
        ScrollArea::both()
            .id_salt("office")
            .auto_shrink(false)
            // While the panel comes or goes, the office already has a movement.
            .animated(!tokens.transition.is_zero() && !panel_slide::is_moving(ui))
            .scroll_source(ScrollSource {
                drag: DragScroll::Always,
                ..ScrollSource::default()
            })
            .show(ui, |ui| {
                // Everything has its own place. A space after each thing would only make the office scroll.
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let (map, top_of_the_sky) = put_in_the_street(ui, map, pixel);
                *view = OfficeView {
                    space,
                    pixel,
                    origin: map.origin,
                    top_of_the_sky,
                };
                move_with_the_arrows(ui);
                start_at_the_orchestrator(ui, &map);
                show_who_is_new(ui, &plates, &map);
                show_who_matters_now(ui, &plates, &map);
                // Before everybody and the buttons, which are over it.
                empty_part(ui, office, &map, actions);
                for plate in &plates {
                    plate_and_desk(ui, plate, &map, pixel, tokens, actions);
                }
                for character in &scene.characters {
                    who_is_away(ui, character, scene, &plates, &map, pixel, actions);
                }
                for room in &map.free_rooms {
                    let (text, action) = match room.role {
                        Role::Reviewer(_) => (texts::ADD_REVIEWER, UserAction::AddReviewer),
                        _ => (texts::ADD_IMPLEMENTER, UserAction::AddImplementer),
                    };
                    legs(ui, room.button, &map, pixel, tokens);
                    // The team cannot change during a run.
                    if add_button(ui, room.button, text, tokens, !office.is_running()) {
                        actions.push(action);
                    }
                }
                speech_balloons(ui, scene, &map, pixel, tokens);
            });
    });
}

/// Somebody who carries a sheet or has a coffee is far from the own desk, and is clicked where they are seen. Only the desk
/// gets the focus of the keyboard, so nobody is there twice.
fn who_is_away(
    ui: &Ui,
    character: &Character,
    scene: &Scene,
    plates: &[Plate],
    map: &OfficeMap,
    pixel: PixelSize,
    actions: &mut Vec<UserAction>,
) {
    let is_at_home = scene
        .stations
        .iter()
        .any(|station| station.role == character.role && station.has(character.at));
    if is_at_home && !character.pose.is_walking() {
        return;
    }
    let Some(plate) = plates
        .iter()
        .find(|plate| plate.person.role == character.role)
    else {
        return;
    };
    let area = area_of(character, scene, map.origin, pixel);
    let response = ui
        .interact(area, plate.person.id().with("away"), Sense::CLICK)
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_ui_at_pointer(|ui| plate.person.tooltip(ui));
    actions.extend(click_on_person(&response, &plate.person));
}

/// The sky, the floor and the street. It has no focus and nothing for a screen reader: Esc and "Fechar" do the same.
fn empty_part(ui: &Ui, office: &OfficeState, map: &OfficeMap, actions: &mut Vec<UserAction>) {
    let response = ui.interact(ui.clip_rect(), Id::new("empty office"), Sense::CLICK);
    // A button that is off takes no click, and it is still a button for who clicks on it.
    let is_on_a_button = response.interact_pointer_pos().is_some_and(|place| {
        map.free_rooms
            .iter()
            .any(|room| room.button.contains(place))
    });
    if !is_on_a_button {
        actions.extend(click_on_nobody(&response, office));
    }
}

/// Around a person who stands there.
fn area_of(who: &Character, scene: &Scene, origin: Pos2, pixel: PixelSize) -> Rect {
    const SIZE: Vec2 = vec2(24.0, 48.0);
    let (x, y) = place_of_somebody(who.at, building_outline(scene));
    #[expect(
        clippy::cast_precision_loss,
        reason = "a place in the office is far from the limits"
    )]
    let feet = origin + vec2(x as f32, y as f32) * pixel.points;
    Align2::CENTER_BOTTOM.anchor_size(feet, SIZE * pixel.points)
}

fn add_button(ui: &mut Ui, place: Rect, text: &str, tokens: &Tokens, is_enabled: bool) -> bool {
    let text = format!("+ {text}");
    let button = PixelButton::new(&text, tokens)
        .padding(vec2(6.0, 4.0))
        .fills(place.size());
    ui.add_enabled_ui(is_enabled, |ui| ui.put(place, button))
        .inner
        .clicked()
}

#[cfg(test)]
mod tests;
