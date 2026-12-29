//! The panel of the result as the user meets it, in the whole screen: what happened and what nobody reviewed are always
//! there, whatever the run gave.

use std::collections::BTreeSet;
use std::path::PathBuf;

use bevy_egui::egui::{MouseWheelUnit, TouchPhase, vec2};
use botbullpen::orchestration::{
    AgentFailure, Baseline, Evidence, GitChange, NotShown, NotShownReason, RecordError, Review,
    ReviewFailure, RunFailure, RunOutcome, RunReport, SettingsError, SnapshotError, Unreviewed,
    Verdict,
};

use super::*;
use crate::clean_text::{CleanText, LONGEST_EVIDENCE_BYTES};
use crate::office_state::ResultTab;
use crate::screen::drawn_screen::LEAST_WINDOW;

pub(super) const REQUEST: &str = "Crie a página de contato.";
const DIFF: &str = "diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1,2 +1,2 @@\n one\n-old line\n+new line\n";

pub(super) fn review(reviewer: usize, text: &str, verdict: Verdict) -> Review {
    Review {
        reviewer,
        text: text.to_owned(),
        verdict,
    }
}

pub(super) fn unreviewed(count: usize) -> Unreviewed {
    unreviewed_ending_in(count, "")
}

/// `end` is the end of each name.
fn unreviewed_ending_in(count: usize, end: &str) -> Unreviewed {
    let not_shown = (0..count).map(|number| NotShown {
        path: format!("images/picture {number:04}.png{end}"),
        reason: NotShownReason::Binary,
    });
    let staged =
        (0..count).map(|number| GitChange::Staged(format!("src/file {number:04}.rs{end}")));
    Unreviewed {
        not_shown: not_shown.collect(),
        git_changes: staged.collect(),
    }
}

pub(super) fn evidence() -> Evidence {
    Evidence {
        plan: Some("1. Do it.".to_owned()),
        diff: Some(DIFF.to_owned()),
        implementer_answers: vec!["I did it.".to_owned()],
        reviews: vec![review(1, "Looks right.\nAPROVADO", Verdict::Approved)],
    }
}

/// A window whose run is only in the state: nothing works behind it.
pub(super) fn started() -> DrawnWindow {
    let mut window = TestWindow::new(0);
    let office = window.office();
    office.change_reduce_motion(true);
    office.accept_notice();
    start_a_run(office);
    DrawnWindow::new(window)
}

pub(super) fn start_a_run(office: &mut OfficeState) {
    REQUEST.clone_into(office.request_mut().unwrap());
    assert!(office.start().is_ok());
}

impl DrawnWindow {
    pub(super) fn end(
        &mut self,
        outcome: RunOutcome,
        evidence: Evidence,
        baseline: Option<Baseline>,
    ) {
        let report = RunReport {
            outcome,
            evidence,
            baseline,
        };
        self.window
            .office()
            .receive(BridgeEvent::Ended(Box::new(report)));
        self.settle();
    }

    pub(super) fn settle(&mut self) {
        for _ in 0..3 {
            self.frame(Vec::new());
        }
    }

    pub(super) fn sees_text(&self, words: &str) -> bool {
        self.drawn.place_of(words).is_some()
    }

    /// All of it, in its place.
    fn sees_whole(&self, words: &str) -> bool {
        self.sees_text(words)
            && !self
                .drawn
                .cut_texts
                .iter()
                .any(|(text, _)| text.contains(words))
    }

    fn count_of(&self, words: &str) -> usize {
        let texts = self.drawn.texts.iter();
        texts
            .filter(|(text, area)| text.contains(words) && area.is_positive())
            .count()
    }
}

pub(super) fn ended(outcome: RunOutcome, evidence: Evidence) -> DrawnWindow {
    let mut window = started();
    window.end(outcome, evidence, None);
    window
}

