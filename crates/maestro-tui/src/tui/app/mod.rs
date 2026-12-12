mod attention;
pub(crate) use attention::write_exit_title;
mod auto_pr;
mod auto_pr_apply;
mod auto_pr_phase;
#[cfg(test)]
mod auto_pr_tests;
mod budget;
mod burn_rate;
mod bypass;
mod ci_error_review;
mod ci_polling;
mod claim_conflicts;
pub(crate) mod clipboard_action;
mod code_health;
mod completion_apply;
mod completion_git;
mod completion_job;
mod completion_pipeline;
mod completion_summary;
mod context_overflow;
mod copy_input;
pub(crate) mod data_handler;
mod event_handler;
mod gate_retry;
mod gh_auth;
pub(crate) mod helpers;
mod interaction_pipeline;
#[cfg(test)]
#[path = "interaction_pipeline_guard_tests.rs"]
mod interaction_pipeline_guard_tests;
#[cfg(test)]
#[path = "interaction_pipeline_provider_tests.rs"]
mod interaction_pipeline_provider_tests;
#[cfg(test)]
#[path = "interaction_pipeline_tests.rs"]
mod interaction_pipeline_tests;
mod interaction_queue;
#[cfg(test)]
#[path = "interaction_queue_tests.rs"]
mod interaction_queue_tests;
mod interaction_turn_fold;
#[cfg(test)]
#[path = "interaction_turn_tests.rs"]
mod interaction_turn_tests;
mod issue_completion;
mod kill_confirm;
pub(crate) mod mission;
mod pipeline_marks;
mod plugins;
pub(crate) mod pr_retry;
mod pushup_marker;
pub(crate) mod quota_refresh;
mod review;
mod session_lifecycle;
mod session_pause;
mod session_spawners;
mod settings_actions;
mod spawn_report;
pub(crate) mod toasts;
pub mod types;
mod upgrade_queue;
mod wip_notices;
pub mod work_assigner;

pub use types::*;

use crate::budget::BudgetEnforcer;
use crate::budget::projector::BudgetProjector;
use crate::config::Config;
use crate::continuous::ContinuousModeState;
use crate::mascot::MascotAnimator;
use crate::mascot::animator::SystemClock;
use crate::models::ModelRouter;
use crate::notifications::desktop::{DesktopNotifier, OsascriptNotifier};
use crate::notifications::dispatcher::NotificationDispatcher;
use crate::plugins::runner::PluginRunner;
use crate::provider::github::client::RepoProvider;
use crate::session::context_monitor::{ContextMonitor, ProductionContextMonitor};
use crate::session::fork::ForkPolicy;
use crate::session::health::{HealthCheck, HealthMonitor};
use crate::session::logger::SessionLogger;
use crate::session::manager::SessionEvent;
use crate::session::pool::SessionPool;
use crate::session::types::Session;
use crate::session::worktree::WorktreeManager;
use crate::state::progress::ProgressTracker;
use crate::state::store::StateStore;
use crate::state::types::MaestroState;
use crate::tui::activity_log::{ActivityLog, LogLevel};
use crate::tui::app::work_assigner::WorkAssignmentService;
use crate::tui::panels::PanelView;
use crate::tui::theme::Theme;
use chrono::Utc;
pub use ci_polling::{CiPoller, RunLedgers};
use std::time::Instant;
use tokio::sync::mpsc;

/// Single source of truth for the "GitHub auth missing — recover" hint.
/// Reused at every site that tells the user what to do once `gh auth
/// login` finishes. Without this, the same advice ships in multiple
/// phrasings and drifts over time.
pub(crate) const AUTH_RECOVERY_HINT: &str =
    "Run `gh auth login`, then press ⏎ twice on the PR row in Dashboard to retry.";

fn default_enabled_agent_id(config: &Config) -> String {
    let ids = crate::agent_provider_map::enabled_agent_ids(config);
    if ids.iter().any(|id| id == &config.agents.default) {
        config.agents.default.clone()
    } else {
        ids.into_iter()
            .next()
            .unwrap_or_else(|| "claude".to_string())
    }
}

