//! The pictures of the installer: the office at the left side of the first and the last page, and the icon in the
//! corner of the others. One file for each scale of Windows, in the exact size that Inno Setup gives to it, because a
//! pixel that is stretched by a part of itself is a blur.
//!
//! The sizes: <https://jrsoftware.org/ishelp/topic_setup_wizardimagefile.htm> and
//! <https://jrsoftware.org/ishelp/topic_setup_wizardsmallimagefile.htm>, for version 6.6 and later.

use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

use botbullpen::orchestration::Role;
use botbullpen_desktop::office_life::{Moment, OfficeFacts, OfficeLife, Scene, Situation};
use botbullpen_desktop::office_style::OfficeStyle;
use botbullpen_desktop::pixel_art::{PAIR, place_on_the_screen, program_icon};
use jiff::civil::time;

use crate::png;
use crate::scene_painter::{origin_of, paint};
use crate::stage::Stage;

/// Width, height and how many pixels of the screen each pair of the art gets, from 100 % to 250 %.
const LARGE: [(i32, i32, i32); 7] = [
    (202, 386, 2),
    (269, 515, 2),
    (336, 643, 3),
    (403, 772, 3),
    (430, 824, 4),
    (498, 953, 4),
    (534, 1022, 4),
];

/// The side of the square, and the size of the icon in the middle of it, for the same scales.
const SMALL: [(i32, u32); 7] = [
    (58, 48),
    (77, 64),
    (97, 96),
    (116, 96),
    (124, 120),
    (143, 128),
    (159, 128),
];

pub fn write(folder: &Path) -> io::Result<()> {
    let scene = scene();
    for (width, height, scale) in LARGE {
        // Rounded up: what is too much is cut after it is enlarged.
        let art = |side: i32| (side + scale - 1) / scale;
        let picture = part_of_the_office(&scene, art(width), art(height));
        let picture = cropped(&picture.on_a_monitor(scale), (0, 0), (width, height));
        let file = folder.join(format!("escritorio-{width}x{height}.png"));
        png::write(&file, width, &picture.pixels)?;
    }
    for (side, icon) in SMALL {
        let file = folder.join(format!("icone-{side}x{side}.png"));
        png::write(&file, side, &icon_in_the_middle(side, icon))?;
    }
    Ok(())
}

/// Everybody at work in the morning.
fn scene() -> Scene {
    let facts = |situation| OfficeFacts {
        orchestrator: situation,
        implementers: vec![situation],
        reviewers: vec![situation],
        is_running: true,
        outcome: None,
        rejected_by: Vec::new(),
        may_be_corrected: false,
        has_less_movement: false,
        has_balloons: true,
    };
    let start = Instant::now();
    let moment = |seconds| Moment {
        now: start + Duration::from_secs(seconds),
        time_of_day: time(10, 40, 0, 0),
        is_minimized: false,
        is_stopped_for_now: false,
    };
    let mut life = OfficeLife::default();
    life.update(facts(Situation::Waiting), &moment(0));
    life.update(facts(Situation::Working), &moment(1));
    // They walk to the desks.
    life.update(facts(Situation::Working), &moment(20))
}

/// The room of the implementer, who is also the person of the icon, from the wall at the back to the corridor. In the
/// style of a new user. The size is in pairs of pixels of the art.
fn part_of_the_office(scene: &Scene, width: i32, height: i32) -> Stage {
    const WIDTH_OF_THE_OFFICE: i32 = 420;
    /// Only sky is above.
    const TOP: i32 = 44;

    let picture = paint(
        scene,
        OfficeStyle::default(),
        (WIDTH_OF_THE_OFFICE, TOP + height),
    );
    let implementer = scene
        .characters
        .iter()
        .find(|character| matches!(character.role, Role::Implementer(_)))
        .map_or((0, 0), |character| place_on_the_screen(character.at));
    let middle = origin_of(scene, WIDTH_OF_THE_OFFICE).0 + implementer.0;
    let start = ((middle - width / 2) * PAIR, TOP * PAIR);
    cropped(&picture, start, (width * PAIR, height * PAIR))
}

/// The part that starts there and is all inside of the picture.
fn cropped(picture: &Stage, (left, top): (i32, i32), (width, height): (i32, i32)) -> Stage {
    let mut part = Stage::new(width, height);
    part.pixels = (top..top + height)
        .flat_map(|y| (left..left + width).map(move |x| y * picture.width + x))
        .filter_map(|index| picture.pixels.get(usize::try_from(index).ok()?).copied())
        .collect();
    part
}

/// Transparent around it: the page behind is light or dark.
fn icon_in_the_middle(side: i32, icon_size: u32) -> Vec<[u8; 4]> {
    let icon = program_icon(icon_size);
    let (pixels, _) = icon.rgba.as_chunks::<4>();
    let start = (side - icon_size.cast_signed()) / 2;
    let place = |at: i32| {
        usize::try_from(at - start)
            .ok()
            .filter(|at| *at < icon_size as usize)
    };
    (0..side)
        .flat_map(|y| (0..side).map(move |x| (x, y)))
        .map(|(x, y)| match (place(x), place(y)) {
            (Some(x), Some(y)) => pixels[y * icon_size as usize + x],
            _ => [0; 4],
        })
        .collect()
}
