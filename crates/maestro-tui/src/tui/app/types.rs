use crate::adapt::AdaptConfig;
use crate::adapt::types::{
    AdaptPlan, AdaptReport, MaterializeResult, ProjectProfile, ScaffoldResult,
};
use crate::config::SessionsConfig;
use crate::plugins::hooks::{HookContext, HookPoint};
use crate::provider::types::{Issue, Milestone};
use crate::session::types::SessionStatus;
use crate::tui::screens::{
    PromptSessionConfig, SessionConfig as ScreenSessionConfig, UnifiedSessionConfig,
};

/// TUI display mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TuiMode {
    DependencyGraph,
    Dashboard,
    /// Persistent landing menu shown at startup.
    Landing,
    IssueBrowser,
    MilestoneView,
    PromptInput,
    /// Dedicated chat-style interaction screen for a long-lived agent
    /// session attached to an issue (#736). UI scaffolding only; per-turn
    /// spawn lands in #737, full keymap + re-entry in #738.
    Interaction,
    CompletionSummary,
    ContinuousPause,
    #[allow(dead_code)] // Reason: TUI mode — to be wired into queue screen
    QueueConfirmation,
    QueueExecution,
    HollowRetry,
    #[allow(dead_code)] // Reason: TUI mode — to be wired into sanitize screen
    Sanitize,
    Settings,
    SessionSwitcher,
    AdaptWizard,
    PrReview,
    ReleaseNotes,
    /// #1491: Network diagnostics, from the ⌃K `network` entry.
    Network,
    /// Multi-step wizard for guided issue creation. The screen is built
    /// out across #291/#293/#295/#296/#298; #290 only routes here.
    IssueWizard,
    /// AI-guided wizard for milestone planning. Built across #294/#297.
    MilestoneWizard,
    /// Read-only stats dashboard. Built in #292.
    ProjectStats,
    ConfirmKill(uuid::Uuid),
    ConfirmExit,
    SessionSummary,
    /// Overlay shown after an adapt-flavored session completes, presenting the
    /// parsed next-iteration paths for one-key selection.
    AdaptFollowUp,
    /// Interactive PRD screen (#321). Renders Vision/Goals/Non-Goals/
    /// Current-State/Stakeholders/Timeline; goals + non-goals are editable.
    Prd,
    /// Roadmap-by-milestone screen (#329). Semver-sorted milestones with
    /// dependency-level issue ordering, progress bars, filters.
    Roadmap,
    /// First-time bypass-mode warning screen (#328). User must type
    /// CONFIRM to activate.
    BypassWarning,
    /// Milestone health-check wizard: DOR + dep-graph review (#500).
    MilestoneHealth,
    /// CI Error Review popup — manual entry point that previews the failed
    /// check log and the planned local gate before launching a fix
    /// session (#695).
    CiErrorReview,
    /// Team orchestration wizard. Three flows: Compose / Launch / Manage.
    /// Reachable from the Landing menu (`[t] Teams`), the issue browser
    /// (`t` jumps to Launch with the issue pre-selected), and the
    /// milestone screen (`t` jumps to Launch with the milestone slice).
    TeamWizard,
    /// Pre-spawn budget gate modal (#776/#850). Opens before
    /// `managed.spawn` when the projected cost would cross the alert
    /// threshold or exceed the configured `total_usd` limit. Single-letter
    /// chords only: `y` (proceed), `n` (cancel session), `s` (skip-once).
    /// The projected total and limit are recomputed at render time from
    /// `App.budget_enforcer` and `App.budget_projector` so the variant
    /// itself stays `Copy + Eq` (only `session_id: Uuid`).
    BudgetPreSpawn {
        session_id: uuid::Uuid,
    },
    /// One session screen (#1288, §02.13): a header copied from the
    /// Dashboard detail pane, the `d f l v e` strip and the `view` body.
    /// Every view acts on `id`, never on a list position. The old
    /// per-view modes are now the constructors below.
    Session {
        id: uuid::Uuid,
        view: SessionView,
    },
    /// Global picker for external Claude Code sessions (#1054). Reached from
    /// the Landing menu; adopting a row creates an adopted session in the
    /// pool and routes to the Interaction screen.
    AdoptPicker,
    /// Fleet board (#1067): pool sessions and external transcripts on one
    /// table. Reached from the Landing menu; scans on open.
    FleetBoard,
}

/// The sub-views of [`TuiMode::Session`], in strip order (#1288).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SessionView {
    Detail,
    /// The agent output (was `Fullscreen`).
    Output,
    /// The session log file (was `LogViewer`).
    Log,
    /// Gate output (was `GateOutputViewer`).
    Gates,
    /// The call log (was `CallLog`).
    Events,
}

