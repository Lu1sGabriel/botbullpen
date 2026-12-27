//! The living office on the screen: the list of pictures of each frame, in pieces of Bevy.
//!
//! There is no memory of what each piece was: the first piece gets the first picture of the list, and so on. A frame
//! writes only in the few that are different.
//!
//! A piece has the form and the material with which Bevy draws a [`Sprite`], and not a `Sprite`: Bevy gives them to a new
//! one in systems that no other one can be put before, so it would be seen only in the next frame. That one may be almost
//! a second away.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use bevy::asset::{AssetEventSystems, RenderAssetUsages};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::erased_render_asset::prepare_erased_assets;
use bevy::render::render_asset::prepare_assets;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::texture::GpuImage;
use bevy::render::{Render, RenderApp};
use bevy::sprite::Anchor;
use bevy::sprite_render::{
    AlphaMode2d, MeshMaterial2d, SpriteMeshMaterial,
    mark_2d_meshes_as_changed_if_their_materials_changed,
};
use bevy::window::PrimaryWindow;
use bevy_egui::EguiPostUpdateSet;
use bevy_egui::egui::{Pos2, Rect, pos2};

use super::living_office::LivingOffice;
use super::office_map::PixelSize;
use crate::office_life::{HORIZON, Scene, StreetScene, ViewOfTheStreet};
use crate::pixel_art::{
    Picture, PlacedPicture, SkyColors, StreetComposer, StreetPicture, office_pictures, sky_pictures,
};

/// Where the office is in this frame, in points of egui. The screen tells it after it knows the space that the bars
/// leave.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub(super) struct OfficeView {
    /// What the sky and the street fill.
    pub(super) space: Rect,
    pub(super) pixel: PixelSize,
    /// The center of the tile `(0, 0)`.
    pub(super) origin: Pos2,
    /// How far up the user can scroll. The sky goes from here to the line where the street starts, and scrolls with it.
    pub(super) top_of_the_sky: f32,
}

impl OfficeView {
    /// The part of the street in the space, in pixels of the art. `None` before the first frame.
    pub(super) fn of_the_street(&self) -> Option<ViewOfTheStreet> {
        let seen = self.space.translate(-self.origin.to_vec2()) / self.pixel.points;
        if !seen.is_positive() {
            return None;
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a place in a window is far from the limits"
        )]
        let in_pixels = |corner: Pos2| (corner.x as i32, corner.y as i32);
        let (left, top) = in_pixels(seen.min.floor());
        let (right, bottom) = in_pixels(seen.max.ceil());
        Some(ViewOfTheStreet {
            left,
            top,
            right,
            bottom,
        })
    }

    /// How high the sky is in pixels of the art, and where its upper left corner goes.
    fn sky(&self) -> (u32, Pos2) {
        #[expect(clippy::cast_precision_loss, reason = "it is a small number")]
        let horizon = self.origin.y + HORIZON as f32 * self.pixel.points;
        let height = self.in_pixels(horizon - self.top_of_the_sky);
        #[expect(clippy::cast_precision_loss, reason = "it is a small number")]
        let top = horizon - height as f32 * self.pixel.points;
        (height, pos2(self.space.left(), top))
    }

    fn in_pixels(&self, length: f32) -> u32 {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the size of a window is small, and never negative after `max`"
        )]
        let pixels = (length / self.pixel.points).ceil().max(0.0) as u32;
        pixels
    }

    /// How large a pixel of the art is in the units of Bevy. They are not points of egui: a point also grows with the zoom
    /// of the user, and a unit only with the scale of the monitor.
    fn units_of_a_pixel(&self, window: &Window) -> f32 {
        #[expect(clippy::cast_precision_loss, reason = "it is a small number")]
        let physical = self.pixel.physical as f32;
        physical / window.scale_factor()
    }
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
            top_of_the_sky: 0.0,
        }
    }
}

