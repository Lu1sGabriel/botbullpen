//! What a click means after the zoom or the scale of the monitor changed, and the mouse did not move.
//!
//! The defect would be in how `bevy_egui` turns the messages of the window into the events of egui, so here its plugin
//! is the real one, and the messages arrive as `winit` sends them. A place of the mouse is always in pixels of the
//! monitor: that is what stays the same when everything else changes.

use std::collections::HashMap;

use bevy::a11y::AccessibilityPlugin;
use bevy::camera::RenderTargetInfo;
use bevy::input::keyboard::{Key as KeyOfBevy, KeyboardInput};
use bevy::input::mouse::{MouseButtonInput, MouseScrollUnit, MouseWheel};
use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::input::{ButtonState, InputPlugin};
use bevy::math::DVec2;
use bevy::shader::Shader;
use bevy::window::{CursorEntered, CursorLeft, CursorMoved, WindowEvent};
use bevy_egui::egui::TextStyle;
use bevy_egui::input::EguiContextPointerPosition;
use bevy_egui::{EguiContext, EguiFullOutput, EguiPostUpdateSet};

use super::permission_card::Asked;
use super::*;
use crate::permission_queue::LEAST_TIME_ON_SCREEN;
use crate::screen::drawn_screen::LEAST_WINDOW;
use crate::screen::lettering::title_font;
use crate::screen::theme::{PANEL_SLIDES, TITLE_SIZE};

const WHO: Role = Role::Orchestrator;
const BUTTONS: [&str; 2] = [texts::DENY, texts::ALLOW];

