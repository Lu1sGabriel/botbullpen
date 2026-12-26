# BotBullpen Interface Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A desktop window that runs the orchestrate, implement, review sequence with the mouse: team, request, live messages, permission buttons, result with evidence, correction, initial check and "Parar tudo".

**Architecture:** A new workspace member, `desktop/`, holds the window. Its rules live in modules without Bevy or egui (`permission_queue`, `office_state`, `user_settings`), a bridge runs `run_sequence` in its own thread and wakes the window, and Bevy plus `bevy_egui` only draw the state. The core gains what the screen lacks: a report with the evidence, correction runs, expired permission requests, program checks and shared pt-BR texts.

**Tech Stack:** Rust 1.101.0, edition 2024, `bevy` 0.20.1, `bevy_egui` 0.43.2, `rfd` 0.18.0, `jiff` 1.1.1 (all four only after Task 2 is approved), and the five libraries that the core already has.

**Spec:** `docs/superpowers/specs/2026-12-25-botbullpen-interface-design.md` (it completes `2026-12-24-botbullpen-design.md`)

**Later plans (not here):** 3 office and characters, 4 Codex, 5 parallel implementers.

## Global Constraints

- The rules of `~/.claude/rules/rust.md` and of the project `CLAUDE.md` apply. No `unsafe`, no `unwrap`/`expect`/`panic` outside tests, no discarded `Result` without a comment.
- New dependencies are only the four above, with the features approved in Task 2. Anything else needs the user's approval.
- The core (`src/`) never depends on Bevy, egui, `rfd` or `jiff`.
- Code and comments in English; screen texts in pt-BR. Every folder with a module has a `CLAUDE.md`.
- The thread of the window never blocks: no `recv`, `join`, file dialog, process or git call in a system.
- A permission request is allowed only by a mouse click of the user on that same request. The keyboard never allows. Errors, expiry, stop and closing deny.
- "Permitir" is enabled only when the end of the text has been on screen and the request has been visible for 500 ms.
- "Aprovado" is never drawn without the `not_shown` and `git_changes` lists beside it, always open.
- Text of an agent is drawn only as text, visually apart from the text of the program: no link, image or command.
- No request, agent text, file content or account data in the log or in the settings file.
- Agents that work on this plan never allow a request of a real agent, never sign out of an account, and never read secret files or the settings of `claude` and `agy`.
- Minimum window 1024 x 640. Contrast WCAG AA. State never told by color alone. Transitions from 200 to 400 ms, none with "menos movimento".
- Before finishing each task: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`, `cargo deny --workspace check`. Until Task 8 there is no workspace yet: drop `--workspace`. After it, `cargo deny` needs `--workspace` before `check`, or it leaves the desktop package out in silence.
- Commits: one per task on the branch `interface`, Conventional Commits, message in pt-BR, no AI signature, no push.
- The docs of the exact version come first: docs.rs of each crate and the examples of the `v0.20.1` tag of Bevy and of the `v0.43.2` tag of `bevy_egui`. An API named here that turns out different is reported, not worked around in silence.

## Where the plan departs from the spec

Shown to the user together with the plan. Here the plan wins.

- The translations of what the core tells live in `src/presentation/`, and not in the module of texts of the window: the console example needs the same ones, and two copies would drift apart.
- "Negar" ignores a click in the first 500 ms after another answer. The spec says that it is always enabled, but a double click would deny the next request unread, and Gemini usually stops at a denial.
- "Mandar corrigir" also appears after a correction that ended without a verdict. The spec offers it only after a rejection, and then the rejected work could leave the review.
- The time of a build with the new libraries is measured after their approval, because a build runs their code.

## Review Focus

- A permission request or a diff of about 1 MB, or with one huge line: the window stays usable and "Permitir" still waits for the end of the text (Tasks 9, 13).
- "Começar" clicked twice, or clicked while a run is stopping: exactly one run (Task 10).
- A recent project that was deleted, renamed or is on a disconnected drive: a message, and the program goes on (Task 15).
- Agent text with characters that the font of the window lacks: they appear as codes, never as empty squares (Task 12).
- A renewal time that is missing or malformed: "não informado", never a wrong date (Task 12).

---

### Task 1: Commit the hardening work

**Needs the user's authorization. Nothing else starts before it.**

The working tree has the hardening round without a commit. Its 79 tested commits are in `.superpowers/sdd/2026-12-24-botbullpen-core/hardening/saved/hardening-final.bundle` (`refs/heads/hardening`, tip `c61aaaa`). About ten commits are made from contiguous ranges of them, so each one is a state that was already tested.

- [ ] Check that the tree of the working copy equals the tree of `c61aaaa`, leaving out `docs/superpowers/` (written later). If anything else differs, stop and tell the user.
- [ ] Fetch the bundle into `refs/hardening/tip`, choose about ten boundaries where the subject changes, and show the list (boundary, message in pt-BR) in the report.
- [ ] Create the branch `interface` from `main`. For each boundary, `git commit-tree <boundary>^{tree} -p <previous>` with its message, then move `interface` to the last one. The author is the user.
- [ ] Verify: `git diff c61aaaa interface` is empty; `cargo test --locked` passes on `interface`.
- [ ] Commit the design and this plan apart: `docs: adiciona o desenho e o plano da interface`. `main` stays where it is until the user decides.

### Task 2: Check the libraries, then stop for approval

**Files:** Create `docs/adr/0003-dependencias-da-interface.md`

- [ ] In a temporary folder outside of the project, resolve a crate with the four libraries and the smallest features that work:
  - `bevy`: `default-features = false`. Start from `2d` and try to leave out what a desktop app without sound, gamepad and web does not need (`bevy_gilrs`, `webgl2`, `sysinfo_plugin`, `scene`).
  - `bevy_egui`: `render`, `default_fonts`, `manage_clipboard`, and `accesskit` for screen readers. Not `open_url`: texts of agents must not open links.
  - `rfd`: only what Windows needs, plus the smallest option for Linux.
  - `jiff`: only what reading the time zone of the system needs.
- [ ] For each of the four, record: license, maintainer, last release, open issues, MSRV, `unsafe`, `build.rs`, procedural macros, features chosen and why. For the whole graph: number of packages on Windows, licenses that `deny.toml` does not accept yet and which packages bring them, duplicates, and the result of `cargo deny check` with the new graph.
- [ ] Write ADR 0003 with the table, with the alternatives left out (an own field for the folder in the place of `rfd`; showing UTC in the place of `jiff`) and with the situation `aguardando aprovação`.
- [ ] **Stop. Show the user the summary, the new licenses and every advisory, and wait for the approval of each library.** Nothing is compiled before that: build scripts run code.
- [ ] After the approval: update the ADR and commit `docs: registra as bibliotecas da interface`. If one is refused, adjust Tasks 8 to 16 before going on.

### Task 3: A run gives back its evidence

**Files:** Modify `src/orchestration/{sequence.rs,mod.rs,CLAUDE.md}`, `examples/run_in_console.rs`, `tests/sequence.rs`, `README.md`

**Interfaces — Produces:**
```rust
pub struct RunReport { pub outcome: RunOutcome, pub evidence: Evidence, pub baseline: Option<Baseline> }
#[derive(Debug, Clone, Default)]
pub struct Evidence {
    pub plan: Option<String>,
    pub diff: Option<String>,                 // None when there is none or it could not be made
    pub implementer_answers: Vec<String>,     // in the order of the queue
    pub reviews: Vec<Review>,                 // in the order of the settings, only the ones that answered
}
/// What a correction starts from. Its fields are private: only a run makes one.
#[derive(Debug, Clone)] pub struct Baseline { first: Snapshot, last: Snapshot }
pub struct Review { pub reviewer: usize, pub text: String, pub verdict: Verdict }
pub fn run_sequence(/* same parameters */) -> RunReport;
```
`RunEvent::Finished(RunOutcome)` stays as it is. `baseline` exists whenever a snapshot was taken: `first` is the one before the agents, and `last` the most recent one of the run.

- [ ] Failing tests in `tests/sequence.rs`: `the_report_has_plan_diff_answers_and_reviews` (two implementers, two reviewers, one of each verdict); `a_failed_implementer_leaves_the_diff_of_what_was_done` (writes a file, then fails: `Failed`, `diff` names the file, `changes.diff` exists in the record); `the_evidence_does_not_come_from_the_folder_of_the_record` (an agent overwrites `plan.md` during the run: `evidence.plan` is the original); `a_run_that_did_not_start_has_no_evidence_and_no_baseline`; `a_stopped_run_keeps_the_plan`.
- [ ] Run `cargo test --locked --test sequence`. Expected: compile failure.
- [ ] Implement: `Run` fills an `Evidence` as the steps go, in the same way that `unreviewed` is filled today. The diff of a failed implementer uses the `look_at_the_work` that already runs; its own failure stays ignored.
- [ ] The console example uses `report.outcome`. Update `CLAUDE.md` and README where they say that a failed implementer leaves no `changes.diff`.
- [ ] All checks pass. Commit `feat: devolve à tela o plano, o diff e as revisões`.

### Task 4: Correction runs

**Files:** Modify `src/orchestration/{sequence.rs,prompts.rs,workspace_snapshot.rs,mod.rs,CLAUDE.md}`, `examples/run_in_console.rs`, `tests/sequence.rs`

**Interfaces — Produces:**
```rust
#[derive(Debug, Clone)]
pub enum WorkOrder {
    New { request: String },
    /// `baseline` is the one of the report of the first run.
    Correction { original: String, criticism: String, baseline: Baseline },
}
pub fn run_sequence(order: &WorkOrder, project: &Path, settings: &RunSettings, agents: /* same */,
    events: &SyncSender<RunEvent>, cancel: &CancelToken) -> RunReport;
