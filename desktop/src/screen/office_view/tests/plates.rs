//! What a plate says, and the space that it takes.

use bevy_egui::egui::pos2;

use super::*;
use crate::office_state::DeskStatus;
use crate::screen::agent_text::drawable;
use crate::screen::office_view::name_plates::{
    HEIGHT_OF_CHANGE, Line, PADDING_OF_A_PLATE, SPACE_BESIDE_CHANGE, TEXT_SIZE_OF_A_PLATE,
    another_agent_button, change_button_width, name_line, one_line, small_line,
};
use crate::screen::pixel_frame::FRAME_WIDTH;

/// The pixels of the art would jump in front of the user in the middle of a run.
#[test]
fn a_reached_limit_does_not_change_the_enlargement() {
    for (implementers, reviewers, size) in [
        (1, 1, vec2(1440.0, 720.0)),
        (2, 2, vec2(1920.0, 853.0)),
        (1, 2, IN_THE_SMALLEST_WINDOW),
    ] {
        // Also one pixel less than what an enlargement needs, where any growth counts.
        for less in 0..60_u8 {
            let size = size - vec2(0.0, f32::from(less) * 4.0);
            let mut office = TestOffice::new(implementers, reviewers, size);
            office.start();
            let before = office.view.pixel;
            for role in office.state.roles() {
                reach_the_limit(&mut office, role, Some("2999-01-02T14:25:38Z"));
                assert_eq!(office.view.pixel, before, "{role:?} in {size}");
            }
        }
    }
}

/// The plates of the sides start lower than the one of the orchestrator, and have that space to grow.
#[test]
fn the_limit_of_a_reviewer_or_of_an_implementer_takes_no_space_of_the_office() {
    for (implementers, reviewers) in [(1, 1), (1, 2), (3, 3)] {
        let mut office = TestOffice::new(implementers, reviewers, IN_THE_SMALLEST_WINDOW);
        office.start();
        let before = office.map().size;
        for role in office.state.roles().into_iter().skip(1) {
            reach_the_limit(&mut office, role, Some("2999-01-02T14:25:38Z"));
            assert_eq!(office.map().size, before, "{role:?}");
        }
    }
}

/// The user has to know which agent ran out, right where another one is chosen.
#[test]
fn with_a_reached_limit_the_plate_tells_the_agent_and_every_text_is_whole() {
    const MARGIN: f32 = 3.0;
    let now = jiff::Timestamp::now();
    let hours = |hours: i64| (now + jiff::SignedDuration::from_hours(hours)).to_string();
    for time in [
        None,
        Some(hours(2)),
        Some(hours(-2)),
        Some("2999-08-28T08:58:00Z".to_owned()),
        Some("2020-08-28T08:58:00Z".to_owned()),
    ] {
        let mut office = TestOffice::new(1, 2, IN_THE_SMALLEST_WINDOW);
        office.start();
        for role in office.state.roles() {
            reach_the_limit(&mut office, role, time.as_deref());
            let plate = office.map().place_of(role).unwrap().plate;
            let inside = plate.shrink(FRAME_WIDTH).shrink2(vec2(MARGIN, 0.0));
            let texts = office.drawn.texts.iter();
            let texts: Vec<_> = texts.filter(|(_, area)| plate.intersects(*area)).collect();
            let case = format!("{role:?}, {time:?}: {texts:?} in {inside}");

            let agent = people(&office.state)
                .into_iter()
                .find(|one| one.role == role);
            let agent = agent.unwrap().agent;
            assert!(texts.iter().any(|(text, _)| text == agent), "{case}");
            assert!(
                texts.iter().any(|(text, _)| text == texts::CHANGE),
                "{case}"
            );
            for (index, (text, area)) in texts.iter().enumerate() {
                assert!(!text.ends_with('…'), "{text}: {case}");
                assert!(inside.contains_rect(*area), "{text}: {case}");
                for (other, its_area) in &texts[..index] {
                    assert!(!its_area.intersects(*area), "{text}, {other}: {case}");
                }
            }
        }
    }
}