/// What the last frame drew, in pixels of the monitor.
#[derive(Resource, Default)]
struct OnTheMonitor(HashMap<&'static str, bevy::math::Rect>);

/// The whole program without a monitor: only what `winit` and the camera of Bevy would do is done here.
struct WindowWithAMouse {
    window: TestWindow,
}

impl WindowWithAMouse {
    fn new() -> Self {
        let mut window = TestWindow::new(0);
        window.office().change_reduce_motion(true);
        let app = &mut window.app;
        app.add_plugins((
            WindowPlugin {
                primary_window: None,
                ..WindowPlugin::default()
            },
            AssetPlugin::default(),
            AccessibilityPlugin,
            InputPlugin,
        ))
        .init_asset::<Image>()
        .init_asset::<Shader>()
        .add_plugins(EguiPlugin::default())
        .init_resource::<OnTheMonitor>()
        .init_resource::<OfficeView>()
        .insert_resource(tokens(ActualTheme::Light, true))
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn(Camera2d);
        })
        .add_systems(
            PostUpdate,
            (
                see.after(EguiPostUpdateSet::EndPass)
                    .before(EguiPostUpdateSet::ProcessOutput),
                measure_the_camera.after(EguiPostUpdateSet::PostProcessOutput),
            ),
        );
        add_drawing(app);
        let mut window = Self { window };
        window.resize(LEAST_WINDOW.x, LEAST_WINDOW.y, 1.0);
        window.frames(3);
        window.window.start();
        window.frames(2);
        window
    }

    fn of_bevy(&mut self) -> Mut<'_, Window> {
        let window = self.window.window;
        self.window.app.world_mut().get_mut(window).unwrap()
    }

    /// With the plugin of the program that chooses the theme.
    fn with_the_theme() -> Self {
        let mut window = Self::new();
        window.window.app.add_systems(Update, choose_theme);
        window
    }

    /// The logical size, as in the smallest window, and the scale of the monitor. On Windows both arrive together.
    fn resize(&mut self, width: f32, height: f32, scale: f32) {
        let mut window = self.of_bevy();
        window.resolution.set_scale_factor(scale);
        window.resolution.set(width, height);
    }

    /// Windows gives this size to a minimized window. The scale stays.
    fn minimize(&mut self) {
        self.of_bevy().resolution.set_physical_resolution(0, 0);
        self.frames(2);
    }

    fn frames(&mut self, count: usize) {
        for _ in 0..count {
            self.window.frame();
        }
    }

    /// Both as `winit` does: the message by itself, and then in the order of everything that happened.
    fn send<M: Message + Clone>(&mut self, message: M, in_order: fn(M) -> WindowEvent) {
        let world = self.window.app.world_mut();
        world.write_message(message.clone());
        world.write_message(in_order(message));
    }

    /// It draws nothing yet.
    fn move_to(&mut self, pixel: Vec2) {
        let window = self.window.window;
        let mut of_bevy = self.of_bevy();
        of_bevy.set_physical_cursor_position(Some(DVec2::from(pixel)));
        let position = pixel / of_bevy.scale_factor();
        let moved = CursorMoved {
            window,
            position,
            delta: None,
        };
        self.send(moved, WindowEvent::CursorMoved);
    }

    /// Something covers the window there, such as a notification of the system.
    fn cover_the_mouse(&mut self) {
        let window = self.window.window;
        self.of_bevy().set_physical_cursor_position(None);
        self.send(CursorLeft { window }, WindowEvent::CursorLeft);
        self.frames(1);
    }

    /// `winit` only sends a movement if the place is not the last one, so there is none.
    fn uncover_the_mouse(&mut self) {
        let window = self.window.window;
        self.send(CursorEntered { window }, WindowEvent::CursorEntered);
        self.frames(1);
    }

    fn touch(&mut self, pixel: Vec2, phase: TouchPhase) {
        let window = self.window.window;
        let touch = TouchInput {
            phase,
            position: pixel / self.of_bevy().scale_factor(),
            window,
            force: None,
            id: 1,
        };
        self.send(touch, WindowEvent::TouchInput);
    }

    fn place_that_egui_knows(&mut self) -> Option<egui::Pos2> {
        self.egui().input(|input| input.pointer.latest_pos())
    }

    /// The one that `bevy_egui` gives to a click, in points.
    fn kept_place(&mut self) -> Vec2 {
        let world = self.window.app.world_mut();
        let mut kept = world.query::<&EguiContextPointerPosition>();
        let place = kept.single(world).unwrap().position;
        Vec2::new(place.x, place.y)
    }

    fn button(&mut self, state: ButtonState) {
        let button = MouseButtonInput {
            button: MouseButton::Left,
            state,
            window: self.window.window,
        };
        self.send(button, WindowEvent::MouseButtonInput);
    }

    /// Without moving the mouse.
    fn click(&mut self) {
        self.button(ButtonState::Pressed);
        self.frames(1);
        self.button(ButtonState::Released);
        self.frames(2);
    }

    fn key(&mut self, logical_key: KeyOfBevy, key_code: KeyCode, state: ButtonState) {
        let key = KeyboardInput {
            key_code,
            logical_key,
            state,
            text: None,
            repeat: false,
            window: self.window.window,
        };
        self.send(key, WindowEvent::KeyboardInput);
    }

    /// Ctrl and `+` or `-`. It draws nothing yet.
    fn press_zoom(&mut self, is_larger: bool) {
        let (letter, code) = if is_larger {
            ("+", KeyCode::NumpadAdd)
        } else {
            ("-", KeyCode::NumpadSubtract)
        };
        for state in [ButtonState::Pressed, ButtonState::Released] {
            if state.is_pressed() {
                self.key(KeyOfBevy::Control, KeyCode::ControlLeft, state);
            }
            self.key(KeyOfBevy::Character(letter.into()), code, state);
        }
    }

    fn release_control(&mut self) {
        self.key(
            KeyOfBevy::Control,
            KeyCode::ControlLeft,
            ButtonState::Released,
        );
        self.frames(1);
    }

    fn zoom_to(&mut self, wanted: f32) {
        for _ in 0..20 {
            let zoom = self.zoom_factor();
            if (zoom - wanted).abs() < 0.01 {
                break;
            }
            self.press_zoom(zoom < wanted);
            self.frames(2);
        }
        self.release_control();
        assert!((self.zoom_factor() - wanted).abs() < 0.01);
    }

    fn egui(&mut self) -> egui::Context {
        let world = self.window.app.world_mut();
        let mut contexts = world.query::<&mut EguiContext>();
        contexts.single_mut(world).unwrap().get_mut().clone()
    }

    fn zoom_factor(&mut self) -> f32 {
        self.egui().zoom_factor()
    }

    /// Where it is, in pixels of the monitor.
    #[track_caller]
    fn place_of(&self, name: &'static str) -> bevy::math::Rect {
        let places = &self.window.app.world().resource::<OnTheMonitor>().0;
        *places.get(name).unwrap()
    }

    fn ask(&mut self) -> Asked {
        let (request, asked) = Asked::with("Bash", "rm a.txt");
        self.window
            .office()
            .receive(BridgeEvent::Run(RunEvent::Agent {
                role: WHO,
                event: AgentEvent::Permission(request),
            }));
        self.frames(3);
        asked
    }

    fn wait(&mut self) {
        thread::sleep(LEAST_TIME_ON_SCREEN + Duration::from_millis(20));
        self.frames(2);
    }

    fn can_allow(&mut self) -> bool {
        self.window.can_allow()
    }
}