RunFailure::BaselineOfAnotherProject             // new variants
RunFailure::StagedBeforeCorrection(Vec<String>)
```

- [ ] Failing tests:
  - `a_correction_is_reviewed_from_the_first_request`: the first run creates `a.txt` and is rejected; the correction creates `b.txt`. The diff that the reviewer gets, and `evidence.diff`, have both.
  - `a_correction_that_changes_nothing_is_still_reviewed`: never `NothingChanged` while the rejected work is in the project.
  - `a_correction_keeps_the_first_baseline`: a second correction still shows `a.txt`.
  - `what_the_user_edits_between_the_runs_is_in_the_diff`, and `a_commit_between_the_runs_is_told` (it is in `git_changes`).
  - `rejected_work_that_becomes_ignored_is_still_reviewed`: the correction, and in another test the user between the runs, adds `a.txt` to `.gitignore`. The text of `a.txt` is still in the diff.
  - `correcting_a_file_that_was_committed_between_the_runs_is_reviewed`: the same file is committed and then changed by the correction. The review happens.
  - `content_staged_between_the_runs_stops_the_correction_before_any_agent`: `StagedBeforeCorrection` with the name of the file, no agent runs.
  - `a_correction_with_the_baseline_of_another_project_does_not_start`: `BaselineOfAnotherProject`, no agent runs, no record.
  - `an_empty_criticism_does_not_start`: `EmptyRequest`.
  - In `prompts.rs`: every role gets the original between `PEDIDO` marks and the criticism between `PEDIDO DE CORREÇÃO` marks; a new order has no such mark.
- [ ] Run them. Expected: compile failure.
- [ ] Implement. Snapshots form a chain, because a file that is ignored now is only kept when the snapshot before it had it (`is_wanted` in `project_walk.rs`): `start = take_snapshot_since(baseline.last)`, then `after = take_snapshot_since(start)`. The diff, `not_shown`, `git_changes` and the changed instructions always compare with `baseline.first`. `start` gives the convention files.
- [ ] Staged content of a correction: what the current commit of `start` has also counts as known, besides what `unreviewed_staged_files` accepts today. What is only staged at the start, and is in neither, gives `StagedBeforeCorrection`: the next commit would have rejected work. Compare the root and the prefix of the repository for `BaselineOfAnotherProject`. The record gets the original in `request.txt` and the criticism in `correction.txt`.
- [ ] Fixed sentences of the prompts, in pt-BR:
  - Orchestrator and implementers: `Uma execução anterior já trabalhou neste pedido, e a revisão reprovou o resultado. O trabalho dela continua na pasta do projeto. Faça só o que o pedido de correção exige, sem desfazer o resto.`
  - Reviewers: `O diff tem todo o trabalho desde o primeiro pedido, e não só a correção. Confira tudo: o pedido original e o pedido de correção.`
- [ ] All checks pass. Commit `feat: permite mandar corrigir um trabalho reprovado`.

### Task 5: Requests that expire

**Files:** Modify `src/agents/{types.rs,CLAUDE.md}`, `src/agents/claude/hook_server.rs`, `src/agents/gemini/session.rs`, `examples/run_in_console.rs`, `tests/{gemini_session.rs,claude_session.rs}`

**Interfaces — Produces:**
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] pub struct PermissionId(u64);   // unique in the program
impl PermissionRequest { pub fn new(tool: String, details: String, reply: SyncSender<Decision>) -> Self; }  // new pub field `id`
AgentEvent::PermissionEnded(PermissionId)   // nobody waits for the answer anymore, and nothing was allowed
```

