//! Which part of the office is seen.

use super::*;

/// At the start, without the wheel of the mouse. Only a part of the common area, where nobody works, may be cut.
#[test]
fn everybody_of_a_new_user_is_seen_in_the_smallest_window() {
    for reviewers in [1, 2] {
        let mut office = TestOffice::new(1, reviewers, IN_THE_SMALLEST_WINDOW);
        office.frame(Vec::new());
        let (map, space) = (office.map(), office.space());
        let of_people = map.people.iter().map(|person| person.column);
        for place in of_people.chain(map.free_rooms.iter().map(|room| room.button)) {
            assert!(
                space.contains_rect(place),
                "{reviewers}: {place} in {space}"
            );
        }
    }
    let space = IN_THE_SMALLEST_WINDOW;
    let mut office = TestOffice::new(1, 2, space);

    let screen = DrawnScreen::new();
    screen.drawn(|ui: &mut Ui, tokens: &Tokens| {
        let window = ui.max_rect().height();
        top_bar(ui, &office.state, tokens, &mut Vec::new());
        request_bar(ui, &mut office.state, tokens, &mut Vec::new());
        let left = ui.available_rect_before_wrap().height();
        assert!(left >= space.y, "{left} of {window}");
    });
}

#[test]
fn a_large_office_opens_at_the_orchestrator() {
    for size in SPACES {
        let mut office = TestOffice::new(8, 8, size);
        office.frame(Vec::new());
        assert!(office.sees(Role::Orchestrator), "{size}");
        assert!(!office.sees(Role::Reviewer(8)), "{size}");
    }
}

#[test]
fn who_starts_to_need_the_user_is_brought_into_view_once() {
    for size in SPACES {
        let mut office = TestOffice::new(6, 6, size);
        office.start();
        let mut answered = Instant::now();
        for role in [Role::Reviewer(6), Role::Implementer(6)] {
            office.requests.clear();
            assert!(!office.sees(role), "{role:?}");
            office.ask_for_permission(role);
            office.frame(Vec::new());
            office.frame(Vec::new());
            assert!(office.sees(role), "{role:?} in {size}");

            // The user looks somewhere else, and nothing pulls them back.
            let middle = office.space().center();
            let away = if matches!(role, Role::Reviewer(_)) {
                -1.0
            } else {
                1.0
            };
            for _ in 0..12 {
                office.drag(middle, middle + vec2(away * 200.0, 0.0));
            }
            office.frame(Vec::new());
            assert!(!office.sees(role), "{role:?} in {size}");
            let request = office.state.current_request().unwrap().id;
            // Two answers one right after the other are a double click.
            answered += Duration::from_secs(1);
            assert!(office.state.deny(request, answered).is_some());
        }
    }
}

/// The panel takes the right side, where the clicked person may be. Afterwards the view is of the user: a notice that
/// appears does not take it away.
#[test]
fn who_was_opened_is_seen_beside_the_panel_and_then_the_view_stays() {
    let mut office = TestOffice::new(1, 6, SPACES[0]);
    let role = Role::Reviewer(6);
    office.state.open_person(role);
    office.size = SPACES[1];
    office.frame(Vec::new());
    office.frame(Vec::new());
    assert!(office.sees(role));

    let middle = office.space().center();
    for _ in 0..12 {
        office.drag(middle, middle - vec2(200.0, 0.0));
    }
    assert!(!office.sees(role));
    office.size.y -= 90.0;
    office.frame(Vec::new());
    office.frame(Vec::new());
    assert!(!office.sees(role));
    // Now somebody needs the user, whoever is open.
    office.start();
    office.ask_for_permission(Role::Reviewer(5));
    office.frame(Vec::new());
    office.frame(Vec::new());
    assert!(office.sees(Role::Reviewer(5)));
}

/// Where a pixel of the monitor may have a part of two pixels of the art, the sky starts at the corner of the space and the
/// office somewhere else. On two grids, the pixels of one of them would change all the time while it scrolls.
#[test]
fn an_office_of_an_odd_size_scrolls_by_whole_pairs_from_the_corner_of_the_space() {
    for (pixels_per_point, physical) in [(0.5, 1), (1.0, 2), (1.5, 3), (2.0, 4), (2.5, 5)] {
        let mut office = TestOffice::new(6, 6, SPACES[0]);
        office.context.set_zoom_factor(pixels_per_point);
        office.corner = Pos2::new(0.0, 42.0);
        office.frame(Vec::new());
        office.frame(Vec::new());
        assert_eq!(office.view.pixel.physical, physical);

        let middle = office.space().center();
        let mut places = Vec::new();
        for by in [vec2(-31.0, -17.0), vec2(-11.0, 6.0), vec2(50.0, -7.0)] {
            office.drag(middle, middle + by);
            office.frame(Vec::new());
            places.push(office.view.origin);
        }

        assert!(places[0] != places[1] && places[1] != places[2]);
        let from_the_grid = |origin: Pos2| {
            let step = if physical % 2 == 0 {
                1.0
            } else {
                office.view.pixel.points * pixels_per_point
            };
            let steps = (origin - office.space().min) * pixels_per_point / step;
            (steps - steps.round()).abs().max_elem()
        };
        for origin in places {
            let far = from_the_grid(origin);
            assert!(far < 0.01, "{far} of a step at {origin}, with {physical}");
        }
    }
}