/// `camera_system` needs the renderer. It also runs after the pass of egui.
fn measure_the_camera(window: Single<&Window>, mut cameras: Query<&mut Camera>) {
    for mut camera in &mut cameras {
        camera.computed.target_info = Some(RenderTargetInfo {
            physical_size: window.physical_size(),
            scale_factor: window.scale_factor(),
        });
    }
}

fn see(contexts: Query<&EguiFullOutput>, mut seen: ResMut<OnTheMonitor>) {
    for output in contexts.iter().filter_map(|output| output.0.as_ref()) {
        let drawn = Drawn::of(output);
        let pixels = output.pixels_per_point;
        seen.0.clear();
        for name in [texts::DENY, texts::ALLOW, texts::STOP_ALL, texts::SETTINGS] {
            // The words of a button, and what is inside of its frame.
            if let Some(words) = drawn.place_of(name) {
                let min = Vec2::new(words.min.x, words.min.y) * pixels;
                let max = Vec2::new(words.max.x, words.max.y) * pixels;
                seen.0
                    .insert(name, bevy::math::Rect::from_corners(min, max));
            }
        }
    }
}

/// The places where the mouse is wrong after the change if its place is not corrected, and the ones where it is right.
fn places_around_the_buttons(window: &WindowWithAMouse) -> Vec<Vec2> {
    let [deny, allow] = BUTTONS.map(|name| window.place_of(name));
    // The two buttons have the same size, and their words do not.
    let between = (deny.center() + allow.center()) / 2.0;
    vec![
        deny.center(),
        allow.center(),
        Vec2::new(between.x, deny.center().y),
        Vec2::new(deny.center().x, deny.min.y - 60.0),
        Vec2::new(allow.center().x, allow.min.y - 60.0),
    ]
}

/// The user clicks where a button is now, whatever was there before.
#[test]
fn after_a_zoom_a_click_counts_where_the_mouse_is() {
    for (before, after) in [(1.0, 1.2), (1.2, 1.0), (1.0, 0.8)] {
        let mut probe = WindowWithAMouse::new();
        let _asked = probe.ask();
        probe.zoom_to(after);
        let places = places_around_the_buttons(&probe);
        for (index, place) in places.into_iter().enumerate() {
            let mut window = WindowWithAMouse::new();
            window.zoom_to(before);
            let asked = window.ask();
            window.move_to(place);
            window.frames(1);
            window.zoom_to(after);
            window.wait();
            assert!(window.can_allow());
            window.click();
            let case = format!("{before} to {after}, place {index}");
            match index {
                0 => assert_eq!(asked.answer(), Some(Decision::Deny), "{case}"),
                1 => assert_eq!(asked.answer(), Some(Decision::Allow), "{case}"),
                _ => assert_eq!(asked.answer(), None, "{case}"),
            }
        }
    }
}

/// Where the mouse has to be for its old place, in the new measure, to be over "Permitir".
fn trap(window: &WindowWithAMouse, before: f32, after: f32) -> Vec2 {
    window.place_of(texts::ALLOW).center() * before / after
}

#[test]
fn a_click_outside_of_allow_never_allows_after_a_zoom() {
    for (before, after) in [(1.0, 1.2), (1.0, 1.1), (1.1, 1.0), (1.0, 0.9)] {
        let mut probe = WindowWithAMouse::new();
        let _asked = probe.ask();
        probe.zoom_to(after);
        let trap = trap(&probe, before, after);

        let mut window = WindowWithAMouse::new();
        window.zoom_to(before);
        let asked = window.ask();
        window.move_to(trap);
        window.frames(1);
        window.zoom_to(after);
        window.wait();
        window.click();
        assert_ne!(
            asked.answer(),
            Some(Decision::Allow),
            "{before} to {after}, at {trap}"
        );
    }
}

