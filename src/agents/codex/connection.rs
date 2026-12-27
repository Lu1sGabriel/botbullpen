//! A running `codex app-server` and what has to be true before anybody uses it.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::protocol::{
    MESSAGE_STARTS, MINIMUM_VERSION, arguments, connector_names, decision_response,
    feature_list_params, feature_not_off, features_off, initialize_params, parse_result,
    refusal_response, request, setting_not_off, version_of,
};
use super::trace::CodexTrace;
use crate::agents::version::is_older_than;
use crate::agents::{AgentAccess, AgentError, CancelToken, Decision, JsonLinesProcess};

/// How long Codex may take to stop the turn and exit. Its documentation says only that it may wait for work
/// that did not end.
const EXIT_GRACE: Duration = Duration::from_secs(5);

/// How long a wait without a limit takes before it starts again. Any value works.
const ONE_WAIT: Duration = Duration::from_secs(60);

pub(super) struct Connection {
    process: JsonLinesProcess,
    trace: CodexTrace,
    last_request_id: u64,
    /// When the answers that are expected now must be here. `None` is no limit, as during the turn.
    deadline: Option<Instant>,
}

/// What the user has in his Codex, as far as a task needs it.
pub(super) struct UserSettings {
    /// Where they are.
    pub(super) folder: PathBuf,
    /// The names of the connectors.
    pub(super) connectors: Vec<String>,
}

impl Connection {
    /// Starts Codex in `folder` and gives also the settings of the user.
    ///
    /// # Errors
    ///
    /// - [`AgentError::UnsupportedVersion`] for an older version, and for one that nobody can compare.
    /// - [`AgentError::LoginRequired`] without an account.
    /// - [`AgentError::SandboxNotReady`] on Windows, when Codex would run the commands without protection or
    ///   refuse all of them.
    /// - [`AgentError::OptionNotOff`] when Codex does not confirm that something is off.
    /// - [`AgentError::NotReadyInTime`] when it takes longer than `limit`.
    pub(super) fn open(
        program: &Path,
        folder: &Path,
        access: AgentAccess,
        loads_connectors: bool,
        limit: Duration,
        trace: &CodexTrace,
        cancel: &CancelToken,
    ) -> Result<(Self, UserSettings), AgentError> {
        let features_off = features_off(access, loads_connectors);
        let process = JsonLinesProcess::start_with_grace(
            program,
            &arguments(access, &features_off),
            folder,
            MESSAGE_STARTS,
            cancel,
            EXIT_GRACE,
        )?;
        let mut connection = Self {
            process,
            trace: trace.clone(),
            last_request_id: 0,
            deadline: Instant::now().checked_add(limit),
        };
        let folder = connection.prepare()?;
        let connectors = connection.check_options(access, &features_off)?;
        Ok((connection, UserSettings { folder, connectors }))
    }

    /// Gives the folder of the settings.
    fn prepare(&mut self) -> Result<PathBuf, AgentError> {
        let codex = self.ask("initialize", &initialize_params())?;
        let version = version_of(&codex);
        if version.and_then(|version| is_older_than(version, MINIMUM_VERSION)) != Some(false) {
            return Err(AgentError::UnsupportedVersion {
                found: version.map(str::to_owned),
                minimum: MINIMUM_VERSION,
            });
        }
        let settings_folder = codex["codexHome"].as_str().map(PathBuf::from);
        let settings_folder = settings_folder
            .filter(|folder| folder.is_absolute())
            .ok_or_else(|| self.broken("codex did not tell where its settings are"))?;
        self.send(&json!({ "method": "initialized" }))?;

        let account = self.ask("account/read", &json!({ "refreshToken": false }))?;
        match (&account["account"], account["requiresOpenaiAuth"].as_bool()) {
            (Value::Null, Some(false)) | (Value::Object(_), _) => {}
            (Value::Null, Some(true)) => return Err(AgentError::LoginRequired),
            _ => return Err(self.broken("codex did not tell whether there is a sign-in")),
        }
        if cfg!(windows) {
            let sandbox = self.ask("windowsSandbox/readiness", &Value::Null)?;
            match sandbox["status"].as_str() {
                Some("ready") => {}
                Some("notConfigured" | "updateRequired") => {
                    return Err(AgentError::SandboxNotReady);
                }
                _ => return Err(self.broken("codex did not tell whether there is a sandbox")),
            }
        }
        Ok(settings_folder)
    }