- [ ] Failing tests in `hook_server.rs`: `an_expired_request_is_told` (short wait: `PermissionEnded` with the id of the request, and the answer denies); `a_request_whose_connection_closed_is_told`; `an_allowed_answer_that_cannot_be_sent_is_told`; `a_decided_request_is_not_told_as_ended`. In `tests/gemini_session.rs`: `a_withdrawn_request_is_told`. The end of a run sends no `PermissionEnded`: `Finished`, `Failed` and the stop already say it.
- [ ] Run them. Expected: compile failure.
- [ ] Implement. While it waits for the decision, the hook also looks at the connection without blocking (`TcpStream::peek`): zero bytes or an error other than `WouldBlock` means that nobody waits.
- [ ] A client may close only its sending side and still wait, and then every request would be denied. Check it once with the real Claude in a test repository: let one request wait for 20 s and see that no `PermissionEnded` comes, then **deny** it. If it comes, leave the connection out and tell the user. In the same run, look at the list of MCP servers that Claude tells at the start: with the connectors off it must be empty. Report any server that is there, by name only.
- [ ] The console example handles the new event. All checks pass. Commit `feat: avisa quando um pedido de permissão expira`.

### Task 6: Program checks

**Files:** Create `src/program_check.rs`, `src/agents/program_output.rs`. Modify `src/lib.rs`, `src/agents/{locate.rs,mod.rs,CLAUDE.md}`, `src/agents/claude/{limits.rs,protocol.rs}`, `src/agents/gemini/limits.rs`, `src/orchestration/{workspace_snapshot.rs,mod.rs}`, `src/bin/fake_agent.rs`, `examples/run_in_console.rs`. Test `tests/program_check.rs`

**Interfaces — Produces:**
```rust
pub enum CheckStatus { Ready, Problem(AgentError), Unknown(AgentError) }
pub struct ProgramCheck { pub version: Option<String>, pub status: CheckStatus }
pub struct AgentCheck { pub program: ProgramCheck, pub quota: Vec<QuotaWindow> }
pub fn check_agent(kind: AgentKind, configured: Option<&Path>, project: Option<&Path>, cancel: &CancelToken) -> AgentCheck;
pub fn check_git(project: Option<&Path>, cancel: &CancelToken) -> ProgramCheck;
pub const TESTED_GEMINI_VERSION: &str = "1.6.4";

pub fn locate_program(kind: AgentKind, configured: Option<&Path>, project: Option<&Path>) -> Option<PathBuf>;
pub fn check_project_folder(project: &Path, cancel: &CancelToken) -> Result<(), SnapshotError>;  // was check_repository
```
`project` is `None` only while no project was ever chosen. In every other case the repository of the project never provides a program, as today.

- [ ] Failing tests with `fake_agent`: ready, with version and limits; version below `MINIMUM_VERSION` → `Problem(UnsupportedVersion)`; `{"loggedIn": false}` → `Problem(LoginRequired)`; an answer that is not JSON, and one that never comes → `Unknown`; missing program → `Problem(ProgramNotFound)`; a cancel ends the check at once; `the_account_data_does_not_leave_the_check` (the fake answer has an e-mail, and the `Debug` text of the result does not); without a project, `locate_program` searches `PATH`.
- [ ] Run them. Expected: compile failure.
- [ ] Implement `program_output`: runs a program through `ProcessTree`, with a deadline of 10 s and at most 64 KiB of output, and gives its standard output whatever the exit code is. `claude auth status` prints JSON in several lines, so `JsonLinesProcess` does not serve.
- [ ] Implement the checks. Versions come from `claude --version` (`2.1.358 (Claude Code)`), `agy --version` (`1.6.4`) and `git --version`. The answer of `claude auth status` is read into a struct with only `loggedIn: bool`. Limits come from the two readers that exist, in the temporary folder of the system, as `ClaudeAgent` does. `agy` has no command that tells the sign-in: limits received mean `Ready`; anything else is `Unknown`, unless its error is `LoginRequired`.
- [ ] All checks pass. Commit `feat: confere os programas e o login dos agentes`.