#[test]
fn an_approval_is_never_without_what_nobody_reviewed() {
    let mut window = ended(RunOutcome::Approved(unreviewed(1)), evidence());
    for is_enlarged in [false, true] {
        window.window.act(UserAction::EnlargePanel(is_enlarged));
        for tab in [
            ResultTab::Diff,
            ResultTab::Plan,
            ResultTab::Reviews,
            ResultTab::Summary,
        ] {
            window.window.act(UserAction::OpenResultTab(tab));
            window.settle();
            for words in [
                texts::outcome_title(OutcomeKind::Approved),
                texts::NOT_SHOWN_TITLE,
                "images/picture 0000.png",
                texts::GIT_CHANGES_TITLE,
                "src/file 0000.rs",
            ] {
                assert!(window.sees_whole(words), "{tab:?}: {words}");
            }
            assert_eq!(window.count_of("1 item."), 2);
        }
    }
}

/// "Nada." is a promise, and only a complete list can make it.
#[test]
fn an_empty_list_only_says_nothing_when_it_is_complete() {
    let nothing = Unreviewed::default;
    let window = ended(RunOutcome::Approved(nothing()), evidence());
    assert_eq!(window.count_of(texts::NOTHING), 2);

    let failure = RunFailure::Other("disk".to_owned());
    let mut window = started();
    window.receive(Role::Implementer(1), AgentEvent::Started { model: None });
    window.end(RunOutcome::Failed(failure, nothing()), evidence(), None);
    let lists = window.window.office().outcome_view().unwrap().lists;
    assert_ne!(lists, ListsState::Complete);
    assert_eq!(window.count_of(texts::NOTHING), 0);
    let warning = texts::lists_warning(lists).unwrap();
    assert!(window.sees_text(warning));
}

/// Every end that comes without lists: the reason is in the panel, also after it was closed and opened again.
#[test]
fn a_run_that_ended_early_tells_why_and_that_there_are_no_lists() {
    let failure = |error| {
        RunFailure::Agent(AgentFailure {
            role: Role::Orchestrator,
            error,
        })
    };
    let failures = [
        RunFailure::Settings(SettingsError::NoReviewer),
        RunFailure::Record(RecordError::AnotherRun),
        RunFailure::Snapshot(SnapshotError::NotAGitRepository),
        RunFailure::EmptyRequest,
        RunFailure::RelativeProjectPath,
        RunFailure::BaselineOfAnotherProject,
        RunFailure::StagedBeforeCorrection(vec!["staged file.rs".to_owned()]),
        RunFailure::PromptTooLarge(Role::Orchestrator),
        RunFailure::EmptyPlan,
        failure(AgentError::ProgramNotFound),
        failure(AgentError::ExitedEarly),
        failure(AgentError::Agent("boom".to_owned())),
        RunFailure::Other("no more disk".to_owned()),
    ];
    let warning = texts::lists_warning(ListsState::NotMade).unwrap();
    let outcomes = failures
        .into_iter()
        .map(|failure| RunOutcome::Failed(failure, Unreviewed::default()))
        .chain([RunOutcome::Stopped]);
    for outcome in outcomes {
        let case = format!("{outcome:?}");
        let mut window = ended(outcome, Evidence::default());
        let messages = window
            .window
            .office()
            .outcome_view()
            .unwrap()
            .messages
            .clone();
        assert!(!messages.is_empty());
        for is_reopened in [false, true] {
            if is_reopened {
                window.click(texts::CLOSE);
                assert!(!window.sees_text(warning));
                window.click(texts::SEE_RESULT);
            }
            assert!(
                window.sees_whole(messages[0].text()) || case.contains("Staged"),
                "{case}"
            );
            assert!(window.sees_text(messages[0].text()), "{case}");
            assert!(window.sees_text(warning), "{case}");
            // A list that was not made is not an empty one.
            assert_eq!(window.count_of(texts::NOTHING), 0, "{case}");
            assert!(!window.sees_text(texts::NOT_SHOWN_TITLE), "{case}");
        }
    }
}