impl SessionView {
    /// Strip order with each view's key and label.
    pub const ALL: [(SessionView, char, &'static str); 5] = [
        (SessionView::Detail, 'd', "Detail"),
        (SessionView::Output, 'f', "Output"),
        (SessionView::Log, 'l', "Log"),
        (SessionView::Gates, 'v', "Gates"),
        (SessionView::Events, 'e', "Events"),
    ];

    /// The view a strip key opens.
    pub fn for_key(c: char) -> Option<SessionView> {
        Self::ALL
            .iter()
            .find(|(_, k, _)| *k == c)
            .map(|(v, _, _)| *v)
    }
}

impl TuiMode {
    /// Human-readable label for breadcrumb rendering.
    pub fn breadcrumb_label(&self) -> &'static str {
        match self {
            Self::DependencyGraph => "Dependencies",
            Self::Dashboard => "Dashboard",
            Self::Landing => "Welcome",
            Self::IssueBrowser => "Issues",
            Self::MilestoneView => "Milestones",
            Self::PromptInput => "Prompt",
            Self::Interaction => "Interaction",
            Self::CompletionSummary => "Summary",
            Self::ContinuousPause => "Paused",
            Self::QueueConfirmation => "Queue",
            Self::QueueExecution => "Executing",
            Self::HollowRetry => "Retry",
            Self::Sanitize => "Code health",
            Self::Settings => "Settings",
            Self::SessionSwitcher => "Switcher",
            Self::AdaptWizard => "Adapt",
            Self::PrReview => "PR Review",
            Self::ReleaseNotes => "Release Notes",
            Self::Network => "Network",
            Self::IssueWizard => "New issue",
            Self::MilestoneWizard => "New milestone",
            Self::ProjectStats => "Project Stats",
            Self::ConfirmKill(_) => "Confirm Kill",
            Self::ConfirmExit => "Confirm Exit",
            Self::SessionSummary => "Sessions",
            Self::AdaptFollowUp => "Next Steps",
            Self::Prd => "PRD",
            Self::Roadmap => "Roadmap",
            Self::BypassWarning => "Bypass Warning",
            Self::MilestoneHealth => "Milestone review",
            Self::CiErrorReview => "CI Error Review",
            Self::TeamWizard => "Teams",
            Self::BudgetPreSpawn { .. } => "Budget gate",
            Self::Session { view, .. } => match view {
                SessionView::Detail => "Detail",
                SessionView::Output => "Fullscreen",
                SessionView::Log => "Logs",
                SessionView::Gates => "Gate Output",
                SessionView::Events => "Call Log",
            },
            Self::AdoptPicker => "Adopt",
            Self::FleetBoard => "Fleet",
        }
    }
}

/// Navigation stack for consistent back-navigation with a max depth cap.
#[derive(Debug, Clone)]
pub struct NavigationStack {
    stack: Vec<TuiMode>,
    pub max_depth: usize,
}

impl NavigationStack {
    pub const DEFAULT_MAX_DEPTH: usize = 20;

    pub fn new(max_depth: usize) -> Self {
        Self {
            stack: Vec::with_capacity(max_depth),
            max_depth,
        }
    }

    pub fn push(&mut self, mode: TuiMode) {
        if self.stack.len() >= self.max_depth {
            self.stack.remove(0);
        }
        self.stack.push(mode);
    }

    pub fn pop(&mut self) -> Option<TuiMode> {
        self.stack.pop()
    }

    pub fn peek(&self) -> Option<&TuiMode> {
        self.stack.last()
    }

    #[allow(dead_code)] // Reason: used in tests
    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }

    #[allow(dead_code)] // Reason: used in tests
    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    pub fn clear(&mut self) {
        self.stack.clear();
    }

    /// Truncate the stack so that only the first `len` entries remain.
    /// Used by `navigate_to` to collapse A → B → A cycles: when the
    /// user navigates back to an ancestor, everything after that
    /// ancestor is discarded instead of piling onto the stack.
    pub fn truncate_to(&mut self, len: usize) {
        self.stack.truncate(len);
    }

    pub fn breadcrumbs(&self) -> &[TuiMode] {
        &self.stack
    }
}

impl Default for NavigationStack {
    fn default() -> Self {
        Self::new(Self::DEFAULT_MAX_DEPTH)
    }
}

/// Per-session ephemeral UI state (not persisted).
#[derive(Debug, Clone, Default)]
pub struct SessionUiState {
    /// Whether the completion summary popup is shown for this session.
    pub show_summary_popup: bool,
}