### Task 7: Shared texts and safe display

**Files:** Create `src/presentation/{mod.rs,visible_text.rs,pt_br.rs,CLAUDE.md}`. Modify `src/lib.rs`, `examples/run_in_console.rs`

The console example has the translation of every variant and the rule that shows deceiving characters as codes. Both screens need them, so they move to a module that depends on the rest of the core and that nothing in the core uses.

**Interfaces — Produces:**
```rust
/// `text` is from the program. `quote` is from outside (agent, file name, git), not cleaned yet.
pub struct Message { pub text: String, pub quote: Option<String> }
pub fn role_name(role: Role) -> String;
pub fn agent_name(kind: AgentKind) -> &'static str;
pub fn agent_error(error: &AgentError) -> Message;
pub fn block_reason(reason: &BlockReason) -> Message;
pub fn notice(notice: &Notice) -> Message;
pub fn snapshot_error(error: &SnapshotError) -> Message;
pub fn settings_error(error: &SettingsError) -> Message;
pub fn run_failure(failure: &RunFailure) -> Message;
pub fn review_failure(failure: &ReviewFailure) -> Vec<Message>;   // one for each reviewer that failed
pub fn not_shown(item: &NotShown) -> Message;            // the path is the quote
pub fn git_change(change: &GitChange) -> Message;        // the name is the quote

pub fn strict_text(line: &str) -> String;              // the rule of the console, one line
pub fn readable_text(text: &str) -> String;            // for messages, plan, reviews and diff
pub fn readable_details(details: &str) -> String;      // the `readable` of the example
```

- [ ] Move the functions and their tests. The output of the example stays the same, byte by byte, for every existing test; only `ProjectNotReadable` may change, because its quote now comes last.
- [ ] Failing tests for `readable_text`: accents, dashes, curly quotes, Greek, Japanese and `\n` stay; a tab becomes four spaces; control characters, U+200B, U+202E, U+2066, U+FEFF, U+00AD and U+E0041 become `\u{…}`; one U+FE0F right after a character that is not ASCII stays, and any other one becomes a code.
- [ ] Implement it from `char::is_control` and the `Default_Ignorable_Code_Point` and `Bidi_Control` lists of Unicode, with the link and the version of the list in the comment.
- [ ] All checks pass. Commit `refactor: compartilha os textos em português com a tela`.

### Task 8: The desktop package, its settings and its log

**Files:** Modify `Cargo.toml` (`[workspace]` with `members = ["desktop"]`, `default-members = ["."]`, lints moved to `[workspace.lints]`), `Cargo.lock`, `deny.toml`. Create `desktop/{Cargo.toml,CLAUDE.md}`, `desktop/src/{lib.rs,main.rs,user_settings.rs,failure_log.rs}`

**Interfaces — Produces:**
```rust
pub enum ThemeChoice { System, Light, Dark }                         // Default: System
#[serde(default)]
pub struct UserSettings {
    pub version: u32,                      // 1
    pub theme: ThemeChoice, pub reduce_motion: bool,
    pub team: RunSettings,                 // also the mode and the connectors
    pub recent_projects: Vec<PathBuf>,     // at most 8, the newest first, no repetition
    pub informed_projects: Vec<PathBuf>,
    pub claude_path: Option<PathBuf>, pub gemini_path: Option<PathBuf>,
}
impl UserSettings { pub fn remember_project(&mut self, project: PathBuf); }
pub enum LoadedSettings { Found(UserSettings), Missing, Broken { copy: Option<PathBuf> } }
pub fn load(folder: &Path) -> LoadedSettings;
pub fn save(folder: &Path, settings: &UserSettings) -> io::Result<()>;
pub fn data_folder() -> Option<PathBuf>;   // %APPDATA%\BotBullpen; on macOS and Linux, the usual one
pub fn start_failure_log(folder: &Path) -> io::Result<()>;
```

- [ ] Failing tests: missing file; broken file (it is kept as `settings.broken.json` and the defaults are used); a file without one field gets its default; an unknown agent counts as broken; `a_failed_save_keeps_the_old_file`; the ninth project pushes the oldest out; a project opened again goes to the front.
- [ ] Failing tests for the log: over 1 MiB, the file becomes `botbullpen.old.log` and a new one starts; the line of a panic has the time, the thread and the place in the code, and not the text of the panic, which can have data of the user.
- [ ] `desktop/Cargo.toml` names the core with `path` and `version`: `wildcards = "deny"` refuses a dependency with only a path.
- [ ] Implement. `save` writes a new file in the same folder and renames it. `main.rs` only starts the log and tells that there is no window yet.
- [ ] `cargo test --locked` in the root must not compile Bevy (check the output). `cargo deny --workspace check` passes with only the licenses approved in Task 2, and its output names `bevy`. Record in ADR 0003 the time of a clean build of the package.
- [ ] Commit `feat: cria o pacote da interface com as configurações`.

### Task 9: The queue of permission requests

**Files:** Create `desktop/src/permission_queue.rs`

This module decides what a click allows. It has no Bevy, egui or clock: the caller gives `now`.

