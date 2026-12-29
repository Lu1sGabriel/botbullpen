//! Shows the office where a pixel of the art is not a whole number of pixels of the monitor, as when a pair of them gets
//! three. The camera draws the scene with one pixel for each one of the art, and [`SharpPixels`] enlarges it before egui
//! draws: a pixel of the monitor that is over two of the art gets a part of each. Without it some pixels of the art would
//! be twice as large as the ones beside them.
//!
//! Nothing new takes memory in the graphics card: Bevy already gives each camera two textures of the size of the window,
//! one to read and one to write. A second camera with an image of its own took 15 MB more on DirectX 12.
//!
//! Where it is a whole number, or where a whole pair has only one pixel of the monitor, the camera sees the squares of
//! [`pixel_scene`](super::pixel_scene) as they are.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use bevy::asset::uuid_handle;
use bevy::camera::CameraUpdateSystems;
use bevy::core_pipeline::fullscreen_material::{
    FullscreenMaterial, FullscreenMaterialPipelineId, FullscreenMaterialPlugin,
};
use bevy::core_pipeline::{Core2d, Core2dSystems};
use bevy::ecs::schedule::{ScheduleConfigs, ScheduleLabel};
use bevy::ecs::system::BoxedSystem;
use bevy::prelude::*;
use bevy::render::extract_component::ExtractComponent;
use bevy::render::render_resource::{PipelineCache, ShaderType};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::shader::{Shader, ShaderRef};
use bevy::window::PrimaryWindow;
use bevy_egui::EguiPostUpdateSet;
use bevy_egui::render::egui_pass;

use super::pixel_scene::OfficeView;
use super::window_rules::Wake;
use crate::pixel_art::PAIR;

/// It calls `wake` when the shader is ready, because the window sleeps when nothing happens.
pub(super) fn add_enlarged_office(app: &mut App, wake: Wake) {
    let shader_is_ready = ShaderIsReady::default();
    app.add_plugins(FullscreenMaterialPlugin::<SharpPixels>::default())
        .insert_resource(shader_is_ready.clone())
        .add_systems(
            PostUpdate,
            choose_what_the_camera_sees
                // When it is known where the office is in this frame.
                .after(EguiPostUpdateSet::EndPass)
                .before(TransformSystems::Propagate)
                .before(CameraUpdateSystems),
        );
    // A program without a graphics card, such as a test, may have neither.
    if let Some(mut shaders) = app.world_mut().get_resource_mut::<Assets<Shader>>() {
        let source = include_str!("sharp_pixels.wgsl");
        // It only refuses a handle that is not fixed, and this one is.
        let _ = shaders.insert(&SHADER, Shader::from_wgsl(source, "sharp_pixels.wgsl"));
    }
    if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
        let tell_when_it_is_ready =
            move |used: Query<&FullscreenMaterialPipelineId<SharpPixels>>,
                  pipelines: Res<PipelineCache>| {
                let is_ready = used
                    .iter()
                    .any(|pipeline| pipelines.get_render_pipeline(pipeline.0).is_some());
                if is_ready && !shader_is_ready.0.swap(true, Ordering::Relaxed) {
                    wake();
                }
            };
        render_app.add_systems(Render, tell_when_it_is_ready.in_set(RenderSystems::Cleanup));
    }
}

const SHADER: Handle<Shader> = uuid_handle!("8c1f3d5e-2a47-4b69-9d0c-71e5a3b8f264");

/// Bevy compiles it in another thread, and leaves it out of the frame until then. The office would be small in the corner
/// of the window.
#[derive(Resource, Clone, Default)]
struct ShaderIsReady(Arc<AtomicBool>);

/// The camera of the window has it only while the office needs it.
#[derive(Component, ExtractComponent, ShaderType, Debug, Clone, Copy, Default, PartialEq)]
#[extract_app(RenderApp)]
pub(super) struct SharpPixels {
    /// Of the space of the office, in pixels of the monitor from the corner of the window. It is whole.
    corner: Vec2,
    /// How many pixels of the monitor each one of the art gets, on each side.
    enlarged: f32,
}

