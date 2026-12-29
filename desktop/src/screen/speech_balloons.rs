//! The balloons with words over the heads of the people.
//!
//! They are only painted: nobody clicks on them, the keyboard does not stop there, and a screen reader does not hear
//! them, because the messages of the person have the whole text. Who speaks and for how long is decided in
//! [`office_life`](crate::office_life).
//!
//! What the agent told has the color that its texts have in the panels ([`agent_text`](super::agent_text)), and only the
//! verb of what it does is of the program.

use std::sync::Arc;

use bevy_egui::egui::text::{LayoutJob, TextWrapping};
use bevy_egui::egui::{Color32, Galley, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2};
use bevy_egui::egui::{pos2, vec2};
use botbullpen::orchestration::Role;

use super::agent_text::drawable;
use super::lettering::reading_font;
use super::office_map::{OfficeMap, PixelSize};
use super::pixel_frame::{
    FrameColors, LEAST_WIDTH_WITH_A_TAIL, SHORTEST_TAIL, line_of, pixel_frame, tail_of_a_frame,
};
use super::theme::Tokens;
use crate::office_life::{Character, Scene, Spoken, Words};
use crate::pixel_art::{height_of_head, place_on_the_screen};

/// The same as the small texts of the plates.
const TEXT_SIZE: f32 = 13.0;
/// Between the frame and the words.
const PADDING: Vec2 = vec2(5.0, 3.0);
/// Around what the agent told, when there is a verb before it.
const PADDING_OF_A_CHIP: Vec2 = vec2(3.0, 0.0);
const SPACE_AFTER_THE_VERB: f32 = 4.0;
/// Between the words of a messenger and the answer below them.
const SPACE_OVER_THE_ANSWER: f32 = 2.0;
/// While it appears or leaves, in lines of the frame.
const SMALL: Vec2 = vec2(13.0, 9.0);
const _: () = assert!(SMALL.x >= LEAST_WIDTH_WITH_A_TAIL);
/// In pixels of the monitor. The width of a text has the error of a division, and that is not one more pixel.
const ERROR_OF_A_WIDTH: f32 = 0.1;
/// Between the point of a balloon and the hair, in pairs of pixels of the art.
const SPACE_OVER_THE_HEAD: f32 = 1.0;
/// The picture of a drawn balloon around its point, in pairs of pixels of the art.
const LEFT_OF_A_DRAWN_ONE: f32 = 7.0;
const RIGHT_OF_A_DRAWN_ONE: f32 = 13.0;
const HEIGHT_OF_A_DRAWN_ONE: f32 = 19.0;

pub(super) fn speech_balloons(
    ui: &Ui,
    scene: &Scene,
    map: &OfficeMap,
    pixel: PixelSize,
    tokens: &Tokens,
) {
    for balloon in balloons_with_a_place(ui, scene, map, pixel, tokens) {
        balloon.paint(ui, tokens);
    }
}

/// One that has a place of its own.
struct SpeechBalloon<'a> {
    spoken: &'a Spoken,
    /// The frame, without the tail.
    area: Rect,
    /// Where the tail points to.
    head: Pos2,
    layout: Layout,
}

/// No place is a reason not to show one: a name, somebody else's balloon and the end of what is seen are more important.
fn balloons_with_a_place<'a>(
    ui: &Ui,
    scene: &'a Scene,
    map: &OfficeMap,
    pixel: PixelSize,
    tokens: &Tokens,
) -> Vec<SpeechBalloon<'a>> {
    if scene.spoken.is_empty() {
        return Vec::new();
    }
    let drawn = scene.characters.iter();
    let drawn = drawn.filter(|character| character.balloon.is_some());
    let mut taken: Vec<Rect> = map
        .people
        .iter()
        .map(|person| person.plate)
        .chain(map.free_rooms.iter().map(|room| room.button))
        .chain(drawn.map(|character| area_of_a_drawn_one(character, map, pixel)))
        .collect();
    let tail = SHORTEST_TAIL * line_of(ui.painter());
    let mut balloons = Vec::new();
    for spoken in &scene.spoken {
        // The words of who is out of sight are not even laid out.
        let place = Place::of(spoken, scene, map, pixel, tail)
            .filter(|place| ui.clip_rect().intersects(place.column));
        let balloon = place.and_then(|place| place.balloon(ui, spoken, &taken, tokens));
        if let Some(balloon) = balloon {
            taken.push(balloon.area);
            balloons.push(balloon);
        }
    }
    balloons
}

