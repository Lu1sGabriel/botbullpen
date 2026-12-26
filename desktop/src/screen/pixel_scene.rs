//! The living office on the screen: the list of pictures of each frame, in the sprites of Bevy.
//!
//! There is no memory of what each sprite was: the first sprite gets the first picture of the list, and so on. A frame
//! writes only in the few that are different.

use std::collections::{HashMap, HashSet};

use bevy::asset::{AssetEventSystems, RenderAssetUsages};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::Anchor;
use bevy::window::PrimaryWindow;
use bevy_egui::EguiPostUpdateSet;
use bevy_egui::egui::{Pos2, Rect};

use super::living_office::LivingOffice;
use super::office_map::PixelSize;
use crate::office_life::Scene;
use crate::pixel_art::{Picture, PlacedPicture, SkyColors, office_pictures, sky_pictures};

/// Where the office is in this frame, in points of egui. The screen tells it after it knows the space that the bars
/// leave.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub(super) struct OfficeView {
    /// What the sky fills.
    pub(super) space: Rect,
    pub(super) pixel: PixelSize,
    /// The center of the tile `(0, 0)`.
    pub(super) origin: Pos2,
}

impl Default for OfficeView {
    fn default() -> Self {
        Self {
            space: Rect::ZERO,
            pixel: PixelSize {
                physical: 1,
                points: 1.0,
            },
            origin: Pos2::ZERO,
        }
    }
}

pub(super) fn add_pixel_scene(app: &mut App) {
    app.init_resource::<OfficeView>()
        .init_resource::<PaintedPictures>()
        .init_resource::<PoolOfSprites>()
        .add_systems(
            PostUpdate,
            show_pictures
                .after(EguiPostUpdateSet::EndPass)
                .before(TransformSystems::Propagate)
                // An image that is new in this frame has to be in this same frame: the next one may be seconds away.
                .before(AssetEventSystems),
        );
}

/// What was already painted. Each picture is painted when it is seen for the first time.
#[derive(Resource, Default)]
struct PaintedPictures {
    /// `None` for one that has nothing to see.
    images: HashMap<Picture, Option<Painted>>,
}

#[derive(Clone)]
struct Painted {
    image: Handle<Image>,
    size: (u32, u32),
    /// From its upper left corner.
    anchor: (i32, i32),
}

impl PaintedPictures {
    fn get(&mut self, picture: Picture, images: &mut Assets<Image>) -> Option<Painted> {
        self.images
            .entry(picture)
            .or_insert_with(|| {
                let painted = picture.paint()?;
                let size = (painted.width, painted.height);
                let mut image = Image::new(
                    Extent3d {
                        width: size.0,
                        height: size.1,
                        depth_or_array_layers: 1,
                    },
                    TextureDimension::D2,
                    painted.rgba,
                    TextureFormat::Rgba8UnormSrgb,
                    // Only the graphics card needs it after this.
                    RenderAssetUsages::RENDER_WORLD,
                );
                // Each pixel of the art is one square, without mixing with the ones beside it.
                image.sampler = ImageSampler::nearest();
                Some(Painted {
                    image: images.add(image),
                    size,
                    anchor: painted.anchor,
                })
            })
            .clone()
    }

    /// The ones of an hour, or of a height of the window, that is over. Without this a day would leave hundreds of
    /// skies in the memory.
    fn forget_other_skies(&mut self, now: &[PlacedPicture]) {
        let colors: HashSet<SkyColors> = now
            .iter()
            .filter_map(|placed| placed.picture.sky_colors())
            .collect();
        let height = now.iter().find_map(|placed| height_of_sky(placed.picture));
        self.images.retain(|picture, _| {
            let is_of_now = picture
                .sky_colors()
                .is_none_or(|its_own| colors.contains(&its_own));
            is_of_now && height_of_sky(*picture).is_none_or(|its_own| Some(its_own) == height)
        });
    }
}

fn height_of_sky(picture: Picture) -> Option<u32> {
    match picture {
        Picture::Sky { height, .. } => Some(height),
        _ => None,
    }
}

/// In the order of the drawing. It only grows, and the ones that a frame does not need are hidden.
#[derive(Resource, Default)]
struct PoolOfSprites(Vec<Entity>);

