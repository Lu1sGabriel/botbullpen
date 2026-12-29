//! The living office on the screen: the list of pictures of each frame, each one on a square of Bevy.
//!
//! There is no memory of what each square was: the first square gets the first picture of the list, and so on. A frame
//! writes only in the few that are different. What is out of the space gets no square: a large team costs only what is seen.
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
use bevy_egui::egui::{Pos2, Rect, pos2, vec2};
use botbullpen::orchestration::Role;

use super::living_office::LivingOffice;
use super::office_map::PixelSize;
use crate::office_life::{HORIZON, Pose, SeenPart};
use crate::office_style::OfficeStyle;
use crate::pixel_art::{
    OfficeDrawing, PAIR, Picture, PlacedPicture, SkyColors, StreetComposer, StreetPicture,
    TeamLooks, sky_pictures,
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
    /// `None` before the first frame.
    pub(super) fn seen_part(&self) -> Option<SeenPart> {
        let seen = self.space.translate(-self.origin.to_vec2()) / self.pixel.points;
        if !seen.is_positive() {
            return None;
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a place in a window is far from the limits"
        )]
        let in_pairs = |corner: Pos2| (corner.x as i32, corner.y as i32);
        let (left, top) = in_pairs(seen.min.floor());
        let (right, bottom) = in_pairs(seen.max.ceil());
        Some(SeenPart {
            left,
            top,
            right,
            bottom,
        })
    }

    /// How high the sky is in pairs of pixels of the art, and where its upper left corner goes.
    fn sky(&self) -> (u32, Pos2) {
        #[expect(clippy::cast_precision_loss, reason = "it is a small number")]
        let horizon = self.origin.y + HORIZON as f32 * self.pixel.points;
        let height = self.in_pairs(horizon - self.top_of_the_sky);
        #[expect(clippy::cast_precision_loss, reason = "it is a small number")]
        let top = horizon - height as f32 * self.pixel.points;
        (height, pos2(self.space.left(), top))
    }

    fn in_pairs(&self, length: f32) -> u32 {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the size of a window is small, and never negative after `max`"
        )]
        let pairs = (length / self.pixel.points).ceil().max(0.0) as u32;
        pairs
    }

    /// How large a pair of pixels of the art is in the units of Bevy. They are not points of egui: a point also grows with
    /// the zoom of the user, and a unit only with the scale of the monitor.
    fn units_of_a_pair(&self, window: &Window) -> f32 {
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
    /// Only one style is in the memory, and one look of each person.
    style: OfficeStyle,
    looks: TeamLooks,
    /// The smallest size has its own pictures, with one pixel for each one of the window.
    is_at_half_the_size: bool,
    /// `None` for one that has nothing to see.
    images: HashMap<Picture, Option<Painted>>,
}

struct Painted {
    /// Of its image. Equal pictures, such as the tiles of the floor, share it: with one for each square, the window takes
    /// 100 MB more on DirectX 12. It stays as long as the image, so the next step of somebody who walks makes nothing.
    material: Handle<ColorMaterial>,
    /// In pixels of the art. The image has less of them while the picture is of the old size.
    size: (u32, u32),
    /// Where its upper left corner is when its anchor is at the center of the tile `(0, 0)`, also in pixels of the art.
    corner: (i32, i32),
}

impl PaintedPictures {
    fn follow(&mut self, style: OfficeStyle, looks: &TeamLooks, pixel: PixelSize) {
        let is_at_half_the_size = pixel.physical == 1;
        if (self.style, self.is_at_half_the_size) != (style, is_at_half_the_size)
            || self.looks != *looks
        {
            self.style = style;
            self.looks.clone_from(looks);
            self.is_at_half_the_size = is_at_half_the_size;
            self.images.clear();
        }
    }

