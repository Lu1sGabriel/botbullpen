//! Which part of a large office is seen: it opens at the orchestrator, moves with the mouse and the arrows, and brings into
//! view who is new and who needs the user.

use std::collections::HashSet;

use bevy_egui::egui::style::{ScrollAnimation, ScrollStyle};
use bevy_egui::egui::{Align, Id, Key, Rect, Ui, Vec2, vec2};
use botbullpen::orchestration::Role;

use super::name_plates::Plate;
use crate::office_state::DeskStatus;
use crate::screen::office_map::{OfficeMap, PixelSize};

/// How much of the street is below the office where there is space for it, in pairs of pixels of the art: the sidewalk and
/// the edge of the road.
pub(super) const STREET_BELOW: f32 = 36.0;
/// The same for a larger office than the space, which scrolls: the whole road.
const STREET_BELOW_WHEN_IT_SCROLLS: f32 = 60.0;
/// How far one touch on an arrow moves the office.
const STEP_OF_AN_ARROW: f32 = 48.0;

/// They take no space, or they would appear and push each other, and they are always seen: that is what tells that there
/// is more office.
pub(super) fn scroll_bars_over_the_sky() -> ScrollStyle {
    ScrollStyle {
        floating_width: 6.0,
        dormant_handle_opacity: 0.7,
        active_handle_opacity: 0.8,
        dormant_background_opacity: 0.3,
        ..ScrollStyle::floating()
    }
}

/// An office that is smaller than the space stays in the middle of it, with more street below than sky above. A larger one
/// takes its own size, and scrolls. `seen` is the space. Tells also where all of this starts.
pub(super) fn put_in_the_street(
    ui: &mut Ui,
    map: OfficeMap,
    pixel: PixelSize,
    seen: Rect,
) -> (OfficeMap, f32) {
    let space = ui.available_size();
    let mut needed = map.size;
    if needed.y + STREET_BELOW * pixel.points > space.y {
        needed.y += STREET_BELOW_WHEN_IT_SCROLLS * pixel.points;
    }
    let size = needed.max(space);
    let (_, area) = ui.allocate_space(size);
    let corner = area.min + (size - needed) * vec2(0.5, 0.25);
    let origin = corner + map.origin.to_vec2();
    let pixels_per_point = ui.pixels_per_point();
    let (start, step) = if pixel.is_whole_for_the_art() {
        // Between two pixels of the monitor every line of the art would be blurred.
        (Vec2::ZERO, 1.0)
    } else {
        // Some pixels of the monitor have a part of two pixels of the art. The office, the street and the sky begin at the
        // same grid of pairs, which starts at the corner of what is seen, or these pixels would change when it scrolls.
        (pixel.first_pixel_of(seen), pixel.points * pixels_per_point)
    };
    let in_steps = ((origin * pixels_per_point - start) / step).round() * step + start;
    let rounded = in_steps / pixels_per_point;
    let by = rounded - map.origin;
    (map.translate(by), area.top())
}

/// With the focus in a field or on a person the arrows already mean something else.
pub(super) fn move_with_the_arrows(ui: &Ui) {
    if ui.memory(|memory| memory.focused().is_some()) {
        return;
    }
    let steps = ui.input(|input| {
        let count = |key| f32::from(u8::from(input.key_pressed(key)));
        vec2(
            count(Key::ArrowLeft) - count(Key::ArrowRight),
            count(Key::ArrowUp) - count(Key::ArrowDown),
        )
    });
    if steps != Vec2::ZERO {
        ui.scroll_with_delta(steps * STEP_OF_AN_ARROW);
    }
}

/// Where the two sides of a large office meet.
pub(super) fn start_at_the_orchestrator(ui: &Ui, map: &OfficeMap) {
    let was_drawn = ui.data_mut(|data| {
        let was_drawn = data.get_temp_mut_or_default(Id::new("office was drawn"));
        std::mem::replace(was_drawn, true)
    });
    if !was_drawn && let Some(place) = map.place_of(Role::Orchestrator) {
        ui.scroll_to_rect_animation(place.column, Some(Align::Center), ScrollAnimation::none());
    }
}

/// Their room is put together at the end of the corridor, which the user may not be looking at.
pub(super) fn show_who_is_new(ui: &Ui, plates: &[Plate], map: &OfficeMap) {
    let everybody: HashSet<Role> = plates.iter().map(|plate| plate.person.role).collect();
    let before = ui.data_mut(|data| {
        let before = data.get_temp_mut_or_default::<HashSet<Role>>(Id::new("everybody"));
        std::mem::replace(before, everybody)
    });
    // Nobody is new in the first frame.
    if before.is_empty() {
        return;
    }
    let is_new = |role: &Role| !before.contains(role);
    let who = plates.iter().map(|plate| plate.person.role).rfind(is_new);
    if let Some(place) = who.and_then(|role| map.place_of(role)) {
        ui.scroll_to_rect(place.column, Some(Align::Center));
    }
}

/// Who needs the user, or else who is open in the panel, which may have covered them. Once for each one, and again when
/// a panel takes a part of the space. After that the user looks wherever they want.
pub(super) fn show_who_matters_now(ui: &Ui, plates: &[Plate], map: &OfficeMap) {
    let needs_the_user = |plate: &Plate| plate.person.status == DeskStatus::NeedsYou;
    let who = plates
        .iter()
        .filter(|plate| needs_the_user(plate) || plate.person.is_open)
        .max_by_key(|plate| (needs_the_user(plate), plate.person.is_open))
        // Only the width: a notice that comes and goes would pull the view each time.
        .map(|plate| (plate.person.role, ui.clip_rect().width()));
    let is_new = ui.data_mut(|data| {
        let shown = data.get_temp_mut_or_default::<Option<(Role, f32)>>(Id::new("matters now"));
        std::mem::replace(shown, who) != who
    });
    if let Some((role, _)) = who.filter(|_| is_new)
        && let Some(place) = map.place_of(role)
    {
        ui.scroll_to_rect(place.column, Some(Align::Center));
    }
}