/// How one picture has to be on the screen, in the units of Bevy.
struct Shown {
    sprite: Sprite,
    transform: Transform,
}

#[expect(
    clippy::too_many_arguments,
    reason = "a system of Bevy asks for each thing that it uses"
)]
fn show_pictures(
    mut commands: Commands,
    living: Res<LivingOffice>,
    view: Res<OfficeView>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut images: ResMut<Assets<Image>>,
    mut painted: ResMut<PaintedPictures>,
    mut pool: ResMut<PoolOfSprites>,
    mut sprites: Query<(&mut Sprite, &mut Transform, &mut Visibility)>,
) {
    let Some(scene) = &living.scene else {
        return;
    };
    let pictures = pictures_of(scene, &view);
    painted.forget_other_skies(
        &pictures
            .iter()
            .map(|(placed, _)| *placed)
            .collect::<Vec<_>>(),
    );

    let corner_of_window = Vec2::new(-window.width() / 2.0, window.height() / 2.0);
    let mut used = 0;
    for (placed, origin) in pictures {
        let Some(picture) = painted.get(placed.picture, &mut images) else {
            continue;
        };
        let shown = shown(
            &placed,
            &picture,
            origin,
            view.pixel.points,
            corner_of_window,
            used,
        );
        if let Some(entity) = pool.0.get(used) {
            // Every one of the pool has the three.
            if let Ok((mut sprite, mut transform, mut visibility)) = sprites.get_mut(*entity) {
                if !is_the_same(&sprite, &shown.sprite) {
                    *sprite = shown.sprite;
                }
                transform.set_if_neq(shown.transform);
                visibility.set_if_neq(Visibility::Inherited);
            }
        } else {
            let entity = commands.spawn((
                shown.sprite,
                shown.transform,
                Anchor::TOP_LEFT,
                // Asking for each one whether it is on the screen costs more than drawing it.
                NoFrustumCulling,
            ));
            pool.0.push(entity.id());
        }
        used += 1;
    }
    for entity in &pool.0[used..] {
        if let Ok((_, _, mut visibility)) = sprites.get_mut(*entity) {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
}

/// The sky, which stays still, and then the office, each one with the place from which its positions count.
fn pictures_of(scene: &Scene, view: &OfficeView) -> Vec<(PlacedPicture, Pos2)> {
    let in_pixels = |length: f32| {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the size of a window is small, and never negative after `max`"
        )]
        let pixels = (length / view.pixel.points).ceil().max(0.0) as u32;
        pixels
    };
    let size = (
        in_pixels(view.space.width()),
        in_pixels(view.space.height()),
    );
    let sky = sky_pictures(&scene.sky, size)
        .into_iter()
        .map(|placed| (placed, view.space.min));
    let office = office_pictures(scene)
        .into_iter()
        .map(|placed| (placed, view.origin));
    sky.chain(office).collect()
}

/// egui counts from the upper left corner and down, and Bevy from the center and up.
#[expect(
    clippy::cast_precision_loss,
    reason = "sizes and places in a window are small numbers"
)]
fn shown(
    placed: &PlacedPicture,
    picture: &Painted,
    origin: Pos2,
    points: f32,
    corner_of_window: Vec2,
    order: usize,
) -> Shown {
    let left = (placed.at.0 - picture.anchor.0) as f32 * points + origin.x;
    let top = (placed.at.1 - picture.anchor.1) as f32 * points + origin.y;
    let [red, green, blue] = placed.light;
    Shown {
        sprite: Sprite {
            image: picture.image.clone(),
            color: Color::srgba(red, green, blue, placed.opacity),
            custom_size: Some(Vec2::new(picture.size.0 as f32, picture.size.1 as f32) * points),
            ..default()
        },
        transform: Transform::from_xyz(
            corner_of_window.x + left,
            corner_of_window.y - top,
            // The camera sees from -1000 to 1000, and the largest team has far less than 10,000 pictures.
            order as f32 * 0.01,
        ),
    }
}

/// Only what [`shown`] fills in.
fn is_the_same(one: &Sprite, other: &Sprite) -> bool {
    one.image == other.image && one.color == other.color && one.custom_size == other.custom_size
}
