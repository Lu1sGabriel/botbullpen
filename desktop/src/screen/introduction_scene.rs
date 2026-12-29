//! The office in the pictures of the introduction, where the orchestrator reacts to each step.
//!
//! It is an office of its own, with invented facts: the one of the user keeps telling only what is true about the agents.
//! What each step tells is also in words beside it.
//!
//! The rest of the window draws the art with Bevy, behind egui. This picture is inside of a panel, so it is put together
//! here and given to egui as one image. It is only made again when something in it changed.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use bevy_egui::egui::mutex::Mutex;
use bevy_egui::egui::{
    Color32, ColorImage, Id, Rect, Sense, TextureHandle, TextureOptions, Ui, Vec2, WidgetInfo,
    WidgetType, pos2,
};
use botbullpen::agent_installation::Account;
use botbullpen::orchestration::Role;

use super::living_office::ShownOffice;
use super::office_map::floor_of;
use super::pixel_frame::{FRAME_WIDTH, FrameColors, pixel_frame};
use super::theme::Tokens;
use crate::office_life::{GridPoint, HORIZON, OfficeFacts, Scene, SeenPart, Situation};
use crate::office_state::{Introduction, IntroductionStep, OutcomeKind, SetupRow, SignInProgress};
use crate::office_style::OfficeStyle;
use crate::pixel_art::{
    OfficeDrawing, PAIR, Picture, PixelImage, PlacedPicture, StreetComposer, TeamLooks,
    below_a_pixel_of_the_monitor, mixed_light, place_on_the_screen, sky_pictures,
};

/// What is seen of the art around the orchestrator, in pairs of pixels from the middle of the desk: left, top, right and
/// bottom.
const AROUND_THE_ORCHESTRATOR: [i32; 4] = [-34, -58, 58, 26];

/// In pairs of pixels of the art.
const LEAST_HEIGHT_OF_THE_SKY: i32 = 100;

/// What the invented office shows in this step. Its people may have the drawn balloons, and never words: no agent told
/// anything there. Whether they move, and have balloons, is as in the office of the user.
pub(super) fn facts_of(introduction: &Introduction, office: &OfficeFacts) -> OfficeFacts {
    let orchestrator = situation_in(introduction);
    let is_all_done = introduction.step() == IntroductionStep::End
        && introduction.rows().iter().all(SetupRow::is_ready);
    OfficeFacts {
        orchestrator,
        // The team of who begins. Who waits before a run is not in the office yet, and here everybody is to be seen.
        implementers: vec![Situation::Finished],
        reviewers: vec![Situation::Finished],
        is_running: false,
        outcome: is_all_done.then_some(OutcomeKind::Approved),
        rejected_by: Vec::new(),
        // With nothing more to wait for, the team would go home.
        may_be_corrected: true,
        has_less_movement: office.has_less_movement,
        has_balloons: office.has_balloons,
    }
}

fn situation_in(introduction: &Introduction) -> Situation {
    let rows = introduction.rows();
    match introduction.step() {
        IntroductionStep::Programs if introduction.is_checking() => Situation::Reading,
        IntroductionStep::Welcome | IntroductionStep::Programs => Situation::Waiting,
        IntroductionStep::Installation if introduction.is_installing() => Situation::Working,
        IntroductionStep::Installation => {
            if rows.iter().any(SetupRow::has_failed) {
                Situation::Failed
            } else if rows.iter().any(SetupRow::was_cancelled) {
                Situation::Waiting
            } else {
                Situation::Finished
            }
        }
        IntroductionStep::SignIn => {
            let is_checking = |row: &SetupRow| row.sign_in == SignInProgress::Checking;
            if rows.iter().any(is_checking) {
                Situation::Reading
            } else {
                Situation::NeedsYou
            }
        }
        IntroductionStep::End => {
            let is_there = |row: &SetupRow| {
                row.account()
                    .is_some_and(|account| account != Account::SignedOut)
            };
            if rows.iter().any(is_there) {
                Situation::Finished
            } else {
                Situation::Waiting
            }
        }
    }
}

/// How much of the office is seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PartOfTheOffice {
    Whole,
    Orchestrator,
}