/// Screen-owned state kept out of the top-level App surface.
#[derive(Default)]
pub struct ScreenState {
    pub home_screen: Option<crate::tui::screens::HomeScreen>,
    pub landing_screen: Option<crate::tui::screens::LandingScreen>,
    /// Home Mission Control focus and selections (#1264).
    pub mission_control: crate::tui::screens::home::mission::MissionControl,
    /// Dashboard work list, selection and armed PR row (#1280).
    pub dashboard: crate::tui::screens::dashboard::Dashboard,
    pub issue_wizard_screen: Option<crate::tui::screens::IssueWizardScreen>,
    pub project_stats_screen: Option<crate::tui::screens::ProjectStatsScreen>,
    pub milestone_wizard_screen: Option<crate::tui::screens::MilestoneWizardScreen>,
    pub issue_browser_screen: Option<crate::tui::screens::IssueBrowserScreen>,
    pub milestone_screen: Option<crate::tui::screens::MilestoneScreen>,
    pub prompt_input_screen: Option<crate::tui::screens::PromptInputScreen>,
    pub interaction_screen: Option<crate::tui::screens::InteractionScreen>,
    pub queue_confirmation_screen: Option<crate::tui::screens::QueueConfirmationScreen>,
    pub hollow_retry_screen: Option<crate::tui::screens::HollowRetryScreen>,
    /// Hollow sessions whose decision was left for later (`Esc`, #1287):
    /// the dialog does not reopen on its own this run, and the session is
    /// not marked dismissed (only Skip does that).
    pub hollow_later: std::collections::HashSet<uuid::Uuid>,
    /// The run loop's picked option and stop dialog (#1287).
    pub run_loop: crate::tui::screens::run_loop::RunLoopState,
    pub adapt_follow_up_screen: Option<crate::tui::screens::AdaptFollowUpScreen>,
    pub sanitize_screen: Option<crate::tui::screens::sanitize::SanitizeScreen>,
    pub settings_screen: Option<crate::tui::screens::SettingsScreen>,
    pub session_switcher: Option<crate::tui::session_switcher::SessionSwitcher>,
    pub adapt_screen: Option<crate::tui::screens::adapt::AdaptScreen>,
    pub pr_review_screen: Option<crate::tui::screens::pr_review::PrReviewScreen>,
    pub release_notes_screen: Option<crate::tui::screens::ReleaseNotesScreen>,
    pub network_screen: Option<crate::tui::screens::NetworkScreen>,
    pub prd_screen: Option<crate::tui::screens::prd::PrdScreen>,
    pub bypass_warning_screen: Option<crate::tui::screens::bypass_warning::BypassWarningState>,
    /// The open kill dialog and the session it kills (#1261).
    pub kill_confirm: Option<(uuid::Uuid, crate::tui::ds::confirm::TypedConfirm)>,
    /// #1556: whether the open kill dialog said a queued child's worktree goes.
    pub kill_teardown_shown: Option<(uuid::Uuid, bool)>,
    /// Where the session Output view sits; it follows the tail until the
    /// user scrolls up (#1240, #1288).
    pub output_scroll: crate::tui::screens::session::output::OutputScroll,
    /// The hold on the open Confirm Exit while agents run (#1260).
    pub exit_hold: Option<crate::tui::ds::confirm::HoldToConfirm>,
    /// One-time hints about the quit keys (#1260).
    pub quit_hints: QuitHints,
    /// Clock for the quit hold; `None` = `Instant::now`. Tests inject one.
    pub quit_clock: Option<fn() -> std::time::Instant>,
    pub roadmap_screen: Option<crate::tui::screens::roadmap::RoadmapScreen>,
    pub milestone_health_screen:
        Option<crate::tui::screens::milestone_health::MilestoneHealthScreen>,
    pub ci_error_review_screen: Option<crate::tui::screens::CiErrorReviewScreen>,
    pub team_wizard_screen: Option<crate::tui::screens::TeamWizardScreen>,
    pub adopt_picker_screen: Option<crate::tui::screens::AdoptPickerScreen>,
    pub fleet_board_screen: Option<crate::tui::screens::FleetBoardScreen>,
}

/// One-time hints about the quit keys (#1260), kept per launch:
/// `ctrl_q_shown` = the launch notice (⌃Q quits, TurboQuant is in
/// Settings) was shown; `ctrl_x_shown` = the first ⌃X pointed to ⌃Q.
#[derive(Debug, Clone, Copy, Default)]
pub struct QuitHints {
    pub ctrl_q_shown: bool,
    pub ctrl_x_shown: bool,
}

/// Effective session defaults and limits used by TUI-launched sessions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionConfig {
    pub max_concurrent: usize,
    pub stall_timeout_secs: u64,
    pub default_model: String,
    pub default_mode: String,
    pub permission_mode: String,
    pub allowed_tools: Vec<String>,
}

impl SessionConfig {
    pub fn new(max_concurrent: usize, permission_mode: String, allowed_tools: Vec<String>) -> Self {
        Self {
            max_concurrent,
            stall_timeout_secs: 300,
            default_model: "opus".to_string(),
            default_mode: "orchestrator".to_string(),
            permission_mode,
            allowed_tools,
        }
    }

    pub fn apply_config(&mut self, config: &SessionsConfig) {
        self.stall_timeout_secs = config.stall_timeout_secs;
        self.default_model.clone_from(&config.default_model);
        self.default_mode.clone_from(&config.default_mode);
        self.permission_mode.clone_from(&config.permission_mode);
        self.allowed_tools.clone_from(&config.allowed_tools);
    }
}

/// Payload for suggestion data fetched from GitHub.
pub struct SuggestionDataPayload {
    pub ready_issue_count: usize,
    pub failed_issue_count: usize,
    pub milestones: Vec<(String, u32, u32)>,
    pub open_issue_count: usize,
    pub closed_issue_count: usize,
}