/// The real way: only the end arrives, before anything of the run.
#[test]
fn an_agent_that_is_not_installed_is_told_in_the_panel() {
    let mut window = TestWindow::with_agent(MissingAgent);
    window.start();
    window.run_until(|window| !window.office().is_running());
    let mut window = DrawnWindow::new(window);
    window.settle();
    let messages = window
        .window
        .office()
        .outcome_view()
        .unwrap()
        .messages
        .clone();
    assert!(window.sees_whole(messages[0].text()));
    assert!(window.sees_text(texts::lists_warning(ListsState::NotMade).unwrap()));
}

#[test]
fn a_git_setting_asks_for_care_before_using_git() {
    let setting = Unreviewed {
        git_changes: BTreeSet::from([GitChange::Setting("core.hooksPath".to_owned())]),
        ..Unreviewed::default()
    };
    let window = ended(RunOutcome::Approved(setting), evidence());
    assert!(window.sees_text(texts::CHECK_BEFORE_USING_GIT));
    assert!(window.sees_text("core.hooksPath"));

    let window = ended(RunOutcome::Approved(unreviewed(3)), evidence());
    assert!(!window.sees_text(texts::CHECK_BEFORE_USING_GIT));
}

/// Not even with thousands of names, several messages, the smallest window or any zoom.
#[test]
fn long_lists_never_push_anything_out_of_the_window() {
    for (size, end) in [
        (LEAST_WINDOW, ""),
        (LEAST_WINDOW, "—"),
        (vec2(1280.0, 800.0), "—"),
    ] {
        for zoom in [0.8, 1.0, 1.2] {
            let mut window = started();
            window.screen.window = size;
            window.screen.zoom(zoom);
            let failure = ReviewFailure::UnreviewedStagedContent(
                (0..500)
                    .map(|number| format!("staged {number}.rs"))
                    .collect(),
            );
            let outcome = RunOutcome::ReviewDidNotHappen(failure, unreviewed_ending_in(3000, end));
            window.end(outcome, evidence(), None);
            let zoom = window.screen.zoom_factor();
            for words in [
                texts::outcome_title(OutcomeKind::NotReviewed),
                texts::NOT_SHOWN_TITLE,
                texts::GIT_CHANGES_TITLE,
                "3.000 itens.",
                "images/picture 0000.png",
                "src/file 0000.rs",
                texts::DIFF,
                texts::ANSWERS_OF_THE_IMPLEMENTERS,
                texts::COPY,
                "diff --git",
            ] {
                assert!(window.sees_text(words), "{size:?} {zoom} {end}: {words}");
            }
            let lines_about_codes = usize::from(!end.is_empty());
            assert_eq!(window.count_of(texts::TEXT_HAS_CODES), lines_about_codes);
            // Only what is seen was laid out.
            assert!(window.drawn.texts.len() < 200);
        }
    }
}

/// With the largest zoom there is not enough height for everything at once, and the panel itself scrolls.
#[test]
fn everything_can_be_reached_with_the_largest_zoom() {
    let mut window = started();
    window.end(RunOutcome::Approved(unreviewed(50)), evidence(), None);
    window.screen.zoom(1.4);
    window.settle();
    for words in [
        texts::outcome_title(OutcomeKind::Approved),
        texts::NOT_SHOWN_TITLE,
    ] {
        assert!(window.sees_text(words), "{words}");
    }
    window.scroll_the_panel(-2000.0);
    for words in [texts::DIFF, texts::COPY, "diff --git"] {
        assert!(window.sees_text(words), "{words}");
    }
    // Nothing is cut at one of the sides.
    let panel = window.drawn.place_of(texts::DIFF).unwrap().left() - 20.0;
    for (text, place) in &window.drawn.cut_texts {
        let is_of_the_panel = place.left() > panel && place.top() > 60.0;
        assert!(
            !is_of_the_panel || place.right() < LEAST_WINDOW.x / 1.4,
            "{text}"
        );
    }
}

