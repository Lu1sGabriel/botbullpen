//! Who does what in a run.

use serde::{Deserialize, Serialize};

use crate::agents::{AgentKind, AgentMode};

const ORCHESTRATOR_INSTRUCTIONS: &str = "Você é o orquestrador. Sem alterar nenhum arquivo, \
    transforme o pedido do usuário em um plano de trabalho curto e claro para quem vai implementar.";

const IMPLEMENTER_INSTRUCTIONS: &str = "Você é o implementador. Execute o plano no projeto, \
    altere somente o que o pedido exige e, ao terminar, resuma o que fez.";

const REVIEWER_INSTRUCTIONS: &str = "Você é o revisor. Sem alterar nenhum arquivo, confira se o \
    diff atende ao pedido e aponte os problemas.";

/// The agent chosen for one role and what it is told to do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleAssignment {
    pub agent: AgentKind,
    /// `None` uses the model already configured in the agent.
    pub model: Option<String>,
    pub instructions: String,
}

impl RoleAssignment {
    fn new(agent: AgentKind, instructions: &str) -> Self {
        Self {
            agent,
            model: None,
            instructions: instructions.to_owned(),
        }
    }
}

/// The choices the user makes before starting a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunSettings {
    pub orchestrator: RoleAssignment,
    pub implementers: Vec<RoleAssignment>,
    pub reviewers: Vec<RoleAssignment>,
    /// Applies to the implementers only; orchestrator and reviewers are always read-only.
    pub mode: AgentMode,
    /// Whether the implementers load the MCP servers (connectors) that the user configured in the
    /// agent. Off by default: they make each run spend far more quota, and in automatic mode the
    /// agent could reach external services. Orchestrator and reviewers never load them.
    pub implementers_use_mcp_servers: bool,
}

impl Default for RunSettings {
    fn default() -> Self {
        Self {
            orchestrator: RoleAssignment::new(AgentKind::Claude, ORCHESTRATOR_INSTRUCTIONS),
            implementers: vec![RoleAssignment::new(
                AgentKind::Claude,
                IMPLEMENTER_INSTRUCTIONS,
            )],
            reviewers: vec![RoleAssignment::new(
                AgentKind::Gemini,
                REVIEWER_INSTRUCTIONS,
            )],
            mode: AgentMode::default(),
            implementers_use_mcp_servers: false,
        }
    }
}

impl RunSettings {
    /// Checks that the sequence can run with these settings.
    ///
    /// # Errors
    ///
    /// Returns [`SettingsError`] when there is no implementer or no reviewer, or when the name of a
    /// model would not reach the agent as a name.
    pub fn validate(&self) -> Result<(), SettingsError> {
        if self.implementers.is_empty() {
            return Err(SettingsError::NoImplementer);
        }
        if self.reviewers.is_empty() {
            return Err(SettingsError::NoReviewer);
        }
        let roles = [&self.orchestrator]
            .into_iter()
            .chain(&self.implementers)
            .chain(&self.reviewers);
        for model in roles.filter_map(|role| role.model.as_ref()) {
            // The agents get it in their command line, where a dash starts an option.
            if model.trim().is_empty() || model.trim_start().starts_with('-') {
                return Err(SettingsError::InvalidModel(model.clone()));
            }
        }
        Ok(())
    }
}

/// Why a run cannot start.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SettingsError {
    #[error("at least one implementer is required")]
    NoImplementer,
    #[error("at least one reviewer is required")]
    NoReviewer,
    #[error("not the name of a model: {0:?}")]
    InvalidModel(String),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::{AgentKind, AgentMode};

    #[test]
    fn default_uses_claude_to_build_and_gemini_to_review() {
        let settings = RunSettings::default();

        assert_eq!(settings.orchestrator.agent, AgentKind::Claude);
        assert_eq!(agents_of(&settings.implementers), [AgentKind::Claude]);
        assert_eq!(agents_of(&settings.reviewers), [AgentKind::Gemini]);
        assert_eq!(settings.validate(), Ok(()));
    }

    #[test]
    fn default_mode_is_automatic() {
        assert_eq!(RunSettings::default().mode, AgentMode::Automatic);
        assert_eq!(AgentMode::default(), AgentMode::Automatic);
    }

    #[test]
    fn default_keeps_mcp_servers_off() {
        assert!(!RunSettings::default().implementers_use_mcp_servers);
    }

    #[test]
    fn rejects_empty_implementers() {
        let settings = RunSettings {
            implementers: Vec::new(),
            ..RunSettings::default()
        };

        assert_eq!(settings.validate(), Err(SettingsError::NoImplementer));
    }

    #[test]
    fn rejects_empty_reviewers() {
        let settings = RunSettings {
            reviewers: Vec::new(),
            ..RunSettings::default()
        };

        assert_eq!(settings.validate(), Err(SettingsError::NoReviewer));
    }

    #[test]
    fn rejects_a_model_that_is_not_a_name() {
        for model in ["", "  ", "--dangerously-skip-permissions", " -p"] {
            let invalid = RoleAssignment {
                model: Some(model.to_owned()),
                ..RoleAssignment::new(AgentKind::Claude, "Instruções.")
            };
            let settings = RunSettings::default;
            for settings in [
                RunSettings {
                    orchestrator: invalid.clone(),
                    ..settings()
                },
                RunSettings {
                    implementers: vec![invalid.clone()],
                    ..settings()
                },
                RunSettings {
                    reviewers: vec![invalid.clone()],
                    ..settings()
                },
            ] {
                assert_eq!(
                    settings.validate(),
                    Err(SettingsError::InvalidModel(model.to_owned()))
                );
            }
        }
    }

    #[test]
    fn survives_json_round_trip() {
        let mut settings = RunSettings {
            mode: AgentMode::Manual,
            implementers_use_mcp_servers: true,
            ..RunSettings::default()
        };
        settings.orchestrator.model = Some("opus".to_owned());

        let json = serde_json::to_string(&settings).unwrap();
        let restored: RunSettings = serde_json::from_str(&json).unwrap();

        assert_eq!(restored, settings);
    }

    fn agents_of(roles: &[RoleAssignment]) -> Vec<AgentKind> {
        roles.iter().map(|role| role.agent).collect()
    }
}