/// Draws the scene in a frame that fills that size. `description` is what a screen reader says.
pub(super) fn introduction_scene(
    ui: &mut Ui,
    shown: Option<ShownOffice<'_>>,
    part: PartOfTheOffice,
    size: Vec2,
    description: &str,
    tokens: &Tokens,
) {
    let (area, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Image, true, description));
    let colors = FrameColors {
        outline: tokens.outline,
        edge: tokens.edge,
        fill: tokens.outline,
    };
    let frame = pixel_frame(ui.painter(), area, colors);
    ui.painter().add(frame);
    let inside = area.shrink(FRAME_WIDTH);
    let Some(shown) = shown.filter(|_| ui.is_rect_visible(area)) else {
        return;
    };
    let painted = ui.data_mut(|data| {
        let id = Id::new("picture of the introduction");
        Arc::clone(data.get_temp_mut_or_default::<Arc<Mutex<PaintedScene>>>(id))
    });
    let mut painted = painted.lock();
    let view = View::of(
        shown.scene,
        part,
        inside.size() * ui.ctx().pixels_per_point(),
    );
    if let Some(texture) = painted.texture_of(ui, shown, view) {
        // A pair of the art is a whole number of pixels of the monitor, so the last one may not fit.
        let size = view.size_on_the_monitor() / ui.ctx().pixels_per_point();
        let picture = Rect::from_min_size(inside.min, size);
        let whole_texture = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let brush = ui.painter_at(inside);
        brush.image(texture.id(), picture, whole_texture, Color32::WHITE);
    }
}

/// Which part of the art is seen, and how large.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct View {
    /// In pairs of pixels of the art.
    width: u32,
    height: u32,
    /// Where the center of the tile `(0, 0)` is, from the corner of the picture.
    origin: (i32, i32),
    /// The pixels of the monitor in each pair of the art.
    scale: u32,
}

impl View {
    /// As large as it can be with the whole part seen. `space` is in pixels of the monitor.
    fn of(scene: &Scene, part: PartOfTheOffice, space: Vec2) -> Self {
        let [left, top, right, bottom] = match part {
            PartOfTheOffice::Whole => floor_of(scene.bounds),
            PartOfTheOffice::Orchestrator => around_the_orchestrator(scene),
        };
        let (space_x, space_y) = (whole(space.x), whole(space.y));
        let least = |length: i32| length.unsigned_abs().max(1);
        let scale = (space_x / least(right - left))
            .min(space_y / least(bottom - top))
            .max(1);
        let (width, height) = (
            space_x.div_ceil(scale).max(1),
            space_y.div_ceil(scale).max(1),
        );
        let middle = |length: u32, from: i32, to: i32| (length.cast_signed() - from - to) / 2;
        Self {
            width,
            height,
            origin: (middle(width, left, right), middle(height, top, bottom)),
            scale,
        }
    }

    /// How high the sky is, and where it starts. It ends where the ground starts, and goes on over the picture: in a low sky
    /// the sun and the clouds would be right behind the walls.
    fn sky(self) -> (u32, i32) {
        let horizon = self.origin.1 + HORIZON;
        let height = horizon.max(LEAST_HEIGHT_OF_THE_SKY);
        (height.unsigned_abs(), horizon - height)
    }

    fn seen_part(self) -> SeenPart {
        let (left, top) = (-self.origin.0, -self.origin.1);
        SeenPart {
            left,
            top,
            right: left + self.width.cast_signed(),
            bottom: top + self.height.cast_signed(),
        }
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "the size of a window is far from the limits"
    )]
    fn size_on_the_monitor(self) -> Vec2 {
        Vec2::new(
            (self.width * self.scale) as f32,
            (self.height * self.scale) as f32,
        )
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the size of a window is small, and never negative after `max`"
)]
fn whole(length: f32) -> u32 {
    length.round().max(0.0) as u32
}

fn around_the_orchestrator(scene: &Scene) -> [i32; 4] {
    let station = scene
        .stations
        .iter()
        .find(|station| station.role == Role::Orchestrator);
    let (x, y) = station.map_or((0, 0), |station| {
        place_on_the_screen(GridPoint {
            x: f64::from(station.area.x) + 1.0,
            y: f64::from(station.area.y) + 1.0,
        })
    });
    let [left, top, right, bottom] = AROUND_THE_ORCHESTRATOR;
    [x + left, y + top, x + right, y + bottom]
}

/// The last picture, and what it is made of.
#[derive(Default)]
struct PaintedScene {
    pictures: Vec<PlacedPicture>,
    view: Option<View>,
    office: OfficeDrawing,
    street: StreetComposer,
    /// Only the ones of the last picture. Without this a day would leave the sky of every hour in the memory.
    images: HashMap<Picture, Option<PixelImage>>,
    /// The ones that the images have.
    style: OfficeStyle,
    looks: TeamLooks,
    texture: Option<TextureHandle>,
}