pub struct App {
    pub pool: SessionPool,
    pub activity_log: ActivityLog,
    pub panel_view: PanelView,
    pub state: MaestroState,
    pub store: StateStore,
    pub turboquant_adapter: Option<std::sync::Arc<crate::turboquant::adapter::TurboQuantAdapter>>,
    pub running: bool,
    pub total_cost: f64,
    pub start_time: chrono::DateTime<chrono::Utc>,
    pub event_rx: mpsc::UnboundedReceiver<SessionEvent>,
    pub work_assignment_service: Option<WorkAssignmentService>,
    pub github_client: Option<std::sync::Arc<dyn RepoProvider>>,
    pub config: Option<Config>,
    pub config_path: Option<std::path::PathBuf>,
    pub(crate) pending_issue_completions: Vec<PendingIssueCompletion>,
    pub(crate) pending_hooks: Vec<PendingHook>,
    pub health_monitor: Box<dyn HealthCheck>,
    /// Gate runner used by `App::retry_completion_gates` ([g] on the
    /// failed-gates recovery modal — issue #560). Production wires
    /// `GateRunner`; tests inject `CapturingGateRunner` via
    /// `with_gate_runner`. Kept on `App` instead of a free function so
    /// the `[g]` keybinding handler has a stable injection point.
    pub gate_runner: Box<dyn crate::gates::runner::GateCheck>,
    pub budget_enforcer: Option<BudgetEnforcer>,
    /// Per-session next-turn cost projection for the pre-spawn gate
    /// (#776/#850). `None` by default — when absent OR when
    /// `budget_enforcer` is also absent, the gate is a no-op (Allow).
    /// Production wires `DefaultBudgetProjector` from config via
    /// `install_budget` (#1243); tests may inject `FakeBudgetProjector`
    /// via `with_budget_projector`.
    pub budget_projector: Option<Box<dyn BudgetProjector>>,
    /// Session ids for which the pre-spawn gate (#776/#850) has been
    /// dismissed by the user (modal `S`, #1276). The next spawn
    /// attempt for these ids bypasses the gate. Cleared lazily as
    /// sessions transition to terminal states.
    pub(crate) budget_skip_once: std::collections::HashSet<uuid::Uuid>,
    /// The session parked at the budget gate when `b` opened Settings
    /// (#1276): leaving Settings by any route brings the gate back.
    pub(crate) budget_gate_return: Option<uuid::Uuid>,
    pub model_router: Option<ModelRouter>,
    pub progress_tracker: ProgressTracker,
    pub notifications: NotificationDispatcher,
    pub tui_mode: TuiMode,
    /// Navigation back-stack for consistent [Esc] behavior.
    pub nav_stack: NavigationStack,
    pub session_logger: SessionLogger,
    pub ci_poller: CiPoller,
    pub(crate) last_work_tick: Instant,
    pub plugin_runner: Option<PluginRunner>,
    /// Workspace trust gate (#1045): false when the repo config declares
    /// executable-bearing keys and the user has not trusted this workspace.
    /// Config-supplied commands (plugins, gates, review, agent spawn) are
    /// skipped while false; built-in defaults keep working.
    pub workspace_trusted: bool,
    pub help_state: Option<crate::tui::help::HelpOverlayState>,
    /// The open ⌃K command palette (#1255).
    pub palette: Option<crate::tui::ds::palette::PaletteState>,
    pub cached_mode_km: Option<crate::tui::navigation::keymap::ModeKeyMap>,
    pub cached_mode_km_key: (TuiMode, Option<crate::session::types::SessionStatus>, bool),
    pub context_monitor: Box<dyn ContextMonitor>,
    pub fork_policy: Option<ForkPolicy>,
    pub screen_state: ScreenState,
    pub session_config: crate::tui::app::types::SessionConfig,
    /// Agent id selected for newly launched TUI sessions.
    pub selected_agent_id: String,
    pub pending_commands: Vec<TuiCommand>,
    pub pending_session_launches: Vec<Session>,
    pub data_tx: mpsc::UnboundedSender<TuiDataEvent>,
    pub data_rx: mpsc::UnboundedReceiver<TuiDataEvent>,
    pub theme: Theme,
    pub preview_theme: Option<Theme>,
    pub once_mode: bool,
    pub completion_summary: Option<CompletionSummaryData>,
    pub continuous_mode: Option<ContinuousModeState>,
    pub upgrade_state: crate::updater::UpgradeState,
    pub spinner_tick: usize,
    /// Wall-clock time for this frame. The run loop sets it before each draw.
    pub now: chrono::DateTime<Utc>,
    pub completion_summary_dismissed: bool,
    /// Snapshot of `pool.total_count()` taken when the modal was dismissed.
    /// The gate at `tui::mod::run` clears `completion_summary_dismissed`
    /// automatically once `pool.total_count()` exceeds this value — i.e. a
    /// new session has entered the pool since the last dismiss. Fixes #865
    /// (modal silenced after first dismiss for subsequent sessions).
    pub completion_summary_baseline_total: usize,
    pub gh_auth_ok: bool,
    /// One `gh auth status` check, run before a PR action is refused (#1241).
    pub(crate) gh_auth_probe: gh_auth::GhAuthProbe,
    /// The Network diagnostics probe (#1610). Runs on the blocking pool
    /// after `TuiCommand::RunNetworkProbe`; tests get `NoProbe`.
    pub(crate) network_probe: std::sync::Arc<dyn crate::tui::screens::network::NetworkProbe>,
    /// Id of the last Network probe started. Bumped each time the screen
    /// opens, so an earlier probe's result can be dropped (#1636).
    pub(crate) network_probe_seq: u64,
    pub pending_prs: Vec<crate::provider::github::types::PendingPr>,
    pub flags: crate::flags::store::FeatureFlags,
    pub queue_executor: Option<crate::work::executor::QueueExecutor>,
    pub queue_launch_configs: Option<Vec<crate::tui::screens::SessionConfig>>,
    pub prompt_history: crate::state::prompt_history::PromptHistoryStore,
    /// Run prompt text kept when the screen is left with `Esc` (#1271);
    /// the next visit restores it.
    pub(crate) prompt_draft: String,
    pub tool_start_times: std::collections::HashMap<uuid::Uuid, (String, Instant)>,
    pub no_splash: bool,
    /// No saved state when maestro started (#1279): Home shows the logo.
    pub first_run: bool,
    /// What Home's What's new card shows (#1279).
    pub whats_new: crate::tui::screens::home::mission::WhatsNew,
    pub show_mascot: bool,
    pub mascot_style: crate::mascot::MascotStyle,
    pub mascot_animator: MascotAnimator,
    pub session_ui_state: std::collections::HashMap<uuid::Uuid, SessionUiState>,
    pub log_viewer_scroll: u16,
    pub log_viewer_cache: crate::tui::log_viewer::LogViewerCache,
    /// State for the per-agent call-log viewer (#868). Reset on every
    /// `L`-chord entry so the cursor starts at the top of the most recent
    /// session's log.
    pub call_log_state: crate::tui::call_log::state::CallLogState,
    pub session_summary_state: Option<crate::tui::app::types::SessionSummaryState>,
    pub show_activity_log: bool,
    /// Marquee animation state for the top status bar (#417). Scrolls
    /// when the assembled spans exceed the viewport width.
    pub status_bar_marquee: crate::tui::marquee::MarqueeState,
    /// Cheap content fingerprint (total span char width) used to reset
    /// `status_bar_marquee` when the bar's identity changes (breadcrumb
    /// depth, agent count, TQ toggle, …).
    pub status_bar_marquee_fingerprint: usize,
    pub resource_monitor: Box<dyn crate::system::monitor::ResourceMonitor>,
    /// Bypass mode (#328): when true, the session pool runs Claude with
    /// `bypassPermissions` and review corrections auto-apply. Source-of-truth
    /// for the indicator widget and the CONFIRM-typing warning gate.
    pub bypass_active: bool,
    /// One-shot per session: have we already shown the full-screen warning?
    pub bypass_warning_acknowledged: bool,
    /// Live PRD (#321) loaded from `.maestro/prd.toml`; lazily populated by
    /// the PRD screen on first entry.
    pub prd: Option<crate::prd::model::Prd>,
    /// Last completed `/review` cycle (#327). Populated by data_handler;
    /// consumed by the PR-review screen on next render.
    pub pending_review_report: Option<crate::review::types::ReviewReport>,
    /// Cursor into `pending_review_report.concerns` for the panel UI.
    pub concerns_cursor: usize,
    /// PRD sources discovered during the last sync. Surfaced via the
    /// `[o]` Explore key on the PRD screen.
    pub prd_candidates: Vec<crate::prd::discover::DiscoveredPrd>,
    /// Pre-parsed `IngestedPrd` for each candidate (1:1 with
    /// `prd_candidates`). Populated once when candidates land so the
    /// explore renderer doesn't re-parse the markdown on every frame.
    pub prd_candidate_parsed: Vec<crate::prd::ingest::IngestedPrd>,
    /// Whether the PRD screen is currently showing the explore panel.
    pub prd_show_explore: bool,
    /// Cursor into `prd_candidates` while the explore panel is open.
    pub prd_explore_cursor: usize,
    /// Reads/writes `.claude/settings.json` for the caveman_mode toggle (#490).
    /// `None` when not yet wired (pre-`with_settings_store` or in tests).
    pub settings_store: Option<Box<dyn crate::settings::SettingsStore + Send>>,
    /// System clipboard adapter for the `c` Copy keybinding. Tests
    /// inject a `MockClipboard` via `with_clipboard`.
    pub(crate) clipboard: Box<dyn crate::tui::clipboard::Clipboard>,
    /// Shell launcher for the `[s] Shell into worktree` recovery key on
    /// the failed-gates modal (#560). Production wires `OsShellLauncher`;
    /// tests inject `CapturingShellLauncher` via `with_shell_launcher`.
    pub(crate) shell_launcher: Box<dyn crate::tui::shell_launcher::ShellLauncher>,
    /// Transient (~2 s) banner shown after a copy action.
    pub(crate) copy_toast: Option<crate::tui::app::clipboard_action::CopyToast>,
    /// `ds::toast` queue (#1254): one visible toast, errors wait their turn.
    pub(crate) toasts: crate::tui::ds::toast::ToastQueue<toasts::ToastUndo>,
    /// The startup untracked-dir notice (#1563); `Esc` on it records its dirs.
    pub(crate) startup_orphans: Option<crate::setup::StartupOrphans>,
    /// The visible file-conflict toast and what its `p` / `⏎` act on (#1292).
    pub(crate) conflict_prompts: Vec<crate::tui::agent_graph::conflict_toast::ConflictPrompt>,
    /// Desktop notification dispatcher. Production wires `OsascriptNotifier`;
    /// tests inject `FakeNotifier` via `with_desktop_notifier`.
    pub(crate) desktop_notifier: std::sync::Arc<dyn DesktopNotifier>,
    /// Issue numbers for which auto-PR creation has already been attempted
    /// in this process. Closes the in-process double-fire path of #514's
    /// AC7.
    ///
    /// Idempotency is dual-layer:
    /// - **In-process** (this set): blocks the same App tick / duplicate
    ///   `Completed` event from firing `create_pr` twice in one run.
    /// - **Cross-restart** (the `list_prs_for_branch` preflight in
    ///   `auto_pr::run_auto_pr`): blocks a second run from creating a
    ///   duplicate after a crash that lost the in-memory state.
    ///
    /// Both windows are needed; neither alone closes the gap. The set is
    /// not persisted because the preflight covers the cross-restart case
    /// at the GitHub layer (the only authority that ultimately matters).
    /// Memory growth is bounded by `usize` issue numbers per maestro run
    /// (8 bytes each); single-user, dozens-of-sessions threat model.
    /// `Arc<Mutex>` since #1153: the completion job's `pr_phase` performs
    /// the check-and-insert on a worker task.
    pub(crate) attempted_pr_issue_numbers:
        std::sync::Arc<std::sync::Mutex<std::collections::HashSet<u64>>>,
    /// Git operations adapter (#520). Production wires `CliGitOps`;
    /// tests inject `MockGitOps` via `with_git_ops`. Used by the auto-PR
    /// pipeline's zero-commit gate. `Arc` since #1153: the completion
    /// job clones it into the worker task.
    pub(crate) git_ops: std::sync::Arc<dyn crate::git::GitOps>,
    /// Finished #1153 completion jobs awaiting their apply tick. The
    /// job task pushes its `CompletionJobOutcome` here;
    /// `check_completions` drains and applies it on the render loop.
    completion_jobs: std::sync::Arc<std::sync::Mutex<Vec<completion_job::CompletionJobOutcome>>>,
    /// Completions dispatched to a #1153 job whose outcome is not yet
    /// applied. Persisted with `pending_issue_completions` (#514) and
    /// keeps `all_done()` false so `--once` / continuous mode never
    /// exit or advance while a push or PR is still running.
    pub(crate) completions_in_flight: Vec<PendingIssueCompletion>,
    /// #1816: sessions a confirmed Kill stopped. Completion jobs read it
    /// before the gates and before the push. Memory only, never saved.
    completion_kills: std::sync::Arc<std::sync::Mutex<std::collections::HashSet<uuid::Uuid>>>,
    /// Override for `$HOME` in tests. Production reads `std::env::var("HOME")`.
    /// Used by `pushup_marker` to find `~/.maestro/last-pr-created`.
    pub(crate) home_dir_override: Option<std::path::PathBuf>,
    /// Last-seen mtime of `~/.maestro/last-pr-created`. Prevents re-firing
    /// `TuiCommand::PrCreated` on every tick when the marker hasn't moved.
    pub(crate) last_pr_marker_mtime: Option<std::time::SystemTime>,
    /// Number of MiniMax spawns that bypassed the 5h quota refusal via
    /// `--force-quota` since the App started (#845). Updated by the event
    /// handler when it sees a `StreamEvent::Warning { code: "quota_forced" }`.
    /// Read by the home-screen stats bar to surface a "QUOTA: forced N"
    /// badge once the count is non-zero.
    pub minimax_forced_count_5h: u32,
    /// MiniMax 5h sliding-window quota tracker (#769). Wired by the
    /// dashboard command before App starts so the token dashboard's
    /// Quota column renders live data via `MinimaxQuotaSnapshots`
    /// instead of the `NoQuotaSnapshots` placeholder. Best-effort —
    /// stays `None` if the quota file cannot be opened.
    pub minimax_quota: Option<std::sync::Arc<crate::agent_provider::minimax::quota::MinimaxQuota>>,
    /// Live provider quota windows, routing and alerts (#1065). Off by default.
    pub quota: quota_refresh::QuotaRefresh,
    pub burn_rate: burn_rate::BurnRing,
    /// Last terminal title written (`(n) maestro`), so it is only
    /// re-sent when the Needs-you count changes (#1259).
    last_terminal_title: Option<String>,
}

