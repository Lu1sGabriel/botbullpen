# BotBullpen Core Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A headless Rust library that runs the orchestrate, implement, review sequence with Claude Code and Antigravity, plus a console example to try it with real agents.

**Architecture:** `src/lib.rs` holds two modules: `agents` (one adapter per protocol, all emitting the same `AgentEvent`) and `orchestration` (the fixed sequence, the diff, the verdict, the run record). Threads and bounded `std::sync::mpsc` channels, no async runtime.

**Tech Stack:** Rust 1.101.0, edition 2024, `serde`, `serde_json`, `thiserror`, `getrandom`, system `git`.

**Spec:** `docs/superpowers/specs/2026-12-24-botbullpen-design.md`

**Later plans (not here):** 2 panels and buttons, 3 office and characters, 4 Codex, 5 parallel implementers.

## Global Constraints

- `rust-toolchain.toml`: `channel = "1.101.0"`, `components = ["rustfmt", "clippy"]`. `Cargo.toml`: edition 2024, `rust-version = "1.101.0"`, lints exactly as in `~/.claude/rules/rust.md`. `Cargo.lock` is versioned.
- No `unsafe`, no `unwrap`/`expect`/`panic` outside tests, no discarded `Result` without a comment.
- Dependencies are only the four above. Anything else needs the user's approval.
- Code and comments in English; user-facing text in pt-BR, only in the console example (the library returns error variants).
- Each module folder has a `CLAUDE.md`.
- Never pass an option that skips all permission checks. Automatic mode is the default.
- A permission request that reaches the program is allowed only by an explicit user decision; errors, timeouts and cancellation deny.
- Orchestrator and reviewers are always read-only.
- Secret files: `.env`, `.env.*`, `*.pem`, `*.key`, `*.p12`, `*.pfx`, `id_rsa*`, `id_ed25519*`, `*credentials*.json`.
- No verdict means "review did not happen", never approved.
- Commits: one per task, Conventional Commits, message in pt-BR, no AI signature.
- Before finishing each task: `cargo fmt --all -- --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`.

## Review Focus

- Project already has uncommitted work: only what the agents changed reaches the diff (Task 3).
- An agent process dies in the middle of a turn: the run ends with an error, never hangs, never approves (Tasks 4, 7).
- Folder and file names with spaces and accents (Task 3).
- Reviewer writes both words, or wraps the verdict in markdown (Task 2).
- "Stop all" while a permission is pending: it is denied and the whole process tree ends (Tasks 4, 5).

## Reference

`agent-orchestration-prototype/` is a tested Node spike of both protocols. It is read-only reference and stays out of Git.

---

### Task 1: Project skeleton and shared types

**Files:**
- Create: `Cargo.toml`, `rust-toolchain.toml`, `clippy.toml`, `deny.toml`, `.gitignore` (`/target`, `/agent-orchestration-prototype`), `src/lib.rs`, `src/agents/{mod.rs,types.rs,CLAUDE.md}`, `src/orchestration/{mod.rs,settings.rs,CLAUDE.md}`, `docs/adr/0001-interface-com-bevy.md`, `docs/adr/0002-dependencias.md`

**Interfaces — Produces:**
```rust
pub enum AgentKind { Claude, Gemini }
pub enum AgentMode { Automatic, Manual }          // Default: Automatic
pub enum AgentAccess { ReadOnly, CanEdit }
pub enum Decision { Allow, Deny }
pub enum AgentError { ProgramNotFound, Spawn(std::io::Error), ExitedEarly, Cancelled, LineTooLong,
    Protocol(String), Agent(String) }   // thiserror
pub struct PermissionRequest { pub tool: String, pub details: String, pub reply: SyncSender<Decision> }
pub enum AgentEvent {
    Started { model: Option<String> }, ManualModeFallback, Text(String),
    ToolUse { name: String, summary: String }, Blocked { tool: String, reason: String },
    Permission(PermissionRequest), Quota(Vec<QuotaWindow>), Finished, Failed(String),
}
pub enum WindowKind { FiveHour, Weekly }
pub struct QuotaWindow { pub kind: WindowKind, pub used_percent: u8, pub resets_at: Option<String> }
pub struct RoleAssignment { pub agent: AgentKind, pub model: Option<String>, pub instructions: String }
pub struct RunSettings { pub orchestrator: RoleAssignment, pub implementers: Vec<RoleAssignment>,
    pub reviewers: Vec<RoleAssignment>, pub mode: AgentMode }
impl RunSettings { pub fn validate(&self) -> Result<(), SettingsError>; }   // Default: Claude, [Claude], [Gemini]
```

