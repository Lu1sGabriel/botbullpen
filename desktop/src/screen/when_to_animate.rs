//! Whether the office moves, from what is known about the window. Only rules: who asks the system is
//! [`living_office`](super::living_office).

use bevy::math::IRect;

use super::window_in_front::{WindowInFront, WindowOwner};

/// What decides it, in one frame.
#[derive(Debug, Clone, Copy, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each one is a fact by itself, and any of them can be true with the others"
)]
pub(super) struct WindowFacts {
    pub(super) is_minimized: bool,
    pub(super) is_in_another_program: bool,
    /// By a full screen, on the monitor where the window is: see [`is_covered_by`].
    pub(super) is_covered: bool,
    /// Two settings of the user.
    pub(super) stops_in_another_program: bool,
    pub(super) has_less_movement: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Animation {
    Moves,
    /// The user sees the office, and wants nothing of it to move by itself.
    StandsStill,
    /// The same, only until the user comes back from another program.
    StandsStillForNow,
    /// Nobody sees the office until the full screen ends, which only another look can tell.
    WaitsForTheFullScreen,
    /// Nobody sees the office until the window comes back, which Windows tells.
    WaitsForTheWindow,
}

impl Animation {
    /// Everybody at the own desk, nobody on the street and no transition. Under a full screen too: what is drawn there is
    /// up to one look old when it ends, and who was on the way would jump in front of the user.
    pub(super) fn is_still(self) -> bool {
        matches!(
            self,
            Self::StandsStill | Self::StandsStillForNow | Self::WaitsForTheFullScreen
        )
    }

    /// It stands still, and will move again. Nobody may be missing then: with less movement, which does not end, people leave
    /// without a goodbye.
    pub(super) fn is_stopped_for_now(self) -> bool {
        matches!(self, Self::StandsStillForNow | Self::WaitsForTheFullScreen)
    }