pub(super) fn add_pixel_scene(app: &mut App) {
    app.init_resource::<OfficeView>()
        .init_resource::<PaintedPictures>()
        .init_resource::<PoolOfPieces>()
        .init_resource::<KnownMaterials>()
        .add_systems(
            PostUpdate,
            show_pictures
                .after(EguiPostUpdateSet::EndPass)
                .before(TransformSystems::Propagate)
                // What is new in this frame has to be seen in this same frame: the next one may be seconds away.
                .before(mark_2d_meshes_as_changed_if_their_materials_changed::<SpriteMeshMaterial>)
                .before(AssetEventSystems),
        );
    if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
        // Bevy leaves this order open, and a material that comes before its image is not seen in that frame.
        render_app.configure_sets(
            Render,
            ImagesBeforeMaterials
                .after(prepare_assets::<GpuImage>)
                .before(prepare_erased_assets::<MeshMaterial2d<SpriteMeshMaterial>>),
        );
    }
}

/// A point between two systems of Bevy. Nothing runs in it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
struct ImagesBeforeMaterials;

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

    /// The skies of an hour, or of a height of the window, that is over: without this a day would leave hundreds of them
    /// in the memory. And what is not seen of the street, which has no end: it is painted again when it comes back.
    fn forget_what_is_over(&mut self, now: &[PlacedPicture]) {
        let colors: HashSet<SkyColors> = now
            .iter()
            .filter_map(|placed| placed.picture.sky_colors())
            .collect();
        let height = now.iter().find_map(|placed| height_of_sky(placed.picture));
        let street: HashSet<StreetPicture> = now
            .iter()
            .filter_map(|placed| of_the_street(placed.picture))
            .collect();
        self.images.retain(|picture, _| {
            let is_of_now = picture
                .sky_colors()
                .is_none_or(|its_own| colors.contains(&its_own));
            is_of_now
                && height_of_sky(*picture).is_none_or(|its_own| Some(its_own) == height)
                && of_the_street(*picture).is_none_or(|its_own| street.contains(&its_own))
        });
    }
}

fn of_the_street(picture: Picture) -> Option<StreetPicture> {
    match picture {
        Picture::Street(picture) => Some(picture.in_any_frame()),
        _ => None,
    }
}

fn height_of_sky(picture: Picture) -> Option<u32> {
    match picture {
        Picture::Sky { height, .. } => Some(height),
        _ => None,
    }
}

#[derive(Resource)]
struct PoolOfPieces {
    /// A square of the size 1, the same for all of them.
    form: Handle<Mesh>,
    /// In the order of the drawing. It only grows, and the ones that a frame does not need are hidden.
    pieces: Vec<Entity>,
}

impl FromWorld for PoolOfPieces {
    fn from_world(world: &mut World) -> Self {
        let square = Rectangle::from_size(Vec2::ONE);
        Self {
            form: world.resource_mut::<Assets<Mesh>>().add(square),
            pieces: Vec::new(),
        }
    }
}

/// What makes one material different from another one. The numbers are the bits of the color and of the size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Look {
    image: AssetId<Image>,
    numbers: [u32; 6],
}

impl Look {
    fn of(material: &SpriteMeshMaterial) -> Self {
        let [red, green, blue, opacity] = material.color.to_srgba().to_f32_array();
        let Vec2 { x, y } = material.custom_size.unwrap_or_default();
        Self {
            image: material.image.id(),
            numbers: [red, green, blue, opacity, x, y].map(f32::to_bits),
        }
    }
}

/// The ones that are in use, one for each look, as Bevy does for its sprites.
#[derive(Resource, Default)]
struct KnownMaterials(HashMap<Look, Handle<SpriteMeshMaterial>>);

impl KnownMaterials {
    fn get(
        &mut self,
        look: Look,
        material: SpriteMeshMaterial,
        materials: &mut Assets<SpriteMeshMaterial>,
    ) -> MeshMaterial2d<SpriteMeshMaterial> {
        let handle = self
            .0
            .entry(look)
            .or_insert_with(|| materials.add(material));
        MeshMaterial2d(handle.clone())
    }

