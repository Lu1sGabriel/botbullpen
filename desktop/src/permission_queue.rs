//! The permission requests that wait for the user, and what a click on one of them decides.
//!
//! In every doubtful case nothing is allowed, and a request that leaves the queue without an answer is
//! denied. There is no clock here: the caller gives `now`, which is the moment of that call, and not of
//! an earlier frame.

use std::collections::VecDeque;
use std::mem;
use std::sync::mpsc::SyncSender;
use std::time::{Duration, Instant};

use botbullpen::agents::{Decision, PermissionId, PermissionRequest};
use botbullpen::orchestration::Role;

use crate::clean_text::CleanText;

/// How long a request has to be visible before it can be allowed, and how long "Negar" waits after another
/// answer, so that the second click of a double click does not decide the next request.
///
/// It is the default time of a double click on Windows, and the whole window counts a double click by it. The
/// user can choose a longer one there, and then a slow second click may come after it.
pub const LEAST_TIME_ON_SCREEN: Duration = Duration::from_millis(500);

/// What the screen shows of a request. It cannot answer it, so whoever keeps one never leaves the agent
/// waiting.
///
/// It has no `Debug`, because the text of a request never goes to the log.
pub struct PendingRequest {
    pub id: PermissionId,
    pub role: Role,
    pub tool: CleanText,
    /// The whole text, whatever its size is.
    pub details: CleanText,
    /// The program tells it to the user, because the text of the agent does not.
    pub may_run_unprotected: bool,
}

/// What became of a click that decided a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answered {
    /// The approval was delivered. It does not mean that the action was allowed: an
    /// [`AgentEvent::PermissionEnded`](botbullpen::agents::AgentEvent::PermissionEnded) with the same id
    /// can still come, and then nothing was.
    Allowed,
    Denied,
    /// The agent does not wait for this request anymore, so nothing was allowed.
    TooLate,
}

/// Whether "Permitir" is enabled for the current request, and what is missing when it is not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhenToAllow {
    Now,
    /// It is visible for too short a time. Nothing else is missing, so a screen that draws only when something
    /// happens has to draw a frame at this moment.
    At(Instant),
    /// The end of its text was not on the screen yet.
    AfterItsEnd,
    /// Some part of it is out of the screen, also if its end was seen before.
    WhenItFits,
    /// The user may not be seeing it.
    WhenVisible,
}

/// A request in the queue. What the user did with it is kept here, and not in the queue, so it can
/// never count for another request.
struct WaitingRequest {
    shown: PendingRequest,
    /// Dropping it denies the request.
    reply: SyncSender<Decision>,
    /// `None` while the user cannot see the request.
    visible_since: Option<Instant>,
    end_was_seen: bool,
    /// The last frame had no space for all of it.
    is_cut: bool,
    /// The button of the mouse went down on "Permitir" when that was possible, and is still down.
    is_pressed: bool,
}

impl WaitingRequest {
    fn when_to_allow(&self, now: Instant) -> WhenToAllow {
        match self.visible_since {
            None if self.is_cut => WhenToAllow::WhenItFits,
            None => WhenToAllow::WhenVisible,
            Some(_) if !self.end_was_seen => WhenToAllow::AfterItsEnd,
            Some(since) if has_waited_enough(since, now) => WhenToAllow::Now,
            Some(since) => WhenToAllow::At(since + LEAST_TIME_ON_SCREEN),
        }
    }

    fn can_be_allowed(&self, now: Instant) -> bool {
        self.when_to_allow(now) == WhenToAllow::Now
    }
}

/// A clock that went backwards counts as no time at all.
fn has_waited_enough(since: Instant, now: Instant) -> bool {
    now.saturating_duration_since(since) >= LEAST_TIME_ON_SCREEN
}

/// The requests in the order in which they came. Only the oldest one, the current, is on the screen, and
/// a call about any other id decides nothing.
#[derive(Default)]
pub struct PermissionQueue {
    waiting: VecDeque<WaitingRequest>,
    /// When the user last answered a request, also if it was too late.
    last_answer: Option<Instant>,
    /// Kept here and not in a request, because it is also true for the ones that arrive later. A new queue
    /// is not visible, so a caller that forgets to tell it never allows anything.
    is_visible: bool,
}