**Interfaces — Produces:**
```rust
pub const LEAST_TIME_ON_SCREEN: Duration = Duration::from_millis(500);
pub struct PendingRequest { pub id: PermissionId, pub role: Role, pub tool: String, pub details: String, /* private */ }
pub enum Answered { Allowed, Denied, TooLate }
impl PermissionQueue {
    pub fn push(&mut self, role: Role, request: PermissionRequest);
    pub fn current(&self) -> Option<&PendingRequest>;       // the oldest
    pub fn len(&self) -> usize;
    pub fn has_request_of(&self, role: Role) -> bool;
    /// Called in every frame that draws the current request.
    pub fn shown(&mut self, id: PermissionId, end_is_visible: bool, now: Instant);
    /// The user cannot see the request: the window has no focus, is minimized or covered, or a dialog is
    /// open. Called when the message of the window arrives, because a hidden window may draw no frame.
    /// The time starts again, and a press is forgotten.
    pub fn hidden(&mut self);
    pub fn can_allow(&self, now: Instant) -> bool;
    pub fn allow_pressed(&mut self, id: PermissionId, now: Instant);
    pub fn allow_released(&mut self, id: PermissionId, now: Instant) -> Option<Answered>;
    /// The button of the mouse was released anywhere else.
    pub fn allow_cancelled(&mut self);
    /// `None` during `LEAST_TIME_ON_SCREEN` after another answer: it is the second click of a double click.
    pub fn deny(&mut self, id: PermissionId, now: Instant) -> Option<Answered>;
    pub fn remove(&mut self, id: PermissionId) -> Option<PendingRequest>;
    pub fn remove_all_of(&mut self, role: Role) -> usize;
    pub fn deny_all(&mut self) -> usize;
}
```

- [ ] Failing tests:
  - `a_click_never_decides_the_next_request`: press on the first, the first expires, release on the second → `None`, and the second still waits.
  - `a_press_released_elsewhere_is_forgotten`: press, `allow_cancelled`, release on the button → `None`.
  - `a_double_click_allows_only_the_first`, `a_double_click_denies_only_the_first`.
  - `allow_waits_for_the_end_of_the_text_and_for_the_time`: 499 ms → no; 500 ms without the end seen → no; both → yes. The end seen once is enough, also after scrolling back.
  - `the_time_counts_only_while_the_request_is_visible`: `hidden` starts it again, also when no frame was drawn in between, and forgets a press.
  - `a_press_before_the_time_does_not_count_when_released_after_it`.
  - `an_answer_that_nobody_waits_for_is_too_late` (receiver dropped).
  - `the_first_request_can_be_denied_at_any_time`, `deny_all_answers_every_request`, `requests_of_a_role_that_ended_leave_the_queue`.
- [ ] Run `cargo test -p botbullpen-desktop --locked permission_queue`. Expected: compile failure, then PASS after the implementation.
- [ ] Commit `feat: decide os pedidos de permissão sem erro de clique`.

### Task 10: The state of the office

**Files:** Create `desktop/src/{office_state.rs,messages.rs,texts.rs}`

**Interfaces — Consumes:** `RunReport`, `WorkOrder` (Tasks 3, 4), `PermissionEnded` (Task 5), `AgentCheck` (Task 6), `presentation` (Task 7), `UserSettings` (Task 8), `PermissionQueue` (Task 9).

**Produces:**
```rust
pub enum DeskStatus { Waiting, Working, NeedsYou, Finished, Failed, Stopped, LimitReached { resets_at: Option<ResetTime> } }
pub enum Entry { Program(Message), Agent(String), Tool { name: String, summary: String } }
pub struct MessageLog { /* at most 2_000 entries */ }  impl MessageLog { pub fn entries(&self); pub fn left_out(&self) -> usize; }
pub enum BridgeEvent { Run(RunEvent), Ended(Box<RunReport>) }
pub enum Phase { Idle, Running, Stopping { since: Instant }, Ended }
pub enum Panel { Closed, Person { role: Role, tab: PersonTab }, Result(ResultTab), Settings, Check }
pub enum PersonTab { Messages, Adjustments }   pub enum ResultTab { Diff, Plan, Reviews, Summary }
pub enum StartRefusal { NoProject, EmptyRequest, AlreadyRunning, InvalidTeam(SettingsError), ProgramWithProblem(AgentKind), GitWithProblem, NeedsNotice }
pub struct StartOrder { pub order: WorkOrder, pub project: PathBuf, pub team: RunSettings }
pub enum CloseAnswer { CloseNow, AskFirst }
#[must_use = "the agents go on until the run is cancelled"] pub struct CancelRun;   // consumed by `RunHandle::cancel`

impl OfficeState {
    pub fn new(settings: UserSettings) -> Self;
    pub fn receive(&mut self, event: BridgeEvent, now: Instant);
    pub fn start(&mut self) -> Result<StartOrder, StartRefusal>;
    /// The run could not begin. Goes back to where it was, with the message on the screen.
    pub fn start_failed(&mut self, reason: Message);
    pub fn stop(&mut self, now: Instant) -> CancelRun;
    pub fn close_requested(&self) -> CloseAnswer;
    pub fn confirm_close(&mut self, now: Instant) -> CancelRun;
    pub fn can_force_close(&self, now: Instant) -> bool;      // 10 s after `confirm_close`
    pub fn should_close(&self) -> bool;
    pub fn status_of(&self, role: Role) -> DeskStatus;
    pub fn outcome_view(&self) -> Option<OutcomeView>;
    pub fn can_correct(&self) -> bool;
    pub fn prepare_correction(&mut self);
    pub fn choose_project(&mut self, project: PathBuf);
    pub fn accept_notice(&mut self);
}
/// The only way to draw an outcome, so the lists always come with it.
pub struct OutcomeView { pub kind: OutcomeKind, pub messages: Vec<Message>, pub not_shown: Vec<Message>, pub git_changes: Vec<Message> }
pub enum OutcomeKind { Approved, Rejected, NotReviewed, NothingChanged, Failed, Stopped }
```
`texts.rs` has every pt-BR text that belongs only to the window; the texts of the variants of the core are in `presentation`.

