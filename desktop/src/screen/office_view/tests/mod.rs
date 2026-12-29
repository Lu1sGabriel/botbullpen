//! The office alone, without Bevy: what a test does to it and what it reads from it.

mod clicks;
mod plates;
mod scrolling;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, sync_channel};
use std::time::{Duration, Instant};

use bevy_egui::egui::{
    Context, Event, Key, Modifiers, MouseWheelUnit, PointerButton, RawInput, accesskit,
};
use botbullpen::agents::{
    AgentError, AgentEvent, Decision, PermissionRequest, QuotaWindow, ResetTime, WindowKind,
};
use botbullpen::orchestration::RunEvent;
use jiff::civil::time;
use jiff::tz::TimeZone;

use super::*;
use crate::office_life::{
    HORIZON, Moment, OfficeFacts, OfficeLife, Pose, StreetPlan, building_outline,
};
use crate::office_state::{BridgeEvent, Panel, PersonTab};
use crate::screen::drawn_screen::{Drawn, DrawnScreen};
use crate::screen::lettering;
use crate::screen::prepare;
use crate::screen::request_bar::request_bar;
use crate::screen::seen_panel::remember_what_is_seen;
use crate::screen::theme::{ActualTheme, tokens};
use crate::screen::top_bar::top_bar;
use crate::texts;
use crate::user_settings::UserSettings;

/// What the bars leave in the smallest window, and half of it, beside an open panel.
const SPACES: [Vec2; 2] = [vec2(1024.0, 480.0), vec2(512.0, 480.0)];
const IN_THE_SMALLEST_WINDOW: Vec2 = vec2(1024.0, 492.0);