- [ ] Write the failing tests in `settings.rs`: `default_uses_claude_to_build_and_gemini_to_review`, `default_mode_is_automatic`, `rejects_empty_implementers` (`SettingsError::NoImplementer`), `rejects_empty_reviewers` (`SettingsError::NoReviewer`), `survives_json_round_trip`.
- [ ] Run `cargo test`. Expected: compile failure.
- [ ] Create the files and types. The default reviewer instruction ends with: `Termine a resposta com uma linha contendo apenas APROVADO ou REPROVADO.`
- [ ] Run `cargo test` and `cargo deny check`. Expected: PASS, no advisory and no license rejected. Record each dependency, its reason and the check result in ADR 0002.
- [ ] Commit `chore: cria a base do projeto`.

### Task 2: Verdict and secret files (pure rules)

**Files:** Create `src/orchestration/{verdict.rs,secret_files.rs}`

**Interfaces — Produces:**
```rust
pub enum Verdict { Approved, Rejected, Missing }
pub fn parse_verdict(review: &str) -> Verdict;
pub fn combine_verdicts(verdicts: &[Verdict]) -> Verdict;
pub const SECRET_FILE_PATTERNS: &[&str];   // the Global Constraints list
pub fn git_exclude_pathspecs() -> Vec<String>;   // ":(exclude,glob)**/<pattern>"
```

- [ ] Failing tests: only the last non-empty line counts, after trimming spaces and `*`:
  `"ok\nAPROVADO"` → Approved; `"**REPROVADO**"` → Rejected; `"APROVADO se corrigir\n"` → Missing; `"REPROVADO antes\nAPROVADO"` → Approved; `""` → Missing.
  Combining: any `Rejected` → Rejected; else any `Missing` or empty slice → Missing; else Approved.
  `git_exclude_pathspecs` contains `:(exclude,glob)**/.env` and `:(exclude,glob)**/*.pem`.
- [ ] Run, see them fail, implement, run, see them pass.
- [ ] Commit `feat: interpreta o veredito e lista arquivos de segredo`.

### Task 3: Diff of what the agents changed

**Files:** Create `src/orchestration/workspace_snapshot.rs`; test `tests/workspace_snapshot.rs`, `tests/common/mod.rs` (temporary Git repository helper)

**Interfaces:**
- Consumes: `git_exclude_pathspecs()`
- Produces:
```rust
pub struct Snapshot { tree_id: String }
pub fn take_snapshot(project: &Path) -> Result<Snapshot, SnapshotError>;   // NotAGitRepository, GitFailed
pub fn diff_between(project: &Path, before: &Snapshot, after: &Snapshot) -> Result<String, SnapshotError>;
```

Approach: temporary index through `GIT_INDEX_FILE`, `git add -A` with the excludes, `git write-tree`, then `git diff-tree -p -r`. The user's index, branch and commits are never touched. Arguments go through `Command::args`, never a shell string.

- [ ] Failing tests: `ignores_changes_made_before_the_first_snapshot`, `includes_new_files`, `never_includes_secret_files` (create `.env` and `certs/a.pem` with marker `TOP-SECRET`; diff does not contain it), `works_in_a_repository_without_commits`, `handles_spaces_and_accents` (`pasta com espaço/ação.txt`), `leaves_the_user_index_untouched`, `fails_outside_a_repository` (`NotAGitRepository`).
- [ ] Run, fail, implement, pass.
- [ ] Commit `feat: calcula o diff feito pelos agentes`.

### Task 4: Agent process (JSON lines, stop all)

**Files:** Create `src/agents/{process.rs,cancel.rs,locate.rs}`; test `tests/agent_process.rs`, `src/bin/fake_agent.rs` (test helper that echoes, hangs or exits according to its argument)