/// A list or a message that scrolls stays in its place: no part of it is over the next title or button.
#[test]
fn nothing_is_drawn_over_anything_else() {
    let titles = [
        texts::NOT_SHOWN_TITLE,
        texts::GIT_CHANGES_TITLE,
        texts::OPEN_RECORD_FOLDER,
        texts::PLAN,
        texts::COPY,
    ];
    for (count, zoom) in [
        (0, 1.0),
        (1, 1.0),
        (2, 1.0),
        (300, 1.0),
        (300, 1.2),
        (300, 1.4),
    ] {
        let mut window = ended(RunOutcome::Approved(unreviewed(count)), evidence());
        window.screen.zoom(zoom);
        window.settle();
        for title in titles {
            let Some(title_place) = window.drawn.place_of(title) else {
                continue;
            };
            for (text, place) in &window.drawn.texts {
                let covered = place.intersect(title_place);
                let is_free = text.contains(title) || !covered.shrink(0.5).is_positive();
                assert!(is_free, "{count}, {zoom}: {text} is over {title}");
            }
        }
    }
}

/// Without zoom there is always space for everything: the bar of the whole panel would only confuse, beside the ones of the
/// lists.
#[test]
fn the_whole_panel_does_not_scroll_without_zoom() {
    let codes = Evidence {
        diff: Some(format!("+{}\u{202e}\n", "a long line ".repeat(50)).repeat(50)),
        ..evidence()
    };
    let setting = GitChange::Setting("core.hooksPath".to_owned());
    let mut items = unreviewed_ending_in(300, "—");
    items.git_changes.insert(setting);
    let mut window = ended(RunOutcome::Approved(items), codes);
    // For the names and for the diff.
    assert_eq!(window.count_of(texts::TEXT_HAS_CODES), 2);
    let before = window.place_of(texts::NOT_SHOWN_TITLE);
    window.scroll_the_panel(-500.0);
    assert_eq!(window.place_of(texts::NOT_SHOWN_TITLE), before);
}

/// The keyboard also brings to the screen what it reaches.
#[test]
fn the_keyboard_reaches_the_tabs_with_the_largest_zoom() {
    let mut window = ended(RunOutcome::Approved(unreviewed(50)), evidence());
    window.screen.zoom(1.4);
    window.settle();
    let mut has_seen_the_diff = false;
    for _ in 0..40 {
        window.press(Key::Tab);
        window.settle();
        has_seen_the_diff |= window.sees_text("diff --git");
    }
    assert!(has_seen_the_diff);
}

/// A list of a few items has no reason to scroll when there is space.
#[test]
fn a_short_list_is_whole_in_a_common_window() {
    let mut window = started();
    window.screen.window = vec2(1280.0, 800.0);
    window.end(RunOutcome::Approved(unreviewed(2)), evidence(), None);
    for words in ["picture 0001.png", "file 0001.rs"] {
        assert!(window.sees_text(words), "{words}");
    }
}

impl DrawnWindow {
    /// Over a title, where only the panel itself scrolls.
    fn scroll_the_panel(&mut self, points: f32) {
        let place = self.place_of(texts::NOT_SHOWN_TITLE);
        self.frame(vec![
            Event::PointerMoved(place),
            Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0.0, points),
                phase: TouchPhase::Move,
                modifiers: Modifiers::NONE,
            },
        ]);
        for _ in 0..60 {
            self.frame(Vec::new());
        }
    }
}

/// The same as [`started`], with two reviewers.
fn started_with_two_reviewers() -> DrawnWindow {
    let mut window = TestWindow::new(0);
    let office = window.office();
    office.change_reduce_motion(true);
    assert!(office.add_reviewer());
    office.accept_notice();
    start_a_run(office);
    DrawnWindow::new(window)
}

