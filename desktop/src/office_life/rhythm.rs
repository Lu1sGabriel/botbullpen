//! Every speed, duration and hour of the living office, in one place. They are fixed in the code because they
//! are only the taste of a decoration: nothing waits for them.

use std::time::Duration;

/// The shortest time between two frames: 12 per second, the pace of pixel art.
pub const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 12);
/// How often an office at rest changes: somebody breathes, and the sky moves.
pub const REST_BEAT: Duration = Duration::from_secs(5);
/// The hands of who types, and the lines on the screen of the computer.
pub(super) const TYPING_BEAT: Duration = FRAME.saturating_mul(2);
pub(super) const WALKING_BEAT: Duration = FRAME.saturating_mul(2);
pub(super) const CELEBRATING_BEAT: Duration = FRAME.saturating_mul(3);
/// Slow, because somebody may wait for the user for a long time.
pub(super) const WAVING_BEAT: Duration = Duration::from_millis(500);

/// How long who waits keeps doing the same: standing, drinking coffee or looking out of the window.
pub(super) const HABIT_TIME: Duration = Duration::from_secs(20);
pub(super) const CELEBRATION_TIME: Duration = Duration::from_secs(4);
/// The messenger stops beside the desk to deliver the sheet.
pub(super) const HANDING_OVER_TIME: Duration = Duration::from_millis(700);
/// Between two pieces of a room that is built or taken apart.
pub(super) const PIECE_TIME: Duration = Duration::from_millis(200);

/// To walk over one tile.
pub(super) const STEP_TIME: Duration = Duration::from_millis(280);
/// In a large team the steps get faster, so that no walk in the building takes longer than this.
pub(super) const LONGEST_WALK: Duration = Duration::from_secs(8);
/// How many times faster a messenger who is late walks.
pub(super) const HURRY: u32 = 2;

/// Between two people who come in or go out together.
pub(super) const GAP_AT_THE_DOOR: Duration = Duration::from_millis(700);
/// How long everybody stays after the end of a run, for the user to see who did the work.
pub(super) const FAREWELL_TIME: Duration = Duration::from_secs(15);
/// The hand that says goodbye.
pub(super) const GOODBYE_TIME: Duration = Duration::from_secs(2);

/// How often somebody may get up for a break. It is a multiple of [`REST_BEAT`], like the length of a break, for the
/// office at rest not to wake up more often because of them.
pub(super) const BREAK_BEAT: Duration = Duration::from_secs(20);
pub(super) const SHORTEST_BREAK: Duration = Duration::from_secs(30);

pub(super) const SUNRISE_HOUR: f64 = 6.0;
pub(super) const SUNSET_HOUR: f64 = 18.0;
/// How long the colors of the sky take to change, half before the sunrise or the sunset and half after it.
pub(super) const TWILIGHT_HOURS: f64 = 1.0;