    fn get(
        &mut self,
        picture: Picture,
        images: &mut Assets<Image>,
        materials: &mut Assets<ColorMaterial>,
    ) -> Option<&Painted> {
        let (style, is_at_half_the_size) = (self.style, self.is_at_half_the_size);
        let looks = &self.looks;
        self.images
            .entry(picture)
            .or_insert_with(|| {
                let mut painted = picture.paint_for(style, looks)?;
                if is_at_half_the_size {
                    painted = painted.at_half_the_size();
                }
                let (size, corner) = (painted.size(), painted.corner_at((0, 0)));
                let mut image = Image::new(
                    Extent3d {
                        width: painted.width,
                        height: painted.height,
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
                    material: materials.add(ColorMaterial {
                        texture: Some(images.add(image)),
                        ..default()
                    }),
                    size,
                    corner,
                })
            })
            .as_ref()
    }

    /// The skies of an hour, or of a height of the window, that is over: without this a day would leave hundreds of them
    /// in the memory. The poses that nobody has anymore: all the ones of somebody take some megabytes. And what is not seen
    /// of the street, which has no end. All of it is painted again when it comes back.
    fn forget_what_is_over<'a>(&mut self, now: impl Iterator<Item = &'a PlacedPicture> + Clone) {
        let colors: HashSet<SkyColors> = now
            .clone()
            .filter_map(|placed| placed.picture.sky_colors())
            .collect();
        let poses: HashSet<(Role, Pose)> = now
            .clone()
            .filter_map(|placed| pose_of(placed.picture))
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
                && pose_of(*picture).is_none_or(|pose| poses.contains(&pose))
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

/// Of whom the picture is, and what they do. The directions and the frames of one pose follow each other in no time.
fn pose_of(picture: Picture) -> Option<(Role, Pose)> {
    match picture {
        Picture::Person { role, pose, .. } => Some((role, pose)),
        Picture::ScreenLightOnPerson { role, .. } => Some((role, Pose::Typing)),
        _ => None,
    }
}

/// In the order of the drawing. It only grows, and the ones that a frame does not need are hidden.
#[derive(Resource, Default)]
struct PoolOfSquares(Vec<Entity>);

/// The squares of one frame, by the bits of the light. The light is in the square, and not in the material: there are very
/// few of them, and a room without light or another hour would need one more material for each picture.
type SharedSquares = HashMap<[u32; 4], Handle<Mesh>>;

/// What multiplies the colors of the picture. Bevy takes the color of a mesh as it is, without the curve of a screen.
fn light_of(placed: &PlacedPicture) -> [f32; 4] {
    let [red, green, blue] = placed.light;
    Color::srgba(red, green, blue, placed.opacity)
        .to_linear()
        .to_f32_array()
}

/// One unit on each side, to the right and down from its upper left corner. The transform gives it the size of a picture.
fn square_from_its_corner(light: [f32; 4]) -> Mesh {
    let square = Mesh::from(Rectangle::new(1.0, 1.0)).translated_by(Vec3::new(0.5, -0.5, 0.0));
    let corners = square.count_vertices();
    square.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![light; corners])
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
    mut squares_before: Local<SharedSquares>,
    mut pool: ResMut<PoolOfSquares>,
    mut drawing: ResMut<LastDrawing>,
    mut composer: Local<StreetComposer>,
    mut squares: Query<(
        &mut Mesh2d,
        &mut MeshMaterial2d<ColorMaterial>,
        &mut Transform,
        &mut Visibility,
    )>,
) {
    let (Some(scene), Some(street), Some(seen)) = (&living.scene, &living.street, view.seen_part())
    else {
        return;
    };
    painted.follow(living.style, &living.looks, view.pixel);
    let (height, corner_of_the_sky) = view.sky();
    let sky = sky_pictures(&scene.sky, (view.in_pairs(view.space.width()), height));
    let street = composer.pictures(street, &scene.sky, &scene.characters, seen);
    let office = drawing.0.follow(scene, living.style, seen);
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

    let units_of_a_pair = view.units_of_a_pair(&window);
    let units_of_a_point = units_of_a_pair / view.pixel.points;
    let corner_of_window = Vec2::new(-window.width() / 2.0, window.height() / 2.0);
    let space = view.space * units_of_a_point;
    let mut squares_now = SharedSquares::new();
    let mut used = 0;
    for (placed, origin) in pictures {
        let Some(picture) = painted.get(placed.picture, &mut images, &mut materials) else {
            continue;
        };
        let place =
            place_in_the_window(placed, picture, origin * units_of_a_point, units_of_a_pair);
        if !space.intersects(place) {
            continue;
        }
        let material = MeshMaterial2d(picture.material.clone());
        let light = light_of(placed);
        let bits = light.map(f32::to_bits);
        let of_the_last_frame = squares_before.remove(&bits);
        let square = squares_now.entry(bits).or_insert_with(|| {
            of_the_last_frame.unwrap_or_else(|| meshes.add(square_from_its_corner(light)))
        });
        let square = Mesh2d(square.clone());
        let transform = transform_of(place, corner_of_window, used);
        if let Some(entity) = pool.0.get(used) {
            // Every one of the pool has the four.
            if let Ok((mut its_square, mut its_material, mut its_transform, mut visibility)) =
                squares.get_mut(*entity)
            {
                its_square.set_if_neq(square);
                its_material.set_if_neq(material);
                its_transform.set_if_neq(transform);
                visibility.set_if_neq(Visibility::Inherited);
            }
        } else {
            let entity = commands.spawn((
                square,
                material,
                transform,
                Visibility::default(),
                // This system already left out what is not on the screen.
                NoFrustumCulling,
            ));
            pool.0.push(entity.id());
        }
        used += 1;
    }
    *squares_before = squares_now;
    for entity in &pool.0[used..] {
        if let Ok((mut its_square, mut its_material, _, mut visibility)) = squares.get_mut(*entity)
        {
            visibility.set_if_neq(Visibility::Hidden);
            its_square.set_if_neq(Mesh2d::default());
            // Or an image of another hour or style would stay in the memory.
            its_material.set_if_neq(MeshMaterial2d::default());
        }
    }
}