**Interfaces — Produces:**
```rust
pub struct CancelToken;            // Clone; fn cancel(&self); fn is_cancelled(&self) -> bool
pub struct JsonLinesProcess;
impl JsonLinesProcess {
    pub fn start(program: &Path, args: &[String], cwd: &Path, cancel: &CancelToken) -> Result<Self, AgentError>;
    pub fn send(&mut self, message: &serde_json::Value) -> Result<(), AgentError>;
    pub fn receive(&mut self) -> Result<serde_json::Value, AgentError>;   // ExitedEarly, Cancelled, LineTooLong
}
pub fn child_environment(vars: impl Iterator<Item = (String, String)>) -> Vec<(String, String)>;  // drops CLAUDE*, ANTHROPIC*, AI_AGENT*
pub fn locate_program(kind: AgentKind, configured: Option<&Path>) -> Option<PathBuf>;
```

`locate_program` order: configured path, `PATH`, then `~/.local/bin/claude.exe` or `%LOCALAPPDATA%\agy\bin\agy.exe`. On cancel, Windows uses `taskkill /T /F /PID`; other systems use `Child::kill`. `Drop` also ends the process. Lines are limited to 16 MiB; non-JSON lines are skipped.

- [ ] Failing tests: `echoes_a_message`, `skips_non_json_lines`, `reports_early_exit`, `cancel_ends_a_hanging_agent_within_5_seconds`, `removes_inherited_agent_variables`.
- [ ] Run, fail, implement, pass.
- [ ] Commit `feat: controla o processo dos agentes`.

### Task 5: Claude adapter

**Files:** Create `src/agents/adapter.rs`, `src/agents/claude/{mod.rs,protocol.rs,hook_server.rs,session.rs}`; fixtures `tests/fixtures/claude/*.jsonl`

**Interfaces:**
- Consumes: Task 1 types, `JsonLinesProcess`, `CancelToken`
- Produces:
```rust
pub struct AgentTask { pub prompt: String, pub cwd: PathBuf, pub model: Option<String>,
    pub access: AgentAccess, pub mode: AgentMode }
pub trait Agent: Send + Sync {
    fn run(&self, task: &AgentTask, events: &SyncSender<AgentEvent>, cancel: &CancelToken) -> Result<String, AgentError>;
}
pub struct ClaudeAgent { program: PathBuf }
pub fn claude_arguments(task: &AgentTask, hook_settings: &str) -> Vec<String>;
pub fn parse_claude_message(value: &serde_json::Value) -> Vec<ClaudeSignal>;
```

Arguments: `-p --input-format stream-json --output-format stream-json --verbose --settings <hook>`, `--model` when set. `CanEdit`: `--tools Read,Write,Edit,Bash,Glob,Grep` and `--permission-mode auto` or `default`. `ReadOnly`: `--tools Read,Glob,Grep`, `--permission-mode default`. User settings are loaded. Hook: `PermissionRequest`, type `http`, `timeout: 600`, `onFailure: "block"`, `127.0.0.1`, random port, 32-byte random path from `getrandom`; body limit 1 MiB. If `system/init` reports a mode other than the requested `auto`, emit `ManualModeFallback`; any other mismatch is an error.

- [ ] Capture fixtures by running the prototype commands (init, assistant with `text` and `tool_use`, `system/permission_denied`, `rate_limit_event`, `result` success and error). Uses a little quota; remove paths and account data.
- [ ] Failing tests: `read_only_task_has_no_write_or_bash_tools`, `automatic_edit_task_uses_auto_mode`, `never_skips_permissions` (no argument contains `dangerously`), `parses_each_fixture`, `hook_allows_only_on_allow_decision`, `hook_denies_when_receiver_is_gone`, `hook_denies_when_cancelled`, `hook_rejects_unknown_path` (404).
- [ ] Run, fail, implement, pass.
- [ ] Commit `feat: conecta o Claude`.

### Task 6: Gemini adapter

**Files:** Create `src/agents/gemini/{mod.rs,protocol.rs,session.rs}`; fixtures `tests/fixtures/gemini/*.jsonl`

**Interfaces:**
- Consumes: `Agent`, `AgentTask`, `JsonLinesProcess`
- Produces:
```rust
pub struct GeminiAgent { program: PathBuf }
pub fn gemini_mode_id(task: &AgentTask) -> &'static str;   // ReadOnly "plan"; Automatic "auto"; Manual "default"
pub fn permission_result(decision: Decision, options: &serde_json::Value) -> serde_json::Value;
```

Flow (see `agy-session.mjs`): `agy acp` → `initialize` (protocol 1, no fs, no terminal) → `session/new` → `session/set_mode` → `session/prompt`; unknown requests get `-32601`. The whole `toolCall` goes in `details`. In `ReadOnly`, permission requests are denied without asking. If mode `auto` is refused, use `default` and emit `ManualModeFallback`. Model selection: check the ACP session options in the fixture; if absent, report the model as not configurable.