    /// Without this the images of these materials would stay in the memory.
    fn forget_what_nobody_uses(&mut self) {
        self.0.retain(|_, handle| match handle {
            Handle::Strong(known) => Arc::strong_count(known) > 1,
            Handle::Uuid(..) => true,
        });
    }
}

/// How one picture has to be on the screen, in the units of Bevy.
struct Shown {
    material: SpriteMeshMaterial,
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
    mut materials: ResMut<Assets<SpriteMeshMaterial>>,
    mut known_materials: ResMut<KnownMaterials>,
    mut painted: ResMut<PaintedPictures>,
    mut pool: ResMut<PoolOfPieces>,
    mut composer: Local<StreetComposer>,
    mut pieces: Query<(
        &mut MeshMaterial2d<SpriteMeshMaterial>,
        &mut Transform,
        &mut Visibility,
    )>,
) {
    let (Some(scene), Some(street)) = (&living.scene, &living.street) else {
        return;
    };
    let pictures = pictures_of(scene, street, &mut composer, &view);
    painted.forget_what_is_over(
        &pictures
            .iter()
            .map(|(placed, _)| *placed)
            .collect::<Vec<_>>(),
    );

    let units_of_a_pixel = view.units_of_a_pixel(&window);
    let units_of_a_point = units_of_a_pixel / view.pixel.points;
    let corner_of_window = Vec2::new(-window.width() / 2.0, window.height() / 2.0);
    let mut used = 0;
    for (placed, origin) in pictures {
        let Some(picture) = painted.get(placed.picture, &mut images) else {
            continue;
        };
        let shown = shown(
            &placed,
            &picture,
            origin * units_of_a_point,
            units_of_a_pixel,
            corner_of_window,
            used,
        );
        let look = Look::of(&shown.material);
        if let Some(entity) = pool.pieces.get(used) {
            // Every one of the pool has the three.
            if let Ok((mut material, mut transform, mut visibility)) = pieces.get_mut(*entity) {
                let is_other = |old| Look::of(old) != look;
                if materials.get(&material.0).is_none_or(is_other) {
                    *material = known_materials.get(look, shown.material, &mut materials);
                }
                transform.set_if_neq(shown.transform);
                visibility.set_if_neq(Visibility::Inherited);
            }
        } else {
            let entity = commands.spawn((
                Mesh2d(pool.form.clone()),
                known_materials.get(look, shown.material, &mut materials),
                shown.transform,
                Visibility::Inherited,
                // Asking for each one whether it is on the screen costs more than drawing it.
                NoFrustumCulling,
            ));
            pool.pieces.push(entity.id());
        }
        used += 1;
    }
    for entity in &pool.pieces[used..] {
        if let Ok((mut material, _, mut visibility)) = pieces.get_mut(*entity)
            && *visibility != Visibility::Hidden
        {
            // A piece that nobody sees would keep its image in the memory.
            material.0 = Handle::default();
            *visibility = Visibility::Hidden;
        }
    }
    known_materials.forget_what_nobody_uses();
}

/// The sky, the street behind the office, the office and the rest of the street, each picture with the place from which
/// its position counts.
fn pictures_of(
    scene: &Scene,
    street: &StreetScene,
    composer: &mut StreetComposer,
    view: &OfficeView,
) -> Vec<(PlacedPicture, Pos2)> {
    let Some(seen) = view.of_the_street() else {
        return Vec::new();
    };
    let (height, corner_of_the_sky) = view.sky();
    let width = view.in_pixels(view.space.width());
    let sky = sky_pictures(&scene.sky, (width, height));
    let street = composer.pictures(street, &scene.sky, seen);
    let outside_and_inside = street
        .behind_the_office
        .into_iter()
        .chain(office_pictures(scene))
        .chain(street.before_the_office);
    sky.into_iter()
        .map(|placed| (placed, corner_of_the_sky))
        .chain(outside_and_inside.map(|placed| (placed, view.origin)))
        .collect()
}