impl App {
    pub fn new(
        store: StateStore,
        max_concurrent: usize,
        worktree_mgr: Box<dyn WorktreeManager + Send>,
        permission_mode: String,
        allowed_tools: Vec<String>,
    ) -> Self {
        let (event_tx, event_rx) = mpsc::unbounded_channel();
        let (data_tx, data_rx) = mpsc::unbounded_channel();
        let (mut state, state_load_error) = match store.load() {
            Ok(state) => (state, None),
            Err(e) => (MaestroState::default(), Some(e.to_string())),
        };
        // Restore the persisted aggregate cost so the top-bar `$X/Y`
        // reading survives a maestro restart. The state file already
        // carries `total_cost_usd` AND the `sessions` array with each
        // session's `cost_usd`; we sync the cached field to the sum so
        // both halves of the on-disk record agree before App reads it
        // (defends against older state files that may have a stale
        // `total_cost_usd` value). 2026-05-23 fix.
        state.update_total_cost();
        let restored_total_cost = state.total_cost_usd;
        let mut pool = SessionPool::new(max_concurrent, worktree_mgr, event_tx);
        pool.set_permission_mode(permission_mode.clone());
        pool.set_allowed_tools(allowed_tools.clone());
        let session_config = crate::tui::app::types::SessionConfig::new(
            max_concurrent,
            permission_mode,
            allowed_tools,
        );
        // Recover any pending completions persisted from a prior run so the
        // auto-PR work is retried on next tick (#514). The AC4 preflight
        // (PR-already-exists check) prevents double-firing when the prior
        // run actually succeeded but crashed before clearing the entry.
        // #1816: a completion whose session was killed is dropped, never run.
        let (killed_completions, recovered_completions): (Vec<_>, Vec<_>) =
            (state.pending_completions.iter().cloned()).partition(|c| c.killed_by_user);
        // Recover the pending-PR retry queue from prior run so the Dashboard PR-row retry
        // (#521) can resurrect them after a maestro restart. The schema has
        // always supported this; only the rehydration was missing.
        // Apply PENDING_PRS_REHYDRATE_CAP defensively: a corrupt or
        // maliciously-crafted state file with millions of entries would
        // otherwise OOM App::new.
        let original_pending_prs_count = state.pending_prs.len();
        let mut recovered_prs = state.pending_prs.clone();
        let pending_prs_truncated =
            original_pending_prs_count > crate::provider::github::types::PENDING_PRS_REHYDRATE_CAP;
        if pending_prs_truncated {
            recovered_prs.truncate(crate::provider::github::types::PENDING_PRS_REHYDRATE_CAP);
        }
        let recovered_prs_count = recovered_prs.len();
        let mut app = Self {
            pool,
            activity_log: ActivityLog::new(500),
            panel_view: PanelView::new(),
            state,
            store,
            turboquant_adapter: None,
            running: true,
            total_cost: restored_total_cost,
            start_time: Utc::now(),
            event_rx,
            work_assignment_service: None,
            github_client: None,
            config: None,
            config_path: None,
            pending_issue_completions: recovered_completions,
            pending_hooks: Vec::new(),
            health_monitor: Box::new(HealthMonitor::new()),
            gate_runner: Box::new(crate::gates::runner::GateRunner),
            budget_enforcer: None,
            budget_projector: None,
            budget_skip_once: std::collections::HashSet::new(),
            budget_gate_return: None,
            model_router: None,
            progress_tracker: ProgressTracker::new(),
            notifications: NotificationDispatcher::new(false),
            tui_mode: TuiMode::Dashboard,
            nav_stack: NavigationStack::default(),
            session_logger: SessionLogger::new(SessionLogger::default_dir()),
            ci_poller: CiPoller::default(),
            last_work_tick: Instant::now(),
            plugin_runner: None,
            workspace_trusted: true,
            help_state: None,
            palette: None,
            cached_mode_km: None,
            cached_mode_km_key: (TuiMode::Dashboard, None, false),
            context_monitor: Box::new(ProductionContextMonitor::new()),
            fork_policy: None,
            screen_state: ScreenState::default(),
            session_config,
            selected_agent_id: "claude".to_string(),
            pending_commands: Vec::new(),
            pending_session_launches: Vec::new(),
            data_tx,
            data_rx,
            theme: Theme::default(),
            preview_theme: None,
            once_mode: false,
            completion_summary: None,
            continuous_mode: None,
            upgrade_state: crate::updater::UpgradeState::Hidden,
            spinner_tick: 0,
            now: Utc::now(),
            completion_summary_dismissed: false,
            completion_summary_baseline_total: 0,
            gh_auth_ok: true,
            gh_auth_probe: gh_auth::default_gh_auth_probe(),
            network_probe: crate::tui::screens::network::default_probe(),
            network_probe_seq: 0,
            pending_prs: recovered_prs,
            flags: crate::flags::store::FeatureFlags::default(),
            queue_executor: None,
            queue_launch_configs: None,
            prompt_history: crate::state::prompt_history::PromptHistoryStore::new(
                crate::state::prompt_history::PromptHistoryStore::default_path(),
                crate::config::default_max_prompt_history(),
            ),
            prompt_draft: String::new(),
            no_splash: false,
            first_run: false,
            whats_new: crate::tui::screens::home::mission::WhatsNew::installed(),
            show_mascot: true,
            mascot_style: crate::mascot::MascotStyle::default(),
            mascot_animator: MascotAnimator::new(&SystemClock),
            tool_start_times: std::collections::HashMap::new(),
            session_ui_state: std::collections::HashMap::new(),
            log_viewer_scroll: 0,
            log_viewer_cache: crate::tui::log_viewer::LogViewerCache::default(),
            call_log_state: crate::tui::call_log::state::CallLogState::default(),
            session_summary_state: None,
            show_activity_log: true,
            resource_monitor: Box::new(crate::system::SysInfoMonitor::new(1000)),
            status_bar_marquee: crate::tui::marquee::MarqueeState::new(),
            status_bar_marquee_fingerprint: 0,
            bypass_active: false,
            bypass_warning_acknowledged: false,
            prd: None,
            pending_review_report: None,
            concerns_cursor: 0,
            prd_candidates: Vec::new(),
            prd_candidate_parsed: Vec::new(),
            prd_show_explore: false,
            prd_explore_cursor: 0,
            settings_store: None,
            clipboard: Box::new(crate::tui::clipboard::SystemClipboard),
            shell_launcher: Box::new(crate::tui::shell_launcher::OsShellLauncher),
            copy_toast: None,
            toasts: Default::default(),
            startup_orphans: None,
            conflict_prompts: Vec::new(),
            desktop_notifier: std::sync::Arc::new(OsascriptNotifier::new(false)),
            attempted_pr_issue_numbers: std::sync::Arc::new(std::sync::Mutex::new(
                std::collections::HashSet::new(),
            )),
            git_ops: std::sync::Arc::new(crate::git::CliGitOps),
            completion_jobs: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
            completions_in_flight: Vec::new(),
            completion_kills: Default::default(),
            home_dir_override: None,
            last_pr_marker_mtime: None,
            minimax_forced_count_5h: 0,
            minimax_quota: None,
            quota: quota_refresh::QuotaRefresh::default(),
            burn_rate: burn_rate::BurnRing::default(),
            last_terminal_title: None,
        };
        if let Some(error) = state_load_error {
            app.activity_log.push_simple(
                "State".into(),
                format!("Failed to load persisted state: {}", error),
                LogLevel::Error,
            );
            app.notifications.notify(
                crate::notifications::types::InterruptLevel::Critical,
                "State load failed",
                &error,
            );
        }
        if !killed_completions.is_empty() {
            let issues: Vec<String> = (killed_completions.iter())
                .map(|c| format!("#{}", c.issue_number))
                .collect();
            app.activity_log.push_simple(
                "SYSTEM".into(),
                format!(
                    "Dropped the saved completion of {}: its session was killed before the restart",
                    issues.join(", ")
                ),
                LogLevel::Warn,
            );
        }
        if pending_prs_truncated {
            app.activity_log.push_simple(
                "#orphan-prs".into(),
                format!(
                    "Truncated pending_prs from {} to {} on rehydrate — state file may be corrupt; excess entries dropped to protect process memory",
                    original_pending_prs_count,
                    crate::provider::github::types::PENDING_PRS_REHYDRATE_CAP,
                ),
                LogLevel::Warn,
            );
        }
        if recovered_prs_count > 0 {
            // List the actual issue numbers so the user knows which panels
            // to act on with the Dashboard PR-row retry, instead of guessing across
            // the whole pool.
            // #1844: each entry with the keys its row offers, the same
            // words the row and the Write to GitHub panel use.
            let issue_list: Vec<String> = app
                .pending_prs
                .iter()
                .map(|p| format!("#{} ({})", p.issue_number, pr_retry::pending_pr_keys(p)))
                .collect();
            app.activity_log.push_simple(
                "#orphan-prs".into(),
                format!(
                    "{} pending PR(s) restored from previous run: {} — open Dashboard (2) and select its PR pipeline row",
                    recovered_prs_count,
                    issue_list.join(", ")
                ),
                LogLevel::Warn,
            );
        }
        app
    }

