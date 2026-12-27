//! The living office on the screen: the list of pictures of each frame, each one on a square of Bevy.
//!
//! There is no memory of what each square was: the first square gets the first picture of the list, and so on. A frame
//! writes only in the few that are different.
//!
//! They are not `Sprite`, which looks like the obvious choice: in Bevy 0.20 its shader puts each picture in the place of
//! another one on DirectX 12, which is what a computer without Vulkan uses (<https://github.com/bevyengine/bevy/issues/26509>).
//! A `Sprite` is a mesh with a material too, and the shader of `ColorMaterial` does not have the defect.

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
use bevy::window::PrimaryWindow;
use bevy_egui::EguiPostUpdateSet;
use bevy_egui::egui::{Pos2, Rect};

use super::living_office::LivingOffice;
use super::office_map::PixelSize;
use crate::office_life::Scene;
use crate::office_style::OfficeStyle;
use crate::pixel_art::{OfficeDrawing, Picture, PlacedPicture, SkyColors, sky_pictures};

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

impl OfficeView {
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
                // An image that is new in this frame has to be in this same frame: the next one may be seconds away.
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

#[derive(Clone)]
struct Painted {
    image: Handle<Image>,
    size: (u32, u32),
    /// From its upper left corner.
    anchor: (i32, i32),
}

impl PaintedPictures {
    fn follow_style(&mut self, style: OfficeStyle) {
        if self.style != style {
            self.style = style;
            self.images.clear();
        }
    }

