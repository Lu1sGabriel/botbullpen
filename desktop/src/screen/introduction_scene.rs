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

use super::office_map::floor_of;
use super::pixel_frame::{FRAME_WIDTH, FrameColors, pixel_frame};
use super::theme::Tokens;
use crate::office_life::{GridPoint, OfficeFacts, Scene, Situation};
use crate::office_state::{Introduction, IntroductionStep, OutcomeKind, SetupRow, SignInProgress};
use crate::pixel_art::{
    Picture, PixelImage, PlacedPicture, office_pictures, place_on_the_screen, sky_pictures,
};

/// What is seen of the art around the orchestrator, from the middle of the desk: left, top, right and bottom.
const AROUND_THE_ORCHESTRATOR: [i32; 4] = [-46, -58, 46, 26];

/// What the invented office shows in this step.
pub(super) fn facts_of(introduction: &Introduction, has_less_movement: bool) -> OfficeFacts {
    let orchestrator = situation_in(introduction);
    let is_all_done = introduction.step() == IntroductionStep::End
        && introduction.rows().iter().all(SetupRow::is_ready);
    OfficeFacts {
        orchestrator,
        // The team of who begins.
        implementers: vec![Situation::Waiting],
        reviewers: vec![Situation::Waiting],
        is_running: false,
        outcome: is_all_done.then_some(OutcomeKind::Approved),
        rejected_by: None,
        has_less_movement,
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
    scene: Option<&Scene>,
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
    let Some(scene) = scene.filter(|_| ui.is_rect_visible(area)) else {
        return;
    };
    let painted = ui.data_mut(|data| {
        let id = Id::new("picture of the introduction");
        Arc::clone(data.get_temp_mut_or_default::<Arc<Mutex<PaintedScene>>>(id))
    });
    let mut painted = painted.lock();
    let view = View::of(scene, part, inside.size() * ui.ctx().pixels_per_point());
    if let Some(texture) = painted.texture_of(ui, scene, view) {
        // A pixel of the art is a whole number of pixels of the monitor, so the last one may not fit.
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
    /// In pixels of the art.
    width: u32,
    height: u32,
    /// Where the center of the tile `(0, 0)` is, from the corner of the picture.
    origin: (i32, i32),
    /// The pixels of the monitor in each pixel of the art.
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
    /// Only the ones of the last picture. Without this a day would leave the sky of every hour in the memory.
    images: HashMap<Picture, Option<PixelImage>>,
    texture: Option<TextureHandle>,
}

impl PaintedScene {
    fn texture_of(&mut self, ui: &Ui, scene: &Scene, view: View) -> Option<&TextureHandle> {
        let mut pictures = sky_pictures(&scene.sky, (view.width, view.height));
        let of_the_office = office_pictures(scene).into_iter().map(|mut placed| {
            placed.at.0 += view.origin.0;
            placed.at.1 += view.origin.1;
            placed
        });
        pictures.extend(of_the_office);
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

    fn put_together(&mut self, pictures: &[PlacedPicture], view: View) -> ColorImage {
        let used: HashSet<Picture> = pictures.iter().map(|placed| placed.picture).collect();
        self.images.retain(|picture, _| used.contains(picture));
        let size = [view.width as usize, view.height as usize];
        let mut image = ColorImage::filled(size, Color32::BLACK);
        for placed in pictures {
            let picture = self
                .images
                .entry(placed.picture)
                .or_insert_with(|| placed.picture.paint());
            if let Some(picture) = picture {
                draw_over(&mut image, picture, placed);
            }
        }
        image
    }
}

/// The picture over what is already there, with its light.
fn draw_over(below: &mut ColorImage, picture: &PixelImage, placed: &PlacedPicture) {
    let [width, _] = below.size;
    let (left, top) = (
        placed.at.0 - picture.anchor.0,
        placed.at.1 - picture.anchor.1,
    );
    let rows = picture.rgba.chunks_exact(4 * picture.width.max(1) as usize);
    for (y, row) in (top..).zip(rows) {
        let Ok(y) = usize::try_from(y) else {
            continue;
        };
        let line = below.pixels.chunks_exact_mut(width.max(1)).nth(y);
        let Some(line) = line else {
            return;
        };
        for (x, pixel) in (left..).zip(row.as_chunks::<4>().0) {
            let place = usize::try_from(x).ok().and_then(|x| line.get_mut(x));
            if let Some(place) = place
                && pixel[3] > 0
            {
                *place = mixed(*place, *pixel, placed);
            }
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