/// Where the balloon of somebody can be.
struct Place {
    /// The columns of the people never touch each other, so who speaks inside of one covers nobody of another.
    column: Rect,
    head: Pos2,
    /// The lowest line of the frame.
    bottom: f32,
}

impl Place {
    fn of(
        spoken: &Spoken,
        scene: &Scene,
        map: &OfficeMap,
        pixel: PixelSize,
        tail: f32,
    ) -> Option<Self> {
        let character_of = |role: Role| scene.characters.iter().find(|one| one.role == role);
        let head = top_of_the_head(character_of(spoken.role)?, map, pixel);
        // The answer of the other one comes later, and the words do not move for it.
        let answer = spoken
            .beside
            .and_then(character_of)
            .map_or(f32::INFINITY, |listener| {
                area_of_a_drawn_one(listener, map, pixel).top() - SPACE_OVER_THE_ANSWER
            });
        Some(Self {
            column: map.place_of(spoken.beside.unwrap_or(spoken.role))?.column,
            head,
            bottom: (head.y - tail).min(answer),
        })
    }

    /// With one row less where two do not fit, and `None` where not even one does.
    ///
    /// It is measured in pixels of the monitor, so that every line of the frame has the same thickness. A width that does
    /// not fit is a reason not to show the balloon, and never an error.
    fn balloon<'a>(
        &self,
        ui: &Ui,
        spoken: &'a Spoken,
        taken: &[Rect],
        tokens: &Tokens,
    ) -> Option<SpeechBalloon<'a>> {
        let pixels = ui.painter().pixels_per_point();
        let around = around_the_words(ui);
        let least = SMALL * line_of(ui.painter());
        let left = (self.column.left() * pixels).ceil();
        let right = (self.column.right() * pixels).floor();
        let bottom = (self.bottom * pixels).floor();
        // egui rounds the width that it is asked for to a point, and the place of the last letter to a pixel.
        let rounding = 1.0 + 1.0 / pixels;
        let width = (right - left) / pixels - 2.0 * around.x - rounding;
        let rows: &[usize] = if spoken.is_small { &[0] } else { &[2, 1] };
        rows.iter().find_map(|rows| {
            let layout = Layout::of(ui, &spoken.words, width, *rows, tokens);
            let size = (layout.size + 2.0 * around).max(least) * pixels;
            let size = (size - Vec2::splat(ERROR_OF_A_WIDTH)).ceil();
            if left + size.x > right {
                return None;
            }
            let over_the_head = (self.head.x * pixels - size.x / 2.0).round();
            let corner = pos2(over_the_head.min(right - size.x).max(left), bottom - size.y);
            let area = Rect::from_min_size(corner, size) / pixels;
            let is_free = ui.clip_rect().contains_rect(area)
                && !taken.iter().any(|other| other.intersects(area));
            is_free.then_some(SpeechBalloon {
                spoken,
                area,
                head: self.head,
                layout,
            })
        })
    }
}

/// Between the end of a balloon and its words.
fn around_the_words(ui: &Ui) -> Vec2 {
    Vec2::splat(2.0 * line_of(ui.painter())) + PADDING
}