    fn get(&mut self, picture: Picture, images: &mut Assets<Image>) -> Option<Painted> {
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
                })
            })
            .clone()
    }

    /// The ones of an hour, or of a height of the window, that is over. Without this a day would leave hundreds of
    /// skies in the memory.
    fn forget_other_skies<'a>(&mut self, now: impl Iterator<Item = &'a PlacedPicture> + Clone) {
        let colors: HashSet<SkyColors> = now
            .clone()
            .filter_map(|placed| placed.picture.sky_colors())
            .collect();
        let height = now.map(|placed| placed.picture).find_map(height_of_sky);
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
struct PoolOfSquares(Vec<Entity>);

/// The materials of one frame, by the image and the bits of the colour. Equal pictures, such as the tiles of the floor,
/// share one: with one for each picture, the window takes 100 MB more on DirectX 12.
type SharedMaterials = HashMap<(AssetId<Image>, [u32; 4]), Handle<ColorMaterial>>;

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
    mut materials_before: Local<SharedMaterials>,
    mut pool: ResMut<PoolOfSquares>,
    mut drawing: ResMut<LastDrawing>,
    mut squares: Query<(
        &mut MeshMaterial2d<ColorMaterial>,
        &mut Transform,
        &mut Visibility,
    )>,
) {
    let Some(scene) = &living.scene else {
        return;
    };
    painted.follow_style(living.style);
    let sky = sky_of(scene, &view);
    let office = drawing.0.follow(scene, living.style);
    painted.forget_other_skies(sky.iter().chain(office));
    // The sky stays still, and each of the two has the place from which its positions count.
    let pictures = sky
        .iter()
        .map(|placed| (placed, view.space.min))
        .chain(office.iter().map(|placed| (placed, view.origin)));

    let square = square.get_or_insert_with(|| meshes.add(square_from_its_corner()));
    let units_of_a_pixel = view.units_of_a_pixel(&window);
    let units_of_a_point = units_of_a_pixel / view.pixel.points;
    let corner_of_window = Vec2::new(-window.width() / 2.0, window.height() / 2.0);
    let mut materials_now = SharedMaterials::new();
    let mut used = 0;
    for (placed, origin) in pictures {
        let Some(picture) = painted.get(placed.picture, &mut images) else {
            continue;
        };
        let material = MeshMaterial2d(shared_material(
            placed,
            &picture,
            &mut materials_now,
            &mut materials_before,
            &mut materials,
        ));
        let place = place_of(
            placed,
            &picture,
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
    *materials_before = materials_now;
    for entity in &pool.0[used..] {
        if let Ok((mut its_material, _, mut visibility)) = squares.get_mut(*entity) {
            visibility.set_if_neq(Visibility::Hidden);
            // Or an image of another hour or style would stay in the memory.
            its_material.set_if_neq(MeshMaterial2d::default());
        }
    }
}

/// One that this frame or the last one already has, or a new one.
fn shared_material(
    placed: &PlacedPicture,
    picture: &Painted,
    now: &mut SharedMaterials,
    before: &mut SharedMaterials,
    materials: &mut Assets<ColorMaterial>,
) -> Handle<ColorMaterial> {
    let [red, green, blue] = placed.light;
    let color = [red, green, blue, placed.opacity];
    let key = (picture.image.id(), color.map(f32::to_bits));
    now.entry(key)
        .or_insert_with(|| {
            before.remove(&key).unwrap_or_else(|| {
                materials.add(ColorMaterial {
                    texture: Some(picture.image.clone()),
                    color: Color::srgba(red, green, blue, placed.opacity),
                    ..default()
                })
            })
        })
        .clone()
}

fn sky_of(scene: &Scene, view: &OfficeView) -> Vec<PlacedPicture> {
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
    sky_pictures(&scene.sky, size)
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
    use bevy::sprite_render::ColorMaterialPlugin;
    use bevy_egui::egui::{pos2, vec2};
    use jiff::civil::{Time, time};

    use super::*;
    use crate::office_life::{Moment, OfficeFacts, OfficeLife};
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
                .init_asset::<ColorMaterial>()
                .init_resource::<LivingOffice>()
                .init_resource::<PaintedPictures>()
                .init_resource::<PoolOfSquares>()
                .init_resource::<LastDrawing>()
                .insert_resource(OfficeView {
                    space: Rect::from_min_size(Pos2::ZERO, vec2(1024.0, 492.0)),
                    pixel: PixelSize {
                        physical: 2,
                        points: 2.0,
                    },
                    origin: pos2(500.0, 200.0),
                })
                .add_systems(Update, show_pictures);
            app.world_mut().spawn((Window::default(), PrimaryWindow));
            Self { app }
        }

        fn show(&mut self, implementers: usize, time_of_day: Time) {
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
            self.app.world_mut().resource_mut::<LivingOffice>().scene = Some(scene);
            self.app.update();
            // Bevy lets a material go at the start of the next frame, and its image may go only in the one after.
            self.app.update();
            self.app.update();
        }

        fn make_the_window_higher(&mut self) {
            let mut view = self.app.world_mut().resource_mut::<OfficeView>();
            view.space.max.y += 100.0;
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

        /// Of the pictures of the office, which are kept.
        fn others(&self) -> HashSet<Picture> {
            let painted = self.app.world().resource::<PaintedPictures>();
            let pictures = painted.images.keys().copied();
            pictures
                .filter(|picture| picture.sky_colors().is_none())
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
                };
                scene.show(1, NOON);
                let case = format!("zoom {zoom}, scale {scale}, {width}, {x}");

                let skies = scene.places(|picture| height_of_sky(picture).is_some());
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
    fn equal_pictures_share_a_material_and_the_ones_that_no_square_uses_are_released() {
        let mut scene = TestScene::new();
        for time_of_day in [NOON, DUSK, NOON] {
            scene.show(3, time_of_day);
            let used: HashSet<_> = scene
                .pool()
                .into_iter()
                .map(|entity| {
                    let square = scene.app.world().entity(entity);
                    square.get::<MeshMaterial2d<ColorMaterial>>().unwrap().id()
                })
                // The one of a hidden square, which has no image.
                .filter(|material| *material != Handle::default().id())
                .collect();
            let materials = scene.app.world().resource::<Assets<ColorMaterial>>();
            assert_eq!(materials.len(), used.len());
            let different: HashSet<_> = materials
                .iter()
                .map(|(_, material)| {
                    let color = material.color.to_srgba().to_f32_array();
                    let image = material.texture.as_ref().unwrap().id();
                    (image, color.map(f32::to_bits))
                })
                .collect();
            assert_eq!(different.len(), used.len());
            assert!(used.len() < scene.count_of_seen());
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
