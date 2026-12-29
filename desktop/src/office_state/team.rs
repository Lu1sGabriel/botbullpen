//! What the user chooses: the team, the project and the settings. Only this module changes the
//! [`UserSettings`], and the caller saves them after each change.

use std::path::{Path, PathBuf};

use botbullpen::agents::{AgentKind, AgentMode};
use botbullpen::orchestration::{Role, RoleAssignment, RunSettings};

use super::{Folder, OfficeState, Panel};
use crate::clean_text::{CleanMessage, CleanText};
use crate::office_style::OfficeStyle;
use crate::texts;
use crate::user_settings::{ThemeChoice, UserSettings};

/// The functions that return `bool` tell whether the team changed. During a run it never does.
impl OfficeState {
    #[must_use]
    pub fn settings(&self) -> &UserSettings {
        &self.settings
    }

    /// Every role of the team, in the order of the desks.
    #[must_use]
    pub fn roles(&self) -> Vec<Role> {
        let team = &self.settings.team;
        let implementers = (1..=team.implementers.len()).map(Role::Implementer);
        let reviewers = (1..=team.reviewers.len()).map(Role::Reviewer);
        [Role::Orchestrator]
            .into_iter()
            .chain(implementers)
            .chain(reviewers)
            .collect()
    }

    /// `None` when the team does not have this role.
    #[must_use]
    pub fn assignment_of(&self, role: Role) -> Option<&RoleAssignment> {
        let team = &self.settings.team;
        match role {
            Role::Orchestrator => Some(&team.orchestrator),
            Role::Implementer(number) => team.implementers.get(number.checked_sub(1)?),
            Role::Reviewer(number) => team.reviewers.get(number.checked_sub(1)?),
        }
    }

    /// The single way for a role to change. A model without a name is the default of the agent.
    pub fn change_role(&mut self, role: Role, mut assignment: RoleAssignment) -> bool {
        if self.is_running() {
            return false;
        }
        let Some(current) = self.assignment_mut(role) else {
            return false;
        };
        assignment.model = assignment.model.filter(|model| !model.trim().is_empty());
        let is_another_agent = current.agent != assignment.agent;
        *current = assignment;
        if is_another_agent {
            self.desks.forget_limit_of(role);
        }
        true
    }

    /// The model goes back to the default one, because the name of the other belongs to the agent that left.
    pub fn change_agent(&mut self, role: Role, agent: AgentKind) -> bool {
        self.assignment_of(role)
            .is_some_and(|current| current.agent != agent)
            && self.edit_role(role, |assignment| {
                assignment.agent = agent;
                assignment.model = None;
            })
    }

    pub fn restore_instructions(&mut self, role: Role) -> bool {
        let original = original_instructions(role);
        self.edit_role(role, |assignment| assignment.instructions = original)
    }

    #[must_use]
    pub fn has_original_instructions(&self, role: Role) -> bool {
        self.assignment_of(role)
            .is_some_and(|assignment| assignment.instructions == original_instructions(role))
    }

    fn edit_role(&mut self, role: Role, edit: impl FnOnce(&mut RoleAssignment)) -> bool {
        let Some(mut assignment) = self.assignment_of(role).cloned() else {
            return false;
        };
        edit(&mut assignment);
        self.change_role(role, assignment)
    }

    /// Whether the agent of this role also works on the other side, and so an agent would review the work of the same
    /// one.
    #[must_use]
    pub fn implements_and_reviews(&self, role: Role) -> bool {
        let team = &self.settings.team;
        let other_side = match role {
            Role::Orchestrator => return false,
            Role::Implementer(_) => &team.reviewers,
            Role::Reviewer(_) => &team.implementers,
        };
        self.assignment_of(role)
            .is_some_and(|own| other_side.iter().any(|other| other.agent == own.agent))
    }

    pub fn add_implementer(&mut self) -> bool {
        self.change_team(|team| {
            team.implementers
                .extend(RunSettings::default().implementers);
        })
    }

    pub fn add_reviewer(&mut self) -> bool {
        self.change_team(|team| team.reviewers.extend(RunSettings::default().reviewers))
    }

    /// The last one of each kind stays, and the orchestrator too.
    #[must_use]
    pub fn can_remove(&self, role: Role) -> bool {
        let team = &self.settings.team;
        let is_one_of_many = match role {
            Role::Orchestrator => false,
            Role::Implementer(_) => team.implementers.len() > 1,
            Role::Reviewer(_) => team.reviewers.len() > 1,
        };
        is_one_of_many && !self.is_running() && self.assignment_of(role).is_some()
    }

    /// The roles after it get another number, and their messages go with them.
    pub fn remove_role(&mut self, role: Role) -> bool {
        if !self.can_remove(role) {
            return false;
        }
        let team = &mut self.settings.team;
        match role {
            Role::Orchestrator => return false,
            Role::Implementer(number) => drop(team.implementers.remove(number - 1)),
            Role::Reviewer(number) => drop(team.reviewers.remove(number - 1)),
        }
        self.settings.looks.remove(role);
        self.renumber_the_roles(|old| number_after_removal(old, role));
        true
    }

    /// The settings already have the new team. Who is not in it anymore becomes `None`.
    pub(super) fn renumber_the_roles(&mut self, new_number: impl Fn(Role) -> Option<Role>) {
        self.desks.renumber(&new_number);
        self.renumber_the_looks(&new_number);
        let panel = match self.panel {
            Panel::Person { role, tab } => new_number(role).map(|role| Panel::Person { role, tab }),
            Panel::Look { role, tab } => new_number(role).map(|role| Panel::Look { role, tab }),
            _ => return,
        };
        self.set_panel(panel.unwrap_or(Panel::Closed));
    }