#[test]
fn an_office_that_fits_does_not_scroll() {
    let mut office = TestOffice::new(2, 2, vec2(1600.0, 1000.0));
    assert!(office.map().size.x <= 1600.0 && office.map().size.y <= 1000.0);
    let before = office.view.origin;
    for key in [Key::ArrowDown, Key::ArrowRight] {
        office.press(key);
        office.frame(Vec::new());
        assert_eq!(office.view.origin, before);
    }
}

/// Their room is put together where the user can watch it.
#[test]
fn who_was_just_added_is_brought_into_view() {
    let mut office = TestOffice::new(5, 5, SPACES[0]);
    assert!(office.state.add_implementer());
    office.frame(Vec::new());
    office.frame(Vec::new());
    assert!(office.sees(Role::Implementer(6)));
    assert!(office.state.add_reviewer());
    office.frame(Vec::new());
    office.frame(Vec::new());
    assert!(office.sees(Role::Reviewer(6)));
}

#[test]
fn the_wheel_and_the_arrows_move_the_office() {
    let mut office = TestOffice::new(6, 6, SPACES[0]);
    let before = office.view.origin;
    office.press(Key::ArrowRight);
    office.frame(Vec::new());
    assert!(office.view.origin.x < before.x);

    let before = office.view.origin;
    office.frame(vec![
        Event::PointerMoved(office.space().center()),
        Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, -40.0),
            phase: bevy_egui::egui::TouchPhase::Move,
            modifiers: Modifiers::NONE,
        },
    ]);
    for _ in 0..30 {
        office.frame(Vec::new());
    }
    assert!(office.view.origin.y < before.y);
}

#[test]
fn the_pictures_start_on_a_whole_pixel_of_the_monitor() {
    for scale in [1.0, 1.25, 1.5, 1.75] {
        let mut office = TestOffice::new(2, 3, vec2(701.0, 433.0));
        office.context.set_zoom_factor(scale);
        office.frame(Vec::new());
        office.frame(Vec::new());
        let ppp = office.context.pixels_per_point();
        assert!((ppp - scale).abs() < 0.001);
        for length in [
            office.view.origin.x,
            office.view.origin.y,
            office.view.pixel.points,
        ] {
            let pixels = length * ppp;
            assert!((pixels - pixels.round()).abs() < 0.01, "{scale}: {pixels}");
        }
    }
}

/// Without a scroll, or a new user would not know that the office is somewhere. The people are more important, so they are
/// whole too, and where the office takes the whole width the road is only a scroll away.
#[test]
fn the_smallest_window_opens_with_a_part_of_what_is_outside() {
    for reviewers in [1, 2] {
        let mut office = TestOffice::new(1, reviewers, IN_THE_SMALLEST_WINDOW);
        for role in office.state.roles() {
            assert!(office.sees(role), "{role:?}");
        }
        let its_place = StreetPlan::around(building_outline(&office.scene())).office();
        let view = office.view.seen_part().unwrap();
        let (mut all, mut outside) = (0, 0);
        for y in (view.top..view.bottom).step_by(4) {
            for x in (view.left..view.right).step_by(4) {
                let (a, b) = (y + x.div_euclid(2), y - x.div_euclid(2));
                let is_outside = a >= its_place.a.1 || b >= its_place.b.1 || a.min(b) < 0;
                all += 1;
                outside += i32::from(y > HORIZON && is_outside);
            }
        }
        let percent = outside * 100 / all;
        assert!(percent >= 30, "only {percent}% is the ground outside");
    }
}

/// In every larger window: the office only grows as much as leaves space for the street below it.
#[test]
fn a_larger_office_never_takes_the_place_of_the_street() {
    let mut larger = 0;
    for height in (480_u16..2000).step_by(40) {
        let mut office = TestOffice::new(1, 2, vec2(3800.0, f32::from(height)));
        let pixel = office.view.pixel.points;
        let left_over = office.space().height() - office.map().size.y;
        if pixel > 2.0 {
            larger += 1;
            assert!(left_over >= STREET_BELOW * pixel, "{height}: {left_over}");
        }
    }
    assert!(larger > 20, "only {larger}");
}