/// Every text of a plate is whole, with the widths of the real letters, in the narrowest plate of each scale of Windows.
#[test]
fn no_text_of_a_plate_is_ever_cut() {
    const AGENTS: [&str; 3] = ["Claude", "Gemini", "Codex"];
    let zone = TimeZone::UTC;
    let now = "2026-12-31T20:00:00Z".parse().unwrap();
    let times = [
        None,
        Some("2026-12-28T08:58:00Z"),
        Some("2026-12-31T08:58:00Z"),
        Some("2027-01-02T00:00:00Z"),
        Some("2028-08-28T08:58:00Z"),
        Some("2888-08-28T08:58:00Z"),
        Some("2025-08-28T08:58:00Z"),
    ]
    .map(|time| time.map(|time| ResetTime::Iso8601(time.to_owned())));
    let statuses = [
        DeskStatus::Waiting,
        DeskStatus::Working,
        DeskStatus::NeedsYou,
        DeskStatus::Finished,
        DeskStatus::Failed,
        DeskStatus::Stopped,
        DeskStatus::LimitReached { resets_at: None },
    ];

    let mut screen = DrawnScreen::new();
    for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
        screen.scale = scale;
        let mut cut = Vec::new();
        screen.drawn(|ui: &mut Ui, tokens: &Tokens| {
            cut.clear();
            let scene = OfficeLife::default().update(
                OfficeFacts::of(&OfficeState::new(UserSettings::default()), now),
                &Moment {
                    now: Instant::now(),
                    time_of_day: time(12, 0, 0, 0),
                    is_minimized: false,
                    is_stopped_for_now: false,
                },
            );
            assert!((ui.pixels_per_point() - scale).abs() < f32::EPSILON);
            let pixel = PixelSize::that_fits(Vec2::ZERO, scale, |_| Vec2::splat(1.0));
            let map = OfficeMap::of(&scene, pixel, |_| 0.0);
            let small = |text: &str| small_line(ui, text, tokens.plate.ink);
            for person in &map.people {
                let width = person.plate.width() - 2.0 * PADDING_OF_A_PLATE.x;
                let mut check = |line: &Line, width: f32| {
                    if one_line(ui, line, width).elided {
                        let needed = one_line(ui, line, f32::INFINITY).size().x;
                        cut.push(format!("{} needs {needed} of {width}", line.text));
                    }
                };
                let same_side = |number| match person.role {
                    Role::Orchestrator => Role::Orchestrator,
                    Role::Implementer(_) => Role::Implementer(number),
                    Role::Reviewer(_) => Role::Reviewer(number),
                };
                for status in &statuses {
                    for number in [1, 2, 10, 28] {
                        let name = texts::role_title(same_side(number));
                        check(&name_line(ui, &name, status, tokens.plate.ink), width);
                    }
                    check(&small(texts::desk_status(status)), width);
                }
                for time in &times {
                    for text in texts::renewal_lines(time.as_ref(), &zone, now) {
                        check(&small(&text), width);
                    }
                }
                let beside_the_button = width - SPACE_BESIDE_CHANGE - change_button_width(ui);
                for agent in AGENTS {
                    check(&small(agent), beside_the_button);
                    let with_its_model = format!("{agent} {}", texts::WITH_DEFAULT_MODEL);
                    check(&small(&with_its_model), width);
                }
            }
        });
        assert!(cut.is_empty(), "at {scale}: {cut:#?}");
    }
}

#[test]
fn the_button_to_change_the_agent_has_one_line() {
    let screen = DrawnScreen::new();
    let drawn = screen.drawn(|ui: &mut Ui, tokens: &Tokens| {
        let place = vec2(change_button_width(ui), HEIGHT_OF_CHANGE);
        let place = Rect::from_min_size(pos2(50.0, 50.0), place);
        another_agent_button(ui, place, Role::Reviewer(1), tokens, &mut Vec::new());
    });
    let text = drawn.place_of(texts::CHANGE).unwrap();
    assert!(text.height() < 1.5 * TEXT_SIZE_OF_A_PLATE, "{text}");
}

#[test]
fn a_model_that_the_user_chose_has_its_own_line() {
    let mut settings = UserSettings::default();
    settings.team.implementers[0].model = Some("claude-opus".to_owned());
    let office = OfficeState::new(settings);
    let screen = DrawnScreen::new();
    screen.drawn(|ui: &mut Ui, tokens: &Tokens| {
        for person in people(&office) {
            let role = person.role;
            let plate = Plate::of(ui, person, tokens);
            let texts: Vec<&str> = plate.lines.iter().map(|line| line.text.as_str()).collect();
            if role == Role::Implementer(1) {
                assert_eq!(texts[1..], ["Claude", "claude-opus"]);
            } else {
                assert_eq!(texts.len(), 2, "{texts:?}");
                assert!(texts[1].ends_with(" (padrão)"), "{texts:?}");
            }
        }
    });
}

/// An empty square would leave the state only in the color.
#[test]
fn every_status_has_its_own_icon() {
    let office = TestOffice::new(1, 1, SPACES[0]);
    let icons = [
        DeskStatus::Waiting,
        DeskStatus::Working,
        DeskStatus::NeedsYou,
        DeskStatus::Finished,
        DeskStatus::Failed,
        DeskStatus::Stopped,
        DeskStatus::LimitReached { resets_at: None },
    ]
    .map(|status| status_icon(&status));
    for (index, icon) in icons.iter().enumerate() {
        assert!(!icons[..index].contains(icon));
        let icon = icon.to_string();
        assert_eq!(drawable(&office.context, &icon), icon);
    }
}