/// Commands queued by synchronous screen action handlers for async processing.
pub enum TuiCommand {
    FetchIssues,
    /// Fetch a single issue to build the first turn of an interactive launch
    /// that hit a cache/browser miss (#953). The result lands as
    /// [`TuiDataEvent::InteractionIssueFetched`], NOT the one-shot
    /// `TuiDataEvent::Issue` path, so the deferred first turn is built rather
    /// than a new one-shot session.
    FetchInteractionIssue {
        issue_number: u64,
        seed_prompt: Option<String>,
    },
    FetchMilestones,
    FetchSuggestionData,
    /// Create a new GitHub issue from a wizard payload (#291+#298).
    CreateIssue(crate::tui::screens::issue_wizard::IssueCreationPayload),
    /// Fetch milestones, issue counts, and session metrics for the
    /// Project Stats screen (#292). Only the parts in the plan go to GitHub.
    FetchProjectStats(crate::tui::screens::project_stats::FetchPlan),
    /// Launch a `claude --print` subprocess to structure a milestone plan
    /// from the goals/non-goals/references the user supplied (#294).
    LaunchAiPlanning(crate::tui::screens::milestone_wizard::MilestonePlanPayload),
    /// Fetch open GitHub issues for the Issue Wizard's Dependencies step
    /// (#295). Routed via its own command so the result lands on the
    /// wizard rather than the issue browser.
    FetchWizardDependencies,
    /// Run the AI review companion against the current draft (#296).
    LaunchAiReview(crate::tui::screens::issue_wizard::IssueCreationPayload),
    /// Run the AI improve companion — rewrite the draft using the prior
    /// critique as guidance, return an improved payload (#450).
    LaunchAiImprove(
        crate::tui::screens::issue_wizard::IssueCreationPayload,
        String,
    ),
    /// Materialize a Milestone Wizard plan into GitHub (#297). Creates
    /// the milestone first, then each accepted issue with its
    /// `Blocked By` rewritten to actual issue numbers.
    CreateMilestoneWithIssues(crate::tui::screens::milestone_wizard::AiGeneratedPlan),
    LaunchSession(ScreenSessionConfig),
    LaunchSessions(Vec<ScreenSessionConfig>),
    LaunchPromptSession(PromptSessionConfig),
    LaunchUnifiedSession(UnifiedSessionConfig),
    RunAdaptScan(AdaptConfig),
    RunAdaptAnalyze(AdaptConfig, ProjectProfile),
    RunAdaptConsolidate(AdaptConfig, ProjectProfile, AdaptReport),
    RunAdaptPlan(AdaptConfig, ProjectProfile, AdaptReport, Option<String>),
    RunAdaptScaffold(AdaptConfig, ProjectProfile, AdaptReport, AdaptPlan),
    RunAdaptMaterialize(AdaptPlan, AdaptReport),
    FetchOpenPrs,
    /// Run the Network diagnostics probe off the UI thread (#1610). The id
    /// is the opening screen's probe id (#1636).
    RunNetworkProbe(u64),
    SubmitPrReview {
        pr_number: u64,
        event: crate::provider::types::ReviewEvent,
        body: String,
    },
    MergePr {
        pr_number: u64,
        head_sha: String,
    },
    RerunFailedChecks {
        pr_number: u64,
        run_id: u64,
    },
    /// Sync the live PRD's `current_state` from GitHub (#321).
    SyncPrd,
    /// Fetch milestones + issues for the Roadmap screen (#329).
    SyncRoadmap,
    /// PR auto-detected from session output (#327). Triggers /review.
    PrCreated {
        pr_number: u64,
        owner: String,
        repo: String,
    },
    /// Fetch open issues for a selected milestone (#500). The full
    /// `Milestone` is passed through so the background task does not need
    /// to re-fetch the milestone list to find it by number.
    FetchMilestoneHealthIssues {
        milestone: Milestone,
    },
    /// Patch a milestone description via gh api PATCH (#500). The wizard
    /// dispatches this only after the armed ⏎; it writes nothing when the
    /// live description is no longer `expected` (stale guard, #1283).
    PatchMilestoneDescription {
        milestone_number: u64,
        description: String,
        expected: String,
    },
    /// Fetch the failed-check log for the manual CI Error Review popup (#695).
    FetchCiErrorReview {
        pr_number: u64,
        branch: String,
    },
    /// Run a resolved team launch via `session::team_runner::run_team`
    /// (#881). The dispatcher hands the built `Scheduler` and the
    /// app-default `agent_id` over; the background task walks the
    /// level DAG and posts `TuiDataEvent::TeamLaunchResult` when done.
    /// Replaces the placeholder `LaunchSessions` fan-out from #877.
    RunTeam {
        scheduler: Box<crate::orchestration::scheduler::Scheduler>,
        app_default_agent: String,
    },
    /// Run one interaction turn through the normal session pipeline
    /// (#947): first turn spawns the Interactive-mode session, follow-ups
    /// resume the bound conversation; the screen receives derived
    /// `TuiDataEvent::InteractionTurnEvent`s (#738).
    SendInteractionTurn {
        issue_number: u64,
        prompt: String,
        model: String,
    },
    /// Run the local Code health scan (`RustScanner` on `.`, #1276); the
    /// result lands as [`TuiDataEvent::CodeHealthScanned`].
    ScanCodeHealth,
    /// Walk `~/.claude/projects` off the UI thread for the Fleet board
    /// (#1275). `pool` is a copy of the pool; rows arrive as
    /// [`TuiDataEvent::FleetScanRows`] and end with `FleetScanDone`.
    ScanFleet {
        scan_id: u64,
        pool: Vec<crate::session::types::Session>,
        repo: String,
    },
}

/// One milestone fetch (#1269).
#[derive(Debug, Default)]
pub struct MilestoneFetch {
    /// Each open milestone with its open issues, or why they did not load.
    pub milestones: Vec<(Milestone, Result<Vec<Issue>, String>)>,
    /// Blockers the list did not return (closed ones, other milestones),
    /// looked up one by one. A failed lookup is not here.
    pub blockers: Vec<Issue>,
    /// Blockers past the lookup cap: not looked up, their issues stay held.
    pub skipped: Vec<u64>,
}