impl FullscreenMaterial for SharpPixels {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn schedule() -> impl ScheduleLabel + Clone {
        Core2d
    }

    fn schedule_configs(system: ScheduleConfigs<BoxedSystem>) -> ScheduleConfigs<BoxedSystem> {
        // The texts and the panels are already of the size of the monitor.
        system
            .in_set(Core2dSystems::EarlyPostProcess)
            .before(egui_pass)
    }
}

impl SharpPixels {
    /// What the camera shows is not changed.
    const AS_IT_IS: Self = Self {
        corner: Vec2::ZERO,
        enlarged: 1.0,
    };

    /// `None` when there is no need of it.
    fn of(view: &OfficeView, is_ready: bool) -> Option<Self> {
        if view.pixel.is_drawn_directly() || !view.space.is_positive() {
            return None;
        }
        if !is_ready {
            // Bevy compiles it only when a camera has it.
            return Some(Self::AS_IT_IS);
        }
        #[expect(clippy::cast_precision_loss, reason = "they are small numbers")]
        let enlarged = view.pixel.physical as f32 / PAIR as f32;
        // The same grid of the office and the sky (`put_in_the_street`): each pixel of the camera is one of the art.
        let corner = view.pixel.first_pixel_of(view.space);
        Some(Self {
            corner: Vec2::new(corner.x, corner.y),
            enlarged,
        })
    }

    /// Where the camera is to have the corner of the space in the corner of the window, with the scene made smaller.
    fn place_of_the_camera(self, window: &Window) -> Vec2 {
        let from_the_middle = window.size() * (self.enlarged - 1.0) / 2.0;
        let place = self.corner / window.scale_factor() + from_the_middle;
        Vec2::new(place.x, -place.y)
    }
}

