//! The living office on the screen: the list of pictures of each frame, each one on a square of Bevy.
//!
//! There is no memory of what each square was: the first square gets the first picture of the list, and so on. A frame
//! writes only in the few that are different.
//!
//! They are not `Sprite`, which looks like the obvious choice: in Bevy 0.20 its shader puts each picture in the place of
//! another one on DirectX 12, which is what a computer without Vulkan uses (<https://github.com/bevyengine/bevy/issues/26509>).
//! A `Sprite` is a mesh with a material too, and the shader of `ColorMaterial` does not have the defect. Bevy also gives
//! the two to a new sprite in systems that no other one can be put before, so it would be seen only in the next frame,
//! which may be almost a second away.

use std::collections::{HashMap, HashSet};

use bevy::asset::{AssetEventSystems, RenderAssetUsages};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::erased_render_asset::prepare_erased_assets;
use bevy::render::render_asset::prepare_assets;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::texture::GpuImage;
use bevy::render::{Render, RenderApp};
use bevy::sprite_render::mark_2d_meshes_as_changed_if_their_materials_changed;
use bevy::window::PrimaryWindow;
use bevy_egui::EguiPostUpdateSet;
use bevy_egui::egui::{Pos2, Rect, pos2};

use super::living_office::LivingOffice;
use super::office_map::PixelSize;
use crate::office_life::{HORIZON, ViewOfTheStreet};
use crate::office_style::OfficeStyle;
use crate::pixel_art::{
    OfficeDrawing, Picture, PlacedPicture, SkyColors, StreetComposer, StreetPicture, sky_pictures,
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
        .init_resource::<PoolOfSquares>()
        .init_resource::<LastDrawing>()
        .add_systems(
            PostUpdate,
            show_pictures
                .after(EguiPostUpdateSet::EndPass)
                .before(TransformSystems::Propagate)
                // What is new in this frame has to be seen in this same frame: the next one may be seconds away.
                .before(mark_2d_meshes_as_changed_if_their_materials_changed::<ColorMaterial>)
                .before(AssetEventSystems),
        );
    // A program without a graphics card, such as a test, has no such part.
    if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
        render_app.configure_sets(
            Render,
            ImagesBeforeMaterials
                .after(prepare_assets::<GpuImage>)
                .before(prepare_erased_assets::<MeshMaterial2d<ColorMaterial>>),
        );
    }
}

/// Bevy leaves the order of the two open. A material that comes before its image waits for the next frame, and until then
/// its picture is missing. Nothing runs in this set: it is only a point between two systems of Bevy.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
struct ImagesBeforeMaterials;

/// The office of the last frame, which most of the time is the one of this frame too.
#[derive(Resource, Default)]
struct LastDrawing(OfficeDrawing);

/// What was already painted. Each picture is painted when it is seen for the first time.
#[derive(Resource, Default)]
struct PaintedPictures {
    /// Only one style is in the memory.
    style: OfficeStyle,
    /// `None` for one that has nothing to see.
    images: HashMap<Picture, Option<Painted>>,
}

struct Painted {
    image: Handle<Image>,
    size: (u32, u32),
    /// From its upper left corner.
    anchor: (i32, i32),
    /// One for each color with which it was seen in its last frame. Equal pictures, such as the tiles of the floor, share
    /// one: with one for each square, the window takes 100 MB more on DirectX 12. They stay as long as the image, so the
    /// next step of somebody who walks does not make one again.
    materials: HashMap<[u32; 4], KnownMaterial>,
}

struct KnownMaterial {
    material: Handle<ColorMaterial>,
    is_of_this_frame: bool,
}

impl Painted {
    fn material(
        &mut self,
        placed: &PlacedPicture,
        materials: &mut Assets<ColorMaterial>,
    ) -> Handle<ColorMaterial> {
        let [red, green, blue] = placed.light;
        let color = [red, green, blue, placed.opacity];
        let known = self
            .materials
            .entry(color.map(f32::to_bits))
            .or_insert_with(|| KnownMaterial {
                material: materials.add(ColorMaterial {
                    texture: Some(self.image.clone()),
                    color: Color::srgba(red, green, blue, placed.opacity),
                    ..default()
                }),
                is_of_this_frame: true,
            });
        known.is_of_this_frame = true;
        known.material.clone()
    }

    /// The colors of another hour, once the picture was seen with a new one.
    fn forget_old_materials(&mut self) {
        if self.materials.values().any(|known| known.is_of_this_frame) {
            self.materials.retain(|_, known| known.is_of_this_frame);
        }
        for known in self.materials.values_mut() {
            known.is_of_this_frame = false;
        }
    }
}

impl PaintedPictures {
    fn follow_style(&mut self, style: OfficeStyle) {
        if self.style != style {
            self.style = style;
            self.images.clear();
        }
    }