/// Data events delivered from background fetch tasks.
pub enum TuiDataEvent {
    Issues(anyhow::Result<Vec<Issue>>),
    /// Result of creating a GitHub issue via the Issue Wizard (#291+#298).
    /// Only emitted for `CreateOutcome::Created` — `Existed` surfaces as
    /// `IssueAlreadyExists` so the wizard can show a blocking modal (#455).
    IssueCreated(anyhow::Result<u64>),
    /// A dupe-title pre-check matched an existing issue. The wizard is
    /// expected to show a blocking modal with Edit/Cancel choices (#455).
    IssueAlreadyExists {
        number: u64,
        state: String,
        title: String,
    },
    /// Aggregated stats for the Project Stats screen (#292).
    ProjectStatsLocal(anyhow::Result<crate::tui::screens::project_stats::LocalStats>),
    ProjectStatsMilestones(
        anyhow::Result<Vec<crate::tui::screens::project_stats::MilestoneProgress>>,
    ),
    ProjectStatsIssues(anyhow::Result<crate::tui::screens::project_stats::IssueCounts>),
    /// AI planning result for the Milestone Wizard (#294). `Err(s)` is the
    /// human-readable failure reason rendered on the `Failed` step.
    AiPlanningResult(Result<crate::tui::screens::milestone_wizard::AiGeneratedPlan, String>),
    /// Open issues fetched for the Issue Wizard's Dependencies step (#295).
    WizardDependencyIssues(anyhow::Result<Vec<Issue>>),
    /// AI review companion result (#296). Carries the raw response text
    /// or a human-readable failure reason.
    AiReviewResult(Result<String, String>),
    /// AI improve companion result (#450). Carries the rewritten payload
    /// (with trusted seats re-stamped by the parser) or a human-readable
    /// failure reason (subprocess error or JSON parse failure).
    AiImproveResult(Result<crate::tui::screens::issue_wizard::IssueCreationPayload, String>),
    /// Result of materializing a milestone plan into GitHub (#297).
    MilestonePlanCreated(
        Result<crate::tui::screens::milestone_wizard::MilestoneCreationResult, String>,
    ),
    /// Each open milestone with its open issues, or why they did not load
    /// (#1269: a failed milestone is not shown as an empty one).
    Milestones(anyhow::Result<MilestoneFetch>),
    Issue(anyhow::Result<Issue>, Option<String>, Option<String>),
    SuggestionData(anyhow::Result<SuggestionDataPayload>),
    VersionCheckResult(Option<crate::updater::ReleaseInfo>),
    UpgradeResult(Result<String, String>),
    AdaptScanResult(anyhow::Result<Box<ProjectProfile>>),
    AdaptAnalyzeResult(anyhow::Result<AdaptReport>),
    AdaptConsolidateResult(anyhow::Result<String>),
    AdaptPlanResult(anyhow::Result<AdaptPlan>),
    AdaptScaffoldResult(anyhow::Result<ScaffoldResult>),
    AdaptMaterializeResult(anyhow::Result<MaterializeResult>),
    /// Fetched issues for a one-PR launch, with the custom prompt, the agent
    /// id, the launch flags `(produce_pr, interaction)` (#1662) and the
    /// attached image paths (#1663).
    UnifiedIssues(
        anyhow::Result<Vec<Issue>>,
        Option<String>,
        Option<String>,
        (bool, bool),
        Vec<String>,
    ),
    PullRequests(anyhow::Result<Vec<crate::provider::types::PullRequest>>),
    /// Result of `RunNetworkProbe` for the Network diagnostics screen,
    /// tagged with the probe id the command carried (#1636).
    NetworkProbed(u64, crate::tui::screens::network::ProbeResult),
    PrReviewSubmitted(anyhow::Result<()>),
    /// Result of a merge or re-run started from the PR screen. `label` names
    /// the write for the activity log.
    PrWriteFinished {
        label: &'static str,
        pr_number: u64,
        result: anyhow::Result<()>,
    },
    /// Result of `SyncPrd` (#321) — fold into the live PRD's current_state.
    PrdSyncResult(anyhow::Result<crate::prd::sync::PrdSyncResult>),
    /// Result of `SyncRoadmap` (#329) — populate the roadmap screen.
    RoadmapResult(anyhow::Result<Vec<crate::tui::screens::roadmap::RoadmapEntry>>),
    /// Result of an auto-review cycle (#327) — populate the concerns panel.
    ReviewCycleResult {
        pr_number: u64,
        result: anyhow::Result<crate::review::types::ReviewReport>,
    },
    /// Result of `FetchMilestoneHealthIssues` (#500).
    MilestoneHealthIssuesFetched(anyhow::Result<(Milestone, Vec<Issue>)>),
    /// Result of `PatchMilestoneDescription` (#500).
    MilestoneHealthPatched(anyhow::Result<crate::milestone_health::write::WriteOutcome>),
    /// Result of `FetchCiErrorReview` (#695). `Ok(log)` populates the
    /// review screen with the fetched log; `Err(reason)` records the
    /// reason and lets the user proceed without log body.
    CiErrorReviewFetched {
        pr_number: u64,
        result: Result<String, String>,
    },
    /// Result of `TuiCommand::RunTeam` (#881). `Ok(())` flips the Team
    /// Wizard to `LaunchSuccess`; `Err(reason)` flips to `LaunchFailed`
    /// with the reason rendered in the failure banner. The Err string
    /// names the first failing issue when a per-level spawn fails.
    TeamLaunchResult(Result<(), String>),
    /// `run_team` started wave `n` (0-based) (#1246). The Team Wizard's
    /// Executing step marks later waves as `waiting on wave n`.
    TeamWaveStarted(usize),
    /// One streaming event from an in-flight interaction turn (#738).
    /// Applied to the live Interaction screen.
    InteractionTurnEvent {
        issue_number: u64,
        event: crate::session::interaction::TurnEvent,
    },
    /// Result of [`TuiCommand::FetchInteractionIssue`] (#953). On `Ok` the
    /// deferred first turn is built from the real issue prompt + appendix; on
    /// `Err` the launch falls back to bare dialog text plus a warning.
    InteractionIssueFetched {
        issue_number: u64,
        seed_prompt: Option<String>,
        result: anyhow::Result<Issue>,
    },
    /// Outcome of the async worktree teardown (#941). The wipe runs under
    /// `spawn_blocking`; this event lands the result back on the UI thread,
    /// where the Interaction screen appends its success/failure `System`
    /// turn and terminates. `Err` carries the (unsanitized) error text; the
    /// screen sanitizes at ingestion.
    InteractionTeardownResult {
        issue_number: u64,
        result: Result<crate::work::wip_save::WipSave, String>,
    },
    /// The Code health scan finished (#1276).
    CodeHealthScanned(anyhow::Result<crate::sanitize::ScanResult>),
    /// A full row snapshot from Fleet board scan `scan_id` (#1275).
    FleetScanRows {
        scan_id: u64,
        rows: Vec<crate::tui::screens::fleet_board::FleetRow>,
    },
    /// Fleet board scan `scan_id` read every transcript (#1275).
    FleetScanDone {
        scan_id: u64,
    },
}