- [ ] Capture fixtures from a real `agy acp` run.
- [ ] Failing tests: `read_only_uses_plan_mode`, `allow_picks_allow_once`, `deny_picks_reject_once`, `never_picks_allow_always`, `missing_option_cancels`, `parses_message_chunks_and_tool_calls`, `denies_pending_permission_when_cancelled`.
- [ ] Run, fail, implement, pass.
- [ ] Commit `feat: conecta o Gemini`.

### Task 7: The sequence and the run record

**Files:** Create `src/orchestration/{sequence.rs,run_record.rs}`; test `tests/sequence.rs` with a scripted fake `Agent`

**Interfaces:**
- Consumes: everything above
- Produces:
```rust
pub enum Role { Orchestrator, Implementer(usize), Reviewer(usize) }
pub enum RunEvent { Agent { role: Role, event: AgentEvent }, Finished(RunOutcome) }
pub enum RunOutcome { Approved, Rejected, ReviewDidNotHappen(ReviewFailure), NothingChanged, Stopped, Failed(String) }
pub fn run_sequence(request: &str, project: &Path, settings: &RunSettings,
    agents: &dyn Fn(AgentKind) -> Arc<dyn Agent>, events: &SyncSender<RunEvent>, cancel: &CancelToken) -> RunOutcome;
```

Order: orchestrator (read-only) → snapshot → implementers one at a time → snapshot → reviewers in parallel (`std::thread::scope`, read-only) → combine. A third snapshot after the review must equal the second, otherwise `ReviewDidNotHappen(ReviewerChangedFiles)`. Record in `.botbullpen/runs/<unix-seconds>/`: `request.txt`, `plan.md`, `changes.diff`, `review-<n>.md`, `verdict.txt`; `.botbullpen/.gitignore` contains `*`.

- [ ] Failing tests: `runs_roles_in_order`, `runs_implementers_one_at_a_time`, `approves_only_when_all_reviewers_approve`, `missing_verdict_means_review_did_not_happen`, `failed_reviewer_means_review_did_not_happen`, `failed_implementer_stops_before_review`, `empty_diff_skips_review`, `reviewer_that_edits_invalidates_review`, `cancel_returns_stopped`, `writes_the_run_record`.
- [ ] Run, fail, implement, pass.
- [ ] Commit `feat: executa a sequência de orquestração`.

### Task 8: Limits

**Files:** Create `src/agents/{claude/limits.rs,gemini/limits.rs}`; fixtures `tests/fixtures/{claude,gemini}/usage.*`

**Interfaces — Produces:**
```rust
pub fn parse_gemini_usage(output: &str) -> Vec<QuotaWindow>;
pub fn parse_claude_usage(message: &serde_json::Value) -> Vec<QuotaWindow>;
```

Gemini (`agy usage`, observed): tab-separated `group`, `<Weekly|Five Hour> Limit Remaining`, `NN%`, ISO date. Keep group `Gemini Models`; `used_percent = 100 - remaining`; a 1970 date → `resets_at: None`. Claude: send `/usage` and read `usage_report.rate_limits.limits[]` (`kind` `session` or `weekly_all`, `percent`, `resets_at`); capture the real message first. If the CLI does not provide it, return an empty list and record that in `src/agents/CLAUDE.md`.

- [ ] Failing tests: `parses_remaining_as_used` (73% → 27, Weekly), `epoch_means_no_reset_date`, `ignores_other_model_groups`, `unknown_format_returns_empty`, `parses_claude_usage_fixture`.
- [ ] Run, fail, implement, pass. Adapters emit `AgentEvent::Quota`.
- [ ] Commit `feat: mostra os limites de cada agente`.

### Task 9: Console try-out with real agents

**Files:** Create `examples/run_in_console.rs`, `README.md` (pt-BR)

`cargo run --example run_in_console -- <project folder> "<pedido>" [--manual]`: prints events in pt-BR, asks `Permitir? (s/n)` (only `s` allows), Ctrl+C stops the agents, ends with the outcome and the record folder.

- [ ] Implement it using only the public API of the library.
- [ ] Run it on a temporary Git repository with a small request, denying once and allowing once (the user decides each). Expected: verdict printed and record folder written.
- [ ] Commit `docs: adiciona o exemplo de console e o README`.