/// Everything is in the units of Bevy. `origin` is from the upper left corner and down, and Bevy counts from the center and
/// up.
#[expect(
    clippy::cast_precision_loss,
    reason = "sizes and places in a window are small numbers"
)]
fn shown(
    placed: &PlacedPicture,
    picture: &Painted,
    origin: Pos2,
    units_of_a_pixel: f32,
    corner_of_window: Vec2,
    order: usize,
) -> Shown {
    let left = (placed.at.0 - picture.anchor.0) as f32 * units_of_a_pixel + origin.x;
    let top = (placed.at.1 - picture.anchor.1) as f32 * units_of_a_pixel + origin.y;
    let [red, green, blue] = placed.light;
    Shown {
        material: SpriteMeshMaterial {
            image: picture.image.clone(),
            color: Color::srgba(red, green, blue, placed.opacity),
            custom_size: Some(
                Vec2::new(picture.size.0 as f32, picture.size.1 as f32) * units_of_a_pixel,
            ),
            alpha_mode: AlphaMode2d::Blend,
            anchor: *Anchor::TOP_LEFT,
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

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use bevy::shader::Shader;
    use bevy::sprite_render::SpriteMeshPlugin;
    use bevy_egui::egui::{pos2, vec2};
    use jiff::civil::{Time, time};

    use super::*;
    use crate::office_life::{
        Moment, OfficeFacts, OfficeLife, Passer, PasserKind, StreetLife, StreetMoment, StreetPlan,
        building_outline,
    };
    use crate::office_state::OfficeState;
    use crate::user_settings::UserSettings;

    const NOON: Time = time(12, 0, 0, 0);
    const DUSK: Time = time(18, 0, 0, 0);

    /// Only what draws the scene, without a graphics card.
    struct TestScene {
        app: App,
    }

    impl TestScene {
        fn new() -> Self {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, AssetPlugin::default()))
                .init_asset::<Image>()
                .init_asset::<Mesh>()
                .init_asset::<Shader>()
                .init_asset::<TextureAtlasLayout>()
                // What Bevy does with a sprite, up to the graphics card.
                .add_plugins(SpriteMeshPlugin)
                .init_resource::<LivingOffice>();
            add_pixel_scene(&mut app);
            app.insert_resource(OfficeView {
                space: Rect::from_min_size(Pos2::ZERO, vec2(1024.0, 492.0)),
                pixel: PixelSize {
                    physical: 2,
                    points: 2.0,
                },
                origin: pos2(500.0, 200.0),
                top_of_the_sky: 0.0,
            });
            app.world_mut().spawn((Window::default(), PrimaryWindow));
            Self { app }
        }

        fn show(&mut self, implementers: usize, time_of_day: Time) {
            self.prepare(implementers, time_of_day);
            self.draw();
        }

        fn prepare(&mut self, implementers: usize, time_of_day: Time) {
            let mut settings = UserSettings::default();
            let one = settings.team.implementers[0].clone();
            settings.team.implementers = vec![one; implementers];
            settings.reduce_motion = true;
            let now = "2026-12-26T12:00:00Z".parse().unwrap();
            let scene = OfficeLife::default().update(
                OfficeFacts::of(&OfficeState::new(settings), now),
                &Moment {
                    now: Instant::now(),
                    time_of_day,
                    is_minimized: false,
                },
            );
            let street = StreetLife::default().update(
                building_outline(&scene),
                &StreetMoment {
                    now: Instant::now(),
                    is_still: true,
                    view: None,
                },
            );
            let mut living = self.app.world_mut().resource_mut::<LivingOffice>();
            living.scene = Some(scene);
            living.street = Some(street);
        }

        /// How many pieces the graphics card cannot draw, because they have no form or no picture yet.
        fn missing(&self) -> usize {
            let world = self.app.world();
            let materials = world.resource::<Assets<SpriteMeshMaterial>>();
            let is_missing = |entity: &&Entity| {
                let entity = world.entity(**entity);
                let material = entity.get::<MeshMaterial2d<SpriteMeshMaterial>>();
                *entity.get::<Visibility>().unwrap() != Visibility::Hidden
                    && (!entity.contains::<Mesh2d>()
                        || material.is_none_or(|material| materials.get(&material.0).is_none()))
            };
            self.pool().iter().filter(is_missing).count()
        }

        /// Somebody passes, or nobody does.
        fn show_who_passes(&mut self, passers: Vec<Passer>) {
            let mut living = self.app.world_mut().resource_mut::<LivingOffice>();
            living.street.as_mut().unwrap().now.passers = passers;
            self.draw();
        }

        fn draw(&mut self) {
            self.app.update();
            // Bevy lets a material go in the next frame, and its image in the one after it.
            self.app.update();
            self.app.update();
        }

        fn make_the_window_higher(&mut self) {
            let mut view = self.app.world_mut().resource_mut::<OfficeView>();
            view.space.max.y += 100.0;
            view.origin.y += 25.0;
        }

        fn scroll_by(&mut self, by: Vec2) {
            let mut view = self.app.world_mut().resource_mut::<OfficeView>();
            view.origin += bevy_egui::egui::vec2(by.x, by.y);
            view.top_of_the_sky += by.y;
            self.draw();
        }

        /// Where the pictures are in the window, from its upper left corner, in the units of Bevy.
        fn places(&mut self, is_wanted: impl Fn(Picture) -> bool) -> Vec<Rect> {
            let painted = self.app.world().resource::<PaintedPictures>();
            let wanted: HashSet<_> = painted
                .images
                .iter()
                .filter(|(picture, _)| is_wanted(**picture))
                .filter_map(|(_, painted)| Some(painted.as_ref()?.image.id()))
                .collect();
            let mut windows = self.app.world_mut().query::<&Window>();
            let window = windows.single(self.app.world()).unwrap();
            let middle = pos2(window.width() / 2.0, window.height() / 2.0);
            let mut pieces =
                self.app
                    .world_mut()
                    .query::<(&MeshMaterial2d<SpriteMeshMaterial>, &Transform, &Visibility)>();
            let materials = self.app.world().resource::<Assets<SpriteMeshMaterial>>();
            pieces
                .iter(self.app.world())
                .filter(|(_, _, visibility)| **visibility != Visibility::Hidden)
                .map(|(material, transform, _)| (materials.get(&material.0).unwrap(), transform))
                .filter(|(material, _)| wanted.contains(&material.image.id()))
                .map(|(material, transform)| {
                    let at = transform.translation;
                    let size = material.custom_size.unwrap();
                    let corner = pos2(middle.x + at.x, middle.y - at.y);
                    Rect::from_min_size(corner, vec2(size.x, size.y))
                })
                .collect()
        }

        fn skies(&self) -> HashSet<(SkyColors, Option<u32>)> {
            let painted = self.app.world().resource::<PaintedPictures>();
            painted
                .images
                .keys()
                .filter_map(|picture| Some((picture.sky_colors()?, height_of_sky(*picture))))
                .collect()
        }

        fn of_the_street(&self) -> HashSet<StreetPicture> {
            let painted = self.app.world().resource::<PaintedPictures>();
            painted
                .images
                .keys()
                .filter_map(|picture| of_the_street(*picture))
                .collect()
        }

        /// Of the pictures of the office, which are kept.
        fn others(&self) -> HashSet<Picture> {
            let painted = self.app.world().resource::<PaintedPictures>();
            let pictures = painted.images.keys().copied();
            pictures
                .filter(|picture| {
                    picture.sky_colors().is_none() && of_the_street(*picture).is_none()
                })
                .collect()
        }

        /// In the memory, and not in the list of what was painted.
        fn lost_images(&self) -> usize {
            let painted = self.app.world().resource::<PaintedPictures>();
            let listed = painted.images.values().flatten().count();
            self.app.world().resource::<Assets<Image>>().len() - listed
        }

        fn pool(&self) -> Vec<Entity> {
            self.app.world().resource::<PoolOfPieces>().pieces.clone()
        }

        fn count_of_seen(&mut self) -> usize {
            let mut pieces = self
                .app
                .world_mut()
                .query_filtered::<&Visibility, With<Mesh2d>>();
            pieces
                .iter(self.app.world())
                .filter(|visibility| **visibility != Visibility::Hidden)
                .count()
        }
    }

    /// A day has more than a hundred skies, and each one would stay in the memory of the graphics card.
    #[test]
    fn the_skies_of_another_hour_are_released() {
        let mut scene = TestScene::new();
        scene.show(1, NOON);
        let (at_noon, others, lost) = (scene.skies(), scene.others(), scene.lost_images());
        assert!(!at_noon.is_empty() && !others.is_empty());

        scene.show(1, DUSK);
        assert!(scene.skies().is_disjoint(&at_noon));
        assert!(scene.others().is_superset(&others));

        scene.show(1, NOON);
        assert_eq!(scene.skies(), at_noon);
        assert_eq!(scene.lost_images(), lost);
    }

    #[test]
    fn the_sky_of_another_height_of_the_window_is_released() {
        let mut scene = TestScene::new();
        scene.show(1, NOON);
        let (before, lost) = (scene.skies(), scene.lost_images());
        scene.make_the_window_higher();
        scene.show(1, NOON);
        assert_ne!(scene.skies(), before);
        assert_eq!(scene.skies().len(), before.len());
        assert_eq!(scene.lost_images(), lost);
    }

    /// A point of egui is larger than a unit of Bevy when the user zooms in. Without this the sky ended before the bar at
    /// the bottom, and the people were away from their plates.
    #[test]
    fn the_scene_fills_its_space_with_any_zoom_and_scale_of_the_monitor() {
        let mut place_of_the_corner = None;
        for (zoom, scale) in [(1.0, 1.0), (0.5, 1.0), (1.4, 1.0), (1.4, 1.5), (2.4, 1.25)] {
            // With and without a panel, and with the office scrolled to each side.
            for (width, x) in [(1024.0, 500.0), (584.0, -300.0), (584.0, 900.0)] {
                let mut scene = TestScene::new();
                let in_the_window = Rect::from_min_size(pos2(0.0, 56.0), vec2(width, 480.0));
                let mut windows = scene.app.world_mut().query::<&mut Window>();
                let mut window = windows.single_mut(scene.app.world_mut()).unwrap();
                window.resolution.set_scale_factor(scale);
                window.resolution.set(1024.0, 640.0);
                let origin = pos2(x, 250.0);
                *scene.app.world_mut().resource_mut::<OfficeView>() = OfficeView {
                    space: in_the_window / zoom,
                    pixel: PixelSize {
                        physical: 3,
                        points: 3.0 / (zoom * scale),
                    },
                    origin: origin / zoom,
                    top_of_the_sky: in_the_window.top() / zoom,
                };
                scene.show(1, NOON);
                let case = format!("zoom {zoom}, scale {scale}, {width}, {x}");

                let skies =
                    scene.places(|picture| height_of_sky(picture).is_some() || is_ground(picture));
                for across in 0_u8..=20 {
                    for down in 0_u8..=20 {
                        let part = vec2(f32::from(across), f32::from(down)) / 20.0;
                        let place = in_the_window.lerp_inside(part);
                        assert!(
                            skies.iter().any(|sky| sky.expand(0.01).contains(place)),
                            "{case}: nothing at {place}"
                        );
                    }
                }
                // The office starts where the plates and the clicks have it.
                let corners = scene.places(|picture| picture == Picture::WallCorner);
                let from_the_origin = (corners[0].min - origin) * scale / 3.0;
                let expected = *place_of_the_corner.get_or_insert(from_the_origin);
                assert!((from_the_origin - expected).length() < 0.01, "{case}");
            }
        }
    }

    fn is_ground(picture: Picture) -> bool {
        of_the_street(picture).is_some_and(StreetPicture::is_ground)
    }

    /// The street has no end, so what is not on the screen anymore cannot stay in the memory.
    #[test]
    fn what_is_not_seen_of_the_street_is_released() {
        let mut scene = TestScene::new();
        scene.show(1, NOON);
        let (before, lost) = (scene.of_the_street(), scene.lost_images());
        let pieces = |scene: &mut TestScene| scene.places(is_ground).len();
        let count = pieces(&mut scene);
        for _ in 0..12 {
            scene.scroll_by(Vec2::new(-300.0, -120.0));
            let kept = scene.of_the_street();
            let of_the_ground = kept.iter().filter(|picture| picture.is_ground()).count();
            assert_eq!(of_the_ground, pieces(&mut scene));
            assert!(of_the_ground <= count + 6);
            assert_eq!(scene.lost_images(), lost);
        }
        scene.scroll_by(Vec2::new(3600.0, 1440.0));
        assert_eq!(scene.of_the_street(), before);
        assert_eq!(scene.lost_images(), lost);
    }

    #[test]
    fn who_passed_is_released() {
        let mut scene = TestScene::new();
        scene.show(1, NOON);
        let empty = scene.of_the_street();
        let building = scene.app.world().resource::<LivingOffice>();
        let building = building.street.as_ref().unwrap().now.building;
        let way = StreetPlan::around(building).walkways[0];
        let walker = |frame: u8| {
            vec![Passer {
                kind: PasserKind::Walker(1),
                heading: way.heading,
                at: way.at(0),
                frame,
            }]
        };
        let images = |scene: &TestScene| scene.app.world().resource::<Assets<Image>>().len();
        let count = images(&scene);
        for frame in [0, 1, 2, 3, 0, 1] {
            scene.show_who_passes(walker(frame));
        }
        // The four pictures of the steps stay while there is somebody who uses them.
        assert_eq!(images(&scene), count + 4);
        scene.show_who_passes(Vec::new());
        assert_eq!((scene.of_the_street(), images(&scene)), (empty, count));
    }

    /// The next frame may be a second away, and until then nobody would see who asks for a permission.
    #[test]
    fn a_piece_is_seen_in_the_very_frame_in_which_it_comes() {
        let mut scene = TestScene::new();
        scene.show(1, NOON);
        for (implementers, time) in [(3, NOON), (3, DUSK), (1, DUSK), (6, NOON)] {
            let before = scene.pool().len();
            scene.prepare(implementers, time);
            scene.app.update();
            assert_eq!(
                scene.missing(),
                0,
                "with {before} pieces, and then {}",
                scene.pool().len()
            );
        }
    }

    /// Each material takes memory of its own, and pictures of two materials are not drawn together.
    #[test]
    fn pictures_that_look_the_same_have_one_material_and_no_old_one_is_kept() {
        let mut scene = TestScene::new();
        for (implementers, time) in [(3, NOON), (3, DUSK), (1, NOON)] {
            scene.show(implementers, time);
            let seen = scene.count_of_seen();
            let materials = scene.app.world().resource::<Assets<SpriteMeshMaterial>>();
            let looks: HashSet<Look> = materials
                .iter()
                .map(|(_, material)| Look::of(material))
                .collect();
            assert_eq!(materials.len(), looks.len());
            assert!(looks.len() < seen);
        }
    }

    #[test]
    fn each_frame_uses_the_same_pieces_and_hides_the_ones_that_are_left() {
        let mut scene = TestScene::new();
        scene.show(1, NOON);
        let (small, seen) = (scene.pool(), scene.count_of_seen());
        assert_eq!(small.len(), seen);

        scene.show(1, NOON);
        assert_eq!(scene.pool(), small);

        scene.show(3, NOON);
        let large = scene.pool();
        assert!(large.len() > small.len());
        assert_eq!(large[..small.len()], small);
        assert_eq!(scene.count_of_seen(), large.len());

        scene.show(1, NOON);
        assert_eq!(scene.pool(), large);
        assert_eq!(scene.count_of_seen(), seen);
    }
}
