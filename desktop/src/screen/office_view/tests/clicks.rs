//! Who opens and who closes, by the mouse and by the keyboard.

use super::*;
use crate::office_state::DeskStatus;

/// By the mouse alone, wherever they are: the office is dragged until each one is in the middle.
#[test]
fn a_click_on_each_person_of_the_largest_team_opens_them() {
    for size in SPACES {
        for (implementers, reviewers) in [(1, 1), (3, 3), (8, 8)] {
            let mut office = TestOffice::new(implementers, reviewers, size);
            for role in office.state.roles() {
                let middle = office.space().center();
                for _ in 0..12 {
                    let place = office.map().place_of(role).unwrap().column.center();
                    let way = (middle - place).clamp(vec2(-200.0, -200.0), vec2(200.0, 200.0));
                    office.drag(middle, middle + way);
                }
                let place = office.map().place_of(role).unwrap().column;
                for point in [place.center_top() + vec2(0.0, 12.0), place.center()] {
                    assert_eq!(
                        office.click(point),
                        [UserAction::OpenPerson(role)],
                        "{implementers}+{reviewers} in {size}"
                    );
                }
            }
        }
    }
}

/// Wherever they are: with the sheet in the corridor and beside the desk of who gets it, and on the way back.
#[test]
fn a_click_on_who_walks_opens_who_walks() {
    let mut office = TestOffice::with_movement(1, 1, vec2(1300.0, 900.0));
    office.start();
    let role = Role::Orchestrator;
    office.receive(role, AgentEvent::Started { model: None });
    // The other one is already there, or the two would cross at the door, one over the other.
    office.receive(Role::Implementer(1), AgentEvent::Started { model: None });
    for _ in 0..100 {
        office.now += Duration::from_millis(100);
        office.frame(Vec::new());
    }
    office.receive(role, AgentEvent::Finished);

    let desk = office.map().place_of(Role::Implementer(1)).unwrap().column;
    let (mut in_the_corridor, mut beside_the_desk, mut on_the_way_back) = (0, 0, 0);
    for _ in 0..200 {
        office.now += Duration::from_millis(100);
        let scene = office.scene();
        let character = scene.characters.iter().find(|one| one.role == role);
        let character = character.unwrap();
        if !character.pose.is_walking() {
            continue;
        }
        let place = area_of(character, &scene, office.view.origin, office.view.pixel).center();
        assert_eq!(
            office.click(place),
            [UserAction::OpenPerson(role)],
            "{character:?}"
        );
        office.open_person(role);
        assert_eq!(office.click(place), [UserAction::ClosePanel]);
        office.state.close_panel();
        match (character.pose, desk.contains(place)) {
            (Pose::Walking, _) => on_the_way_back += 1,
            (_, true) => beside_the_desk += 1,
            (_, false) => in_the_corridor += 1,
        }
    }
    assert!(in_the_corridor > 5, "{in_the_corridor}");
    assert!(beside_the_desk > 5, "{beside_the_desk}");
    assert!(on_the_way_back > 5, "{on_the_way_back}");
}

/// Also before they come through the door.
#[test]
fn who_comes_from_the_street_opens_by_a_click_on_them() {
    let mut office = TestOffice::with_movement(1, 1, vec2(1600.0, 1000.0));
    office.start();
    let role = Role::Implementer(1);
    office.receive(role, AgentEvent::Started { model: None });

    let (mut outside, mut inside) = (0, 0);
    for _ in 0..100 {
        office.now += Duration::from_millis(100);
        let scene = office.scene();
        let who = scene.characters.iter().find(|one| one.role == role);
        let who = who.unwrap();
        let place = area_of(who, &scene, office.view.origin, office.view.pixel).center();
        assert_eq!(
            office.click(place),
            [UserAction::OpenPerson(role)],
            "{who:?}"
        );
        if building_outline(&scene).is_outside(who.at) {
            outside += 1;
        } else {
            inside += 1;
        }
    }
    assert!(outside > 10 && inside > 10, "{outside} and {inside}");
}

