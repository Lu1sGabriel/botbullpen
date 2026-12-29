//! The panel where the user chooses how somebody looks, with the mouse and the keyboard.

use bevy_egui::egui::accesskit::{Action, ActionRequest, TreeId};
use bevy_egui::egui::{Vec2, vec2};

use super::permission_card::running;
use super::*;
use crate::office_state::LookTab;
use crate::pixel_art::{HairStyle, LookPart, Material, PersonLook, Top};
use crate::screen::drawn_screen::LEAST_WINDOW;
use crate::texts::looks as words;

const WHO: Role = Role::Implementer(1);
const TABS: [LookTab; 5] = [
    LookTab::Body,
    LookTab::Hair,
    LookTab::Face,
    LookTab::Clothes,
    LookTab::Extras,
];

fn with_the_panel(size: Vec2) -> DrawnWindow {
    let mut window = DrawnWindow::new(TestWindow::new(0));
    window.screen.window = size;
    window.window.act(UserAction::ReduceMotion(true));
    window.window.act(UserAction::OpenLook(WHO));
    window.frame(Vec::new());
    window.frame(Vec::new());
    window
}

impl DrawnWindow {
    fn tab(&mut self, tab: LookTab) {
        self.window.act(UserAction::OpenLookTab(WHO, tab));
        self.frame(Vec::new());
        self.frame(Vec::new());
    }

    fn draft(&mut self) -> PersonLook {
        self.window.office().drafted_look(WHO).unwrap()
    }

    fn saved(&mut self) -> PersonLook {
        self.window.office().settings().looks.of(WHO)
    }

    /// With the keyboard, which also brings it into sight.
    fn choose(&mut self, name: &str) {
        for _ in 0..200 {
            let focused = self.drawn.name_of_the_focus();
            if focused == Some(name) {
                self.press(Key::Enter);
                self.frame(Vec::new());
                return;
            }
            self.press(Key::Tab);
        }
        panic!("the keyboard does not reach {name}");
    }
}

/// From the settings and back, only with the keyboard.
#[test]
fn a_look_is_chosen_in_the_drawing_and_seen_in_the_office_when_it_is_saved() {
    let mut window = DrawnWindow::new(TestWindow::new(0));
    window.window.act(UserAction::OpenSettings);
    window.frame(Vec::new());
    let of_the_settings = words::change_the_look_of(&texts::role_title(WHO));
    window.choose(&of_the_settings);
    window.choose(words::tab_name(LookTab::Hair));
    window.choose("Tranças, Cabelo");
    assert_eq!(window.draft().hair_style, HairStyle::Braids);
    assert_eq!(window.saved(), PersonLook::of(WHO));
    window.choose(words::SAVE);
    assert_eq!(window.saved().hair_style, HairStyle::Braids);
    assert_eq!(window.window.office().panel(), Panel::Settings);
    window.frame(Vec::new());
    assert_eq!(
        window.drawn.name_of_the_focus(),
        Some(of_the_settings.as_str())
    );
}

#[test]
fn it_opens_from_the_person_and_cancel_goes_back_there() {
    let mut window = DrawnWindow::new(TestWindow::new(0));
    let adjustments = Panel::Person {
        role: WHO,
        tab: PersonTab::Adjustments,
    };
    // What is arriving takes no click.
    window.window.act(UserAction::ReduceMotion(true));
    window.window.office().show_panel(adjustments);
    window.frame(Vec::new());
    window.frame(Vec::new());
    window.click(words::CHANGE_THE_LOOK);
    window.click(words::BY_CHANCE);
    assert_ne!(window.draft(), PersonLook::of(WHO));
    window.click(words::USE_THE_DEFAULT);
    assert_eq!(window.draft(), PersonLook::of(WHO));
    window.click(words::BY_CHANCE);
    window.click(words::CANCEL);
    assert_eq!(window.saved(), PersonLook::of(WHO));
    assert_eq!(window.window.office().panel(), adjustments);
}