    /// Asks Codex whether what the command line turns off is off, and gives the names of the connectors.
    fn check_options(
        &mut self,
        access: AgentAccess,
        features_off: &[&'static str],
    ) -> Result<Vec<String>, AgentError> {
        let names = feature_list_params(features_off);
        let features = self.ask_about_options("experimentalFeature/list", &names)?;
        // Without an answer, nothing is known to be off.
        if let Some(option) = feature_not_off(features_off, &features.unwrap_or_default()) {
            return Err(self.option_not_off(option));
        }
        let only_the_result = json!({ "includeLayers": false });
        let settings = self.ask_about_options("config/read", &only_the_result)?;
        let settings = settings.unwrap_or_default();
        match setting_not_off(access, &settings) {
            Some(option) => Err(self.option_not_off(option)),
            None => Ok(connector_names(&settings)),
        }
    }

    /// `None` when Codex answers with an error, as a version without this question does.
    fn ask_about_options(
        &mut self,
        method: &str,
        params: &Value,
    ) -> Result<Option<Value>, AgentError> {
        match self.ask(method, params) {
            Err(AgentError::Agent(_)) => Ok(None),
            answer => answer.map(Some),
        }
    }

    fn option_not_off(&self, option: &'static str) -> AgentError {
        self.trace.refused(option);
        AgentError::OptionNotOff(option)
    }

    pub(super) fn subagent_started(&self) -> AgentError {
        self.trace.refused("a subagent started");
        AgentError::SubagentStarted
    }

    /// Changes when the next answers must be here.
    pub(super) fn set_limit(&mut self, limit: Option<Duration>) {
        self.deadline = limit.and_then(|limit| Instant::now().checked_add(limit));
    }

    /// Sends a request and waits for its answer. Everything else that comes is of nobody: it is for the time
    /// without a conversation.
    pub(super) fn ask(&mut self, method: &str, params: &Value) -> Result<Value, AgentError> {
        let id = self.send_request(method, params)?;
        loop {
            let Some(message) = self.receive(ONE_WAIT)? else {
                continue;
            };
            match (message["method"].is_string(), message.get("id")) {
                (true, Some(asked)) => self.refuse(asked)?,
                (false, Some(answered)) if *answered == id => return parse_result(&message),
                _ => {}
            }
        }
    }

    pub(super) fn send_request(&mut self, method: &str, params: &Value) -> Result<u64, AgentError> {
        let id = self.next_request_id();
        self.send(&request(id, method, params))?;
        Ok(id)
    }

    pub(super) fn decide(&mut self, id: &Value, decision: Decision) -> Result<(), AgentError> {
        self.send(&decision_response(id, decision))
    }

    /// Answers a request that this program does not serve. For Codex it is a denial.
    pub(super) fn refuse(&mut self, id: &Value) -> Result<(), AgentError> {
        self.send(&refusal_response(id))
    }

    /// `None` when nothing comes within `wait`.
    pub(super) fn receive(&mut self, wait: Duration) -> Result<Option<Value>, AgentError> {
        let wait = match self.deadline {
            None => wait,
            Some(deadline) => {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    self.trace.refused("no answer in time");
                    return Err(AgentError::NotReadyInTime);
                }
                wait.min(remaining)
            }
        };
        let message = self.process.receive_within(wait)?;
        if let Some(message) = &message {
            self.trace.received(message);
        }
        Ok(message)
    }

    /// The error for something that the protocol does not promise. The reason is only of this program, so it
    /// also goes in the trace.
    pub(super) fn broken(&self, reason: &'static str) -> AgentError {
        self.trace.refused(reason);
        AgentError::Protocol(reason.to_owned())
    }

    /// Denies what still waits, sends the last request and lets Codex exit by itself: it stops when its input
    /// closes.
    pub(super) fn close(mut self, waiting: &[Value], method: &str, params: &Value) {
        let mut goodbye: Vec<Value> = waiting
            .iter()
            .map(|id| decision_response(id, Decision::Deny))
            .collect();
        let last_id = self.next_request_id();
        goodbye.push(request(last_id, method, params));
        for message in &goodbye {
            self.trace.sent(message);
        }
        self.process.end_gracefully(
            &goodbye,
            |message| message["id"] == last_id && message.get("method").is_none(),
            Duration::ZERO,
        );
    }

    fn next_request_id(&mut self) -> u64 {
        self.last_request_id += 1;
        self.last_request_id
    }

    fn send(&mut self, message: &Value) -> Result<(), AgentError> {
        self.trace.sent(message);
        self.process.send(message)
    }
}