/// A merge conflict suggestion shown in the completion overlay.
#[derive(Debug, Clone)]
pub struct ConflictSuggestion {
    pub pr_number: u64,
    pub issue_number: u64,
    pub branch: String,
    pub conflicting_files: Vec<String>,
    pub message: String,
}

/// Summary data shown in the post-completion overlay.
#[derive(Debug, Clone, Default)]
pub struct CompletionSummaryData {
    pub session_count: usize,
    pub total_cost_usd: f64,
    pub sessions: Vec<CompletionSessionLine>,
    pub suggestions: Vec<ConflictSuggestion>,
    pub selected_suggestion: usize,
}

/// Per-gate failure detail shown in the completion summary overlay.
#[derive(Debug, Clone)]
pub struct GateFailureInfo {
    pub gate: String,
    pub message: String,
}

/// Per-session line in the completion summary.
#[derive(Debug, Clone)]
pub struct CompletionSessionLine {
    pub session_id: uuid::Uuid,
    pub label: String,
    pub status: SessionStatus,
    pub cost_usd: f64,
    /// Unpriced model with no agent-reported total: render `$?`, not
    /// `$0.00` (#1155, #1755).
    pub cost_unknown: bool,
    pub elapsed: String,
    pub pr_link: String,
    pub error_summary: String,
    pub gate_failures: Vec<GateFailureInfo>,
    /// Retained worktree path for FailedGates lines. Surfaces from
    /// `Session.worktree_path` so the recovery keys (`s`, `g`, `r`) can
    /// reach it without going through the activity log.
    pub worktree_path: Option<std::path::PathBuf>,
    pub issue_number: Option<u64>,
    pub model: String,
    pub agent_id: Option<String>,
}

impl CompletionSummaryData {
    pub fn has_needs_review(&self) -> bool {
        self.sessions
            .iter()
            .any(|s| s.status == SessionStatus::NeedsReview)
    }

    pub fn has_conflict_suggestions(&self) -> bool {
        !self.suggestions.is_empty()
    }

    /// True when at least one session in the summary is in `FailedGates`
    /// state. Used by the completion overlay to switch from the success
    /// modal to the recovery modal (issue #560).
    pub fn has_failed_gates(&self) -> bool {
        self.sessions
            .iter()
            .any(|s| s.status == SessionStatus::FailedGates)
    }

    /// First session line in `FailedGates` state, if any. Used by the
    /// recovery handlers (`[s]`, `[g]`, `[r]`, `[v]`) to know which
    /// worktree to act on.
    pub fn first_failed_gates_session(&self) -> Option<&CompletionSessionLine> {
        self.sessions
            .iter()
            .find(|s| s.status == SessionStatus::FailedGates)
    }
}

/// State for the on-demand session summary page ([S] keybinding).
#[derive(Debug, Clone, Default)]
pub struct SessionSummaryState {
    pub scroll_offset: u16,
    pub selected_index: usize,
    pub expanded: std::collections::HashSet<uuid::Uuid>,
}

impl SessionSummaryState {
    pub fn toggle_expand(&mut self, id: uuid::Uuid) {
        if !self.expanded.remove(&id) {
            self.expanded.insert(id);
        }
    }

    pub fn scroll_up(&mut self) {
        self.scroll_offset = self.scroll_offset.saturating_sub(1);
    }

    pub fn scroll_down(&mut self) {
        self.scroll_offset = self.scroll_offset.saturating_add(1);
    }
}

pub(crate) struct PendingHook {
    pub hook: HookPoint,
    pub ctx: HookContext,
}