/// Each one has a name for the screen reader, and the ones that do not go with the rest cannot be chosen.
#[test]
fn every_option_is_offered_by_name_and_only_what_works_can_be_chosen() {
    let mut window = with_the_panel(vec2(1400.0, 1000.0));
    let mut look = PersonLook::of(WHO);
    look.hair_style = HairStyle::Bun;
    window.window.act(UserAction::DraftLook(WHO, look));
    let mut count = 0;
    let mut count_of_the_off = 0;
    for tab in TABS {
        window.tab(tab);
        for part in LookPart::IN_ORDER {
            for option in look.with_each(part) {
                let clash = option.clash(WHO);
                let name = words::option_name(part, &option, clash);
                let Some((_, node)) = window.drawn.node(&name) else {
                    continue;
                };
                assert_eq!(node.is_disabled(), clash.is_some(), "{name}");
                count += 1;
                count_of_the_off += usize::from(clash.is_some());
            }
        }
    }
    let offered: usize = LookPart::IN_ORDER
        .into_iter()
        .filter(|part| look.shows(*part))
        .map(|part| look.with_each(part).len())
        .sum();
    assert_eq!(count, offered);
    assert!(count_of_the_off > 2, "{count_of_the_off}");
}

/// An explanation above comes or goes with some of them.
#[test]
fn the_keyboard_stays_on_the_option_that_it_chose() {
    let usual = PersonLook::of(WHO);
    let on_a_colored_chair = PersonLook {
        chair: Some(Material::Mint),
        clothes: Top::Dress,
        ..usual
    };
    let mut window = with_the_panel(vec2(1400.0, 1000.0));
    let mut count = 0;
    for look in [usual, on_a_colored_chair] {
        assert_eq!(look.clash(WHO), None);
        for tab in TABS {
            window.window.act(UserAction::DraftLook(WHO, look));
            window.tab(tab);
            for part in LookPart::IN_ORDER {
                for option in look.with_each(part) {
                    if option == look || option.clash(WHO).is_some() {
                        continue;
                    }
                    window.window.act(UserAction::DraftLook(WHO, look));
                    window.frame(Vec::new());
                    let name = words::option_name(part, &option, None);
                    let Some((button, _)) = window.drawn.node(&name) else {
                        continue;
                    };
                    window.frame(vec![Event::AccessKitActionRequest(ActionRequest {
                        action: Action::Focus,
                        target_tree: TreeId::ROOT,
                        target_node: button,
                        data: None,
                    })]);
                    window.press(Key::Enter);
                    window.frame(Vec::new());
                    assert_eq!(window.draft(), option, "{name}");
                    let focused = window.drawn.name_of_the_focus();
                    // The name of the part may depend on the choice.
                    let name = words::option_name(part, &option, None);
                    assert_eq!(focused, Some(name.as_str()));
                    count += 1;
                }
            }
        }
    }
    assert!(count > 130, "{count}");
}

/// The button turns itself off, and what is off has no focus.
#[test]
fn the_keyboard_goes_to_the_button_beside_the_default_one() {
    let mut window = with_the_panel(vec2(1400.0, 1000.0));
    let another = PersonLook::by_chance(WHO, 5);
    window.window.act(UserAction::DraftLook(WHO, another));
    window.frame(Vec::new());
    window.choose(words::USE_THE_DEFAULT);
    assert_eq!(window.draft(), PersonLook::of(WHO));
    window.frame(Vec::new());
    assert_eq!(window.drawn.name_of_the_focus(), Some(words::BY_CHANCE));
}