#[test]
fn each_review_has_its_number_and_verdict_above_its_words() {
    let mut window = started_with_two_reviewers();
    let reviews = [
        (1, "Tests are missing.", Verdict::Rejected),
        (2, "I am not sure.", Verdict::Missing),
    ];
    let evidence = Evidence {
        reviews: reviews
            .iter()
            .map(|(number, text, verdict)| review(*number, text, *verdict))
            .collect(),
        ..evidence()
    };
    // A rejection opens where its reason is.
    window.end(RunOutcome::Rejected(Unreviewed::default()), evidence, None);
    for (number, text, verdict) in reviews {
        let title = texts::verdict_title(number, verdict);
        let place = window.drawn.place_of(&title).unwrap();
        let words = window.drawn.place_of(text).unwrap();
        assert!(place.bottom() <= words.top() && words.top() < place.bottom() + 20.0);
    }
}

#[test]
fn a_reviewer_without_an_answer_is_told() {
    let mut window = started_with_two_reviewers();
    let error = AgentFailure {
        role: Role::Reviewer(2),
        error: AgentError::ExitedEarly,
    };
    window.end(
        RunOutcome::ReviewDidNotHappen(
            ReviewFailure::ReviewerFailed(vec![error]),
            Unreviewed::default(),
        ),
        evidence(),
        None,
    );
    window.click(texts::REVIEWS);
    assert!(window.sees_text(&texts::verdict_title(1, Verdict::Approved)));
    assert!(window.sees_text(&texts::did_not_answer(Role::Reviewer(2))));
}

#[test]
fn a_tab_without_anything_says_why() {
    let mut window = ended(RunOutcome::Stopped, Evidence::default());
    for (tab, name) in [
        (ResultTab::Diff, texts::DIFF),
        (ResultTab::Plan, texts::PLAN),
        (ResultTab::Reviews, texts::REVIEWS),
        (ResultTab::Summary, texts::ANSWERS_OF_THE_IMPLEMENTERS),
    ] {
        window.click(name);
        let why = texts::why_tab_is_empty(tab, OutcomeKind::Stopped);
        assert!(window.sees_text(&why), "{why}");
        assert!(!window.sees_text(texts::COPY));
    }
}

/// A typed code and the character that it stands for look the same, so the program tells when it put one.
#[test]
fn codes_in_a_text_are_explained_by_the_program() {
    for (diff, has_codes) in [
        ("+a typed \\u{202e}", false),
        ("+a real \u{202e}", true),
        // It is not dangerous, but the fonts do not have it.
        ("+\u{1f9ff}\u{e000}", true),
    ] {
        let diff = Evidence {
            diff: Some(diff.to_owned()),
            ..evidence()
        };
        let mut window = ended(RunOutcome::Approved(Unreviewed::default()), diff);
        assert_eq!(window.sees_text(texts::TEXT_HAS_CODES), has_codes);
        window.click(texts::PLAN);
        assert!(!window.sees_text(texts::TEXT_HAS_CODES));
    }
}

/// The same for the names, which follow a stricter rule: also a common dash has its code. One line serves all of them.
#[test]
fn codes_in_the_names_are_explained_once_beside_them() {
    let picture = NotShown {
        path: "relatório—final.png".to_owned(),
        reason: NotShownReason::Binary,
    };
    let in_a_list = Unreviewed {
        not_shown: BTreeSet::from([picture]),
        ..Unreviewed::default()
    };
    let in_the_other_list = Unreviewed {
        git_changes: BTreeSet::from([GitChange::Staged("relatório—final.rs".to_owned())]),
        ..Unreviewed::default()
    };
    let in_a_message = RunOutcome::ReviewDidNotHappen(
        ReviewFailure::UnreviewedStagedContent(vec!["relatório—final.rs".to_owned()]),
        Unreviewed::default(),
    );
    for (outcome, lines) in [
        (RunOutcome::Approved(in_a_list), 1),
        (RunOutcome::Approved(in_the_other_list), 1),
        (in_a_message, 1),
        (RunOutcome::Approved(unreviewed(2)), 0),
    ] {
        let window = ended(outcome, evidence());
        assert_eq!(window.count_of(texts::TEXT_HAS_CODES), lines);
        let place = window.drawn.place_of(texts::TEXT_HAS_CODES);
        let tabs = window.place_of(texts::DIFF);
        assert!(place.is_none_or(|place| place.bottom() < tabs.y));
    }
}