fn choose_what_the_camera_sees(
    mut commands: Commands,
    view: Res<OfficeView>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<
        (
            Entity,
            &mut Transform,
            &mut Projection,
            Option<&SharpPixels>,
        ),
        With<Camera2d>,
    >,
    shader_is_ready: Res<ShaderIsReady>,
) {
    let (camera, mut place, mut projection, current) = camera.into_inner();
    let wanted = SharpPixels::of(&view, shader_is_ready.0.load(Ordering::Relaxed));
    let seen = wanted.unwrap_or(SharpPixels::AS_IT_IS);
    let moved = Transform::from_translation(seen.place_of_the_camera(&window).extend(0.0));
    place.set_if_neq(moved);
    // Only a real change, or Bevy would do its sums again in each frame.
    #[expect(clippy::float_cmp, reason = "the same size gives the same number")]
    if let Projection::Orthographic(seen_now) = projection.bypass_change_detection()
        && seen_now.scale != seen.enlarged
    {
        seen_now.scale = seen.enlarged;
        projection.set_changed();
    }
    if current != wanted.as_ref() {
        match wanted {
            Some(sharp) => commands.entity(camera).insert(sharp),
            None => commands.entity(camera).remove::<SharpPixels>(),
        };
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, channel};
    use std::time::Instant;

    use bevy::asset::RenderAssetUsages;
    use bevy::camera::RenderTarget;
    use bevy::camera::visibility::NoFrustumCulling;
    use bevy::core_pipeline::fullscreen_material::fullscreen_material_system;
    use bevy::image::ImageSampler;
    use bevy::render::gpu_readback::{Readback, ReadbackComplete};
    use bevy::render::render_resource::{
        Extent3d, PollType, TextureDimension, TextureFormat, TextureUsages,
    };
    use bevy::render::renderer::RenderDevice;
    use bevy::window::WindowResolution;
    use bevy_egui::EguiPlugin;
    use bevy_egui::egui::{Pos2, Rect, pos2, vec2};

    use super::*;
    use crate::screen::office_map::PixelSize;
    use crate::screen::renderer_without_a_window::{
        AppAloneWithTheDriver, DEADLINE, app_that_draws_in_an_image,
    };

    fn view_with(physical: u8, space: Rect) -> OfficeView {
        OfficeView {
            space,
            pixel: PixelSize {
                physical: physical.into(),
                points: physical.into(),
            },
            origin: Pos2::ZERO,
            top_of_the_sky: 0.0,
        }
    }

    fn window_of(width: u32, height: u32) -> Window {
        Window {
            resolution: WindowResolution::new(width, height),
            ..default()
        }
    }

    fn nobody_sleeps() -> Wake {
        Arc::new(|| {})
    }

    /// Without a graphics card: only what the camera sees.
    struct TestWindow {
        app: App,
    }

    impl TestWindow {
        fn new() -> Self {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, AssetPlugin::default()))
                .init_asset::<Shader>()
                .init_resource::<OfficeView>();
            add_enlarged_office(&mut app, nobody_sleeps());
            app.world_mut().spawn((window_of(900, 600), PrimaryWindow));
            app.world_mut().spawn((Camera2d, Msaa::Off));
            Self { app }
        }

        fn finish_the_shader(&mut self) {
            let ready = self.app.world().resource::<ShaderIsReady>();
            ready.0.store(true, Ordering::Relaxed);
        }

        /// The place of the camera, how much it sees and what it has.
        fn seen_with(&mut self, physical: u8) -> (Vec2, f32, Option<SharpPixels>) {
            let space = Rect::from_min_size(pos2(0.0, 40.0), vec2(900.0, 500.0));
            self.app.insert_resource(view_with(physical, space));
            self.app.update();
            let world = self.app.world_mut();
            let mut cameras = world.query::<(&Transform, &Projection, Option<&SharpPixels>)>();
            let (place, projection, sharp) = cameras.single(world).unwrap();
            let Projection::Orthographic(projection) = projection else {
                panic!("{projection:?}");
            };
            (
                place.translation.truncate(),
                projection.scale,
                sharp.copied(),
            )
        }
    }

    #[test]
    fn the_camera_sees_something_else_only_where_the_office_is_enlarged() {
        let mut window = TestWindow::new();
        window.finish_the_shader();
        for (physical, enlarged) in [
            (1, None),
            (2, None),
            (3, Some(1.5)),
            (4, None),
            (5, Some(2.5)),
            (6, None),
        ] {
            let (place, scale, sharp) = window.seen_with(physical);
            let Some(enlarged) = enlarged else {
                assert_eq!((place, scale, sharp), (Vec2::ZERO, 1.0, None), "{physical}");
                continue;
            };
            let corner = Vec2::new(0.0, 40.0);
            assert_eq!(sharp, Some(SharpPixels { corner, enlarged }));
            assert_eq!(scale, enlarged);
            // What was in the corner of the space is now in the corner of the window.
            let half = Vec2::new(900.0, 600.0) * enlarged / 2.0;
            assert_eq!(
                place + half * Vec2::new(-1.0, 1.0),
                Vec2::new(-450.0, 260.0)
            );
        }
    }

    /// The scene as it is has pixels of two sizes, and a small office in the corner would be much worse.
    #[test]
    fn nothing_changes_until_the_shader_is_ready() {
        let mut window = TestWindow::new();
        let waiting = (Vec2::ZERO, 1.0, Some(SharpPixels::AS_IT_IS));
        assert_eq!(window.seen_with(3), waiting);
        window.finish_the_shader();
        assert_eq!(window.seen_with(3).1, 1.5);
    }

    const SIDE_OF_THE_WINDOW: u32 = 64;
    /// Of the drawn art, in its pixels. With 1.5 pixels of the monitor in each one it is larger than the window.
    const SIDE_OF_THE_ART: u32 = 48;

    /// Light and dark side by side, with no order.
    fn tone_of_the_art(x: u32, y: u32) -> u8 {
        u8::try_from((x * 97 + y * 57 + x * y * 31) % 256).unwrap()
    }

    /// What the real renderer shows in each frame, with one picture where the office would be. Before that the office has an
    /// even size, as when the window becomes larger: everything but the shader is ready.
    fn frames_with(physical: u8, corner_of_the_space: Pos2) -> Vec<Vec<[u8; 4]>> {
        let mut app = app_that_draws_in_an_image();
        let (sender, wakes) = channel();
        let wake: Wake = Arc::new(move || {
            // Nobody listens when the test ended.
            let _ = sender.send(());
        });
        add_enlarged_office(&mut app, wake);
        let sent = image_of_the_window(&mut app);
        put_the_art(&mut app, physical, corner_of_the_space);
        let space = app.world().resource::<OfficeView>().space;
        app.insert_resource(view_with(2, space));
        app.finish();
        app.cleanup();
        draw_until_it_is_ready(&mut app, false);
        // Only what comes from now on counts.
        sent.try_iter().for_each(drop);

        app.insert_resource(view_with(physical, space));
        let needs_the_shader = !physical.is_multiple_of(2);
        draw_until_it_is_ready(&mut app, needs_the_shader);
        let times = wakes.try_iter().count();
        assert_eq!(
            times,
            usize::from(needs_the_shader),
            "times it woke the window"
        );
        sent.try_iter().collect()
    }

    fn draw_until_it_is_ready(app: &mut AppAloneWithTheDriver, needs_the_shader: bool) {
        let start = Instant::now();
        let mut after_it_is_ready = 0;
        // What is read comes a few frames later.
        while after_it_is_ready < 5 {
            assert!(start.elapsed() < DEADLINE, "nothing is ever drawn");
            app.update();
            let rendered = app.sub_app(RenderApp).world();
            // Without it the frames are asked for faster than they are drawn, and none comes in time.
            let until_it_is_drawn = PollType::wait_indefinitely();
            let device = rendered.resource::<RenderDevice>();
            device.poll(until_it_is_drawn).unwrap();
            let pipelines = rendered.resource::<PipelineCache>();
            let is_waiting = pipelines.waiting_pipelines().next().is_some();
            let is_ready = &app.world().resource::<ShaderIsReady>().0;
            if !is_waiting && is_ready.load(Ordering::Relaxed) == needs_the_shader {
                after_it_is_ready += 1;
            }
        }
    }

    /// Gives what the camera of the window drew in each frame.
    fn image_of_the_window(app: &mut AppAloneWithTheDriver) -> Receiver<Vec<[u8; 4]>> {
        let world = app.world_mut();
        world.spawn((
            window_of(SIDE_OF_THE_WINDOW, SIDE_OF_THE_WINDOW),
            PrimaryWindow,
        ));
        let mut others = world.query_filtered::<Entity, With<Sprite>>();
        let other = others.single(world).unwrap();
        world.despawn(other);
        let mut cameras = world.query::<&RenderTarget>();
        let target = cameras.single(world).unwrap().as_image().unwrap().clone();
        let mut images = world.resource_mut::<Assets<Image>>();
        images.get_mut(&target).unwrap().texture_descriptor.usage |= TextureUsages::COPY_SRC;
        let (sender, sent) = channel();
        world
            .spawn(Readback::texture(target))
            .observe(move |drawn: On<ReadbackComplete>| {
                // Nobody listens when the test ended.
                let _ = sender.send(drawn.data.as_chunks::<4>().0.to_vec());
            });
        sent
    }

    fn put_the_art(app: &mut AppAloneWithTheDriver, physical: u8, corner: Pos2) {
        #[expect(clippy::cast_precision_loss, reason = "it is a small number")]
        let side = SIDE_OF_THE_WINDOW as f32;
        let space = Rect::from_min_max(corner, pos2(side, side));
        app.insert_resource(view_with(physical, space));
        let points = (0..SIDE_OF_THE_ART)
            .flat_map(|y| (0..SIDE_OF_THE_ART).map(move |x| (x, y)))
            .flat_map(|(x, y)| [tone_of_the_art(x, y), 128, 0, 255])
            .collect();
        let mut art = Image::new(
            Extent3d {
                width: SIDE_OF_THE_ART,
                height: SIDE_OF_THE_ART,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            points,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        );
        art.sampler = ImageSampler::nearest();
        #[expect(clippy::cast_precision_loss, reason = "it is a small number")]
        let enlarged = SIDE_OF_THE_ART as f32 * f32::from(physical) / 2.0;
        let world = app.world_mut();
        let texture = world.resource_mut::<Assets<Image>>().add(art);
        let mut materials = world.resource_mut::<Assets<ColorMaterial>>();
        let material = materials.add(ColorMaterial::from(texture));
        let square = Rectangle::new(1.0, 1.0);
        let mesh = world.resource_mut::<Assets<Mesh>>().add(square);
        let middle = Vec2::new(
            corner.x + enlarged / 2.0 - side / 2.0,
            side / 2.0 - corner.y - enlarged / 2.0,
        );
        world.spawn((
            Mesh2d(mesh),
            MeshMaterial2d(material),
            Transform::from_translation(middle.extend(0.0)).with_scale(Vec3::splat(enlarged)),
            NoFrustumCulling,
        ));
    }

    /// The colors are mixed as light, and not as the numbers of a file.
    fn half_of_each(four: [u8; 4]) -> f32 {
        let light: f32 = four
            .map(|tone| Color::srgb_u8(tone, 0, 0).to_linear().red)
            .iter()
            .sum();
        Color::linear_rgb(light / 4.0, 0.0, 0.0).to_srgba().red * 255.0
    }

    /// Of three pixels of the monitor over two of the art, two have one color of the art and the other is half of each. At
    /// the corner of the space, which is not the one of the window, the first one has a whole color.
    #[test]
    fn a_pixel_of_the_monitor_gets_what_is_below_it_and_nothing_else() {
        let (left, top) = (5, 11);
        let frames = frames_with(3, pos2(5.0, 11.0));
        let drawn = frames.last().unwrap();
        for y in top..SIDE_OF_THE_WINDOW {
            for x in left..SIDE_OF_THE_WINDOW {
                let below = |at: u32| [at * 2 / 3, (at * 2 + 1) / 3];
                let ([a, b], [c, d]) = (below(x - left), below(y - top));
                let expected = half_of_each(
                    [(a, c), (b, c), (a, d), (b, d)].map(|(x, y)| tone_of_the_art(x, y)),
                );
                let [red, green, _, opacity] = drawn[(y * SIDE_OF_THE_WINDOW + x) as usize];
                let far = (f32::from(red) - expected).abs();
                assert!(far <= 1.0, "{red} and not {expected} at {x}, {y}");
                assert_eq!((green, opacity), (128, 255));
            }
        }
    }

    /// The art goes past the end of the window, and only while it is made smaller there is nothing in the last pixel.
    #[test]
    fn no_frame_shows_the_office_before_it_is_enlarged() {
        let frames = frames_with(3, Pos2::ZERO);
        assert_ne!(frames.len(), 0, "nothing was drawn");
        for frame in &frames {
            let [_, green, _, _] = frame[frame.len() - 1];
            assert_eq!(green, 128, "a small office in the corner");
        }
    }

    #[test]
    fn a_whole_number_of_pixels_is_shown_as_the_camera_sees_it() {
        let frames = frames_with(4, Pos2::ZERO);
        for (index, pixel) in (0..).zip(frames.last().unwrap()) {
            let (x, y) = (index % SIDE_OF_THE_WINDOW, index / SIDE_OF_THE_WINDOW);
            assert_eq!(
                *pixel,
                [tone_of_the_art(x / 2, y / 2), 128, 0, 255],
                "{x}, {y}"
            );
        }
    }

    /// In the other order the texts and the panels would be enlarged too. So this asks for the wrong one: Bevy has to
    /// refuse it.
    #[test]
    fn the_office_is_enlarged_before_egui_draws() {
        #[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
        struct WrongOrder;

        let mut app = app_that_draws_in_an_image();
        app.add_plugins(EguiPlugin::default());
        add_enlarged_office(&mut app, nobody_sleeps());
        app.finish();
        let world = app.sub_app_mut(RenderApp).world_mut();
        world.schedule_scope(Core2d, |world, frame| {
            frame.initialize(world).unwrap();
            frame.configure_sets(
                WrongOrder
                    .after(egui_pass)
                    .before(fullscreen_material_system::<SharpPixels>),
            );
            assert!(frame.initialize(world).is_err());
        });
    }
}
