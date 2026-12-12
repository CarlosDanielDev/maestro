# Project Directory Tree

> Last updated: 2026-06-14 20:00 (UTC)
>
> This is the SINGLE SOURCE OF TRUTH for project structure.
> All documentation files should reference this file instead of duplicating the tree.

## Structure

```
maestro/
├── .claude/
│   ├── CLAUDE.md                          # Orchestrator agent instructions
│   ├── CUSTOMIZATION-GUIDE.md             # Guide for customizing the agent system
│   ├── agents/
│   │   ├── subagent-architect.md          # Architecture design subagent
│   │   ├── subagent-docs-analyst.md       # Documentation management subagent
│   │   ├── subagent-gatekeeper.md         # DOR, blockers, and API-contract gatekeeper for /implement
│   │   ├── subagent-idea-triager.md       # Idea inbox triage subagent
│   │   ├── subagent-master-planner.md     # System-level planning subagent
│   │   ├── subagent-qa.md                 # QA and test design subagent
│   │   └── subagent-security-analyst.md   # Security review subagent
│   ├── commands/                          # Generated artifacts rendered from .maestro/templates/commands/; DO NOT edit directly — edit canonical sources and re-render  [Issue #703]
│   │   ├── create-subagent.md             # Slash command: scaffold a new subagent
│   │   ├── implement.md                   # Slash command: run full TDD implementation flow  [generated]
│   │   ├── plan-feature.md                # Slash command: invoke master planner  [generated]
│   │   ├── pushup.md                      # Slash command: git push workflow  [generated]
│   │   ├── release.md                     # Slash command: semantic version release — bump version, update changelog, tag, push, and create GitHub Release
│   │   ├── setup-notifications.md         # Slash command: configure hook notifications
│   │   ├── setup-project.md               # Slash command: initialize project config
│   │   ├── simplify.md                    # Slash command: simplify code or prose  [generated]
│   │   ├── triage-idea.md                 # Slash command: non-mutating idea triage loop (fetch idea issue → dispatch subagent-idea-triager → validate report → render digest)  [Issue #485]
│   │   ├── update-from-template.md        # Slash command: sync from template directory
│   │   ├── validate-contracts.md          # Slash command: validate API contracts
│   │   └── video-frames.md                # Slash command: extract video frames
│   ├── hooks -> ../.maestro/hooks         # Backward-compat symlink for one release (#759); canonical location is .maestro/hooks/
│   ├── settings.json                      # Claude Code project settings
│   ├── settings.local.json                # Local overrides (not committed)
│   ├── worktrees/
│   │   └── bugfix                         # Worktree checkout for bugfix branch
│   └── skills/
│       ├── README.md                      # Skills system documentation
│       ├── api-contract-validation/
│       │   └── SKILL.md                   # API contract enforcement patterns
│       ├── caveman/
│       │   └── SKILL.md                   # Compressed-prose response style (opt-in via behavior.caveman_mode)
│       ├── example-backend-patterns/
│       │   └── SKILL.md                   # Example backend skill template
│       ├── example-frontend-patterns/
│       │   └── SKILL.md                   # Example frontend skill template
│       ├── example-mobile-patterns/
│       │   └── SKILL.md                   # Example mobile skill template
│       ├── project-patterns/
│       │   └── SKILL.md                   # Maestro-specific patterns and conventions
│       ├── provider-resilience/
│       │   └── SKILL.md                   # Defensive gh/az CLI patterns, error handling, idempotency
│       ├── security-patterns/
│       │   └── SKILL.md                   # OWASP Top 10 and security best practices
│       ├── tui-design-system/
│       │   └── SKILL.md                   # Thin skill pointing to docs/tui-design-system.md (TUI reuse guide)
│       └── video-frame-extractor/
│           └── SKILL.md                   # Video frame extraction patterns
├── .github/
│   ├── ISSUE_TEMPLATE/
│   │   ├── config.yml                     # Template chooser config (blank issues disabled)
│   │   ├── bug.yml                        # Bug report issue form with DOR; Blocked By required
│   │   ├── feature.yml                    # Feature request issue form with DOR; Blocked By required; Dependency Graph field
│   │   └── idea.yml                       # Idea inbox issue form — 5 required textareas (itch + Q1-Q4) + Q5 vision-alignment dropdown
│   └── workflows/
│       ├── ci.yml                         # GitHub Actions CI pipeline; includes `sync-templates` job that runs `cargo run --quiet -- sync-templates --check` and fails the build on template drift; includes `docs-gen` job that runs `cargo test --quiet docs_gen_no_drift --bin maestro` to guard against configuration.md autogen drift  [Issue #706, #717]
│       ├── release.yml                    # Release automation for cross-platform builds, minisign-signed checksums, and Homebrew tap updates
│       └── self-host.yml                  # Self-host smoke workflow: builds maestro, creates ephemeral repo, runs headlessly against a fixture issue, asserts PR is opened, deletes repo; requires MAESTRO_SELFTEST_PAT and MAESTRO_SELFTEST_OWNER secrets  [Issue #545]
├── .maestro/
│   ├── hooks/                             # Canonical home for all agent-agnostic hook scripts (moved from .claude/hooks/ in #759); .claude/hooks is a symlink here for one release
│   │   ├── README.md                      # Hook usage documentation
│   │   ├── fixtures/                      # Fixture inputs for smoke-testing parser hooks
│   │   │   ├── idea_triager_fail_bad_enum.txt     # Negative fixture: valid JSON but unsupported recommendation enum value
│   │   │   ├── idea_triager_fail_missing_fence.txt # Negative fixture: plain prose with no fenced block
│   │   │   └── idea_triager_pass.txt              # Golden-path fixture: full valid idea-triager report
│   │   ├── implement-gates.sh             # Pre-implementation gate: DOR / blocker / contract checks
│   │   ├── notify.ps1                     # Windows notification hook
│   │   ├── notify.sh                      # Unix notification hook; Slack payload built via `jq -n --arg` (soft dep: no-ops gracefully when jq absent); PowerShell single-quote escaping via escape_powershell_string helper  [Issue #583]
│   │   ├── parse_gatekeeper_report.py     # Validates and re-emits gatekeeper JSON reports (exit 1 on contract violation)
│   │   ├── parse_idea_triager_report.py   # Validates and re-emits idea-triager JSON reports; enforces fence, version, enums (exit 1 on violation)  [Issue #484]
│   │   ├── preflight.sh                   # Preflight environment checks run before session launch
│   │   ├── sentinel-path.sh               # Resolves the XDG-aware sentinel path chain ($XDG_RUNTIME_DIR → $HOME/.cache/maestro → $TMPDIR/tmp); used by implement-gates.sh and /implement recovery snippets  [Issue #545]
│   │   └── tests/                         # Shell and Python smoke tests for hook scripts  [Issue #545, #759]
│   │       ├── test-sentinel.sh           # Integration test: exercises sentinel-path.sh across all three resolution candidates
│   │       └── test_parse_gatekeeper_report.py  # Unit tests for parse_gatekeeper_report.py: happy path, bad enum, missing fence
│   ├── templates.lock                     # SHA-256 checksums of all repo-relative files written by `maestro sync-templates`; TOML format, keys sorted deterministically; committed artifact — regenerated automatically on every sync run  [Issue #706]
│   └── templates/                         # Canonical, provider-agnostic command and fragment sources; render engine (#B) projects them into per-provider outputs; edit here, never under .claude/commands/  [Issue #700]
│       ├── README.md                      # Canonical templates overview — layout, render engine pointer, edit-here policy
│       ├── manifest.toml                  # Structured TOML manifest: [meta] schema version, [placeholders.*] vocabulary, [providers.*] capability flags; parsed by src/templates/manifest.rs  [Issue #701]
│       ├── core/                          # Shared fragments included by every command spec
│       │   ├── premises.md                # Ported from .claude/CLAUDE.md § CRITICAL PREMISES
│       │   ├── tdd-cycle.md               # Ported from .claude/CLAUDE.md § 5 (TDD mandate and Orchestrator flow)
│       │   └── dependency-graph.md        # Ported from .claude/CLAUDE.md § 4 (dependency-graph mandate)
│       └── commands/                      # Canonical command specs (Issue #702)
│           ├── implement.md               # Canonical port of .claude/commands/implement.md (489 lines)  [Issue #702]
│           ├── pushup.md                  # Canonical port of .claude/commands/pushup.md (203 lines)  [Issue #702]
│           ├── plan-feature.md            # Canonical port of .claude/commands/plan-feature.md (110 lines)  [Issue #702]
│           └── simplify.md               # New canonical spec (no .claude/commands/ ancestor) (118 lines)  [Issue #702]
├── crates/                                # Cargo workspace members (ADR 006); core moved in by #1305, TUI by #1306, CLI by #1307  [Issue #1304, #1305, #1306, #1307]
│   ├── maestro-core/                      # Shared core library; depends on no frontend. Holds every core module (session, config, state, orchestration, providers, budget, git, ...) moved out of `src/` as-is; the per-file notes under `src/` below for those modules still apply at `crates/maestro-core/src/<same path>`. `test-util` feature exposes test doubles to the root crate's tests  [Issue #1305]
│   │   ├── Cargo.toml
│   │   └── src/lib.rs                     # `pub mod` for each core module; root `src/lib.rs`/`src/main.rs` re-export them so `crate::<module>` paths keep working
│   ├── maestro-tui/                       # ratatui frontend; depends on `maestro-core` only. Holds `src/tui/`, `src/mascot/` and `commands/setup.rs` (now `setup.rs`) moved out of the root `src/` as-is, plus the TUI-driven integration tests; the per-file notes under `src/tui/` and `src/mascot/` below still apply at `crates/maestro-tui/src/<same path>`. Version inherits `[workspace.package]` so the header shows the binary's version  [Issue #1306]
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs                     # `pub mod tui`, `mascot`, `setup`; `pub(crate) use maestro_core::<module>` keeps the TUI's `crate::<module>` paths; root `src/lib.rs`/`src/main.rs` re-export `tui`/`mascot`
│   │       └── integration_tests/         # TUI-driven integration tests moved from `src/integration_tests/` (fleet board, adopt picker, gates, WIP backup, ...)  [Issue #1306]
│   └── maestro-cli/                       # CLI frontend; depends on `maestro-core` only. Holds `cli.rs`/`cli_team.rs` (clap), the headless `commands/` (init, doctor, status, sync-templates, team, ...) and `dispatch`; the binary keeps the TUI-opening commands (`maestro`, `run`, `resume`) and the crossterm `init` prompter (`src/init_prompter.rs`)  [Issue #1307]
│       ├── Cargo.toml
│       └── src/lib.rs
├── build.rs                               # Build script: generates man page (maestro.1) and shell completions (bash, zsh, fish) into OUT_DIR at build time using clap_mangen and clap_complete  [Issue #18]
├── src/
│   ├── lib.rs                             # Library facade; exposes session::parser and session::types for benchmark crates; pub mod icon_mode and pub mod icons added so shared icon modules are accessible as library crate items; pub mod templates declared (Issue #701); agent_graph_spike module removed; the now-removed ADR-002 spike's #[cfg(feature = "spike")] pub mod agent_personalities block was cleaned up in issue #536  [Issue #307, #308, #526, #536, #539, #701]
│   ├── icon_mode.rs                       # Shared icon mode detection: AtomicBool global flag, init_from_config() reads tui.ascii_icons from Config and MAESTRO_ASCII_ICONS env var, use_nerd_font() returns current mode; extracted from tui/icons.rs so non-TUI crates can query the mode without pulling in the full TUI tree  [Issue #307]
│   ├── icons.rs                           # Shared icon registry: IconId enum (38 variants across Navigation, Status, UI Chrome, Indicators categories, plus NeedsReview variant added in #308), IconPair struct (nerd: &'static str, ascii: &'static str), icon_pair() const fn compiles to a zero-allocation jump table, get(IconId) returns the correct variant based on global mode, get_for_mode(id, nerd_font) pure testable variant; extracted from tui/icons.rs; CheckboxOn codepoint U+F14A (nf-fa-check_square) and CheckboxOff codepoint U+F0C8 (nf-fa-square) — universally present FA-core glyphs replacing the legacy nf-oct variants  [Issue #308, #433]
│   ├── insight/                           # Static maintenance-map extractor — walks the repo and emits docs/insight/scan.json  [Issue #1002]
│   │   ├── mod.rs                         # Module facade; `scan(root) -> Scan` orchestrator + `run_cli(root) -> Result<()>` CLI entry point; populates repo_stats and modules (P1); collects features via `collect_features` (4 surfaces: cli, tui_mode, slash_command, subagent) and maps modules + coverage (P2); `collect_design_system(root)` wired into scan() (P3)  [Issue #1002, #1003, #1004]
│   │   ├── schema.rs                      # Versioned serde structs: `Scan`, `Feature`, `Module`, `RepoStats`, `Release`, `DesignSystem`, `Architecture`, `Coverage`, `SurfaceType`, `NamedValue`, `Mascot`, `Edge`; single source of truth for docs/insight/scan.json shape; bump `Scan::schema_version` on any breaking change  [Issue #1002]
│   │   ├── modules.rs                     # `analyze_source(path, src) -> Module` — syn-based extractor; collects public API names, doc comments, and use-edge imports from Rust source files; `extract_doc` raised to `pub(crate)` for reuse by coverage  [Issue #1002, #1003]
│   │   ├── features.rs                    # Feature surface extraction (P2): `surfaces_from_enum` parses CLI `Commands` and TUI `TuiMode` variants via syn; `surfaces_from_md_dir` collects slash-command templates and subagent .md files; `slug_id` and `kebab` helpers  [Issue #1003]
│   │   ├── coverage.rs                    # Coverage computation (P2): `map_modules` links features to modules via heuristic name matching; `compute_coverage` produces `surfaces_total`, `surfaces_documented`, and `modules_orphaned` counts  [Issue #1003]
│   │   ├── design_system/                 # Design-system extractor (P3): reads Theme::dark() fields and icon_pair() match arms at compile time  [Issue #1004]
│   │   │   ├── mod.rs                     # `collect_design_system(root) -> DesignSystem`; extracts palette (40 entries from Theme::dark() fields), icons (46 entries from icon_pair() match arms), and mascot (Clawd, frame_count 6); styles and layout_conventions deferred to later phase  [Issue #1004]
│   │   │   └── tests.rs                   # Unit tests for design_system extractor  [Issue #1004]
│   │   └── repo_stats.rs                  # Repository statistics collectors: `parse_releases`, `loc_by_lang`, `git_stats`, `collect(root) -> RepoStats`  [Issue #1002]
│   ├── main.rs                            # CLI entry point (clap); Run, Queue, Add, Status, Cost, Init, Doctor; --skip-doctor flag on Run subcommand bypasses preflight; cmd_run() runs validate_preflight() before session launch and uses PromptBuilder::build_issue_prompt() for issue sessions; setup_app_from_config() shared helper wires budget, model router, notifications, plugins, and permission_mode/allowed_tools from config; propagates once_mode from parsed CLI flag into App; forces max_concurrent=1 when --continuous is set; cmd_dashboard() performs orphan worktree cleanup, log cleanup, fetches username from doctor report, delegates App construction to setup_app_from_config(), and queues FetchSuggestionData on startup; invokes config::run_startup_migration(Path::new("maestro.toml")) after Cli::parse() to backfill default fields in existing configs; declares #[cfg(test)] mod integration_tests; declares mod updater; declares mod flags; propagates startup gh auth check result into App.gh_auth_ok; declares mod sanitize; constructs FeatureFlags from --enable-flag / --disable-flag CLI args merged with [flags] config; dispatches Commands::SyncTemplates to cmd_sync_templates()  [Issue #15, #29, #49, #34, #36, #35, #52, #83, #85, #118, #141, #142, #143, #158, #706, #710]
│   ├── cli.rs                             # CLI definition extracted from main.rs; Cli struct and Commands enum (clap derive); --once flag on Run subcommand (exits after all sessions complete, for CI/scripting); --continuous / -C flag on Run subcommand (auto-advance through issues, pause on failure); --enable-flag / --disable-flag repeatable args on Run subcommand for runtime feature flag overrides; --bypass-review global flag (session-only, skips review council); generate_completions() and cmd_completions() for shell tab-completion output; cmd_mangen() for roff man page generation; Completions and Mangen subcommands; Commands::Team { action } variant added for team subcommands; mod cli_team declared; Commands::SyncTemplates { provider, check, dry_run } variant added; 5 parse tests for sync-templates surface; 14 parse tests for team subcommand surface  [Issue #18, #83, #85, #143, #328, #665, #706]
│   ├── cli_team.rs                        # clap subcommand types for `maestro team`; TeamAction enum (List, New, Explain, Manage, Launch) with all CLI arguments; --json flag on list/explain; --yes / --issue / --issues / --max-parallel flags on launch; --tier flag (user|project) on new; --extends / --implementer / --reviewer / --docs flags on new  [Issue #665]
│   ├── commands/                          # Command handler modules (one per CLI subcommand)
│   │   ├── mod.rs                         # Module re-exports; `mod doctor` widened to `pub mod doctor` to allow integration-test access; `pub mod team` added; `pub(crate) mod agent_provider_map` added  [Issue #663, #665, #1000]
│   │   ├── agent_provider_map.rs          # `enabled_agent_ids()` + `build_agent_provider_map()` relocated from `src/tui/app/mod.rs`; builds the per-agent provider map for headless team-launch without a TUI dependency. Now lives in `crates/maestro-core/src/` with `provider_for_agent()` (moved from `commands/run.rs`); `commands::agent_provider_map` re-exports it  [Issue #1000, #1306]
│   │   ├── clean.rs                       # cmd_clean(): prune orphaned worktrees and stale log files
│   │   ├── dashboard.rs                   # cmd_dashboard(): launch the TUI dashboard; wires MinimaxQuota into App best-effort via App::with_minimax_quota  [Issue #769]
│   │   ├── doctor.rs                      # cmd_doctor(): run preflight checks and print report; `pub async fn run_health_check(agent_ids: &[String]) -> Vec<AgentHealthCheck>` library entry point for orchestration pre-flight  [Issue #663]
│   │   ├── init.rs                        # cmd_init(): scaffold maestro.toml; delegates to src/init/; accepts --reset flag; calls scaffold_templates_and_report(project_root) and ensure_gitignore_and_report() after Fresh and Merged writes to drop .maestro/templates/ mirror and the .gitignore runtime block  [Issue #505, #708, #1151]
│   │   ├── logs.rs                        # cmd_logs(): stream or tail session log files
│   │   ├── queue.rs                       # cmd_queue(): interactive work-queue management
│   │   ├── resume.rs                      # cmd_resume(): re-attach to a paused session
│   │   ├── run.rs                         # cmd_run(): validate preflight then launch a session; minimax_quota_path() raised to pub(crate) for reuse  [Issue #769]
│   │   ├── setup.rs                       # cmd_setup(): guided first-run configuration wizard
│   │   ├── slack.rs                       # cmd_slack(): test Slack webhook notification delivery
│   │   ├── slash.rs                       # SlashCommandRunner: executes /review and other slash commands against a PR; integrates with review::parse to extract the maestro-review JSON block  [Issue #327]
│   │   ├── status.rs                      # cmd_status(): print current session and queue state; pub fn format_cost_report(state: &MaestroState) -> String — pure formatter with per-provider BTreeMap rollup by agent_id; cmd_cost delegates to it  [Issue #769]
│   │   ├── sync_templates/                # `maestro sync-templates` subcommand: renders canonical .maestro/templates/commands/*.md per provider and writes results to provider target dirs; records SHA-256 checksums in .maestro/templates.lock  [Issue #706]
│   │   │   ├── mod.rs                     # CLI entry point: cmd_sync_templates(SyncTemplatesArgs); dispatches to SyncRunner with real filesystem
│   │   │   ├── registry.rs                # PROVIDERS: &[ProviderEntry] (6 providers: claude, codex, opencode, qwen, ollama, minimax), COMMANDS: &[&str]; entries_for(filter) applies --provider filter
│   │   │   ├── banner.rs                  # with_banner(rendered, command) -> String; prepends AUTO-GENERATED banner comment to rendered output
│   │   │   ├── lockfile.rs                # Lockfile, FileEntry, sha256_hex(); reads/writes .maestro/templates.lock (TOML, deterministic, sorted keys)
│   │   │   ├── diff.rs                    # line_diff(expected, actual) -> String; used by --check mode to report drift to stderr
│   │   │   ├── runner.rs                  # SyncRunner, SyncFs trait, RealFs (rejects symlinks), SyncOutcome, SyncTemplatesError; --check re-renders + diffs; --dry-run prints planned writes; OpenCode uses NullRules (skipped with tracing::warn!)
│   │   │   └── runner_tests.rs            # FakeFs + integration tests for SyncRunner covering all flag combinations and provider filtering
│   │   ├── turboquant.rs                  # cmd_turboquant(): run TurboQuant compression diagnostics
│   │   ├── trust.rs                       # cmd_trust()/cmd_untrust(): workspace trust gate CLI (#1045); shows executable-bearing config values verbatim, records/revokes consent in the user-level trust store; --yes skips the prompt
│   │   └── team.rs                        # cmd_team(): dispatch arm for all `maestro team` subcommands; SchedulerRunner trait + ProductionSchedulerRunner impl for headless `team launch --yes` execution; routes TeamAction variants to list/new/explain/manage/launch handlers; `ProductionSchedulerRunner::run_issue` now injects a factory with the populated `agent_providers` map via `agent_provider_map::build_agent_provider_map()`  [Issue #665, #1000]
│   ├── config/                            # maestro.toml parsing — split from the former config.rs monolith  [Issue #29, #40, #41, #43, #38, #143, #275, #437, #473, #525, #710, #712, #713, #718]
│   │   ├── mod.rs                         # Module facade; re-exports all Config types (ModelsConfig, GatesConfig, ReviewConfig, ViewsConfig, etc.); re-exports run_startup_migration() and MigrationResult from migrate.rs; find_and_load_with_path() / find_and_load_in_with_path(); legacy find_and_load() / find_and_load_in() shims; Config::save dispatches via fs::metadata (NotFound/empty → save_fresh; otherwise → save_into_existing); Config::save_into_str(&self, original_text) comment-preserving overlay merge via overlay.rs; Config::save_into_existing(path) atomic-write wrapper; Config::save_fresh(path) fast path for new installs; pub mod schema; mod toml_edit_helpers  [Issue #712, #713, #718]
│   │   ├── views.rs                       # ViewsConfig struct; agent_graph_enabled: bool with custom Default impl returning true (flipped from false in v0.25.1 #710); #[serde(default = "fn")] attribute; loaded from [views] table; Config gains views field  [Issue #525, #710]
│   │   ├── migrate.rs                     # Startup config migration for v0.25.1+ defaults: run_startup_migration(path) idempotently adds agent_graph_enabled = true to [views] when absent via ensure_field (toml_edit_helpers); comment-, blank-line-, and key-order-preserving rewrite via toml_edit::DocumentMut; security-hardened: rejects symlinks and non-regular files via symlink_metadata(), refuses files > 1 MiB; uses tempfile::NamedTempFile (O_EXCL) for atomic write to close TOCTOU window; returns MigrationOutcome enum (NoChange / Migrated); loads byte-identity test group via #[path] include  [Issue #710, #718]
│   │   ├── migrate_tests.rs               # Sibling test module loaded via #[path] from migrate.rs; fixtures and unit tests for run_startup_migration: symlink rejection, oversized-file rejection, already-migrated no-op, missing-section insertion, idempotency round-trip  [Issue #710]
│   │   ├── migrate_byte_identity_tests.rs # Byte-identity test group for plan_v0_25_1_migration: verifies that already-migrated TOML round-trips byte-for-byte (no reformatting); loaded via #[path] include from migrate.rs  [Issue #718]
│   │   ├── adapt.rs                       # AdaptConfig and related adaptation config types
│   │   ├── behavior.rs                    # BehaviorConfig + LaunchBehaviorConfig; `[behavior.launch]` keys (`default_produce_pr`, `default_interaction`); Config::launch_defaults() helper consumed by the Issue Launch dialog overlay  [Issue #733]
│   │   ├── agents.rs                      # Multi-agent config: AgentEntry, AgentKind; per-provider field sets (command/base_url/model/env/extra_args/permission_mode/allowed_tools/sandbox/json/ephemeral/profile/config_overrides/cli_flags/request_timeout_secs/api_key_env)  [Issue #549]
│   │   ├── agents_upgrade.rs              # Agent config upgrade helpers: plan_agent_config_upgrade() rewritten on ensure_field (toml_edit_helpers); formatting-preserving — comments, blank lines, and key order are retained; AgentConfigUpgradePlan shape unchanged; misleading "Normalized by Maestro" banner removed from the partial-upgrade branch; tests extracted to agents_upgrade_tests.rs sibling  [Issue #718]
│   │   ├── agents_upgrade_tests.rs        # Sibling test module loaded via #[path] from agents_upgrade.rs; unit tests for plan_agent_config_upgrade extracted from agents_upgrade.rs  [Issue #718]
│   │   ├── toml_edit_helpers.rs           # Shared pub(crate) helper for single-key comment-preserving TOML edits: ensure_field(doc, table_path, key, value) inserts the key only when absent, returns EnsureOutcome enum (Inserted / AlreadyPresent); ~80 LOC prod + inline unit tests  [Issue #718]
│   │   ├── budget.rs                      # Budget config types
│   │   ├── experimental.rs                # ExperimentalConfig (azure_devops flag; retired in v0.24.0)
│   │   ├── flags.rs                       # FlagsConfig (flattened HashMap<String, bool>) loaded from [flags] table
│   │   ├── gates.rs                       # GatesConfig, CompletionGatesConfig, CompletionGateEntry, CiAutoFixConfig
│   │   ├── github.rs                      # GitHub provider config types
│   │   ├── models.rs                      # ModelsConfig; label-based model routing config
│   │   ├── modes.rs                       # Permission mode config types
│   │   ├── notifications.rs               # NotificationsConfig
│   │   ├── overlay.rs                     # Diff-walker algorithm for comment-preserving TOML overlay merge; walks a toml_edit Document tree and applies only the keys that differ between the original and updated Config, leaving unknown sections, comments, and blank lines intact  [Issue #712]
│   │   ├── overlay_dynamic.rs             # Comment-preserving round-trip writer for dynamic sections (teams, plugins, agents); uses toml_edit to splice spliced/added/removed entries into the live document without disturbing surrounding comments or ordering; gated behind the `dynamic-config-reorder` Cargo feature (off-by-default for one release); tests load fixtures from tests/fixtures/dynamic_config/  [Issue #790]
│   │   ├── plugins.rs                     # PluginsConfig
│   │   ├── project.rs                     # ProjectConfig (language/languages/build_command/test_command/run_command fields written by `maestro init --reset`)
│   │   ├── review.rs                      # ReviewConfig
│   │   ├── runtime.rs                     # ProviderConfig (kind, organization, az_project); LoadedConfig { config, path } returned by find_and_load_with_path()
│   │   ├── sessions.rs                    # SessionsConfig; guardrail_prompt; ContextOverflowConfig; HollowRetryPolicy/HollowRetryConfig; merge_legacy_hollow(); SessionsConfigRaw shadow struct for custom Deserialize
│   │   ├── tests.rs                       # Integration-level config parse tests; declares mod for all split test modules
│   │   ├── tests/                         # Config test modules split by domain to stay under the 400-LOC guardrail
│   │   │   ├── agents.rs                  # Tests for multi-agent config parsing (AgentEntry, AgentKind, per-provider fields)
│   │   │   ├── configuration_doc.rs       # Doc-integrity tests for docs/configuration.md: every TOML block parses as valid TOML; every relative link resolves on disk (Issue #674)
│   │   │   ├── core.rs                    # Core Config round-trip and minimal-TOML parse tests
│   │   │   ├── experimental.rs            # Tests for ExperimentalConfig (azure_devops flag, backwards-compat)
│   │   │   ├── notifications_views.rs     # Tests for NotificationsConfig and ViewsConfig parsing; views_config_defaults_when_section_absent expects true; views_config_in_memory_default_is_true  [Issue #710]
│   │   │   ├── orchestration.rs           # Tests for orchestration-related config (teams, modes, plugins)
│   │   │   ├── roundtrip.rs               # Serde roundtrip tests: serialize → deserialize → compare for all Config sub-tables
│   │   │   ├── roundtrip_overlay.rs       # 12 overlay-merge tests via Config::save_into_str: verifies comments, blank lines, key order, and unknown sections are preserved across a full Config round-trip through fixture files in tests/fixtures/config_roundtrip/  [Issue #712]
│   │   │   ├── roundtrip_overlay_single_key.rs  # 3 focused tests for single-key overlay mutations (save_into_str on partial changes); guards against regression where only one field differs  [Issue #712]
│   │   │   ├── roundtrip_role_overrides.rs  # TUI-driven round-trip tests for role_overrides: empty map omits bare header, populated map survives save/reload, passthrough preserves existing keys through EntryState; add + edit tests added in #901  [Issue #872, #901]
│   │   │   ├── sessions_layout.rs         # Tests for SessionsConfig sub-tables (hollow_retry, context_overflow, conflict, completion_gates)
│   │   │   └── turbo_adapt_paths.rs       # Tests for TurboQuantConfig and AdaptConfig field parsing
│   │   ├── schema.rs                      # FieldSchema, FieldKind, TableSchema, DefaultValue, Validator types; Presentation enum (Subtabs | Rows) renderer hint; FieldKind::Map { entry_fields } and FieldKind::VecOfStruct { entry_fields } dynamic-cardinality variants; DefaultValue::Empty marker for dynamic sections; FieldSchema.presentation: Option<Presentation> field; FieldSchema::resolved_presentation() const method; pub(crate) validate_url_or_empty and validate_non_empty validators; pub(crate) const PROJECT_TABLE: TableSchema — canonical schema for the Project settings tab; inline unit tests moved to schema_tests.rs sidecar  [Issue #713, #715, #789]
│   │   ├── schema_tests.rs                # Sidecar test module for schema.rs loaded via `#[path]`; split from inline mod tests to keep schema.rs under the 400-LOC cap; covers: all static dotted paths resolve on default Config, enum defaults within allowed variants, help-text style, DefaultValue/FieldKind compatibility (including Empty + Map/VecOfStruct), no duplicate dotted paths, validator purity, Presentation resolution for Map/VecOfStruct/static variants, Debug stability, and const-constructibility of dynamic FieldKind variants  [Issue #789]
│   │   ├── schema/                        # Submodule tree for the config schema registry  [Issue #713]
│   │   │   ├── docs_render.rs             # Pure renderer module: walks a TableSchema and emits a Markdown table block; used by the autogen system to produce AUTOGEN-marked sections in docs/configuration.md  [Issue #717]
│   │   │   ├── docs_render_tests.rs       # Sibling test module for docs_render.rs loaded via `#[path]`; unit tests for the renderer covering all FieldKind leaf variants and NestedTable flattening  [Issue #717]
│   │   │   ├── docs_render_dynamic_tests.rs # Sibling test module loaded via `#[path]`; insta + unit tests for `FieldKind::Map` and `FieldKind::VecOfStruct` dynamic-section rendering (heading, prose, entry-field table)  [Issue #793]
│   │   │   ├── dynamic.rs                 # `FieldKind::FlattenedMap` schema variant — entries live at the parent table level directly (used for `agents.<id>` and `modes.<id>`); `AGENTS_TABLE` and `MODES_TABLE` const schemas; `truncated_titles` helper for sub-tab strip overflow when 12+ entries; `ROLE_OVERRIDE_FIELDS` const (5 fields: agent, mode, model_override, prompt_addendum, fallback_agent) added as the 5th slot in `TEAMS_ENTRY_FIELDS` via `FieldKind::Map { entry_fields: ROLE_OVERRIDE_FIELDS }` — fully editable as of #901  [Issue #792, #872, #901]
│   │   │   ├── theme.rs                   # `TUI_THEME_OVERRIDES_FIELDS` const slice — 28 optional color-override `FieldSchema` entries for `[tui.theme.overrides]`; each field accepts a named color, hex string, or 256-color index; default rendered as `unset` via `DefaultValue::Str("")`  [Issue #788]
│   │   │   └── registry/                  # Const &'static [TableSchema] registry covering 17 tables / 52 fields
│   │   │       ├── mod.rs                 # Registry module facade; re-exports the combined table slice
│   │   │       ├── core.rs                # Core registry entries: adapt, agents, budget, gates, github, models, modes, notifications, plugins, project, review, runtime, sessions, tui, turboquant, views
│   │   │       └── extras.rs              # Extended registry entries (experimental, flags)
│   │   ├── trust.rs                       # Workspace trust gate (#1045): content_hash (SHA-256), ExecutableFinding inventory of all executable-bearing config keys (agents command/env/extra_args, plugins[].run, completion_gates, gates.test_command, review commands; built-in claude/codex/qwen/opencode binaries exempt), TrustStore (trusted.toml in the platform config dir, keyed by canonical path + content hash), evaluate()/refuse_untrusted(); consent + refusal helpers split into trust_consent.rs, tests in trust_tests.rs
│   │   ├── trust_consent.rs               # Consent surface for the trust gate (#1045): ensure_interactive_consent() prints findings verbatim and prompts [y/N] (non-TTY fails closed), refuse_untrusted() bails with the verbatim value list; default-store wrappers resolve TrustStore::with_default_path()
│   │   ├── trust_tests.rs                 # Sidecar tests for trust.rs + trust_consent.rs (#1045): hash stability, inventory coverage per key family, store roundtrip/revoke/replace, evaluate re-prompt on file change, refusal listing
│   │   ├── tui.rs                         # TuiConfig (theme, mascot_style "sprite"|"ascii", default "sprite")
│   │   └── turboquant.rs                  # TurboQuantConfig
│   ├── continuous.rs                      # ContinuousModeState and ContinuousFailure structs; state machine for --continuous / -C flag: auto-advances to next ready issue, pauses loop on failure waiting for user decision (skip / retry / quit)  [Issue #85]
│   ├── budget.rs                          # BudgetEnforcer: per-session and global budget checks; `mod projector`, `mod quota_snapshot` declared; `check_pre_spawn()` + `PreSpawnDecision` added  [Phase 3, Issue #848]
│   │   ├── projector.rs                   # Budget pre-spawn projector — pure fns; projects remaining headroom before a session starts  [Issue #848]
│   │   ├── quota_snapshot.rs              # `QuotaSnapshot` trait — provider-agnostic read interface for quota state; implemented by MiniMax quota  [Issue #848]
│   │   ├── sanitize.rs                    # Value-clamp primitives shared between budget projector and TUI rollup; deduped from inline clamping logic  [Issue #854]
│   │   └── test_support.rs               # `#[cfg(test)]` shared `FakeProviderQuotaSnapshots` fake — eliminates per-module duplicate fakes  [Issue #854]
│   ├── tui/budget_prespawn.rs             # Pre-spawn budget gate modal widget: renders [y]es/[n]o/[s]kip confirmation overlay before session spawn when projected spend exceeds threshold  [Issue #850]
│   ├── tui/budget_banner.rs               # 80% global budget banner widget: top-chrome warning strip rendered when aggregate spend crosses 80% of the configured total budget  [Issue #850]
│   ├── doctor.rs                          # Preflight checks: CheckSeverity, CheckResult, DoctorReport, run_all_checks(), print_report(); validate_preflight() (public, fails fast on required check failures); build_claude_cli_result() (pub(crate), pure/testable); check_claude_cli() elevated to Required severity; build_gh_auth_result() (pure, testable); check_az_identity(); 10 check functions  [Issue #49, #34, #52]
│   ├── git.rs                             # GitOps trait, CliGitOps: commit and push operations; list_remote_branches() on GitOps trait and CliGitOps impl — filters remote refs by prefix for orphan branch detection; has_commits_ahead(branch, base) on GitOps trait and CliGitOps impl — checks whether a branch has commits not yet on base (wired into auto-PR zero-commit gate by #520); WIP_SUBJECT_PREFIX/SUFFIX constants; three new GitOps trait methods: backup_wip(branch) creates a WIP sentinel commit, amend_clean_and_push(branch) amends the WIP commit with final content and pushes, head_is_wip_backup(branch) detects whether HEAD is a WIP sentinel; CliGitOps impls for all three; `--` separator before branch positional in all git push calls and leading-`-` refusal in commit_and_push() for flag-injection hardening; MockGitOps extracted to git_mock.rs; unit tests extracted to git_tests.rs  [Phase 3, Issue #159, #514, #520, #562]
│   ├── git_mock.rs                        # MockGitOps: extracted from git.rs to keep both files under the 400-LOC cap; configurable per-method stubs (with_commits_ahead(), with_backup_wip(), with_amend_clean_and_push(), with_head_is_wip_backup()); used by unit tests and App::with_git_ops() test builder  [Issue #562]
│   ├── git_tests.rs                       # Unit tests for git.rs extracted to sibling file (attached via #[cfg(test)] #[path]); covers commit_and_push flag-injection refusal, backup_wip sentinel subject line, amend_clean_and_push happy path, head_is_wip_backup predicate, and -- separator presence in push argv  [Issue #562]
│   ├── models.rs                          # ModelRouter: label-based model routing  [Phase 3]
│   ├── prompts.rs                         # PromptBuilder: structured issue prompts with task-type detection; ProjectLanguage enum; detect_project_language(); default_guardrail(); resolve_guardrail()  [Phase 3, Issue #43]
│   ├── util/                              # Shared utility helpers
│   │   ├── mod.rs                         # Module facade; re-exports formatting and validation helpers
│   │   ├── formatting.rs                  # String formatting utilities (truncate, etc.)
│   │   ├── sanitize.rs                    # sanitize_log(): strips ASCII control chars (replace-with-space) from external `git`/`gh` stderr before it reaches the activity log; defeats terminal-escape / label-spoofing (#514 LOW-1). Hoisted out of auto_pr.rs in #562 so completion_git.rs can re-use without a cross-sibling pub(super) import  [Issue #514, #562]
│   │   └── validation.rs                  # Input validation helpers
│   ├── sanitize/                          # Output-sanitization pipeline; compiled unconditionally  [Issue #142]
│   │   ├── mod.rs                         # Module facade
│   │   ├── analyzer.rs                    # Sanitization analysis logic
│   │   ├── config.rs                      # Sanitization configuration types
│   │   ├── reporter.rs                    # Sanitization report builder
│   │   ├── scanner.rs                     # Content scanner
│   │   ├── screen.rs                      # TUI screen for sanitize results
│   │   └── types.rs                       # Shared sanitize types
│   ├── settings/                          # Settings persistence layer: reads/writes .claude/settings.json  [Issue #490]
│   │   ├── mod.rs                         # Module facade; re-exports SettingsStore, FsSettingsStore, CavemanModeState
│   │   ├── claude_settings.rs             # CavemanModeState enum (ExplicitTrue/ExplicitFalse/Default/Error); SettingsStore trait; FsSettingsStore impl with atomic writer for .claude/settings.json; toggle_caveman_mode()
│   │   └── claude_settings_tests.rs       # Sibling test module (attached via #[path]); unit tests for CavemanModeState parse/round-trip and FsSettingsStore read/write/toggle
│   ├── flags/                             # Feature flag registry and runtime store  [Issue #141, #146]
│   │   ├── mod.rs                         # Flag enum (7 variants: ContinuousMode, AutoFork, CiAutoFix, ReviewCouncil, ModelRouting, ContextOverflow, TurboQuant); FlagSource enum (Default, Config, Cli); serde serialization; default_enabled(), description(), name(), all() helpers  [Issue #714, #716]
│   │   └── store.rs                       # FeatureFlags store; source tracking per flag; HashMap-based resolution: CLI override > config file > compile-time defaults; source(), all_with_source() methods
│   ├── adapt/                             # Adapt pipeline: onboard existing projects to maestro workflow  [Issue #87-95, #371]
│   │   ├── mod.rs                         # Module exports; cmd_adapt() CLI entry point; adapt pipeline orchestration including scaffold phase  [Issue #371]
│   │   ├── types.rs                       # AdaptPlan, AdaptReport, TechDebtItem, AdaptConfig, ScaffoldFileStatus, ScaffoldedFile, ScaffoldResult type definitions  [Issue #371]
│   │   ├── scanner.rs                     # Project scanner Phase 1: detect language, framework, existing issues, CI config
│   │   ├── analyzer.rs                    # Claude-backed analyzer Phase 2: builds structured adapt plan from scan results
│   │   ├── planner.rs                     # Adaptation planner Phase 3: maps analyzer output to actionable plan steps
│   │   ├── materializer.rs               # Plan materializer Phase 4: creates GitHub issues and milestones; GhMaterializer struct; ensure_labels() auto-creates missing labels before issue creation; STANDARD_LABEL_COLORS constant defines canonical hex colors for all maestro labels  [Issue #93, #348]
│   │   ├── scaffolder.rs                  # Scaffold phase: ProjectScaffolder trait, ClaudeScaffolder impl, write_scaffold_files(); generates project files from adapt plan  [Issue #371]
│   │   ├── prompts.rs                     # Claude prompt builders for analyzer, planner, and scaffold phases  [Issue #371]
│   │   └── knowledge.rs                   # Knowledge-base compression (Phase 2.6): consumes AdaptReport + ProjectProfile; produces KnowledgeBase (six token-budgeted sections); write_knowledge_file() writes .maestro/knowledge.md; auto-loaded by SessionPool::try_promote as a system-prompt component; 1 MiB size cap, symlink rejection, TOCTOU-safe load, envelope-wrapped injection  [Issue #347]
│   ├── init/                              # Project tech-stack auto-detection used by `maestro init --reset` and the Settings TUI action; includes template scaffolding since #708  [Issue #505, #708]
│   │   ├── mod.rs                         # Module facade; RenderOutcome enum (Fresh | Merged); render_or_merge() top-level orchestration used by CLI and TUI; re-exports scaffold_templates_and_report()  [Issue #505, #708]
│   │   ├── detector.rs                    # DetectedStack enum (Rust, Node, Python, Go); ProjectDetector trait; FsProjectDetector probes marker files (Cargo.toml, package.json, pyproject.toml/requirements.txt/setup.py, go.mod); FakeProjectDetector for tests
│   │   ├── walk.rs                        # find_project_root(): walks ancestors looking for known marker files
│   │   ├── ignore.rs                      # ensure_runtime_gitignore(): keeps maestro's five runtime paths out of the user's .gitignore status noise; appends only missing entries inside a marked # --- maestro --- block, refill-in-place on partial re-run; idempotent  [Issue #1151]
│   │   ├── ignore_tests.rs                # Sibling unit tests for ignore.rs (attached via #[cfg(test)] #[path]); covers create, per-line dedup, user-content preservation, unterminated last line, byte-identical no-op, and partial-block refill  [Issue #1151]
│   │   ├── template.rs                    # StackDefaults per stack (language, build_command, test_command, run_command); render_template() produces a complete maestro.toml string including [views]\nagent_graph_enabled = true (default-on since v0.25.1 #710)  [Issue #505, #710]
│   │   ├── template_tests.rs              # Sibling test module extracted from template.rs to stay under the 400-LOC cap (attached via #[cfg(test)] #[path]); covers render_template output for all DetectedStack variants  [Issue #710]
│   │   ├── scaffold.rs                    # Scaffolder trait + FsScaffolder impl; scaffold_templates_dir() writes template/.maestro/templates/ mirror into the project root; template_relative_paths() enumerates embedded paths; files embedded via include_bytes! at build time — works for `cargo install` binaries; idempotent: reports Created / Skipped per file; path-traversal hardening rejects any relative path escaping the target dir  [Issue #708]
│   │   ├── scaffold_tests.rs              # Sibling unit tests for scaffold.rs (attached via #[cfg(test)] #[path]); covers fresh write, idempotency (Skipped), and path-traversal rejection  [Issue #708]
│   │   └── merge.rs                       # MergeReport; merge_toml() merges detected defaults into an existing TOML string — adds missing keys, never overwrites user-set keys
│   ├── templates/                         # Canonical command-template render engine  [Issue #701]
│   │   ├── mod.rs                         # Public API: `render_for_provider(provider, command)` + `render_command_in(root, provider, command)` + `render_command_for_rules(root, rules, command)`; sandbox-validates the `command` parameter before path traversal; the third entry point allows sync-templates to render with a `&'static dyn TemplateProviderRules` directly (no provider instantiation)
│   │   ├── error.rs                       # `TemplateError` enum (thiserror); variants: UnknownPlaceholder, InvalidPlaceholder, SandboxEscape, IncludeCycle, ManifestMissing, ManifestParse, FileMissing, Io, UnterminatedPlaceholder, UnsupportedByProvider, UnsupportedManifestVersion  [Issue #701]
│   │   ├── manifest.rs                    # `Manifest::load(path)` parses `.maestro/templates/manifest.toml` into typed structs; `#[serde(deny_unknown_fields)]` on all TOML tables  [Issue #701]
│   │   ├── rendered_cache.rs              # `RenderedTemplateStore` trait + `DiskRenderedTemplateStore` impl + `FakeRenderedStore` test double; disk impl reads pre-rendered template bodies from the provider's cache dir; injected into `SessionPool::try_promote` for HTTP-generic providers (Issue #707)
│   │   ├── provider_rules/
│   │   │   ├── mod.rs                     # `TemplateProviderRules` trait (per-provider placeholder validation + unsupported-feature guard); `NullRules` fail-closed stub; `null_rules()` free fn returning `&'static NullRules`; re-exports `ClaudeRules`, `codex_rules()`, and `http_generic_rules()`; `read_sandboxed` + `read_skill_body` shared helpers (consolidates three near-identical per-file readers); Unix-gated `symlink_escape_is_rejected_by_starts_with_check` test  [Issue #701, #703, #704, #705, #727]
│   │   │   ├── claude.rs                  # `ClaudeRules` — concrete `TemplateProviderRules` impl for Claude Code; `include()` delegates to `read_sandboxed`; 8 unit tests  [Issue #703, #727]
│   │   │   ├── codex.rs                   # `CodexRules` — concrete `TemplateProviderRules` impl for Codex; `target_dir()=None`; `invoke_subagent` inlines as `## Sub-task`; `hook_gate` emits provider-neutral bash path; `include()` delegates to `read_sandboxed`; `skill_link` delegates to `read_skill_body`; `subagent_list` delegates to `subagent_list::load_subagent_list_markdown()`  [Issue #704, #727, #728]
│   │   │   ├── http_generic.rs            # `HttpGenericRules` — shared `TemplateProviderRules` for HTTP-transport providers (Ollama, MiniMax) and Qwen; `target_dir()=None`; `hook_gate` emits orchestrator instruction text (not a shell command); `include()` delegates to `read_sandboxed`; `skill_link` delegates to `read_skill_body`; `subagent_list` delegates to `subagent_list::load_subagent_list_markdown()`  [Issue #705, #727, #728]
│   │   │   └── subagent_list.rs           # Shared `{{SUBAGENT_LIST}}` renderer; `render_subagent_list_default(&[ManifestSubagent])` — pure fn, table header + rows, pipeline order, no trailing newline; `load_subagent_list_markdown()` — parses manifest and delegates; 7 unit tests  [Issue #728]
│   │   └── renderer/
│   │       ├── mod.rs                     # Placeholder-expansion engine; `MAX_INCLUDE_DEPTH = 8`; `render_template()` entry point; include-cycle detection  [Issue #701]
│   │       ├── tokenize.rs                # Hand-written tokenizer (no regex); splits template source into `Token::Literal` / `Token::Placeholder` / `Token::Include` variants; detects unterminated placeholder delimiters  [Issue #701]
│   │       └── tests/
│   │           ├── mod.rs                 # 21 unit tests covering literal pass-through, placeholder expansion, unknown-placeholder errors, include depth limit, sandbox escape rejection, cycle detection, and null-rules fail-closed behaviour  [Issue #701]
│   │           └── fakes.rs               # `FakeProviderRules` test double for `TemplateProviderRules`; configurable allow/deny lists for placeholder and provider capability checks  [Issue #701]
│   ├── updater/                           # Self-upgrade subsystem  [Issue #118]
│   │   ├── mod.rs                         # UpgradeState state machine (Idle, Checking, UpdateAvailable, Downloading, Installing, Done, Failed); ReleaseInfo type (tag_name, download_url, body); pub mod declarations for error/lock/replace  [Issue #499]
│   │   ├── checker.rs                     # UpdateChecker trait; GitHubReleaseChecker (hits GitHub Releases API); version parsing via semver comparison; asset names use Rust target triples (e.g. aarch64-apple-darwin); checksum file resolves to sha256sums.txt; check_for_update() async entry point  [Issue #118, #233]
│   │   ├── error.rs                       # Typed UpdateError enum (thiserror); variants: Io, TempFile, Rename, CurrentExe, Download, NoAsset, Checksum, Lock  [Issue #499]
│   │   ├── installer.rs                   # Installer holds Arc<dyn BinaryReplacer>; install_with_backup delegates replacement via spawn_blocking; download_and_install returns typed UpdateError; tar.gz extracted via flate2 + tar pipeline  [Issue #118, #233, #499]
│   │   ├── installer_tests.rs             # Split test module loaded via #[path] from installer.rs; unit tests for Installer using MockBinaryReplacer  [Issue #499]
│   │   ├── lock.rs                        # UpdateLock RAII guard; lock file acquired with O_NOFOLLOW + O_CLOEXEC flags to prevent symlink attacks and fd leaks  [Issue #499]
│   │   ├── replace.rs                     # BinaryReplacer trait; AtomicBinaryReplacer impl using NamedTempFile + atomic rename for safe in-place binary replacement  [Issue #499]
│   │   └── restart.rs                     # RestartBuilder and RestartCommand: pure, testable command construction for post-upgrade re-exec; no side effects until .execute() is called
│   ├── gates/                             # Completion gates framework  [Phase 3, Issue #40]
│   │   ├── mod.rs                         # Module exports
│   │   ├── types.rs                       # Gate types: TestsPass, FileExists, FileContains, PrCreated, Command; is_required(), display_name(), from_config_entry(); GateResult derives Serialize/Deserialize for session persistence  [Issue #104]
│   │   ├── runner.rs                      # Gate evaluation runner; Command match arm
│   │   └── untrusted.rs                   # UntrustedGateRunner (#1045): fail-closed GateCheck for untrusted workspaces — TestsPass/Command gates fail with a "not trusted" message, FileExists/FileContains still run; trust-store hash sensitivity tests

