//! The sky at each hour, and that nothing in it jumps.

use super::*;

fn at(hour: i8, minute: i8) -> Sky {
    Sky::at(time(hour, minute, 0, 0))
}

fn is_close(one: f64, other: f64) -> bool {
    (one - other).abs() < 0.001
}

#[test]
fn each_hour_has_its_phase_and_its_light() {
    use SkyLight::{Moon, Sun};
    use SkyPhase::{Dawn, Day, Dusk, Night};
    let expected = [
        (0, 0, Night, Moon),
        (3, 0, Night, Moon),
        (5, 29, Night, Moon),
        (5, 30, Dawn, Moon),
        (5, 59, Dawn, Moon),
        (6, 0, Dawn, Sun),
        (6, 29, Dawn, Sun),
        (6, 30, Day, Sun),
        (12, 0, Day, Sun),
        (17, 29, Day, Sun),
        (17, 30, Dusk, Sun),
        (17, 59, Dusk, Sun),
        (18, 0, Dusk, Moon),
        (18, 29, Dusk, Moon),
        (18, 30, Night, Moon),
        (23, 59, Night, Moon),
    ];

    for (hour, minute, phase, light) in expected {
        let sky = at(hour, minute);
        assert_eq!((sky.phase, sky.light), (phase, light), "{hour}:{minute}");
        assert_eq!(sky.is_dark, light == Moon, "{hour}:{minute}");
    }
}

#[test]
fn the_sun_and_the_moon_cross_the_sky_in_an_arc() {
    for (hour, across, height) in [
        (6, 0.0, 0.0),
        (9, 0.25, 0.707),
        (12, 0.5, 1.0),
        (15, 0.75, 0.707),
        (18, 0.0, 0.0),
        (21, 0.25, 0.707),
        (0, 0.5, 1.0),
        (3, 0.75, 0.707),
    ] {
        let place = at(hour, 0).light_at;
        assert!(is_close(place.across, across), "{hour}: {place:?}");
        assert!(is_close(place.height, height), "{hour}: {place:?}");
    }
}

/// Every second of a day, and the first one of the next day.
#[test]
fn nothing_jumps_at_any_second_of_the_day() {
    let every_second = (0..24).flat_map(|hour| {
        (0..60).flat_map(move |minute| (0..60).map(move |second| time(hour, minute, second, 0)))
    });
    let mut before = Sky::at(time(23, 59, 59, 0));
    for moment in every_second {
        let sky = Sky::at(moment);
        assert!(
            (sky.daylight() - before.daylight()).abs() < 0.001,
            "the colors at {moment}"
        );
        assert!((0.0..=1.0).contains(&sky.progress), "{moment}");
        assert!(
            (sky.light_at.height - before.light_at.height).abs() < 0.001,
            "the light at {moment}"
        );
        if sky.light == before.light {
            assert!((sky.light_at.across - before.light_at.across).abs() < 0.001);
        } else {
            // They only change places where nobody sees them.
            assert!(sky.light_at.height < 0.001 && before.light_at.height < 0.001);
        }
        for (now, last) in sky.clouds.iter().zip(before.clouds) {
            let moved = (now.across - last.across).rem_euclid(1.0);
            assert!(moved < 0.001, "a cloud at {moment}");
        }
        before = sky;
    }
}