    fn get(&mut self, picture: Picture, images: &mut Assets<Image>) -> Option<&mut Painted> {
        let style = self.style;
        self.images
            .entry(picture)
            .or_insert_with(|| {
                let painted = picture.paint(style)?;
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
                    materials: HashMap::new(),
                })
            })
            .as_mut()
    }

    /// The skies of an hour, or of a height of the window, that is over: without this a day would leave hundreds of them
    /// in the memory. And what is not seen of the street, which has no end: it is painted again when it comes back.
    fn forget_what_is_over<'a>(&mut self, now: impl Iterator<Item = &'a PlacedPicture> + Clone) {
        let colors: HashSet<SkyColors> = now
            .clone()
            .filter_map(|placed| placed.picture.sky_colors())
            .collect();
        let street: HashSet<StreetPicture> = now
            .clone()
            .filter_map(|placed| of_the_street(placed.picture))
            .collect();
        let height = now.map(|placed| placed.picture).find_map(height_of_sky);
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

/// In the order of the drawing. It only grows, and the ones that a frame does not need are hidden.
#[derive(Resource, Default)]
struct PoolOfSquares(Vec<Entity>);

/// One unit on each side, to the right and down from its upper left corner. The transform gives it the size of a picture.
fn square_from_its_corner() -> Mesh {
    Mesh::from(Rectangle::new(1.0, 1.0)).translated_by(Vec3::new(0.5, -0.5, 0.0))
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
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut square: Local<Option<Handle<Mesh>>>,
    mut pool: ResMut<PoolOfSquares>,
    mut drawing: ResMut<LastDrawing>,
    mut composer: Local<StreetComposer>,
    mut squares: Query<(
        &mut MeshMaterial2d<ColorMaterial>,
        &mut Transform,
        &mut Visibility,
    )>,
) {
    let (Some(scene), Some(street), Some(seen)) =
        (&living.scene, &living.street, view.of_the_street())
    else {
        return;
    };
    painted.follow_style(living.style);
    let (height, corner_of_the_sky) = view.sky();
    let sky = sky_pictures(&scene.sky, (view.in_pixels(view.space.width()), height));
    let street = composer.pictures(street, &scene.sky, seen);
    let office = drawing.0.follow(scene, living.style);
    // The sky has its own place from which its positions count.
    let outside_and_inside = street
        .behind_the_office
        .iter()
        .chain(office)
        .chain(&street.before_the_office);
    painted.forget_what_is_over(sky.iter().chain(outside_and_inside.clone()));
    let pictures = sky
        .iter()
        .map(|placed| (placed, corner_of_the_sky))
        .chain(outside_and_inside.map(|placed| (placed, view.origin)));

    let square = square.get_or_insert_with(|| meshes.add(square_from_its_corner()));
    let units_of_a_pixel = view.units_of_a_pixel(&window);
    let units_of_a_point = units_of_a_pixel / view.pixel.points;
    let corner_of_window = Vec2::new(-window.width() / 2.0, window.height() / 2.0);
    let mut used = 0;
    for (placed, origin) in pictures {
        let Some(picture) = painted.get(placed.picture, &mut images) else {
            continue;
        };
        let material = MeshMaterial2d(picture.material(placed, &mut materials));
        let place = place_of(
            placed,
            picture,
            origin * units_of_a_point,
            units_of_a_pixel,
            corner_of_window,
            used,
        );
        if let Some(entity) = pool.0.get(used) {
            // Every one of the pool has the three.
            if let Ok((mut its_material, mut transform, mut visibility)) = squares.get_mut(*entity)
            {
                its_material.set_if_neq(material);
                transform.set_if_neq(place);
                visibility.set_if_neq(Visibility::Inherited);
            }
        } else {
            let entity = commands.spawn((
                Mesh2d(square.clone()),
                material,
                place,
                Visibility::default(),
                // Asking for each one whether it is on the screen costs more than drawing it.
                NoFrustumCulling,
            ));
            pool.0.push(entity.id());
        }
        used += 1;
    }
    for picture in painted.images.values_mut().flatten() {
        picture.forget_old_materials();
    }
    for entity in &pool.0[used..] {
        if let Ok((mut its_material, _, mut visibility)) = squares.get_mut(*entity) {
            visibility.set_if_neq(Visibility::Hidden);
            // Or an image of another hour or style would stay in the memory.
            its_material.set_if_neq(MeshMaterial2d::default());
        }
    }
}

/// Everything is in the units of Bevy. `origin` is from the upper left corner and down, and Bevy counts from the center and
/// up.
#[expect(
    clippy::cast_precision_loss,
    reason = "sizes and places in a window are small numbers"
)]
fn place_of(
    placed: &PlacedPicture,
    picture: &Painted,
    origin: Pos2,
    units_of_a_pixel: f32,
    corner_of_window: Vec2,
    order: usize,
) -> Transform {
    let left = (placed.at.0 - picture.anchor.0) as f32 * units_of_a_pixel + origin.x;
    let top = (placed.at.1 - picture.anchor.1) as f32 * units_of_a_pixel + origin.y;
    Transform::from_xyz(
        corner_of_window.x + left,
        corner_of_window.y - top,
        // The camera sees from -1000 to 1000, and the largest team has far less than 10,000 pictures.
        order as f32 * 0.01,
    )
    .with_scale(Vec3::new(
        picture.size.0 as f32 * units_of_a_pixel,
        picture.size.1 as f32 * units_of_a_pixel,
        1.0,
    ))
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use bevy::render::render_asset::RenderAssetPlugin;
    use bevy::shader::Shader;
    use bevy::sprite_render::ColorMaterialPlugin;
    use bevy_egui::egui::vec2;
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
                // What Bevy does with a picture, up to the graphics card.
                .add_plugins(ColorMaterialPlugin)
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

        /// How many squares the graphics card cannot draw, because they have no form or no picture yet.
        fn missing(&self) -> usize {
            let world = self.app.world();
            let materials = world.resource::<Assets<ColorMaterial>>();
            let is_missing = |entity: &&Entity| {
                let entity = world.entity(**entity);
                let material = entity.get::<MeshMaterial2d<ColorMaterial>>();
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
            let mut squares = self.app.world_mut().query::<(
                &MeshMaterial2d<ColorMaterial>,
                &Mesh2d,
                &Transform,
                &Visibility,
            )>();
            let materials = self.app.world().resource::<Assets<ColorMaterial>>();
            let meshes = self.app.world().resource::<Assets<Mesh>>();
            squares
                .iter(self.app.world())
                .filter(|(material, _, _, visibility)| {
                    **visibility != Visibility::Hidden && {
                        let texture = materials.get(&material.0).unwrap().texture.as_ref();
                        wanted.contains(&texture.unwrap().id())
                    }
                })
                .map(|(_, mesh, transform, _)| {
                    let corners = meshes
                        .get(&mesh.0)
                        .unwrap()
                        .attribute(Mesh::ATTRIBUTE_POSITION)
                        .unwrap()
                        .as_float3()
                        .unwrap();
                    let in_the_window: Vec<_> = corners
                        .iter()
                        .map(|corner| {
                            let at = transform.transform_point(Vec3::from(*corner));
                            pos2(middle.x + at.x, middle.y - at.y)
                        })
                        .collect();
                    Rect::from_points(&in_the_window)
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
            self.app.world().resource::<PoolOfSquares>().0.clone()
        }

        fn materials_in_use(&self) -> HashSet<AssetId<ColorMaterial>> {
            let materials = self.pool().into_iter().map(|entity| {
                let square = self.app.world().entity(entity);
                square.get::<MeshMaterial2d<ColorMaterial>>().unwrap().id()
            });
            // The one of a hidden square has no image.
            let of_nobody = Handle::default().id();
            materials
                .filter(|material| *material != of_nobody)
                .collect()
        }

        fn count_of_seen(&mut self) -> usize {
            let mut squares = self.app.world_mut().query::<(&Mesh2d, &Visibility)>();
            let squares = squares.iter(self.app.world());
            squares
                .filter(|(_, visibility)| **visibility != Visibility::Hidden)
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
    fn only_the_images_of_the_chosen_style_are_kept() {
        let mut scene = TestScene::new();
        scene.show(1, NOON);
        let of = |scene: &mut TestScene, style| {
            scene.app.world_mut().resource_mut::<LivingOffice>().style = style;
            scene.app.update();
            // Bevy lets a material go at the start of the next frame, and its image may go only in the one after.
            scene.app.update();
            scene.app.update();
            let images = scene.app.world().resource::<Assets<Image>>().len();
            (scene.others(), images)
        };
        let startup = of(&mut scene, OfficeStyle::Startup);
        let games = of(&mut scene, OfficeStyle::GamerStudio);
        assert!(games.1 < startup.1 * 3 / 2, "{} and {}", startup.1, games.1);
        let again = of(&mut scene, OfficeStyle::Startup);
        assert!(
            again.0.is_subset(&startup.0),
            "something of the studio of games is left"
        );
        assert!(again.1 <= startup.1, "{} and {}", startup.1, again.1);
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
    fn a_picture_is_seen_in_the_very_frame_in_which_it_comes() {
        let mut scene = TestScene::new();
        scene.show(1, NOON);
        for (implementers, time) in [(3, NOON), (3, DUSK), (1, DUSK), (6, NOON)] {
            let before = scene.pool().len();
            scene.prepare(implementers, time);
            scene.app.update();
            assert_eq!(
                scene.missing(),
                0,
                "with {before} squares, and then {}",
                scene.pool().len()
            );
        }
    }

    /// Without an order, Bevy may do the two in any one, and a run that goes well proves nothing. So this asks for the wrong
    /// one: Bevy has to refuse it.
    #[test]
    fn a_material_is_never_prepared_before_its_image() {
        #[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
        struct WrongOrder;

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<Mesh>()
            .init_asset::<Shader>();
        let mut render_app = SubApp::new();
        render_app.add_schedule(Render::base_schedule());
        app.insert_sub_app(RenderApp, render_app);
        app.add_plugins((
            RenderAssetPlugin::<GpuImage>::default(),
            ColorMaterialPlugin,
        ));
        add_pixel_scene(&mut app);
        app.finish();

        let world = app.sub_app_mut(RenderApp).world_mut();
        world.schedule_scope(Render, |world, frame| {
            frame.initialize(world).unwrap();
            let systems: Vec<_> = frame
                .systems()
                .unwrap()
                .map(|(_, system)| system.system_type())
                .collect();
            let image = IntoSystem::into_system(prepare_assets::<GpuImage>);
            let material =
                IntoSystem::into_system(prepare_erased_assets::<MeshMaterial2d<ColorMaterial>>);
            assert!(systems.contains(&image.system_type()));
            assert!(systems.contains(&material.system_type()));

            frame.configure_sets(
                WrongOrder
                    .after(prepare_erased_assets::<MeshMaterial2d<ColorMaterial>>)
                    .before(prepare_assets::<GpuImage>),
            );
            assert!(frame.initialize(world).is_err());
        });
    }

    /// On a computer without Vulkan the program uses DirectX 12, where the `Sprite` of Bevy 0.20 puts each picture in the
    /// place of another one. This keeps the scene from going back to it.
    #[test]
    fn no_picture_is_a_sprite_of_bevy_which_is_wrong_on_directx_12() {
        let mut scene = TestScene::new();
        scene.show(3, NOON);
        let pool = scene.pool();
        assert_ne!(pool, Vec::new());
        for entity in pool {
            let picture = scene.app.world().entity(entity);
            assert!(!picture.contains::<Sprite>());
            assert!(picture.contains::<Mesh2d>());
            assert!(picture.contains::<MeshMaterial2d<ColorMaterial>>());
        }
    }

    /// Each material takes memory of the graphics card, and most of the pictures are the same few.
    #[test]
    fn equal_pictures_share_a_material_and_the_ones_of_another_hour_are_released() {
        let mut scene = TestScene::new();
        for time_of_day in [NOON, DUSK, NOON] {
            scene.show(3, time_of_day);
            let used = scene.materials_in_use();
            assert!(used.len() < scene.count_of_seen());
            let materials = scene.app.world().resource::<Assets<ColorMaterial>>();
            let look_of = |material: &ColorMaterial| {
                let color = material.color.to_srgba().to_f32_array();
                // Bevy has one without an image, for who has none.
                let image = material.texture.as_ref()?.id();
                Some((image, color.map(f32::to_bits)))
            };
            let looks: Vec<_> = materials
                .iter()
                .filter_map(|(id, material)| Some((id, look_of(material)?)))
                .collect();
            let different: HashSet<_> = looks.iter().map(|(_, look)| look).collect();
            assert_eq!(different.len(), looks.len());
            // What is left of before is only of pictures that are not on the screen now.
            let seen: HashSet<_> = looks
                .iter()
                .filter(|(id, _)| used.contains(id))
                .map(|(_, (image, _))| image)
                .collect();
            for (id, (image, _)) in &looks {
                assert!(used.contains(id) || !seen.contains(image));
            }
        }
    }

    /// Making one again at each step takes time and new groups of the graphics card, up to 24 times a second.
    #[test]
    fn who_walks_gets_no_new_material_after_the_first_steps() {
        let mut scene = TestScene::new();
        scene.show(1, NOON);
        let building = scene.app.world().resource::<LivingOffice>();
        let building = building.street.as_ref().unwrap().now.building;
        let way = StreetPlan::around(building).walkways[0];
        let mut of_the_first_steps = HashSet::new();
        for step in 0..12_i32 {
            scene.show_who_passes(vec![Passer {
                kind: PasserKind::Walker(1),
                heading: way.heading,
                at: way.at(step * 6),
                frame: u8::try_from(step % 4).unwrap(),
            }]);
            let used = scene.materials_in_use();
            if step < 4 {
                of_the_first_steps.extend(used);
            } else {
                assert!(used.is_subset(&of_the_first_steps), "step {step}");
            }
        }
    }

    #[test]
    fn each_frame_uses_the_same_squares_and_hides_the_ones_that_are_left() {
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
