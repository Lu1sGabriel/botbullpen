//! The sky behind the windows, only from the hour of the computer. It keeps nothing between two frames, so a
//! clock that goes back is not a special case.

use std::f64::consts::PI;

use jiff::civil::Time;

use super::rhythm::{SUNRISE_HOUR, SUNSET_HOUR, TWILIGHT_HOURS};

const HOURS_IN_A_DAY: f64 = 24.0;
const HALF_TWILIGHT: f64 = TWILIGHT_HOURS / 2.0;

/// The height of each cloud, where it is at midnight, and how many times it crosses the sky in a day. That is a
/// whole number, so that no cloud jumps at midnight.
const CLOUDS: [(f64, f64, f64); 3] = [(0.8, 0.1, 40.0), (0.55, 0.45, 32.0), (0.7, 0.8, 48.0)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkyPhase {
    Night,
    /// From the colors of the night to the ones of the day.
    Dawn,
    Day,
    /// From the colors of the day to the ones of the night.
    Dusk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkyLight {
    Sun,
    Moon,
}

/// A place in the sky. Both go from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkyPoint {
    /// From the left to the right.
    pub across: f64,
    /// From the horizon, where nothing is seen behind the city, to the top.
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sky {
    pub phase: SkyPhase,
    /// How much of the phase already passed, from 0 to 1.
    pub progress: f64,
    pub light: SkyLight,
    pub light_at: SkyPoint,
    /// Something that reaches the right side starts again on the left, so it has to be drawn from outside of the
    /// sky to outside of it.
    pub clouds: [SkyPoint; CLOUDS.len()],
    /// The moon is up: there are stars, and the lamps and the windows of the city are on.
    pub is_dark: bool,
}

impl Sky {
    #[must_use]
    pub fn at(time: Time) -> Self {
        let hour = f64::from(time.hour())
            + f64::from(time.minute()) / 60.0
            + f64::from(time.second()) / 3600.0;
        let (phase, progress) = phase_at(hour);
        let is_dark = !(SUNRISE_HOUR..SUNSET_HOUR).contains(&hour);
        let (light, across) = if is_dark {
            (SkyLight::Moon, part_of(hour, SUNSET_HOUR, SUNRISE_HOUR))
        } else {
            (SkyLight::Sun, part_of(hour, SUNRISE_HOUR, SUNSET_HOUR))
        };
        Self {
            phase,
            progress,
            light,
            light_at: SkyPoint {
                across,
                height: (across * PI).sin(),
            },
            clouds: CLOUDS.map(|(height, start, crossings)| SkyPoint {
                across: (start + crossings * hour / HOURS_IN_A_DAY).fract(),
                height,
            }),
            is_dark,
        }
    }

    /// How much of the colors is of the day, from 0 to 1. It never jumps.
    #[must_use]
    pub fn daylight(&self) -> f64 {
        match self.phase {
            SkyPhase::Night => 0.0,
            SkyPhase::Dawn => self.progress,
            SkyPhase::Day => 1.0,
            SkyPhase::Dusk => 1.0 - self.progress,
        }
    }
}

fn phase_at(hour: f64) -> (SkyPhase, f64) {
    let dawn = SUNRISE_HOUR - HALF_TWILIGHT;
    let day = SUNRISE_HOUR + HALF_TWILIGHT;
    let dusk = SUNSET_HOUR - HALF_TWILIGHT;
    let night = SUNSET_HOUR + HALF_TWILIGHT;
    let (phase, start, end) = if hour < dawn || hour >= night {
        (SkyPhase::Night, night, dawn)
    } else if hour < day {
        (SkyPhase::Dawn, dawn, day)
    } else if hour < dusk {
        (SkyPhase::Day, day, dusk)
    } else {
        (SkyPhase::Dusk, dusk, night)
    };
    (phase, part_of(hour, start, end))
}

/// How much of the time between two hours passed, also when midnight is between them.
fn part_of(hour: f64, start: f64, end: f64) -> f64 {
    let since = |other: f64| (other - start).rem_euclid(HOURS_IN_A_DAY);
    since(hour) / since(end)
}