    /// Builder for tests: swap the production git ops adapter for a fake.
    #[cfg(test)]
    pub(crate) fn with_git_ops(mut self, git_ops: Box<dyn crate::git::GitOps>) -> Self {
        self.git_ops = std::sync::Arc::from(git_ops);
        self
    }

    /// Builder for tests: override the `$HOME` lookup so the marker
    /// watcher reads from a tempdir instead of the real home.
    #[cfg(test)]
    pub(crate) fn with_home_dir(mut self, home: std::path::PathBuf) -> Self {
        self.home_dir_override = Some(home);
        self
    }

    /// Builder for tests: swap the system clipboard for a fake.
    #[cfg(test)]
    pub(crate) fn with_clipboard(
        mut self,
        clipboard: Box<dyn crate::tui::clipboard::Clipboard>,
    ) -> Self {
        self.clipboard = clipboard;
        self
    }

    /// Builder for tests: swap the shell launcher for a `CapturingShellLauncher`.
    #[cfg(test)]
    pub(crate) fn with_shell_launcher(
        mut self,
        launcher: Box<dyn crate::tui::shell_launcher::ShellLauncher>,
    ) -> Self {
        self.shell_launcher = launcher;
        self
    }

    /// Builder for tests: swap the gate runner for a fake.
    #[cfg(test)]
    pub(crate) fn with_gate_runner(
        mut self,
        runner: Box<dyn crate::gates::runner::GateCheck>,
    ) -> Self {
        self.gate_runner = runner;
        self
    }

    /// Builder: inject a budget projector for the pre-spawn gate (#776/#850).
    /// Production wires `DefaultBudgetProjector` from config via
    /// `install_budget` (#1243); tests inject `FakeBudgetProjector`.
    /// Default is `None` (gate is no-op).
    pub fn with_budget_projector(mut self, projector: Box<dyn BudgetProjector>) -> Self {
        self.budget_projector = Some(projector);
        self
    }

    /// Builder: wire a `MinimaxQuota` shared across the dashboard render
    /// and (where applicable) the provider that records spawns (#769).
    /// Production opens this once from `~/.maestro/minimax-quota.json`
    /// and clones the `Arc` to the App; tests inject a temp-dir quota.
    pub fn with_minimax_quota(
        mut self,
        quota: std::sync::Arc<crate::agent_provider::minimax::quota::MinimaxQuota>,
    ) -> Self {
        self.minimax_quota = Some(quota);
        self
    }

    /// Builder for tests: swap the desktop notifier for a fake.
    #[cfg(test)]
    pub(crate) fn with_desktop_notifier(
        mut self,
        notifier: std::sync::Arc<dyn DesktopNotifier>,
    ) -> Self {
        self.desktop_notifier = notifier;
        self
    }

    /// Drain any pending desktop-notifier error into the activity log.
    /// Called once per render frame from `tui::ui::draw`.
    pub fn tick_notify_error(&mut self) {
        let Some(err) = self.desktop_notifier.take_last_error() else {
            return;
        };
        let msg = match err {
            crate::notifications::desktop::NotifyError::PermissionDenied => {
                "Desktop notifications blocked. Grant access in System Settings → Notifications."
                    .to_string()
            }
            crate::notifications::desktop::NotifyError::DispatchFailed(m) => {
                format!("Desktop notification failed: {}", m)
            }
            crate::notifications::desktop::NotifyError::Internal(m) => {
                format!("Desktop notification internal error: {}", m)
            }
        };
        self.activity_log
            .push_simple("NOTIFICATIONS".into(), msg, LogLevel::Warn);
    }

    /// Re-apply the `[agents]` section of an already-staged `Config` to
    /// the runtime: refresh `selected_agent_id` from the new default and
    /// rebuild the per-agent provider map used by `spawn`. Called from
    /// the Settings save handler so a "Default provider → X" change
    /// takes effect on the *next* spawn instead of waiting for a restart
    /// (the log message has always claimed `Live for new sessions` —
    /// this finally honors it).
    pub fn apply_agents_config(&mut self, config: &Config) {
        self.selected_agent_id = default_enabled_agent_id(config);
        self.pool
            .set_agent_providers(crate::agent_provider_map::build_agent_provider_map(config));
    }