#[test]
fn a_text_that_was_cut_says_so() {
    let diff = Evidence {
        diff: Some("+one more line\n".repeat(LONGEST_EVIDENCE_BYTES / 10)),
        ..evidence()
    };
    let mut window = ended(RunOutcome::Approved(Unreviewed::default()), diff);
    assert!(window.sees_text(texts::EVIDENCE_WAS_CUT));
    // Only what is seen was laid out.
    assert!(window.drawn.texts.len() < 200);
    let copied = copied_with_a_click(&mut window);
    assert_eq!(copied.len(), 1);
    assert!(copied[0].len() > LONGEST_EVIDENCE_BYTES / 2);
}

/// What the click on "Copiar" gave to the clipboard.
fn copied_with_a_click(window: &mut DrawnWindow) -> Vec<String> {
    let place = window.place_of(texts::COPY);
    let mut copied = Vec::new();
    for event in [
        Event::PointerMoved(place),
        primary(place, true),
        primary(place, false),
    ] {
        window.frame(vec![event]);
        copied.append(&mut window.drawn.copied);
    }
    copied
}

#[test]
fn copy_gives_the_whole_tab_as_it_is_kept() {
    let mut window = ended(RunOutcome::Approved(Unreviewed::default()), evidence());
    let place = window.place_of(texts::COPY);
    let copied = copied_with_a_click(&mut window);
    assert_eq!(copied, [CleanText::readable(DIFF, 1000).as_str()]);
    // The words stay for a short time only, so nothing is waited for.
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert!(window.sees_text(texts::COPIED));
    assert_eq!(
        window.place_of(texts::COPY),
        place,
        "the button stays as it is"
    );
}

/// The result opens by itself, and what the user writes for the next run goes on.
#[test]
fn the_panel_changes_by_itself_only_for_a_result_and_for_a_request() {
    let mut window = ended(RunOutcome::Approved(Unreviewed::default()), evidence());
    assert!(matches!(window.window.office().panel(), Panel::Result(_)));
    window.click(texts::CLOSE);
    window.settle();
    assert_eq!(window.window.office().panel(), Panel::Closed);

    start_a_run(window.window.office());
    window
        .window
        .act(UserAction::OpenResultTab(ResultTab::Diff));
    let (request, _asked) = super::permission_card::Asked::with("Bash", "rm a.txt");
    window.receive(Role::Orchestrator, AgentEvent::Permission(request));
    window.settle();
    assert!(window.sees_text(texts::ALLOW));
}

#[test]
fn the_end_of_a_run_does_not_take_the_focus_of_the_keyboard() {
    let mut window = started();
    window.click("Crie a página");
    let before = window.screen.place_of_the_focus().unwrap();
    window.end(
        RunOutcome::Approved(Unreviewed::default()),
        evidence(),
        None,
    );
    let after = window.screen.place_of_the_focus().unwrap();
    assert!((before.left() - after.left()).abs() < 1.0);
    window.frame(vec![Event::Text("next".to_owned())]);
    assert_eq!(window.window.office().request(), "next");
}