impl PermissionQueue {
    /// The texts of the request are cleaned here, once.
    pub fn push(&mut self, role: Role, request: PermissionRequest) {
        let PermissionRequest {
            id,
            tool,
            details,
            may_run_unprotected,
            reply,
        } = request;
        self.waiting.push_back(WaitingRequest {
            shown: PendingRequest {
                id,
                role,
                tool: CleanText::whole_name(&tool),
                details: CleanText::request_details(&details),
                may_run_unprotected,
            },
            reply,
            visible_since: None,
            end_was_seen: false,
            is_cut: false,
            is_pressed: false,
        });
    }

    /// The oldest request, the only one that the screen shows.
    #[must_use]
    pub fn current(&self) -> Option<&PendingRequest> {
        self.waiting.front().map(|request| &request.shown)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.waiting.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }

    #[must_use]
    pub fn has_request_of(&self, role: Role) -> bool {
        self.waiting
            .iter()
            .any(|request| request.shown.role == role)
    }

    /// Called in every frame that draws the whole current request. The first one starts its time. It does nothing
    /// between [`hidden`](Self::hidden) and [`visible_again`](Self::visible_again), because a window that
    /// the user does not see may go on drawing.
    ///
    /// `end_is_visible` tells whether the end of the text is on the screen. Once is enough, also if the
    /// user scrolls back.
    pub fn shown(&mut self, id: PermissionId, end_is_visible: bool, now: Instant) {
        if !self.is_visible {
            return;
        }
        if let Some(current) = self.current_with(id) {
            current.visible_since.get_or_insert(now);
            current.end_was_seen |= end_is_visible;
            current.is_cut = false;
        }
    }

    /// Called instead of [`shown`](Self::shown) in every frame that has no space for the whole request: who asks, the
    /// tool, the text and the buttons. The window may be small, the zoom large or a notice high.
    ///
    /// The request loses its time and its press, as in [`hidden`](Self::hidden), and gets a new time at the next
    /// [`shown`](Self::shown). That its end was already seen changes nothing here.
    pub fn does_not_fit(&mut self, id: PermissionId) {
        if !self.is_visible {
            return;
        }
        if let Some(current) = self.current_with(id) {
            current.visible_since = None;
            current.is_cut = true;
            current.is_pressed = false;
        }
    }

    /// The current request is in another place of the screen, or has another size, and the user did nothing in it: the
    /// zoom or the scale of the monitor changed. Called before the frame that draws it there.
    ///
    /// It loses its time and its press, as in [`does_not_fit`](Self::does_not_fit), because "Permitir" may now be under a
    /// mouse that was over something else.
    pub fn moved(&mut self) {
        if let Some(current) = self.waiting.front_mut() {
            current.visible_since = None;
            current.is_pressed = false;
        }
    }

    /// The user may not see the requests: the window lost the focus or was minimized, a dialog is open, or
    /// the request is not drawn anymore, because another panel or tab is open. Called when the message of
    /// the window arrives, because a hidden window may draw no frame.
    ///
    /// The current request loses its time and its press. Until [`visible_again`](Self::visible_again), no
    /// request can be allowed, not even one that arrives later. It can still be denied.
    ///
    /// On Windows, a window that is covered and still has the focus cannot be detected: its time goes on.
    pub fn hidden(&mut self) {
        self.is_visible = false;
        if let Some(current) = self.waiting.front_mut() {
            current.visible_since = None;
            current.is_cut = false;
            current.is_pressed = false;
        }
    }

    /// The panel with the current request closed, or shows something else. It goes on waiting, as in
    /// [`hidden`](Self::hidden), and the end of its text has to be seen again: the user may come back much later.
    pub fn put_away(&mut self) {
        self.hidden();
        if let Some(current) = self.waiting.front_mut() {
            current.end_was_seen = false;
        }
    }

    /// The user can see the place of the requests, also for the first time. The time of the current one
    /// starts at the next [`shown`](Self::shown). It may be called in every frame: a request that is
    /// already visible keeps its time.
    pub fn visible_again(&mut self) {
        self.is_visible = true;
    }

    /// Whether "Permitir" is enabled for the current request.
    #[must_use]
    pub fn can_allow(&self, now: Instant) -> bool {
        self.when_to_allow(now) == Some(WhenToAllow::Now)
    }

    /// The same, with what is missing. `None` without a request.
    #[must_use]
    pub fn when_to_allow(&self, now: Instant) -> Option<WhenToAllow> {
        self.waiting
            .front()
            .map(|current| current.when_to_allow(now))
    }