impl PaintedScene {
    fn texture_of(
        &mut self,
        ui: &Ui,
        shown: ShownOffice<'_>,
        view: View,
    ) -> Option<&TextureHandle> {
        if self.style != shown.style || self.looks != *shown.looks {
            self.style = shown.style;
            self.looks.clone_from(shown.looks);
            self.images.clear();
        }
        let pictures = self.pictures_of(shown, view);
        if self.texture.is_none() || self.view != Some(view) || self.pictures != pictures {
            let image = self.put_together(&pictures, view);
            let options = TextureOptions::NEAREST;
            if let Some(texture) = &mut self.texture {
                texture.set(image, options);
            } else {
                let texture = ui.ctx().load_texture("introduction", image, options);
                self.texture = Some(texture);
            }
            self.view = Some(view);
            self.pictures = pictures;
        }
        self.texture.as_ref()
    }

    /// From the farthest to the closest.
    fn pictures_of(&mut self, shown: ShownOffice<'_>, view: View) -> Vec<PlacedPicture> {
        let sky = &shown.scene.sky;
        let (height, top) = view.sky();
        let mut pictures = sky_pictures(sky, (view.width, height));
        for placed in &mut pictures {
            placed.at.1 += top;
        }
        let seen = view.seen_part();
        let people = &shown.scene.characters;
        let street = self.street.pictures(shown.street, sky, people, seen);
        let office = self.office.follow(shown.scene, shown.style, seen);
        let outside_and_inside = street
            .behind_the_office
            .iter()
            .chain(office)
            .chain(&street.before_the_office);
        pictures.extend(outside_and_inside.map(|placed| PlacedPicture {
            at: (placed.at.0 + view.origin.0, placed.at.1 + view.origin.1),
            ..*placed
        }));
        pictures
    }

    fn put_together(&mut self, pictures: &[PlacedPicture], view: View) -> ColorImage {
        let used: HashSet<Picture> = pictures.iter().map(|placed| placed.picture).collect();
        self.images.retain(|picture, _| used.contains(picture));
        let size = [view.width, view.height].map(|pairs| (pairs * PAIR.unsigned_abs()) as usize);
        let mut image = ColorImage::filled(size, Color32::BLACK);
        for placed in pictures {
            let picture = self
                .images
                .entry(placed.picture)
                .or_insert_with(|| placed.picture.paint_for(self.style, &self.looks));
            if let Some(picture) = picture {
                draw_over(&mut image, picture, placed);
            }
        }
        if view.scale.is_multiple_of(PAIR.unsigned_abs()) {
            // The graphics card enlarges it by a whole number.
            image
        } else {
            on_the_monitor(&image, view.scale as usize)
        }
    }
}

/// With one pixel for each one of the monitor. One that is over two pixels of the art gets a part of each.
fn on_the_monitor(art: &ColorImage, scale: usize) -> ColorImage {
    let [width, height] = art.size.map(|pixels| pixels * scale / 2);
    let mut image = ColorImage::filled([width, height], Color32::BLACK);
    let rows = image.pixels.chunks_exact_mut(width.max(1));
    for (y, row) in rows.enumerate() {
        let [above, below] = below_a_pixel_of_the_monitor(y, scale);
        for (x, pixel) in row.iter_mut().enumerate() {
            let [left, right] = below_a_pixel_of_the_monitor(x, scale);
            let four = [(left, above), (right, above), (left, below), (right, below)];
            let [red, green, blue] = mixed_light(four.map(|place| {
                let color = art[place];
                [color.r(), color.g(), color.b()]
            }));
            *pixel = Color32::from_rgb(red, green, blue);
        }
    }
    image
}

/// The picture over what is already there, with its light.
fn draw_over(below: &mut ColorImage, picture: &PixelImage, placed: &PlacedPicture) {
    let [width, height] = below.size;
    for ((x, y), pixel) in picture.pixels_at(placed.at) {
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
            continue;
        };
        if x < width && y < height && pixel[3] > 0 {
            let place = &mut below[(x, y)];
            *place = mixed(*place, pixel, placed);
        }
    }
}