    pub fn change_mode(&mut self, mode: AgentMode) -> bool {
        self.change_team(|team| team.mode = mode)
    }

    /// Whether the implementers use the connectors of the user.
    pub fn change_connectors(&mut self, are_used: bool) -> bool {
        self.change_team(|team| team.implementers_use_mcp_servers = are_used)
    }

    pub fn change_theme(&mut self, theme: ThemeChoice) {
        self.settings.theme = theme;
    }

    pub fn change_reduce_motion(&mut self, is_reduced: bool) {
        self.settings.reduce_motion = is_reduced;
    }

    pub fn change_stop_animations_in_another_program(&mut self, do_stop: bool) {
        self.settings.stop_animations_in_another_program = do_stop;
    }

    pub fn change_show_balloons(&mut self, are_shown: bool) {
        self.settings.show_balloons = are_shown;
    }

    pub fn change_full_screen(&mut self, is_full: bool) {
        self.settings.full_screen = is_full;
    }

    /// Only how it is drawn, so it can change in the middle of a run.
    pub fn change_office_style(&mut self, style: OfficeStyle) {
        self.settings.office_style = style;
    }

    /// The path that the user configured. `None` searches for the program.
    #[must_use]
    pub fn program_path(&self, kind: AgentKind) -> Option<&Path> {
        match kind {
            AgentKind::Claude => self.settings.claude_path.as_deref(),
            AgentKind::Gemini => self.settings.gemini_path.as_deref(),
            AgentKind::Codex => self.settings.codex_path.as_deref(),
        }
    }

    /// The check of the other path does not count anymore, so the caller begins another one. A run that is
    /// going on keeps the program that it started with.
    pub fn change_program_path(&mut self, kind: AgentKind, path: Option<PathBuf>) {
        match kind {
            AgentKind::Claude => self.settings.claude_path = path,
            AgentKind::Gemini => self.settings.gemini_path = path,
            AgentKind::Codex => self.settings.codex_path = path,
        }
        self.checks.forget_agent(kind);
    }

    /// The folder of the project, to open or to compare it.
    #[must_use]
    pub fn project(&self) -> Option<&Path> {
        self.project.as_ref().map(|folder| folder.path.as_path())
    }

    /// The same folder, to draw.
    #[must_use]
    pub fn project_text(&self) -> Option<&CleanText> {
        self.project.as_ref().map(|folder| &folder.shown)
    }

    /// Only the name of the same folder, to draw.
    #[must_use]
    pub fn project_name(&self) -> Option<&CleanText> {
        self.project.as_ref().map(|folder| &folder.name)
    }

    /// The caller already checked the folder. During a run it does nothing.
    ///
    /// Every check is dropped also when it is the same one, because the user may have repaired something. Another
    /// project drops the rejected work of the one before, too.
    pub fn choose_project(&mut self, project: PathBuf) {
        if self.is_running() {
            return;
        }
        self.settings.remember_project(project.clone());
        self.checks.forget_all();
        if self.project() == Some(&project) {
            return;
        }
        self.forget_rejected_work();
        if let Some(ended) = &mut self.ended {
            ended.project_changed_to(&project);
        }
        let is_kept = project.to_str().is_some();
        self.project = Some(Folder::new(project));
        if !is_kept && let Some(shown) = self.project_text().cloned() {
            self.notices
                .add(CleanMessage::quoting(texts::PROJECT_IS_NOT_KEPT, shown));
        }
    }

    /// The user knows that the request, the plan and the diff of this project go to the services of the
    /// agents.
    pub fn accept_notice(&mut self) {
        let Some(project) = self.project().map(Path::to_owned) else {
            return;
        };
        self.settings.remember_informed_project(project.clone());
        // The settings leave out a path that is not Unicode, and it would ask for ever.
        self.informed_now.insert(project);
    }

    pub(super) fn knows_the_notice(&self, project: &Path) -> bool {
        self.informed_now.contains(project)
            || self
                .settings
                .informed_projects
                .iter()
                .any(|informed| informed == project)
    }

    fn change_team(&mut self, change: impl FnOnce(&mut RunSettings)) -> bool {
        let can_change = !self.is_running();
        if can_change {
            change(&mut self.settings.team);
        }
        can_change
    }

    fn assignment_mut(&mut self, role: Role) -> Option<&mut RoleAssignment> {
        let team = &mut self.settings.team;
        match role {
            Role::Orchestrator => Some(&mut team.orchestrator),
            Role::Implementer(number) => team.implementers.get_mut(number.checked_sub(1)?),
            Role::Reviewer(number) => team.reviewers.get_mut(number.checked_sub(1)?),
        }
    }
}

/// The ones that the program brings.
fn original_instructions(role: Role) -> String {
    let RunSettings {
        orchestrator,
        implementers,
        reviewers,
        ..
    } = RunSettings::default();
    let first = |roles: Vec<RoleAssignment>| {
        roles
            .into_iter()
            .next()
            .map_or_default(|role| role.instructions)
    };
    match role {
        Role::Orchestrator => orchestrator.instructions,
        Role::Implementer(_) => first(implementers),
        Role::Reviewer(_) => first(reviewers),
    }
}

/// The role that `role` becomes, or `None` when it is the removed one.
fn number_after_removal(role: Role, removed: Role) -> Option<Role> {
    match (role, removed) {
        _ if role == removed => None,
        (Role::Implementer(number), Role::Implementer(gone)) if number > gone => {
            Some(Role::Implementer(number - 1))
        }
        (Role::Reviewer(number), Role::Reviewer(gone)) if number > gone => {
            Some(Role::Reviewer(number - 1))
        }
        _ => Some(role),
    }
}