    /// The button of the mouse went down on "Permitir". It counts only if the request could already be
    /// allowed. An earlier press is forgotten in any case, because the mouse has only one.
    pub fn allow_pressed(&mut self, id: PermissionId, now: Instant) {
        if let Some(current) = self.waiting.front_mut() {
            current.is_pressed = current.shown.id == id && current.can_be_allowed(now);
        }
    }

    /// The button of the mouse went up on "Permitir". It allows the request only if the button also went
    /// down on it, and `None` means that nothing was decided. In any case the press is over.
    pub fn allow_released(&mut self, id: PermissionId, now: Instant) -> Option<Answered> {
        let current = self.waiting.front_mut()?;
        let was_pressed = mem::take(&mut current.is_pressed);
        if !was_pressed || current.shown.id != id || !current.can_be_allowed(now) {
            return None;
        }
        self.answer_current(Decision::Allow, now)
    }

    /// The button of the mouse was released anywhere else.
    pub fn allow_cancelled(&mut self) {
        if let Some(current) = self.waiting.front_mut() {
            current.is_pressed = false;
        }
    }

    /// Denies the current request, even if the user did not read it yet. `None` means that nothing was
    /// decided: the request is not the current one, or [`LEAST_TIME_ON_SCREEN`] did not pass since
    /// another answer, and then it is the second click of a double click.
    pub fn deny(&mut self, id: PermissionId, now: Instant) -> Option<Answered> {
        self.current_with(id)?;
        if self
            .last_answer
            .is_some_and(|answer| !has_waited_enough(answer, now))
        {
            return None;
        }
        self.answer_current(Decision::Deny, now)
    }

    /// Takes out a request that ended without an answer of the user, and returns it for the notice on the
    /// screen. Its reply is dropped here, which denies it if the agent still waits.
    ///
    /// `None` when it already left, which is what happens to the end of a request that was just answered.
    pub fn remove(&mut self, id: PermissionId) -> Option<PendingRequest> {
        let index = self
            .waiting
            .iter()
            .position(|request| request.shown.id == id)?;
        self.waiting.remove(index).map(|request| request.shown)
    }

    /// Takes out the requests of a role that ended, as [`remove`](Self::remove) does, and tells how many.
    pub fn remove_all_of(&mut self, role: Role) -> usize {
        let count_before = self.waiting.len();
        self.waiting.retain(|request| request.shown.role != role);
        count_before - self.waiting.len()
    }

    /// Denies every request, when the user stops the run or closes the program, and tells how many.
    pub fn deny_all(&mut self) -> usize {
        let count = self.waiting.len();
        for request in self.waiting.drain(..) {
            // It fails when the agent does not wait anymore, and then there is nothing to deny.
            let _ = request.reply.try_send(Decision::Deny);
        }
        count
    }

    fn current_with(&mut self, id: PermissionId) -> Option<&mut WaitingRequest> {
        self.waiting
            .front_mut()
            .filter(|current| current.shown.id == id)
    }