// `PendingIssueCompletion` lives in the state layer (`state/types.rs`)
// because it is persisted in `MaestroState`. The architecture-layer rule
// forbids `state` from depending on `tui`, so the canonical home is the
// state layer; we re-export it here so existing TUI call sites keep
// using the `super::types::PendingIssueCompletion` path.
pub use crate::state::types::PendingIssueCompletion;

#[cfg(test)]
mod tests {
    use super::*;

    // ── NavigationStack ────────────────────────────────────────────────

    #[test]
    fn push_and_pop_returns_last() {
        let id = uuid::Uuid::new_v4();
        let mut stack = NavigationStack::default();
        stack.push(TuiMode::Dashboard);
        stack.push(TuiMode::Session {
            id,
            view: SessionView::Detail,
        });
        assert_eq!(
            stack.pop(),
            Some(TuiMode::Session {
                id,
                view: SessionView::Detail
            })
        );
    }

    #[test]
    fn pop_empty_returns_none() {
        let mut stack = NavigationStack::default();
        assert_eq!(stack.pop(), None);
    }

    #[test]
    fn max_depth_drops_oldest_when_exceeded() {
        let mut stack = NavigationStack::default();
        stack.push(TuiMode::Dashboard);
        for _ in 0..20 {
            stack.push(TuiMode::Dashboard);
        }
        assert_eq!(stack.depth(), 20);
        assert!(stack.breadcrumbs().iter().all(|m| *m == TuiMode::Dashboard));
    }

    #[test]
    fn clear_empties_stack() {
        let mut stack = NavigationStack::default();
        stack.push(TuiMode::Dashboard);
        stack.push(TuiMode::IssueBrowser);
        stack.push(TuiMode::Settings);
        stack.clear();
        assert!(stack.is_empty());
        assert_eq!(stack.depth(), 0);
    }

    #[test]
    fn breadcrumbs_returns_ordered_slice_oldest_first() {
        let id = uuid::Uuid::new_v4();
        let mut stack = NavigationStack::default();
        stack.push(TuiMode::Dashboard);
        stack.push(TuiMode::Session {
            id,
            view: SessionView::Detail,
        });
        stack.push(TuiMode::Settings);
        let crumbs = stack.breadcrumbs();
        assert_eq!(crumbs[0], TuiMode::Dashboard);
        assert_eq!(
            crumbs[1],
            TuiMode::Session {
                id,
                view: SessionView::Detail
            }
        );
        assert_eq!(crumbs[2], TuiMode::Settings);
    }

    #[test]
    fn depth_tracks_size_after_push_and_pop() {
        let mut stack = NavigationStack::default();
        stack.push(TuiMode::Dashboard);
        stack.push(TuiMode::Dashboard);
        stack.push(TuiMode::Settings);
        assert_eq!(stack.depth(), 3);
        let _ = stack.pop();
        assert_eq!(stack.depth(), 2);
    }

    #[test]
    fn default_has_20_max_depth() {
        let stack = NavigationStack::default();
        assert_eq!(stack.max_depth, 20);
    }

    #[test]
    fn peek_returns_last_without_removing() {
        let id = uuid::Uuid::new_v4();
        let mut stack = NavigationStack::default();
        stack.push(TuiMode::Dashboard);
        stack.push(TuiMode::Session {
            id,
            view: SessionView::Detail,
        });
        assert_eq!(
            stack.peek(),
            Some(&TuiMode::Session {
                id,
                view: SessionView::Detail
            })
        );
        assert_eq!(
            stack.peek(),
            Some(&TuiMode::Session {
                id,
                view: SessionView::Detail
            })
        );
        assert_eq!(stack.depth(), 2);
    }

    // ── TuiMode::breadcrumb_label ───────────────────────────────────────

    #[test]
    fn all_variants_return_non_empty_breadcrumb_label() {
        let id = uuid::Uuid::new_v4();
        let variants: &[TuiMode] = &[
            TuiMode::Dashboard,
            TuiMode::IssueBrowser,
            TuiMode::MilestoneView,
            TuiMode::DependencyGraph,
            TuiMode::Settings,
            TuiMode::PromptInput,
            TuiMode::Interaction,
            TuiMode::SessionSwitcher,
            TuiMode::AdaptWizard,
            TuiMode::PrReview,
            TuiMode::ReleaseNotes,
            TuiMode::Network,
            TuiMode::CompletionSummary,
            TuiMode::ContinuousPause,
            TuiMode::QueueConfirmation,
            TuiMode::QueueExecution,
            TuiMode::HollowRetry,
            TuiMode::Sanitize,
            TuiMode::SessionSummary,
            TuiMode::ConfirmExit,
            TuiMode::Session {
                id,
                view: SessionView::Detail,
            },
            TuiMode::Session {
                id,
                view: SessionView::Output,
            },
            TuiMode::Session {
                id,
                view: SessionView::Log,
            },
            TuiMode::ConfirmKill(id),
            TuiMode::BudgetPreSpawn { session_id: id },
            TuiMode::AdoptPicker,
            TuiMode::FleetBoard,
        ];
        for mode in variants {
            let label = mode.breadcrumb_label();
            assert!(
                !label.is_empty(),
                "breadcrumb_label() returned empty string for {:?}",
                mode
            );
        }
    }

    // ── Issue #560: failed-gates helpers on CompletionSummaryData ────────

