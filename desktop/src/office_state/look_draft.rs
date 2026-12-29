//! The look that the user is putting together for somebody of the team. The office shows it only after "Salvar".
//!
//! It is only a drawing, so it can change in the middle of a run: the team, the agents and the run stay as they are.

use botbullpen::orchestration::Role;

use super::{LookTab, OfficeState, Panel, PersonTab};
use crate::pixel_art::PersonLook;

/// It stays when something else takes the panel, as a permission request does, until the user saves it, gives up, or opens
/// the look of another person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct LookDraft {
    role: Role,
    look: PersonLook,
    /// Where the user goes back to: the settings, or the adjustments of the person.
    is_of_the_settings: bool,
}

impl OfficeState {
    /// Opens the panel with the draft of this person, or with how they look now.
    pub fn open_look(&mut self, role: Role) {
        if self.assignment_of(role).is_none() {
            return;
        }
        let look = self
            .drafted_look(role)
            .unwrap_or_else(|| self.settings.looks.of(role));
        self.look_draft = Some(LookDraft {
            role,
            look,
            is_of_the_settings: self.panel == Panel::Settings,
        });
        self.show_panel(Panel::Look {
            role,
            tab: LookTab::Body,
        });
    }

    #[must_use]
    pub fn drafted_look(&self, role: Role) -> Option<PersonLook> {
        self.look_draft
            .filter(|draft| draft.role == role)
            .map(|draft| draft.look)
    }

    /// A look with parts that do not go together is not accepted.
    pub fn draft_look(&mut self, look: PersonLook) {
        if let Some(draft) = &mut self.look_draft
            && look.clash(draft.role).is_none()
        {
            draft.look = look;
        }
    }

    pub fn save_look(&mut self) {
        if let Some(draft) = self.look_draft {
            self.settings.looks.choose(draft.role, draft.look);
            self.leave_the_look();
        }
    }

    /// Leaves the draft too.
    pub fn leave_the_look(&mut self) {
        let Some(draft) = self.look_draft.take() else {
            return;
        };
        // The panel may be of a request that came.
        if matches!(self.panel, Panel::Look { .. }) {
            self.set_panel(if draft.is_of_the_settings {
                Panel::Settings
            } else {
                Panel::Person {
                    role: draft.role,
                    tab: PersonTab::Adjustments,
                }
            });
        }
    }

    pub(super) fn renumber_the_look(&mut self, new_number: impl Fn(Role) -> Option<Role>) {
        self.look_draft = self.look_draft.and_then(|draft| {
            Some(LookDraft {
                role: new_number(draft.role)?,
                ..draft
            })
        });
    }
}
