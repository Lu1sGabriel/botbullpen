//! The living office on the screen: the list of pictures of each frame, in the sprites of Bevy.
//!
//! There is no memory of what each sprite was: the first sprite gets the first picture of the list, and so on. A frame
//! writes only in the few that are different. What is out of the space gets no sprite: a large team costs only what is seen.

use std::collections::{HashMap, HashSet};

use bevy::asset::{AssetEventSystems, RenderAssetUsages};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::Anchor;
use bevy::window::PrimaryWindow;
use bevy_egui::EguiPostUpdateSet;
use bevy_egui::egui::{Pos2, Rect, pos2, vec2};
use botbullpen::orchestration::Role;

use super::living_office::LivingOffice;
use super::office_map::PixelSize;
use crate::office_life::Scene;
use crate::office_style::OfficeStyle;
use crate::pixel_art::{OfficeDrawing, Picture, PlacedPicture, SeenPart, SkyColors, sky_pictures};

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
        .init_resource::<PoolOfSprites>()
        .init_resource::<LastDrawing>()
        .add_systems(
            PostUpdate,
            show_pictures
                .after(EguiPostUpdateSet::EndPass)
                .before(TransformSystems::Propagate)
                // An image that is new in this frame has to be in this same frame: the next one may be seconds away.
                .before(AssetEventSystems),
        );
}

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

    /// The ones of an hour, or of a height of the window, that is over, and the ones of who is not seen anymore. Without
    /// this a day would leave hundreds of skies in the memory, and every pose of everybody who was ever in the office.
    fn forget_what_is_over<'a>(&mut self, now: impl Iterator<Item = &'a PlacedPicture> + Clone) {
        let colors: HashSet<SkyColors> = now
            .clone()
            .filter_map(|placed| placed.picture.sky_colors())
            .collect();
        let people: HashSet<Role> = now
            .clone()
            .filter_map(|placed| role_of(placed.picture))
            .collect();
        let height = now.map(|placed| placed.picture).find_map(height_of_sky);
        self.images.retain(|picture, _| {
            let is_of_now = picture
                .sky_colors()
                .is_none_or(|its_own| colors.contains(&its_own));
            is_of_now
                && height_of_sky(*picture).is_none_or(|its_own| Some(its_own) == height)
                && role_of(*picture).is_none_or(|role| people.contains(&role))
        });
    }
}

fn height_of_sky(picture: Picture) -> Option<u32> {
    match picture {
        Picture::Sky { height, .. } => Some(height),
        _ => None,
    }
}

/// Of whom the picture is.
fn role_of(picture: Picture) -> Option<Role> {
    match picture {
        Picture::Person { role, .. } | Picture::ScreenLightOnPerson { role, .. } => Some(role),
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
    mut drawing: ResMut<LastDrawing>,
    mut sprites: Query<(&mut Sprite, &mut Transform, &mut Visibility)>,
) {
    let Some(scene) = &living.scene else {
        return;
    };
    painted.follow_style(living.style);
    let sky = sky_of(scene, &view);
    let office = drawing.0.follow(scene, living.style, seen_part(&view));
    painted.forget_what_is_over(sky.iter().chain(office));
    // The sky stays still, and each of the two has the place from which its positions count.
    let pictures = sky
        .iter()
        .map(|placed| (placed, view.space.min))
        .chain(office.iter().map(|placed| (placed, view.origin)));

    let units_of_a_pixel = view.units_of_a_pixel(&window);
    let units_of_a_point = units_of_a_pixel / view.pixel.points;
    let corner_of_window = Vec2::new(-window.width() / 2.0, window.height() / 2.0);
    let space = view.space * units_of_a_point;
    let mut used = 0;
    for (placed, origin) in pictures {
        let Some(picture) = painted.get(placed.picture, &mut images) else {
            continue;
        };
        let place = place_in_the_window(
            placed,
            &picture,
            origin * units_of_a_point,
            units_of_a_pixel,
        );
        if !space.intersects(place) {
            continue;
        }
        let shown = shown(placed, &picture, place, corner_of_window, used);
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
                // This system already left out what is not on the screen.
                NoFrustumCulling,
            ));
            pool.0.push(entity.id());
        }
        used += 1;
    }
    for entity in &pool.0[used..] {
        if let Ok((mut sprite, _, mut visibility)) = sprites.get_mut(*entity) {
            visibility.set_if_neq(Visibility::Hidden);
            // Or an image of another hour or style would stay in the memory.
            if sprite.image != Handle::default() {
                sprite.image = Handle::default();
            }
        }
    }
}

fn seen_part(view: &OfficeView) -> SeenPart {
    let in_pixels = |point: Pos2| {
        let from_the_origin = (point - view.origin) / view.pixel.points;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a place in a window is a small number"
        )]
        let place = |length: f32| length.floor() as i32;
        (place(from_the_origin.x), place(from_the_origin.y))
    };
    SeenPart::around(in_pixels(view.space.min), in_pixels(view.space.max))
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