/// The monitor of a laptop and one beside it: the window goes to the other one with the keyboard.
#[test]
fn after_another_scale_of_the_monitor_a_click_counts_where_the_mouse_is() {
    for (before, after) in [(1.0, 1.5), (1.5, 1.0)] {
        let mut probe = WindowWithAMouse::new();
        probe.resize(LEAST_WINDOW.x, LEAST_WINDOW.y, after);
        let _asked = probe.ask();
        for (index, place) in places_around_the_buttons(&probe).into_iter().enumerate() {
            let mut window = WindowWithAMouse::new();
            window.resize(LEAST_WINDOW.x, LEAST_WINDOW.y, before);
            let asked = window.ask();
            window.move_to(place);
            window.frames(1);
            window.resize(LEAST_WINDOW.x, LEAST_WINDOW.y, after);
            // egui has the right size only in the third one, and then the time of the request starts.
            window.frames(5);
            window.wait();
            assert!(window.can_allow());
            window.click();
            let case = format!("{before} to {after}, place {index}");
            match index {
                0 => assert_eq!(asked.answer(), Some(Decision::Deny), "{case}"),
                1 => assert_eq!(asked.answer(), Some(Decision::Allow), "{case}"),
                _ => assert_eq!(asked.answer(), None, "{case}"),
            }
        }
    }
}

/// `bevy_egui` keeps a movement of that frame already in the new measure, and egui only has it in the next one.
#[test]
fn a_mouse_that_moves_together_with_the_new_scale_clicks_where_it_is() {
    for (before, after) in [(1.0, 1.5), (1.5, 1.0)] {
        let mut probe = WindowWithAMouse::new();
        probe.resize(LEAST_WINDOW.x, LEAST_WINDOW.y, after);
        let _asked = probe.ask();
        let place = probe.place_of(texts::DENY).center();

        let mut window = WindowWithAMouse::new();
        window.resize(LEAST_WINDOW.x, LEAST_WINDOW.y, before);
        window.frames(5);
        let asked = window.ask();
        window.resize(LEAST_WINDOW.x, LEAST_WINDOW.y, after);
        window.move_to(place);
        window.frames(5);
        window.click();
        let case = format!("{before} to {after}");
        assert_eq!(asked.answer(), Some(Decision::Deny), "{case}");
    }
}

/// The window does not know where the mouse is during the change, and nothing tells it later.
#[test]
fn a_mouse_that_was_covered_during_the_change_still_clicks_where_it_is() {
    for (name, answer) in [
        (texts::DENY, Decision::Deny),
        (texts::ALLOW, Decision::Allow),
    ] {
        // The place has to be inside of the window before and after.
        for (zoom, before, is_covered_at_once) in [
            (1.2, 1.0, false),
            (1.2, 1.0, true),
            (1.0, 1.5, false),
            (1.0, 1.5, true),
        ] {
            let mut probe = WindowWithAMouse::new();
            let _asked = probe.ask();
            probe.zoom_to(zoom);
            let place = probe.place_of(name).center();

            let mut window = WindowWithAMouse::new();
            window.resize(LEAST_WINDOW.x, LEAST_WINDOW.y, before);
            window.frames(5);
            let asked = window.ask();
            window.move_to(place);
            if !is_covered_at_once {
                window.frames(1);
            }
            window.cover_the_mouse();
            window.zoom_to(zoom);
            window.resize(LEAST_WINDOW.x, LEAST_WINDOW.y, 1.0);
            window.frames(5);
            window.uncover_the_mouse();
            window.wait();
            window.click();
            let case = format!("{name}, {zoom}, {before}, {is_covered_at_once}");
            assert_eq!(asked.answer(), Some(answer), "{case}");
        }
    }
}

/// The user saw the buttons before the zoom, so what is judged is where they were.
#[test]
fn a_zoom_and_a_click_in_one_frame() {
    for is_larger in [true, false] {
        let mut window = WindowWithAMouse::new();
        let asked = window.ask();
        window.move_to(window.place_of(texts::DENY).center());
        window.frames(1);
        window.press_zoom(is_larger);
        window.button(ButtonState::Pressed);
        window.button(ButtonState::Released);
        window.frames(2);
        assert_eq!(asked.answer(), Some(Decision::Deny));
    }
}

#[test]
fn stop_all_gets_a_click_after_a_zoom() {
    for (before, after) in [(1.0, 1.4), (1.4, 1.0)] {
        let mut probe = WindowWithAMouse::new();
        probe.zoom_to(after);
        let stop = probe.place_of(texts::STOP_ALL).center();

        let mut window = WindowWithAMouse::new();
        window.zoom_to(before);
        window.move_to(stop);
        window.frames(1);
        window.zoom_to(after);
        window.click();
        assert_ne!(*window.window.office().phase(), Phase::Running);
    }
}