/// Closing the panel does not lose the result, and nothing in the bar moves because of the way back.
#[test]
fn a_closed_result_can_be_seen_again() {
    let mut window = ended(RunOutcome::Rejected(Unreviewed::default()), evidence());
    assert!(!window.sees_text(texts::SEE_RESULT));
    let place_of_start = window.drawn.place_of(texts::START);
    window.click(texts::CLOSE);
    window.settle();
    assert!(!window.sees_text(texts::outcome_title(OutcomeKind::Rejected)));
    assert_eq!(window.drawn.place_of(texts::START), place_of_start);
    window.click(texts::SEE_RESULT);
    assert!(window.sees_text(texts::outcome_title(OutcomeKind::Rejected)));
    assert_eq!(
        window.window.office().panel(),
        Panel::Result(ResultTab::Reviews)
    );
}

#[test]
fn the_texts_of_the_last_result_are_not_drawn_in_the_next_one() {
    let mut window = ended(RunOutcome::Approved(unreviewed(1)), evidence());
    assert!(window.sees_text("+new line"));
    start_a_run(window.window.office());
    window.settle();
    assert!(!window.sees_text("+new line"));
    let other = Evidence {
        diff: Some("+another line".to_owned()),
        ..evidence()
    };
    window.end(RunOutcome::Approved(Unreviewed::default()), other, None);
    assert!(window.sees_text("+another line"));
    assert!(!window.sees_text("+new line") && !window.sees_text("picture 0000"));

    // A run that ends at once, before any frame.
    start_a_run(window.window.office());
    window.end(RunOutcome::Approved(unreviewed(1)), evidence(), None);
    assert!(window.sees_text("+new line") && window.sees_text("picture 0000"));
    assert!(!window.sees_text("+another line"));
}

#[test]
fn another_project_adds_its_message_to_the_result() {
    let mut window = ended(RunOutcome::Approved(Unreviewed::default()), evidence());
    window
        .window
        .office()
        .choose_project(PathBuf::from("C:/projects/another"));
    window.settle();
    let messages = window
        .window
        .office()
        .outcome_view()
        .unwrap()
        .messages
        .clone();
    for message in &messages {
        assert!(window.sees_text(message.text()), "{}", message.text());
    }
    assert!(messages.len() > 1);
}

/// Every control of the panel has a name for an accessibility tool, and can be used without the mouse.
#[test]
fn the_keyboard_reaches_every_control() {
    let mut window = ended(RunOutcome::Approved(unreviewed(300)), evidence());
    let mut reached = BTreeSet::new();
    for _ in 0..60 {
        window.press(Key::Tab);
        let Some(focus) = window.screen.place_of_the_focus() else {
            continue;
        };
        for name in [
            texts::ENLARGE,
            texts::CLOSE,
            texts::DIFF,
            texts::PLAN,
            texts::REVIEWS,
            texts::ANSWERS_OF_THE_IMPLEMENTERS,
            texts::COPY,
        ] {
            if window.drawn.texts.iter().any(|(text, place)| {
                text == name && focus.expand(1.0).contains_rect(*place) && focus.height() < 60.0
            }) {
                reached.insert(name);
            }
        }
    }
    assert_eq!(reached.len(), 7, "{reached:?}");
    let list = window.drawn.node(texts::NOT_SHOWN_TITLE);
    assert!(list.is_some());
}

mod record_folder {
    use std::sync::Mutex;
    use std::sync::mpsc::channel;
    use std::{fs, io};

    use super::*;
    use crate::test_folder::{TestFolder, link_folder};

    /// The folders of a record from the inside to the outside, as a run makes them in its project.
    fn record_in(project: &TestFolder) -> [PathBuf; 3] {
        let records = project.path().join(".botbullpen");
        let runs = records.join("runs");
        let folder = runs.join("1700000000");
        fs::create_dir_all(&folder).unwrap();
        [folder, runs, records]
    }