    /// Nobody can see it, so what is only worth it for who looks has to wait.
    pub(super) fn is_out_of_sight(self) -> bool {
        matches!(self, Self::WaitsForTheFullScreen | Self::WaitsForTheWindow)
    }
}

/// The focus alone never stops the office: the user may have it on a second monitor.
pub(super) fn animation(facts: WindowFacts) -> Animation {
    if facts.is_minimized {
        Animation::WaitsForTheWindow
    } else if facts.has_less_movement {
        Animation::StandsStill
    } else if facts.stops_in_another_program && facts.is_in_another_program {
        Animation::StandsStillForNow
    } else if facts.is_covered && facts.is_in_another_program {
        Animation::WaitsForTheFullScreen
    } else {
        Animation::Moves
    }
}

/// Whether the window in front is a full screen that hides this whole monitor. In doubt it does not: an office that moves
/// for nobody costs little, and one that stops in front of the user looks broken. So no answer about one of the two is a no.
pub(super) fn is_covered_by(front: Option<WindowInFront>, monitor: Option<IRect>) -> bool {
    let (Some(front), Some(monitor)) = (front, monitor) else {
        return false;
    };
    front.owner == WindowOwner::AnotherProgram
        && front.is_visible
        // With a taskbar that hides itself, a maximized window has the size of the monitor too.
        && !front.is_maximized_with_title
        && !front.may_be_transparent
        && front.place.min.cmple(monitor.min).all()
        && front.place.max.cmpge(monitor.max).all()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTHING: WindowFacts = WindowFacts {
        is_minimized: false,
        is_in_another_program: false,
        is_covered: false,
        stops_in_another_program: false,
        has_less_movement: false,
    };
    const AWAY: WindowFacts = WindowFacts {
        is_in_another_program: true,
        ..NOTHING
    };

    #[test]
    fn the_office_moves_unless_nobody_sees_it_or_the_user_does_not_want_it() {
        let table = [
            ("in front", NOTHING, Animation::Moves),
            ("without the focus", AWAY, Animation::Moves),
            (
                "in front, with the setting",
                WindowFacts {
                    stops_in_another_program: true,
                    ..NOTHING
                },
                Animation::Moves,
            ),
            (
                "without the focus, with the setting",
                WindowFacts {
                    stops_in_another_program: true,
                    ..AWAY
                },
                Animation::StandsStillForNow,
            ),
            (
                "covered",
                WindowFacts {
                    is_covered: true,
                    ..AWAY
                },
                Animation::WaitsForTheFullScreen,
            ),
            (
                "covered at the last look, and in front now",
                WindowFacts {
                    is_covered: true,
                    ..NOTHING
                },
                Animation::Moves,
            ),
            // It needs no look: the focus comes back with a message of Windows.
            (
                "covered, with the setting",
                WindowFacts {
                    is_covered: true,
                    stops_in_another_program: true,
                    ..AWAY
                },
                Animation::StandsStillForNow,
            ),
            (
                "less movement",
                WindowFacts {
                    has_less_movement: true,
                    ..NOTHING
                },
                Animation::StandsStill,
            ),
            // It is the choice that does not end, and nothing walks in it that could jump after the full screen.
            (
                "less movement, covered",
                WindowFacts {
                    has_less_movement: true,
                    is_covered: true,
                    ..AWAY
                },
                Animation::StandsStill,
            ),
            (
                "less movement, and the setting too",
                WindowFacts {
                    has_less_movement: true,
                    stops_in_another_program: true,
                    ..AWAY
                },
                Animation::StandsStill,
            ),
            (
                "minimized",
                WindowFacts {
                    is_minimized: true,
                    ..AWAY
                },
                Animation::WaitsForTheWindow,
            ),
            (
                "minimized, with everything else",
                WindowFacts {
                    is_minimized: true,
                    is_in_another_program: true,
                    is_covered: true,
                    stops_in_another_program: true,
                    has_less_movement: true,
                },
                Animation::WaitsForTheWindow,
            ),
        ];
        for (case, facts, expected) in table {
            assert_eq!(animation(facts), expected, "{case}");
        }
    }

    #[test]
    fn to_stand_still_to_be_out_of_sight_and_to_end_are_three_things() {
        let table = [
            (Animation::Moves, false, false, false),
            (Animation::StandsStill, true, false, false),
            (Animation::StandsStillForNow, true, false, true),
            (Animation::WaitsForTheFullScreen, true, true, true),
            // It has no picture that could jump: the first one after it is new.
            (Animation::WaitsForTheWindow, false, true, false),
        ];
        for (animation, is_still, is_out_of_sight, is_stopped_for_now) in table {
            assert_eq!(
                animation.is_stopped_for_now(),
                is_stopped_for_now,
                "{animation:?}"
            );
            assert_eq!(animation.is_still(), is_still, "{animation:?}");
            assert_eq!(
                animation.is_out_of_sight(),
                is_out_of_sight,
                "{animation:?}"
            );
        }
    }

    /// The main monitor, at 150 %, and another one at its left, at 100 % and with another height. Windows gives the places
    /// in pixels to a program that knows the scale of each monitor, and winit makes this one know it.
    const MAIN: IRect = rect(0, 0, 2560, 1440);
    const LEFT: IRect = rect(-1920, 200, 0, 1280);

    const fn rect(left: i32, top: i32, right: i32, bottom: i32) -> IRect {
        IRect {
            min: bevy::math::IVec2::new(left, top),
            max: bevy::math::IVec2::new(right, bottom),
        }
    }

    /// As a game, a film and a browser in full screen are.
    const fn full_screen_on(monitor: IRect) -> WindowInFront {
        WindowInFront {
            owner: WindowOwner::AnotherProgram,
            place: monitor,
            is_visible: true,
            is_maximized_with_title: false,
            may_be_transparent: false,
        }
    }

    #[test]
    fn a_full_screen_covers_only_its_own_monitor() {
        let covers = |front, monitor| is_covered_by(Some(front), Some(monitor));
        assert!(covers(full_screen_on(MAIN), MAIN));
        assert!(covers(full_screen_on(LEFT), LEFT));
        assert!(!covers(full_screen_on(MAIN), LEFT));
        assert!(!covers(full_screen_on(LEFT), MAIN));

        let on_both = full_screen_on(rect(-1920, 0, 2560, 1440));
        assert!(covers(on_both, MAIN));
        assert!(covers(on_both, LEFT));
    }

    /// As when somebody unplugs the monitor between two questions.
    #[test]
    fn without_an_answer_of_the_system_nothing_is_covered() {
        assert!(!is_covered_by(Some(full_screen_on(MAIN)), None));
        assert!(!is_covered_by(None, Some(MAIN)));
        assert!(!is_covered_by(None, None));
    }

    #[test]
    fn what_is_not_a_full_screen_of_another_program_covers_nothing() {
        let full = full_screen_on(MAIN);
        let table = [
            (
                "a maximized window, above the taskbar",
                WindowInFront {
                    place: rect(-8, -8, 2568, 1400),
                    is_maximized_with_title: true,
                    ..full
                },
            ),
            (
                "a maximized window, with a taskbar that hides itself",
                WindowInFront {
                    place: rect(-8, -8, 2568, 1448),
                    is_maximized_with_title: true,
                    ..full
                },
            ),
            (
                "a window without a title that leaves the taskbar free",
                WindowInFront {
                    place: rect(0, 0, 2560, 1392),
                    ..full
                },
            ),
            (
                "one column of the monitor is free",
                WindowInFront {
                    place: rect(0, 0, 2559, 1440),
                    ..full
                },
            ),
            (
                "a part of it is in another monitor",
                WindowInFront {
                    place: rect(10, 0, 2570, 1440),
                    ..full
                },
            ),
            (
                "a window of this program",
                WindowInFront {
                    owner: WindowOwner::ThisProgram,
                    ..full
                },
            ),
            (
                "the desktop, after a click on it",
                WindowInFront {
                    owner: WindowOwner::Shell,
                    ..full
                },
            ),
            (
                "a window that is not shown",
                WindowInFront {
                    is_visible: false,
                    ..full
                },
            ),
            (
                "the panel of the video card, over everything",
                WindowInFront {
                    may_be_transparent: true,
                    ..full
                },
            ),
        ];
        for (case, front) in table {
            assert!(!is_covered_by(Some(front), Some(MAIN)), "{case}");
        }
    }
}