/// The wheel and the color under the mouse have no place of their own: egui uses the last one that it knows.
#[test]
fn egui_knows_where_the_mouse_is_after_a_zoom() {
    let mut window = WindowWithAMouse::new();
    let place = Vec2::new(700.0, 420.0);
    window.move_to(place);
    window.frames(1);
    window.press_zoom(true);
    window.frames(3);
    let wheel = MouseWheel {
        unit: MouseScrollUnit::Line,
        x: 0.0,
        y: -1.0,
        phase: TouchPhase::Moved,
        window: window.window.window,
    };
    window.send(wheel, WindowEvent::MouseWheel);
    window.frames(1);
    let zoom = window.zoom_factor();
    let known = window.place_that_egui_knows();
    let known = known.unwrap() * zoom;
    assert!((known.x - place.x).abs() < 0.01 && (known.y - place.y).abs() < 0.01);
}

/// The card moved under the mouse, so the user has to have the time to see it again.
#[test]
fn a_zoom_takes_the_time_and_the_press_of_a_request() {
    let mut window = WindowWithAMouse::new();
    let asked = window.ask();
    window.wait();
    assert!(window.can_allow());
    window.move_to(window.place_of(texts::ALLOW).center());
    window.button(ButtonState::Pressed);
    window.frames(1);

    window.press_zoom(true);
    window.frames(2);
    assert!(!window.can_allow());
    window.wait();
    assert!(window.can_allow());
    window.move_to(window.place_of(texts::ALLOW).center());
    window.button(ButtonState::Released);
    window.frames(2);
    assert_eq!(asked.answer(), None);

    window.click();
    assert_eq!(asked.answer(), Some(Decision::Allow));
}

/// The mouse and the new scale in one frame: the place is already in the new measure, and the card is not.
#[test]
fn another_scale_of_the_monitor_takes_the_time_and_the_press_of_a_request() {
    for (before, after) in [(1.0, 1.5), (1.5, 1.0)] {
        let mut window = WindowWithAMouse::new();
        window.resize(LEAST_WINDOW.x, LEAST_WINDOW.y, before);
        window.frames(3);
        let asked = window.ask();
        window.wait();
        assert!(window.can_allow());
        let allow = window.place_of(texts::ALLOW).center();
        window.resize(LEAST_WINDOW.x, LEAST_WINDOW.y, after);
        window.move_to(allow * after / before);
        window.button(ButtonState::Pressed);
        window.button(ButtonState::Released);
        window.frames(1);
        assert_eq!(asked.answer(), None, "{before} to {after}");
        assert!(!window.can_allow());
        // The camera, and so egui, only knows the new scale in the next frame.
        window.click();
        assert_eq!(asked.answer(), None, "{before} to {after}");
    }
}

/// The press is before the new zoom, and the release after it.
#[test]
fn a_zoom_in_the_middle_of_a_click_on_allow_allows_nothing() {
    for is_larger in [true, false] {
        let mut window = WindowWithAMouse::new();
        let asked = window.ask();
        window.wait();
        window.move_to(window.place_of(texts::ALLOW).center());
        window.frames(1);
        window.press_zoom(is_larger);
        window.button(ButtonState::Pressed);
        window.frames(1);
        window.button(ButtonState::Released);
        window.frames(3);
        assert_eq!(asked.answer(), None);
    }
}

/// egui learns the new scale one frame after the window, and the limit cannot be of a window that never was so small.
#[test]
fn another_scale_of_the_monitor_keeps_the_zoom() {
    for (size, zoom) in [((1024.0, 640.0), 1.4), ((1280.0, 800.0), 1.7)] {
        for (before, after) in [(1.5, 1.0), (1.0, 1.5)] {
            let mut window = WindowWithAMouse::new();
            window.resize(size.0, size.1, before);
            window.frames(3);
            window.zoom_to(zoom);
            window.resize(size.0, size.1, after);
            window.frames(5);
            let kept = window.zoom_factor();
            assert!((kept - zoom).abs() < 0.01, "{before} to {after}: {kept}");
        }
    }
}

/// Nothing is under the corner of the window if the mouse never was in it.
#[test]
fn a_zoom_does_not_give_egui_a_mouse_that_never_was_there() {
    let mut window = WindowWithAMouse::new();
    window.press_zoom(true);
    window.frames(3);
    assert_eq!(window.place_that_egui_knows(), None);
}