/// The buttons and the tabs are always whole: only the options scroll.
#[test]
fn everything_fits_in_a_small_window_and_with_a_large_zoom() {
    let sizes = [
        (LEAST_WINDOW, 1.0),
        (LEAST_WINDOW, 1.5),
        (vec2(1920.0, 1080.0), 1.5),
        (vec2(1920.0, 1080.0), 1.0),
    ];
    for (size, zoom) in sizes {
        for is_enlarged in [false, true] {
            let mut window = with_the_panel(size);
            window.screen.zoom(zoom);
            window.window.act(UserAction::EnlargePanel(is_enlarged));
            for tab in TABS {
                window.tab(tab);
                let case = format!("{size} {zoom} {is_enlarged} {tab:?}");
                let tabs = TABS.map(words::tab_name);
                let buttons = [
                    words::BY_CHANCE,
                    words::USE_THE_DEFAULT,
                    words::CANCEL,
                    words::SAVE,
                    texts::CLOSE,
                ];
                for text in tabs.into_iter().chain(buttons) {
                    let is_cut = window.drawn.cut_texts.iter().any(|(cut, _)| cut == text);
                    assert!(!is_cut, "{case}: {text} is cut");
                    assert!(window.drawn.place_of(text).is_some(), "{case}: no {text}");
                }
                let right_of = |name: &str| {
                    let (_, node) = window.drawn.node(name).unwrap();
                    node.bounds().unwrap().x1
                };
                let end = right_of(words::SAVE);
                let look = window.window.office().drafted_look(WHO).unwrap();
                for part in LookPart::IN_ORDER {
                    for option in look.with_each(part) {
                        let name = words::option_name(part, &option, option.clash(WHO));
                        if window.drawn.node(&name).is_some() {
                            let right = right_of(&name);
                            assert!(right <= end, "{case}: {name} ends at {right} of {end}");
                        }
                    }
                }
                let person = words::drawing_of(&texts::role_title(WHO));
                let (_, person) = window.drawn.node(&person).unwrap();
                let height = person.bounds().unwrap().height();
                assert!(height >= 130.0, "{case}: only {height}");
            }
        }
    }
}

#[test]
fn a_permission_request_takes_the_place_of_the_look() {
    let mut window = running();
    window.window.act(UserAction::ReduceMotion(true));
    window.window.act(UserAction::OpenLook(WHO));
    window.frame(Vec::new());
    window.click(words::BY_CHANCE);
    let draft = window.draft();
    assert_ne!(draft, PersonLook::of(WHO));
    let (_, decision) = window.window.receive_readable_request();
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert!(window.window.office().panel_shows_current_request());
    assert!(window.drawn.place_of(words::SAVE).is_none());
    let place = window.drawn.place_of(texts::DENY).unwrap();
    for _ in 0..5 {
        window.frame(Vec::new());
        assert_eq!(window.drawn.place_of(texts::DENY), Some(place));
    }
    assert!(decision.try_recv().is_err());
    assert_eq!(window.draft(), draft);
}

/// What is not on the screen is not in the memory.
#[test]
fn the_pictures_are_released_when_the_panel_closes() {
    let mut window = DrawnWindow::new(TestWindow::new(0));
    window.window.act(UserAction::ReduceMotion(true));
    window.frame(Vec::new());
    let before = window.screen.pictures();
    window.window.act(UserAction::OpenLook(WHO));
    window.tab(LookTab::Hair);
    let of_a_tab = window.screen.pictures();
    assert!(of_a_tab > before + 5, "{before} and {of_a_tab}");
    for _ in 0..30 {
        window.click(words::BY_CHANCE);
        window.frame(Vec::new());
    }
    assert!(window.screen.pictures() <= of_a_tab + 12);
    window.press(Key::Escape);
    window.frame(Vec::new());
    assert_eq!(window.window.office().panel(), Panel::Closed);
    assert_eq!(window.screen.pictures(), before);
}

#[test]
fn the_person_moves_only_while_the_panel_is_open_and_with_the_whole_movement() {
    let mut window = TestWindow::new(0);
    window.settle();
    let is_soon = |window: &TestWindow| {
        let living = window.app.world().resource::<LivingOffice>();
        let next = living.next_frame.unwrap();
        next.saturating_duration_since(Instant::now()) <= 2 * FRAME
    };
    window.frame();
    assert!(!is_soon(&window));
    window.act(UserAction::OpenLook(WHO));
    window.frame();
    assert!(is_soon(&window));
    window.act(UserAction::ReduceMotion(true));
    window.frame();
    assert!(!is_soon(&window));
}