/// On the sofa, at the coffee machine or before the board, and also by the empty room.
#[test]
fn who_has_a_break_opens_by_a_click_on_them_and_on_the_own_room() {
    let mut office = TestOffice::with_movement(1, 1, vec2(1300.0, 900.0));
    office.start();
    let role = Role::Orchestrator;
    office.receive(role, AgentEvent::Started { model: None });
    office.receive(role, AgentEvent::Finished);
    office.receive(Role::Implementer(1), AgentEvent::Started { model: None });

    let room = office.map().place_of(role).unwrap().column;
    let mut places = std::collections::HashSet::new();
    for _ in 0..1_000 {
        office.now += Duration::from_secs(5);
        let scene = office.scene();
        let mut people = scene.characters.iter();
        let who = people.find(|one| one.role == role).unwrap();
        if who.pose.is_walking() || !scene.common_area.contains(who.at.tile()) {
            continue;
        }
        let place = area_of(who, &scene, office.view.origin, office.view.pixel).center();
        assert_eq!(
            office.click(place),
            [UserAction::OpenPerson(role)],
            "{who:?}"
        );
        assert_eq!(
            office.click(room.center()),
            [UserAction::OpenPerson(role)],
            "{who:?}"
        );
        places.insert(who.at.tile());
    }
    assert!(places.len() > 5, "{}", places.len());
}

#[test]
fn each_person_opens_with_the_keyboard_and_is_brought_into_view() {
    for size in SPACES {
        let mut office = TestOffice::new(5, 5, size);
        for role in office.state.roles() {
            office.press(Key::Tab);
            office.frame(Vec::new());
            office.frame(Vec::new());
            assert!(office.sees(role), "{role:?} in {size}");
            assert_eq!(office.press(Key::Enter), [UserAction::OpenPerson(role)]);
        }
    }
}

/// The plate says that they wait, and the room is dark: without this nobody knows why.
#[test]
fn who_did_not_come_in_yet_is_told_by_the_tooltip_and_by_the_screen_reader() {
    let mut office = TestOffice::with_movement(1, 1, vec2(1300.0, 900.0));
    office.context.enable_accesskit();
    office.start();
    let role = Role::Implementer(1);
    let name = |office: &TestOffice, words: &str| {
        let title = texts::role_title(role);
        let nodes = office.drawn.nodes.iter();
        nodes
            // The tooltip has the same words.
            .filter(|(_, _, node)| node.role() == accesskit::Role::Button)
            .filter(|(name, _, _)| name.contains(&title) && name.contains(words))
            .count()
    };
    let room = office.map().place_of(role).unwrap().column.center();
    office.frame(vec![Event::PointerMoved(room)]);
    for _ in 0..5 {
        office.frame(Vec::new());
    }
    assert_eq!(name(&office, texts::NOT_HERE_YET), 1);
    assert!(office.drawn.place_of(texts::NOT_HERE_YET).is_some());

    office.receive(role, AgentEvent::Started { model: None });
    office.now += Duration::from_secs(20);
    office.frame(Vec::new());
    office.frame(Vec::new());
    assert_eq!(name(&office, texts::NOT_HERE_YET), 0);
    assert_eq!(name(&office, texts::desk_status(&DeskStatus::Working)), 1);
    assert_eq!(office.drawn.place_of(texts::NOT_HERE_YET), None);
}

/// It is one more plate, and not a button in the middle of the sky, also while the team cannot change.
#[test]
fn a_free_room_has_the_plate_of_a_room() {
    let mut office = TestOffice::new(1, 1, vec2(1300.0, 700.0));
    for is_running in [false, true] {
        if is_running {
            office.start();
            office.frame(Vec::new());
        }
        let map = office.map();
        let fill = tokens(ActualTheme::Light, true).plate.fill;
        for (room, role) in map
            .free_rooms
            .iter()
            .zip([Role::Implementer(1), Role::Reviewer(1)])
        {
            let texts = office.drawn.texts.iter();
            let of_the_room = texts.filter(|(_, area)| room.button.contains_rect(*area));
            let of_the_room: Vec<&str> = of_the_room.map(|(text, _)| text.as_str()).collect();
            let name = match role {
                Role::Implementer(_) => texts::ADD_IMPLEMENTER,
                _ => texts::ADD_REVIEWER,
            };
            assert_eq!(of_the_room, [texts::FREE_ROOM, name]);
            let mut fills = office.drawn.fills.iter();
            assert!(fills.any(|(area, color)| *color == fill && room.button.contains_rect(*area)));
            let plate = map.place_of(role).unwrap().plate;
            assert!((plate.width() - room.button.width()).abs() < 0.01);
        }
    }
}