- [ ] Failing tests for the desks: one for each row of the table of states in the spec; the limit notice keeps `Working`; a failure with a window at 100% is `LimitReached` with its time; `NeedsYou` goes back to `Working` after the answer; a role that did not run before the end stays `Waiting`, and one that was working when stopped is `Stopped`.
- [ ] Failing tests for the run:
  - `a_second_start_is_refused_while_running_and_while_stopping` (`AlreadyRunning`).
  - `the_first_start_in_a_project_asks_for_the_notice`, only once for each project, also after restarting.
  - `a_program_with_a_problem_refuses_only_the_team_that_needs_it`, and `Unknown` never refuses.
  - `a_run_that_could_not_begin_can_be_started_again`, with the request still in the bar.
  - `the_newest_recent_project_is_chosen_at_the_start`, unless its folder no longer exists.
  - `stop_denies_what_is_pending`; `a_request_that_arrives_while_stopping_is_denied`.
  - `an_expired_request_leaves_the_screen_with_a_notice`; when it had just been allowed, the notice is `A resposta chegou tarde: nada foi permitido.`
  - `closing_during_a_run_asks_first`, `force_close_is_offered_only_after_10_seconds`, `closing_waits_for_the_end_of_the_run`.
  - `the_panel_opens_by_itself_only_for_a_request_and_for_the_outcome`.
  - `messages_stay_until_the_next_run`, and the 2,001st entry pushes the first out with `left_out() == 1`.
- [ ] Failing tests for the panel: `a_person_opens_in_adjustments_before_the_first_run_and_in_messages_after_it`; `a_used_up_limit_offers_another_agent_for_the_role` (the offer opens the adjustments of that role and changes nothing by itself).
- [ ] Failing tests for the correction. The state keeps its own copy of the first request and of the baseline, and a report without a baseline never erases them:
  - `a_rejected_run_can_be_corrected`: the criticism has only the reviews with the verdict `Rejected`, each one with the name of its reviewer; `start` gives a `Correction` with the first request and the baseline of the report.
  - `the_second_correction_keeps_the_first_request`.
  - `a_correction_without_a_verdict_can_be_tried_again` (stopped, failed or not reviewed, also when it ended in `AnotherRun` before any snapshot): otherwise the rejected work could be approved without a review.
  - `a_new_request_over_rejected_work_is_warned`: `O trabalho reprovado continua no projeto e não entra na revisão deste pedido.`
  - `another_project_or_a_new_request_drops_the_baseline`.
- [ ] Run them (compile failure), implement, run again (PASS). Commit `feat: guarda o estado do escritório`.

### Task 11: The bridge between the run and the window

**Files:** Create `desktop/src/{run_bridge.rs,agent_factory.rs}`, `desktop/tests/run_bridge.rs`, `desktop/examples/demo_agents/mod.rs`

**Interfaces — Produces:**
```rust
pub type AgentFactory = Arc<dyn Fn(AgentKind) -> Arc<dyn Agent> + Send + Sync>;
/// Only the agents of the team. It searches the disk, so it runs in the thread of the run.
pub fn real_agents(settings: &UserSettings, project: &Path) -> Result<AgentFactory, AgentKind>;   // Err: not found
pub type FindAgents = Box<dyn FnOnce() -> Result<AgentFactory, AgentKind> + Send>;
pub struct RunHandle { /* receiver, cancel token */ }
impl RunHandle {
    pub fn start(order: StartOrder, agents: FindAgents, wake: impl Fn() + Send + 'static) -> io::Result<Self>;
    pub fn next_event(&self) -> Option<BridgeEvent>;    // never waits
    pub fn cancel(&self, order: CancelRun);
}
impl Drop for RunHandle { /* cancels: a silent agent would only notice a closed channel at its next event */ }
pub struct Background<T> { /* one result of a job in another thread */ }
impl<T: Send + 'static> Background<T> {
    pub fn start(job: impl FnOnce() -> T + Send + 'static, wake: impl Fn() + Send + 'static) -> io::Result<Self>;
    pub fn take(&self) -> Option<T>;
}
```
One thread calls `run_sequence`; another passes its events to the window and calls `wake` after each one. `Ended` comes after every event and always comes: a program that was not found (`Failed` with `ProgramNotFound`) and a panic of `run_sequence` also give it. Channels have room for 256 events.

- [ ] Failing tests with scripted agents: a whole run gives the events in order and then `Ended`, once; `wake` is called at least once after the last event; a permission answered through `OfficeState` reaches the agent; `cancel` with a pending request and a window that stopped reading still gives `Ended` within 10 s of reading again; dropping the handle ends the run, also with an agent that says nothing; a missing program and a panic of the sequence give `Ended`; an agent that panics gives `Ended` with `Failed`.
- [ ] Implement (compile failure first, then PASS).
- [ ] `demo_agents`: a temporary Git repository, already chosen as the project, and agents that follow a script, without network or real programs, for the hand test: messages, tools, two requests in a row, a request with 1 MB, one that expires after 5 s, a limit reached, a rejection followed by an approval. Used by the example `demo` of Task 12.
- [ ] Commit `feat: liga a execução à janela`.

### Task 12: The window, the theme and the office

**Files:** Create `desktop/src/screen/{mod.rs,theme.rs,top_bar.rs,request_bar.rs,office_scene.rs,agent_text.rs,dialogs.rs,CLAUDE.md}`, `desktop/examples/demo.rs`. Modify `desktop/src/main.rs`