fn key_event(key: Key, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

/// The office alone, without Bevy: each call is a frame with these events.
struct TestOffice {
    context: Context,
    state: OfficeState,
    life: OfficeLife,
    view: OfficeView,
    /// Of the space, in the window.
    corner: Pos2,
    size: Vec2,
    requests: Vec<Receiver<Decision>>,
    heights: HashMap<Role, f32>,
    drawn: Drawn,
    seconds: f64,
    between_frames: f64,
    /// Of who walks. It stays still while a test clicks.
    now: Instant,
}

impl TestOffice {
    /// Where nobody walks.
    fn new(implementers: usize, reviewers: usize, size: Vec2) -> Self {
        Self::with(implementers, reviewers, size, true)
    }

    fn with_movement(implementers: usize, reviewers: usize, size: Vec2) -> Self {
        Self::with(implementers, reviewers, size, false)
    }

    fn with(implementers: usize, reviewers: usize, size: Vec2, reduce_motion: bool) -> Self {
        let context = Context::default();
        prepare(&context);
        context.set_theme(ActualTheme::Light.of_egui());
        let project = PathBuf::from("C:/projects/site");
        let mut state = OfficeState::new(UserSettings {
            informed_projects: vec![project.clone()],
            reduce_motion,
            ..UserSettings::default()
        });
        state.choose_project(project);
        while state.settings().team.implementers.len() < implementers {
            assert!(state.add_implementer());
        }
        while state.settings().team.reviewers.len() < reviewers {
            assert!(state.add_reviewer());
        }
        let mut office = Self {
            context,
            state,
            life: OfficeLife::default(),
            view: OfficeView::default(),
            corner: Pos2::ZERO,
            size,
            requests: Vec::new(),
            heights: HashMap::new(),
            drawn: Drawn::default(),
            seconds: 0.0,
            // Slow enough for the office not to go on after a drag, and a click still is one.
            between_frames: 0.3,
            now: Instant::now(),
        };
        office.frame(Vec::new());
        office
    }

    fn scene(&mut self) -> Scene {
        self.life.update(
            OfficeFacts::of(&self.state, jiff::Timestamp::now()),
            &Moment {
                now: self.now,
                time_of_day: time(12, 0, 0, 0),
                is_minimized: false,
                is_stopped_for_now: false,
            },
        )
    }

    fn frame(&mut self, events: Vec<Event>) -> Vec<UserAction> {
        self.seconds += self.between_frames;
        let input = RawInput {
            screen_rect: Some(self.space()),
            time: Some(self.seconds),
            events,
            ..RawInput::default()
        };
        let scene = self.scene();
        let mut actions = Vec::new();
        let tokens = tokens(ActualTheme::Light, true);
        let mut heights = HashMap::new();
        let output = self.context.run_ui(input, |ui| {
            lettering::dress(ui.ctx(), &tokens);
            ui.set_style(ui.ctx().global_style());
            remember_what_is_seen(ui, &self.state);
            for person in people(&self.state) {
                let plate = Plate::of(ui, person, &tokens);
                heights.insert(plate.person.role, plate.height);
            }
            office(
                ui,
                &self.state,
                &scene,
                &tokens,
                &mut self.view,
                &mut actions,
            );
        });
        self.drawn = Drawn::of(&output);
        output.drop_without_applying_deltas();
        self.heights = heights;
        actions
    }

    fn space(&self) -> Rect {
        Rect::from_min_size(self.corner, self.size)
    }

    /// Where everything was in the last frame.
    fn map(&mut self) -> OfficeMap {
        let scene = self.scene();
        let map = OfficeMap::of(&scene, self.view.pixel, |role| self.heights[&role]);
        let by = self.view.origin - map.origin;
        map.translate(by)
    }

    fn click(&mut self, position: Pos2) -> Vec<UserAction> {
        let button = |pressed| Event::PointerButton {
            pos: position,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let mut actions = self.frame(vec![Event::PointerMoved(position)]);
        actions.extend(self.frame(vec![button(true)]));
        actions.extend(self.frame(vec![button(false)]));
        actions
    }

    fn press(&mut self, key: Key) -> Vec<UserAction> {
        self.frame(vec![key_event(key, true), key_event(key, false)])
    }

    fn drag(&mut self, from: Pos2, to: Pos2) -> Vec<UserAction> {
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let frames = [
            Event::PointerMoved(from),
            button(from, true),
            Event::PointerMoved(to),
            button(to, false),
        ];
        let actions = frames.map(|event| self.frame(vec![event]));
        actions.concat()
    }

    fn open(&mut self, panel: Panel) {
        self.state.show_panel(panel);
        assert_eq!(self.state.panel(), panel);
        // Two for the office to be where it stays.
        self.frame(Vec::new());
        self.frame(Vec::new());
    }

    fn open_person(&mut self, role: Role) {
        let tab = PersonTab::Adjustments;
        self.open(Panel::Person { role, tab });
    }

    /// Far from everybody and from the buttons: in the sky, over the floor and below it.
    fn empty_places(&mut self) -> Vec<Pos2> {
        let map = self.map();
        let columns = map.people.iter().map(|person| person.column);
        let taken: Vec<Rect> = columns
            .chain(map.free_rooms.iter().map(|room| room.button))
            .map(|place| place.expand(8.0))
            .collect();
        let space = self.space().shrink(16.0);
        let mut places = Vec::new();
        for row in 0..12_u8 {
            for column in 0..12_u8 {
                let part = vec2(f32::from(column), f32::from(row)) / 11.0;
                let place = space.min + part * space.size();
                if !taken.iter().any(|taken| taken.contains(place)) {
                    places.push(place);
                }
            }
        }
        assert!(places.len() > 20, "{}", places.len());
        places
    }

    fn start(&mut self) {
        self.state.request_mut().unwrap().push_str("add");
        assert!(self.state.start().is_ok());
    }

    fn receive(&mut self, role: Role, event: AgentEvent) {
        let event = RunEvent::Agent { role, event };
        self.state.receive(BridgeEvent::Run(event));
    }

    fn ask_for_permission(&mut self, role: Role) {
        let (reply, decision) = sync_channel(1);
        let request = PermissionRequest::new("Bash".to_owned(), "rm".to_owned(), reply);
        self.receive(role, AgentEvent::Permission(request));
        self.requests.push(decision);
    }

    /// Whether the plate and the desk are seen, as much as they fit.
    fn sees(&mut self, role: Role) -> bool {
        let space = self.space();
        let column = self.map().place_of(role).unwrap().column;
        space.contains_rect(column)
    }
}

/// A person at work whose usage ends, with the time of the renewal.
fn reach_the_limit(office: &mut TestOffice, role: Role, resets_at: Option<&str>) {
    let weekly = QuotaWindow {
        kind: WindowKind::Weekly,
        used_percent: 100,
        resets_at: resets_at.map(|time| ResetTime::Iso8601(time.to_owned())),
    };
    office.receive(role, AgentEvent::Quota(vec![weekly]));
    let error = AgentError::LimitReached("words".to_owned());
    office.receive(role, AgentEvent::Failed(error));
    office.frame(Vec::new());
    assert!(office.state.offers_another_agent(role));
}