│   ├── provider/                          # Multi-provider abstraction layer  [Issue #29]
│   │   ├── mod.rs                         # create_provider factory, detect_provider_from_remote
│   │   ├── types.rs                       # ProviderKind enum; provider-agnostic Issue, PullRequest, CiStatus, CheckRun, MergeMethod, ReviewEvent types
│   │   ├── azure_devops/                  # Azure DevOps provider backed by `az` CLI
│   │   │   ├── mod.rs                     # AzDevOpsClient implementation of RepoProvider; work items, iterations, PRs, tags, CI, logs, and merge dispatch
│   │   │   ├── ci.rs                      # Azure Pipelines run parsing, per-definition CI aggregation, CheckRun mapping, branch ref normalization  [Issue #466]
│   │   │   ├── issues.rs                  # Work item creation helpers and Azure tags field construction
│   │   │   ├── iterations.rs              # Azure Boards iteration parsing, filtering, milestone conversion
│   │   │   ├── merge.rs                   # MergeMethod → `az repos pr update` argument mapping  [Issue #466]
│   │   │   ├── pr.rs                      # Azure PR JSON parsing and review vote mapping
│   │   │   ├── tests.rs                   # Azure DevOps provider tests and MockAzRunner
│   │   │   └── tests/                     # Split Azure DevOps test modules
│   │   │       ├── ci_merge.rs
│   │   │       ├── iterations.rs
│   │   │       ├── pull_requests.rs
│   │   │       └── tags.rs
│   │   └── github/                        # GitHub provider backed by `gh` CLI
│   │       ├── mod.rs                     # GitHub provider module exports
│   │       ├── client.rs                  # Public GitHub client facade and stable re-exports
│   │       ├── ci.rs                      # Legacy CiCheck helpers, CI parsing, CI fix prompt helpers
│   │       ├── gh_argv.rs                 # Pure `gh` argv construction helpers and wire tests
│   │       ├── labels.rs                  # LabelManager: ready→in-progress→done/failed lifecycle transitions
│   │       ├── merge.rs                   # Legacy merge/conflict helpers
│   │       ├── pr.rs                      # PR body creation, PR retry policy, orphan branch parsing
│   │       ├── redaction.rs               # Secret redaction helpers for GitHub command output
│   │       ├── transport.rs               # RepoProvider trait, GhCliClient core, transport dispatch
│   │       ├── types.rs                   # GitHub issue, milestone, label, session-mode, and pending-PR types
│   │       └── transport/                 # GitHub transport implementation and mocks
│   │           ├── ci_merge.rs            # RepoProvider CI/log/merge methods for GhCliClient
│   │           ├── cli.rs                 # GhCliClient constructor and command runner
│   │           ├── cli_impl.rs            # Main GhCliClient RepoProvider implementation
│   │           ├── cli_tests.rs           # GhCliClient tests
│   │           ├── errors.rs              # gh auth/error classification
│   │           ├── errors_tests.rs        # gh error classification tests
│   │           ├── mock.rs                # Mock RepoProvider facade for tests
│   │           ├── parsing.rs             # Shared GitHub JSON parsing helpers
│   │           └── mock/                  # Mock provider implementation and focused test modules
│   ├── mascot/                            # Pixel-art and ASCII mascot rendering subsystem  [Issue #473-476]
│   │   ├── mod.rs                         # Module facade; MascotStyle enum (Sprite | Ascii) re-exported; pub mod sprites
│   │   ├── animator.rs                    # Frame-advance animation timer for mascot sequences
│   │   ├── frames.rs                      # AsciiMascotFrames (renamed from MascotFrames); MASCOT_ROWS_ASCII / MASCOT_WIDTH_ASCII constants (old MASCOT_ROWS / MASCOT_WIDTH aliases removed)  [Issue #476]
│   │   ├── state.rs                       # MascotState: tracks current animation state and frame index
│   │   ├── tests.rs                       # Unit tests for mascot module
│   │   ├── widget.rs                      # MascotWidget; style: MascotStyle field; with_style() builder; render_sprite() path (128×128 pixel grid) and render_ascii() path  [Issue #473]
│   │   ├── sprites.rs                     # sprite() / pixel() accessors; embeds 128×128 RGBA byte arrays from sprites/ at compile time  [Issue #474]
│   │   └── sprites/                       # Compiled pixel-art sprite data (128×128 px each)  [Issue #474]
│   │       ├── conducting.bin
│   │       ├── error.bin
│   │       ├── happy.bin
│   │       ├── idle.bin
│   │       ├── sleeping.bin
│   │       └── thinking.bin
│   ├── milestone_health/                  # Milestone dependency-graph health-check analysis layer  [Issue #500]
│   │   ├── mod.rs                         # Module facade; re-exports public analysis types
│   │   ├── types.rs                       # Shared types: DorField, DorIssueReport, GraphAnomaly, HealthReport
│   │   ├── dor.rs                         # DOR checker: validates required issue sections (Overview, Acceptance Criteria, Blocked By, etc.) per DOR spec
│   │   ├── dor/
│   │   │   └── tests.rs                   # Unit tests for DOR checker
│   │   ├── graph.rs                       # Dependency-graph parser, level-computer, and cycle-detector; reads "Blocked By" sections from issue bodies
│   │   ├── graph/
│   │   │   └── tests.rs                   # Unit tests for graph parser and cycle detection
│   │   ├── patch.rs                       # Deterministic patch generator: produces a corrected milestone description from a HealthReport; 7 insta snapshot tests
│   │   ├── report.rs                      # HealthReport aggregation: combines DOR results and graph anomalies into a single report struct
│   │   └── snapshots/                     # Insta snapshot files for patch generator tests  [Issue #500]
│   │       ├── maestro__milestone_health__patch__tests__milestone_health__patch_add_missing_issue.snap
│   │       ├── maestro__milestone_health__patch__tests__milestone_health__patch_cycle_break.snap
│   │       ├── maestro__milestone_health__patch__tests__milestone_health__patch_no_anomalies_canonical.snap
│   │       ├── maestro__milestone_health__patch__tests__milestone_health__patch_preserves_completed.snap
│   │       ├── maestro__milestone_health__patch__tests__milestone_health__patch_sequence_parallel.snap
│   │       ├── maestro__milestone_health__patch__tests__milestone_health__patch_sequence_sequential.snap
│   │       └── maestro__milestone_health__patch__tests__milestone_health__patch_wrong_level_fix.snap
│   ├── modes/                             # Session mode definitions and resolution  [Phase 3]
│   │   └── mod.rs                         # builtin_modes, resolve_mode, mode_from_labels
│   ├── notifications/                     # Interruption and notification system  [Phase 3]
│   │   ├── mod.rs                         # Module exports; pub mod desktop added  [Issue #487]
│   │   ├── types.rs                       # Notification levels: Info, Warning, Critical, Blocker
│   │   ├── dispatcher.rs                  # Notification dispatcher
│   │   ├── desktop.rs                     # DesktopNotifier trait; NotifyError enum; OsascriptNotifier (macOS, /usr/bin/osascript via spawn_blocking); sanitize_applescript() (escapes \, ", \n, \r, \t; drops C0 controls); truncate() (title ≤128, body ≤256 chars); FakeNotifier (#[cfg(test)])  [Issue #487]
│   │   └── slack.rs                       # Slack webhook notification sender
│   ├── orchestration/                     # L1–L3 orchestration layer: team dispatch, cost estimation, and cross-issue scheduling  [Issue #663]
│   │   ├── mod.rs                         # Module root; re-exports dispatch, cost, and core types
│   │   ├── types.rs                       # `Primitive`, `TeamInput`, `TeamOutput`, `TeamRole` enums
│   │   ├── contracts.rs                   # `SubagentResult`, `SubagentError`, `Finding`, `ReviewVerdict`, `NewIssueDraft`
│   │   ├── team.rs                        # `TeamConfig`, `RoleBinding`, `RoleOverride` TOML schema; `#[derive(Default)]` on `RoleBinding`  [Issue #663]
│   │   ├── team_role_overrides.rs         # Soft cross-table validator: `RoleOverrideField` enum (Agent/Mode/FallbackAgent), `RoleOverrideWarning` struct, `validate_role_overrides(&HashMap<String, TeamConfig>, agents, modes) -> Vec<RoleOverrideWarning>`; empty/whitespace = inherit (no warning); `RoleOverrideWarning::message(&BTreeSet<String>)` enumerates configured ids (cap 6 + overflow) so inline warnings list valid options instead of just `unknown <kind>`; wired into settings/mod.rs::save_config; Save proceeds on soft warnings  [Issue #908, #909, #912]
│   │   ├── team_role_overrides_tests.rs   # Sibling test file split from team_role_overrides.rs to keep production file ≤ 400 LOC; covers validator branches + message-enrichment cases  [Issue #912]
│   │   ├── loader.rs                      # Three-tier loader (built-in → user → project), `extends` resolution, cycle detection; file-size cap on TOML reads; validate_preset_name() enforced in write_user_preset() and write_project_preset()  [Issue #665]
│   │   ├── validation.rs                  # Load-time validation rules
│   │   ├── scheduler.rs                   # L3 cross-issue scheduler; `Scheduler::levels()` accessor returns topo-sorted issue levels; `Scheduler::agent_for_issue(app_default: &str) -> String` resolves Implementer binding → fallback_agent → app default chain  [Issue #881]
│   │   ├── dag.rs                         # DAG construction, edge classification, topo levels, cycle check
│   │   ├── dag_tests.rs                   # Inline tests for DAG construction and topo sort
│   │   ├── preflight.rs                   # Pre-flight validation pipeline
│   │   ├── run.rs                         # `TeamRun`, `IssueRunState` lifecycle
│   │   ├── orchestrator.rs                # L2 per-issue orchestrator (Claude session driver)
│   │   ├── dispatch.rs                    # L1 subagent dispatch: `DispatchContext`, `dispatch_subagent`, `compose_prompt`, `parse_result`  [Issue #663]
│   │   ├── dispatch_tests.rs              # Inline tests for dispatch module  [Issue #663]
│   │   ├── dispatch_permissions.rs        # Which permission a dispatched team role runs with: its mode's own, else an allow-listed one inherited from its agent (`with_agent_permissions`, `inherited_mode`)  [Issue #1519]
│   │   ├── dispatch_stream_tests.rs       # Stream-json dispatch against a scripted `claude` stub: argv contract, final-JSON payload, provider-named errors, permission allow-list table  [Issue #1519]
│   │   ├── cost.rs                        # Token + USD cost estimate: `estimate_tokens`, `estimate_cost_usd`, and 4 `pub const`s  [Issue #663]
│   │   ├── adapt_pipeline.rs              # Adapt pipeline integration helpers
│   │   └── primitives/                    # One Rust file per primitive; each owns a `run()` state machine
│   │       ├── mod.rs                     # Primitive registry; Send bound added to PrimitiveMachine trait for tokio task compatibility  [Issue #665]
│   │       ├── pipeline.rs                # `pipeline` state machine
│   │       ├── fan_out.rs                 # `fan-out` state machine
│   │       ├── single_pass.rs             # `single-pass` state machine
│   │       └── verdict_only.rs            # `verdict-only` state machine
│   ├── plugins/                           # Plugin and hook execution system  [Phase 3]
│   │   ├── mod.rs                         # Module exports
│   │   ├── hooks.rs                       # HookPoint enum: SessionStarted, SessionCompleted, TestsPassed, ContextOverflow, etc.  [Issue #12]
│   │   └── runner.rs                      # PluginRunner: executes external plugin commands per hook point
│   ├── prd/                               # PRD model, persistence, and markdown export  [Issue #321]
│   │   ├── mod.rs                         # Module facade; re-exports Prd, PrdStore, PrdExporter
│   │   ├── model.rs                       # Prd struct and field types; serde Serialize/Deserialize
│   │   ├── store.rs                       # PrdStore: JSON persistence under .maestro/prd/
│   │   ├── export.rs                      # PrdExporter: renders a Prd to a markdown document
│   │   ├── ingest.rs                      # PRD ingestion: parses and normalizes incoming PRD content
│   │   ├── discover.rs                    # PRD discovery: locates PRD documents in the project tree
│   │   └── sync.rs                        # PRD sync: keeps persisted PRD store in sync with discovered sources
│   ├── review/                            # Review pipeline  [Phase 3, Issue #327, #328]
│   │   ├── mod.rs                         # Module exports; re-exports ReviewConfig, ReviewDispatcher
│   │   ├── apply.rs                       # apply_review(): applies accepted concern patches to the worktree  [Issue #327]
│   │   ├── audit.rs                       # ReviewAudit: records accept/reject decisions and writes audit log  [Issue #327]
│   │   ├── bypass.rs                      # BypassGuard: enforces --bypass-review policy; logs bypass events  [Issue #328]
│   │   ├── council.rs                     # ReviewCouncil: parallel multi-reviewer orchestration
│   │   ├── dispatch.rs                    # ReviewDispatcher: single reviewer execution and config
│   │   ├── parse.rs                       # parse_review_comment(): extracts maestro-review JSON block from PR comment body  [Issue #327]
│   │   └── types.rs                       # ReviewReport, Concern, ConcernSeverity, ReviewOutcome types; schema mirrors docs/api-contracts/review-comment.json  [Issue #327]
│   ├── session/
│   │   ├── mod.rs                         # Module exports (includes pool, worktree, health, retry, context_monitor, fork)
│   │   ├── manager.rs                     # Claude CLI process management; handles ContextUpdate events; thinking_start field tracks Thinking block duration; handle_event() emits rich activity messages with file paths, elapsed times for tool calls, and thinking duration on block end; current_activity reflects "Thinking..." while a thinking block is active; emits "STATUS: OLD → NEW" activity log entries when session state changes; 1-line wire in ManagedSession::handle_event() appends CallLogEntry via Session::append_call_log  [Phase 3, Issue #102, #202, #868]
│   │   ├── parser.rs                      # stream-json output parser; parses system events for context usage; parses "thinking" message type into StreamEvent::Thinking; extracts command field from Bash tool input as command_preview (truncated to 60 chars); `pub fn extract_session_id(line) -> Option<String>` added (#737)  [Phase 3, Issue #102, #737]
│   │   ├── pool.rs                        # Session pool: max_concurrent, queue, auto-promote; branch tracking; guardrail_prompt field; set_guardrail_prompt(); merged into system prompt in try_promote(); find_by_issue_mut(); decrements flash_counter on each session per render tick and emits STATUS activity log entries on state transitions; `interactions: Vec<InteractionSession>` field; `find_active_interaction_by_issue()`; `create_interaction_session` (worktree), `clone_active_interaction`, `upsert_interaction` (with terminated-resurrection guard)  [Phase 3, Issue #40, #43, #202, #734, #738]
│   │   ├── pr_capture.rs                  # PrCapture: intercepts stream-json output to detect when a session posts a /review PR comment and stores the raw comment body for the review pipeline  [Issue #327]
│   │   ├── types.rs                       # Session state machine; fork fields (parent_session_id, child_session_ids, fork_depth); ContextUpdate StreamEvent; GatesRunning and NeedsReview status variants; CiFix variant; CiFixContext struct (pr_number, issue_number, branch, attempt); ci_fix_context field on Session; StreamEvent::Thinking { text } variant; command_preview: Option<String> field on StreamEvent::ToolUse; GateResultEntry struct (gate, passed, message); gate_results: Vec<GateResultEntry> field on Session; NeedsPr variant — non-terminal status indicating PR creation failed and is queued for retry; flash_counter: u8 field on Session — decremented each render tick to drive border-flash effect on state transition; worktree_path: Option<PathBuf> field on Session with #[serde(default)] — set at FailedGates transition so the recovery modal can surface the path; CallLogEntry struct (timestamp, kind, payload); CallLogKind enum; Session.call_log: Vec<CallLogEntry> (capped at 500 via append_call_log); render_event_payload() with 10 KB per-text-field cap; `SessionMode` enum (OneShot | Interactive) + `From<bool>`  [Phase 3, Issue #40, #41, #102, #104, #159, #202, #560, #868, #734]
│   │   ├── worktree.rs                    # Git worktree isolation: WorktreeManager trait, GitWorktreeManager, MockWorktreeManager  [Phase 1]
│   │   ├── health.rs                      # HealthMonitor: stall detection, HealthCheck trait  [Phase 3]
│   │   ├── retry.rs                       # RetryPolicy: configurable max retries and cooldown; hollow field owns HollowRetryConfig (replaces flat hollow_max_retries); effective_max() dispatches by policy + session intent; 18 unit tests  [Phase 3, Issue #275]
│   │   ├── cleanup.rs                     # CleanupManager: orphaned worktree detection and removal  [Phase 3]
│   │   ├── image.rs                       # Image attachment helpers: VALID_IMAGE_EXTENSIONS constant, path validation, base64 encoding for multimodal session prompts
│   │   ├── logger.rs                      # SessionLogger: logs ContextUpdate events; logs Thinking events with "THINKING:" prefix; per-session timestamped file logging; cleanup_old_logs refuses symlinked/non-dir roots and only removes old <uuid>.log files  [Phase 3, Issue #102, #1031]
│   │   ├── logger_tests.rs                # unit tests for `logger.rs` (sibling via `#[path]`): log_event coverage, list_logs, cleanup_old_logs symlink/non-dir guards and entry filter  [Issue #1031]
│   │   ├── context_monitor.rs             # ContextMonitor trait + ProductionContextMonitor: tracks per-session context usage, overflow and commit-prompt thresholds  [Issue #12]
│   │   ├── fork.rs                        # SessionForker trait + ForkPolicy: auto-fork on overflow, continuation prompt builder, max depth enforcement  [Issue #12]
│   │   ├── role.rs                        # Role enum (5 variants: Orchestrator, Implementer, Reviewer, QA, Unknown) + derive_role() keyword classifier; Session::role field (O(1) lookup at render time)  [Issue #538]
│   │   ├── team_runner.rs                 # `TeamLauncher` trait + `run_team()` fn; walks `Scheduler` levels with a `tokio::sync::Semaphore` capped at `max_parallel`; `TeamOutcome`, `IssueFailure` result types  [Issue #881]
│   │   ├── team_runner_tests.rs           # 5 inline unit tests for `run_team`: happy path, partial failure, semaphore cap, empty levels, single-issue level  [Issue #881]
│   │   ├── interaction.rs                 # `InteractionSession`, `TurnRole`, `CloseReason`, `TurnRecord`, `TurnState` types; `new()` / `is_active()` constructors; `queued_terminator` field; `signal_terminator()` / `fire_terminator()` state-machine methods; `settled_banner()` helper for the settled-from status text; `interactive_banner()` on `Session`; `InteractionState` removed in #950  [Issue #734, #739, #950]
│   │   ├── interaction_lifecycle.rs       # `InteractionLifecycleEvent` enum: `PrLinkedToIssue` (emitted when a PR marker terminates an active interaction), `WorktreeWiped` (scaffold for #740), `SessionClosed` (scaffold for #741)  [Issue #739]
│   │   ├── interaction_tests.rs           # Unit tests for `interaction.rs` extracted to sibling file via `#[path]` to stay under the 400-LOC cap; covers terminator state machine and Idle-path wiring  [Issue #739]
│   │   └── interaction_turn.rs            # Per-turn agent loop on the `AgentProvider` seam (#751 rewired #737): `InteractionSession::send_turn(provider)` delegates to `provider.run` with `resume_session_id`; `build_turn_request`; `TurnEvent` / `TurnError`; session_id binds from `AgentRunResult`; `interaction.turn` tracing span (#742); degraded mode  [Issues #737, #751, #742]
│   ├── state/
│   │   ├── mod.rs                         # Module exports (includes file_claims, progress)
│   │   ├── file_claims.rs                 # File claim system: FileClaimManager, conflict prevention  [Phase 1]
│   │   ├── progress.rs                    # SessionProgress: phase tracking (Analyzing, Implementing, Testing, CreatingPR)  [Phase 3]
│   │   ├── store.rs                       # JSON state persistence; pub fn migrate(&mut state) -> Result<()> called from load(); rejects future-version files; migrates version=0 (pre-v0.27.0, no `version` key) → CURRENT_STATE_VERSION=1 on first read  [Issue #665]
│   │   └── types.rs                       # State types; fork_lineage HashMap; record_fork, fork_chain, fork_depth methods; pending_prs: Vec<PendingPr> field on MaestroState — persisted to JSON state for PR retry recovery; pending_completions: Vec<PendingIssueCompletion> field with #[serde(default)] — persists in-flight auto-PR work across maestro restarts (3 round-trip tests); version: u32 field + CURRENT_STATE_VERSION const + default_state_version() + manual Default impl added for state versioning; `interactions: Vec<InteractionSession>` field on MaestroState with `#[serde(default)]` (backward-compatible)  [Issue #12, #159, #514, #665, #734]
│   ├── tui/
│   │   ├── mod.rs                         # Event loop; keybindings; handle_screen_action() rewritten; command processing loop; launch_session_from_config(); FetchSuggestionData async handler spawns background GitHub fetch for ready/failed counts and milestone progress; spawns async version check on startup via check_for_update() — result delivered as VersionCheckResult data event; key handlers for upgrade flow (confirm/decline banner); CompletionSummary key-intercept branch: [f] collects NeedsReview sessions and calls spawn_gate_fix_session() for each then transitions to Overview, [i] opens issue browser, [r] opens prompt input, [l] switches to Overview (activity log view), [Enter]/[Esc] returns to dashboard via transition_to_dashboard(), [q] quits; failed-gates recovery modal key-intercept handled by input_handler; ContinuousPause key-intercept overlay: [s] skip, [r] retry, [q] quit continuous loop; RefreshSuggestions branch sets loading_suggestions=true and queues FetchSuggestionData; exit path checks once_mode — exits immediately when true, otherwise shows CompletionSummary overlay; "All Issues" navigation always creates a fresh IssueBrowserScreen to prevent stale milestone filters leaking across navigation contexts; PromptInputScreen always created with injected history so Up/Down arrow recall works correctly; F-key bar actions wired (F1–F10, Alt-X); per-tick flash_counter decrement dispatched to session pool; pub mod theme; pub mod widgets; pub mod shell_launcher; RunAdaptScaffold command dispatch; background task handlers for FetchMilestoneHealthIssues and PatchMilestoneDescription; pub(crate) mod agent_graph wired; command-pump arm spawns TeamLauncher and posts TeamLaunchResult  [Phase 3, Issue #31-33, #46-48, #35, #38, #83, #84, #85, #86, #104, #117, #118, #124, #202, #218, #232, #371, #500, #526, #560, #881]
│   │   ├── team_runner_glue.rs            # `RealTeamLauncher`: production bridge implementing `TeamLauncher`; wraps `data_tx + ProviderConfig` so the TUI command-pump can hand off to `run_team()`  [Issue #881]
│   │   ├── agent_graph/                   # Agent graph visualization module (productionized in #526)
│   │   │   ├── mod.rs                     # Module facade; re-exports pub(crate) items; phase-offset and aspect-ratio fixes applied  [Issue #526]
│   │   │   ├── model.rs                   # GraphNode, GraphEdge, NodeId, NodeKind, Positioned data types; build_graph() signature changed to &[&Session] (issue #527)  [Issue #526, #527]
│   │   │   ├── layout.rs                  # Viewport struct; Layout trait; ConcentricLayout impl (inner agent ring, outer file ring, barycenter sort); cell_aspect() returns 0.5 for aspect-ratio correction  [Issue #526]
│   │   │   ├── animation.rs               # Stateless animation helpers; SessionRenderInfo (Clone) snapshot struct carrying tick + session_state + role field (added #539); edge_color() derives LightCyan/Cyan/DarkGray pulse on tool-use prefix match (tick % 6 < 5); node_animation_style() returns per-tick BOLD/BOLD|REVERSED flash for Completed/Errored and braille spinner glyph for Running via graph_node_frame(); all items pub(super)  [Issue #529, #539]
│   │   │   ├── personalities.rs           # Per-role 6×6 ghost sprite grids, role_color(), and role_abbrev() (3-char ASCII fallback); lifted from the now-removed ADR-002 spike and productionized; implements ADR-002  [Issue #539]
│   │   │   ├── label_placement.rs         # LabelPlacement: computes the largest angular gap between all outbound edges from an agent node and places the #NNN chip at the midpoint of that gap (north fallback when no edges); anchor shifted by (1 − cos θ) / 2 × label_width to avoid the edge bundle on east/west placements; place_file_label() decides per-side anchor (right-half grows rightward, left-half grows leftward, center band centered) using FILE_LABEL_DEAD_BAND and FILE_LABEL_BORDER_MARGIN_CELLS constants; truncate_with_ellipsis() trims labels that overshoot the outward span  [Issue #567, #568]
│   │   │   ├── render.rs                  # ratatui Canvas renderer; draws edges as Lines, agent nodes as Rectangles + labels, file nodes as label-only (no marker rectangle, label anchored at p.y per #569); sprite/abbrev rendering via personalities module; status_modifier() helper; single-agent fallback card; 80×24 min-size guard; signature extended with use_nerd_font: bool, tick: usize, sessions: &[&Session]; Running node labels carry braille/ASCII spinner glyph; edge pulse on current_activity; Completed/Errored flash via parity-modulated BOLD/BOLD|REVERSED; tests extracted to render_tests.rs sibling; agent chip placement delegated to label_placement::LabelPlacement; file-arm labels placed via label_placement::place_file_label; draw_sprite_on_canvas takes inner_cols and inner_rows to derive viewport-relative row_step and x_offset; LABEL_RADIUS_SPRITE removed, replaced with SPRITE_LABEL_BUFFER_CELLS  [Issue #526, #527, #529, #539, #567, #568, #569, #576]
│   │   │   ├── render_tests.rs            # Sibling test file for draw_agent_graph; linked via #[cfg(test)] #[path = "render_tests.rs"] mod tests in render.rs  [Issue #529]
│   │   │   ├── render_sprite_tests.rs     # Viewport-aware sprite-geometry tests (Issue #576): 7 behavioral assertions for sprite contiguity, height budget, and horizontal centering across 80×24, 120×40, 200×60. Helpers: render_buffer_sized, agent_col, sprite_cells. Linked via #[cfg(test)] #[path = "render_sprite_tests.rs"] mod sprite_tests in render.rs  [Issue #576]
│   │   │   └── render_label_placement_tests.rs  # Regression tests for label_placement: agent_label_does_not_overlap_south_edge and agent_label_does_not_overlap_south_edge_nerd_font pin corrected placement via insta snapshots; linked via #[cfg(test)] #[path = "render_label_placement_tests.rs"] mod label_placement_tests in render.rs  [Issue #567]
│   │   ├── app/                           # App state module (split across multiple files)
│   │   │   ├── mod.rs                     # App struct; nav_stack: NavigationStack field (replaces confirm_exit_return_mode); navigate_to(), navigate_back(), navigate_back_or_dashboard(), navigate_to_root() navigation methods; gh_auth_ok: bool; AUTH_RECOVERY_HINT constant; cap-coincidence note rehydrated on App::new(); theme: Theme; pending_prs: Vec<PendingPr>; config_path: Option<PathBuf> field carries the resolved maestro.toml path for settings save; set_config_path() setter; process_pending_pr_retries(); trigger_manual_pr_retry(); last_pr_created_marker: Option<PathBuf> field (polls ~/.maestro/last-pr-created); mascot_style: MascotStyle field hydrated in apply_config(); desktop_notifier: Arc<dyn DesktopNotifier>; notify_error_flash: Option<(String, Instant)>; with_desktop_notifier() test builder; tick_notify_error() drains take_last_error() and surfaces status-bar flash + LogLevel::Warn activity-log entry; OsascriptNotifier::new() wired in App::configure(); milestone_health_screen: Option<MilestoneHealthScreen> field + None init; attempted_pr_issue_numbers: HashSet<u64> in-process idempotency guard (prevents duplicate auto-PR attempts per run); rehydrates pending_issue_completions from persisted MaestroState on App::new(); mirrors pending_issue_completions back in sync_state(); pub mod auto_pr declaration; pub mod pushup_marker declaration; pub mod gate_retry declaration; pub mod completion_git declaration; git_ops: Box<dyn GitOps> field (production wires CliGitOps; tests inject MockGitOps via with_git_ops() test builder); shell_launcher: Arc<dyn ShellLauncher> field + with_shell_launcher() test setter; gate_runner field + with_gate_runner() test setter; call_log_state: CallLogState field for per-agent call-log viewer; `poll_interaction_auto_nav()` checks `lifecycle::poll_auto_nav` on the active interaction screen and emits `ScreenAction::Pop` when teardown is done  [Issue #12, #31-33, #35, #38, #40, #41, #43, #46-48, #52, #83, #84, #85, #86, #102, #104, #118, #123, #158, #159, #342, #437, #473, #487, #500, #514, #520, #545, #560, #562, #868, #741]
│   │   │   ├── types.rs                   # TuiMode enum (+ CompletionSummary, ContinuousPause, MilestoneHealth, AgentGraph, GateOutputViewer(Uuid), TeamWizard, CallLog(Uuid) variants) with breadcrumb_label() method; NavigationStack struct (push/pop/peek/clear/breadcrumbs, cap 32); TuiCommand enum (+ RunAdaptScaffold, FetchMilestoneHealthIssues, PatchMilestoneDescription, SendInteractionTurn); TuiDataEvent enum (+ AdaptScaffoldResult, MilestoneHealthIssuesFetched, MilestoneHealthPatched, InteractionTurnEvent, InteractionTurnComplete); SuggestionDataPayload; CompletionSummaryData; CompletionSessionLine (+ worktree_path: Option<PathBuf>); GateFailureInfo; has_failed_gates() and first_failed_gates_session() helpers on CompletionSummaryData; PendingIssueCompletion upgraded from pub(crate) to pub with Serialize/Deserialize/Clone/Debug derives (required for state persistence in #514); ScreenState gains team_wizard_screen field  [Issue #342, #371, #500, #514, #527, #560, #664, #868, #738]
│   │   │   ├── budget.rs                  # Budget enforcement helpers within App
│   │   │   ├── ci_polling.rs              # poll_ci_status() CI auto-fix loop using CiCheck trait; decide_ci_action(); spawn_ci_fix_session()  [Issue #41, #123]
│   │   │   ├── clipboard_action.rs        # App::copy_focused_response() + App::copy_focused_response_enabled() predicate; CopyOutcome enum (Success, NoContent, NotEnded, Failed); set_copy_toast() / tick_copy_toast() with COPY_TOAST_TTL_MS = 2_000  [Issue #482]
│   │   │   ├── completion_pipeline.rs     # check_completions() config-driven gate evaluation with per-gate logging; persists worktree_path onto session at FailedGates transition; calls backup_wip_before_gates() BEFORE gate_runner.run_gates() then replaces the old commit_and_push() block with amend_or_commit_and_push()  [Issue #40, #104, #560, #562]
│   │   │   ├── completion_git.rs          # App::backup_wip_before_gates(): calls git_ops.backup_wip(branch) to create a WIP sentinel commit preserving all model work before gates run; App::amend_or_commit_and_push(): amends the WIP commit on success or leaves it in place on gate failure so the worktree is always recoverable; sanitize_log imported from src/util/sanitize.rs (#562 hoisted it out of auto_pr.rs)  [Issue #562]
│   │   │   ├── completion_summary.rs      # build_completion_summary(); populates gate_failures for FailedGates sessions (was NeedsReview only); transition_to_dashboard() calls navigate_to_root() to clear nav stack  [Issue #342, #560]
│   │   │   ├── context_overflow.rs        # Context overflow detection and fork triggering
│   │   │   ├── data_handler.rs            # handle_data_event(); data_tx/data_rx channel; SuggestionData, VersionCheckResult, UpgradeResult, AdaptScaffoldResult handlers; Milestones event routed to milestone_health_screen (in addition to milestone_screen); MilestoneHealthIssuesFetched and MilestoneHealthPatched event handlers; CiErrorLogFetched arm updates CiErrorReviewScreen fetch phase; TeamLaunchResult arm routes to wizard's apply_launch_result; InteractionTurnEvent/InteractionTurnComplete arms apply turn events to the live interaction screen + activity log, upsert session on completion  [Issue #371, #500, #695, #881, #738]
│   │   │   ├── event_handler.rs           # Top-level event dispatch and tick handling; dispatches desktop notification on StreamEvent::Completed (title: "Session complete: #N <label>", body: "Cost $X.XX — N files changed") and StreamEvent::Error (title/body from error message)  [Issue #487]
│   │   │   ├── event_handler_tests.rs     # 4 integration tests for desktop notification dispatch using FakeNotifier  [Issue #487]
│   │   │   ├── gate_retry.rs              # App::retry_completion_gates(session_id): re-runs post-completion gates against a retained worktree; invoked by [g] in the failed-gates recovery modal  [Issue #560]
│   │   │   ├── helpers.rs                 # Shared App helper utilities
│   │   │   ├── auto_pr.rs                 # Auto-PR pipeline (#514, #520): pr_url() helper, sanitize_log import from src/util/sanitize.rs (function moved out in #562; re-exposes the #514 LOW-1 regression-mitigation at the new completion_git.rs call sites), App::run_auto_pr() — decides whether to create a PR; calls has_commits_ahead(worktree_path, branch, base_branch) between the AC4 PR-already-exists preflight and the issue-resolution step (zero-commit gate, #520); detects existing open PRs via list_prs_for_branch(), logs the PR URL on success, surfaces every gate-skip and error path with explicit activity-log entries, appends manual-recovery hint on general error; worktree_path: Option<PathBuf> arg threaded from PendingIssueCompletion  [Issue #514, #520, #562]
│   │   │   ├── auto_pr_tests.rs           # Behavior tests for auto_pr.rs (10 tests covering AC1, AC4, AC6, AC7, G.1–G.3: PR URL logged, existing-PR detection, recovery hint, idempotency guard, silent-gate logging; +2 from #520: auto_pr_zero_commits_skips_pr_with_visible_message, auto_pr_git_check_error_falls_through_to_create_pr)  [Issue #514, #520]
│   │   │   ├── issue_completion.rs        # on_issue_session_completed(): thin entry point (~150 LOC) that delegates auto-PR work to auto_pr::run_auto_pr(); accepts worktree_path: Option<PathBuf> arg and threads it into run_auto_pr; skips PR creation for CI-fix sessions  [Issue #514, #520]
│   │   │   ├── issue_completion_tests.rs  # Unit tests for issue_completion.rs (original 3 tests preserved; new auto-PR behavior tests moved to auto_pr_tests.rs)  [Issue #514]
│   │   │   ├── plugins.rs                 # Hook point invocation via PluginRunner
│   │   │   ├── pr_retry.rs                # process_pending_pr_retries() exponential back-off; trigger_manual_pr_retry(); transition_to_permanently_failed() extracted helper  [Issue #159, #545]
│   │   │   ├── pushup_marker.rs           # PushupMarker: polls ~/.maestro/last-pr-created; parses via PrMarker::read (src/work/pr_marker.rs) — tolerates legacy markers that lack issue_number; consumed-once — maestro deletes after dispatch; `poll_last_pr_created_marker` now terminates a matching active interaction session (emits `PrLinkedToIssue`) before enqueuing the existing `PrCreated` event; `drive_interaction_terminator` bridge calls `lifecycle::on_terminator_signaled` on the active interaction screen  [Issue #545, #735, #739, #741]
│   │   │   ├── review.rs                  # ReviewCouncil integration and gate-fix session spawning
│   │   │   ├── session_lifecycle.rs       # Session promotion, state transitions, activity log forwarding
│   │   │   ├── session_spawners.rs        # spawn_gate_fix_session(); build_gate_fix_prompt(); launch_session_from_config(); spawn_resume_implement_session(line) spawns a /implement #N --continue session against the retained worktree  [Issue #560, #695]
│   │   │   ├── session_spawners_resume_tests.rs  # Tests for spawn_resume_implement_session() and create_gate_fix_session(); split from session_spawners.rs to keep it under the 400-line cap  [Issue #695]
│   │   │   ├── ci_error_review.rs         # App::open_ci_error_review(); App::handle_ci_error_review_confirm(); FailingPrSnapshot; bridges CI monitor key event to CiErrorReviewScreen and spawn_ci_fix_session  [Issue #695]
│   │   │   ├── ci_error_review_tests.rs   # Tests for ci_error_review.rs; split into sibling file to stay under the 400-line cap  [Issue #695]
│   │   │   ├── settings_actions.rs        # SettingsStore-backed App methods extracted from app/mod.rs to keep it under the file-size cap: with_settings_store(), caveman_mode(), process_pending_caveman_toggle()  [Issue #482]
│   │   │   ├── tests.rs                   # App-level unit tests; 3 new defense-in-depth navigate_to tests for AgentGraph mode gate; 12 new tests for failed-gates summary and worktree_path plumbing  [Issue #527, #560]
│   │   │   └── work_assigner.rs           # WorkAssigner integration: topo-sort, issue queueing
│   │   ├── theme.rs                       # Theme module: Theme struct (resolved color fields), ThemeConfig (preset + overrides), ThemePreset (Dark, Light), ThemeOverrides (per-field optional color overrides), SerializableColor (named/hex/indexed), ColorCapability; fkey_badge_bg and fkey_badge_fg optional override fields for F-key bar badge styling; milestone_gauge_color() derives a completion-aware color (green=high, yellow=mid, red=low) with inverted semantics relative to budget gauges; builds ratatui Color values from maestro.toml [tui.theme] block  [Issue #38, #218, #299]
│   │   ├── activity_log.rs                # Scrollable activity log widget with LogLevel color coding; LogLevel::Thinking variant (green / accent_success color, distinct from Error); ActivityLog::draw() accepts use_nerd_font: bool to gate chip_glyph rendering; role-colored chip span inserted before message text for subagent-dispatch entries  [Phase 1, Issue #102, #543]
│   │   ├── call_log/                      # Per-agent call-log viewer module (Issue #868)
│   │   │   ├── mod.rs                     # Public facade; event-payload formatters (render_event_payload with 10 KB per-field cap) and module re-exports
│   │   │   ├── state.rs                   # CallLogState: scrollable list state for call-log entries (capped at 500); scroll helpers
│   │   │   └── draw.rs                    # ratatui renderer: draws the CallLog overlay, entry rows, and formatted payload panel
│   │   ├── clipboard.rs                   # Clipboard trait + SystemClipboard impl (arboard); strip_ansi() helper strips ANSI escape sequences from response text before copy  [Issue #482]
│   │   ├── clipboard_toast.rs             # Toast renderer: 2-second status-bar overlay confirming clipboard copy success or failure  [Issue #482]
│   │   ├── cost_dashboard.rs              # Cost dashboard widget: per-session and aggregate cost display  [Phase 3]
│   │   ├── dep_graph.rs                   # ASCII dependency graph visualization  [Phase 3]
│   │   ├── detail.rs                      # Session detail view  [Phase 3]
│   │   ├── fullscreen.rs                  # Fullscreen session view with phase progress overlay  [Phase 3]
│   │   ├── help.rs                        # Help overlay widget with keybinding reference  [Phase 3]
│   │   ├── icons.rs                       # Thin re-export shim: re-exports IconId, IconPair, icon_pair(), get(), get_for_mode() from src/icons.rs and init_from_config(), use_nerd_font() from src/icon_mode.rs so existing tui:: import paths remain valid after the registry was extracted  [Issue #307, #308]
│   │   ├── input_handler.rs               # Top-level key event dispatcher extracted from mod.rs; KeyAction enum (Consumed, Quit); handle_key() dispatches to overlay handlers, mode-specific input, global shortcuts, and screen dispatch in priority order; all Esc handlers use navigate_back_or_dashboard() via NavigationStack; 'c' key arm in handle_overview_keys() triggers copy_focused_response(); [e] key arm in CI monitor context calls open_ci_error_review(); handle_completion_summary() branches on has_failed_gates() — success path unchanged, failure path routes to handle_completion_summary_failed_gates(); handle_completion_summary_failed_gates() handles [s] open shell, [g] retry gates, [r] spawn resume session, [v] open GateOutputViewer, [q] close modal; handle_gate_output_viewer() handles paged scroll and [q]/[Esc] exit; [L] chord on Detail navigates to CallLog mode; handle_call_log() dispatcher (scroll + [q]/[Esc] exit); `switcher_target()` helper routes a live Interactive session from the switcher to its chat screen instead of Detail view (#950/#930); regression test updated for RunTeam round-trip; sibling test added for Err path  [Issue #342, #482, #560, #695, #868, #881, #950]
│   │   ├── keybinding_hints.rs            # Dim-aware hint bar span builder; keybinding_hints_spans() emits '[c] Copy' dimmed when no response is available or session is still streaming  [Issue #482]
│   │   ├── log_viewer.rs                  # Full-screen scrollable log viewer widget
│   │   ├── markdown.rs                    # markdown-to-ratatui rendering module; convert Markdown content to terminal-friendly widgets; wrap_and_push_text() performs width-aware word wrapping when appending text spans to a line buffer
│   │   ├── marquee.rs                     # Horizontally scrolling marquee text widget
│   │   ├── panels.rs                      # Split-pane panel view; fork depth indicator in title; overflow warning in context gauge; GatesRunning (Cyan), NeedsReview (LightYellow), and CiFix (LightMagenta) status colors; panel_border_type() returns thick borders for the focused grid panel; ▸ indicator rendered on the selected panel title; border flashes (amber) for 4 render ticks when flash_counter > 0 on state transition  [Issue #12, #40, #41, #202]
│   │   ├── ui.rs                          # ratatui rendering; budget display, TUI mode switching, notification banners, screen rendering branches; draw_upgrade_banner() renders upgrade notification states (available, downloading, installing, done, failed) as a top-of-screen banner with version info and [y]/[n] confirmation prompts; draw_gh_auth_warning() renders a persistent top-of-screen banner when gh CLI is not authenticated; CompletionSummary render branch draws the Run summary (session_summary::draw_session_summary, full area, non-interactive) with completion_footer_spans() keys: success path [i][r][l][q] and others; failed-gates path [s][g][r][v][q] (#1496 replaced the overlay); ContinuousPause render branch and continuous pause overlay; bottom bar split into info bar (agent count, cost, elapsed) and DOS-style F-key legend bar; draw_fkey_bar() renders amber-badged key names (F1–F10, Alt-X) with responsive width truncation; HelpBarContext struct drives context-aware keybinding dimming in the help bar; breadcrumb trail rendered in status bar from nav_stack.breadcrumbs() using TuiMode::breadcrumb_label(); should_show_dashboard_mascot_panel() / dashboard_mascot_panel_width() style-aware panel gate; passes MascotStyle through draw_mascot_block(), HomeScreen::set_mascot(), LandingScreen::set_mascot(); rendering arm for TuiMode::MilestoneHealth; rendering arm for TuiMode::GateOutputViewer dispatches to gate_output_viewer::draw(); draw() render-time gate reads views.agent_graph_enabled and dispatches to agent_graph::render::draw_agent_graph or falls back to panels view; AgentGraph dispatch arm threads crate::icon_mode::use_nerd_font(), spinner_tick, and &sessions into draw_agent_graph; dispatcher arm for TuiMode::CallLog(id) dispatches to call_log::draw::draw_call_log; Interaction arm calls InteractionScreen::set_view() with InteractionView built from the live Session each frame (#950)  [Phase 3, Issue #31-33, #83, #84, #85, #104, #118, #158, #218, #342, #473, #500, #527, #529, #560, #868, #950]
│   │   ├── navigation/                    # Keyboard navigation and focus management  [Issue #37]
│   │   │   ├── mod.rs                     # Module exports for navigation subsystem
│   │   │   ├── focus.rs                   # Focus management: FocusManager, focus ring, widget focus state
│   │   │   ├── keymap.rs                  # Keymap definitions: action-to-key bindings, context-sensitive keymaps; F-key bar actions registered (F1 Help, F2 Summary, F3 Full, F4 Costs, F5 Tokens, F6 Deps, F9 Pause, F10 Kill, Alt-X Exit); KeyBindingGroup, InlineHint, FKeyRelevance, ModeKeyMap, global_keybindings() LazyLock  [Issue #218]
│   │   │   └── mode_hints.rs              # mode_keymap() builds ModeKeyMap for a given TuiMode + optional session status; maps TuiMode variants to mode labels, F-key visibility rules, and context-sensitive inline hints; consumes screen_bindings from KeymapProvider::keybindings(); 'c Copy' hint added to Overview mode; MilestoneHealth mode-hint entry added; AgentGraph mode-hint arm added; Overview hint bar gains '[g] Graph' when views.agent_graph_enabled = true; AgentGraph hint bar advertises '[Esc] Back  [g] Panels'; GateOutputViewer mode-hint arm added ([↑↓] Scroll, [q] Close); CiErrorReview mode-hint arm added ([Enter] Launch Fix, [Esc] Cancel); TeamWizard mode-hint arm added (replaces the planned copy_keybinding_hint.rs extension — this file was extended instead); CallLog mode-hint arm added ([↑↓] Scroll, [q] Close)  [Issue #482, #500, #527, #528, #560, #664, #695, #868]
│   │   ├── background_tasks.rs            # Background task spawners and async data-event producers for the TUI event loop
│   │   ├── issue_refs.rs                  # Issue reference helpers: parses and formats #N issue references for display
│   │   ├── session_summary.rs             # Session summary widget rendered in the completion overlay and detail pane
│   │   ├── session_switcher.rs            # Session switcher overlay for jumping between active sessions
│   │   ├── spinner.rs                     # Braille spinner animation helpers: spinner_frame(), format_thinking_elapsed(), spinner activity string builder; graph_node_frame(tick, use_nerd_font) → char (10-frame braille cycle when nerd-font, falls back to 4-frame ASCII via spinner_frame()); NERD_FRAME_COUNT: usize = 10 constant  [Issue #529]
│   │   ├── spinner_graph_tests.rs         # Sibling test file for graph_node_frame; linked via #[cfg(test)] #[path = "spinner_graph_tests.rs"] mod graph_tests in spinner.rs  [Issue #529]
│   │   ├── shell_launcher.rs              # ShellLauncher trait + OsShellLauncher impl (spawns $SHELL rooted at a worktree path via std::process::Command); test-fake impl for unit tests  [Issue #560]
│   │   ├── summary.rs                     # Compact per-session summary row widget used in panel and list views
│   │   ├── token_dashboard.rs             # Token usage dashboard widget: per-session and aggregate token counts; TQ Ratio column removed (#346); `pub mod provider_rollup` declared; re-layout for per-provider rollup (`draw_provider_rollup`, `format_context_cell`, `format_quota_cell`, `with_thousands`, `truncate_provider`, `row_line`); `draw_token_dashboard_with_quota` testable inner + `NoQuotaSnapshots` zero-sized stub; stale `#850 will swap this` comment removed  [Issue #848, #849, #769]
│   │   │   └── provider_rollup.rs         # `ProviderRollup` view-model — pure aggregation of per-provider token/cost totals for the token dashboard  [Issue #848]
│   │   ├── turboquant_dashboard.rs        # TurboQuant savings dashboard: classify_savings(), aggregate_savings(), AggregateSavings; renders "Estimated Savings (projection)" header when no real handoff data exists, "Actual Savings" when at least one session has fork-handoff compression metrics; ACTUAL / proj. kind markers per row  [Issue #346]
│   │   ├── snapshot_tests/                # TUI snapshot tests using insta (173+ tests, 21 views)  [Issue #16, #490, #526, #527, #528, #539, #543, #560, #568, #569, #664, #714, #715, #716, #785, #741]
│   │   │   ├── mod.rs                     # Module declarations for snapshot test submodules; mod agent_graph, mod agent_graph_dispatcher, mod agent_graph_keybinding_hint, mod agent_personalities, mod activity_log_dispatch, mod run_summary, mod team_wizard, mod schema_tab, mod settings_project_parity, and 12 additional settings_*_parity modules wired (including settings_budget_parity added in #785, settings_teams_parity added in #803, settings_teams_warnings_parity added in #909); `make_session_with_agent` helper added; `mod token_dashboard_provider_rollup` declared; `mod call_log` declared (5 snapshots: empty, single entry, multi-entry, scrolled, formatted payload); `mod interaction_terminator` declared (4 snapshots: idle-success, streaming-deferred, teardown-failure, userquit-before-terminator); `mod interaction` extended with settled-banner tests (settled_completed, settled_with_pr, settled_failed_gates) in #950  [Issue #526, #527, #528, #539, #543, #560, #664, #714, #715, #716, #785, #803, #849, #868, #909, #741, #950]
│   │   │   ├── overview.rs                # 6 snapshot tests for PanelView (empty, single, multiple, selected, context overflow, forked)
│   │   │   ├── detail.rs                  # 6 snapshot tests for DetailView (basic, progress, activity log, no files, retries, markdown)
│   │   │   ├── fullscreen.rs              # 4 snapshot tests for FullscreenView (markdown, plain text, empty placeholder, auto-scroll)
│   │   │   ├── dashboard.rs               # 4 snapshot tests for HomeScreen (baseline, warnings, suggestions, selected action); snapshots regenerated to include "Review Milestone" quick action  [Issue #500]
│   │   │   ├── issue_browser.rs           # 7 snapshot tests for IssueBrowserScreen (with issues, empty, loading, multi-select, filter, prompt overlays)
│   │   │   ├── milestone.rs               # 4 snapshot tests for MilestoneScreen (with milestones, empty, loading, detail pane); snapshots updated to reflect color hierarchy and selection visibility changes  [Issue #299]
│   │   │   ├── cost_dashboard.rs          # 5 snapshot tests for CostDashboard (no budget, under threshold, over 90%, empty, sorted)
│   │   │   ├── turboquant_dashboard.rs    # 3 snapshot tests for TurboQuantDashboard (projections-only, mixed actual+projections, empty sessions)  [Issue #346]
│   │   │   ├── caveman_row.rs             # 5 snapshot tests for caveman_row in SettingsScreen (explicit_true, explicit_false, default, error, focused_explicit_true)  [Issue #490]
│   │   │   ├── copy_keybinding_hint.rs    # Insta snapshot tests for keybinding hint bar: copy_keybinding_hint_enabled and copy_keybinding_hint_disabled  [Issue #482]
│   │   │   ├── agent_graph.rs             # 14 snapshot tests for agent graph: renders_at_80x24, renders_at_100x30, renders_at_120x40, single_agent_with_files_as_graph, falls_back_when_single_agent_has_no_files (single-agent fallback narrowed in #543: graph now renders whenever there is at least one agent + one file edge); agent_graph_running_node_braille_spinner_at_tick_0, agent_graph_running_node_braille_spinner_at_tick_5, agent_graph_completed_flash_tick4_bold_reversed, agent_graph_edge_pulse_tooluse_tick0, agent_graph_edge_pulse_tooluse_tick5, agent_graph_ascii_fallback_spinner_running_node; render helper signature updated to accept tick + nerd-font flag; file_labels_grow_outward and file_label_truncates_with_ellipsis added (four_cardinal_files_session helper); file_node_marker_and_label_visually_connected added (1-agent+3-files, pins marker-removed label-at-edge-endpoint fix)  [Issue #526, #529, #543, #568, #569]
│   │   │   ├── agent_graph_dispatcher.rs  # 3 snapshot tests for render dispatcher: toggle_on_renders_graph, toggle_off_renders_panels, toggle_disabled_by_default  [Issue #527]
│   │   │   ├── agent_graph_keybinding_hint.rs  # 3 snapshot tests for keybinding hint bar: overview_hints_with_agent_graph_flag_on_includes_g_entry, overview_hints_with_agent_graph_flag_off_excludes_g_entry, agent_graph_mode_hints_include_esc_back_and_g_panels  [Issue #528]
│   │   │   ├── agent_personalities.rs     # 11 snapshot tests covering per-role sprite/abbrev rendering for all 5 roles plus fallback and color paths; validates personalities::role_color(), role_abbrev(), and chip_glyph_for_role() via rendered canvas output  [Issue #539, #543]
│   │   │   ├── activity_log_dispatch.rs   # 13 snapshot tests for activity-log subagent-dispatch rendering; pins chip_glyph_for_role colored chip (nerd-font and ASCII paths) for Orchestrator, Reviewer, and Docs; guards unknown/empty/no-subagent-name cases produce no chip; multi-dispatch composition test  [Issue #542, #543]
│   │   │   ├── run_summary.rs             # 80×24 snapshot tests for the Run summary on the completion path: snapshot_run_summary_success_80x24 and snapshot_run_summary_failed_gates_80x24; uses make_failed_gates_session() fixture from mod.rs and draw_session_summary() via completion_footer_spans()/completion_run_state()  [Issue #560, #1496]
│   │   │   ├── team_wizard.rs             # ~33 snapshot tests for TeamWizardScreen across all flows × sizes; heads tested at 60×20 / 80×24 / 120×40; terminal states (Success, Error, Confirm) tested at 80×24; covers Compose (Source→Save), Launch (TeamPicker→Confirm), Manage (list, delete-confirm, edit-redirect)  [Issue #664]
│   │   │   ├── schema_tab.rs              # Snapshot test for the schema-driven renderer: schema_tab_synth_table_renders_80x24 locks the visual contract for all six FieldKind leaf variants and NestedTable flattening  [Issue #714]
│   │   │   ├── settings_project_parity.rs # Parity snapshot tests for Project tab: verifies schema renderer output matches the hand-coded renderer at 80×24  [Issue #715]
│   │   │   ├── settings_review_parity.rs  # Parity snapshot tests for Review tab: verifies schema renderer output at 80×24  [Issue #716]
│   │   │   ├── settings_turboquant_parity.rs  # Parity snapshot tests for TurboQuant tab: verifies schema renderer output at 80×24  [Issue #716]
│   │   │   ├── settings_notifications_parity.rs  # Parity snapshot tests for Notifications tab: verifies schema renderer output at 80×24  [Issue #716]
│   │   │   ├── settings_github_parity.rs  # Parity snapshot tests for GitHub tab: verifies schema renderer output at 80×24  [Issue #716]
│   │   │   ├── settings_layout_parity.rs  # Parity snapshot tests for Layout tab: verifies schema renderer output at 80×24  [Issue #716]
│   │   │   ├── settings_theme_parity.rs   # Parity snapshot tests for Theme tab: verifies schema renderer output at 80×24  [Issue #716]
│   │   │   ├── settings_gates_parity.rs   # Parity snapshot tests for Gates tab: verifies schema renderer output at 80×24 (gates.ci_auto_fix reshaped as NestedTable child)  [Issue #716]
│   │   │   ├── settings_sessions_parity.rs  # Parity snapshot tests for Sessions tab: verifies schema renderer output at 80×24 (sessions.hollow_retry, sessions.context_overflow, sessions.conflict reshaped as NestedTable children)  [Issue #716]
│   │   │   ├── settings_advanced_parity.rs  # Parity snapshot tests for Advanced tab: verifies schema renderer output at 80×24  [Issue #716]
│   │   │   ├── settings_budget_parity.rs  # 8 parity tests for Budget tab: verifies float display (per_session_usd renders as 5.5, total_usd as 12.5) at 80×24 and 120×40; 2 snapshot baselines + 6 assertion-only tests confirm schema renderer matches legacy output after ×10 integer trick removal  [Issue #785]
│   │   │   ├── settings_teams_parity.rs   # Parity snapshot tests for Teams tab: verifies schema renderer output (empty state, one-entry with bindings round-trip, one-entry with role_overrides passthrough) at 80×24; extended in #901 to assert WidgetKind::DynamicMap for role_overrides (now fully editable)  [Issue #803, #872, #901]
│   │   │   ├── settings_teams_warnings_parity.rs  # 3 snapshot tests for inline ValidationFeedback warnings in the Teams / role_overrides nested editor: unknown-agent warning, unknown-mode warning, and sanitized terminal-escape regression  [Issue #909]
│   │   │   ├── token_dashboard_provider_rollup.rs  # 7 insta snapshot tests for the per-provider rollup table in the token dashboard (cost / context / quota columns); covers single-provider, multi-provider, zero-cost, quota-exceeded, and empty-sessions cases  [Issue #849]
│   │   │   ├── budget_prespawn.rs          # Snapshot tests for BudgetPreSpawnModal widget (pre-spawn gate confirmation overlay at 80×24)  [Issue #850]
│   │   │   ├── budget_banner.rs            # Snapshot tests for BudgetBanner widget (80% global budget warning strip)  [Issue #850]
│   │   │   ├── call_log.rs                 # 5 snapshot tests for the CallLog view: empty state, single entry, multi-entry list, scrolled position, formatted payload panel  [Issue #868]
│   │   │   ├── interaction_terminator.rs  # 4 snapshot tests for the terminator UI flow: idle-success, streaming-deferred, teardown-failure, userquit-before-terminator  [Issue #741]
│   │   │   └── snapshots/                 # Committed insta snapshot files (.snap files); includes caveman_row renders (default, error, explicit_false, explicit_true, focused_explicit_true); copy_keybinding_hint_enabled and copy_keybinding_hint_disabled; agent_graph renders at 80x24, 100x30, 120x40, and single_agent_card; agent_graph_dispatcher toggle_on and toggle_off baselines; agent_graph_keybinding_hint snapshots for flag-on/flag-off overview hints and agent_graph mode hints; 11 agent_personalities snapshots added; 12 activity_log_dispatch snapshots added (chip rendering per role × mode, guard cases, multi-dispatch); 2 run_summary snapshots (success and failed-gates, Issue #1496 renamed from completion_overlay); file_labels_grow_outward and file_label_truncates_with_ellipsis added (per-side anchor and ellipsis truncation); file_node_marker_and_label_visually_connected added (marker-removed label-at-endpoint regression baseline); all agent_graph_* baselines refreshed; ~33 team_wizard snapshots added (all flows × 60×20 / 80×24 / 120×40 heads + 80×24 terminal states); schema_tab_synth_table_renders_80x24 snapshot added for schema-driven renderer; project_tab_flag_off_renders_80x24 snapshot for Project tab parity; 9 additional *_tab_flag_off_renders_80x24 snapshots added for Review, TurboQuant, Notifications, GitHub, Layout, Theme, Gates, Sessions, Advanced tabs; budget_tab_renders_80x24 and budget_tab_renders_120x40 snapshots added for Budget tab float-precision parity; 7 token_dashboard_provider_rollup snapshots added (per-provider rollup cost/context/quota table); teams_tab_empty_renders_80x24 and teams_tab_one_entry_renders_80x24 snapshots added for Teams tab parity; teams_tab_one_entry_with_role_overrides_renders_80x24 snapshot added for role_overrides (field-count bumped from 4 to 5; snapshot updated in #901 to reflect fully editable DynamicMap)  [Issue #490, #482, #526, #527, #528, #539, #543, #560, #568, #569, #664, #714, #715, #716, #785, #803, #849, #872, #901]
│   │   ├── screen_dispatch.rs             # ScreenDispatch: routes key events and render calls to the active screen; constructor receives FeatureFlags for settings screen injection; always injects prompt history when constructing PromptInputScreen; ScreenAction::Push delegates to navigate_to(), ScreenAction::Pop delegates to navigate_back(); Scaffolding case in StartAdaptPipeline dispatch; reads app.config_path directly for settings save (removed relative-path probe at TuiMode::Settings); tracing::warn! when config_path is absent; MilestoneHealth Push/Pop arms added; drains milestone_health_screen pending command channel after each input; `open_interaction_session` (create + re-entry skip-dialog); interaction LaunchSession branch; SendInteractionTurn → command; QuitInteraction handler (terminate + keep worktree)  [Issue #146, #232, #342, #371, #437, #500, #738]
│   │   └── screens/                       # Interactive screen components  [Issue #31-33]
│   │       ├── mod.rs                     # Screen types: ScreenAction enum (+ RefreshSuggestions, SendInteractionTurn, QuitInteraction variants), SessionConfig; re-exports HomeScreen, IssueBrowserScreen, MilestoneScreen; pub mod wizard_fields (added #447); pub mod milestone_health (added #500); pub mod gate_output_viewer (added #560); pub mod interaction (added #738); wizard_paste removed  [Issue #31-33, #86, #447, #500, #560, #738]
│   │       ├── adapt_follow_up.rs         # AdaptFollowUp: post-scaffold follow-up prompt screen
│   │       ├── bypass_warning.rs          # BypassWarningScreen: confirmation overlay shown when --bypass-review is active; displays policy summary and requires explicit acknowledgement before proceeding  [Issue #328]
│   │       ├── ci_error_review.rs         # CiErrorReviewScreen: popup overlay over Overview; FetchPhase enum (Loading, Ready, Failed); CiErrorReviewState; shows failed CI check names, log excerpt, and local gate command; [Enter] launches fix session, [Esc] dismisses; [e] keybind added to CI monitor footer  [Issue #695]
│   │       ├── gate_output_viewer.rs      # GateOutputViewer: full-screen paged renderer for gate stderr; scrollable via ↑/↓; receives gate stderr text from the retained session's gate_results; [q]/[Esc] returns to completion overlay  [Issue #560]
│   │       ├── hollow_retry.rs            # HollowRetryScreen: minimal retry prompt overlay shown when a session stalls and user confirmation is required
│   │       ├── milestone.rs               # MilestoneScreen: milestone list, progress gauge, issue detail pane, run-all action; selected row uses SLOW_BLINK modifier for visibility; border color derived from selection state; progress gauge fill color uses milestone_gauge_color() (green=high completion, red=low); gauge empty portion dimmed; status counts (open/closed/in-progress) rendered BOLD; issue list uses visual hierarchy to distinguish selected vs unselected items  [Issue #33, #299]
│   │       ├── prompt_input.rs            # PromptInputScreen: free-text prompt entry; Enter submits, Ctrl+J/Shift+Enter/Alt+Enter inserts newline, Ctrl+V pastes from clipboard (image or text), Esc cancels; Up/Down arrows navigate prompt history (injected at construction); image attachment list with [a]/[d]; the editor is the canonical multi-line Input with the shared highlight engine  [Issue #101, #232, #263, #969]
│   │       ├── queue_confirmation.rs      # QueueConfirmationScreen: confirmation overlay before bulk-queuing selected issues from the issue browser
│   │       ├── wizard_fields.rs           # Shared tui-textarea helpers: TextAreaField wraps tui_textarea::TextArea with single-line enforcement and insert_sanitized() paste path; WizardFields manages a fixed-size array of TextAreaField; strips Bidi overrides (U+202A-E, U+2066-9), Unicode line/paragraph separators (U+2028, U+2029), and BOM (U+FEFF) per CVE-2021-42574  [Issue #447]
│   │       ├── wizard_fields_tests.rs     # Inline unit tests for wizard_fields (split into sibling file to stay under the 400-LOC cap)  [Issue #447]
│   │       ├── wrap.rs                    # Soft-wrap utilities: soft_wrap_lines() splits a multi-line string into display lines that fit within a given column width using unicode-width for correct grapheme measurement  [Issue #263]
│   │       ├── adapt/                     # Adapt wizard screen components  [Issue #88, #371]
│   │       │   ├── mod.rs                 # AdaptScreen struct with Screen trait impl; wizard entry point; complete_scaffold(), set_scaffold_result()  [Issue #371]
│   │       │   ├── types.rs               # AdaptStep (+ Scaffolding variant), AdaptWizardConfig, AdaptResults (+ scaffold field), AdaptError  [Issue #371]
│   │       │   └── draw.rs                # ratatui rendering for adapt wizard steps and layout; scaffold phase rendering  [Issue #371]
│   │       ├── home/                      # Home screen components
│   │       │   ├── mod.rs                 # HomeScreen: idle dashboard, logo, quick-actions menu, suggestions panel, recent activity panel; SuggestionKind enum, Suggestion struct, HomeSection enum; build_suggestions() derives contextual hints from GitHub data; loading_suggestions bool field; R key emits RefreshSuggestions; Tab-based focus navigation; set_mascot() takes MascotStyle param; quick action ("Review Milestone", 'M', QuickActionDispatch::Push(TuiMode::MilestoneHealth)) added; 2 wiring tests  [Issue #31, #49, #34, #35, #86, #473, #500]
│   │       │   ├── draw.rs                # ratatui rendering for home screen layout and panels; draw_suggestions() renders Suggestions panel with "Loading..." placeholder
│   │       │   └── types.rs               # HomeSection, SuggestionKind, Suggestion, ProjectInfo types (username field)
│   │       ├── interaction/               # Interactive iteration session screen  [Issue #738]
│   │       │   ├── mod.rs                 # InteractionScreen state: issue_number, produce_pr, worktree_path, branch, worktree_root, queued_terminator, terminated, view fields; `for_managed` ctor; `set_view(InteractionView)` per-frame injection seam; screen owns no transcript (#950); keymap-driven `handle_input`; KeymapProvider impl in keymap.rs  [Issue #738, #741, #950]
│   │       │   ├── keymap.rs              # Pure `classify(state, produce_pr, key, mods) -> InteractionIntent` + `pushup_prompt(n)`; all key routing logic isolated here; KeymapProvider impl (moved from mod.rs in #741)  [Issue #738, #741]
│   │       │   ├── keymap_tests.rs        # Unit tests for `classify()` covering all intents × state combinations  [Issue #738]
│   │       │   ├── lifecycle.rs           # Terminator UI flow: `WorktreeTeardownPort` + `Clock` seams; `on_terminator_signaled`, `drain_queued_terminator`, `fire_terminator`, `poll_auto_nav`; `#[cfg(test)] MockTeardown` + `FakeClock`  [Issue #741]
│   │       │   ├── terminator_tests.rs    # Unit tests for the terminator UI lifecycle: idle-success, streaming-deferred, teardown-failure, userquit-before-terminator paths  [Issue #741]
│   │       │   ├── turn.rs                # Turn lifecycle: `begin_turn`, `handle_end_chat_key` (#1293); `apply_turn_event` and `push_turn` removed in #950 (pipeline writes turns to `Session.turns`); deferred `drain_queued_terminator` call on `TurnFinished`  [Issue #738, #741, #950]
│   │       │   ├── input.rs               # Render helpers: locked input pane, greyed Ctrl+P keybar, quit-confirm modal, terminated banner  [Issue #738]
│   │       │   ├── input_tests.rs         # Composer on the canonical `Input`: streaming lock, paste guards, highlight render  [Issue #970]
│   │       │   ├── history.rs             # Transcript history rendering helpers  [Issue #738]
│   │       │   └── tests.rs               # Additional screen-level unit tests  [Issue #738]
│   │       ├── issue_browser/             # Issue browser screen components
│   │       │   ├── mod.rs                 # IssueBrowserScreen: navigable issue list, multi-select, label/milestone filters, preview pane; set_issues() for async data delivery; reapply_filters() honours active filters on new data  [Issue #32, #46, #117]
│   │       │   └── draw.rs                # ratatui rendering for issue browser layout and panels
│   │       ├── issue_wizard/              # Issue creation wizard screen components  [Issue #447]
│   │       │   ├── mod.rs                 # IssueWizardScreen: multi-step wizard using WizardFields; sync_fields_into_payload(), rebuild_fields_for_step(), field_text(), refresh_field_blocks(); improve state fields and lifecycle methods  [Issue #447, #450]
│   │       │   ├── types.rs               # IssueWizardStep state machine and form payload types
│   │       │   ├── ai_improve.rs          # Improve prompt builder + JSON parser for AI-rewrite flow; pure logic, no I/O  [Issue #450]
│   │       │   ├── ai_review.rs           # AI-assisted review step: calls LLM to review draft issue fields before submission
│   │       │   ├── draw.rs                # ratatui rendering; renders TextArea widgets via refresh_field_blocks() mutable draw entry point  [Issue #447]
│   │       │   ├── draw_ai_review.rs      # Renders AiReview step and its improve sub-states (loading / error / diff / default review)  [Issue #450]
│   │       │   ├── draw_diff.rs           # 8-field red/green before-after diff renderer  [Issue #450]
│   │       │   └── prompt_common.rs       # Shared format_payload_for_prompt used by both review and improve flows  [Issue #450]
│   │       ├── landing/                   # Landing screen components
│   │       │   ├── mod.rs                 # LandingScreen struct with Screen trait impl; set_mascot() takes MascotStyle param; 2 wiring tests for Milestone Review menu entry  [Issue #473, #500]
│   │       │   ├── types.rs               # Landing screen type definitions; LandingMenuItem::push("Milestone Review", 'h', TuiMode::MilestoneHealth) added; `[t] Teams` menu item added emitting PushTeamWizard  [Issue #500, #664]
│   │       │   ├── draw.rs                # ratatui rendering for landing screen; picks MascotWidget style (sprite 32×16 vs ascii 11×6 canvas) based on MascotStyle  [Issue #473]
│   │       │   └── draw/                  # Landing draw submodules  [Issue #1226]
│   │       │       ├── header.rs          # Landing header: big 6-row logo, or one-line `MAESTRO vX.Y.Z` compact header at 80+ cols and 20..25 landing rows  [Issue #1226]
│   │       │       └── header_tests.rs    # Unit tests for the landing header tiers  [Issue #1226]
│   │       ├── milestone_wizard/          # Milestone creation wizard screen components  [Issue #447]
│   │       │   ├── mod.rs                 # MilestoneWizardScreen: three persistent TextAreaFields (goal_field, non_goals_field, doc_buffer_field)  [Issue #447]
│   │       │   ├── types.rs               # MilestoneWizardStep state machine and form payload types
│   │       │   ├── ai_planning.rs         # AI-assisted planning step: calls LLM to generate milestone dependency graph
│   │       │   └── draw.rs                # ratatui rendering; doc-refs step splits committed list / in-progress buffer / help hint  [Issue #447]
│   │       ├── team_wizard/               # Team Wizard TUI screen: Compose / Launch / Manage flows  [Issue #664]
│   │       │   ├── mod.rs                 # TeamWizardScreen: owns step machines for all three flows + session caches (resolved_teams, preflight, issue_metas); apply_resolved_teams(), apply_health_check(), apply_issue_metas() setters for dispatcher wiring (future)
│   │       │   ├── types.rs               # ComposeStep, LaunchStep, ManageStep enums; ComposePayload, LaunchPayload, ManageState, PreflightCache, AgentHealth, TeamLaunchInput, TeamWizardMode types
│   │       │   ├── draw.rs                # ratatui rendering dispatch; routes to compose/launch/manage draw functions; all external strings wrapped with sanitize_for_terminal (ANSI-escape injection hardening)
│   │       │   ├── compose.rs             # Compose flow steps: Source → Primitive → Roles → Overrides → Save; name validator enforces ^[A-Za-z0-9_-]{1,64}$, rejects Windows-reserved stems and leading -/_; optimistic Success transition (Saving interim state deferred to dispatcher wiring — follow-up)
│   │       │   ├── launch.rs              # Launch flow steps: TeamPicker → InputPicker → PlanPreview → Confirm
│   │       │   ├── manage.rs              # Manage flow: preset list, Edit (jumps to Compose with Extends), Delete with confirmation; optimistic Delete transition (Deleting interim state deferred to dispatcher wiring — follow-up)
│   │       │   ├── clipboard.rs           # Ctrl+V paste on IssuePicker: clipboard read + parse_pasted_issue_token parser (bare number, #NNN, GitHub URL) (#875)
│   │       │   ├── issue_paste.rs         # parse_pasted_issue_token: pure parser extracted from clipboard.rs so it is unit-testable without a system clipboard (#875)
│   │       │   ├── launch_plan.rs         # launch_plan extraction module: refactor to keep launch.rs under the 400-LOC cap; holds plan-preview helpers (#877)
│   │       │   ├── test_helpers.rs        # Test fakes: TeamWizardBuilder, make_compose_screen(), make_launch_screen(), make_manage_screen() helpers for unit tests
│   │       │   └── tests.rs               # Inline unit tests for wizard state machines and key-event handling
│   │       ├── milestone_health/          # Milestone Review wizard screen components  [Issue #500]
│   │       │   ├── mod.rs                 # MilestoneHealthScreen struct with Screen trait impl; owns a command channel drained by screen_dispatch after each input
│   │       │   ├── state.rs               # State-machine reducer: wizard steps (SelectMilestone → FetchingIssues → Review → Confirm → Patching → Done / Error)
│   │       │   ├── state/
│   │       │   │   └── tests/
│   │       │   │       └── mod.rs         # State-machine unit tests (large file; allowlisted until at(step) helper is introduced — deadline 2026-07-22)
│   │       │   ├── draw.rs                # Per-step ratatui rendering for the wizard
│   │       │   ├── diff.rs                # Line-pair diff view: renders old vs proposed milestone description side-by-side with +/- coloring
│   │       │   └── format.rs             # Anomaly and missing-field formatters used by the Review step
│   │       ├── pr_review/                 # PR review screen components
│   │       │   ├── mod.rs                 # PrReviewScreen struct with Screen trait impl
│   │       │   ├── types.rs               # PrReviewStep state machine, ReviewForm types
│   │       │   └── draw.rs                # ratatui rendering logic with markdown integration
│   │       ├── project_stats/             # Project statistics screen components
│   │       │   ├── mod.rs                 # ProjectStatsScreen struct with Screen trait impl
│   │       │   ├── types.rs               # Project stats type definitions
│   │       │   └── draw.rs                # ratatui rendering for project statistics display
│   │       ├── release_notes/             # Release notes screen components
│   │       │   ├── mod.rs                 # ReleaseNotesScreen struct with Screen trait impl
│   │       │   └── draw.rs                # ratatui rendering for release notes display
│   │       ├── roadmap/                   # Roadmap screen (v0.16.0 foundation)  [Issue #329]
│   │       │   ├── mod.rs                 # RoadmapScreen struct with Screen trait impl; renders milestones as a swimlane timeline
│   │       │   └── dep_levels.rs          # DepLevels: groups milestones and issues by dependency level for the roadmap layout
│   │       └── settings/                  # Settings screen components  [Issue #124, #146]
│   │           ├── mod.rs                 # SettingsScreen: interactive settings screen with tabbed TUI widget system; Flags tab displays all feature flags with name, on/off state, source (Default/Config/Cli), and description in read-only mode; focused fields rendered with green accent; Sessions tab gains hollow-retry widgets: [policy] dropdown (always/intent-aware/never), [work_max_retries] stepper, [consultation_max_retries] stepper; footer built from focused widget's edit_hint() so edit keys (Space/Enter/←→) are always advertised; KeymapProvider::keybindings() gains a third "Edit" group for consistent ? help overlay; save_config returns Err via let-else when config_path is None; Ctrl+S surfaces failures as a 5-second title-bar flash (save_error_flash: Option<(String, Instant)> field) rendered as "Settings [Save failed: <msg>]" in accent_error; with_caveman_mode() builder, sync hook for Space-toggling caveman mode, status flash in the title bar, Space → caveman binding in the help overlay  [Issue #275, #432, #437, #490]
│   │           ├── caveman_row.rs         # TUI render helper for the caveman-mode settings row; four visual states: ExplicitTrue (green checkbox + label), ExplicitFalse (dim checkbox), Default (grey "inherits settings.json"), Error (red warning); consumed by SettingsScreen  [Issue #490]
│   │           ├── tabs/                  # Per-tab module files for schema-driven settings tabs  [Issue #792, #803]
│   │           │   ├── agents.rs          # `SettingsTab::Agents` (index 7): renders `[agents]` via `FlattenedMap` schema; each `[agents.<id>]` sub-table is a DynamicMapWidget entry; `DynamicMapWidget::with_clock` filters non-table scalar siblings (e.g. `agents.default`) to avoid mis-parsing  [Issue #792]
│   │           │   ├── modes.rs           # `SettingsTab::Modes` (index 8): renders `[modes]` via `FlattenedMap` schema; each `[modes.<id>]` sub-table is a DynamicMapWidget entry  [Issue #792]
│   │           │   └── teams.rs           # `SettingsTab::Teams` (index 9): renders `[teams]` via `FlattenedMap` + `TEAMS_TABLE` schema; delegates to DynamicMapWidget with bindings encoded as StringList of `role=agent` pairs  [Issue #803]
│   │           ├── schema_tab/            # Schema-driven settings renderer — builds SettingsField entries from a TableSchema; all 10 settings tabs now use from_schema() + sync_to_config (Flag::SchemaDrivenSettings deleted in #716)  [Issue #714, #715, #716]
│   │           │   ├── mod.rs             # Module facade; pub(crate) mod build; pub(crate) mod sync; pub(crate) mod widgets; pub(crate) mod modals; #[cfg(test)] mod tests
│   │           │   ├── build.rs           # from_schema(): maps each FieldKind to a WidgetKind and builds a flat Vec<SettingsField>; falls back to field.default for keys absent in serialized Config
│   │           │   ├── sync.rs            # sync_to_config(): serializes Config to toml::Value, applies widget mutations via schema walk, deserializes back; apply_to_toml() exposed for unit-testing with synthetic schemas
│   │           │   ├── teams_bindings.rs  # Pure adapter: `encode_bindings()` flattens `[teams.<id>]` top-level scalar keys into StringList of `role=agent` items; `decode_bindings()` reverses the round-trip; `RESERVED_KEYS` const is the only schema-level coupling to `TeamConfig`'s `#[serde(flatten)]` field — update here when bindings semantics change  [Issue #803]
│   │           │   ├── tests.rs           # Unit tests for build and sync paths using synthetic TableSchema fixtures
│   │           │   ├── widgets/           # Reusable widget primitives for DynamicMap and DynamicRows  [Issue #791]
│   │           │   │   ├── mod.rs             # Re-exports for all widget primitives
│   │           │   │   ├── clock.rs           # Clock trait + SystemClock + FakeClock for testable time
│   │           │   │   ├── identifier.rs      # validate_identifier(), IdentifierError, RESERVED_IDENTIFIERS
│   │           │   │   ├── undo.rs            # UndoBuffer with 5-second undo window
│   │           │   │   ├── entry_state.rs         # EntryState wrapper for widget row state; display_name_for(), modal title, chord routing, cooperative focus delegation, entry_row_height; FlattenedMap/VecOfStruct placeholders lifted to live DynamicMap/DynamicRows widgets  [Issue #901, #908]
│   │           │   │   ├── entry_state_tests.rs   # Unit tests for EntryState extracted from entry_state.rs per file-size cap  [Issue #901]
│   │           │   │   ├── dynamic_map/           # DynamicMapWidget split from the former dynamic_map.rs (721 LOC) into focused submodules  [Issue #908]
│   │           │   │   │   ├── mod.rs             # DynamicMapWidget struct, handle_input, accessors, draw delegate (300 LOC)
│   │           │   │   │   ├── visibility.rs      # Kind-aware field visibility helpers (71 LOC)
│   │           │   │   │   ├── focus.rs           # Focus walks and cooperative inner delegation (157 LOC)
│   │           │   │   │   ├── modals.rs          # Add/Remove modal lifecycle and tab navigation (126 LOC)
│   │           │   │   │   └── sizing.rs          # desired_height computation and row-height table; `desired_height_with_warnings` + `active_entry_row_heights_for` added — bump row height by 1 when a sub-field has a warning  [Issue #909]
│   │           │   │   ├── dynamic_map_chrome.rs  # Header-area chrome helpers: nested-editor breadcrumb (`teams.<id> → role_overrides → <role>`, per-crumb truncation) + `tab_highlight_style` (bright chip only when chord target; dims otherwise)  [Issue #908]
│   │           │   │   ├── dynamic_map_draw.rs        # Rendering logic for DynamicMapWidget; `draw_with_warnings` sibling method added; existing `draw` forwards with empty warnings map; `draw_entry_fields` signature extended to accept per-field warning text  [Issue #908, #909]
│   │           │   │   ├── dynamic_map_draw_tests.rs  # Unit tests for `draw_with_warnings` core rendering; split from dynamic_map_draw.rs to keep it under 400 LOC  [Issue #909]
│   │           │   │   ├── dynamic_map_tests.rs       # Unit tests for DynamicMapWidget; behavioral tests for role_overrides chord routing added  [Issue #901]
│   │           │   │   ├── dynamic_rows.rs        # DynamicRowsWidget: ordered list editor with add/remove/reorder (Alt+↑/↓)
│   │           │   │   ├── dynamic_rows_draw.rs   # Rendering logic for DynamicRowsWidget
│   │           │   │   ├── dynamic_rows_tests.rs  # Unit tests for DynamicRowsWidget
│   │           │   │   └── test_fixture.rs        # TEST_AGENT_FIELDS and TEST_COMMAND_FIELDS shared fixtures
│   │           │   └── modals/            # Modal dialogs used by DynamicMap and DynamicRows  [Issue #791]
│   │           │       ├── mod.rs             # ModalAction enum and re-exports
│   │           │       ├── add_entry.rs       # AddEntryModal: text-input dialog for inserting a new row/key
│   │           │       └── remove_confirm.rs  # RemoveConfirmModal: confirmation dialog before deleting a row
│   │           ├── tests/                 # Settings screen test modules  [Issue #714]
│   │           │   ├── mod.rs             # Module declarations for all settings test submodules
│   │           │   ├── agents_tab.rs      # Tests for Agents tab: validates FlattenedMap rendering, scalar sibling filtering (agents.default skipped), and save_config agents.validate() cross-entry check (missing default agent surfaces error banner)  [Issue #792]
│   │           │   ├── teams_tab.rs       # Integration tests for Teams tab: covers empty state, one-entry round-trip (bindings encode/decode), validate_extends error surfacing on unknown parent, chord routing on role_overrides field; 2 new tests: lookup contract + terminal-escape sanitization regression  [Issue #803, #901, #909]
│   │           │   ├── basic.rs           # Basic SettingsScreen construction and navigation tests
│   │           │   ├── dirty.rs           # Dirty-state and unsaved-change detection tests
│   │           │   ├── flags_validation.rs  # Validation tests for the Flags tab
│   │           │   ├── integration.rs     # End-to-end SettingsScreen save/load integration tests
│   │           │   ├── keybinds_save_caveman.rs  # Keybinding and caveman-mode save tests
│   │           │   └── schema_flag.rs     # Flag-wiring tests: verifies flag routing and field counts across settings tabs; Flag::SchemaDrivenSettings deleted in #716 (legacy flag-off/flag-on split removed; all tabs unconditionally use schema renderer)  [Issue #714, #715, #716]
│   │           └── validation.rs          # Settings field validation helpers
│   │   └── widgets/                       # Reusable TUI widget components  [Issue #124]
│   │       ├── mod.rs                     # Module re-exports for all widgets; WidgetKind::edit_hint() returns a contextual (key, label) tuple per variant used by SettingsScreen to build the footer  [Issue #432]
│   │       ├── bypass_indicator.rs        # BypassIndicatorWidget: small status badge rendered in the F-key bar when --bypass-review is active, warning the user that the review council is disabled  [Issue #328]
│   │       ├── ci_monitor.rs              # CiMonitorWidget: compact bordered box rendering live CI check-run status for a PR; status icons, check names, elapsed times, and a summary footer; adds [e] keybind hint in footer when failed checks are present  [Issue #695]
│   │       ├── dropdown.rs                # Dropdown selection widget with keyboard navigation
│   │       ├── input/                     # Canonical text-input widget: one editing engine for every input site (foundation only, no site migrated)  [Issue #963]
│   │       │   ├── mod.rs                 # Input/InputConfig + render re-exports
│   │       │   ├── clipboard.rs           # InputClipboard: Ctrl+V/Ctrl+C glue over the existing read (prompt_input::ClipboardProvider) and write (tui::clipboard::Clipboard) traits; missing backend is a no-op  [Issue #966]
│   │       │   ├── config.rs              # InputConfig builder (placeholder/max_len/initial/clipboard/highlight), moved out of core.rs  [Issue #967]
│   │       │   ├── core.rs                # TextArea backend: single/multi-line, input(Event) with single-line Enter-swallow + newline collapse + max-length clamp, text/lines/cursor/set_text accessors
│   │       │   ├── highlight.rs           # Pure render-time highlight engine: highlight(text, theme, HighlightSet) -> Vec<Line>; #NNN refs via issue_refs, @mentions, markdown spans (bold/italic/code/heading/list/link)  [Issue #964]
│   │       │   ├── highlight_tests.rs     # Sibling tests for highlight.rs via #[path]  [Issue #964]
│   │       │   └── render.rs              # Wrap via screens::wrap + manual cursor placement; pure visible() helper kept terminal-free for unit tests; optional highlight spans cut at the plain wrap's row edges  [Issue #967]
│   │       ├── list_editor.rs             # Editable list widget for adding and removing string items
│   │       ├── number_stepper.rs          # Numeric increment/decrement stepper widget
│   │       ├── stats_bar.rs               # StatsBar widget: home-screen footer bar showing per-window cost, token, and quota metrics; renders a "QUOTA: forced N in window" badge when MiniMax forced_count > 0  [Issue #845]
│   │       ├── stats_bar_tests.rs         # Sibling test module for stats_bar.rs (attached via #[cfg(test)] #[path]); split to stay under the 400-LOC cap  [Issue #845]
│   │       ├── text_input.rs              # Single-line text input widget with cursor support
│   │       └── toggle.rs                 # Boolean toggle widget for settings and forms; draw() routes through icons::get(IconId::CheckboxOn/Off) instead of hardcoded literals, eliminating the DRY drift that caused blank indicators on iTerm2 + some Nerd Font installs  [Issue #433]
│   ├── integration_tests/                 # End-to-end integration test suite (no external deps, all mocked)  [Issue #15]
│   │   ├── mod.rs                         # Module declarations; shared helpers: make_pool(), make_pool_with_worktree(), make_session(), make_session_with_issue(), make_gh_issue(); mod milestone_health_wizard, wip_backup, orchestration_*, adapt_pipeline, doctor_run_health_check, orchestration_smoke, templates_render, templates_runtime, canonical_command_specs, docs_gen, interaction_send_turn, interaction_turn_live, and interaction_terminator registered  [Issue #500, #562, #663, #665, #701, #702, #707, #717, #737, #738, #739]
│   │   ├── adapt_pipeline.rs              # Integration tests for the adapt pipeline
│   │   ├── completion_pipeline.rs         # 9 tests: label transitions and PR creation
│   │   ├── concurrent_sessions.rs         # 6 tests: max_concurrent enforcement
│   │   ├── doctor_run_health_check.rs     # Smoke tests for `run_health_check` library function: verifies return shape without asserting environment-dependent health state  [Issue #663]
│   │   ├── docs_gen.rs                    # Drift guard for docs/configuration.md autogen: `docs_gen_no_drift` asserts every AUTOGEN block in the file matches re-rendered schema output; `docs_gen_regenerate` (#[ignore]) rewrites the file in-place (run manually with cargo test -- --ignored)  [Issue #717]
│   │   ├── gate_failure_retention.rs      # 8 tests: gate-failure worktree retention vs. teardown; 3 new pipeline tests added in #560 verify worktree_path persistence end-to-end; uses real git worktree commands (not MockWorktreeManager) to guard against the #558 regression  [Issue #558, #560]
│   │   ├── init.rs                        # Integration tests for `maestro init` and `maestro init --reset`: fresh write, idempotent guard, merge-preserves-user-keys, polyglot detection  [Issue #505]
│   │   ├── milestone_health_wizard.rs     # 9 end-to-end tests for the Milestone Review wizard against MockGitHubClient: DOR detection, graph anomaly detection, patch round-trip, patch_milestone_description dispatch  [Issue #500]
│   │   ├── orchestration_dispatch.rs      # End-to-end L1 dispatch tests using `FakeProvider` with canned `StreamEvent::AssistantText` payloads; exercises full `dispatch_subagent()` path: mode resolution, prompt assembly, stream aggregation, structured-result capture  [Issue #663]
│   │   ├── orchestration_dispatch_routing.rs  # Integration tests for per-role L1 provider routing: verifies RoleBinding.agent → fallback_agent → factory-default resolution in dispatch  [Issue #897]
│   │   ├── orchestration_smoke.rs         # 2-issue scheduler smoke test: drives two issues through a mock SchedulerRunner (one success, one failure) and asserts exit-code semantics and per-issue outcome reporting  [Issue #665]
│   │   ├── orchestration_mock_task.rs     # Mock `Task()` test helper for L2 orchestrator tests
│   │   ├── orchestration_pipeline.rs      # End-to-end pipeline tests using mock `Task()` tool
│   │   ├── session_lifecycle.rs           # 11 tests: enqueue/promote/complete lifecycle via handle_event()
│   │   ├── stream_parsing.rs              # 22 tests: stream event parsing and parser round-trips
│   │   ├── upgrade.rs                     # End-to-end upgrade flow tests: version check, banner states, installer backup/swap, restart command construction  [Issue #118]
│   │   ├── wip_backup.rs                  # Pipeline-level regression tests for the WIP backup commit step (Issue #562): real git in tempdir; covers backup_wip creates sentinel commit, amend_clean_and_push amends on success, head_is_wip_backup detects sentinel vs clean commit, gate failure leaves WIP commit in place, flag-injection rejected in commit_and_push  [Issue #562]
│   │   ├── worktree_lifecycle.rs          # 8 tests: worktree create/cleanup and health monitoring
│   │   ├── templates_render.rs            # 11 integration tests for the template render engine using tempdir fixtures; covers literal pass-through, provider placeholder expansion, sandbox escape rejection, include-cycle detection, and manifest-missing error path  [Issue #701]
│   │   ├── templates_runtime.rs           # Integration tests for HTTP-provider runtime template injection; exercises `SessionPool::try_promote` with `RenderedTemplateStore` installed; covers `DirectUser`+`active_command` injection path and no-op paths (origin mismatch, missing store, target_dir set)  [Issue #707]
│   │   ├── canonical_command_specs.rs     # 15-invariant test suite for canonical command specs; verifies structural integrity of all four commands/ files (front-matter, placeholder coverage, include directives, section headings); 4 insta snapshots via tokenize()  [Issue #702]
│   │   ├── budget_prespawn_gate.rs        # Integration tests for the pre-spawn budget gate: exercises `try_enter_prespawn_gate` and `resolve_budget_prespawn` helpers; covers allow/deny/skip decision paths  [Issue #850]
│   │   ├── interaction_send_turn.rs       # 9 integration tests for `InteractionSession::send_turn`; `FakeSpawner` test double; covers happy-path streaming, session_id capture, cancellation, empty-chunk skip, degraded-mode fallback, and error propagation  [Issue #737]
│   │   ├── interaction_turn_live.rs       # End-to-end integration tests for the live turn execution path: screen dispatch → command pump → `send_turn` → `TurnEvent` stream → `data_handler` screen update  [Issue #738]
│   │   ├── interaction_terminator.rs      # Integration tests for the `signal_terminator` / `fire_terminator` state machine and the `PrLinkedToIssue` emit path wired through `poll_last_pr_created_marker`  [Issue #739]
│   │   └── snapshots/                     # Insta snapshot files for canonical_command_specs tests  [Issue #702]
│   │       ├── maestro__integration_tests__canonical_command_specs__snapshot_tokenize_implement.snap
│   │       ├── maestro__integration_tests__canonical_command_specs__snapshot_tokenize_plan_feature.snap
│   │       ├── maestro__integration_tests__canonical_command_specs__snapshot_tokenize_pushup.snap
│   │       └── maestro__integration_tests__canonical_command_specs__snapshot_tokenize_simplify.snap
│   ├── changelog/                         # CHANGELOG.md parser and model
│   │   ├── mod.rs                         # Module facade; re-exports ChangelogParser and related types
│   │   └── parser.rs                      # ChangelogParser: parses Keep a Changelog formatted CHANGELOG.md; used by release notes screen
│   ├── system/                            # System resource monitoring
│   │   ├── mod.rs                         # Module facade; re-exports SystemMonitor
│   │   └── monitor.rs                     # SystemMonitor: tracks CPU, memory, and I/O usage for session health heuristics
│   ├── turboquant/                         # TurboQuant — vector quantization for context compression  [Issue #242-253, #343-345, #347]
│   │   ├── mod.rs                         # Module facade; combines PolarQuant + QJL into a unified API
│   │   ├── types.rs                       # QuantStrategy enum (TurboQuant, PolarQuant, QJL); TurboQuantConfig (+ fork_handoff_budget, system_prompt_budget, knowledge_budget); QuantResult; CompressionMetrics
│   │   ├── polar.rs                       # PolarQuant — recursive polar decomposition quantizer; preserves angular similarity (cosine distance)
│   │   ├── qjl.rs                         # Quantized Johnson-Lindenstrauss (QJL) — 1-bit residual projection; seeded deterministic sketch
│   │   ├── pipeline.rs                    # Two-stage quantization pipeline (PolarQuant + QJL); strategy-aware wrappers for quantization and dot-product estimation
│   │   ├── adapter.rs                     # TurboQuantAdapter: bridges quantization pipeline to session layer; TextRanker trait + impl; compress_handoff() (CompressedHandoff, Issue #343); compact_system_prompt() (Issue #344); compact_session_history() + StateCompactionReport (Issue #345); shared Arc<TurboQuantAdapter> on App; project_savings(), session_savings(), implied_rate_per_token() and public types SavingsProjection, SavingsKind, SessionSavings  [Issue #346]
│   │   └── budget.rs                      # TokenBudget helper: ranked-segment selection staying under a token limit; BudgetSelection struct (indices, tokens_used, truncated_first); used by fork-handoff, system-prompt, and knowledge compression  [Issue #343-345, #347]
│   └── work/                              # Work queue and scheduling  [Phase 2]
│       ├── mod.rs                         # Module exports; pub mod queue; pub mod pr_marker; pub mod worktree_teardown  [Issue #735, #740]
│       ├── types.rs                       # WorkItem, WorkStatus; from_issue, is_ready
│       ├── assigner.rs                    # WorkAssigner: topo sort tiebreaker, cycle detection; mark_pending() transitions an item back to Pending; mark_pending_undo_cascade() cascades undo to dependents  [Phase 3, Issue #85]
│       ├── conflicts.rs                   # Conflict detection for concurrent work items
│       ├── dependencies.rs               # DependencyGraph: topological sort, cycle detection
│       ├── executor.rs                    # QueueExecutor state machine for sequential queue execution; ExecutorPhase enum (Idle, Running, AwaitingDecision, Finished); ExecutorItem struct; QueueItemState enum; FailureAction enum (Retry, Skip, Abort); advance(), mark_success(), mark_failure(), apply_decision(), set_session_id()
│       ├── pr_marker.rs                   # PrMarker struct (pr_number, owner, repo, issue_number: Option<u64>, ts) + MarkerError enum; write_atomic (.tmp + rename) + read (tolerant of missing issue_number, emits tracing::warn); used by /pushup and pushup_marker.rs  [Issue #735]
│       ├── queue.rs                       # WorkQueue, QueuedItem, QueueValidationError; validate_selection()  [Issue #65]
│       └── worktree_teardown.rs           # Destructive git-worktree teardown primitive; pub fn wipe_worktree(issue_number, path, branch, worktree_root) -> Result<(), TeardownError>; TeardownError enum (OutOfRoot, Io, GitCommandFailed, PathStillExists, UnsafeRoot); sanity-gated (refuses / and $HOME; canonicalized containment check blocks symlink escape); idempotent (missing path/branch → Ok); uses -- end-of-options terminator on all git invocations; not auto-invoked — #741 wires it into the UI lifecycle  [Issue #740]
├── docs/
│   ├── adr/                               # Architecture Decision Records; one file per decision; ADRs that survive a spike are the only artifact merged to main from that spike
│   │   ├── 001-agent-graph-viz.md         # ADR 001: agent graph visualization — Go/No-Go verdict (concentric/radial bipartite layout, Braille canvas); tracking issue #513
│   │   ├── 002-agent-personalities.md     # ADR 002: agent personality sprites — 5-role taxonomy, 6×6 ghost sprites, hybrid derive_role, ASCII fallback; Go verdict; tracking issue #536
│   │   ├── 003-minimax-quota-persistence.md # ADR 003: MiniMax quota persistence — fs2 vs fslock vs std::fs::File::lock, ~/.maestro path, sliding-window vs counter, schema_version=1 + deny_unknown_fields; tracking issue #775
│   │   └── 006-core-api-seam.md           # ADR 006: maestro-core public API seam — state reads stay, mutations via a core Action enum, events only where polling forces loops; TUI/CLI consumption tables; tracking issue #1303
│   ├── agents/                            # Per-provider docs (subprocess + HTTP); each page closes with a "Using <id> in a team binding" subsection that links into docs/teams/  [Issue #676]
│   │   ├── claude.md                      # Claude subprocess provider — install, configuration, runtime, troubleshooting, team binding
│   │   ├── codex.md                       # Codex subprocess provider — install, configuration, field behavior, troubleshooting, team binding
│   │   ├── minimax.md                     # MiniMax HTTP provider — API key, configuration, model choice, doctor output, troubleshooting, team binding
│   │   ├── mod.md                         # Provider catalog — comparison table, transport types, role-fit matrix, FAQ, links to per-provider pages and team docs
│   │   ├── ollama.md                      # Ollama HTTP provider — install/start, configuration, doctor output, troubleshooting, team binding
│   │   ├── opencode.md                    # OpenCode subprocess provider — install, authenticate, configuration, doctor output, troubleshooting, team binding
│   │   └── qwen.md                        # Qwen subprocess provider — install/authenticate, configuration, field behavior, troubleshooting, team binding
│   ├── api-contracts/                     # JSON Schema (Draft 2020-12) for every external payload that crosses a process boundary; one file per payload type; referenced by /validate-contracts and subagent-gatekeeper
│   │   ├── README.md                      # Convention guide: naming, additionalProperties policy, gatekeeper integration  [Issue #327]
│   │   ├── minimax-quota.json             # Schema for ~/.maestro/minimax-quota.json — schema_version:1 + requests array of RFC 3339 timestamps; additionalProperties:false  [Issue #775]
│   │   └── review-comment.json            # Schema for the maestro-review JSON block in /review PR comments; parsed by review::parse and TUI pr_review screen  [Issue #327]
│   ├── assets/                            # README and site media: demo recording and its capture scripts
│   │   ├── capture.sh                     # vhs recording of the real TUI (three agents fixing real bugs) with a throwaway HOME; writes demo.webm (gh-pages) and demo.gif (README)
│   │   ├── demo-agent.sh                  # Scripted stand-in for `claude` used by capture.sh; emits stream-json, edits nothing
│   │   └── demo.gif                       # README hero recording
│   ├── ci-smoke-check.md                  # CI smoke-check test harness guide
│   ├── configuration.md                   # Authoritative maestro.toml reference — every [table] with field types, defaults, and source pointers; CLI flag → config map; 10 AUTOGEN marker blocks auto-populated from schema by the docs_render system; integrity checked by src/config/tests/configuration_doc.rs and the CI docs-gen job  [Issue #674, #717]
│   ├── FOLLOW-UPS.md                      # Pending hardening and security follow-up items (non-blocking, filed as issues before next release)
│   ├── harness-acceptance.md              # Acceptance criteria for the test harness
│   ├── insight/                           # Generated artifact directory for maestro insight scan output  [Issue #1002]
│   │   └── scan.json                      # Versioned scan artifact: repo_stats + modules (P1); features + coverage (P2); design_system — palette/icons/mascot populated (P3); architecture populated by later phases; schema governed by src/insight/schema.rs  [Issue #1002, #1003, #1004]
│   ├── layers-debt.txt                    # Layer-boundary debt notes
│   ├── RUST-GUARDRAILS.md                 # Rust coding policy and guardrails (single source of truth)
│   ├── tech-debt-catalog.md               # Automated tech-debt catalog (generated by maestro adapt)
│   ├── templates.md                       # Developer guide for the canonical templates layer: placeholder vocabulary, how to add commands/providers, drift detection, per-provider quirks, maestro init scaffolding, troubleshooting  [Issue #708]
│   ├── tui-design-system.md               # TUI design-system reference for AI agents: theme tokens, widgets, screen wiring, global keys, UX rules, snapshot testing; names cited in backticks are drift-checked by tests/tui_design_system.rs
│   ├── teams/                             # Team orchestration preset documentation (v0.26.0+)  [Issue #665]
│   │   ├── README.md                      # Preset overview, three-tier resolution model, five built-ins table, CLI surface, headless launch semantics, and state migration guide; User Guide section links to cookbook  [Issue #675]
│   │   ├── cookbook/                      # Hands-on team configuration recipes  [Issue #675]
│   │   │   ├── 01-when-to-use-a-team.md   # Decision guide: when a team preset adds value vs single-agent run
│   │   │   ├── 02-extending-a-builtin.md  # How to extend a built-in preset with `extends`
│   │   │   ├── 03-composing-from-scratch.md  # Full walkthrough: composing a custom team TOML from scratch
│   │   │   ├── 04-recipes.md              # Copy-paste recipes for common team configurations
│   │   │   └── 05-troubleshooting.md      # Troubleshooting guide for team configuration and launch issues
│   │   ├── default-coder.md               # `default-coder` pipeline preset — implementer → reviewer → docs; customisation examples
│   │   ├── default-researcher.md          # `default-researcher` verdict-only preset — research without code changes; output shape and customisation
│   │   ├── default-triager.md             # `default-triager` verdict-only preset — idea-inbox bulk triage; promote/park/archive output
│   │   ├── default-reviewer.md            # `default-reviewer` single-pass preset — one-shot PR/branch review; `ReviewFindings` output shape
│   │   └── default-docs.md                # `default-docs` single-pass preset — documentation-only run; `DocsChange` output shape
│   ├── releases/                          # Per-version release notes in user-facing prose; GitHub release bodies are generated from these files  [Issue #677]
│   │   ├── .snapshots/                    # Pre-edit snapshots kept for rollback (not published)
│   │   │   ├── v0.25.0.md                 # Snapshot of v0.25.0 release notes before Issue #677 rewrite
│   │   │   ├── v0.25.1.md                 # Snapshot of v0.25.1 release notes before Issue #677 rewrite
│   │   │   ├── v0.26.0.md                 # Snapshot of v0.26.0 release notes before Issue #677 rewrite
│   │   │   └── v0.28.0.md                 # Snapshot of v0.28.0 release notes before Issue #677 rewrite
│   │   ├── discord-v0.26.0-announcement.md  # Discord #releases announcement copy for v0.26.0
│   │   ├── key-rotation.md                # Release-signing key model and rotation procedures (minisign, updater trust anchors)
│   │   ├── v0.25.0.md                     # Release notes for v0.25.0 — multi-agent foundation
│   │   ├── v0.25.1.md                     # Release notes for v0.25.1 — reliability patch
│   │   ├── v0.26.0.md                     # Release notes for v0.26.0 — team orchestration
│   │   └── v0.28.0.md                     # Release notes for v0.28.0 — templates sync engine
│   └── superpowers/                       # Superpowers feature documentation
│       ├── plans/                         # Implementation plans
│       │   ├── 2026-04-21-implement-harness-enforcement-plan.md
│       │   ├── 2026-04-22-ci-quality-gates-plan.md
│       │   └── 2026-05-05-orchestration-wizard.md  # Orchestration wizard implementation plan  [Issue #665]
│       └── specs/                         # Feature specifications
│           ├── 2026-04-21-implement-harness-enforcement-design.md
│           ├── 2026-04-22-ci-quality-gates-design.md
│           ├── 2026-05-05-orchestration-wizard-design.md  # Orchestration wizard design spec — locked decisions, architecture layers, data model, CLI surface  [Issue #665]
│           └── 2026-05-19-dynamic-config-editing.md      # Dynamic config editing design spec  [Issue #719]
├── template/
│   ├── README-TEMPLATE.md                 # Template usage instructions
│   ├── .claude/                           # Reproducible template for new projects
│   │   ├── CLAUDE.md                      # Template CLAUDE.md; §4 (canonical templates rule) added in #708
│   │   ├── agents/                        # Template copies of all subagents
│   │   ├── commands/
│   │   │   ├── implement.md
│   │   │   └── validate-contracts.md
│   │   ├── hooks/
│   │   │   └── README.md
│   │   ├── settings.json
│   │   └── skills/                        # Template copies of core skills
│   │       ├── api-contract-validation/
│   │       ├── project-patterns/
│   │       └── security-patterns/
│   └── .maestro/
│       └── templates/                     # Byte-mirror of canonical .maestro/templates/ for scaffolding; embedded via include_bytes! in src/init/scaffold.rs; kept in sync by tests/template_mirror_drift.rs; fix drift with: cp -a .maestro/templates/. template/.maestro/templates/  [Issue #708]
│           ├── README.md
│           ├── manifest.toml
│           ├── core/
│           │   ├── premises.md
│           │   ├── tdd-cycle.md
│           │   └── dependency-graph.md
│           └── commands/
│               ├── implement.md
│               ├── pushup.md
│               ├── plan-feature.md
│               └── simplify.md
├── scripts/                               # Project-level shell scripts and config for architecture, file-size, coverage, and workflow automation
│   ├── allowlist-large-files.txt          # Allowlist for large files exempted from size checks; src/tui/screens/milestone_health/state/tests/mod.rs added (deadline 2026-07-22, pending at(step) helper)  [Issue #500]
│   ├── architecture-layers.yml            # Layer dependency rules for check-layers.sh
│   ├── check-coverage-tiers.sh            # Validate test-coverage tier thresholds
│   ├── check-file-size.sh                 # Enforce per-file LOC limits (500-line rule)
│   ├── check-layers.sh                    # Enforce architecture layer boundaries
│   ├── ci-code-changed.sh                 # Prints code=true unless every changed file since the given base is docs-only; used by ci.yml "Detect Code Changes" job to skip heavy Rust jobs on docs-only diffs
│   ├── ci-code-changed_test.sh            # Self-check for ci-code-changed.sh (mixed docs+code, later pushes, bad base); run by the CI changes job
│   ├── commit-helper.sh                   # /pushup helper: emits label-derived Conventional Commit draft and writes commit-draft.txt  [Issue #556]
│   ├── condense-issue.sh                  # Emit deterministic DOR-section issue-summary.md from cached gh issue JSON  [Issue #555]
│   ├── coverage-tiers.yml                 # Coverage tier definitions
│   ├── dor-lint.sh                        # Fast mechanical DOR lint for /implement; writes dor-lint.json and resolves blocker states  [Issue #555]
│   ├── gatekeeper-remediation.sh          # Only gh side-effect sink for gatekeeper FAIL remediation: comment cap, label allowlist, NUL-delimited loop; fails closed  [Issue #1038]
│   ├── pr-skeleton.sh                     # /pushup helper: emits PR body skeleton with summary placeholders, Closes line, and test plan  [Issue #556]
│   ├── regenerate-docs.sh                 # Convenience wrapper: runs `cargo test docs_gen_regenerate -- --ignored` to regenerate all AUTOGEN blocks in docs/configuration.md from schema  [Issue #717]
│   ├── update-milestone-graph.py          # Mechanical /pushup milestone dependency-graph updater with dry-run and post-PATCH verification  [Issue #554]
│   └── tests/                             # Pytest and bats coverage for scripts/. The one home for script bats tests: CI runs `bats scripts/tests/*.bats`; new script and hook bats tests go here  [Issue #1355, #1378]
│       ├── check-coverage-tiers.bats      # bats tests for check-coverage-tiers.sh (moved from tests/scripts/)  [Issue #1355]
│       ├── check-file-size.bats           # bats tests for check-file-size.sh (moved from tests/scripts/)  [Issue #1355]
│       ├── check-layers.bats              # bats tests for check-layers.sh (moved from tests/scripts/)  [Issue #1355]
│       ├── implement-gates.bats           # bats tests for .maestro/hooks/implement-gates.sh; fakes gh/cargo via fixtures/, isolates XDG_RUNTIME_DIR (moved from tests/hooks/)  [Issue #1378]
│       ├── notify.bats                    # bats tests for .maestro/hooks/notify.sh: Slack JSON payload, PowerShell escape, macOS/Linux regression, shellcheck (moved from tests/hooks/)  [Issue #583, #1378]
│       ├── release.bats                   # bats tests for release.sh merge wait/fallback (moved from tests/scripts/)  [Issue #1355]
│       ├── symlink-compat.bats            # Asserts that .claude/hooks is a symlink resolving to .maestro/hooks (moved from tests/hooks/)  [Issue #759, #1378]
│       ├── test_bats_location.bats        # Guard: fails if a tracked .bats file sits outside scripts/tests/  [Issue #1355, #1378]
│       ├── test_commit_helper.bats        # bats tests for label-to-prefix precedence, missing issue, gh availability, and draft-file writes  [Issue #556]
│       ├── test_condense_issue.bats       # bats tests for deterministic condensed issue summaries  [Issue #555]
│       ├── test_dor_lint.bats             # bats tests for DOR lint, blocker states, contracts, and label task-type mapping  [Issue #555]
│       ├── test_gatekeeper_remediation.bats # bats tests with a stub gh logging argv: comment/label posting, flag-like and word-split injection rejection, caps, fail-closed  [Issue #1038]
│       ├── test_pr_skeleton.bats          # bats tests for PR skeleton rendering, placeholders, Closes substitution, and draft-file writes  [Issue #556]
│       ├── test_update_milestone_graph.py # Unit tests for idempotency, anchored replacement, roll-up, token boundaries, dry-run, and verification failure  [Issue #554]
│       └── fixtures/                      # Markdown milestone graph fixtures plus issue JSON fixtures for DOR lint, summary, and /pushup helper tests  [Issues #554, #555, #556]; allowlist-*, layers-*, lcov-* inputs for the file-size/layers/coverage tests  [Issue #1355]; fake-cargo.sh, fake-gh.sh, init-test-repo.sh shims for implement-gates.bats  [Issue #1378]
│           ├── issue-conformant.json
│           ├── issue-missing-ac.json
│           ├── issue-with-contract-ref.json
│           ├── issue-with-open-blockers.json
│           ├── labels-bug.json
│           ├── labels-empty.json
│           ├── labels-enhancement-tech-debt.json
│           ├── labels-multi-bug-feat.json
│           ├── milestone-fresh.md
│           ├── milestone-rolled-up.md
│           └── milestone-token-boundary.md
├── benches/                               # Criterion benchmark crates
│   ├── parser.rs                          # Benchmark: stream-json parser throughput  [Issue #19]
│   └── turboquant.rs                      # Benchmark: TurboQuant quantization pipeline throughput
├── examples/                              # Cargo examples (`cargo run --example <name>`) — dev-only utilities not shipped in the binary
│   ├── multi-agent/                       # Multi-agent example configuration
│   │   └── maestro.toml                   # Example maestro.toml for a multi-agent setup
│   └── spike-toml-editor/                 # Throwaway spike: interactive TOML editor TUI (standalone workspace, not part of main Cargo workspace) — findings documented in SPIKE.md; issue #711
│       ├── Cargo.toml                     # Standalone workspace manifest; deps: ratatui 0.28, crossterm 0.28, toml_edit 0.22, anyhow 1; dev-deps: tempfile 3
│       ├── SPIKE.md                       # Spike findings: sections a–f, L0 hardening checklist, security checklist
│       ├── fixtures/
│       │   └── maestro.toml               # Trimmed fixture ([project], [sessions], [tui]) used by round-trip tests
│       ├── src/
│       │   ├── lib.rs                     # Library facade
│       │   ├── main.rs                    # Event loop and App state
│       │   ├── schema.rs                  # Schema / FieldType / EditedValue types; load / save / edit_value
│       │   └── widgets.rs                 # Pure ratatui render functions
│       └── tests/
│           └── round_trip.rs              # 14 tests: decor-preservation canaries and round-trip byte-identity
├── tests/                                 # Cargo integration tests (run as a separate binary, full crate access)
│   ├── pr_marker_roundtrip.rs             # 6 integration tests for PrMarker: write_atomic + read round-trip (with and without issue_number), legacy-marker tolerance (missing issue_number emits tracing::warn), concurrent-write safety via .tmp+rename, MarkerError variants  [Issue #735]
│   ├── settings_caveman.rs                # Integration tests for FsSettingsStore against real tempfiles: read/write/toggle round-trips for caveman mode, missing-key defaults, malformed JSON handling  [Issue #490]
│   ├── subagent_manifest_drift.rs         # Drift guard: set-difference between `.claude/agents/subagent-*.md` on disk and `[[subagents]]` slugs in `manifest.toml`; fails with a diff line on "missing from manifest" or "stale in manifest"; 5 unit tests + 1 live-repo integration test  [Issue #728]
│   ├── template_mirror_drift.rs           # Drift guard: asserts byte-equality between every file in `.maestro/templates/` and its mirror under `template/.maestro/templates/`; fails CI when the mirror is stale; fix with: cp -a .maestro/templates/. template/.maestro/templates/  [Issue #708]
│   ├── templates_render.rs                # 5 byte-identical regression tests asserting `.claude/commands/*.md` matches rendered output from `.maestro/templates/`; enforces drift detection in CI  [Issue #703, #729]
│   ├── legacy_skills_removed.rs           # 4 regression-guard tests asserting that `.claude/skills/simplify/` is absent from disk; prevents accidental re-introduction of the deprecated simplify skill  [Issue #760]
│   ├── teams_cookbook_fixtures.rs         # Integration tests validating all six `tests/fixtures/teams_cookbook/*.toml` files parse and resolve correctly via `Loader::resolve`  [Issue #675]
│   ├── tui_design_system.rs               # CI tests: doc drift (names cited in docs/tui-design-system.md must exist in src/ or tests/) and no raw `Color::` in src/tui/screens (allowlist can only shrink)
│   ├── workspace_skeleton.rs              # Guards the workspace: the three `crates/` are `[workspace].members`, and dependency direction follows ADR 006 (core depends on no frontend, TUI never on CLI, CLI on core only; CLI code lives in `crates/maestro-cli`)  [Issue #1304, #1307]
│   ├── fixtures/                          # Static test fixtures for integration and unit tests
│   │   ├── config_roundtrip/              # TOML fixtures used by roundtrip_overlay and roundtrip_overlay_single_key tests to verify comment-preserving saves  [Issue #712]
│   │   ├── dynamic_config/                # TOML fixtures for overlay_dynamic round-trip tests: add/remove/reorder entries in dynamic sections while preserving comments  [Issue #790]
│   │   │   ├── full_maestro.toml          # Fully-populated maestro.toml used to verify every section round-trips without data loss or comment stripping
│   │   │   ├── teams_add.toml.before      # Before-fixture for teams round-trip: validates that adding a `[teams.<id>]` entry with bindings encodes and decodes correctly via the StringList adapter  [Issue #803]
│   │   │   ├── with_comments.toml         # Sparse maestro.toml with inline and header comments; guards that comments survive a Config::save_into_str call unchanged
│   │   │   └── with_unknown_section.toml  # maestro.toml with a custom [my_tool] section unknown to Config; guards that unknown sections are preserved verbatim by the overlay merge
│   │   ├── state/
│   │   │   └── v0.json                    # Pre-version state-file fixture (no `version` key); used by state migration tests to assert that version=0 loads and migrates to CURRENT_STATE_VERSION=1  [Issue #665]
│   │   └── teams_cookbook/                # TOML fixtures for cookbook preset validation  [Issue #675]
│   │       ├── cheap-coder.toml           # Minimal coder preset with reduced reviewer depth
│   │       ├── fanout-reviewers.toml      # Fan-out preset distributing review across multiple agents
│   │       ├── inbox-triager.toml         # Idea-inbox bulk triage preset fixture
│   │       ├── repo-policy-coder.toml     # Coder preset enforcing repo-level policy gates
│   │       ├── ship-it.toml               # Expedited pipeline preset skipping non-critical gates
│   │       └── strict-reviewer.toml       # Reviewer preset with strict acceptance criteria
│   ├── gatekeeper/                        # Gatekeeper harness fixtures and tests
│   ├── hooks/                             # Python unittests for parse_gatekeeper_report.py (hook bats tests moved to scripts/tests/)  [Issue #1378]
│   └── manifests/                         # Test manifest fixtures
├── .gitignore                             # Includes .maestro/worktrees/ and runtime artifacts; .maestro/knowledge.md (written by maestro adapt, auto-loaded as system-prompt component by SessionPool::try_promote) is also excluded
├── Cargo.lock                             # Dependency lock file
├── Cargo.toml                             # Rust package manifest; tempfile promoted to runtime dependency; thiserror = "1" added; insta dev-dependency; optimized release profile; [features] section contains experimental-sanitizer = [] only (spike = [] feature and [[example]] agent_personalities_spike entry both removed in #539); flate2 and tar dependencies for tar.gz extraction in self-updater; strip-ansi-escapes = "0.2" for ANSI stripping in clipboard copy; toml_edit = "0.22" promoted to direct [dependencies] entry for comment-preserving config saves  [Issue #142, #233, #482, #499, #526, #536, #539, #712]
├── CHANGELOG.md                           # Release history following Keep a Changelog format
├── LICENSE
├── README.md                              # Project front door
├── ROADMAP.md                             # Project milestones and implementation order
├── SECURITY.md                            # Security policy: supported versions, vulnerability reporting, and disclosure process
├── directory-tree.md                      # This file — SINGLE SOURCE OF TRUTH for structure
├── maestro-state.json                     # Runtime state persistence file
└── maestro.toml                           # Runtime configuration; [sessions.context_overflow] section; guardrail_prompt option (commented); [sessions.completion_gates] with fmt, clippy, test defaults; [sessions.hollow_retry] section (policy, work_max_retries, consultation_max_retries); [project] gains optional language/languages/build_command/test_command/run_command fields (written by `maestro init --reset`); [views] section with agent_graph_enabled = true (default-on since v0.25.1 #710; older files without this key are migrated automatically on first startup)  [Issue #12, #40, #43, #275, #505, #525, #710]
```

## Core API Seam (planned workspace split)

> Decision: [`docs/adr/006-core-api-seam.md`](docs/adr/006-core-api-seam.md) (Issue #1303, epic #1302). The workspace skeleton (`crates/`, #1304) exists; #1305 moved the core modules into `crates/maestro-core`, #1306 the TUI into `crates/maestro-tui`, #1307 the CLI into `crates/maestro-cli`.

| Future crate | Today's paths | May consume |
|--------------|---------------|-------------|
| `maestro-core` | every other `src/` module (23 shared by both frontends, incl. `adapt` and non-screen `sanitize`), except the ratatui code outside `src/tui/` (`src/mascot/widget.rs`, `src/sanitize/screen.rs`), which moves to `maestro-tui` | nothing from either frontend |
| `maestro-tui` | `src/tui/` | core API only: session events (`SessionEvent` / `StreamEvent`), costs, config, the core `Action` enum, `StateStore` reads |
| `maestro-cli` | `crates/maestro-cli/src/` (`cli.rs`, `cli_team.rs`, `commands/`) | core API only (incl. the CLI entry points `adapt::cmd_adapt`/`cmd_prd`, `sanitize::cmd_sanitize`, `insight::run_cli`, `doctor`, `templates`); the `maestro` binary opens the TUI (ADR 006 #1307 amendment) |

Edges to cut: TUI → `commands::setup` / `commands::agent_provider_map`; CLI → TUI internals (`HomeScreen`, `TuiCommand`, `LogLevel`, `strip_ansi`). Full symbol lists live in the ADR.

## Quick Reference

| Path | Description |
|------|-------------|
| `.github/ISSUE_TEMPLATE/config.yml` | Template chooser config — blank issues disabled |
| `.github/ISSUE_TEMPLATE/bug.yml` | Bug report issue form with DOR fields; `Blocked By` required |
| `.github/ISSUE_TEMPLATE/feature.yml` | Feature request issue form with DOR fields; `Blocked By` required; `Dependency Graph` textarea for epic/multi-issue ordering |
| `.github/ISSUE_TEMPLATE/idea.yml` | Idea inbox issue form — 5 required textareas (the itch + Q1-Q4 honesty checks) + Q5 vision-alignment dropdown; auto-applies labels `idea` and `needs-triage` |
| `.github/workflows/ci.yml` | GitHub Actions CI pipeline (test, clippy, fmt, file-size, deny, audit, coverage, layers, **actionlint**) |
| `.github/workflows/release.yml` | Release automation: cross-platform builds, GitHub Release with SHA256 checksums + minisign signature (`sha256sums.txt.minisig`; requires `RELEASE_SIGNING_KEY` and `RELEASE_SIGNING_PUBLIC_KEY` secrets, see `docs/releases/key-rotation.md`), Homebrew tap update, Discord `#releases` notification (`notify-discord` job; requires `DISCORD_WEBHOOK_URL` secret) |
| `.github/workflows/self-host.yml` | Self-host smoke workflow (manual trigger); requires `MAESTRO_SELFTEST_PAT` and `MAESTRO_SELFTEST_OWNER` secrets; creates + destroys an ephemeral sandbox repo |
| `.claude/` | Claude Code agent configuration |
| `.claude/agents/` | Subagent definitions |
| `.claude/commands/` | Slash command definitions; `implement.md`, `pushup.md`, `plan-feature.md`, and `simplify.md` are **generated artifacts** — edit `.maestro/templates/commands/` and re-render with `maestro sync-templates` (Issues #703, #706) |
| `.claude/hooks` | Backward-compat symlink → `../.maestro/hooks`; present for one release only — will be removed in the next minor release (#759) |
| `.claude/skills/` | Reusable knowledge bases for subagents |
| `.claude/worktrees/` | Worktree checkouts managed by maestro |
| `.maestro/hooks/` | Canonical home for all agent-agnostic hook scripts (moved from `.claude/hooks/` in #759) |
| `.maestro/hooks/sentinel-path.sh` | Resolves XDG-aware sentinel path for `$GATE_LOG_DIR` persistence across non-persistent Bash tool shells |
| `.maestro/hooks/notify.sh` | Unix notification hook; Slack payload constructed with `jq -n --arg` (no raw string interpolation); PowerShell toast uses `escape_powershell_string` helper; `jq` is a soft runtime dependency — Slack notifications are skipped silently when absent (Issue #583) |
| `scripts/tests/symlink-compat.bats` | Asserts that `.claude/hooks` is a valid symlink resolving to `.maestro/hooks` (#759) |
| `.maestro/templates/` | Canonical template sources for the render engine; never edit rendered outputs under `.claude/commands/` directly; re-render with `maestro sync-templates`  [Issues #700, #706] |
| `.maestro/templates.lock` | SHA-256 lockfile for repo-relative rendered outputs; committed, updated by every `maestro sync-templates` run; `--check` mode uses this to detect drift  [Issue #706] |
| `.maestro/templates/core/` | Shared fragments (premises, TDD cycle, dependency-graph mandate) included by every command spec |
| `.maestro/templates/commands/` | Canonical command specs; four files ported/created in Issue #702: `implement.md`, `pushup.md`, `plan-feature.md`, `simplify.md` |
| `.maestro/templates/manifest.toml` | Structured TOML manifest consumed by `src/templates/manifest.rs`; sections: `[meta]` (schema version), `[placeholders.*]` (vocabulary), `[providers.*]` (per-provider capability flags); rewritten from comment-skeleton to typed TOML in Issue #701 |
| `crates/` | Cargo workspace members `maestro-core` (core modules, #1305), `maestro-tui` (TUI, #1306), `maestro-cli` (CLI, #1307) (ADR 006, Issue #1304) |
| `build.rs` | Build script: generates `maestro.1` man page and bash/zsh/fish completions into `OUT_DIR` at build time (Issue #18) |
| `docs/` | Project documentation |
| `docs/configuration.md` | Authoritative `maestro.toml` reference — every `[table]` with field types, defaults, and source pointers; CLI flag → config map for every `maestro <subcommand> --help` (Issue #674) |
| `docs/adr/` | Architecture Decision Records (ADRs); the only artifact merged to main from a spike branch |
| `docs/adr/001-agent-graph-viz.md` | ADR 001 — agent graph visualization; Go verdict: concentric/radial bipartite layout, Braille Canvas; tracking issue #513; productionized in Issue #526 |
| `docs/adr/003-minimax-quota-persistence.md` | ADR 003 — MiniMax quota persistence; fs2 lock choice, ~/.maestro path, sliding window, schema_version=1; tracking issue #775 |
| `docs/api-contracts/minimax-quota.json` | JSON Schema for `~/.maestro/minimax-quota.json`; schema_version:1 + RFC 3339 timestamp array; additionalProperties:false (Issue #775) |
| `docs/FOLLOW-UPS.md` | Pending hardening and security follow-up items (non-blocking; file as issues before next release) |
| `docs/RUST-GUARDRAILS.md` | Rust coding policy — single source of truth; amend via PR |
| `docs/tech-debt-catalog.md` | Tech-debt catalog generated by `maestro adapt` |
| `docs/templates.md` | Canonical templates developer guide — placeholder vocabulary, add commands/providers, drift detection, `maestro init` scaffolding (Issue #708) |
| `docs/tui-design-system.md` | TUI design-system reference for AI agents — theme tokens, widgets, screen wiring, global keys, UX rules, snapshot testing |
| `.claude/skills/tui-design-system/SKILL.md` | Thin skill pointing to `docs/tui-design-system.md` |
| `tests/tui_design_system.rs` | CI tests: doc-drift check for `docs/tui-design-system.md` + no raw `Color::` in `src/tui/screens` (allowlist can only shrink) |
| `tests/template_mirror_drift.rs` | Drift guard asserting byte-equality between `.maestro/templates/` and `template/.maestro/templates/` (Issue #708) |
| `template/.maestro/templates/` | Byte-mirror of canonical templates embedded by `src/init/scaffold.rs` via `include_bytes!`; kept in sync by `tests/template_mirror_drift.rs` (Issue #708) |
| `docs/releases/` | Per-version release notes in user-facing prose; GitHub release bodies are generated from these files (Issue #677) |
| `docs/releases/v0.25.0.md` | Release notes for v0.25.0 — multi-agent foundation |
| `docs/releases/v0.25.1.md` | Release notes for v0.25.1 — reliability patch |
| `docs/releases/v0.26.0.md` | Release notes for v0.26.0 — team orchestration |
| `docs/releases/v0.28.0.md` | Release notes for v0.28.0 — templates sync engine |
| `docs/releases/discord-v0.26.0-announcement.md` | Discord #releases announcement copy for v0.26.0 |
| `docs/releases/key-rotation.md` | Release-signing trust model: minisign keys, updater fail-closed verification, provisioning and rotation procedures |
| `docs/releases/.snapshots/` | Pre-edit snapshots of release notes before Issue #677 rewrite; kept for rollback, not published |
| `docs/teams/` | Team orchestration preset documentation (v0.26.0+) |
| `docs/teams/README.md` | Preset overview, three-tier resolution, five built-ins, CLI surface, headless launch, state migration; links to cookbook (Issue #675) |
| `docs/teams/cookbook/` | Hands-on team configuration recipes (Issue #675) |
| `tests/teams_cookbook_fixtures.rs` | Integration tests: all six cookbook TOML fixtures resolve via `Loader::resolve` (Issue #675) |
| `tests/fixtures/teams_cookbook/` | Six TOML preset fixtures exercised by `teams_cookbook_fixtures.rs` (Issue #675) |
| `docs/superpowers/specs/2026-05-05-orchestration-wizard-design.md` | Orchestration wizard design spec — locked decisions, architecture, data model |
| `docs/superpowers/specs/2026-05-19-dynamic-config-editing.md` | Dynamic config editing design spec  [Issue #719] |
| `docs/superpowers/plans/2026-05-05-orchestration-wizard.md` | Orchestration wizard implementation plan |
| `src/` | Rust source code |
| `src/main.rs` | CLI entry point; `--skip-doctor` flag on `run` subcommand; `cmd_run()` calls `validate_preflight()` before launch and uses `PromptBuilder::build_issue_prompt()` for issue sessions; `setup_app_from_config()` propagates `once_mode` into `App`; forces `max_concurrent=1` when `--continuous` is set; `cmd_dashboard()` with startup cleanup, config-driven wiring, and `FetchSuggestionData` queued on startup; invokes `config::run_startup_migration(Path::new("maestro.toml"))` after `Cli::parse()` to backfill default fields in existing configs; declares `mod updater`; declares `mod flags`; propagates startup gh auth check result into `App.gh_auth_ok`; declares `mod sanitize` (Issues #29, #34, #35, #36, #49, #52, #83, #85, #118, #141, #142, #158, #710) |
| `src/cli.rs` | CLI struct and subcommand definitions; `--once` flag on `run` subcommand exits after all sessions complete (CI/scripting mode); `--continuous` / `-C` flag auto-advances through ready issues; `generate_completions()`, `cmd_completions()`, `cmd_mangen()`; `Completions` and `Mangen` subcommands; `Commands::Team { action }` variant for team subcommands; `Commands::SyncTemplates { provider, check, dry_run }` variant for template sync (Issues #18, #83, #85, #665, #706) |
| `src/cli_team.rs` | clap subcommand types for `maestro team`; `TeamAction` enum with List/New/Explain/Manage/Launch variants and all CLI flags (Issue #665) |
| `src/continuous.rs` | `ContinuousModeState` and `ContinuousFailure` structs; state machine tracking current issue, completed/skipped counts, and accumulated failures for `--continuous` mode (Issue #85) |
| `src/budget.rs` | Per-session and global budget enforcement (Phase 3) |
| `src/sanitize/` | Output-sanitization pipeline (Issue #142) |
| `src/flags/` | Feature flag registry and runtime resolution (Issues #141, #146) |
| `src/flags/mod.rs` | `Flag` enum with 7 variants: `ContinuousMode`, `AutoFork`, `CiAutoFix`, `ReviewCouncil`, `ModelRouting`, `ContextOverflow`, `TurboQuant`; `FlagSource` enum (`Default`, `Config`, `Cli`); `serde` derive; `default_enabled()`, `description()`, `name()`, `all()` helpers |
| `src/flags/store.rs` | `FeatureFlags` store; per-flag source tracking; `HashMap`-based resolution order: CLI flag > config file > compile-time defaults; `source()` and `all_with_source()` methods |
| `src/mascot/` | Pixel-art and ASCII mascot rendering subsystem (Issues #473-476) |
| `src/mascot/mod.rs` | `MascotStyle` enum (`Sprite` \| `Ascii`) re-exported; `pub mod sprites` declared |
| `src/mascot/frames.rs` | `AsciiMascotFrames` (renamed from `MascotFrames`); `MASCOT_ROWS_ASCII` / `MASCOT_WIDTH_ASCII` constants replacing old `MASCOT_ROWS` / `MASCOT_WIDTH` aliases (Issue #476) |
| `src/mascot/widget.rs` | `MascotWidget`; `style: MascotStyle` field; `with_style()` builder; `render_sprite()` (128×128 pixel grid) and `render_ascii()` render paths (Issue #473) |
| `src/mascot/sprites.rs` | `sprite()` / `pixel()` accessors; embeds six 128×128 RGBA `.bin` files from `sprites/` at compile time via `include_bytes!` (Issue #474) |
| `src/mascot/sprites/` | Compiled pixel-art sprite data: `conducting.bin`, `error.bin`, `happy.bin`, `idle.bin`, `sleeping.bin`, `thinking.bin` — 128×128 px each (Issue #474) |
| `src/doctor.rs` | Preflight check system: `CheckSeverity`, `CheckResult`, `DoctorReport`, `run_all_checks()`, `print_report()`; `validate_preflight()` fails fast if any required check fails; `build_claude_cli_result()` (pub(crate), pure/testable); `check_claude_cli()` is Required severity; `build_gh_auth_result()` (pure/testable); `check_az_identity()` for Azure DevOps (Issues #49, #34, #52) |
| `src/git.rs` | `GitOps` trait, `CliGitOps`: commit+push; `list_remote_branches()`; `has_commits_ahead(branch, base)` — zero-commit gate consumed by auto-PR pipeline (#520); `WIP_SUBJECT_PREFIX`/`SUFFIX` constants; `backup_wip(branch)`, `amend_clean_and_push(branch)`, `head_is_wip_backup(branch)` trait methods + `CliGitOps` impls; `--` separator before branch positional in all push calls; leading-`-` refusal in `commit_and_push`; `MockGitOps` extracted to `git_mock.rs`; tests extracted to `git_tests.rs` (Phase 3, Issue #159, #514, #520, #562) |
| `src/models.rs` | Label-based model routing (Phase 3) |
| `src/prompts.rs` | Structured issue prompt builder with task-type detection; ProjectLanguage detection; guardrail resolution (Phase 3, Issue #43) |
| `src/adapt/` | Adapt pipeline: onboard existing projects to maestro workflow (Issues #87-95, #371) |
| `src/adapt/mod.rs` | Module exports; `cmd_adapt()` CLI entry point; adapt pipeline orchestration including scaffold phase; `pub mod scaffolder` (Issue #371) |
| `src/adapt/types.rs` | `AdaptPlan`, `AdaptReport`, `TechDebtItem`, `AdaptConfig`, `ScaffoldFileStatus`, `ScaffoldedFile`, `ScaffoldResult` type definitions (Issue #371) |
| `src/adapt/scanner.rs` | Project scanner Phase 1: detect language, framework, existing issues, CI config |
| `src/adapt/analyzer.rs` | Claude-backed analyzer Phase 2: structured adapt plan from scan results |
| `src/adapt/planner.rs` | Adaptation planner Phase 3: maps analyzer output to actionable plan steps |
| `src/adapt/materializer.rs` | Plan materializer Phase 4 — `GhMaterializer`: creates GitHub issues and milestones; `ensure_labels()` auto-creates missing labels before issue creation; `STANDARD_LABEL_COLORS` constant defines canonical hex colors for all maestro labels (Issues #93, #348) |
| `src/adapt/scaffolder.rs` | Scaffold phase — `ProjectScaffolder` trait, `ClaudeScaffolder` impl, `write_scaffold_files()`; generates project config files from the adapt plan (Issue #371) |
| `src/adapt/prompts.rs` | Claude prompt builders for the analyzer, planner, and scaffold phases; `build_scaffold_prompt()` added (Issue #371) |
| `src/adapt/knowledge.rs` | Knowledge-base compression (Phase 2.6 of `cmd_adapt`); `KnowledgeBase` struct (six `KnowledgeSection` fields); `write_knowledge_file()` writes `.maestro/knowledge.md`; auto-loaded by `SessionPool::try_promote` as a system-prompt component; 1 MiB size cap, symlink rejection, TOCTOU-safe load, envelope-wrapped injection (Issue #347) |
| `src/templates/` | Canonical command-template render engine; `render_for_provider(provider, command)` is the public entry point; sandbox-validated path traversal; MAX_INCLUDE_DEPTH=8 include guard (Issue #701) |
| `src/templates/error.rs` | `TemplateError` enum (thiserror); 11 variants covering all failure modes from manifest I/O to sandbox escape and include cycles (Issue #701) |
| `src/templates/manifest.rs` | `Manifest::load(path)` — deserializes `.maestro/templates/manifest.toml`; `#[serde(deny_unknown_fields)]` enforces forward-compatibility; `ManifestSubagent { slug, purpose }` struct added; `Manifest::subagents()` accessor returns `&[ManifestSubagent]` (Issues #701, #728) |
| `src/templates/rendered_cache.rs` | `RenderedTemplateStore` trait + `DiskRenderedTemplateStore` impl + `FakeRenderedStore` test double; disk impl reads pre-rendered template bodies from the provider's cache dir; installed on `SessionPool` and consulted by `try_promote` to inject template body for HTTP-generic providers when `origin == DirectUser` and `active_command.is_some()` (Issue #707) |
| `src/templates/provider_rules/mod.rs` | `TemplateProviderRules` trait; `NullRules` fail-closed stub; `null_rules()` helper returns `&'static NullRules`; re-exports `ClaudeRules`, `codex_rules()`, and `http_generic_rules()`; `read_sandboxed` + `read_skill_body` shared helpers consolidate the three formerly per-file sandbox-aware readers; Unix-gated `symlink_escape_is_rejected_by_starts_with_check` test (Issues #701, #703, #704, #705, #727) |
| `src/templates/provider_rules/claude.rs` | `ClaudeRules` — concrete `TemplateProviderRules` for Claude Code; `include()` delegates to `read_sandboxed`; 8 unit tests (Issues #703, #727) |
| `src/templates/provider_rules/codex.rs` | `CodexRules` — concrete `TemplateProviderRules` for Codex; `target_dir()=None`; `invoke_subagent` inlines as `## Sub-task: {name}`; `hook_gate` emits provider-neutral `bash .maestro/hooks/<script>`; `include()` delegates to `read_sandboxed`; `skill_link` delegates to `read_skill_body`; `subagent_list` delegates to `subagent_list::load_subagent_list_markdown()` (Issues #704, #727, #728) |
| `src/templates/provider_rules/http_generic.rs` | `HttpGenericRules` — shared `TemplateProviderRules` for HTTP-transport providers (Ollama, MiniMax) and Qwen; `target_dir()=None`; `hook_gate` renders orchestrator instruction text instead of a shell command; `include()` delegates to `read_sandboxed`; `skill_link` delegates to `read_skill_body`; `http_generic_rules()` singleton; 12 unit tests (Issues #705, #727, #728) |
| `src/templates/provider_rules/subagent_list.rs` | Shared `{{SUBAGENT_LIST}}` renderer; `render_subagent_list_default(&[ManifestSubagent])` — pure fn, pipeline-order rows, no trailing newline; `load_subagent_list_markdown()` — parses manifest and delegates; 7 unit tests including byte-identical check against the live manifest (Issue #728) |
| `tests/subagent_manifest_drift.rs` | Drift guard between `.claude/agents/subagent-*.md` on disk and `[[subagents]]` slugs in `manifest.toml`; `check_drift()` pure comparator; 5 unit tests + 1 live-repo integration test; fix guidance points to `manifest.toml` `[[subagents]]` block (Issue #728) |
| `src/templates/renderer/mod.rs` | Placeholder-expansion engine; walks token stream produced by `tokenize.rs`; enforces `MAX_INCLUDE_DEPTH = 8`; detects include cycles via a seen-set (Issue #701) |
| `src/templates/renderer/tokenize.rs` | Hand-written tokenizer (no regex); emits `Token::Literal`, `Token::Placeholder`, `Token::Include`; returns `TemplateError::UnterminatedPlaceholder` on malformed input (Issue #701) |
| `src/templates/renderer/tests/mod.rs` | 21 unit tests for the renderer: literal pass-through, placeholder expansion, unknown-placeholder error, include depth limit, sandbox escape rejection, cycle detection, and `NullRules` fail-closed (Issue #701) |
| `src/templates/renderer/tests/fakes.rs` | `FakeProviderRules` test double for `TemplateProviderRules`; configurable allow/deny lists for placeholder and provider capability checks (Issue #701) |
| `src/integration_tests/templates_render.rs` | 11 integration tests using tempdir fixtures; end-to-end coverage of `render_for_provider` and `render_command_in` including sandbox escape, include cycles, and missing-manifest error path (Issue #701) |
| `src/integration_tests/templates_runtime.rs` | Integration tests for HTTP-provider runtime template injection via `SessionPool::try_promote`; uses `FakeRenderedStore` to verify body injection when `origin == DirectUser` and `active_command.is_some()`; also covers no-op paths (origin mismatch, store absent, `target_dir` set) (Issue #707) |
| `tests/templates_render.rs` | 14 byte-identical regression tests (5 Claude + 4 Codex + 5 HTTP-generic) asserting rendered output matches `.claude/commands/*.md`; 1 `#[ignore]` regeneration helper; enforces drift detection in CI (Issues #703, #704, #705, #728) |
| `src/agent_provider/types.rs` | `AgentProvider` trait + `AgentProviderId`, `AgentProviderKind`, `AgentOutputFormat`, `ParserBinding`; `AgentRequest.force` flag; `AgentProviderDefinition.num_ctx`; `template_rules()` default method returns `null_rules()`; providers with dedicated rules (e.g. Claude, Codex, HTTP-generic) override this method (Issues #701, #703, #704, #705, #774, #775) |
| `src/agent_provider/types_tests.rs` | Provider trait unit tests; Qwen/Ollama/MiniMax moved out of inherit-NullRules list; 3 override tests assert `http_generic_rules()` returned by each provider (Issues #703, #704, #705) |
| `src/config/transport_warning.rs` | Pre-cutoff startup warning for the headless claude transport (fires from 2026-05-15; `Clock` trait + `MockClock`; `MAESTRO_SILENCE_TRANSPORT_WARN=1` read by the caller) (Issue #750) |
| `src/config/trust.rs` | Workspace trust gate (#1045): SHA-256 `content_hash`, `inventory()` of executable-bearing keys (agent command/env/extra_args, plugins[].run, completion gates, gates.test_command, project.build_command/test_command (#1845), review commands — built-in `claude`/`codex`/`qwen`/`opencode` binaries exempt), `TrustStore` persisted in the platform config dir keyed by canonical path + content hash (direnv-allow model; repo config can never self-grant), `evaluate()`/`has_config_supplied_commands()` |
| `src/session/gate_tools.rs` | Headless allowed-tool rules derived from a trusted config (#1845): exact `Bash(<cmd>)` per completion gate, `gates.test_command`, `project.build_command`/`test_command`, plus exact read-only git commands; `merge_derived` skips `plan` mode and the #1395 no-permission case |
| `src/doctor_allowed_tools.rs` | `maestro doctor` `headless tools` row listing the derived rules (#1845) |
| `docs/workspace-trust.md` | Workspace trust user guide (#1045): gated key families, untrusted-mode behavior per surface, `maestro trust`/`untrust` usage, record location and re-prompt-on-change semantics |
| `src/work/activity.rs` | `InteractionActivity` enum — pinned `[INTERACTION]`/`[TEARDOWN]` dashboard line formats + `emit_tracing()`; `ActivitySeverity`; consumed via `ActivityLog::emit_interaction` and `screens::interaction::activity_action` (Issue #742) |
| `docs/guides/claude-transport.md` | Headless vs interactive transport user guide + 2026-06-15 cutoff migration (Issue #752) |
| `docs/guides/interaction-sessions.md` | Interaction sessions user guide: launch combos, keymap, lifecycle, troubleshooting (Issue #743) |
| `docs/guides/ai-memory.md` | Per-agent ai-memory shim guide: shim recipe, `maestro.toml` wiring, server prerequisite, autowire hazard, troubleshooting from the #1084 spike matrix (Issue #1111) |
| `docs/spikes/2026-05-claude-interactive-transport.md` | Spike #747 feasibility report (GREEN): PTY drive + transcript tailing + env-scrub validation; prototype at `docs/spikes/prototypes/portable-pty-prototype.rs` |
| `docs/spikes/ai-memory.md` | Spike #1084 scenario matrix: maestro-style sessions under `ai-memory run` 3.4.5 in a sandbox (headless passthrough, autowire footprint, PTY, leases, privacy scrubbing, handoff); evidence for the shim-seam ADR |
| `testdata/claude-transcript/` | Canned 3-turn transcript fixture + stub `claude` REPL script for interactive-transport tests (Issue #749) |
| `src/agent_provider/claude/mod.rs` | `ClaudeProvider` impl; `ClaudeTransport` enum + `from_config_value()`; `InteractiveDriver::PortablePty`; transport dispatcher (text one-shots stay headless under Interactive); `interactive_slots` parked-children store; `with_transport()` constructor; `template_rules()` override returns `&'static ClaudeRules` (Issues #703, #748, #749, #750, #751) |
| `src/agent_provider/claude/headless.rs` | Headless subprocess logic relocated from the old `claude.rs` flat file; `--resume <id>` from `AgentRequest.resume_session_id`; session-id capture into `AgentRunResult.session_id` (Issues #748, #751) |
| `src/agent_provider/claude/interactive.rs` | Interactive (PTY) transport turn loop: `InteractiveBackend`/`InteractiveChild` traits, `run_session_turn` (park/reuse children keyed by session id, `--resume` re-attach with history skip, Ctrl-C cancel keeps child), transcript tail in `spawn_blocking` → bounded mpsc(64), `ANTHROPIC_*` env scrub (Issues #749, #751) |
| `src/agent_provider/claude/pty_backend.rs` | `portable-pty` production backend: openpty 132x40, env scrub/set, continuous drain thread, child reaped in Drop (Issue #749) |
| `src/agent_provider/claude/transcript_parser.rs` | Claude Code session-transcript JSONL → `StreamEvent` mapping; `turn_duration` → `Completed`; benign metadata skipped; contract at `docs/api-contracts/claude-transcript.json` (Issue #749) |
| `src/agent_provider/claude/interactive_tests.rs` | Mock-backend unit tests + real-PTY stub-claude e2e (`testdata/claude-transcript/stub-claude.sh`) for the interactive transport (Issues #749, #751) |
| `src/agent_provider/claude_pricing.rs` | Per-model Anthropic pricing — `ClaudeModelPrice` struct; USD/MTok rates for Opus/Sonnet/Haiku 4.x; cache-read at 10% input rate, cache-write at 125% input rate; `compute_cost(model, usage)` free fn (Issue #771) |
| `src/agent_provider/codex.rs` | `CodexProvider` impl; `template_rules()` override returns `codex_rules()` (Issue #704) |
| `src/agent_provider/codex/parser.rs` | Codex stream-json parser; `parse_turn_completed` now computes `cost_usd` via `codex/pricing.rs` (Issue #772) |
| `src/agent_provider/codex/parser_tests.rs` | Split test module for `codex/parser.rs` (no behavior change; extracted to stay under 400-LOC cap) (Issue #772) |
| `src/agent_provider/codex/pricing.rs` | Per-model Codex pricing — gpt-5-codex, gpt-5, o3; cached-input tier falls back to regular input rate when no cached rate is published; `compute_cost(model, usage)` free fn (Issue #772) |
| `src/agent_provider/codex/tests.rs` | Codex provider integration tests |
| `src/agent_provider/qwen.rs` | `QwenProvider` impl; `template_rules()` override returns `http_generic_rules()` (Issue #705) |
| `src/agent_provider/qwen_parser.rs` | Qwen stream parser |
| `src/agent_provider/qwen_tests.rs` | Qwen parser tests |
| `src/agent_provider/ollama/mod.rs` | `OllamaProvider` impl; emits `ContextUpdate` from `[agents.<id>].num_ctx` config field; `template_rules()` override returns `http_generic_rules()` (Issues #705, #774) |
| `src/agent_provider/ollama/http.rs` | Ollama HTTP transport |
| `src/agent_provider/ollama/tests.rs` | Ollama provider tests |
| `src/agent_provider/ollama/types.rs` | Ollama-specific types |
| `src/agent_provider/openai_compat/mod.rs` | OpenAI-compatible module re-exports |
| `src/agent_provider/openai_compat/sse.rs` | Shared OpenAI-compatible SSE parser; now extracts `prompt_tokens` / `completion_tokens` / `prompt_tokens_details.cached_tokens` from the final SSE frame (Issue #773) |
| `src/agent_provider/openai_compat/sse_tests.rs` | Split test module for `openai_compat/sse.rs` (extracted to stay under 400-LOC cap) (Issue #773) |
| `src/agent_provider/opencode.rs` | OpenCode provider facade |
| `src/agent_provider/opencode/parser.rs` | OpenCode stream parser; falls back to `opencode/pricing.rs` when telemetry reports `cost: 0` (Issue #773) |
| `src/agent_provider/opencode/pricing.rs` | Per-model OpenCode pricing fallback; applied when `step_finish.cost == 0`; unknown models return `0.0` (Issue #773) |
| `src/agent_provider/opencode/cost_tests.rs` | Split test module for OpenCode cost/pricing logic (Issue #773) |
| `src/agent_provider/opencode/tests.rs` | OpenCode provider integration tests |
| `src/agent_provider/minimax/mod.rs` | `MiniMaxProvider` impl; pre-spawn quota gate (warn ≥ 80%, refuse ≥ 95% unless `--force-quota`); `template_rules()` override returns `http_generic_rules()` (Issues #705, #775) |
| `src/agent_provider/minimax/client.rs` | MiniMax HTTP client |
| `src/agent_provider/minimax/pricing.rs` | Per-model MiniMax pricing — free tier always returns `0.0`; shape preserved for paid-tier future (Issue #775) |
| `src/agent_provider/minimax/quota.rs` | 5-hour sliding-window request quota for MiniMax free tier; `fs2` advisory file lock; `Clock` trait for deterministic tests; state persisted to `~/.maestro/minimax-quota.json`; `schema_version: 1` + `#[serde(deny_unknown_fields)]` hardening; `pub limit()` and `pub used_in_window()` accessors added for `QuotaSnapshot` impl (Issue #775, #848) |
| `src/agent_provider/minimax/tests.rs` | MiniMax provider tests |
| `src/agent_provider/minimax/types.rs` | MiniMax-specific types |
| `src/agent_provider/mod.rs` | Agent provider module facade |
| `src/agent_provider/parser.rs` | Shared agent stream parser helpers |
| `src/agent_provider/test_fakes.rs` | Shared test fakes for agent provider tests |
| `src/gates/` | Completion gates: TestsPass, FileExists, FileContains, PrCreated, Command (Phase 3, Issue #40) |
| `src/updater/` | Self-upgrade subsystem: version check, binary installation, and restart (Issue #118) |
| `src/updater/mod.rs` | `UpgradeState` state machine (`Idle` → `Checking` → `UpdateAvailable` → `Downloading` → `Installing` → `Done` / `Failed`); `ReleaseInfo` type; `pub mod` declarations for `error`, `lock`, `replace` (Issue #499) |
| `src/updater/checker.rs` | `UpdateChecker` trait; `GitHubReleaseChecker` hits GitHub Releases API; semver version comparison; asset names use Rust target triples (e.g. `aarch64-apple-darwin`); checksum file resolves to `sha256sums.txt`; `check_for_update()` async entry point (Issues #118, #233) |
| `src/updater/error.rs` | `UpdateError` enum (thiserror); variants: `Io`, `TempFile`, `Rename`, `CurrentExe`, `Download`, `NoAsset`, `Checksum`, `Lock` (Issue #499) |
| `src/updater/installer.rs` | `Installer` holds `Arc<dyn BinaryReplacer>`; `install_with_backup` delegates via `spawn_blocking`; `download_and_install` returns typed `UpdateError`; `.tar.gz` archives extracted via `flate2` + `tar` pipeline (Issues #118, #233, #499) |
| `src/updater/installer_tests.rs` | Split test module loaded via `#[path]` from `installer.rs`; unit tests for `Installer` using `MockBinaryReplacer` (Issue #499) |
| `src/updater/lock.rs` | `UpdateLock` RAII guard; lock file acquired with `O_NOFOLLOW` + `O_CLOEXEC` to prevent symlink attacks and fd leaks (Issue #499) |
| `src/updater/replace.rs` | `BinaryReplacer` trait; `AtomicBinaryReplacer` impl using `NamedTempFile` + atomic rename for safe in-place binary replacement (Issue #499) |
| `src/updater/restart.rs` | `RestartBuilder` and `RestartCommand`: pure, testable post-upgrade re-exec command construction; no side effects until `.execute()` is called |
| `src/provider/` | Multi-provider abstraction layer (Issue #29) |
| `src/provider/mod.rs` | create_provider factory; detect_provider_from_remote |
| `src/provider/types.rs` | ProviderKind enum; re-exports Issue/Priority/MaestroLabel/SessionMode/Milestone |
| `src/provider/azure_devops.rs` | AzDevOpsClient (`az` CLI); parse_work_items_json; stub `list_milestones()`; stub `list_labels()` and `create_label()` to satisfy `GitHubClient` trait (Issue #348) |
| `src/provider/github/` | GitHub API integration (Phase 2) |
| `src/provider/github/types.rs` | GhIssue (milestone, assignees fields added), GhMilestone, Priority, MaestroLabel, SessionMode |
| `src/provider/github/client.rs` | GitHubClient trait + `list_milestones()`; GhCliClient; MockGitHubClient; `parse_issues_json`; `parse_milestones_json`; `is_auth_error()`, `is_gh_auth_error()`; auth error detection in `run_gh()` (Issue #158); `list_labels()` and `create_label()` on trait and `GhCliClient` impl; `MockGitHubClient` gains helpers (Issue #348) |
| `src/provider/github/ci.rs` | `CiChecker` (`check_pr_status`, `fetch_failure_log`); `CiStatus`; `CiPollAction`; `PendingPrCheck`; `build_ci_fix_prompt`; `truncate_log`; `parse_ci_json`; `decide_ci_action`; `local_gate_for_check()` maps a check name to a local gate command string (Issues #41, #695) |
| `src/provider/github/labels.rs` | Issue label lifecycle transitions |
| `src/provider/github/merge.rs` | `PrMergeCheck` trait (mockable); `PrMergeChecker` impl (`gh pr view` + `git diff`); `MergeState` enum; `PrConflictStatus` struct; conflict fix prompt builder |
| `src/provider/github/pr.rs` | Automated PR creation |
| `src/modes/` | Session mode definitions: orchestrator, vibe, review (Phase 3) |
| `src/notifications/` | Interruption system with Info/Warning/Critical/Blocker levels (Phase 3); `desktop.rs` adds `DesktopNotifier` trait + macOS `OsascriptNotifier` that fires on session Completed/Error events (Issue #487) |
| `src/orchestration/` | L1–L3 orchestration layer: team dispatch, cost estimation, and cross-issue scheduling (Issue #663) |
| `src/orchestration/dispatch.rs` | L1 subagent dispatch — `DispatchContext`, `dispatch_subagent`, `compose_prompt`, `parse_result`; translates `Task(role)` into a provider session via `ManagedSession` (Issue #663) |
| `src/orchestration/dispatch_tests.rs` | Inline tests for dispatch: parse round-trips, shape-mismatch errors (Issue #663) |
| `src/orchestration/cost.rs` | Locked cost-estimate formula — `estimate_tokens`, `estimate_cost_usd`, and 4 `pub const`s (`L2_SYSTEM_PROMPT_TOKENS`, `AVG_ISSUE_CONTEXT_TOKENS`, `RECOVERY_BUDGET`, `COST_PER_TOKEN`) (Issue #663) |
| `src/plugins/` | Plugin and hook execution system (Phase 3) |
| `src/plugins/hooks.rs` | HookPoint enum for plugin attachment points |
| `src/plugins/runner.rs` | External plugin command execution per hook point |
| `src/review/` | Review pipeline: single dispatcher and council orchestration (Phase 3) |
| `src/review/council.rs` | Parallel multi-reviewer council |
| `src/review/dispatch.rs` | Single reviewer execution and config |
| `src/session/` | Claude CLI process and session lifecycle management |
| `src/session/adopt.rs` | Adopt-pipeline guard types (#1053): `ADOPT_QUIET_PERIOD` (10-min transcript quiet window), `AdoptOutcome` (`session_id` + `live_warning`), `modified_within()` mtime guard, `transcript_is_live()` locating the transcript via the interactive transport's own path rule (Issue #1053) |
| `src/session/health.rs` | Stall detection and HealthCheck trait (Phase 3) |
| `src/session/retry.rs` | Configurable retry policy; `hollow: HollowRetryConfig` field; `effective_max()` dispatches by policy + session intent (Phase 3, Issue #275) |
| `src/session/pool.rs` | Concurrent session pool with queue and auto-promote; guardrail_prompt merged into system prompt; `find_by_issue_mut()`; `create_interaction_session`, `clone_active_interaction`, `upsert_interaction` (with terminated-resurrection guard); `find_active_interaction_by_issue_mut()`; `#[cfg(test)] interaction_close_reason` accessor; `create_adopted_session()` binding an external conversation id with no worktree and the transcript's original cwd (Issue #40, #43, #738, #739, #1053) |
| `src/session/worktree.rs` | Git worktree isolation per session |
| `src/session/cleanup.rs` | Orphaned worktree detection and removal (Phase 3) |
| `src/session/logger.rs` | Per-session file logging to .maestro/logs/ (Phase 3); `cleanup_old_logs` refuses symlinked/non-dir log roots and only removes old `<uuid>.log` files (Issue #1031) |
| `src/session/logger_tests.rs` | Unit tests for `logger.rs` (sibling via `#[path]`): log_event coverage, list_logs, cleanup_old_logs symlink/non-dir guards and entry filter (Issue #1031) |
| `src/session/context_monitor.rs` | ContextMonitor trait + ProductionContextMonitor: per-session context tracking (Issue #12) |
| `src/session/fork.rs` | SessionForker trait + ForkPolicy: auto-fork on overflow, continuation prompt builder (Issue #12) |
| `src/session/role.rs` | Role enum (5 variants) + derive_role() keyword classifier; Session::role field for O(1) render-time lookup (Issue #538); `role_for_subagent_name()` lookup mapping the 7-entry maestro subagent registry to Roles; `#[allow(dead_code)]` on `ToolMeta::subagent_name` and `role_for_subagent_name` removed now that both are consumed by the activity-log chip renderer (Issues #542, #543) |
| `src/session/team_runner.rs` | `TeamLauncher` trait + `run_team()` fn; walks `Scheduler::levels()` with a `tokio::sync::Semaphore` capped at `max_parallel`; `TeamOutcome`, `IssueFailure` result types (Issue #881) |
| `src/session/team_runner_tests.rs` | 5 inline unit tests for `run_team`: happy path, partial failure, semaphore cap, empty levels, single-issue level (Issue #881) |
| `src/session/interaction.rs` | `InteractionSession`, `TurnRole`, `CloseReason`, `TurnRecord`, `TurnState` types; `queued_terminator` field; `signal_terminator()` / `fire_terminator()` state-machine methods; `settled_banner()` helper; `Session::interactive_banner()`; `InteractionState` removed in #950 (Issue #734, #739, #950) |
| `src/session/interaction_lifecycle.rs` | `InteractionLifecycleEvent` enum: `PrLinkedToIssue` (emitted when a PR marker terminates an active interaction), `WorktreeWiped` (scaffold for #740), `SessionClosed` (scaffold for #741) (Issue #739) |
| `src/session/interaction_tests.rs` | Unit tests for `interaction.rs` extracted via `#[path]` to stay under the 400-LOC cap; covers terminator state machine and Idle-path wiring (Issue #739) |
| `src/session/interaction_turn.rs` | Per-turn `claude --resume` spawn loop; `SpawnAgent` trait + `ClaudeCliSpawner`, `InteractionSession::send_turn`, `TurnEvent`/`TurnError`/`TurnArgv`/`TurnOutcome`/`TurnHandle`, `build_turn_argv`; session_id capture, streaming, cancellation, degraded mode (Issue #737) |
| `src/state/` | State persistence and file conflict management |
| `src/state/file_claims.rs` | Per-session file claim registry |
| `src/state/progress.rs` | Session phase tracking (Phase 3) |
| `src/tui/` | Terminal UI (ratatui) |
| `src/tui/mod.rs` | Event loop; `handle_screen_action()`; command processing; `launch_session_from_config()`; `FetchSuggestionData` async handler for GitHub ready/failed counts and milestone progress; spawns async version check on startup via `check_for_update()` — result delivered as `VersionCheckResult` data event; key handlers for upgrade confirmation banner (`[y]` confirm / `[n]` decline); `CompletionSummary` key-intercept branch with `[i]` issue browser, `[r]` new prompt, `[l]` activity log view, `[Enter]`/`[Esc]` dashboard; `ContinuousPause` key-intercept overlay: `[s]` skip, `[r]` retry, `[q]` quit continuous loop; exit path respects `once_mode`; `PromptInputScreen` always constructed with injected history for correct Up/Down recall; `pub mod theme`; `RunAdaptScaffold` command dispatch; `pub(crate) mod agent_graph` wired; background fetch task for CI error log (`TuiCommand::LaunchCiErrorReview` → spawns async fetch and delivers `TuiDataEvent::CiErrorLogFetched`); `pub mod call_log` registered (Issue #868); command-pump arm for `TuiCommand::RunTeam` spawns `RealTeamLauncher::run_team()` and posts `TuiDataEvent::TeamLaunchResult` (Issue #881); command-pump arm for `TuiCommand::SendInteractionTurn` calls `send_turn` on a session clone via `ClaudeCliSpawner`, streams `TurnEvent`s back over `data_tx`, writes mutated session back (Issue #738); event-loop tick calls `poll_interaction_auto_nav()` and emits `ScreenAction::Pop` when teardown completes (Issue #741) (Issues #31-33, #35, #38, #46-48, #83, #84, #85, #118, #232, #371, #526, #695, #868, #881, #738, #741) |
| `src/tui/team_runner_glue.rs` | `RealTeamLauncher`: production `TeamLauncher` bridge wrapping `data_tx + ProviderConfig`; used by the TUI command-pump to hand off to `run_team()` (Issue #881) |
| `src/tui/agent_graph/` | Productionized agent graph visualization module; all items `pub(crate)`; phase-offset and aspect-ratio bugs fixed (Issue #526) |
| `src/tui/agent_graph/mod.rs` | Module facade; re-exports `pub(crate)` items from sub-modules (Issue #526) |
| `src/tui/agent_graph/model.rs` | `GraphNode`, `GraphEdge`, `NodeId`, `NodeKind`, `Positioned` data types; `build_graph()` signature updated to `&[&Session]`; `NodeId::Team(Uuid)` variant added; `NodeKind::Team { primitive, member_count }` variant added; `build_graph_with_teams()` entry point added (Issues #526, #527, #664) |
| `src/tui/agent_graph/layout.rs` | `Viewport` struct; `Layout` trait; `ConcentricLayout` impl (inner agent ring, barycenter-sorted outer file ring); `cell_aspect()` returns `0.5` for aspect-ratio correction applied to x coordinates; match arms extended for `NodeId::Team` and `NodeKind::Team` (Issues #526, #664) |
| `src/tui/agent_graph/personalities.rs` | Per-role 6×6 ghost sprite grids, `role_color()`, `role_abbrev()` (3-char ASCII fallback), and `chip_glyph_for_role()` (single Unicode glyph for activity-log chips); lifted from the now-removed ADR-002 spike and productionized; implements ADR-002 (Issues #539, #543) |
| `src/tui/agent_graph/label_placement.rs` | `LabelPlacement`: computes the largest angular gap among outbound edges from an agent and places the `#NNN` issue-number chip at that gap's midpoint (north when no edges); anchor is shifted by `(1 − cos θ) / 2 × label_width` cells to keep east/west labels clear of their adjacent edge bundle; `place_file_label()` per-side anchor logic (right-half grows rightward, left-half grows leftward, `FILE_LABEL_DEAD_BAND` center band stays centered); `truncate_with_ellipsis()` for labels that overshoot available outward span; `FILE_LABEL_BORDER_MARGIN_CELLS` constant (Issue #567, #568) |
| `src/tui/agent_graph/render.rs` | ratatui `Canvas` renderer; draws edges as `Line` shapes, agent nodes as `Rectangle` + label, file nodes as label-only (no marker rectangle, label anchored at edge endpoint per #569); sprite/abbrev rendering via `personalities` module; single-agent fallback card; 80×24 min-size guard; agent chip placement delegated to `label_placement::LabelPlacement`; file-arm labels placed via `label_placement::place_file_label`; `NodeKind::Team` render arm added (container box with member_count label) (Issues #526, #539, #567, #568, #569, #664) |
| `src/tui/agent_graph/render_label_placement_tests.rs` | Regression snapshot tests for label placement: `agent_label_does_not_overlap_south_edge` and `agent_label_does_not_overlap_south_edge_nerd_font` pin the corrected chip position for the one-agent-two-south-files layout (Issue #567) |
| `src/tui/app/` | App state module split into focused sub-files; `App` struct with `nav_stack: NavigationStack` field (replaces `confirm_exit_return_mode`); `navigate_to()`, `navigate_back()`, `navigate_back_or_dashboard()`, `navigate_to_root()` navigation methods; `theme: Theme`; `gh_auth_ok: bool`; `upgrade_state: UpgradeState`; `pending_prs: Vec<PendingPr>`; `config_path: Option<PathBuf>` propagated from `LoadedConfig` for settings save; `desktop_notifier: Arc<dyn DesktopNotifier>`; `notify_error_flash: Option<(String, Instant)>`; `tick_notify_error()` per-frame error drain; `pub minimax_quota: Option<Arc<MinimaxQuota>>` field + `App::with_minimax_quota` builder for wiring live quota into TUI render sites; `enabled_agent_ids()` and `build_agent_provider_map()` relocated to `src/commands/agent_provider_map.rs` in Issue #1000 — call sites repointed to `crate::commands::agent_provider_map::*` (Issues #12, #31-33, #35, #38, #40, #41, #43, #46-48, #52, #83, #84, #85, #118, #158, #342, #437, #487, #769, #1000) |
| `src/tui/app/types.rs` | `TuiMode` enum (+ `AgentGraph`, `GateOutputViewer(Uuid)`, `CiErrorReview`, `TeamWizard` variants) with `breadcrumb_label()` for human-readable mode names; `NavigationStack` struct — push/pop/peek/clear/breadcrumbs with a cap of 32 entries; `TuiCommand` (+ `RunAdaptScaffold`, `LaunchCiErrorReview`, `RunTeam { scheduler, app_default_agent }`, `SendInteractionTurn`), `TuiDataEvent` (+ `AdaptScaffoldResult`, `CiErrorLogFetched`, `TeamLaunchResult(Result<(), String>)`, `InteractionTurnEvent`, `InteractionTurnComplete`), `SuggestionDataPayload`, `CompletionSummaryData`, `CompletionSessionLine` (+ `worktree_path: Option<PathBuf>`), `GateFailureInfo`; `has_failed_gates()` and `first_failed_gates_session()` helpers on `CompletionSummaryData`; `ScreenState` gains `team_wizard_screen: Option<TeamWizardScreen>` field (Issues #342, #371, #527, #560, #664, #695, #881, #738) |
| `src/tui/app/completion_summary.rs` | `build_completion_summary()`; populates `gate_failures` for `FailedGates` sessions (previously populated for `NeedsReview` only); `transition_to_dashboard()` now calls `navigate_to_root()` to fully clear the nav stack on dashboard return (Issues #342, #560) |
| `src/tui/app/clipboard_action.rs` | `App::copy_focused_response()` + `App::copy_focused_response_enabled()` predicate; `CopyOutcome` enum (`Success`, `NoContent`, `NotEnded`, `Failed`); `set_copy_toast()` / `tick_copy_toast()` with `COPY_TOAST_TTL_MS = 2_000` (Issue #482) |
| `src/tui/app/settings_actions.rs` | `SettingsStore`-backed `App` methods extracted from `app/mod.rs` to keep it under the file-size cap: `with_settings_store()`, `caveman_mode()`, `process_pending_caveman_toggle()` (Issue #482) |
| `src/tui/app/gate_retry.rs` | `App::retry_completion_gates(session_id)`: re-runs the post-completion gate suite against the retained worktree; invoked by `[g]` in the failed-gates recovery modal (Issue #560) |
| `src/tui/app/ci_error_review.rs` | `App::open_ci_error_review()`: builds a `FailingPrSnapshot` from the currently-selected PR and pushes `TuiMode::CiErrorReview`; `App::handle_ci_error_review_confirm()`: confirms the popup and calls `spawn_ci_fix_session`; `FailingPrSnapshot` struct (Issue #695) |
| `src/tui/app/ci_error_review_tests.rs` | Unit tests for `ci_error_review.rs`; split into sibling file to stay under the 400-line cap (Issue #695) |
| `src/tui/app/session_spawners_resume_tests.rs` | Tests for `spawn_resume_implement_session()` and `create_gate_fix_session()`; split from `session_spawners.rs` to stay under the 400-line cap (Issue #695) |
| `src/tui/app/completion_git.rs` | `App::backup_wip_before_gates()`: creates a WIP sentinel commit via `git_ops.backup_wip()` before gates run, guaranteeing model edits survive gate failure, crash, or manual worktree removal; `App::amend_or_commit_and_push()`: amends the WIP commit on gate success, leaving it as a safety net on failure; `sanitize_log` imported from `src/util/sanitize.rs` (function hoisted out of `auto_pr.rs` in #562) (Issue #562) |
| `src/git_mock.rs` | `MockGitOps`: test double extracted from `git.rs` to keep both files under the 400-LOC cap; configurable stubs for all `GitOps` trait methods including `backup_wip`, `amend_clean_and_push`, `head_is_wip_backup` (Issue #562) |
| `src/git_tests.rs` | Unit tests for `git.rs` extracted to sibling file (attached via `#[cfg(test)] #[path]`); covers flag-injection refusal, WIP sentinel subject line, amend happy path, `head_is_wip_backup` predicate, and `--` separator in push argv (Issue #562) |
| `src/integration_tests/wip_backup.rs` | Pipeline-level regression tests using real git in a tempdir; covers the full backup→gate→amend-or-retain sequence and validates that model work is never lost on gate failure (Issue #562) |
| `src/tui/shell_launcher.rs` | `ShellLauncher` trait + `OsShellLauncher` impl (`$SHELL` spawned via `std::process::Command`); `FakeShellLauncher` test double; injected into `App` via `with_shell_launcher()`; invoked by `[s]` in the failed-gates recovery modal (Issue #560) |
| `src/tui/screens/gate_output_viewer.rs` | `GateOutputViewer`: full-screen paged view of gate stderr; keyboard-scrollable; dispatched by `[v]` in the failed-gates recovery modal via `TuiMode::GateOutputViewer(Uuid)`; `[q]`/`[Esc]` pops back to the completion overlay (Issue #560) |
| `src/tui/screens/ci_error_review.rs` | `CiErrorReviewScreen`: popup overlay shown in Overview when `[e]` is pressed on the CI monitor; `FetchPhase` enum (`Loading`, `Ready { log_excerpt }`, `Failed { reason }`); `CiErrorReviewState`; `CiFixConfig`; `sanitize_for_terminal()`; renders failed check names, log excerpt, and local gate command; `[Enter]` confirms and launches fix session, `[Esc]` dismisses (Issue #695) |
| `src/tui/snapshot_tests/run_summary.rs` | 2 insta snapshot tests for the Run summary on the completion path at 80×24: `snapshot_run_summary_success_80x24` (success path — hint bar `[i][r][l][q]`) and `snapshot_run_summary_failed_gates_80x24` (failed-gates path — hint bar `[s][g][r][v][q]`); uses `make_failed_gates_session()` fixture and `draw_session_summary()` via `completion_footer_spans()` and `completion_run_state()` (Issues #560, #1496) |
| `src/tui/theme.rs` | `Theme` (resolved ratatui `Color` fields); `ThemeConfig` (`preset` + `overrides`); `ThemePreset` (`Dark`, `Light`); `ThemeOverrides` (per-field optional overrides); `SerializableColor` (named string / `#rrggbb` hex / 256-color index); `ColorCapability`; all 14 TUI rendering files consume theme fields instead of hardcoded `Color::` constants (Issue #38) |
| `src/tui/activity_log.rs` | Scrollable log widget; `ToolMeta { tool_name, subagent_name }` carried on dispatch tool entries (`Agent` / `Task` / `Skill`); `push_tool()` accepts `subagent_name`; `ActivityLog::draw()` signature extended with `use_nerd_font: bool` to gate `chip_glyph_for_role()` rendering; role-colored chip span inserted before message text for known subagent dispatch entries; `ToolMeta::subagent_name` and `role_for_subagent_name` dead-code allows removed (Issues #542, #543) |
| `src/tui/clipboard.rs` | `Clipboard` trait + `SystemClipboard` impl (arboard); `strip_ansi()` helper strips ANSI escape sequences before clipboard write (Issue #482) |
| `src/tui/clipboard_toast.rs` | Toast renderer: 2-second status-bar overlay confirming clipboard copy success or failure (Issue #482) |
| `src/tui/keybinding_hints.rs` | Dim-aware hint bar span builder; `keybinding_hints_spans()` emits `[c] Copy` dimmed when no response or session is streaming (Issue #482) |
| `src/tui/cost_dashboard.rs` | Per-session and aggregate cost display (Phase 3) |
| `src/tui/turboquant_dashboard.rs` | TurboQuant savings dashboard; `draw_turboquant_dashboard()`; `classify_savings()` → `(Vec<SessionSavings>, bool)`; `aggregate_savings()` → `AggregateSavings`; renders "Estimated Savings (projection)" (italic, rounded border) when no fork-handoff data, "Actual Savings" (bold, plain border) when real handoff metrics exist; per-session rows show `ACTUAL` or `proj.` kind markers (Issue #346) |
| `src/tui/dep_graph.rs` | ASCII dependency graph visualization (Phase 3) |
| `src/tui/detail.rs` | Session detail view (Phase 3) |
| `src/tui/fullscreen.rs` | Fullscreen session view with phase progress overlay (Phase 3) |
| `src/tui/help.rs` | Help overlay widget with keybinding reference (Phase 3) |
| `src/tui/markdown.rs` | markdown-to-ratatui rendering module; `wrap_and_push_text()` performs width-aware word wrapping when appending text spans to a line buffer |
| `src/tui/navigation/` | Keyboard navigation system and focus management (Issue #37) |
| `src/tui/navigation/mod.rs` | Module exports for navigation subsystem |
| `src/tui/navigation/focus.rs` | `FocusManager`: focus ring, widget focus state tracking |
| `src/tui/navigation/keymap.rs` | Keymap definitions: action-to-key bindings, context-sensitive keymaps |
| `src/tui/panels.rs` | Split-pane multi-session view; `panel_border_type()` returns thick borders for the focused grid panel; `▸` indicator on the selected panel title; `GatesRunning` (Cyan), `NeedsReview` (LightYellow), and `CiFix` (LightMagenta) status colors (Issues #40, #41) |
| `src/tui/ui.rs` | `draw_upgrade_banner()`: top-of-screen banner that renders all `UpgradeState` variants; `draw_gh_auth_warning()`: persistent top-of-screen banner shown when gh CLI is not authenticated, blocks gh-dependent actions until resolved; `completion_footer_spans()` / `completion_run_state()` (pub(crate)): the completion path draws the Run summary (`session_summary::draw_session_summary`, non-interactive) — success keys `[i][r][l][q]`, failed-gates keys `[s][g][r][v][q]`; sessions with a PR link or failures start expanded (#1496); `ContinuousPause` render branch with pause overlay and status bar indicator; render arm for `TuiMode::GateOutputViewer(id)` dispatches to `gate_output_viewer::draw()`; render arm for `TuiMode::CiErrorReview` dispatches to `ci_error_review::draw()`; render arm and screen-resolution arm for `TuiMode::TeamWizard` dispatches to `team_wizard::draw()`; `HelpBarContext` struct drives context-aware keybinding dimming in the help bar; breadcrumb trail rendered in status bar from `nav_stack.breadcrumbs()` using `TuiMode::breadcrumb_label()`; `should_show_dashboard_mascot_panel()` / `dashboard_mascot_panel_width()` style-aware panel gate; passes `MascotStyle` through `draw_mascot_block()`, `HomeScreen::set_mascot()`, `LandingScreen::set_mascot()`; uses `keybinding_hints_spans()` for hint bar; ticks and renders clipboard toast overlay; `draw()` reads `views.agent_graph_enabled` and dispatches to `agent_graph::render::draw_agent_graph` or falls back to panels view; `draw_token_dashboard_with_app_quota` helper unifies both TokenDashboard render sites to thread `app.minimax_quota` into the widget (Issues #83, #84, #85, #118, #158, #218, #342, #473, #482, #527, #560, #664, #695, #769) |
| `src/tui/screens/` | Interactive TUI screen components (Issues #31-33) |
| `src/tui/screens/mod.rs` | `ScreenAction` enum, `SessionConfig`; re-exports all screen types including `PromptInputScreen`; adds `pub mod wizard_fields`; adds `pub mod gate_output_viewer`; adds `pub mod ci_error_review`; adds `pub mod team_wizard`; adds `pub mod interaction`; `ScreenAction::PushTeamWizard { mode, preselect }`, `ScreenAction::SendInteractionTurn`, `ScreenAction::QuitInteraction` variants added; `LaunchCiFix` and `CiFixConfig` re-exported; removes `wizard_paste` (Issues #31-33, #86, #447, #560, #664, #695, #738) |
| `src/tui/screens/adapt_follow_up.rs` | `AdaptFollowUp`: post-scaffold follow-up prompt screen |
| `src/tui/screens/hollow_retry.rs` | `HollowRetryScreen`: minimal retry prompt overlay for stalled sessions awaiting user confirmation |
| `src/tui/screens/adopt_picker/` | `AdoptPickerScreen`: global list of external Claude Code transcripts (`scan_transcripts`), filter-as-you-type, live-row badge and confirm modal, adopt → `ScreenAction::AdoptSession` (Issue #1054); `draw.rs` renders, `tests.rs` and `snapshot_tests.rs` cover behavior and renders |
| `src/tui/screens/milestone.rs` | `MilestoneScreen`: milestone list with progress gauge and run-all action; `t` keybinding emits `ScreenAction::PushTeamWizard` with milestone slice preselect (Issues #33, #664) |
| `src/tui/screens/prompt_input.rs` | `PromptInputScreen`: free-text prompt entry; `Enter` submits, `Ctrl+J`/`Shift+Enter`/`Alt+Enter` inserts newline, `Ctrl+V` pastes from clipboard (image or text), `Esc` cancels; Up/Down arrows navigate prompt history; image attachment list with `[a]`/`[d]`; the editor is the canonical multi-line `Input` (`widgets::input`) with the shared highlight engine (Issues #101, #232, #263, #969) |
| `src/tui/screens/queue_confirmation.rs` | `QueueConfirmationScreen`: confirmation overlay before bulk-queuing selected issues from the issue browser |
| `src/tui/screens/wizard_fields.rs` | Shared `tui-textarea` helpers: `TextAreaField` wraps `tui_textarea::TextArea` with single-line enforcement and `insert_sanitized()` paste path; `WizardFields` manages a fixed-size array of `TextAreaField`; strips Bidi overrides (U+202A–E, U+2066–9), Unicode line/paragraph separators (U+2028, U+2029), and BOM (U+FEFF) — CVE-2021-42574 "Trojan Source" hardening (Issue #447) |
| `src/tui/screens/wizard_fields_tests.rs` | Inline unit tests for `wizard_fields` — split into sibling file to stay under the 400-LOC cap (Issue #447) |
| `src/tui/screens/wrap.rs` | Soft-wrap utilities: `soft_wrap_lines()` splits a multi-line string into display lines that fit within a given column width using `unicode-width` for correct grapheme measurement (Issue #263) |
| `src/tui/screens/home/mod.rs` | `HomeScreen`: idle dashboard with 3-column layout (Quick Actions 30% / Suggestions 35% / Recent Activity 35%); `SuggestionKind` enum (`ReadyIssues`, `MilestoneProgress`, `IdleSessions`, `FailedIssues`); `Suggestion` struct with `build_suggestions()` factory; `HomeSection` enum for Tab-based focus toggle; `draw_suggestions()` renderer; `@username` display in project info bar; `set_mascot()` now takes a `MascotStyle` param (Issues #31, #34, #35, #49, #473) |
| `src/tui/screens/interaction/` | Interactive iteration session screen: per-turn prompt/response loop against a running `claude --resume` session (Issue #738) |
| `src/tui/screens/interaction/mod.rs` | `InteractionScreen` state (issue_number, produce_pr, worktree_path, branch, worktree_root, queued_terminator, terminated, view fields); `for_managed` ctor; `set_view(InteractionView)` per-frame injection from app; screen owns no transcript (#950); `KeymapProvider` impl in `keymap.rs` (Issue #738, #741, #950) |
| `src/tui/screens/interaction/keymap.rs` | Pure `classify(state, produce_pr, key, mods) -> InteractionIntent` function + `pushup_prompt(n)` builder; all key routing isolated here for testability; `KeymapProvider` impl (moved from `mod.rs` in #741) (Issue #738, #741) |
| `src/tui/screens/interaction/keymap_tests.rs` | Unit tests for `classify()` covering all `InteractionIntent` variants × state combinations (Issue #738) |
| `src/tui/screens/interaction/lifecycle.rs` | Terminator UI flow: `WorktreeTeardownPort` + `Clock` seams; `on_terminator_signaled`, `drain_queued_terminator`, `fire_terminator`, `poll_auto_nav`; `#[cfg(test)] MockTeardown` + `FakeClock` (Issue #741) |
| `src/tui/screens/interaction/terminator_tests.rs` | Unit tests for the terminator UI lifecycle: idle-success, streaming-deferred, teardown-failure, userquit-before-terminator paths (Issue #741) |
| `src/tui/screens/interaction/turn.rs` | Turn lifecycle: `begin_turn`, `handle_end_chat_key` (#1293), `apply_turn_event`; deferred `drain_queued_terminator` call on `TurnFinished` (Issue #738, #741) |
| `src/tui/screens/interaction/input.rs` | Render helpers: locked input pane while turn is running, greyed Ctrl+P keybar, quit-confirm modal overlay, terminated banner (Issue #738) |
| `src/tui/screens/interaction/input_tests.rs` | Tests for the composer on the canonical `Input`: type, streaming lock, paste guards, highlight render (Issue #970) |
| `src/tui/screens/interaction/history.rs` | Transcript history rendering helpers (Issue #738) |
| `src/tui/screens/issue_browser/` | Issue browser screen: navigable issue list with multi-select, label/milestone filters, and preview pane |
| `src/tui/screens/issue_browser/mod.rs` | `IssueBrowserScreen`: multi-select list with label/milestone filters; `set_issues()` delivers async data; `reapply_filters()` honours active filters when new data arrives; `t` keybinding emits `ScreenAction::PushTeamWizard` with issue preselect (Issues #32, #46, #117, #664) |
| `src/tui/screens/issue_wizard/` | Issue creation wizard screen: multi-step TUI wizard for authoring GitHub issues (Issues #447, #450) |
| `src/tui/screens/issue_wizard/mod.rs` | `IssueWizardScreen`: `WizardFields`-backed wizard; `sync_fields_into_payload()`, `rebuild_fields_for_step()`, `field_text()`, `refresh_field_blocks()`; improve state fields (`improve_loading`, `improve_candidate`, `improve_error`, `improve_enqueued`, `diff_scroll`) and lifecycle methods (`begin_improve`, `apply_improve_result`, `accept_improve`, `discard_improve`); `AiReview` step key handler (`i`/`a`/`d`/`r`/`Esc`/`j`/`k`) (Issues #447, #450) |
| `src/tui/screens/issue_wizard/types.rs` | `IssueWizardStep` state machine and form payload types |
| `src/tui/screens/issue_wizard/ai_improve.rs` | Improve prompt builder (`build_improve_prompt`) and JSON parser (`parse_improve_response`); pure logic, no I/O; 13 unit tests (Issue #450) |
| `src/tui/screens/issue_wizard/ai_review.rs` | AI-assisted review step: calls LLM to review draft issue fields; refactored to use shared `format_payload_for_prompt` |
| `src/tui/screens/issue_wizard/draw.rs` | ratatui rendering; renders `TextArea` widget directly; blocks set via `refresh_field_blocks()` on mutable draw entry point (Issue #447) |
| `src/tui/screens/issue_wizard/draw_ai_review.rs` | Renders `AiReview` step and its improve sub-states: loading spinner, error view, before/after diff, and default review display (Issue #450) |
| `src/tui/screens/issue_wizard/draw_diff.rs` | 8-field red/green before-after diff renderer; 3 unit tests (Issue #450) |
| `src/tui/screens/issue_wizard/prompt_common.rs` | Shared `format_payload_for_prompt` helper used by both review and improve flows; 3 unit tests (Issue #450) |
| `src/tui/screens/landing/` | Landing screen components |
| `src/tui/screens/landing/mod.rs` | `LandingScreen` struct with `Screen` trait impl; `set_mascot()` takes `MascotStyle` param (Issue #473) |
| `src/tui/screens/landing/types.rs` | Landing screen type definitions |
| `src/tui/screens/landing/draw.rs` | ratatui rendering for landing screen; selects sprite (32×16) vs ascii (11×6) canvas based on `MascotStyle` (Issue #473) |
| `src/tui/screens/landing/draw/header.rs` | Landing header: big 6-row logo, or one-line `MAESTRO vX.Y.Z` compact header at 80+ cols and 20..25 landing rows so the Small Release Console fits (Issue #1226) |
| `src/tui/screens/landing/draw/header_tests.rs` | Unit tests for the landing header tiers (Issue #1226) |
| `src/tui/snapshot_tests/landing_full_app.rs` | Full-app `ui::draw` Landing tests: activity log is 3 rows (border + 1 line) below 40 terminal rows, unchanged from 40 rows (Issue #1226) |
| `src/tui/screens/team_wizard/` | Team Wizard TUI screen: Compose / Launch / Manage flows for orchestration teams (Issue #664) |
| `src/tui/screens/team_wizard/mod.rs` | `TeamWizardScreen`: step-machine orchestrator for all three flows; owns `ComposePayload`, `LaunchPayload`, `ManageState`, `PreflightCache`; entry via `new()` or `with_entry(mode, preselect)`; async-data setters `apply_resolved_teams()`, `apply_health_check()`, `apply_issue_metas()` are integration points for future dispatcher wiring (Issue #664) |
| `src/tui/screens/team_wizard/types.rs` | `ComposeStep`, `LaunchStep`, `ManageStep` enums; `ComposePayload`, `LaunchPayload`, `ManageState`, `PreflightCache`, `AgentHealth`, `TeamLaunchInput`, `TeamWizardMode`, `ComposeSource` types (Issue #664) |
| `src/tui/screens/team_wizard/draw.rs` | ratatui rendering dispatcher; all external strings (issue/milestone titles, team names, agent IDs, failure_reason, last_error) wrapped with `sanitize_for_terminal` to prevent ANSI-escape injection (Issue #664) |
| `src/tui/screens/team_wizard/compose.rs` | Compose flow step handlers (Source → Primitive → Roles → Overrides → Save); save name validator enforces `^[A-Za-z0-9_-]{1,64}$`, rejects Windows-reserved stems (CON, PRN, AUX, NUL, COM1–9, LPT1–9) and leading `-`/`_`; optimistic Success transition — `Saving` interim state is a follow-up once dispatcher wiring lands (Issue #664) |
| `src/tui/screens/team_wizard/launch.rs` | Launch flow step handlers (TeamPicker → InputPicker → PlanPreview → Confirm) (Issue #664) |
| `src/tui/screens/team_wizard/manage.rs` | Manage flow: list user-tier presets, Edit (jumps to Compose with `Extends`), Delete with confirmation; optimistic Delete transition — `Deleting` interim state is a follow-up (Issue #664) |
| `src/tui/screens/team_wizard/clipboard.rs` | `Ctrl+V` paste handler on IssuePicker: reads system clipboard and delegates to `parse_pasted_issue_token`; accepts bare numbers, `#NNN`, and GitHub issue URLs (Issue #875) |
| `src/tui/screens/team_wizard/issue_paste.rs` | `parse_pasted_issue_token`: pure parser (no I/O); unit-testable without a system clipboard; extracted from clipboard.rs (Issue #875) |
| `src/tui/screens/team_wizard/launch_plan.rs` | Plan-preview helpers extracted from `launch.rs` to keep that file under the 400-LOC cap (Issue #877) |
| `src/tui/screens/team_wizard/test_helpers.rs` | Test fakes: `TeamWizardBuilder`, `make_compose_screen()`, `make_launch_screen()`, `make_manage_screen()` helpers for unit tests (Issue #664) |
| `src/tui/screens/team_wizard/tests.rs` | Inline unit tests for wizard state machines and key-event routing (Issue #664) |
| `src/tui/snapshot_tests/team_wizard.rs` | ~34 snapshot tests across all three flows × three sizes (60×20, 80×24, 120×40) for heads; terminal states (Success, Error, Confirm) at 80×24; includes new `launch_issue_picker_autocomplete_80x24` baseline (Issues #664, #876) |
| `src/tui/screens/milestone_wizard/` | Milestone creation wizard screen: multi-step TUI wizard for authoring GitHub milestones (Issue #447) |
| `src/tui/screens/milestone_wizard/mod.rs` | `MilestoneWizardScreen`: three persistent `TextAreaField`s (`goal_field`, `non_goals_field`, `doc_buffer_field`); analogous migration to `IssueWizardScreen` (Issue #447) |
| `src/tui/screens/milestone_wizard/types.rs` | `MilestoneWizardStep` state machine and form payload types |
| `src/tui/screens/milestone_wizard/ai_planning.rs` | AI-assisted planning step: calls LLM to generate milestone dependency graph |
| `src/tui/screens/milestone_wizard/draw.rs` | ratatui rendering; doc-refs step splits committed list / in-progress buffer / help hint (Issue #447) |
| `src/tui/screens/project_stats/` | Project statistics screen components |
| `src/tui/screens/project_stats/mod.rs` | `ProjectStatsScreen` struct with `Screen` trait impl |
| `src/tui/screens/project_stats/types.rs` | Project stats type definitions |
| `src/tui/screens/project_stats/draw.rs` | ratatui rendering for project statistics display |
| `src/tui/screens/settings/mod.rs` | `SettingsScreen`: tabbed interactive settings UI; `Flags` tab shows all feature flags with name, state, source (`Default`/`Config`/`Cli`), and description; footer built from focused widget's `edit_hint()` so edit keys (`Space`/`Enter`/`←→`) are always advertised; `KeymapProvider::keybindings()` gains a third `"Edit"` group for the `?` help overlay; `save_config` returns `Err` when `config_path` is `None`; Ctrl+S failures surfaced as a 5-second title-bar flash via `save_error_flash: Option<(String, Instant)>` (`accent_error`, message sanitized + truncated to 80 chars) (Issues #124, #146, #432, #437) |
| `src/icon_mode.rs` | Shared icon mode detection: `AtomicBool` global, `init_from_config()`, `use_nerd_font()`; reads `tui.ascii_icons` config and `MAESTRO_ASCII_ICONS` env var (Issue #307) |
| `src/icons.rs` | Shared icon registry: `IconId` enum (38 variants + `NeedsReview`), `IconPair` struct, `icon_pair()` const jump table, `get(IconId)`, `get_for_mode(id, nerd_font)`; `CheckboxOn` = U+F14A (nf-fa-check_square), `CheckboxOff` = U+F0C8 (nf-fa-square) — FA-core glyphs replacing legacy nf-oct codepoints (Issues #308, #433) |
| `src/tui/icons.rs` | Thin re-export shim: re-exports all public items from `src/icon_mode.rs` and `src/icons.rs` so existing `tui::icons::` import paths remain valid (Issues #307, #308) |
| `src/tui/screens/adapt/` | Adapt wizard screen: multi-step TUI wizard for onboarding a project into maestro (Issues #88, #371) |
| `src/tui/screens/adapt/mod.rs` | `AdaptScreen` struct implementing the `Screen` trait; wizard entry point and step coordination; `complete_scaffold()`, `set_scaffold_result()` methods (Issue #371) |
| `src/tui/screens/adapt/types.rs` | `AdaptStep` (+ `Scaffolding` variant), `AdaptWizardConfig`, `AdaptResults` (+ `scaffold` field), `AdaptError` type definitions (Issue #371) |
| `src/tui/screens/adapt/draw.rs` | ratatui rendering functions for adapt wizard steps and layout; scaffold phase rendering (Issue #371) |
| `src/tui/screens/pr_review/` | PR review screen: multi-step TUI screen for reviewing and submitting pull request feedback |
| `src/tui/screens/pr_review/mod.rs` | `PrReviewScreen` struct implementing the `Screen` trait |
| `src/tui/screens/pr_review/types.rs` | `PrReviewStep` state machine, `ReviewForm` and related type definitions |
| `src/tui/screens/pr_review/draw.rs` | ratatui rendering logic with markdown integration |
| `src/tui/screen_dispatch.rs` | `ScreenDispatch`: routes key events and render calls to the active screen; constructor accepts `FeatureFlags` to supply the settings screen; always injects prompt history when constructing `PromptInputScreen`; `ScreenAction::Push` delegates to `navigate_to()`, `ScreenAction::Pop` delegates to `navigate_back()`; `Scaffolding` case wired in `StartAdaptPipeline` dispatch; reads `app.config_path` directly for settings save (removed relative-path probe); `tracing::warn!` when `config_path` is absent; `CiErrorReview` dispatch arm added; `PushTeamWizard` arm constructs `TeamWizardScreen::with_entry()`; Push/Pop arms for `TuiMode::TeamWizard`; `ScreenAction::LaunchTeam` arm rewritten to push `TuiCommand::RunTeam`; `open_interaction_session` (create + re-entry skip-dialog, logs `[INTERACTION] resumed #N`); interaction `LaunchSession` branch; `SendInteractionTurn` → `TuiCommand`; `QuitInteraction` handler (terminate + keep worktree) (Issues #146, #232, #342, #371, #437, #664, #695, #881, #738) |
| `src/tui/spinner.rs` | Braille spinner helpers: `spinner_frame()`, `format_thinking_elapsed()`, full spinner activity string builder |
| `src/settings/` | Settings persistence layer: reads/writes `.claude/settings.json`; exposes `SettingsStore` trait, `FsSettingsStore` impl, `CavemanModeState` enum (Issue #490) |
| `src/settings/claude_settings.rs` | `CavemanModeState` (ExplicitTrue/ExplicitFalse/Default/Error); `SettingsStore` trait; `FsSettingsStore` atomic writer; `toggle_caveman_mode()` (Issue #490) |
| `src/tui/screens/settings/caveman_row.rs` | Render helper for the caveman-mode row in SettingsScreen; four visual states driven by `CavemanModeState` (Issue #490) |
| `src/tui/snapshot_tests/caveman_row.rs` | 5 insta snapshot tests for caveman row rendering (Issue #490) |
| `src/tui/snapshot_tests/copy_keybinding_hint.rs` | Insta snapshot tests for hint bar: `copy_keybinding_hint_enabled` and `copy_keybinding_hint_disabled` (Issue #482) |
| `src/tui/snapshot_tests/agent_graph.rs` | 16 insta snapshot tests for agent graph: `agent_graph_renders_at_80x24/100x30/120x40` (Issue #526); `agent_graph_renders_single_agent_with_files_as_graph` + `agent_graph_falls_back_when_single_agent_has_no_files` (Issue #543 narrowed the fallback to only the no-edges case); plus 6 animation/spinner tests (Issue #529); `file_labels_grow_outward` and `file_label_truncates_with_ellipsis` added via `four_cardinal_files_session` helper (Issue #568); `agent_sprite_contiguous_at_80x24`, `agent_sprite_contiguous_at_120x40`, `agent_sprite_contiguous_at_200x60` added for viewport-derived sprite sizing (Issue #576) |
| `src/tui/snapshot_tests/agent_graph_dispatcher.rs` | 3 render-dispatcher tests for the agent graph behind `views.agent_graph_enabled`: `agent_graph_dispatcher_toggle_on_renders_graph` (insta snapshot), `agent_graph_dispatcher_toggle_off_renders_panels` (insta snapshot), `agent_graph_dispatcher_no_config_falls_back_to_panels` (assertion-only) (Issue #527) |
| `src/tui/snapshot_tests/agent_personalities.rs` | 11 snapshot tests covering per-role sprite/abbrev rendering for all 5 roles plus fallback and color paths; validates `personalities::role_color()` and `role_abbrev()` via rendered canvas output (Issue #539) |
| `src/tui/snapshot_tests/activity_log_dispatch.rs` | 13 snapshot tests for activity-log subagent-dispatch rendering; original 2 from #542 (`activity_log_dispatch_renders_dispatching_label`, `activity_log_plain_tool_unchanged`) extended by 11 in #543: per-role chip tests (Orchestrator/Reviewer/Docs × nerd-font/ASCII = 6), defensive guards (unknown subagent, plain tool, empty name, Agent tool without subagent_name = 4), and multi-dispatch composition (1) (Issues #542, #543) |
| `src/tui/snapshot_tests/schema_tab_modals.rs` | 2 insta snapshot tests for schema-tab Add/Remove modals at 80×24: `add_entry_modal_renders_80x24` and `remove_confirm_modal_renders_80x24`; verifies both modals use the themed double-bordered block (Issue #808) |
| `src/tui/snapshot_tests/` | TUI snapshot test suite; 169+ tests across 20 views using `insta`; run with `cargo test tui::snapshot_tests`; update with `INSTA_UPDATE=always cargo test` or `cargo insta review` (Issues #16, #490, #526, #527, #539, #542, #543, #560, #568, #714, #715, #785, #808) |
| `src/tui/snapshot_tests/settings_project_parity.rs` | 8 parity snapshot tests for the Project settings tab: flag-off path renders via hand-coded renderer, flag-on path renders via `from_schema(&PROJECT_TABLE, config)` + `sync_to_config`; both paths snapshot-locked at 80×24 to detect renderer divergence (Issue #715) |
| `src/tui/snapshot_tests/settings_budget_parity.rs` | 8 parity tests for Budget tab after schema-renderer migration; verifies float display correctness (`per_session_usd` = 5.5, `total_usd` = 12.5) at 80×24 and 120×40; 2 snapshot baselines + 6 assertion-only tests (Issue #785) |
| `src/tui/snapshot_tests/overview.rs` | 6 snapshot tests for `PanelView`: empty, single running, multiple, selected, context overflow, forked |
| `src/tui/snapshot_tests/detail.rs` | 6 snapshot tests for `DetailView`: basic, progress, activity log, no files touched, files + retries, markdown content |
| `src/tui/snapshot_tests/fullscreen.rs` | 4 snapshot tests for `FullscreenView`: markdown last message, plain text, empty placeholder, auto-scroll to bottom |
| `src/tui/snapshot_tests/dashboard.rs` | 4 snapshot tests for `HomeScreen`: baseline, with warnings, with suggestions, selected action |
| `src/tui/snapshot_tests/issue_browser.rs` | 7 snapshot tests for `IssueBrowserScreen`: with issues, empty, loading, multi-select, filter active, prompt overlay empty, prompt overlay with text |
| `src/tui/snapshot_tests/milestone.rs` | 4 snapshot tests for `MilestoneScreen`: with milestones, empty, loading, issues in detail pane |
| `src/tui/snapshot_tests/cost_dashboard.rs` | 5 snapshot tests for `CostDashboard`: no budget, under threshold, over 90%, empty sessions, sorted by cost |
| `src/tui/snapshot_tests/turboquant_dashboard.rs` | 3 snapshot tests for `TurboQuantDashboard`: projections-only, mixed actual+projections, empty sessions (Issue #346) |
| `src/tui/snapshot_tests/interaction_terminator.rs` | 4 snapshot tests for the terminator UI flow: idle-success, streaming-deferred, teardown-failure, userquit-before-terminator (Issue #741) |
| `src/tui/snapshot_tests/snapshots/` | Committed `.snap` files — insta ground-truth for TUI rendering regressions; includes 4 agent_graph baselines (`80x24`, `100x30`, `120x40`, original `single_agent_card`) added in Issue #526; the `single_agent_card` snap was retired in Issue #543 in favor of `single_agent_with_files_as_graph` + `falls_back_when_single_agent_has_no_files` (the fallback was narrowed to no-edges only); 2 agent_graph_dispatcher baselines (`toggle_on_renders_graph`, `toggle_off_renders_panels`) added in Issue #527; 11 agent_personalities snapshots added in Issue #539; several existing agent_graph snaps re-baselined in #539 (nodes now render as sprites/abbrevs); 12 activity_log_dispatch snapshots added in Issue #543 (chip renders per role × mode, guard cases, multi-dispatch composition); 2 completion_overlay snapshots added in Issue #560, renamed to `run_summary_success_80x24` and `run_summary_failed_gates_80x24` in Issue #1496, plus `run_summary_snapshot_80x24` (`session_summary_tests.rs`); 2 Budget tab parity baselines added in Issue #785 (`budget_tab_renders_80x24`, `budget_tab_renders_120x40`) |
| `src/integration_tests/` | End-to-end integration test suite; MockGitHubClient and MockWorktreeManager; no external process dependencies (Issue #15) |
| `src/integration_tests/mod.rs` | Module declarations and shared helpers: `make_pool()`, `make_pool_with_worktree()`, `make_session()`, `make_session_with_issue()`, `make_gh_issue()`; `mod canonical_command_specs` registered in Issue #702; `mod templates_runtime` registered in Issue #707; `mod interaction_send_turn` registered in Issue #737; `mod interaction_turn_live` registered in Issue #738; `mod interaction_terminator` registered in Issue #739; `mod adopt_pipeline` registered in Issue #1053 |
| `src/integration_tests/adopt_pipeline.rs` | 2 integration tests for the adopt pipeline (#1053): first provider request carries `resume_session_id` + original cwd (ScriptedProvider request capture, in-process per charter); adopted session persists to `maestro-state.json` with `agent_session_id` + `adopted_cwd` via a StateStore round-trip |
| `src/integration_tests/interaction_send_turn.rs` | 9 integration tests for `InteractionSession::send_turn`; `FakeSpawner` test double; covers happy-path streaming, session_id capture, cancellation, empty-chunk skip, degraded-mode fallback, and error propagation (Issue #737) |
| `src/integration_tests/interaction_turn_live.rs` | End-to-end integration tests for the live turn execution path: screen dispatch → command pump → `send_turn` → `TurnEvent` stream → `data_handler` screen update (Issue #738) |
| `src/integration_tests/interaction_terminator.rs` | Integration tests for the `signal_terminator` / `fire_terminator` state machine and the `PrLinkedToIssue` emit path wired through `poll_last_pr_created_marker` (Issue #739) |
| `src/integration_tests/doctor_run_health_check.rs` | Smoke tests for `run_health_check` library function (Issue #663) |
| `src/integration_tests/orchestration_dispatch.rs` | End-to-end L1 dispatch tests with `FakeProvider`; exercises `dispatch_subagent()` path (Issue #663) |
| `src/integration_tests/orchestration_dispatch_routing.rs` | Integration tests for per-role L1 provider routing: verifies `RoleBinding.agent` → `fallback_agent` → factory-default resolution in dispatch (Issue #897) |
| `src/integration_tests/session_lifecycle.rs` | 11 tests covering enqueue, promote, and complete session lifecycle via `handle_event()` |
| `src/integration_tests/stream_parsing.rs` | 22 tests covering stream event parsing and parser round-trips |
| `src/integration_tests/completion_pipeline.rs` | 9 tests covering label transitions and PR creation |
| `src/integration_tests/concurrent_sessions.rs` | 6 tests covering `max_concurrent` enforcement |
| `src/integration_tests/gate_failure_retention.rs` | 8 tests covering gate-failure worktree retention; 3 new pipeline tests added in #560 verify `worktree_path` is persisted on the session at `FailedGates` transition; uses real `git worktree` commands so the #558 regression (force-remove on gate failure) is guarded end-to-end (Issues #558, #560) |
| `src/integration_tests/worktree_lifecycle.rs` | 8 tests covering worktree create/cleanup and health monitoring |
| `src/integration_tests/upgrade.rs` | End-to-end upgrade flow tests: version check, banner state transitions, installer backup/swap, `RestartCommand` construction (Issue #118) |
| `src/integration_tests/canonical_command_specs.rs` | 15-invariant test suite for canonical command specs; verifies structural integrity of all four `.maestro/templates/commands/` files (front-matter, placeholder coverage, include directives, section headings); 4 insta snapshots via `tokenize()` (Issue #702) |
| `src/integration_tests/snapshots/` | Insta snapshot files for `canonical_command_specs` tests: `snapshot_tokenize_implement`, `snapshot_tokenize_plan_feature`, `snapshot_tokenize_pushup`, `snapshot_tokenize_simplify` (Issue #702) |
| `src/turboquant/` | Vector quantization for context compression (Issues #242-253, #343-345, #347) |
| `src/turboquant/types.rs` | `QuantStrategy` enum; `TurboQuantConfig` with three v0.14.0 budget fields (`fork_handoff_budget`, `system_prompt_budget`, `knowledge_budget`); `QuantResult`; `CompressionMetrics` |
| `src/turboquant/polar.rs` | PolarQuant — recursive polar decomposition; preserves cosine distance |
| `src/turboquant/qjl.rs` | QJL — seeded 1-bit Johnson-Lindenstrauss residual projection |
| `src/turboquant/pipeline.rs` | Two-stage quantization pipeline (PolarQuant + QJL); strategy-aware wrappers |
| `src/turboquant/adapter.rs` | `TurboQuantAdapter`: text-to-embedding bridge; `TextRanker` trait + impl; `compress_handoff()` → `CompressedHandoff` (Issue #343); `compact_system_prompt()` (Issue #344); `compact_session_history()` → `StateCompactionReport` (Issue #345); shared `Arc<TurboQuantAdapter>` on `App`; `project_savings()`, `session_savings()`, `implied_rate_per_token()` and public types `SavingsProjection`, `SavingsKind`, `SessionSavings` (Issue #346) |
| `src/turboquant/budget.rs` | `TokenBudget` helper: greedy ranked-segment selection under a token limit; `BudgetSelection` struct; used by fork-handoff, system-prompt, and knowledge compression (Issues #343-345, #347) |
| `src/work/` | Work queue and dependency scheduling (Phase 2) |
| `src/work/assigner.rs` | Priority-ordered work assignment; `mark_pending()` and `mark_pending_undo_cascade()` for continuous mode retry/skip (Issue #85) |
| `src/work/conflicts.rs` | Conflict detection for concurrent work items |
| `src/work/dependencies.rs` | Dependency graph, topological sort |
| `src/work/executor.rs` | `QueueExecutor` state machine: `ExecutorPhase` (Idle, Running, AwaitingDecision, Finished); `ExecutorItem`; `QueueItemState`; `FailureAction` (Retry, Skip, Abort); `advance()`, `mark_success()`, `mark_failure()`, `apply_decision()`, `set_session_id()` |
| `src/work/worktree_teardown.rs` | `wipe_worktree(issue_number, path, branch, worktree_root)` — sanity-gated destructive teardown; `TeardownError` enum (`OutOfRoot`, `Io`, `GitCommandFailed`, `PathStillExists`, `UnsafeRoot`); idempotent; `--` argument terminator on all git calls (Issue #740) |
| `tests/worktree_teardown.rs` | 9 real-git + tempdir integration tests for `wipe_worktree`: happy path, idempotency (already removed), `UnsafeRoot` for `/` and `$HOME`, `OutOfRoot` for path outside root, symlink-escape rejection, leading-dash argument injection block (Issue #740) |
| `tests/legacy_skills_removed.rs` | 4 regression-guard tests asserting `.claude/skills/simplify/` is absent; prevents re-introduction of the deprecated simplify skill (Issue #760) |
| `tests/settings_caveman.rs` | Integration tests for `FsSettingsStore`: real-tempfile read/write/toggle round-trips, missing-key defaults, malformed JSON handling (Issue #490) |
| `template/` | Reproducible project template |
| `CHANGELOG.md` | Release history |
| `ROADMAP.md` | Project milestones and implementation order |
| `directory-tree.md` | This file |
| `Cargo.toml` | Package manifest; `[features]` contains `experimental-sanitizer = []` only — `spike = []` and the `[[example]] agent_personalities_spike` entry were both removed in #539; `experimental-sanitizer` feature retained (Issues #526, #539) |
| `maestro.toml` | Runtime configuration; `[turboquant]` section gains `fork_handoff_budget`, `system_prompt_budget`, and `knowledge_budget` fields (token limits for v0.14.0 compression features) |
| `maestro-state.json` | Persisted session state |