/// From its upper left corner, in the units of Bevy.
#[expect(
    clippy::cast_precision_loss,
    reason = "sizes and places in a window are small numbers"
)]
fn place_in_the_window(
    placed: &PlacedPicture,
    picture: &Painted,
    origin: Pos2,
    units_of_a_pixel: f32,
) -> Rect {
    let left = (placed.at.0 - picture.anchor.0) as f32 * units_of_a_pixel + origin.x;
    let top = (placed.at.1 - picture.anchor.1) as f32 * units_of_a_pixel + origin.y;
    let size = vec2(picture.size.0 as f32, picture.size.1 as f32) * units_of_a_pixel;
    Rect::from_min_size(pos2(left, top), size)
}

/// `place` is from the upper left corner of the window and down, and Bevy counts from the center and up.
#[expect(
    clippy::cast_precision_loss,
    reason = "the largest team has far less than 10,000 pictures"
)]
fn shown(
    placed: &PlacedPicture,
    picture: &Painted,
    place: Rect,
    corner_of_window: Vec2,
    order: usize,
) -> Shown {
    let [red, green, blue] = placed.light;
    Shown {
        sprite: Sprite {
            image: picture.image.clone(),
            color: Color::srgba(red, green, blue, placed.opacity),
            custom_size: Some(Vec2::new(place.width(), place.height())),
            ..default()
        },
        transform: Transform::from_xyz(
            corner_of_window.x + place.left(),
            corner_of_window.y - place.top(),
            // The camera sees from -1000 to 1000, and the largest team has far less than 10,000 pictures.
            order as f32 * 0.01,
        ),
    }
}

/// Only what [`shown`] fills in.
fn is_the_same(one: &Sprite, other: &Sprite) -> bool {
    one.image == other.image && one.color == other.color && one.custom_size == other.custom_size
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use jiff::civil::{Time, time};

    use super::*;
    use crate::office_life::{Moment, OfficeFacts, OfficeLife, Situation};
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
                .init_resource::<LivingOffice>()
                .init_resource::<PaintedPictures>()
                .init_resource::<PoolOfSprites>()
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
                },
            );
            self.app.world_mut().resource_mut::<LivingOffice>().scene = Some(scene);
            self.app.update();
            // Bevy lets an image go at the start of the next frame.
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
            let mut sprites = self
                .app
                .world_mut()
                .query::<(&Sprite, &Transform, &Visibility)>();
            sprites
                .iter(self.app.world())
                .filter(|(sprite, _, visibility)| {
                    **visibility != Visibility::Hidden && wanted.contains(&sprite.image.id())
                })
                .map(|(sprite, transform, _)| {
                    let at = transform.translation;
                    let size = sprite.custom_size.unwrap();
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
            self.app.world().resource::<PoolOfSprites>().0.clone()
        }

        fn count_of_seen(&mut self) -> usize {
            let mut sprites = self.app.world_mut().query::<(&Sprite, &Visibility)>();
            let sprites = sprites.iter(self.app.world());
            sprites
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
            scene.others().into_iter().filter_map(role_of).collect()
        };
        let everybody_works = |count| OfficeFacts {
            orchestrator: Situation::Working,
            implementers: vec![Situation::Working; count],
            reviewers: vec![Situation::Working],
            is_running: true,
            outcome: None,
            rejected_by: Vec::new(),
            has_less_movement: false,
        };
        scene.show_facts(everybody_works(3), NOON);
        assert!(who_is_painted(&scene).contains(&Role::Implementer(3)));

        scene.show_facts(everybody_works(1), NOON);
        let left = who_is_painted(&scene);
        assert!(left.contains(&Role::Implementer(1)));
        assert!(!left.contains(&Role::Implementer(3)), "{left:?}");
        assert_eq!(scene.lost_images(), 0);
    }

    #[test]
    fn only_the_images_of_the_chosen_style_are_kept() {
        let mut scene = TestScene::new();
        scene.show(1, NOON);
        let of = |scene: &mut TestScene, style| {
            scene.app.world_mut().resource_mut::<LivingOffice>().style = style;
            scene.app.update();
            // Bevy lets an image go at the start of the next frame.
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

    /// The office is dragged until one side of it is out of the space, and all of what is still seen is there.
    #[test]
    fn what_is_out_of_the_space_gets_no_sprite() {
        let mut scene = TestScene::new();
        let show_from = |scene: &mut TestScene, size, x| {
            let mut view = scene.app.world_mut().resource_mut::<OfficeView>();
            view.space = Rect::from_min_size(Pos2::ZERO, size);
            view.origin.x = x;
            scene.show(6, NOON);
            // The sun goes with the space, and not with the office.
            scene.places(|picture| {
                let is_in_the_sky = picture.sky_colors().is_some()
                    || matches!(picture, Picture::Sun | Picture::Moon | Picture::Stars);
                !is_in_the_sky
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

    #[test]
    fn each_frame_uses_the_same_sprites_and_hides_the_ones_that_are_left() {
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