    pub fn configure(&mut self, config: Config) {
        self.session_config.apply_config(&config.sessions);
        if self.bypass_active {
            self.session_config.permission_mode = "bypassPermissions".to_string();
        }
        // Gate on-disk call-log persistence at the state-store save boundary
        // (default off / memory-only) — #888.
        self.store
            .set_call_log_persist(config.sessions.call_log_persist);
        self.selected_agent_id = default_enabled_agent_id(&config);
        self.pool
            .set_agent_providers(crate::agent_provider_map::build_agent_provider_map(&config));
        self.quota.enabled = config.quota.enabled;

        // Shared adapter so fork and pool observe the same enabled state.
        let tq_adapter = if config.turboquant.enabled {
            Some(std::sync::Arc::new(
                crate::turboquant::adapter::TurboQuantAdapter::new(config.turboquant.bit_width),
            ))
        } else {
            None
        };

        let mut fp = ForkPolicy::new(config.sessions.context_overflow.max_fork_depth);
        if let Some(ref adapter) = tq_adapter {
            fp = fp.with_turboquant(
                std::sync::Arc::clone(adapter),
                config.turboquant.fork_handoff_budget,
            );
        }
        self.fork_policy = Some(fp);

        if let Some(ref adapter) = tq_adapter {
            self.pool.set_turboquant_adapter(
                std::sync::Arc::clone(adapter),
                config.turboquant.system_prompt_budget,
            );
        }
        self.pool
            .set_knowledge_appendix(crate::adapt::knowledge::load_appendix());
        self.turboquant_adapter = tq_adapter;

        let guardrail = crate::prompts::resolve_guardrail(
            config.sessions.guardrail_prompt.as_deref(),
            &config.gates.test_command,
            &std::path::PathBuf::from("."),
        );
        self.pool.set_guardrail_prompt(guardrail);
        self.theme = Theme::detect(&config.tui.theme);
        self.prompt_history
            .set_max_entries(config.sessions.max_prompt_history);
        if let Err(e) = self.prompt_history.load() {
            self.activity_log.push_simple(
                "HISTORY".into(),
                format!("Failed to load prompt history: {}", e),
                LogLevel::Warn,
            );
        }
        crate::icon_mode::init_from_config(config.tui.ascii_icons);
        self.show_mascot = config.tui.show_mascot;
        self.mascot_style = config.tui.mascot_style;
        self.desktop_notifier =
            std::sync::Arc::new(OsascriptNotifier::new(config.notifications.desktop));
        // Sync TurboQuant flag from [turboquant] config section
        if config.turboquant.enabled {
            self.flags.set_enabled(crate::flags::Flag::TurboQuant, true);
        }
        self.config = Some(config);
    }

    /// Claude-transport label for the interaction lifecycle log (#742,
    /// v0.30.5 coupling): the selected agent's `transport` field, defaulting
    /// to "headless".
    pub(crate) fn interaction_transport_label(&self) -> String {
        self.config
            .as_ref()
            .and_then(|c| c.agents.entries.get(&self.selected_agent_id()))
            .and_then(|a| a.transport.as_deref())
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .unwrap_or("headless")
            .to_string()
    }

    pub fn selected_agent_id(&self) -> String {
        if self.selected_agent_id.trim().is_empty() {
            self.config
                .as_ref()
                .map(default_enabled_agent_id)
                .unwrap_or_else(|| "claude".to_string())
        } else {
            self.selected_agent_id.clone()
        }
    }

    pub fn cycle_selected_agent(&mut self) {
        let options = self.enabled_agent_ids();
        if options.len() <= 1 {
            return;
        }
        let current = self.selected_agent_id();
        let idx = options.iter().position(|id| id == &current).unwrap_or(0);
        self.selected_agent_id = options[(idx + 1) % options.len()].clone();
        self.activity_log.push_simple(
            "Agent".into(),
            format!("New sessions will use agent `{}`", self.selected_agent_id),
            LogLevel::Info,
        );
    }

    fn enabled_agent_ids(&self) -> Vec<String> {
        self.config
            .as_ref()
            .map(crate::agent_provider_map::enabled_agent_ids)
            .unwrap_or_else(|| vec!["claude".to_string()])
    }

    /// Record the filesystem path the config was loaded from, so the Settings
    /// screen can save back to the same file regardless of CWD at save time.
    pub fn set_config_path(&mut self, path: std::path::PathBuf) {
        self.config_path = Some(path);
    }

    /// Returns the preview theme if set, otherwise the base theme.
    pub fn active_theme(&self) -> &Theme {
        self.preview_theme.as_ref().unwrap_or(&self.theme)
    }

    fn check_gh_auth_error(&mut self, e: &anyhow::Error) -> bool {
        if crate::provider::github::client::is_gh_auth_error(e) {
            self.gh_auth_ok = false;
            self.activity_log.push_simple(
                "AUTH".into(),
                format!("GitHub authentication lost. {}", AUTH_RECOVERY_HINT),
                LogLevel::Error,
            );
            true
        } else {
            false
        }
    }

    fn log_gh_auth_skip(&mut self, issue_number: u64, operation: &str) {
        self.activity_log.push_simple(
            format!("#{}", issue_number),
            format!(
                "Skipping {} — GitHub not authenticated. {}",
                operation, AUTH_RECOVERY_HINT
            ),
            LogLevel::Warn,
        );
    }

    /// Agent-graph view toggle. Fails closed when no config is loaded.
    pub fn is_agent_graph_enabled(&self) -> bool {
        self.config
            .as_ref()
            .map(|c| c.views.agent_graph_enabled)
            .unwrap_or(false)
    }

    /// Navigate to a new mode, pushing the current mode onto the back-stack.
    /// Navigate to `target`, maintaining a back-stack invariant that
    /// disallows duplicates at the top and collapses cycles.
    ///
    /// Rules:
    /// - Same-mode nav is a no-op (repeatedly pressing F5 while on
    ///   TokenDashboard must not grow the breadcrumb trail).
    /// - If `target` already appears in the stack, truncate to that
    ///   position instead of pushing (A → B → A collapses to just [A]
    ///   rather than [A, B, A], so `Esc` takes the user back one real
    ///   step, not one keypress).
    pub fn navigate_to(&mut self, target: TuiMode) {
        // The Dashboard opens on Ops (#1289).
        let target = crate::tui::screens::dashboard::usage::navigate_target(
            target,
            &mut self.screen_state.dashboard,
        );

        if self.tui_mode == target {
            return;
        }
        // Post-fix the stack cannot contain duplicates (same-mode pushes
        // are blocked above, and cycles are collapsed on entry), so the
        // first match IS the only match. `position` communicates that
        // invariant more directly than `rposition`.
        if let Some(idx) = self
            .nav_stack
            .breadcrumbs()
            .iter()
            .position(|m| *m == target)
        {
            self.nav_stack.truncate_to(idx);
        } else {
            self.nav_stack.push(self.tui_mode);
        }
        self.tui_mode = target;
    }

    /// Navigate back. If the stack is empty, trigger ConfirmExit.
    pub fn navigate_back(&mut self) {
        if let Some(prev) = self.nav_stack.pop() {
            self.tui_mode = prev;
        } else {
            self.tui_mode = TuiMode::ConfirmExit;
        }
    }

    /// Navigate back without triggering ConfirmExit (for cancel flows).
    /// Falls back to Dashboard if stack is empty.
    pub fn navigate_back_or_dashboard(&mut self) {
        if let Some(prev) = self.nav_stack.pop() {
            self.tui_mode = prev;
        } else {
            self.tui_mode = TuiMode::Dashboard;
        }
    }

    /// True when the open Interaction screen has been `Terminated` for the full
    /// auto-nav delay (#741). The event loop pops back to the Issues list when
    /// this fires; any keypress beats it via the keymap's Terminated→Back path.
    pub fn poll_interaction_auto_nav(&self) -> bool {
        self.tui_mode == TuiMode::Interaction
            && self
                .screen_state
                .interaction_screen
                .as_ref()
                .is_some_and(|screen| screen.poll_auto_nav())
    }

    pub fn navigate_to_root(&mut self) {
        self.nav_stack.clear();
        self.tui_mode = TuiMode::Dashboard;
    }

    /// Copies the in-memory pending completions and pending-PR queue into
    /// `state`. Shared by `sync_state` and the exit save (#1488), so a quit
    /// after an early `check_completions` error still keeps them.
    pub(crate) fn mirror_pending_to_state(&mut self) {
        // Mirror in-memory pending completions to persisted state so a
        // shutdown between session-end and the next check_completions tick
        // does not orphan the worktree (#514).
        self.state.pending_completions = self
            .pending_issue_completions
            .iter()
            .chain(&self.completions_in_flight)
            .cloned()
            .map(|mut c| {
                // #1816: save the Kill with the completion it stops.
                c.killed_by_user |= self.completion_was_killed(c.session_id);
                c
            })
            .collect();
        // Mirror the pending-PR retry queue so the Dashboard PR-row retry (#521) can resurrect
        // entries after a restart — without this the in-memory queue is
        // lost on shutdown.
        self.state.pending_prs = self.pending_prs.clone();
    }