/// From its upper left corner, in the units of Bevy.
#[expect(
    clippy::cast_precision_loss,
    reason = "sizes and places in a window are small numbers"
)]
fn place_in_the_window(
    placed: &PlacedPicture,
    picture: &Painted,
    origin: Pos2,
    units_of_a_pair: f32,
) -> Rect {
    let units_of_a_pixel = units_of_a_pair / PAIR as f32;
    let left = (placed.at.0 * PAIR + picture.corner.0) as f32 * units_of_a_pixel + origin.x;
    let top = (placed.at.1 * PAIR + picture.corner.1) as f32 * units_of_a_pixel + origin.y;
    let size = vec2(picture.size.0 as f32, picture.size.1 as f32) * units_of_a_pixel;
    Rect::from_min_size(pos2(left, top), size)
}

/// `place` is from the upper left corner of the window and down, and Bevy counts from the center and up.
#[expect(
    clippy::cast_precision_loss,
    reason = "the largest team has far less than 10,000 pictures"
)]
fn transform_of(place: Rect, corner_of_window: Vec2, order: usize) -> Transform {
    Transform::from_xyz(
        corner_of_window.x + place.left(),
        corner_of_window.y - place.top(),
        // The camera sees from -1000 to 1000, and the largest team has far less than 10,000 pictures.
        order as f32 * 0.01,
    )
    .with_scale(Vec3::new(place.width(), place.height(), 1.0))
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use bevy::math::Vec2 as BevyVec2;
    use bevy::mesh::VertexAttributeValues;
    use bevy::render::render_asset::RenderAssetPlugin;
    use bevy::shader::Shader;
    use bevy::sprite_render::ColorMaterialPlugin;
    use jiff::civil::{Time, time};

    use super::*;
    use crate::office_life::{
        Moment, OfficeFacts, OfficeLife, Passer, PasserKind, Situation, StreetLife, StreetMoment,
        StreetPlan, building_outline,
    };
    use crate::office_state::OfficeState;
    use crate::pixel_art::PersonLook;
    use crate::pixel_art::PixelImage;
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
            self.show_facts(
                OfficeFacts::of(&OfficeState::new(settings), now),
                time_of_day,
            );
        }

        fn show_facts(&mut self, facts: OfficeFacts, time_of_day: Time) {
            let scene = OfficeLife::default().update(
                facts,
                &Moment {
                    now: Instant::now(),
                    time_of_day,
                    is_minimized: false,
                    is_stopped_for_now: false,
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
                .filter_map(|(_, painted)| Some(painted.as_ref()?.material.id()))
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
            let meshes = self.app.world().resource::<Assets<Mesh>>();
            squares
                .iter(self.app.world())
                .filter(|(material, _, _, visibility)| {
                    **visibility != Visibility::Hidden && wanted.contains(&material.0.id())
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

    /// People come and go all day, and each one has some hundreds of pictures.
    #[test]
    fn who_is_not_seen_anymore_leaves_no_picture_in_the_memory() {
        let mut scene = TestScene::new();
        let who_is_painted = |scene: &TestScene| -> HashSet<Role> {
            let poses = scene.others().into_iter().filter_map(pose_of);
            poses.map(|(role, _)| role).collect()
        };
        let everybody_works = |count| everybody_is(Situation::Working, count, 1);
        scene.show_facts(everybody_works(3), NOON);
        scene.draw();
        assert!(who_is_painted(&scene).contains(&Role::Implementer(3)));

        scene.show_facts(everybody_works(1), NOON);
        scene.draw();
        let left = who_is_painted(&scene);
        assert!(left.contains(&Role::Implementer(1)));
        assert!(!left.contains(&Role::Implementer(3)), "{left:?}");
        assert_eq!(scene.lost_images(), 0);
    }

    fn everybody_is(situation: Situation, implementers: usize, reviewers: usize) -> OfficeFacts {
        OfficeFacts {
            orchestrator: situation,
            implementers: vec![situation; implementers],
            reviewers: vec![situation; reviewers],
            is_running: true,
            outcome: None,
            rejected_by: Vec::new(),
            may_be_corrected: false,
            has_less_movement: false,
            has_balloons: true,
        }
    }

    /// Somebody has some megabytes of poses, and is in one of them.
    #[test]
    fn a_pose_that_nobody_has_anymore_leaves_the_memory() {
        let mut scene = TestScene::new();
        let mut view = scene.app.world_mut().resource_mut::<OfficeView>();
        view.space = Rect::from_min_size(Pos2::ZERO, vec2(2560.0, 1280.0));
        view.origin = pos2(1280.0, 200.0);
        let mut images = Vec::new();
        for situation in [
            Situation::Working,
            Situation::Waiting,
            Situation::Reading,
            Situation::Failed,
            Situation::Finished,
            Situation::OutOfWeeklyUsage,
            Situation::Working,
        ] {
            scene.show_facts(everybody_is(situation, 5, 4), NOON);
            scene.draw();
            let living = scene.app.world().resource::<LivingOffice>();
            let characters = &living.scene.as_ref().unwrap().characters;
            let now: HashSet<_> = characters.iter().map(|who| (who.role, who.pose)).collect();
            for picture in scene.others() {
                if let Picture::Person { role, pose, .. } = picture {
                    assert!(now.contains(&(role, pose)), "{situation:?}: {picture:?}");
                }
            }
            let is_person = |picture: &Picture| matches!(picture, Picture::Person { .. });
            images.push(scene.others().into_iter().filter(is_person).count());
        }
        assert_eq!(scene.lost_images(), 0);
        assert_eq!(images[0], images[images.len() - 1], "{images:?}");
    }

    /// There each pixel of the window has four of the art, and one of them alone would show only pieces of a line.
    #[test]
    fn at_the_smallest_size_a_person_has_one_pixel_for_each_one_of_the_window() {
        let mut scene = TestScene::new();
        let mut size_of_people = |physical: u32| {
            let mut view = scene.app.world_mut().resource_mut::<OfficeView>();
            view.pixel = PixelSize {
                physical,
                points: 1.0,
            };
            scene.show(3, NOON);
            assert_eq!(scene.lost_images(), 0);
            let world = scene.app.world();
            let painted = world.resource::<PaintedPictures>();
            let materials = world.resource::<Assets<ColorMaterial>>();
            let images = world.resource::<Assets<Image>>();
            let mut sizes = Vec::new();
            for (picture, painted) in &painted.images {
                if let (Picture::Person { .. }, Some(painted)) = (picture, painted) {
                    let material = materials.get(&painted.material).unwrap();
                    let image = images.get(material.texture.as_ref().unwrap()).unwrap();
                    sizes.push((painted.size, painted.corner, image.size()));
                }
            }
            assert_ne!(sizes, []);
            sizes
        };
        for (size, corner, image) in size_of_people(1) {
            assert_eq!(size, (image.x * 2, image.y * 2));
            // Or each pixel of the window would show two halves.
            assert_eq!((corner.0 % PAIR, corner.1 % PAIR), (0, 0));
        }
        for physical in [2, 3] {
            for (size, _, image) in size_of_people(physical) {
                assert_eq!(size, (image.x, image.y));
            }
        }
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

    /// Somebody with another look is painted again, and nothing of the one before stays in the memory.
    #[test]
    fn a_look_that_the_user_chose_is_seen_and_the_one_before_is_released() {
        let mut scene = TestScene::new();
        scene.show(1, NOON);
        let of = |scene: &mut TestScene, looks: TeamLooks| {
            scene.app.world_mut().resource_mut::<LivingOffice>().looks = looks;
            for _ in 0..3 {
                scene.app.update();
            }
            let painted = scene.app.world().resource::<PaintedPictures>();
            let is_of_the_orchestrator = |picture: &Picture| {
                pose_of(*picture).is_some_and(|(role, _)| role == Role::Orchestrator)
            };
            let materials: HashSet<_> = painted
                .images
                .iter()
                .filter(|(picture, _)| is_of_the_orchestrator(picture))
                .filter_map(|(_, painted)| Some(painted.as_ref()?.material.id()))
                .collect();
            let images = scene.app.world().resource::<Assets<Image>>().len();
            (materials, images)
        };
        let before = of(&mut scene, TeamLooks::default());
        let mut looks = TeamLooks::default();
        looks.choose(
            Role::Orchestrator,
            PersonLook::by_chance(Role::Orchestrator, 3),
        );
        let after = of(&mut scene, looks);
        assert_ne!(before.0, HashSet::new());
        assert!(before.0.is_disjoint(&after.0));
        assert_eq!(before.1, after.1);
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
                let Some(corner) = corners.first() else {
                    assert_ne!(
                        x, 500.0,
                        "{case}: the corner is in the middle of the window"
                    );
                    continue;
                };
                let from_the_origin = (corner.min - origin) * scale / 3.0;
                let expected = *place_of_the_corner.get_or_insert(from_the_origin);
                assert!((from_the_origin - expected).length() < 0.01, "{case}");
            }
        }
    }

    /// A panel that comes makes the space narrower in each frame, and the moon and the clouds go to the side. On another
    /// place of the grid of the office, their pixels would change in each frame at an odd size.
    #[test]
    fn the_sky_moves_by_whole_pairs_while_a_panel_comes() {
        let night = time(2, 30, 0, 0);
        let corner = pos2(0.0, 56.0);
        for physical in 2_u8..=5 {
            let pair = f32::from(physical);
            let mut scene = TestScene::new();
            let mut lefts_of_the_moon = Vec::new();
            for width in [1024.0, 910.4, 817.3, 744.7, 573.0] {
                let mut view = scene.app.world_mut().resource_mut::<OfficeView>();
                *view = OfficeView {
                    space: Rect::from_min_size(corner, vec2(width, 480.0)),
                    pixel: PixelSize {
                        physical: physical.into(),
                        points: pair,
                    },
                    origin: corner + vec2(150.0, 90.0) * pair,
                    top_of_the_sky: corner.y,
                };
                scene.show(1, night);
                let moon = scene.places(|picture| picture == Picture::Moon);
                assert_eq!(moon.len(), 1);
                lefts_of_the_moon.push(moon[0].left());
                let sky = scene.places(|picture| {
                    picture.sky_colors().is_some()
                        || matches!(picture, Picture::Moon | Picture::Stars)
                });
                for place in sky {
                    let pairs = (place.min - corner) / pair;
                    let far = (pairs - pairs.round()).abs().max_elem();
                    assert!(far < 0.01, "{place} with {physical} in {width}");
                }
            }
            let goes_left = |lefts: &[f32]| lefts[1] < lefts[0];
            assert!(lefts_of_the_moon.windows(2).all(goes_left));
        }
    }

    /// What a drawing of today and one with the double of the pixels take on the window. This is what lets the art be drawn
    /// again one picture at a time.
    #[test]
    fn a_picture_of_the_old_size_has_each_pixel_doubled_beside_a_new_one() {
        let tile = |width, height, anchor, enlarged| PixelImage {
            width,
            height,
            anchor,
            rgba: vec![255; (width * height * 4) as usize],
            enlarged,
        };
        let old = tile(32, 16, (16, 8), 2);
        let new = tile(64, 32, (32, 16), 1);
        for (units_of_a_pair, scale) in [(2.0, 1.0), (3.0, 1.5), (4.0, 2.0)] {
            let place = |image: &PixelImage, at| {
                let placed = PlacedPicture {
                    picture: Picture::Doormat,
                    at,
                    light: [1.0; 3],
                    opacity: 1.0,
                };
                let painted = Painted {
                    material: Handle::default(),
                    size: image.size(),
                    corner: image.corner_at((0, 0)),
                };
                place_in_the_window(&placed, &painted, pos2(100.0, 50.0), units_of_a_pair)
            };
            let first = place(&old, (0, 0));
            assert_eq!(first, place(&new, (0, 0)), "{scale}");
            assert_eq!(first.min, pos2(100.0 - 32.0 * scale, 50.0 - 16.0 * scale));
            assert_eq!(first.size(), vec2(64.0, 32.0) * scale);
            // The next tile to the right starts where this one ends.
            assert_eq!(place(&new, (32, 0)).left_top(), first.right_top());
        }
    }

    /// Of the pictures that are on the screen in one moment, each one once.
    fn megabytes_on_the_screen(implementers: usize, reviewers: usize, size: BevyVec2) -> f64 {
        let mut scene = TestScene::new();
        let mut view = scene.app.world_mut().resource_mut::<OfficeView>();
        view.space = Rect::from_min_size(Pos2::ZERO, vec2(size.x, size.y));
        view.origin = pos2(size.x / 2.0, 200.0);
        scene.show_facts(
            everybody_is(Situation::Working, implementers, reviewers),
            // The lamps are on, and give light to the floor and the street.
            time(22, 0, 0, 0),
        );
        scene.draw();
        let used = scene.materials_in_use();
        let materials = scene.app.world().resource::<Assets<ColorMaterial>>();
        let images = scene.app.world().resource::<Assets<Image>>();
        let bytes: u32 = used
            .into_iter()
            .map(|material| {
                let texture = materials.get(material).unwrap().texture.as_ref().unwrap();
                let size = images.get(texture).unwrap().size();
                size.x * size.y * 4
            })
            .sum();
        f64::from(bytes) / f64::from(1 << 20)
    }

    /// A picture with the double of the pixels takes four times the memory, and the redraw is done one by one: this is where
    /// it is seen that one of them, such as a piece of the ground, became too large.
    #[test]
    fn the_pictures_on_the_screen_at_one_time_take_little_memory() {
        const MOST: f64 = 20.0;
        for size in [BevyVec2::new(1920.0, 850.0), BevyVec2::new(2560.0, 1280.0)] {
            for (implementers, reviewers) in [(1, 2), (5, 4), (25, 25), (50, 50)] {
                let megabytes = megabytes_on_the_screen(implementers, reviewers, size);
                println!("1+{implementers}+{reviewers} in {size}: {megabytes:.2} MB");
                assert!(
                    megabytes < MOST,
                    "1+{implementers}+{reviewers}: {megabytes} MB"
                );
            }
        }
    }

    /// The office is dragged until one side of it is out of the space, and all of what is still seen is there.
    #[test]
    fn what_is_out_of_the_space_gets_no_square() {
        let mut scene = TestScene::new();
        let show_from = |scene: &mut TestScene, size, x| {
            let mut view = scene.app.world_mut().resource_mut::<OfficeView>();
            view.space = Rect::from_min_size(Pos2::ZERO, size);
            view.origin.x = x;
            scene.show(6, NOON);
            // The sun goes with the space, and the street has no end.
            scene.places(|picture| {
                let is_outside = picture.sky_colors().is_some()
                    || of_the_street(picture).is_some()
                    || matches!(picture, Picture::Sun | Picture::Moon | Picture::Stars);
                !is_outside
            })
        };
        let everything = vec2(6000.0, 3000.0);
        let all = show_from(&mut scene, everything, 3000.0);
        let small = vec2(1024.0, 492.0);
        for x in [-900.0, 500.0, 1400.0] {
            let expected = all
                .iter()
                .map(|place| place.translate(vec2(x - 3000.0, 0.0)))
                .filter(|place| place.intersects(Rect::from_min_size(Pos2::ZERO, small)))
                .count();
            let seen = show_from(&mut scene, small, x).len();
            assert_eq!(seen, expected, "{x}");
            assert!(
                0 < seen && seen < all.len() * 3 / 4,
                "{seen} of {}",
                all.len()
            );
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
            let painted = scene.app.world().resource::<PaintedPictures>();
            let count = painted.images.values().flatten().count();
            let materials = scene.app.world().resource::<Assets<ColorMaterial>>();
            let images: HashSet<_> = materials
                .iter()
                // Bevy has one without an image, for who has none.
                .filter_map(|(_, material)| Some(material.texture.as_ref()?.id()))
                .collect();
            assert_eq!(images.len(), count);
            assert!(materials.len() <= count + 1, "two materials for one image");
        }
    }

    /// Also of a room where nobody is, which has the same furniture as the others with less light.
    #[test]
    fn each_light_has_one_square_that_everybody_shares() {
        let half = PlacedPicture {
            picture: Picture::Sun,
            at: (0, 0),
            light: [0.5; 3],
            opacity: 1.0,
        };
        // Half of the light of a screen is 21% of the light that the shader multiplies.
        assert!((light_of(&half)[0] - 0.214).abs() < 0.001);

        let mut scene = TestScene::new();
        let mut lights_of_the_hour = |time_of_day| -> HashSet<[u32; 4]> {
            scene.show(3, time_of_day);
            let meshes = scene.app.world().resource::<Assets<Mesh>>();
            let lights: Vec<_> = meshes
                .iter()
                .map(|(_, mesh)| match mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
                    Some(VertexAttributeValues::Float32x4(corners)) => {
                        let corners: HashSet<_> = corners
                            .iter()
                            .map(|corner| corner.map(f32::to_bits))
                            .collect();
                        assert_eq!(corners.len(), 1);
                        corners.into_iter().next().unwrap()
                    }
                    other => panic!("{other:?}"),
                })
                .collect();
            assert!((3..40).contains(&lights.len()), "{}", lights.len());
            let different: HashSet<_> = lights.iter().copied().collect();
            assert_eq!(different.len(), lights.len());
            different
        };
        let at_noon = lights_of_the_hour(NOON);
        assert_ne!(lights_of_the_hour(DUSK), at_noon);
        // Nothing is left of the other hour.
        assert_eq!(lights_of_the_hour(NOON), at_noon);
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