**Interfaces — Produces:**
```rust
pub struct ScreenPlugin { pub settings: UserSettings, pub agents: AgentSource }   // AgentSource: Real | Fixed(AgentFactory)
#[derive(Resource)] pub struct Office(pub OfficeState);
pub struct Tokens { /* colors, spaces, radii, durations */ }   pub fn tokens(theme: ActualTheme, reduce_motion: bool) -> Tokens;
pub fn agent_text(ui: &mut egui::Ui, text: &str, tokens: &Tokens);
pub fn renewal_text(time: Option<&ResetTime>, zone: &TimeZone, now: Timestamp) -> String;
```

What the documentation of these versions says (checked on 2026-12-25):
- `WinitSettings::desktop_app()` draws only when something happens. Another thread wakes the window with a clone of `EventLoopProxyWrapper` and `send_event(WinitUserEvent::WakeUp)`.
- `WindowPlugin { close_when_requested: false, .. }` plus the message `WindowCloseRequested` keep the window open until the program decides.
- egui systems go in the `EguiPrimaryContextPass` schedule, with `EguiContexts` and one camera. `EguiWantsInput` tells when a click belongs to a panel.
- In the source of `bevy_egui` 0.43.2, a pending `request_repaint_after` redraws without a pause until the time passes. It serves for the 500 ms of "Permitir", and a blinking text cursor could keep the window drawing for ever: turn the blinking off.
- Several wake-ups can give a single frame.

- [ ] Failing tests: `renewal_text` with an ISO date in the zone `America/Sao_Paulo` (`2026-12-28T14:25:38Z` → `28/12 às 11:25`), with seconds since 1970, with `None` and with an invalid text (`não informado`); every pair of text and background of the two themes has a contrast of at least 4.5; `reduce_motion` makes every duration zero; a character that the font lacks becomes its code.
- [ ] Implement the window: title, 1024 x 640 as the least size, theme of the system or the chosen one, wake-up from the bridge, at most 128 events of the run in each frame. A frame that reached this number asks for another one (`RequestRedraw`), or the rest, maybe a permission request, would wait for the next input. Test: 300 events sent at once are all received without any input.
- [ ] Top bar: project, mode, limits of each agent in the team (`5 h 40%`, `semana 22%`, the renewal in the tooltip, `não informado`), a sign while the connectors are on, settings, "Parar tudo" ("Parando..." while it stops). Bottom bar: request with several lines, locked during a run, "Começar" with the reason when it is refused.
- [ ] Office: one desk for each role with name, agent, model, state in text and icon, highlighted when it needs the user. `+` for one more implementer or reviewer. A click opens the person. Drawn by Bevy in the area that the panels leave free, with a layout that keeps up to 3 implementers and 3 reviewers readable at 1024 x 640 and scrolls or wraps with more.
- [ ] Dialogs that a run needs, in `desktop/src/screen/dialogs.rs`: the notice of the first run in a project (request, plan and diff go to the services of the agents); closing during a run; after 10 s, "Fechar mesmo assim", which says that finished reviews are lost and, with Gemini working, that `agy` may go on with that conversation later. While a dialog is open the permission card is `hidden`.
- [ ] `cargo run -p botbullpen-desktop --example demo` opens the window with the demo agents. Take a screenshot in each theme, at rest and during a run, and attach the paths to the report. With the window at rest for 60 s and the request field focused, record the use of the processor.
- [ ] All checks pass. Commit `feat: abre a janela com o escritório e as barras`.

### Task 13: The person panel and the permission request

**Files:** Create `desktop/src/screen/{side_panel.rs,person_panel.rs,permission_card.rs,taskbar_attention.rs}`

**Interfaces — Consumes:** `PermissionQueue`, `OfficeState`, `agent_text`, `strict_text`, `readable_details`.

- [ ] Side panel: tabs of the roles, reachable by keyboard; close; enlarge to the whole window and back.
- [ ] Messages: only the visible rows are laid out (`ScrollArea::show_rows` or the equivalent of this version), sticking to the end only while the user is at the end. Text of an agent in its own box; text of the program outside of it. A line saying how many old entries were left out.
- [ ] Adjustments: agent, model (empty means the default), instructions with "Voltar ao texto original", remove (not the last of each kind), read-only during a run. Warnings: the same agent implements and reviews; Gemini as implementer always loads the user's own connectors. Every change is saved.
- [ ] Permission card: role, agent, tool, whole details through `readable_details` and `strict_text` in a fixed-width font, wrapped, with no horizontal scroll that could hide a part; how many wait in the queue; the sentence about Gemini stopping at the first denial. The frame calls `shown` with `end_is_visible` from the real position of the last row, and `hidden` is called when it is not drawn and when the window loses the focus, is minimized or is covered (`WindowFocused`, `WindowOccluded`).
- [ ] "Permitir" reacts only to the primary button of the mouse, through `allow_pressed` and `allow_released`, takes no keyboard focus, and tells in a tooltip why it is disabled. "Negar" takes focus and accepts Enter and Space, but not the repetition of a key that is held.
- [ ] `enum AllowInput { None, Press, Release, Cancel }` and a pure function `fn allow_input(primary_pressed: bool, primary_released: bool, pointer_on_button: bool) -> AllowInput`, fed only with the events of the pointer. Tests: a release out of the button is `Cancel`; without an event of the pointer (keyboard, or a click made by an accessibility tool) the answer is `None`.
- [ ] A role with its limit used up shows "Escolher outro agente", which opens its adjustments.
- [ ] Taskbar attention when a request arrives and the window has no focus, through `WINIT_WINDOWS` and `request_user_attention` of `winit`. If it needs `unsafe` or a new dependency, leave it out and tell the user, as the spec allows.
- [ ] With the demo: the two requests in a row and the one with 1 MB. Record the time of a frame with the large one: at most 33 ms in release. Screenshots in the report.
- [ ] All checks pass. Commit `feat: mostra as mensagens e os pedidos de permissão`.