    /// The end of a run with this record, whose folder "opens" with `open`.
    fn with_folder(
        folder: &Path,
        open: impl Fn(&Path) -> io::Result<()> + Send + Sync + 'static,
    ) -> DrawnWindow {
        let mut window = started();
        window
            .window
            .office()
            .receive(BridgeEvent::Run(RunEvent::RecordCreated(folder.to_owned())));
        window
            .window
            .app
            .world_mut()
            .non_send_mut::<FolderOpening>()
            .opens_with(open);
        window.end(
            RunOutcome::Approved(Unreviewed::default()),
            evidence(),
            None,
        );
        window
    }

    /// Without the frame after the click. Nothing else is about to wake the window, so only the end of the job can.
    fn click_on_the_folder(window: &mut DrawnWindow) {
        window.window.settle();
        // "Salvo" also sets the alarm, to leave the screen.
        window.window.app.insert_resource(Toasts::default());
        window.window.wakes.store(0, Ordering::SeqCst);
        let button = window.place_of(texts::OPEN_RECORD_FOLDER);
        window.frame(vec![Event::PointerMoved(button)]);
        window.frame(vec![primary(button, true)]);
        window.frame(vec![primary(button, false)]);
    }

    fn is_busy(window: &TestWindow) -> bool {
        let opening = window.app.world().non_send::<FolderOpening>();
        opening.is_busy()
    }

    #[test]
    fn a_folder_that_did_not_open_is_told() {
        let project = TestFolder::new();
        let [folder, ..] = record_in(&project);
        let expected = folder.clone();
        let mut window = with_folder(&folder, move |folder| {
            assert_eq!(folder, expected);
            Err(io::ErrorKind::NotFound.into())
        });
        click_on_the_folder(&mut window);
        window
            .window
            .run_until(|window| window.office().notice().is_some());
        window.settle();
        assert!(window.sees_text(texts::RECORD_FOLDER_DID_NOT_OPEN));
        assert!(window.sees_text("1700000000"));
    }

    /// An agent can write in the project: a link in the place of any of the three would show another folder as the record.
    #[test]
    fn a_link_in_the_place_of_the_record_is_not_opened() {
        for level in 0..3 {
            let project = TestFolder::new();
            let folders = record_in(&project);
            let moved = project.path().join("moved");
            fs::rename(&folders[level], &moved).unwrap();
            link_folder(&folders[level], &moved);
            assert!(folders[0].is_dir());

            let (sender, opened) = channel();
            let mut window = with_folder(&folders[0], move |folder| {
                sender.send(folder.to_owned()).unwrap();
                Ok(())
            });
            click_on_the_folder(&mut window);
            window.window.run_until(|window| !is_busy(window));
            window.settle();
            assert!(opened.try_recv().is_err(), "{level}");
            assert!(
                window.sees_text(texts::RECORD_FOLDER_DID_NOT_OPEN),
                "{level}"
            );
        }
    }

    /// The system may take its time, and the window goes on.
    #[test]
    fn the_window_does_not_wait_for_the_folder() {
        let project = TestFolder::new();
        let [folder, ..] = record_in(&project);
        let (window_is_back, click_ended) = channel();
        let click_ended = Mutex::new(click_ended);
        let mut window = with_folder(&folder, move |_| {
            let click_ended = click_ended.lock().unwrap();
            // In the thread of the window it would wait for itself, and this would stop the test.
            click_ended.recv_timeout(DEADLINE).expect("the click ended");
            Ok(())
        });
        click_on_the_folder(&mut window);
        assert!(is_busy(&window.window));
        window_is_back.send(()).unwrap();
        window.window.run_until(|window| !is_busy(window));
        window.settle();
        assert!(window.window.office().notice().is_none());
    }

    #[test]
    fn without_a_folder_there_is_no_button() {
        let window = ended(
            RunOutcome::Approved(Unreviewed::default()),
            Evidence::default(),
        );
        assert!(!window.sees_text(texts::OPEN_RECORD_FOLDER));
    }
}