    fn line_with_status(
        id: u128,
        status: crate::session::types::SessionStatus,
    ) -> CompletionSessionLine {
        CompletionSessionLine {
            session_id: uuid::Uuid::from_u128(id),
            label: format!("#{}", id),
            status,
            cost_usd: 0.0,
            cost_unknown: false,
            elapsed: "0s".to_string(),
            pr_link: String::new(),
            error_summary: String::new(),
            gate_failures: vec![],
            worktree_path: None,
            issue_number: Some(id as u64),
            model: "opus".to_string(),
            agent_id: None,
        }
    }

    #[test]
    fn completion_summary_has_failed_gates_returns_false_when_no_failed_gates_session() {
        let data = CompletionSummaryData {
            sessions: vec![line_with_status(
                1,
                crate::session::types::SessionStatus::Completed,
            )],
            total_cost_usd: 0.0,
            session_count: 1,
            suggestions: vec![],
            selected_suggestion: 0,
        };
        assert!(!data.has_failed_gates());
    }

    #[test]
    fn completion_summary_has_failed_gates_returns_true_when_any_session_is_failed_gates() {
        let data = CompletionSummaryData {
            sessions: vec![
                line_with_status(1, crate::session::types::SessionStatus::Completed),
                line_with_status(2, crate::session::types::SessionStatus::FailedGates),
            ],
            total_cost_usd: 0.0,
            session_count: 2,
            suggestions: vec![],
            selected_suggestion: 0,
        };
        assert!(data.has_failed_gates());
    }

    #[test]
    fn completion_summary_first_failed_gates_session_returns_none_when_all_pass() {
        let data = CompletionSummaryData {
            sessions: vec![line_with_status(
                1,
                crate::session::types::SessionStatus::Completed,
            )],
            total_cost_usd: 0.0,
            session_count: 1,
            suggestions: vec![],
            selected_suggestion: 0,
        };
        assert!(data.first_failed_gates_session().is_none());
    }

    #[test]
    fn completion_summary_first_failed_gates_session_returns_correct_line() {
        let data = CompletionSummaryData {
            sessions: vec![
                line_with_status(1, crate::session::types::SessionStatus::Completed),
                line_with_status(2, crate::session::types::SessionStatus::FailedGates),
            ],
            total_cost_usd: 0.0,
            session_count: 2,
            suggestions: vec![],
            selected_suggestion: 0,
        };
        let result = data.first_failed_gates_session();
        assert!(result.is_some());
        assert_eq!(result.unwrap().session_id, uuid::Uuid::from_u128(2));
    }

    /// #1288: every session view pushes and pops through the nav stack
    /// unchanged.
    #[test]
    fn session_views_round_trip_the_nav_stack() {
        let id = uuid::Uuid::new_v4();
        let mut stack = NavigationStack::default();
        for (view, _, _) in SessionView::ALL {
            stack.push(TuiMode::Session { id, view });
            assert_eq!(stack.pop(), Some(TuiMode::Session { id, view }));
        }
        let keys: String = SessionView::ALL.iter().map(|(_, k, _)| *k).collect();
        assert_eq!(keys, "dflve", "strip order");
        for (view, key, _) in SessionView::ALL {
            assert_eq!(SessionView::for_key(key), Some(view));
        }
    }
}

#[cfg(test)]
mod session_summary_migrated_tests {
    #[test]
    fn session_summary_toggle_expand_adds_id() {
        let mut state = crate::tui::app::types::SessionSummaryState::default();
        let id = uuid::Uuid::new_v4();
        state.toggle_expand(id);
        assert!(state.expanded.contains(&id));
    }

    #[test]
    fn session_summary_toggle_expand_removes_id_on_second_call() {
        let mut state = crate::tui::app::types::SessionSummaryState::default();
        let id = uuid::Uuid::new_v4();
        state.toggle_expand(id);
        state.toggle_expand(id);
        assert!(!state.expanded.contains(&id));
    }

    #[test]
    fn session_summary_toggle_expand_two_ids_independent() {
        let mut state = crate::tui::app::types::SessionSummaryState::default();
        let id_a = uuid::Uuid::new_v4();
        let id_b = uuid::Uuid::new_v4();
        state.toggle_expand(id_a);
        state.toggle_expand(id_b);
        state.toggle_expand(id_a);
        assert!(!state.expanded.contains(&id_a));
        assert!(state.expanded.contains(&id_b));
    }

    #[test]
    fn session_summary_scroll_down_increments_offset() {
        let mut state = crate::tui::app::types::SessionSummaryState::default();
        assert_eq!(state.scroll_offset, 0);
        state.scroll_down();
        assert_eq!(state.scroll_offset, 1);
        state.scroll_down();
        assert_eq!(state.scroll_offset, 2);
    }

    #[test]
    fn session_summary_scroll_up_decrements_offset() {
        let mut state = crate::tui::app::types::SessionSummaryState::default();
        state.scroll_down();
        state.scroll_down();
        state.scroll_up();
        assert_eq!(state.scroll_offset, 1);
    }

    #[test]
    fn session_summary_scroll_up_does_not_underflow() {
        let mut state = crate::tui::app::types::SessionSummaryState::default();
        state.scroll_up();
        assert_eq!(state.scroll_offset, 0);
    }

    #[test]
    fn tui_mode_session_summary_variant_exists() {
        let mode = crate::tui::app::types::TuiMode::SessionSummary;
        assert!(matches!(
            mode,
            crate::tui::app::types::TuiMode::SessionSummary
        ));
    }
}