#[test]
fn a_click_over_a_free_room_adds_one_more() {
    let mut office = TestOffice::new(1, 1, vec2(1300.0, 700.0));
    let map = office.map();
    let [implementer, reviewer] = [0, 1].map(|side| map.free_rooms[side].button.center());
    assert_eq!(office.click(implementer), [UserAction::AddImplementer]);
    assert_eq!(office.click(reviewer), [UserAction::AddReviewer]);
    office.start();
    assert_eq!(office.click(implementer), []);
    assert_eq!(office.click(reviewer), []);
}

#[test]
fn a_click_on_who_is_open_closes_and_on_somebody_else_changes() {
    let (open, other) = (Role::Implementer(1), Role::Reviewer(1));
    let mut office = TestOffice::new(1, 1, vec2(1300.0, 700.0));
    office.open_person(open);
    let place = *office.map().place_of(open).unwrap();
    for point in [place.plate.center(), place.column.center_bottom()] {
        let point = point - vec2(0.0, 12.0);
        assert_eq!(office.click(point), [UserAction::ClosePanel]);
    }
    let another = office.map().place_of(other).unwrap().plate.center();
    assert_eq!(office.click(another), [UserAction::OpenPerson(other)]);

    office.state.close_panel();
    office.frame(Vec::new());
    let same = office.map().place_of(open).unwrap().plate.center();
    assert_eq!(office.click(same), [UserAction::OpenPerson(open)]);
}

/// The first click may move the office, and then the second one is over something else. Windows waits 500 ms for it.
#[test]
fn the_second_click_of_a_double_one_does_nothing() {
    let role = Role::Implementer(1);
    // Three frames from one click to the next one.
    for (between_clicks, is_double) in [(0.12, true), (0.30, true), (0.45, true), (0.52, false)] {
        let second = |action| if is_double { Vec::new() } else { vec![action] };
        let mut office = TestOffice::new(1, 1, vec2(1300.0, 700.0));
        office.between_frames = between_clicks / 3.0;
        let place = office.map().place_of(role).unwrap().plate.center();
        assert_eq!(office.click(place), [UserAction::OpenPerson(role)]);
        office.state.open_person(role);
        let actions = office.click(place);
        assert_eq!(actions, second(UserAction::ClosePanel), "{between_clicks}");

        office.size.x = 640.0;
        let place = office.empty_places()[0];
        for _ in 0..40 {
            office.frame(Vec::new());
        }
        assert_eq!(office.click(place), [UserAction::ClosePanel]);
        let actions = office.click(place);
        assert_eq!(actions, second(UserAction::ClosePanel), "{between_clicks}");
    }
}

/// For egui it is the third one of a triple click, whose time is twice as long.
#[test]
fn a_click_some_time_after_a_double_one_counts() {
    let role = Role::Implementer(1);
    let mut office = TestOffice::new(1, 1, vec2(1300.0, 700.0));
    office.between_frames = 0.04;
    let place = office.map().place_of(role).unwrap().plate.center();
    assert_eq!(office.click(place), [UserAction::OpenPerson(role)]);
    office.state.open_person(role);
    assert_eq!(office.click(place), []);
    for _ in 0..10 {
        office.frame(Vec::new());
    }
    assert_eq!(office.click(place), [UserAction::ClosePanel]);
}