    fn sync_state(&mut self) {
        self.state.sessions = self.pool.all_sessions().into_iter().cloned().collect();
        // Cap historical (terminal) sessions per
        // `[sessions].session_history_cap`; active sessions stay intact.
        // Defaults to 10 if config is missing.
        let cap = self
            .config
            .as_ref()
            .map(|c| c.sessions.session_history_cap)
            .unwrap_or(10);
        self.state.cap_session_history(cap);
        self.total_cost = self.state.total_cost_usd;
        self.burn_rate
            .record(std::time::Instant::now(), self.total_cost);
        self.state.last_updated = Some(Utc::now());
        self.mirror_pending_to_state();
        if let Err(e) = self.store.save(&self.state) {
            let message = e.to_string();
            self.activity_log.push_simple(
                "State".into(),
                format!("Failed to save persisted state: {}", message),
                LogLevel::Error,
            );
            self.notifications.notify(
                crate::notifications::types::InterruptLevel::Critical,
                "State save failed",
                &message,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flags::Flag;

    fn make_app() -> crate::tui::app::App {
        crate::tui::make_test_app("maestro-tui-app-test")
    }

    fn agents_toml(default: &str) -> Config {
        let toml = format!(
            "[project]\nrepo = \"owner/repo\"\n\
             [sessions]\n\
             [budget]\n\
             [github]\n[notifications]\n\
             [agents]\ndefault = \"{default}\"\n\
             [agents.claude]\nkind = \"claude\"\nenabled = true\ncommand = \"claude\"\n\
             [agents.opencode]\nkind = \"opencode\"\nenabled = true\ncommand = \"opencode\"\n\
             [agents.minimax]\nkind = \"minimax\"\nenabled = true\ncommand = \"minimax\"\n"
        );
        toml::from_str(&toml).expect("test config parse")
    }

    /// Regression for the "Default provider → X. Live for new sessions" bug
    /// surfaced by the user video on 2026-05-22: changing the default
    /// provider in the Settings screen updated `config.agents.default`
    /// but `App.selected_agent_id` retained the prior value, so new
    /// sessions kept spawning with the old agent until maestro restarted.
    #[test]
    fn apply_agents_config_updates_selected_agent_id_to_new_default() {
        let mut app = make_app();
        app.selected_agent_id = "claude".to_string();

        let new_config = agents_toml("opencode");
        app.apply_agents_config(&new_config);

        assert_eq!(
            app.selected_agent_id, "opencode",
            "selected_agent_id must reflect the new default after settings apply"
        );
    }

    #[test]
    fn apply_agents_config_falls_back_when_default_is_disabled() {
        let mut app = make_app();
        app.selected_agent_id = "claude".to_string();

        let mut new_config = agents_toml("minimax");
        if let Some(agent) = new_config.agents.entries.get_mut("minimax") {
            agent.enabled = false;
        }
        app.apply_agents_config(&new_config);

        assert_ne!(
            app.selected_agent_id, "minimax",
            "selected_agent_id must NOT pick a disabled default; should fall back to an enabled entry"
        );
    }

    fn make_app_with_flags(flags: crate::flags::store::FeatureFlags) -> App {
        let mut app = make_app();
        app.flags = flags;
        app
    }

    #[test]
    fn app_flags_field_defaults_to_feature_flags_default() {
        let app = make_app();
        assert!(
            app.flags.is_enabled(Flag::ContinuousMode),
            "app.flags must default ContinuousMode to true"
        );
        assert!(
            app.flags.is_enabled(Flag::AutoFork),
            "app.flags must default AutoFork to true"
        );
        assert!(
            !app.flags.is_enabled(Flag::CiAutoFix),
            "app.flags must default CiAutoFix to false"
        );
    }

    #[test]
    fn app_flags_can_be_replaced_after_construction() {
        let mut app = make_app();
        let custom = crate::flags::store::FeatureFlags::new(
            std::collections::HashMap::new(),
            vec!["ci_auto_fix".to_string()],
            vec![],
        );
        app.flags = custom;
        assert!(
            app.flags.is_enabled(Flag::CiAutoFix),
            "app.flags must reflect newly assigned FeatureFlags"
        );
    }

    #[test]
    fn enabled_agent_ids_filters_disabled_agents() {
        let config: Config = toml::from_str(
            r#"
[project]
repo = "owner/repo"
[sessions]
[budget]
[github]
[notifications]
[agents]
default = "codex"
[agents.codex]
kind = "codex"
enabled = true
[agents.qwen]
kind = "qwen"
enabled = false
"#,
        )
        .unwrap();

        assert_eq!(
            crate::agent_provider_map::enabled_agent_ids(&config),
            vec!["codex".to_string()]
        );
        assert_eq!(default_enabled_agent_id(&config), "codex");
    }

    #[test]
    fn default_enabled_agent_falls_back_when_default_disabled() {
        let config: Config = toml::from_str(
            r#"
[project]
repo = "owner/repo"
[sessions]
[budget]
[github]
[notifications]
[agents]
default = "claude"
[agents.claude]
kind = "claude"
enabled = false
command = "claude"
[agents.qwen]
kind = "qwen"
enabled = true
"#,
        )
        .unwrap();

        assert_eq!(
            crate::agent_provider_map::enabled_agent_ids(&config),
            vec!["qwen".to_string()]
        );
        assert_eq!(default_enabled_agent_id(&config), "qwen");
    }

    #[test]
    fn continuous_mode_not_set_when_flag_disabled() {
        let flags = crate::flags::store::FeatureFlags::new(
            std::collections::HashMap::new(),
            vec![],
            vec!["continuous_mode".to_string()],
        );
        let mut app = make_app_with_flags(flags);
        // Simulate gating logic from cmd_run
        let cli_continuous = true;
        if app.flags.is_enabled(Flag::ContinuousMode) && cli_continuous {
            app.continuous_mode = Some(ContinuousModeState::new());
        }
        assert!(
            app.continuous_mode.is_none(),
            "continuous_mode must remain None when Flag::ContinuousMode is disabled"
        );
    }

    #[test]
    fn continuous_mode_set_when_flag_enabled() {
        let mut app = make_app();
        let cli_continuous = true;
        if app.flags.is_enabled(Flag::ContinuousMode) && cli_continuous {
            app.continuous_mode = Some(ContinuousModeState::new());
        }
        assert!(
            app.continuous_mode.is_some(),
            "continuous_mode must be Some when Flag::ContinuousMode is enabled"
        );
    }

    #[test]
    fn check_context_overflow_skips_fork_when_auto_fork_flag_disabled() {
        let flags = crate::flags::store::FeatureFlags::new(
            std::collections::HashMap::new(),
            vec![],
            vec!["auto_fork".to_string()],
        );
        let mut app = make_app_with_flags(flags);
        app.fork_policy = Some(crate::session::fork::ForkPolicy::new(5));
        let dummy_id = uuid::Uuid::new_v4();
        app.check_context_overflow(dummy_id);
        assert!(
            app.pending_session_launches.is_empty(),
            "check_context_overflow must not fork when Flag::AutoFork is disabled"
        );
    }

    fn make_app_with_views_toml(extra: &str) -> App {
        let mut app = make_app();
        let toml = format!(
            "[project]\nrepo = \"owner/repo\"\n[sessions]\n[budget]\n\
         per_session_usd = 5.0\ntotal_usd = 50.0\nalert_threshold_pct = 80\n\
         [github]\n[notifications]\n{extra}"
        );
        app.config = Some(toml::from_str(&toml).expect("test config parse"));
        app
    }

    #[test]
    fn open_agent_graph_with_toggle_off_stays_off_the_files_lens() {
        // agent_graph_enabled defaults to true; the OFF case must be set
        // explicitly rather than relying on an absent [views].
        use crate::tui::screens::dashboard::{deps::Lens, usage::open_agent_graph};
        for toml in [Some("[views]\nagent_graph_enabled = false\n"), None] {
            let mut app = match toml {
                Some(t) => make_app_with_views_toml(t),
                None => make_app(),
            };
            app.tui_mode = TuiMode::Dashboard;
            open_agent_graph(&mut app);
            assert_eq!(app.tui_mode, TuiMode::Dashboard, "{toml:?}");
            assert_ne!(
                app.screen_state.dashboard.deps.lens,
                Lens::Files,
                "{toml:?}"
            );
        }
    }

    #[test]
    fn open_agent_graph_with_toggle_on_lands_on_the_files_lens() {
        let mut app = make_app_with_views_toml("[views]\nagent_graph_enabled = true\n");
        app.tui_mode = TuiMode::IssueBrowser;
        crate::tui::screens::dashboard::usage::open_agent_graph(&mut app);
        // #1292: the Agent graph is the Files lens of Dashboard Deps.
        assert_eq!(app.tui_mode, TuiMode::Dashboard);
        let dash = &app.screen_state.dashboard;
        assert_eq!(dash.view, crate::tui::screens::dashboard::usage::View::Deps);
        assert_eq!(
            dash.deps.lens,
            crate::tui::screens::dashboard::deps::Lens::Files
        );
        assert_eq!(
            app.nav_stack.peek(),
            Some(&TuiMode::IssueBrowser),
            "Esc comes back"
        );
    }

    /// Regression for 2026-05-23: `App::new` hardcoded `total_cost = 0.0`
    /// instead of reading the value the previous run had persisted via
    /// `StateStore::save`. The state file already carried both
    /// `total_cost_usd` AND a `sessions` array with each `cost_usd`, so
    /// the data was on disk — App just never read it. After a restart
    /// the top-bar `$X.XX/Y.YY` reading reset to zero even though
    /// session history was intact.
    #[test]
    fn app_new_restores_total_cost_from_persisted_state() {
        use crate::session::types::{Session, SessionStatus};
        use crate::session::worktree::MockWorktreeManager;
        use crate::state::store::StateStore;
        use crate::state::types::MaestroState;

        let mut state = MaestroState::default();
        let mut s1 = Session::new(
            "first".into(),
            "opus".into(),
            "orchestrator".into(),
            Some(1),
            None,
        );
        s1.status = SessionStatus::Completed;
        s1.cost_usd = 0.42;
        let mut s2 = Session::new(
            "second".into(),
            "opus".into(),
            "orchestrator".into(),
            Some(2),
            None,
        );
        s2.status = SessionStatus::Completed;
        s2.cost_usd = 0.18;
        state.sessions.push(s1);
        state.sessions.push(s2);
        state.update_total_cost();

        let path =
            std::env::temp_dir().join(format!("total-cost-restore-{}.json", uuid::Uuid::new_v4()));
        let store = StateStore::new(path);
        store.save(&state).expect("seed save");

        let app = App::new(
            store,
            3,
            Box::new(MockWorktreeManager::new()),
            "bypassPermissions".into(),
            vec![],
        );

        assert!(
            (app.total_cost - 0.60).abs() < f64::EPSILON,
            "App::new must restore total_cost from persisted state.total_cost_usd; got {}",
            app.total_cost
        );
    }

    #[test]
    fn app_new_recomputes_total_cost_when_state_field_drifts() {
        use crate::session::types::{Session, SessionStatus};
        use crate::session::worktree::MockWorktreeManager;
        use crate::state::store::StateStore;
        use crate::state::types::MaestroState;

        // Older state files might carry a stale `total_cost_usd` value
        // that doesn't match the actual `sessions` sum. App::new should
        // re-sum to defend against drift.
        let mut state = MaestroState::default();
        let mut s = Session::new(
            "session".into(),
            "opus".into(),
            "orchestrator".into(),
            Some(1),
            None,
        );
        s.status = SessionStatus::Completed;
        s.cost_usd = 1.23;
        state.sessions.push(s);
        state.total_cost_usd = 0.0; // deliberately stale

        let path =
            std::env::temp_dir().join(format!("total-cost-drift-{}.json", uuid::Uuid::new_v4()));
        let store = StateStore::new(path);
        store.save(&state).expect("seed save");

        let app = App::new(
            store,
            3,
            Box::new(MockWorktreeManager::new()),
            "bypassPermissions".into(),
            vec![],
        );

        assert!(
            (app.total_cost - 1.23).abs() < f64::EPSILON,
            "App::new must recompute total_cost from sessions when the persisted field is stale; got {}",
            app.total_cost
        );
    }

    mod pending_prs_persistence {
        use super::*;
        use crate::provider::github::types::PendingPr;
        use crate::session::worktree::MockWorktreeManager;
        use crate::state::store::StateStore;
        use crate::state::types::MaestroState;
        use crate::tui::activity_log::LogLevel;

        fn make_pending_pr(issue_number: u64) -> PendingPr {
            let mut p = crate::provider::github::types::awaiting_pending_pr(issue_number);
            p.attempt = 1;
            p.last_errors.push_back("boom".into());
            p
        }

        fn build_app_with_seeded_state(state: MaestroState) -> App {
            let path = std::env::temp_dir().join(format!(
                "pending-prs-rehydrate-{}.json",
                uuid::Uuid::new_v4()
            ));
            let store = StateStore::new(path);
            store.save(&state).expect("seed save");
            App::new(
                store,
                3,
                Box::new(MockWorktreeManager::new()),
                "bypassPermissions".into(),
                vec![],
            )
        }

        fn build_app_with_raw_state(contents: &[u8]) -> App {
            let path = std::env::temp_dir()
                .join(format!("state-load-error-{}.json", uuid::Uuid::new_v4()));
            if let Err(e) = std::fs::write(&path, contents) {
                panic!("raw state should be written: {e}");
            }
            App::new(
                StateStore::new(path),
                3,
                Box::new(MockWorktreeManager::new()),
                "bypassPermissions".into(),
                vec![],
            )
        }

        #[test]
        fn app_new_rehydrates_pending_prs_from_persisted_state() {
            let mut seed = MaestroState::default();
            seed.pending_prs.push(make_pending_pr(7));
            seed.pending_prs.push(make_pending_pr(11));

            let app = build_app_with_seeded_state(seed);

            assert_eq!(
                app.pending_prs.len(),
                2,
                "App::new must rehydrate state.pending_prs (was lost previously)"
            );
            let issue_numbers: Vec<u64> = app.pending_prs.iter().map(|p| p.issue_number).collect();
            assert!(issue_numbers.contains(&7));
            assert!(issue_numbers.contains(&11));
        }

        #[test]
        fn app_new_logs_warn_when_pending_prs_recovered() {
            let mut seed = MaestroState::default();
            seed.pending_prs.push(make_pending_pr(7));
            seed.pending_prs.push(make_pending_pr(11));

            let app = build_app_with_seeded_state(seed);

            let warn =
                app.activity_log.entries().iter().find(|e| {
                    matches!(e.level, LogLevel::Warn) && e.message.contains("pending PR")
                });
            let warn = warn.expect("orphan-PR warn entry must be present");
            assert!(
                warn.message.contains("2 pending PR"),
                "got: {}",
                warn.message
            );
            assert!(
                warn.message.contains("Dashboard"),
                "the warn must name Dashboard so users know how to recover"
            );
            assert_eq!(warn.session_label, "#orphan-prs");
        }

        #[test]
        fn app_new_notifies_when_state_load_fails() {
            let app = build_app_with_raw_state(b"{not valid json");

            let error_log = app.activity_log.entries().iter().any(|e| {
                matches!(e.level, LogLevel::Error)
                    && e.session_label == "State"
                    && e.message.contains("Failed to load persisted state")
            });
            assert!(
                error_log,
                "state load failure must be visible in the TUI log"
            );
            assert!(
                app.notifications
                    .active_banners()
                    .iter()
                    .any(|n| n.title == "State load failed"),
                "state load failure must create a TUI notification banner"
            );
        }

        #[test]
        fn app_new_truncates_pending_prs_above_rehydrate_cap() {
            use crate::provider::github::types::PENDING_PRS_REHYDRATE_CAP;
            let mut seed = MaestroState::default();
            for i in 0..(PENDING_PRS_REHYDRATE_CAP + 1) {
                seed.pending_prs.push(make_pending_pr(i as u64));
            }
            let app = build_app_with_seeded_state(seed);

            assert_eq!(
                app.pending_prs.len(),
                PENDING_PRS_REHYDRATE_CAP,
                "App::new must truncate pending_prs to PENDING_PRS_REHYDRATE_CAP"
            );
            let truncate_warn = app.activity_log.entries().iter().any(|e| {
                matches!(e.level, LogLevel::Warn) && e.message.contains("Truncated pending_prs")
            });
            assert!(
                truncate_warn,
                "App::new must emit a Warn log entry containing 'Truncated pending_prs' when the cap is exceeded",
            );
        }

        #[test]
        fn auth_recovery_hint_const_is_well_formed() {
            use super::AUTH_RECOVERY_HINT;
            assert!(!AUTH_RECOVERY_HINT.is_empty());
            assert!(
                AUTH_RECOVERY_HINT.contains("gh auth login"),
                "AUTH_RECOVERY_HINT must reference `gh auth login` so users know how to recover"
            );
        }

        // ── /pushup → maestro auto-review hand-off via marker file ──

        fn marker_path(home: &std::path::Path) -> std::path::PathBuf {
            home.join(".maestro").join("last-pr-created")
        }

        fn make_app_with_home(home: std::path::PathBuf) -> App {
            let path =
                std::env::temp_dir().join(format!("marker-test-{}.json", uuid::Uuid::new_v4()));
            let store = StateStore::new(path);
            App::new(
                store,
                3,
                Box::new(MockWorktreeManager::new()),
                "bypassPermissions".into(),
                vec![],
            )
            .with_home_dir(home)
        }

        #[tokio::test]
        async fn poll_pr_marker_fresh_enqueues_pr_created_and_deletes_file() {
            let home = tempfile::tempdir().unwrap();
            let marker = marker_path(home.path());
            std::fs::create_dir_all(marker.parent().unwrap()).unwrap();
            std::fs::write(
                &marker,
                r#"{"pr_number":42,"owner":"o","repo":"r","ts":"2026-04-30T00:00:00Z"}"#,
            )
            .unwrap();

            let mut app = make_app_with_home(home.path().to_path_buf());
            app.poll_last_pr_created_marker().await;

            assert!(
                !marker.exists(),
                "fresh marker must be deleted after consume (consume-once semantics)"
            );
            let queued = app
                .pending_commands
                .iter()
                .any(|c| matches!(c, TuiCommand::PrCreated { pr_number: 42, .. }));
            assert!(queued, "fresh marker must enqueue TuiCommand::PrCreated");
        }

        #[tokio::test]
        async fn poll_pr_marker_corrupt_json_warns_and_deletes() {
            let home = tempfile::tempdir().unwrap();
            let marker = marker_path(home.path());
            std::fs::create_dir_all(marker.parent().unwrap()).unwrap();
            std::fs::write(&marker, b"not valid json {{{").unwrap();

            let mut app = make_app_with_home(home.path().to_path_buf());
            let cmds_before = app.pending_commands.len();
            app.poll_last_pr_created_marker().await;

            assert!(!marker.exists(), "corrupt marker must be deleted");
            assert_eq!(
                app.pending_commands.len(),
                cmds_before,
                "corrupt marker must NOT enqueue a command"
            );
            let warn = app.activity_log.entries().iter().any(|e| {
                matches!(e.level, LogLevel::Warn) && e.message.contains("last-pr-created")
            });
            assert!(
                warn,
                "corrupt marker must produce a Warn-level activity log entry"
            );
        }

        #[tokio::test]
        async fn poll_pr_marker_missing_is_noop() {
            let home = tempfile::tempdir().unwrap();
            let mut app = make_app_with_home(home.path().to_path_buf());
            let cmds_before = app.pending_commands.len();
            app.poll_last_pr_created_marker().await;
            assert_eq!(
                app.pending_commands.len(),
                cmds_before,
                "missing marker must be a silent no-op"
            );
        }

        #[tokio::test]
        async fn poll_pr_marker_refuses_symlink() {
            // A same-user attacker could plant a symlink at
            // ~/.maestro/last-pr-created. The reader must detect it (via
            // symlink_metadata) and unlink the symlink without following
            // it; the link target must stay untouched.
            let home = tempfile::tempdir().unwrap();
            let marker_dir = home.path().join(".maestro");
            std::fs::create_dir_all(&marker_dir).unwrap();
            let target = home.path().join("decoy.txt");
            std::fs::write(&target, "decoy contents").unwrap();
            let marker = marker_dir.join("last-pr-created");
            std::os::unix::fs::symlink(&target, &marker).unwrap();

            let mut app = make_app_with_home(home.path().to_path_buf());
            app.poll_last_pr_created_marker().await;

            assert!(!marker.exists(), "symlink at marker path must be unlinked");
            assert!(target.exists(), "symlink target must NOT be deleted");
            let warn = app
                .activity_log
                .entries()
                .iter()
                .any(|e| matches!(e.level, LogLevel::Warn) && e.message.contains("symlink"));
            assert!(
                warn,
                "symlink must produce a Warn entry mentioning 'symlink'"
            );
            let queued = app
                .pending_commands
                .iter()
                .any(|c| matches!(c, TuiCommand::PrCreated { .. }));
            assert!(!queued, "symlink must NOT enqueue a PrCreated command");
        }

        #[tokio::test]
        async fn poll_pr_marker_rejects_owner_with_path_traversal() {
            // Marker owner/repo from JSON must not be a vehicle for argv
            // injection or path traversal.
            let home = tempfile::tempdir().unwrap();
            let marker = marker_path(home.path());
            std::fs::create_dir_all(marker.parent().unwrap()).unwrap();
            std::fs::write(
                &marker,
                r#"{"pr_number":42,"owner":"../evil","repo":"r","ts":"2026-04-30T00:00:00Z"}"#,
            )
            .unwrap();

            let mut app = make_app_with_home(home.path().to_path_buf());
            app.poll_last_pr_created_marker().await;

            assert!(!marker.exists(), "rejected marker must be deleted");
            let queued = app
                .pending_commands
                .iter()
                .any(|c| matches!(c, TuiCommand::PrCreated { .. }));
            assert!(!queued, "owner with traversal must NOT enqueue PrCreated");
        }

        #[test]
        fn app_new_emits_no_warn_when_state_has_no_pending_prs() {
            let app = build_app_with_seeded_state(MaestroState::default());

            let any_orphan_warn = app
                .activity_log
                .entries()
                .iter()
                .any(|e| e.session_label == "#orphan-prs");
            assert!(
                !any_orphan_warn,
                "no orphan warn should be emitted on a clean restart"
            );
        }

        #[test]
        fn sync_state_mirrors_pending_prs_to_persisted_state() {
            let mut app = crate::tui::make_test_app("pending-prs-sync");
            assert!(app.state.pending_prs.is_empty(), "precondition");
            app.pending_prs.push(make_pending_pr(42));
            app.pending_prs.push(make_pending_pr(99));

            app.sync_state();

            assert_eq!(
                app.state.pending_prs.len(),
                2,
                "sync_state must mirror in-memory pending_prs to persisted state"
            );
            let mirrored: Vec<u64> = app
                .state
                .pending_prs
                .iter()
                .map(|p| p.issue_number)
                .collect();
            assert!(mirrored.contains(&42));
            assert!(mirrored.contains(&99));
        }

        #[test]
        fn burn_rate_ring_samples_on_sync() {
            use crate::session::types::SessionStatus;
            let mut app = crate::tui::make_test_app("burn-rate-ring");
            let before = app.burn_rate.samples().len();
            let mut session =
                crate::tui::snapshot_tests::make_session(SessionStatus::Running, Some(7));
            session.cost_usd = 1.5;
            app.pool.enqueue(session);
            crate::tui::snapshot_tests::promote(&mut app);

            app.sync_state();
            app.sync_state();

            assert_eq!(
                app.total_cost, 1.5,
                "precondition: sync derives the total from the session"
            );
            let samples = app.burn_rate.samples();
            assert_eq!(samples.len(), before + 2, "one sample per sync_state");
            let last = samples.back().expect("a sample after sync");
            assert_eq!(
                last.total_usd, 1.5,
                "the newest sample holds the non-zero total that sync set"
            );
        }
    }

    /// Tests for #769 — MiniMax quota wired through App so the live
    /// token dashboard renders the quota gauge instead of `-`.
    mod minimax_quota_wiring_tests {
        use super::*;
        use crate::agent_provider::minimax::quota::MinimaxQuota;
        use crate::session::worktree::MockWorktreeManager;
        use crate::state::store::StateStore;
        use std::sync::Arc;

        fn make_app() -> App {
            let tmp = std::env::temp_dir().join(format!("769-app-{}.json", uuid::Uuid::new_v4()));
            App::new(
                StateStore::new(tmp),
                3,
                Box::new(MockWorktreeManager::new()),
                "bypassPermissions".into(),
                vec![],
            )
        }

        #[test]
        fn app_default_has_no_minimax_quota() {
            let app = make_app();
            assert!(
                app.minimax_quota.is_none(),
                "default App must start with minimax_quota: None"
            );
        }

        #[test]
        fn app_with_minimax_quota_sets_field() {
            let tmp_quota =
                std::env::temp_dir().join(format!("769-quota-{}.json", uuid::Uuid::new_v4()));
            let quota = Arc::new(MinimaxQuota::open(tmp_quota).expect("open quota"));
            let app = make_app().with_minimax_quota(quota.clone());
            let stored = app
                .minimax_quota
                .as_ref()
                .expect("with_minimax_quota must set the field");
            assert!(
                Arc::ptr_eq(stored, &quota),
                "with_minimax_quota must store the same Arc allocation"
            );
        }
    }
}
