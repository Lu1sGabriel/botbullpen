//! The permission requests, as the window sees them. The queue has the rules of a click, and every call
//! passes through here, so that the desks, the messages, the panel and the notices follow each answer.

use std::time::Instant;

use botbullpen::agents::{Decision, PermissionId, PermissionRequest};
use botbullpen::orchestration::Role;

use super::{OfficeState, Panel, PersonTab, Phase};
use crate::clean_text::{CleanMessage, CleanText};
use crate::permission_queue::{Answered, PendingRequest, PermissionQueue, WhenToAllow};
use crate::texts;

impl OfficeState {
    /// The request that the open card shows: the oldest one.
    #[must_use]
    pub fn current_request(&self) -> Option<&PendingRequest> {
        self.requests.current()
    }

    /// How many requests wait, with the current one.
    #[must_use]
    pub fn waiting_requests(&self) -> usize {
        self.requests.len()
    }

    /// See [`PermissionQueue::shown`].
    pub fn request_shown(&mut self, id: PermissionId, end_is_visible: bool, now: Instant) {
        self.requests.shown(id, end_is_visible, now);
    }

    /// See [`PermissionQueue::does_not_fit`].
    pub fn request_does_not_fit(&mut self, id: PermissionId) {
        self.requests.does_not_fit(id);
    }

    /// See [`PermissionQueue::moved`].
    pub fn request_moved(&mut self) {
        self.requests.moved();
    }

    /// See [`PermissionQueue::hidden`]. The window calls it when it loses the focus, is minimized or opens a
    /// dialog. A change of the panel is already noticed here.
    pub fn requests_hidden(&mut self) {
        self.requests.hidden();
    }

    /// See [`PermissionQueue::visible_again`]. The window calls it in every frame in which nothing covers
    /// the panel. It does nothing while the panel is not on the messages of the current request.
    pub fn requests_visible_again(&mut self) {
        if self.panel_shows_current_request() {
            self.requests.visible_again();
        }
    }

    /// See [`PermissionQueue::can_allow`].
    #[must_use]
    pub fn can_allow(&self, now: Instant) -> bool {
        self.requests.can_allow(now)
    }

    /// See [`PermissionQueue::when_to_allow`].
    #[must_use]
    pub fn when_to_allow(&self, now: Instant) -> Option<WhenToAllow> {
        self.requests.when_to_allow(now)
    }

    /// See [`PermissionQueue::allow_pressed`].
    pub fn allow_pressed(&mut self, id: PermissionId, now: Instant) {
        self.requests.allow_pressed(id, now);
    }

    /// See [`PermissionQueue::allow_released`].
    pub fn allow_released(&mut self, id: PermissionId, now: Instant) -> Option<Answered> {
        self.answer(Decision::Allow, |requests| requests.allow_released(id, now))
    }

    /// See [`PermissionQueue::allow_cancelled`].
    pub fn allow_cancelled(&mut self) {
        self.requests.allow_cancelled();
    }

    /// See [`PermissionQueue::deny`].
    pub fn deny(&mut self, id: PermissionId, now: Instant) -> Option<Answered> {
        self.answer(Decision::Deny, |requests| requests.deny(id, now))
    }

    pub(super) fn receive_request(&mut self, role: Role, request: PermissionRequest) {
        let tool = CleanText::name(&request.tool);
        self.desks
            .tell(role, CleanMessage::quoting(texts::ASKED_PERMISSION, tool));
        if matches!(self.phase, Phase::Stopping { .. }) {
            // It fails when the agent does not wait anymore, and then there is nothing to deny.
            let _ = request.reply.try_send(Decision::Deny);
            self.desks
                .tell(role, CleanMessage::program(texts::DENIED_BY_THE_STOP));
            return;
        }
        self.change_requests(|requests| requests.push(role, request));
    }

    /// Nobody waits for the answer anymore, and nothing was allowed, whatever the user clicked.
    pub(super) fn end_request(&mut self, role: Role, id: PermissionId) {
        if let Some(request) = self.change_requests(|requests| requests.remove(id)) {
            let text = texts::request_expired(request.role);
            self.tell_with_notice(request.role, CleanMessage::quoting(text, request.tool));
        } else if let Some(tool) = self.approvals.remove(&id) {
            let message = CleanMessage::quoting(texts::ANSWER_CAME_TOO_LATE, tool);
            self.tell_with_notice(role, message);
        }
    }

    /// The agent ended, so it waits for nothing.
    pub(super) fn end_requests_of(&mut self, role: Role) {
        if self.change_requests(|requests| requests.remove_all_of(role)) > 0 {
            let message = CleanMessage::program(texts::request_expired(role));
            self.tell_with_notice(role, message);
        }
    }

    /// Denies everything because the user asked to stop.
    pub(super) fn deny_requests_by_the_stop(&mut self) {
        for role in self.roles() {
            if self.requests.has_request_of(role) {
                self.desks
                    .tell(role, CleanMessage::program(texts::DENIED_BY_THE_STOP));
            }
        }
        self.requests.deny_all();
    }

    /// The tab where the card of the current request is.
    #[must_use]
    pub fn panel_shows_current_request(&self) -> bool {
        self.requests
            .current()
            .is_some_and(|request| self.panel == panel_of_request(request.role))
    }

    /// The only place where a request may become the current one, and then the panel opens on it: the user
    /// has something to decide there.
    fn change_requests<T>(&mut self, change: impl FnOnce(&mut PermissionQueue) -> T) -> T {
        let id_before = self.requests.current().map(|request| request.id);
        let result = change(&mut self.requests);
        if let Some(current) = self.requests.current()
            && Some(current.id) != id_before
        {
            self.set_panel(panel_of_request(current.role));
        }
        result
    }

    fn answer(
        &mut self,
        decision: Decision,
        click: impl FnOnce(&mut PermissionQueue) -> Option<Answered>,
    ) -> Option<Answered> {
        let asked = self
            .requests
            .current()
            .map(|request| (request.id, request.role, request.tool.clone()));
        let answered = self.change_requests(click)?;
        let (id, role, tool) = asked?;
        match (answered, decision) {
            (Answered::Allowed, _) => {
                self.approvals.insert(id, tool.clone());
                let message = CleanMessage::quoting(texts::APPROVAL_SENT, tool);
                self.desks.tell(role, message);
            }
            (Answered::Denied, _) => {
                let message = CleanMessage::quoting(texts::DENIED, tool);
                self.desks.tell(role, message);
            }
            (Answered::TooLate, Decision::Allow) => {
                let message = CleanMessage::quoting(texts::ANSWER_CAME_TOO_LATE, tool);
                self.tell_with_notice(role, message);
            }
            (Answered::TooLate, Decision::Deny) => {
                let message = CleanMessage::quoting(texts::request_expired(role), tool);
                self.tell_with_notice(role, message);
            }
        }
        Some(answered)
    }

    /// In the messages, where it stays, and as a notice, because the card just left the screen.
    fn tell_with_notice(&mut self, role: Role, message: CleanMessage) {
        self.desks.tell(role, message.clone());
        self.notices.add(message);
    }
}

fn panel_of_request(role: Role) -> Panel {
    Panel::Person {
        role,
        tab: PersonTab::Messages,
    }
}