impl SpeechBalloon<'_> {
    fn paint(self, ui: &Ui, tokens: &Tokens) {
        let (edge, fill) = match *self.spoken.words {
            Words::Said(_) => (tokens.outside_edge, tokens.outside),
            Words::Doing { .. } => (tokens.edge, tokens.panel),
        };
        let colors = FrameColors {
            outline: tokens.outline,
            edge,
            fill,
        };
        let painter = ui.painter();
        painter.add(pixel_frame(painter, self.area, colors));
        painter.add(tail_of_a_frame(painter, self.area, self.head, colors));
        let corner = self.area.min + around_the_words(ui);
        self.layout.paint(ui, corner, tokens);
    }
}

fn top_of_the_head(character: &Character, map: &OfficeMap, pixel: PixelSize) -> Pos2 {
    let (x, y) = place_on_the_screen(character.at);
    let y = y - height_of_head(character.pose);
    #[expect(
        clippy::cast_precision_loss,
        reason = "a place in the office is far from the limits"
    )]
    let place = vec2(x as f32, y as f32 - SPACE_OVER_THE_HEAD);
    map.origin + place * pixel.points
}

/// Where the picture of a drawn balloon of this person is, or would be.
fn area_of_a_drawn_one(character: &Character, map: &OfficeMap, pixel: PixelSize) -> Rect {
    let point = top_of_the_head(character, map, pixel);
    Rect::from_min_max(
        point - vec2(LEFT_OF_A_DRAWN_ONE, HEIGHT_OF_A_DRAWN_ONE) * pixel.points,
        point + vec2(RIGHT_OF_A_DRAWN_ONE, 0.0) * pixel.points,
    )
}

/// The words, each piece at its place from the corner.
struct Layout {
    pieces: Vec<Piece>,
    size: Vec2,
}

struct Piece {
    at: Vec2,
    text: Arc<Galley>,
    is_a_chip: bool,
}

impl Layout {
    /// Without rows it is empty.
    fn of(ui: &Ui, words: &Words, width: f32, rows: usize, tokens: &Tokens) -> Self {
        let lay_out = |text, width, rows| few_rows(ui, text, width, rows, tokens.ink);
        match words {
            _ if rows == 0 => Self {
                pieces: Vec::new(),
                size: Vec2::ZERO,
            },
            Words::Said(text) => Self::alone(lay_out(text.as_str(), width, rows)),
            Words::Doing { action, what } if what.as_str().is_empty() => {
                Self::alone(lay_out(action, width, rows))
            }
            Words::Doing { action, what } => {
                Self::with_a_chip(lay_out(action, width, 1), width, rows, |width| {
                    lay_out(what.as_str(), width, 1)
                })
            }
        }
    }

    fn alone(text: Arc<Galley>) -> Self {
        Self {
            size: text.size(),
            pieces: vec![Piece {
                at: Vec2::ZERO,
                text,
                is_a_chip: false,
            }],
        }
    }

    /// The verb, and what the agent told beside it, or below it when it is long and there are two rows.
    fn with_a_chip(
        verb: Arc<Galley>,
        width: f32,
        rows: usize,
        what_in: impl Fn(f32) -> Arc<Galley>,
    ) -> Self {
        let size_of_the_verb = verb.size();
        let beside = size_of_the_verb.x + SPACE_AFTER_THE_VERB;
        let inside = |width: f32| (width - 2.0 * PADDING_OF_A_CHIP.x).max(0.0);
        let whole = what_in(inside(width));
        let is_beside = rows == 1 || (!whole.elided && whole.size().x <= inside(width - beside));
        let (corner, text) = if is_beside {
            (vec2(beside, 0.0), what_in(inside(width - beside)))
        } else {
            (vec2(0.0, size_of_the_verb.y + 1.0), whole)
        };
        let chip = text.size() + 2.0 * PADDING_OF_A_CHIP;
        let mut layout = Self::alone(verb);
        layout.size = size_of_the_verb.max(corner + chip);
        layout.pieces.push(Piece {
            at: corner + PADDING_OF_A_CHIP,
            text,
            is_a_chip: true,
        });
        layout
    }