/// A slow frame receives both clicks. The first one still counts.
#[test]
fn a_double_click_in_a_single_frame_is_one_click() {
    let role = Role::Implementer(1);
    let mut office = TestOffice::new(1, 1, vec2(1300.0, 700.0));
    let place = office.map().place_of(role).unwrap().plate.center();
    let button = |pressed| Event::PointerButton {
        pos: place,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let both = || vec![button(true), button(false), button(true), button(false)];
    office.frame(vec![Event::PointerMoved(place)]);
    assert_eq!(office.frame(both()), [UserAction::OpenPerson(role)]);
    office.open_person(role);
    for _ in 0..5 {
        office.frame(Vec::new());
    }
    assert_eq!(office.frame(both()), [UserAction::ClosePanel]);
}

#[test]
fn a_click_where_nobody_is_closes_only_the_panel_of_a_person() {
    let mut office = TestOffice::new(1, 2, vec2(1300.0, 800.0));
    let places = office.empty_places();
    office.open_person(Role::Reviewer(2));
    for place in &places {
        assert_eq!(office.click(*place), [UserAction::ClosePanel], "{place}");
    }
    for panel in [Panel::Closed, Panel::Settings, Panel::Check] {
        office.open(panel);
        for place in places.iter().step_by(7) {
            assert_eq!(office.click(*place), [], "{panel:?} at {place}");
        }
    }
}

/// In a large office, where they really move it.
#[test]
fn moving_the_office_never_closes_the_panel() {
    let mut office = TestOffice::new(6, 6, SPACES[0]);
    office.open_person(Role::Orchestrator);
    let places = office.empty_places();
    let start = office.view.origin;
    for place in places.iter().step_by(5) {
        for by in [vec2(40.0, 0.0), vec2(-8.0, 3.0)] {
            assert_eq!(office.drag(*place, *place + by), [], "{place} by {by}");
        }
        // It comes back to where it began.
        let way = [vec2(30.0, 0.0), Vec2::ZERO].map(|by| Event::PointerMoved(*place + by));
        let button = |pressed| Event::PointerButton {
            pos: *place,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let mut events = vec![button(true)];
        events.extend(way);
        events.push(button(false));
        for event in events {
            assert_eq!(office.frame(vec![event]), [], "{place}");
        }
    }
    assert_ne!(office.view.origin, start);

    let place = places[0];
    let wheel = |modifiers| Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: vec2(0.0, -1.0),
        phase: bevy_egui::egui::TouchPhase::Move,
        modifiers,
    };
    let turn = Event::PointerMoved(place);
    for event in [
        wheel(Modifiers::NONE),
        wheel(Modifiers::CTRL),
        Event::Zoom(1.2),
    ] {
        assert_eq!(office.frame(vec![turn.clone(), event]), []);
        assert_eq!(office.frame(Vec::new()), []);
    }
}

/// Also one that is off: it still looks like a button.
#[test]
fn a_button_over_the_office_does_not_close_the_panel() {
    let role = Role::Implementer(1);
    let mut office = TestOffice::new(1, 1, vec2(1300.0, 700.0));
    office.open_person(role);
    let map = office.map();
    let [add_implementer, add_reviewer] = [0, 1].map(|side| map.free_rooms[side].button);
    let add = add_implementer.center();
    assert_eq!(office.click(add), [UserAction::AddImplementer]);
    office.start();
    office.open_person(role);
    for place in [add_implementer, add_reviewer] {
        assert_eq!(office.click(place.center()), []);
    }

    reach_the_limit(&mut office, role, None);
    let change = office.drawn.place_of(texts::CHANGE).unwrap().center();
    let choose = UserAction::ChooseAnotherAgent(role);
    assert_eq!(office.click(change), [choose]);
}

/// A permission request opens its person by itself, and the user may be in the middle of a click.
#[test]
fn what_opens_during_a_click_is_not_closed_by_it() {
    let role = Role::Implementer(1);
    for on_the_person in [true, false] {
        let mut office = TestOffice::new(1, 1, vec2(1300.0, 700.0));
        office.start();
        office.open_person(Role::Reviewer(1));
        let place = if on_the_person {
            office.map().place_of(role).unwrap().plate.center()
        } else {
            office.empty_places()[0]
        };
        let button = |pressed| Event::PointerButton {
            pos: place,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        office.frame(vec![Event::PointerMoved(place)]);
        office.frame(vec![button(true)]);
        office.ask_for_permission(role);
        let actions = office.frame(vec![button(false)]);
        assert!(!actions.contains(&UserAction::ClosePanel), "{actions:?}");
    }
}

#[test]
fn enter_on_who_is_open_closes_once() {
    let role = Role::Orchestrator;
    let mut office = TestOffice::new(1, 1, vec2(1300.0, 700.0));
    office.press(Key::Tab);
    assert_eq!(office.press(Key::Enter), [UserAction::OpenPerson(role)]);
    office.open_person(role);
    assert_eq!(office.press(Key::Enter), [UserAction::ClosePanel]);
    // The system repeats a key that stays down.
    let enter = || vec![key_event(Key::Enter, true)];
    assert_eq!(office.frame(enter()), [UserAction::ClosePanel]);
    assert_eq!(office.frame(enter()), []);
    assert_eq!(office.frame(enter()), []);
}