### Task 14: The result and the correction

**Files:** Create `desktop/src/screen/{result_panel.rs,diff_view.rs}`, `desktop/src/open_folder.rs`

**Interfaces — Produces:** `pub enum DiffLine { Added, Removed, Hunk, File, Context }`, `pub fn classify(line: &str, inside_hunk: bool) -> DiffLine`, `pub fn open_folder(folder: &Path) -> io::Result<()>`.

- [ ] Failing tests: `classify` (a removed line that starts with `--` is `Removed` inside a hunk, not `File`); `open_folder` refuses what is not an existing folder.
- [ ] Result panel, drawn only from `OutcomeView`: icon, color and text of the outcome, the two lists right below and always open, with every name through `strict_text`. Tabs Diff, Plano, Revisões and Resumo do implementador from the `Evidence`, "Abrir a pasta do registro" and, when `can_correct`, "Mandar corrigir". The diff lays out only the visible rows, with `+` and `-` besides the color.
- [ ] Correction: the original request read-only above the bar, the criticism in the bar, and the notice that what the user edited between the runs is also in the diff.
- [ ] Screenshots with the demo: approved with items in the two lists, rejected, corrected and approved, not reviewed, failed. All checks pass. Commit `feat: mostra o resultado e manda corrigir`.

### Task 15: Project, first check and settings

**Files:** Create `desktop/src/screen/{check_panel.rs,settings_panel.rs,project_picker.rs,toasts.rs}`

- [ ] Failing test: a recent project that no longer exists gives a message and leaves the list only when the user asks.
- [ ] Project: "Escolher pasta" opens `rfd` in a `Background` thread (macOS allows it only in the main thread: record the limit, since only Windows is tested); the last 8 in a menu; `check_project_folder` runs in a `Background` before the project is accepted, and its error is shown. After the choice, the programs are checked again, because one of them could be inside the project.
- [ ] First check at the start and from the settings: Claude, Gemini and Git, each in a `Background`, with version, result and what to do: install, update, or `abra um terminal e rode claude auth login`. For Gemini, also the tested version. `Unknown` says `Não deu para conferir` and blocks nothing.
- [ ] Settings: theme, "menos movimento", paths of `claude` and `agy` (checked when changed), connectors with the warning of cost and reach, open the folder of the log. A broken settings file is told at the start, with where the copy is.
- [ ] Toasts for small actions ("Salvo", "Copiado"). Errors, requests and outcomes never use them.
- [ ] Screenshots with the demo: no project, first check with a problem, settings in both themes. All checks pass. Commit `feat: escolhe o projeto e confere os programas ao abrir`.

### Task 16: Hand test, documents and final review

**Files:** Create `docs/testes/interface-roteiro.md`. Modify `README.md`, `CLAUDE.md`, `desktop/CLAUDE.md`, `docs/adr/0003-dependencias-da-interface.md`

- [ ] Write the script in pt-BR, with a box for each step and the expected result: the demo from end to end in both themes, at 100% and 150% of scale; everything but "Permitir" by keyboard; double click with two requests; closing during a run; a project that was deleted; without internet; a broken settings file. Then one real run in `botbullpen-teste`, with one "Permitir" and one "Negar" by the user.
- [ ] Run the part with the demo and record the results. The real run is the user's: give the command to open the program in their own terminal.
- [ ] README: how to open the window, what it shows, the known limits. `CLAUDE.md` of the project: the new situation and the two packages. Measure and record the size of the release program and the time of a clean build.
- [ ] Whole-branch review by a fresh agent that did not implement anything, against the spec and this plan. Fix what is confirmed.
- [ ] Commit `docs: documenta a interface e o roteiro de teste`. Tell the user what was not tested.

---

## O que mudou na execução

O plano acima ficou como foi escrito. Onde ele difere do código, vale o código. O que mais confunde quem lê depois:

- **O escritório.** As mesas como cartões (`office_scene.rs`) deram lugar a um escritório vivo em pixel art, pelo desenho
  `docs/superpowers/specs/2026-12-26-botbullpen-pixel-office-design.md`. As regras ficam em `desktop/src/office_life/`, a
  arte em `desktop/src/pixel_art/` e o desenho na tela em `living_office.rs`, `pixel_scene.rs` e vizinhos, em
  `desktop/src/screen/`.
- **O aviso sobre trabalho reprovado.** O texto final é "O trabalho reprovado antes não entra na revisão deste pedido.
  Confira se ele ainda está no projeto." (`REJECTED_WORK_IS_LEFT_OUT`, em `texts.rs`): o programa não sabe se o trabalho
  continua lá.
- **`LoadedSettings`** tem cinco casos: `Found`, `Missing`, `Broken { copy }`, `NewerVersion` e `Unreadable`. O `copy` é
  opcional, porque renomear o arquivo pode falhar.
- **`PermissionQueue`** começa escondida, e nada é permitido antes de `visible_again`. Também são novos `does_not_fit`,
  `moved` e `when_to_allow`.
- **`OfficeState`** é uma pasta (`office_state/`). `receive` recebe só o evento, sem a hora, e `new` não olha o disco: um
  projeto que sumiu é contado depois da conferência.
- **`StartRefusal`** também tem `ChoosingProject`, `Closing` e `ProjectWithProblem`.
- **`allow_input`** virou `allow_inputs`, em `screen/mouse_clicks_on_allow.rs`.
- **As configurações** são gravadas só pelo `SettingsKeeper` (`settings_keeper.rs`), 1 segundo depois da última mudança.
- **O aviso na barra de tarefas** não foi feito: precisa do `winit` como dependência direta, o que depende de aprovação
  do usuário.