    fn paint(self, ui: &Ui, corner: Pos2, tokens: &Tokens) {
        for piece in self.pieces {
            let at = corner + piece.at;
            if piece.is_a_chip {
                let chip = Rect::from_min_size(at, piece.text.size()).expand2(PADDING_OF_A_CHIP);
                ui.painter().rect(
                    chip,
                    0,
                    tokens.outside,
                    Stroke::new(1.0, tokens.outside_edge),
                    StrokeKind::Outside,
                );
            }
            ui.painter().galley(at, piece.text, tokens.ink);
        }
    }
}

/// As many whole words as fit, and only a word that is too long alone is cut in the middle.
fn few_rows(ui: &Ui, text: &str, width: f32, rows: usize, color: Color32) -> Arc<Galley> {
    let text = drawable(ui.ctx(), text);
    let lay_out = |text: String| {
        let font = reading_font(ui.ctx(), TEXT_SIZE);
        let mut job = LayoutJob::simple(text, font, color, width);
        job.wrap = TextWrapping {
            max_width: width,
            max_rows: rows,
            ..TextWrapping::default()
        };
        // Otherwise a line may be wider than the size that is told.
        job.round_output_to_gui = false;
        ui.painter().layout_job(job)
    };
    let whole = lay_out(text.clone().into_owned());
    if !whole.elided {
        return whole;
    }
    let mut left = text.trim_end_matches('…');
    while let Some((shorter, _)) = left.trim_end().rsplit_once(' ') {
        left = shorter.trim_end_matches([',', ';', ':', ' ']);
        let galley = lay_out(format!("{left}…"));
        if !galley.elided {
            return galley;
        }
    }
    whole
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::mpsc::sync_channel;
    use std::time::{Duration, Instant};

    use botbullpen::agents::{AgentEvent, Decision, PermissionRequest};
    use botbullpen::orchestration::RunEvent;
    use jiff::civil::time;

    use super::*;
    use crate::clean_text::CleanText;
    use crate::office_life::{Moment, OfficeFacts, OfficeLife};
    use crate::office_state::{BridgeEvent, OfficeState};
    use crate::screen::UserAction;
    use crate::screen::drawn_screen::{Drawn, DrawnScreen};
    use crate::screen::office_view::office;
    use crate::screen::pixel_scene::OfficeView;
    use crate::user_settings::UserSettings;

    const LONG: &str =
        "Vou trocar o formulário de entrada, que ainda guarda a senha em texto puro.";
    /// What the bars leave of the smallest window, and a common one.
    const SPACES: [Vec2; 2] = [vec2(1024.0, 492.0), vec2(1900.0, 900.0)];

    /// The office alone, in a run, with a clock that the test moves.
    struct SpeakingOffice {
        screen: DrawnScreen,
        state: OfficeState,
        life: OfficeLife,
        view: OfficeView,
        now: Instant,
    }

    impl SpeakingOffice {
        fn new(implementers: usize, reviewers: usize, space: Vec2, zoom: f32) -> Self {
            Self::at_scale(1.0, (implementers, reviewers), space, zoom)
        }

        /// `space` is in points without the zoom, as the size of a window is.
        fn at_scale(
            scale: f32,
            (implementers, reviewers): (usize, usize),
            space: Vec2,
            zoom: f32,
        ) -> Self {
            let mut screen = DrawnScreen::new();
            screen.window = space;
            screen.scale = scale;
            screen.zoom(zoom);
            let project = PathBuf::from("C:/projects/site");
            let mut state = OfficeState::new(UserSettings {
                informed_projects: vec![project.clone()],
                ..UserSettings::default()
            });
            state.choose_project(project);
            while state.settings().team.implementers.len() < implementers {
                assert!(state.add_implementer());
            }
            while state.settings().team.reviewers.len() < reviewers {
                assert!(state.add_reviewer());
            }
            state.request_mut().unwrap().push_str("add");
            assert!(state.start().is_ok());
            let mut office = Self {
                screen,
                state,
                life: OfficeLife::default(),
                view: OfficeView::default(),
                now: Instant::now(),
            };
            // The zoom counts from the second one.
            office.draw();
            office.draw();
            office
        }

        fn receive(&mut self, role: Role, event: AgentEvent) {
            let event = RunEvent::Agent { role, event };
            self.state.receive(BridgeEvent::Run(event));
        }

        fn say(&mut self, role: Role, text: &str) {
            self.receive(role, AgentEvent::Text(text.to_owned()));
        }

        /// From the street to the own desks.
        fn everybody_comes(&mut self) {
            for role in self.state.roles() {
                self.receive(role, AgentEvent::Started { model: None });
            }
            self.draw();
            self.after(40_000);
        }

        fn everybody_says(&mut self, text: &str) {
            self.everybody_comes();
            for role in self.state.roles() {
                self.say(role, text);
            }
            // The first frame is still small.
            self.draw();
            self.after(200);
        }

        fn scene(&mut self) -> Scene {
            self.life.listen(&self.state);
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

        fn after(&mut self, milliseconds: u64) -> Drawn {
            self.now += Duration::from_millis(milliseconds);
            self.draw()
        }

        fn draw(&mut self) -> Drawn {
            let scene = self.scene();
            let (view, state) = (&mut self.view, &self.state);
            self.screen.frame(Vec::new(), |ui, tokens| {
                office(ui, state, &scene, tokens, view, &mut Vec::new());
            })
        }

        fn click(&mut self, at: Pos2) -> Vec<UserAction> {
            let scene = self.scene();
            let mut actions = Vec::new();
            let (view, state) = (&mut self.view, &self.state);
            self.screen.click(at, |ui, tokens| {
                office(ui, state, &scene, tokens, view, &mut actions);
            });
            actions
        }

        fn map_of(&self, scene: &Scene) -> OfficeMap {
            let map = OfficeMap::of(scene, self.view.pixel, |_| 60.0);
            let by = self.view.origin - map.origin;
            map.translate(by)
        }

        fn who_has_a_place(&mut self, scene: &Scene, map: &OfficeMap) -> Vec<(Role, Rect)> {
            let pixel = self.view.pixel;
            let mut found = Vec::new();
            self.screen.frame(Vec::new(), |ui, tokens| {
                let balloons = balloons_with_a_place(ui, scene, map, pixel, tokens);
                found = balloons
                    .iter()
                    .map(|balloon| (balloon.spoken.role, balloon.area))
                    .collect();
            });
            found
        }

        /// Everything of the last frame that a balloon may not cover, and the balloons.
        fn places(&mut self) -> Places {
            let scene = self.scene();
            let pixel = self.view.pixel;
            let map = self.map_of(&scene);
            let mut places = None;
            self.screen.frame(Vec::new(), |ui, tokens| {
                let balloons = balloons_with_a_place(ui, &scene, &map, pixel, tokens);
                places = Some(Places {
                    balloons: balloons
                        .iter()
                        .map(|balloon| (balloon.spoken.role, balloon.area))
                        .collect(),
                    drawn: scene
                        .characters
                        .iter()
                        .filter(|person| person.balloon.is_some())
                        .map(|person| area_of_a_drawn_one(person, &map, pixel))
                        .collect(),
                    faces: scene
                        .characters
                        .iter()
                        .map(|person| face_of(person, &map, pixel))
                        .collect(),
                    plates: map.people.iter().map(|person| person.plate).collect(),
                    columns: map
                        .people
                        .iter()
                        .map(|person| (person.role, person.column))
                        .collect(),
                    space: ui.clip_rect(),
                });
            });
            places.unwrap()
        }
    }

    /// The hair and the face, below the space that a balloon leaves.
    fn face_of(person: &Character, map: &OfficeMap, pixel: PixelSize) -> Rect {
        let top = top_of_the_head(person, map, pixel);
        let size = vec2(12.0, 14.0) * pixel.points;
        Rect::from_min_size(top - vec2(size.x / 2.0, 0.0), size)
    }

    /// No longer one gets to a balloon. The first letters are the capital ones, as many as may be there.
    fn longest_word(capital: &str, small: &str) -> String {
        let part = capital.repeat(12) + &small.repeat(8);
        [part.as_str(), &part, &part].join("-")
    }

    struct Places {
        balloons: Vec<(Role, Rect)>,
        drawn: Vec<Rect>,
        faces: Vec<Rect>,
        plates: Vec<Rect>,
        columns: Vec<(Role, Rect)>,
        space: Rect,
    }

    impl Places {
        fn assert_that_who_is_seen_speaks(&self, case: &str) {
            for (role, column) in &self.columns {
                let is_seen = self.space.contains_rect(*column);
                let speaks = self.balloons.iter().any(|(who, _)| who == role);
                assert!(speaks || !is_seen, "{role} is silent: {case}");
            }
        }

        fn assert_that_nothing_is_covered(&self) {
            for (index, (role, area)) in self.balloons.iter().enumerate() {
                assert!(self.space.contains_rect(*area), "{role} is cut: {area}");
                let others = self.balloons[index + 1..].iter().map(|(_, other)| other);
                let around = self.drawn.iter().chain(&self.plates).chain(&self.faces);
                for other in others.chain(around) {
                    assert!(!area.intersects(*other), "{role} covers something");
                }
            }
        }
    }

    #[test]
    fn everybody_can_speak_at_the_same_time_and_nothing_is_covered() {
        for space in SPACES {
            // A larger office does not fit in the space.
            for (zoom, is_small_team_seen) in [(1.0, true), (1.4, false)] {
                for (implementers, reviewers) in [(1, 1), (2, 2), (3, 3), (8, 8)] {
                    let mut office = SpeakingOffice::new(implementers, reviewers, space, zoom);
                    office.everybody_says(LONG);
                    let places = office.places();
                    places.assert_that_nothing_is_covered();
                    let whole = office.state.roles().len();
                    let case = format!("{implementers}+{reviewers} in {space} at {zoom}");
                    places.assert_that_who_is_seen_speaks(&case);
                    if is_small_team_seen && (implementers, reviewers) == (1, 1) {
                        assert_eq!(places.balloons.len(), whole, "{case}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_column_without_space_has_no_balloon() {
        let words = Words::Said(CleanText::readable(LONG, LONG.len()));
        let spoken = Spoken {
            role: Role::Orchestrator,
            words: Arc::new(words),
            beside: None,
            is_small: false,
        };
        let mut screen = DrawnScreen::new();
        for scale in [1.0, 1.25, 1.5, 1.75] {
            screen.scale = scale;
            for (width, fits) in [(0.0, false), (12.0, false), (20.0, false), (140.0, true)] {
                let place = Place {
                    column: Rect::from_min_size(pos2(300.0, 100.0), vec2(width, 300.0)),
                    head: pos2(300.0, 310.0),
                    bottom: 300.0,
                };
                screen.frame(Vec::new(), |ui, tokens| {
                    let balloon = place.balloon(ui, &spoken, &[], tokens);
                    assert_eq!(balloon.is_some(), fits, "{width} at {scale}");
                });
            }
        }
    }

    /// The lines are whole pixels of the monitor, so their size in points changes with each scale of Windows and each
    /// zoom, and with it what fits in a column.
    #[test]
    fn every_scale_and_zoom_has_its_balloons() {
        let mut texts: Vec<String> = [1, 9, 15, 18, 21, 23, 75]
            .map(|letters| LONG.chars().take(letters).collect())
            .into();
        texts.extend(["W".repeat(9), longest_word("W", "w"), "i".repeat(20)]);
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 2.5, 3.0] {
            for zoom in [0.2, 0.5, 0.9, 1.0, 1.1, 1.2, 1.3, 1.4, 2.4] {
                for space in SPACES {
                    let case = format!("{scale} x {zoom} in {space}");
                    let mut office = SpeakingOffice::at_scale(scale, (1, 1), space, zoom);
                    office.everybody_comes();
                    for text in &texts {
                        for role in office.state.roles() {
                            office.say(role, text);
                        }
                        // Small, whole, and gone before the next one.
                        for wait in [0, 200] {
                            office.after(wait);
                            let places = office.places();
                            places.assert_that_nothing_is_covered();
                            places.assert_that_who_is_seen_speaks(&format!("{case}: {text}"));
                        }
                        office.now += Duration::from_secs(10);
                    }
                }
            }
        }
    }

    /// The columns already keep them apart, and this stays true if a map ever does not.
    #[test]
    fn a_balloon_is_not_drawn_over_another_one() {
        let mut office = SpeakingOffice::new(1, 1, SPACES[1], 1.0);
        office.everybody_says(LONG);
        let mut scene = office.scene();
        let map = office.map_of(&scene);
        let everybody = office.who_has_a_place(&scene, &map);
        assert_eq!(everybody.len(), 3);

        scene.spoken.push(scene.spoken[0].clone());
        assert_eq!(office.who_has_a_place(&scene, &map), everybody);
    }

    #[test]
    fn a_balloon_is_not_drawn_over_a_plate() {
        let mut office = SpeakingOffice::new(1, 1, SPACES[1], 1.0);
        office.everybody_says(LONG);
        let scene = office.scene();
        let mut map = office.map_of(&scene);
        let everybody = office.who_has_a_place(&scene, &map);

        let (covered, area) = everybody[0];
        let mut people = map.people.iter_mut();
        people.find(|person| person.role != covered).unwrap().plate = area;
        assert_eq!(office.who_has_a_place(&scene, &map), everybody[1..]);
    }

    /// Two rows at most, each one whole, whatever the agent wrote.
    #[test]
    fn strange_words_fit_too() {
        for text in [
            LONG,
            &"palavra ".repeat(3_000),
            &longest_word("Á", "á"),
            "\u{5e9}\u{5dc}\u{5d5}\u{5dd} \u{5e2}\u{5d5}\u{5dc}\u{5dd} \u{202e}abc",
            "Pronto \u{1f9d1}\u{200d}\u{1f4bb} 漢字 \u{7}\u{1b}[31m fim",
            "a\tb e c\rd\u{2028}e",
        ] {
            let mut office = SpeakingOffice::new(1, 1, SPACES[0], 1.0);
            office.everybody_says(text);
            let drawn = office.draw();
            let places = office.places();
            places.assert_that_nothing_is_covered();
            assert_eq!(places.balloons.len(), 3);
            for (_, area) in places.balloons {
                assert!(area.height() <= 60.0, "{area}");
                let inside: Vec<_> = drawn
                    .texts
                    .iter()
                    .filter(|(_, text)| area.intersects(*text))
                    .collect();
                assert_eq!(inside.len(), 1, "{inside:?}");
                assert!(area.contains_rect(inside[0].1), "{inside:?} in {area}");
            }
        }
    }

    #[test]
    fn a_text_is_cut_after_a_word() {
        let mut office = SpeakingOffice::new(1, 1, SPACES[0], 1.0);
        office.everybody_says(LONG);
        let drawn = office.draw();
        let texts: Vec<_> = drawn.texts.iter().map(|(text, _)| text.as_str()).collect();
        let cut = texts.iter().find(|text| text.starts_with("Vou trocar"));
        let words = cut.unwrap().strip_suffix('…').unwrap();
        assert!(LONG.starts_with(&format!("{words} ")), "{words}");
    }

    #[test]
    fn what_is_done_has_the_verb_of_the_program_and_the_name_of_the_agent_apart() {
        let mut office = SpeakingOffice::new(1, 1, SPACES[1], 1.0);
        let role = Role::Orchestrator;
        office.receive(role, AgentEvent::Started { model: None });
        office.receive(
            role,
            AgentEvent::ToolUse {
                name: "Read".to_owned(),
                summary: "src/login.rs".to_owned(),
            },
        );
        office.draw();
        let drawn = office.after(200);
        for text in ["Lendo", "login.rs"] {
            assert!(drawn.texts.iter().any(|(drawn, _)| drawn == text), "{text}");
        }
    }

    /// The same colors as in the panel, so nobody takes the words of an agent for the ones of the program.
    #[test]
    fn the_words_of_an_agent_have_their_own_colors() {
        let mut office = SpeakingOffice::new(1, 1, SPACES[1], 1.0);
        let (outside, panel) = (office.screen.tokens.outside, office.screen.tokens.panel);
        let outside_edge = office.screen.tokens.outside_edge;
        office.everybody_says(LONG);
        let drawn = office.draw();
        assert_eq!(drawn.color_behind("Vou trocar"), Some(outside));
        let place = drawn.place_of("Vou trocar").unwrap();
        let has_the_edge = drawn
            .fills
            .iter()
            .any(|(area, color)| *color == outside_edge && area.contains_rect(place));
        assert!(has_the_edge);

        for (summary, agent, program) in [
            ("src/login.rs", Some("login.rs"), "Lendo"),
            ("", None, "Lendo um arquivo"),
        ] {
            office.now += Duration::from_secs(10);
            office.receive(
                Role::Orchestrator,
                AgentEvent::ToolUse {
                    name: "Read".to_owned(),
                    summary: summary.to_owned(),
                },
            );
            office.draw();
            let drawn = office.after(200);
            assert_eq!(drawn.color_behind(program), Some(panel));
            if let Some(agent) = agent {
                assert_eq!(drawn.color_behind(agent), Some(outside));
            }
        }
    }

    /// The message has it for who listens, and a balloon is not a button.
    #[test]
    fn a_screen_reader_and_the_mouse_do_not_find_them() {
        let mut office = SpeakingOffice::new(1, 1, SPACES[0], 1.0);
        office.everybody_says(LONG);
        let drawn = office.draw();
        assert!(
            drawn
                .texts
                .iter()
                .any(|(text, _)| text.starts_with("Vou trocar"))
        );
        assert!(
            !drawn
                .nodes
                .iter()
                .any(|(name, _, _)| name.contains("trocar"))
        );

        for (role, area) in office.places().balloons {
            assert_eq!(office.click(area.center()), [UserAction::OpenPerson(role)]);
        }
    }

    #[test]
    fn a_permission_request_is_alone() {
        let mut office = SpeakingOffice::new(2, 2, SPACES[1], 1.0);
        office.everybody_says(LONG);
        let (reply, _decision) = sync_channel::<Decision>(1);
        let request = PermissionRequest::new("Bash".to_owned(), "rm".to_owned(), reply);
        office.receive(Role::Implementer(2), AgentEvent::Permission(request));
        office.draw();
        let places = office.places();
        assert_eq!(places.balloons, []);
        assert_eq!(places.drawn.len(), 1);
    }

    /// Both are seen: what the messenger tells, and the answer below it.
    #[test]
    fn a_conversation_fits_over_one_desk() {
        for space in SPACES {
            for (from, to) in [
                (Role::Orchestrator, Role::Implementer(1)),
                (Role::Implementer(1), Role::Reviewer(1)),
            ] {
                let mut office = SpeakingOffice::new(1, 1, space, 1.0);
                office.receive(from, AgentEvent::Started { model: None });
                office.draw();
                office.after(20_000);
                office.say(from, LONG);
                office.receive(from, AgentEvent::Finished);
                office.receive(to, AgentEvent::Started { model: None });
                let mut both = 0;
                for _ in 0..200 {
                    office.after(100);
                    let places = office.places();
                    places.assert_that_nothing_is_covered();
                    let speaks = places.balloons.iter().any(|(role, _)| *role == from);
                    both += usize::from(speaks && !places.drawn.is_empty());
                }
                assert!(both > 25, "{from} to {to} in {space}: {both}");
            }
        }
    }
}