fn mixed(below: Color32, [red, green, blue, alpha]: [u8; 4], placed: &PlacedPicture) -> Color32 {
    let opacity = f32::from(alpha) / 255.0 * placed.opacity;
    let channel = |below: u8, above: u8, light: f32| {
        let (below, above) = (f32::from(below), f32::from(above) * light);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "it is kept between the two limits of a byte"
        )]
        let mixed = (below + (above - below) * opacity)
            .round()
            .clamp(0.0, 255.0) as u8;
        mixed
    };
    Color32::from_rgb(
        channel(below.r(), red, placed.light[0]),
        channel(below.g(), green, placed.light[1]),
        channel(below.b(), blue, placed.light[2]),
    )
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use jiff::Timestamp;
    use jiff::civil::time;

    use super::*;
    use crate::office_life::{Moment, OfficeLife, StreetLife, StreetMoment, building_outline};
    use crate::office_state::OfficeState;
    use crate::user_settings::UserSettings;

    /// The left half of the picture is light and the other is dark, and no pixel has twice the width of another.
    #[test]
    fn a_size_that_is_not_whole_mixes_the_light_of_two_pixels() {
        let (light, dark) = (Color32::WHITE, Color32::BLACK);
        let art = ColorImage::new([2, 2], vec![light, dark, light, dark]);
        let shown = on_the_monitor(&art, 3);
        assert_eq!(shown.size, [3, 3]);
        assert_eq!(
            shown.pixels,
            [light, Color32::from_gray(188), dark].repeat(3)
        );
    }

    #[test]
    fn the_invented_office_follows_the_choices_of_the_user() {
        for (reduce_motion, show_balloons) in [(false, true), (true, false)] {
            let mut office = OfficeState::new(UserSettings {
                reduce_motion,
                show_balloons,
                ..UserSettings::default()
            });
            office.begin_introduction(Instant::now());
            let of_the_user = OfficeFacts::of(&office, Timestamp::now());
            let facts = facts_of(office.introduction().unwrap(), &of_the_user);
            assert_eq!(facts.has_less_movement, reduce_motion);
            assert_eq!(facts.has_balloons, show_balloons);
        }
    }

    /// The picture shows a whole team, for as long as the introduction is open.
    #[test]
    fn everybody_is_in_the_invented_office_and_stays_there() {
        let mut office = OfficeState::new(UserSettings::default());
        let start = Instant::now();
        office.begin_introduction(start);
        let mut life = OfficeLife::default();
        for second in 0..600 {
            let of_the_user = OfficeFacts::of(&office, Timestamp::now());
            let facts = facts_of(office.introduction().unwrap(), &of_the_user);
            let moment = Moment {
                now: start + Duration::from_secs(second),
                time_of_day: time(12, 0, 0, 0),
                is_minimized: false,
                is_stopped_for_now: false,
            };
            let scene = life.update(facts, &moment);
            assert_eq!(scene.characters.len(), 3, "after {second} s");
            let boss = &scene.characters[0];
            assert_eq!(boss.role, Role::Orchestrator);
            assert!(!boss.pose.is_walking(), "the picture is about them");
        }
    }

    /// The ground and the sky meet, and between them they leave nothing empty, by day and by night.
    #[test]
    fn the_office_stands_on_the_street_and_not_in_the_sky() {
        let now = Instant::now();
        for (hour, style) in [(12, OfficeStyle::Startup), (23, OfficeStyle::GamerStudio)] {
            let facts = OfficeFacts {
                orchestrator: Situation::Waiting,
                implementers: vec![Situation::Waiting],
                reviewers: vec![Situation::Waiting],
                is_running: false,
                outcome: None,
                rejected_by: Vec::new(),
                may_be_corrected: false,
                has_less_movement: false,
                has_balloons: true,
            };
            let moment = Moment {
                now,
                time_of_day: time(hour, 0, 0, 0),
                is_minimized: false,
                is_stopped_for_now: false,
            };
            let scene = OfficeLife::default().update(facts, &moment);
            let still = StreetMoment {
                now,
                is_still: true,
                view: None,
            };
            let street = StreetLife::default().update(building_outline(&scene), &still);
            let shown = ShownOffice {
                scene: &scene,
                street: &street,
                style,
                looks: &TeamLooks::default(),
            };
            for part in [PartOfTheOffice::Whole, PartOfTheOffice::Orchestrator] {
                let view = View::of(&scene, part, Vec2::new(960.0, 420.0));
                let mut painted = PaintedScene {
                    style,
                    ..PaintedScene::default()
                };
                let pictures = painted.pictures_of(shown, view);
                let is_ground = |placed: &PlacedPicture| matches!(placed.picture, Picture::Street(picture) if picture.is_ground());
                assert!(pictures.iter().any(is_ground), "{part:?}");
                let light = pictures
                    .iter()
                    .find(|placed| matches!(placed.picture, Picture::Sun | Picture::Moon))
                    .unwrap();
                let is_close = part == PartOfTheOffice::Orchestrator;
                assert_eq!(light.at.1 < 0, is_close, "behind the walls at {hour}");
                let image = painted.put_together(&pictures, view);
                let empty = image
                    .pixels
                    .iter()
                    .filter(|pixel| **pixel == Color32::BLACK);
                assert_eq!(empty.count(), 0, "{part:?} at {hour}");
            }
        }
    }
}