    /// The only place that delivers an answer of the user.
    fn answer_current(&mut self, decision: Decision, now: Instant) -> Option<Answered> {
        let current = self.waiting.pop_front()?;
        self.last_answer = Some(now);
        // Never `send`, which could block the window. After a failure the reply is dropped, which denies.
        let was_delivered = current.reply.try_send(decision).is_ok();
        Some(match (was_delivered, decision) {
            (false, _) => Answered::TooLate,
            (true, Decision::Allow) => Answered::Allowed,
            (true, Decision::Deny) => Answered::Denied,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};

    use super::*;

    const IMPLEMENTER: Role = Role::Implementer(1);
    const REVIEWER: Role = Role::Reviewer(1);

    /// What the agent of a request sees.
    struct Agent {
        id: PermissionId,
        decision: Receiver<Decision>,
    }

    impl Agent {
        fn still_waits(&self) -> bool {
            self.decision.try_recv() == Err(TryRecvError::Empty)
        }

        fn received(&self, decision: Decision) -> bool {
            self.decision.try_recv() == Ok(decision)
        }

        /// The agents take it as a denial.
        fn lost_the_reply(&self) -> bool {
            self.decision.try_recv() == Err(TryRecvError::Disconnected)
        }
    }

    fn push_request(queue: &mut PermissionQueue, role: Role) -> Agent {
        let (reply, decision) = sync_channel(1);
        let request = PermissionRequest::new("Bash".to_owned(), "cargo test".to_owned(), reply);
        let id = request.id;
        queue.push(role, request);
        Agent { id, decision }
    }

    fn visible_queue() -> PermissionQueue {
        let mut queue = PermissionQueue::default();
        queue.visible_again();
        queue
    }

    fn queue_with_two_requests() -> (PermissionQueue, Agent, Agent) {
        let mut queue = visible_queue();
        let first = push_request(&mut queue, IMPLEMENTER);
        let second = push_request(&mut queue, REVIEWER);
        (queue, first, second)
    }

    /// The same clock for a whole test: the moment that is some milliseconds after its start.
    fn test_clock() -> impl Fn(u64) -> Instant {
        let start = Instant::now();
        move |milliseconds| start + Duration::from_millis(milliseconds)
    }

    fn click_allow(
        queue: &mut PermissionQueue,
        id: PermissionId,
        now: Instant,
    ) -> Option<Answered> {
        queue.allow_pressed(id, now);
        queue.allow_released(id, now)
    }

    fn current_id(queue: &PermissionQueue) -> Option<PermissionId> {
        queue.current().map(|request| request.id)
    }

    #[test]
    fn the_oldest_request_is_the_current_one() {
        let (mut queue, first, second) = queue_with_two_requests();

        let current = queue.current().expect("there are two requests");
        assert_eq!(current.id, first.id);
        assert_eq!(current.role, IMPLEMENTER);
        assert_eq!(current.tool.as_str(), "Bash");
        assert_eq!(current.details.as_str(), "cargo test");
        assert_eq!(queue.len(), 2);

        queue.remove(first.id);
        assert_eq!(current_id(&queue), Some(second.id));
        assert!(!queue.has_request_of(IMPLEMENTER));
        assert!(queue.has_request_of(REVIEWER));
        assert!(!queue.has_request_of(Role::Reviewer(2)));

        queue.remove(second.id);
        assert!(queue.current().is_none());
        assert!(queue.is_empty());
    }

    #[test]
    fn a_click_allows_the_request() {
        let at = test_clock();
        let (mut queue, first, second) = queue_with_two_requests();
        queue.shown(first.id, true, at(0));

        queue.allow_pressed(first.id, at(500));
        assert!(first.still_waits());
        assert_eq!(
            queue.allow_released(first.id, at(600)),
            Some(Answered::Allowed)
        );

        assert!(first.received(Decision::Allow));
        assert!(second.still_waits());
        assert_eq!(current_id(&queue), Some(second.id));
    }

    #[test]
    fn a_request_that_moved_loses_its_time_and_its_press() {
        let mut queue = PermissionQueue::default();
        // Nothing to move.
        queue.moved();
        let agent = push_request(&mut queue, IMPLEMENTER);
        let start = Instant::now();
        let later = start + LEAST_TIME_ON_SCREEN;
        queue.visible_again();
        queue.shown(agent.id, true, start);
        queue.allow_pressed(agent.id, later);
        queue.moved();
        assert_eq!(queue.when_to_allow(later), Some(WhenToAllow::WhenVisible));

        // The end was already seen, and the button was held the whole time.
        queue.shown(agent.id, false, later);
        let again = later + LEAST_TIME_ON_SCREEN;
        assert_eq!(queue.when_to_allow(later), Some(WhenToAllow::At(again)));
        assert_eq!(queue.allow_released(agent.id, again), None);
        assert!(agent.still_waits());

        // It does not show what is hidden.
        queue.hidden();
        queue.moved();
        queue.shown(agent.id, true, later);
        assert!(!queue.can_allow(again));
    }

    /// The memory that the end was seen does not keep it enabled.
    #[test]
    fn a_request_that_does_not_fit_loses_its_time_and_its_press() {
        let mut queue = PermissionQueue::default();
        let agent = push_request(&mut queue, IMPLEMENTER);
        let start = Instant::now();
        let later = start + LEAST_TIME_ON_SCREEN;
        queue.visible_again();
        queue.shown(agent.id, true, start);
        queue.allow_pressed(agent.id, later);
        queue.does_not_fit(agent.id);
        assert_eq!(queue.when_to_allow(later), Some(WhenToAllow::WhenItFits));

        queue.shown(agent.id, false, later);
        let again = later + LEAST_TIME_ON_SCREEN;
        assert_eq!(queue.when_to_allow(later), Some(WhenToAllow::At(again)));
        assert!(queue.can_allow(again));
        // The button was held the whole time.
        assert_eq!(queue.allow_released(agent.id, again), None);
        assert!(agent.still_waits());

        // What hides it matters more.
        queue.does_not_fit(agent.id);
        queue.hidden();
        queue.does_not_fit(agent.id);
        assert_eq!(queue.when_to_allow(again), Some(WhenToAllow::WhenVisible));
    }

    #[test]
    fn it_tells_what_is_missing_to_allow() {
        let at = test_clock();
        assert_eq!(PermissionQueue::default().when_to_allow(at(0)), None);
        let (mut queue, first, _second) = queue_with_two_requests();
        let when = |queue: &PermissionQueue, now| queue.when_to_allow(at(now)).unwrap();
        assert_eq!(when(&queue, 0), WhenToAllow::WhenVisible);
        queue.shown(first.id, false, at(0));
        assert_eq!(when(&queue, 900), WhenToAllow::AfterItsEnd);
        queue.shown(first.id, true, at(100));
        assert_eq!(when(&queue, 499), WhenToAllow::At(at(500)));
        assert_eq!(when(&queue, 500), WhenToAllow::Now);
        queue.hidden();
        assert_eq!(when(&queue, 900), WhenToAllow::WhenVisible);
    }

    #[test]
    fn a_click_never_decides_the_next_request() {
        let at = test_clock();
        let (mut queue, first, second) = queue_with_two_requests();
        queue.shown(first.id, true, at(0));
        queue.allow_pressed(first.id, at(1000));

        queue.remove(first.id);
        queue.shown(second.id, true, at(1010));

        // Also when the user holds the button until the second one could be allowed.
        assert_eq!(queue.allow_released(second.id, at(2000)), None);
        assert!(second.still_waits());
        assert_eq!(current_id(&queue), Some(second.id));
    }

    #[test]
    fn a_release_for_a_request_that_left_decides_nothing() {
        let at = test_clock();
        let (mut queue, first, second) = queue_with_two_requests();
        queue.shown(first.id, true, at(0));
        queue.allow_pressed(first.id, at(1000));
        queue.remove(first.id);
        queue.shown(second.id, true, at(1010));

        assert_eq!(queue.allow_released(first.id, at(2000)), None);
        assert_eq!(click_allow(&mut queue, first.id, at(2100)), None);
        assert_eq!(queue.deny(first.id, at(2200)), None);

        assert!(first.lost_the_reply());
        assert!(second.still_waits());
    }

    #[test]
    fn the_end_of_another_request_does_not_disturb_a_click() {
        let at = test_clock();
        let (mut queue, first, second) = queue_with_two_requests();
        queue.shown(first.id, true, at(0));
        queue.allow_pressed(first.id, at(500));

        queue.remove(second.id);
        push_request(&mut queue, REVIEWER);

        assert_eq!(
            queue.allow_released(first.id, at(600)),
            Some(Answered::Allowed)
        );
    }

    #[test]
    fn a_press_released_elsewhere_is_forgotten() {
        let at = test_clock();
        let (mut queue, first, _second) = queue_with_two_requests();
        queue.shown(first.id, true, at(0));

        queue.allow_pressed(first.id, at(500));
        queue.allow_cancelled();

        assert_eq!(queue.allow_released(first.id, at(600)), None);
        assert!(first.still_waits());
    }

    #[test]
    fn a_release_without_a_press_decides_nothing() {
        let at = test_clock();
        let (mut queue, first, _second) = queue_with_two_requests();
        queue.shown(first.id, true, at(0));

        assert_eq!(queue.allow_released(first.id, at(1000)), None);
        assert!(first.still_waits());
    }

    #[test]
    fn a_release_for_another_request_ends_the_press() {
        let at = test_clock();
        let (mut queue, first, second) = queue_with_two_requests();
        queue.shown(first.id, true, at(0));
        queue.allow_pressed(first.id, at(500));

        assert_eq!(queue.allow_released(second.id, at(600)), None);
        assert_eq!(queue.allow_released(first.id, at(700)), None);

        assert!(first.still_waits());
        assert!(second.still_waits());
    }

    #[test]
    fn a_press_for_another_request_replaces_the_press() {
        let at = test_clock();
        let (mut queue, first, second) = queue_with_two_requests();
        queue.shown(first.id, true, at(0));
        queue.allow_pressed(first.id, at(500));

        queue.allow_pressed(second.id, at(600));

        assert_eq!(queue.allow_released(first.id, at(700)), None);
        assert!(first.still_waits());
    }

    #[test]
    fn a_double_click_allows_only_the_first() {
        let at = test_clock();
        let (mut queue, first, second) = queue_with_two_requests();
        queue.shown(first.id, true, at(0));

        assert_eq!(
            click_allow(&mut queue, first.id, at(1000)),
            Some(Answered::Allowed)
        );
        // Before any frame with the second one, and after it.
        assert_eq!(click_allow(&mut queue, second.id, at(1005)), None);
        queue.shown(second.id, true, at(1010));
        assert_eq!(click_allow(&mut queue, second.id, at(1200)), None);

        assert!(second.still_waits());
    }

    #[test]
    fn a_double_click_denies_only_the_first() {
        let at = test_clock();
        let (mut queue, first, second) = queue_with_two_requests();

        assert_eq!(queue.deny(first.id, at(1000)), Some(Answered::Denied));
        assert_eq!(queue.deny(second.id, at(1499)), None);
        assert!(first.received(Decision::Deny));
        assert!(second.still_waits());

        assert_eq!(queue.deny(second.id, at(1500)), Some(Answered::Denied));
        assert!(second.received(Decision::Deny));
    }

    #[test]
    fn deny_also_waits_after_an_approval_and_after_a_late_answer() {
        let at = test_clock();
        let (mut queue, first, second) = queue_with_two_requests();
        queue.shown(first.id, true, at(0));
        assert_eq!(
            click_allow(&mut queue, first.id, at(1000)),
            Some(Answered::Allowed)
        );
        assert_eq!(queue.deny(second.id, at(1200)), None);
        assert!(second.still_waits());

        drop(second.decision);
        assert_eq!(queue.deny(second.id, at(1500)), Some(Answered::TooLate));
        let third = push_request(&mut queue, IMPLEMENTER);
        assert_eq!(queue.deny(third.id, at(1700)), None);
        assert!(third.still_waits());
    }

    #[test]
    fn allow_waits_for_the_end_of_the_text_and_for_the_time() {
        let at = test_clock();
        let (mut queue, first, _second) = queue_with_two_requests();
        assert!(!queue.can_allow(at(0)));

        queue.shown(first.id, false, at(0));
        assert!(!queue.can_allow(at(500)));
        assert_eq!(click_allow(&mut queue, first.id, at(500)), None);

        // The end was seen once, and then the user scrolled back.
        queue.shown(first.id, true, at(100));
        queue.shown(first.id, false, at(200));
        assert!(!queue.can_allow(at(499)));
        assert_eq!(click_allow(&mut queue, first.id, at(499)), None);
        assert!(queue.can_allow(at(500)));
        assert_eq!(
            click_allow(&mut queue, first.id, at(500)),
            Some(Answered::Allowed)
        );
    }

    #[test]
    fn a_short_request_also_waits_for_the_time() {
        let at = test_clock();
        let mut queue = visible_queue();
        let only = push_request(&mut queue, IMPLEMENTER);

        queue.shown(only.id, true, at(0));

        assert!(!queue.can_allow(at(0)));
        assert!(!queue.can_allow(at(499)));
        assert!(queue.can_allow(at(500)));
    }

    #[test]
    fn a_request_that_is_not_the_current_one_cannot_be_prepared() {
        let at = test_clock();
        let (mut queue, first, second) = queue_with_two_requests();

        queue.shown(second.id, true, at(0));
        assert!(!queue.can_allow(at(1000)));
        assert_eq!(click_allow(&mut queue, second.id, at(1000)), None);
        assert_eq!(queue.deny(second.id, at(1000)), None);

        queue.remove(first.id);
        assert!(!queue.can_allow(at(1000)));
        assert!(second.still_waits());
    }

    #[test]
    fn the_time_counts_only_while_the_request_is_visible() {
        let at = test_clock();
        let (mut queue, first, _second) = queue_with_two_requests();
        queue.shown(first.id, true, at(0));
        assert!(queue.can_allow(at(1000)));

        queue.hidden();

        // No frame was drawn since then.
        assert!(!queue.can_allow(at(5000)));
        assert_eq!(click_allow(&mut queue, first.id, at(5000)), None);

        // The end that was seen before still counts.
        queue.visible_again();
        queue.shown(first.id, false, at(5000));
        assert!(!queue.can_allow(at(5499)));
        assert!(queue.can_allow(at(5500)));
        assert!(first.still_waits());
    }

    #[test]
    fn a_press_held_while_the_request_was_hidden_is_forgotten() {
        let at = test_clock();
        let (mut queue, first, _second) = queue_with_two_requests();
        queue.shown(first.id, true, at(0));
        queue.allow_pressed(first.id, at(1000));

        queue.hidden();
        queue.visible_again();
        queue.shown(first.id, true, at(2000));

        assert!(queue.can_allow(at(3000)));
        assert_eq!(queue.allow_released(first.id, at(3000)), None);
        assert!(first.still_waits());
    }

    /// Draws the request in 60 frames, from the given moment on, and then clicks on "Permitir".
    fn draw_for_a_second_and_click_allow(
        queue: &mut PermissionQueue,
        id: PermissionId,
        at: &impl Fn(u64) -> Instant,
        from: u64,
    ) -> Option<Answered> {
        for frame in 0..60 {
            queue.shown(id, true, at(from + frame * 16));
        }
        click_allow(queue, id, at(from + 1000))
    }

    #[test]
    fn a_request_that_arrives_while_hidden_waits_for_the_return_of_the_window() {
        let at = test_clock();
        let mut queue = visible_queue();
        queue.hidden();
        let only = push_request(&mut queue, IMPLEMENTER);

        assert_eq!(
            draw_for_a_second_and_click_allow(&mut queue, only.id, &at, 0),
            None
        );

        // The time starts at the next frame, and not at the return.
        queue.visible_again();
        assert!(!queue.can_allow(at(2000)));
        queue.shown(only.id, true, at(3000));
        assert!(!queue.can_allow(at(3499)));
        assert_eq!(
            click_allow(&mut queue, only.id, at(3500)),
            Some(Answered::Allowed)
        );
    }

    #[test]
    fn the_next_request_is_also_hidden() {
        let at = test_clock();
        let (mut queue, first, second) = queue_with_two_requests();
        queue.shown(first.id, true, at(0));
        queue.hidden();
        queue.remove(first.id);

        assert_eq!(
            draw_for_a_second_and_click_allow(&mut queue, second.id, &at, 100),
            None
        );
        assert!(second.still_waits());
    }

    #[test]
    fn a_new_queue_allows_nothing_before_the_window_is_visible() {
        let at = test_clock();
        let mut queue = PermissionQueue::default();
        let only = push_request(&mut queue, IMPLEMENTER);

        assert_eq!(
            draw_for_a_second_and_click_allow(&mut queue, only.id, &at, 0),
            None
        );
        assert!(only.still_waits());
    }

    #[test]
    fn telling_again_that_the_window_is_visible_changes_nothing() {
        let at = test_clock();
        let (mut queue, first, _second) = queue_with_two_requests();
        queue.shown(first.id, true, at(0));
        queue.visible_again();
        assert!(queue.can_allow(at(500)));

        queue.allow_pressed(first.id, at(500));
        queue.visible_again();
        assert_eq!(
            queue.allow_released(first.id, at(600)),
            Some(Answered::Allowed)
        );
    }

    #[test]
    fn a_hidden_request_can_be_denied() {
        let at = test_clock();
        let (mut queue, first, _second) = queue_with_two_requests();
        queue.hidden();

        assert_eq!(queue.deny(first.id, at(0)), Some(Answered::Denied));
        assert!(first.received(Decision::Deny));
    }

    #[test]
    fn a_press_before_the_time_does_not_count_when_released_after_it() {
        let at = test_clock();
        let (mut queue, first, _second) = queue_with_two_requests();
        queue.shown(first.id, true, at(0));

        queue.allow_pressed(first.id, at(499));

        assert_eq!(queue.allow_released(first.id, at(600)), None);
        assert!(first.still_waits());
    }

    #[test]
    fn a_press_before_the_end_of_the_text_does_not_count_when_released_after_it() {
        let at = test_clock();
        let (mut queue, first, _second) = queue_with_two_requests();
        queue.shown(first.id, false, at(0));

        queue.allow_pressed(first.id, at(600));
        queue.shown(first.id, true, at(610));

        assert_eq!(queue.allow_released(first.id, at(700)), None);
        assert!(first.still_waits());
    }

    #[test]
    fn a_clock_that_goes_backwards_allows_nothing() {
        let at = test_clock();
        let (mut queue, first, _second) = queue_with_two_requests();
        queue.shown(first.id, true, at(1000));

        assert!(!queue.can_allow(at(0)));
        // An older frame does not bring the start of the time forward.
        queue.shown(first.id, true, at(0));
        assert!(!queue.can_allow(at(1499)));

        queue.allow_pressed(first.id, at(1500));
        assert_eq!(queue.allow_released(first.id, at(900)), None);
        assert!(first.still_waits());
    }

    #[test]
    fn an_answer_that_nobody_waits_for_is_too_late() {
        let at = test_clock();
        let (mut queue, first, second) = queue_with_two_requests();
        drop(first.decision);
        drop(second.decision);

        queue.shown(first.id, true, at(0));
        assert_eq!(
            click_allow(&mut queue, first.id, at(500)),
            Some(Answered::TooLate)
        );
        assert_eq!(queue.deny(second.id, at(1000)), Some(Answered::TooLate));
        assert!(queue.is_empty());
    }

    #[test]
    fn an_answer_that_cannot_be_delivered_at_once_never_blocks_nor_allows() {
        let at = test_clock();
        let mut queue = visible_queue();
        // Without a place for the answer, a `send` would wait for an agent that is not looking.
        let (reply, decision) = sync_channel(0);
        let request = PermissionRequest::new("Bash".to_owned(), "cargo test".to_owned(), reply);
        let id = request.id;
        queue.push(IMPLEMENTER, request);
        queue.shown(id, true, at(0));

        assert_eq!(
            click_allow(&mut queue, id, at(500)),
            Some(Answered::TooLate)
        );
        assert_eq!(decision.try_recv(), Err(TryRecvError::Disconnected));
    }

    #[test]
    fn the_first_request_can_be_denied_at_any_time() {
        let at = test_clock();
        let (mut queue, first, _second) = queue_with_two_requests();

        // It was not even drawn.
        assert_eq!(queue.deny(first.id, at(0)), Some(Answered::Denied));
        assert!(first.received(Decision::Deny));
    }

    #[test]
    fn deny_all_answers_every_request() {
        let (mut queue, first, second) = queue_with_two_requests();

        assert_eq!(queue.deny_all(), 2);

        assert!(first.received(Decision::Deny));
        assert!(second.received(Decision::Deny));
        assert!(queue.is_empty());
        assert_eq!(queue.deny_all(), 0);
    }

    #[test]
    fn requests_of_a_role_that_ended_leave_the_queue() {
        let at = test_clock();
        let (mut queue, first, second) = queue_with_two_requests();
        let third = push_request(&mut queue, IMPLEMENTER);
        queue.shown(first.id, true, at(0));
        queue.allow_pressed(first.id, at(500));

        assert_eq!(queue.remove_all_of(IMPLEMENTER), 2);

        assert!(first.lost_the_reply());
        assert!(third.lost_the_reply());
        assert!(!queue.has_request_of(IMPLEMENTER));
        assert_eq!(current_id(&queue), Some(second.id));
        assert_eq!(queue.allow_released(second.id, at(600)), None);
        assert!(second.still_waits());
        assert_eq!(queue.remove_all_of(IMPLEMENTER), 0);
    }

    #[test]
    fn a_removed_request_never_leaves_the_agent_waiting() {
        let (mut queue, first, second) = queue_with_two_requests();

        // It is still in use, as when the window shows a notice about it.
        let removed = queue.remove(first.id).expect("it is in the queue");
        assert_eq!(removed.id, first.id);
        assert!(first.lost_the_reply());

        assert!(queue.remove(first.id).is_none());
        assert_eq!(queue.len(), 1);
        assert!(second.still_waits());
    }

    #[test]
    fn a_queue_that_is_dropped_leaves_no_agent_waiting() {
        let (queue, first, second) = queue_with_two_requests();

        drop(queue);

        assert!(first.lost_the_reply());
        assert!(second.lost_the_reply());
    }

    #[test]
    fn an_empty_queue_accepts_every_call() {
        let at = test_clock();
        let mut queue = visible_queue();
        let gone = push_request(&mut queue, IMPLEMENTER);
        queue.remove(gone.id);

        queue.shown(gone.id, true, at(0));
        queue.hidden();
        queue.allow_cancelled();

        assert!(!queue.can_allow(at(1000)));
        assert_eq!(click_allow(&mut queue, gone.id, at(1000)), None);
        assert_eq!(queue.deny(gone.id, at(1000)), None);
        assert!(queue.remove(gone.id).is_none());
    }
}