/// A finger that left is nowhere, but the place that `bevy_egui` keeps is still corrected.
#[test]
fn a_zoom_does_not_give_egui_a_touch_that_ended() {
    let mut window = WindowWithAMouse::new();
    let place = Vec2::new(700.0, 420.0);
    window.move_to(place);
    window.touch(place, TouchPhase::Started);
    window.touch(place, TouchPhase::Ended);
    window.frames(1);
    assert_eq!(window.place_that_egui_knows(), None);
    window.press_zoom(true);
    window.frames(3);
    assert_eq!(window.place_that_egui_knows(), None);
    let zoom = window.zoom_factor();
    assert!(zoom > 1.0);
    assert!((window.kept_place() * zoom - place).length() < 0.01);
}

/// A window without a size has no limit to give, and what the user presses then cannot pass the limit later.
#[test]
fn a_minimized_window_keeps_its_zoom() {
    for zoom in [1.4, 1.7] {
        for pressed in [None, Some(true), Some(false)] {
            let mut window = WindowWithAMouse::new();
            window.resize(1280.0, 800.0, 1.0);
            window.frames(3);
            window.zoom_to(zoom);
            window.minimize();
            if let Some(is_larger) = pressed {
                window.press_zoom(is_larger);
                window.frames(2);
                window.release_control();
            }
            window.resize(1280.0, 800.0, 1.0);
            for _ in 0..4 {
                window.frames(1);
                let kept = window.zoom_factor();
                assert!((kept - zoom).abs() < 0.01, "{zoom}, {pressed:?}: {kept}");
            }
        }
    }
}

#[test]
fn a_click_counts_where_the_mouse_is_after_the_window_was_minimized() {
    for before in [1.0, 1.5] {
        let mut probe = WindowWithAMouse::new();
        let _asked = probe.ask();
        probe.zoom_to(1.2);
        let place = probe.place_of(texts::DENY).center();

        let mut window = WindowWithAMouse::new();
        window.resize(LEAST_WINDOW.x, LEAST_WINDOW.y, before);
        window.frames(5);
        window.zoom_to(1.2);
        let asked = window.ask();
        window.move_to(place);
        window.frames(1);
        window.minimize();
        // It can come back in another monitor.
        window.of_bevy().resolution.set_scale_factor(1.0);
        window.frames(2);
        window.resize(LEAST_WINDOW.x, LEAST_WINDOW.y, 1.0);
        window.frames(5);
        window.click();
        assert_eq!(asked.answer(), Some(Decision::Deny), "{before}");
    }
}

/// egui knows a new font one frame after it receives it, and what was dressed before would stay with the common one.
#[test]
fn a_heading_has_the_letters_of_a_title() {
    let mut window = WindowWithAMouse::new();
    let context = window.egui();
    let heading = context.global_style().text_styles[&TextStyle::Heading].clone();
    assert_eq!(heading, title_font(&context, TITLE_SIZE));
}

/// As the office does. It is here because only this window has the egui of the program.
#[test]
fn the_transitions_of_the_interface_stop_with_the_office() {
    type Change = fn(&mut TestWindow);
    let changes: [(&str, Change, bool); 5] = [
        ("on the other monitor", |_| {}, true),
        ("minimized", |window| window.minimize(true), false),
        (
            "covered",
            |window| window.cover_with_a_full_screen(true),
            false,
        ),
        (
            "with the setting",
            |window| {
                window
                    .office()
                    .change_stop_animations_in_another_program(true);
            },
            false,
        ),
        (
            "less movement",
            |window| window.office().change_reduce_motion(true),
            false,
        ),
    ];
    for (name, change, moves) in changes {
        let mut window = WindowWithAMouse::with_the_theme();
        window.window.office().change_reduce_motion(false);
        window.window.focus(false);
        change(&mut window.window);
        window.frames(3);
        let transition = window.window.app.world().resource::<Tokens>().transition;
        assert_eq!(!transition.is_zero(), moves, "{name}");

        // The panel too, and in the end nothing asks for another frame.
        window.window.office().show_panel(Panel::Settings);
        window.frames(1);
        let first = window.place_of(texts::SETTINGS).min.x;
        let limit = Instant::now() + Duration::from_secs(10);
        thread::sleep(PANEL_SLIDES);
        window.frames(1);
        while window.egui().has_requested_repaint() {
            assert!(Instant::now() < limit, "{name}: it never rests");
            thread::sleep(Duration::from_millis(5));
            window.frames(1);
        }
        let last = window.place_of(texts::SETTINGS).min.x;
        assert_eq!(first > last + 10.0, moves, "{name}: {first} to {last}");
    }
}
