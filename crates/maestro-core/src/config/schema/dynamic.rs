//! Entry-field schemas for dynamic-cardinality tables.
//!
//! Spec: `docs/superpowers/specs/2026-05-19-dynamic-config-editing.md` §6.3, §7.
//!
//! v0.29.0 scope ships scalar/list fields for `[agents.<id>]`, `[modes.<id>]`,
//! and `[[sessions.completion_gates.commands]]`. Nested `Map` fields (`env`,
//! `config_overrides`, `cli_flags`) are deferred to v0.30.0 per §7.
//! `[teams.<id>]` ships in #803 (minimal-form bindings) plus #872 (rich-form
//! `role_overrides` schema slot — see `ROLE_OVERRIDE_FIELDS` below).
//!
//! `AgentKind` and the permission-mode enum live on the strongly-typed
//! `AgentConfig` (see `src/config/agents.rs`); the constant slices below
//! mirror those variants so the TUI dropdowns stay in sync. A drift test in
//! `schema_tests.rs` locks these against the Rust enum.

use super::{DefaultValue, FieldKind, FieldSchema, Presentation};

/// Allowed `agents.<id>.kind` values. Mirrors `AgentKind` variants.
pub(crate) const AGENT_KINDS: &[&str] =
    &["claude", "codex", "qwen", "opencode", "ollama", "minimax"];

/// Subset of [`AGENT_KINDS`] that runs as a local subprocess (CLI mode).
/// Mirrors `AgentKind::is_subprocess` so the TUI can hide HTTP-only
/// fields (base_url, api_key_env, request_timeout_secs) when kind is
/// one of these.
pub(crate) const SUBPROCESS_KINDS: &[&str] = &["claude", "codex", "qwen", "opencode"];

/// Subset of [`AGENT_KINDS`] that talks over HTTP. Mirrors
/// `AgentKind::is_http`. CLI-only fields (command, permission_mode,
/// allowed_tools, sandbox, extra_args) hide when kind is one of these.
pub(crate) const HTTP_KINDS: &[&str] = &["ollama", "minimax"];

/// Decide whether an `[agents.<id>]` field row should render for a given
/// kind value. Subprocess fields (command, permission_mode, sandbox,
/// allowed_tools, extra_args) hide when kind is an HTTP variant and
/// vice-versa. Unknown keys or unknown kinds default to visible —
/// hiding silently is worse than showing an extra row.
pub fn agent_field_visible_for_kind(field_key: &str, kind_value: &str) -> bool {
    let is_subprocess = SUBPROCESS_KINDS.contains(&kind_value);
    let is_http = HTTP_KINDS.contains(&kind_value);
    if !is_subprocess && !is_http {
        return true;
    }
    match field_key {
        "command" | "permission_mode" | "sandbox" | "allowed_tools" | "extra_args" => is_subprocess,
        "base_url" | "api_key_env" | "request_timeout_secs" => is_http,
        "num_ctx" => kind_value == "ollama",
        "transport" => kind_value == "claude",
        _ => true,
    }
}

/// Allowed `agents.<id>.transport` values (#750, claude-only).
pub(crate) const CLAUDE_TRANSPORTS: &[&str] = &["headless", "interactive"];

/// Allowed `agents.<id>.permission_mode` values. Mirrors
/// `core::PERMISSION_MODES` so the two tabs surface identical choices.
pub(crate) const PERMISSION_MODES: &[&str] = &[
    "default",
    "acceptEdits",
    "bypassPermissions",
    "dontAsk",
    "plan",
    "auto",
];

/// Entry fields for `[agents.<id>]`. 13 scalar/list fields per spec §6.3
/// (11 from v0.29.0 + `num_ctx` for Ollama, #844 + `transport` for Claude, #750).
/// `env`, `config_overrides`, `cli_flags` deferred to v0.30.0 (§7).
pub const AGENTS_ENTRY_FIELDS: &[FieldSchema] = &[
    FieldSchema {
        key: "kind",
        label: "Kind",
        help: "Agent provider kind",
        default: DefaultValue::Str("claude"),
        kind: FieldKind::Enum(AGENT_KINDS),
        validator: None,
        presentation: None,
    },
    FieldSchema {
        key: "enabled",
        label: "Enabled",
        help: "Whether this agent is active",
        default: DefaultValue::Bool(true),
        kind: FieldKind::Bool,
        validator: None,
        presentation: None,
    },
    FieldSchema {
        key: "command",
        label: "Command",
        help: "Subprocess command for claude/codex/qwen/opencode agents",
        default: DefaultValue::Str(""),
        kind: FieldKind::OptionalString,
        validator: None,
        presentation: None,
    },
    FieldSchema {
        key: "base_url",
        label: "Base URL",
        help: "HTTP endpoint for ollama/minimax agents",
        default: DefaultValue::Str(""),
        kind: FieldKind::OptionalString,
        validator: None,
        presentation: None,
    },
    FieldSchema {
        key: "model",
        label: "Model",
        help: "Model identifier override",
        default: DefaultValue::Str(""),
        kind: FieldKind::OptionalString,
        validator: None,
        presentation: None,
    },
    FieldSchema {
        key: "num_ctx",
        label: "Context Window (num_ctx)",
        help: "Ollama context window in tokens (#844). Hidden for non-Ollama kinds. 0 = unset (use Ollama default).",
        default: DefaultValue::Int(0),
        kind: FieldKind::Int {
            min: 0,
            max: 1_000_000,
            step: 1024,
        },
        validator: None,
        presentation: None,
    },
    FieldSchema {
        key: "extra_args",
        label: "Extra Args",
        help: "Additional CLI args appended to the subprocess command",
        default: DefaultValue::StrList(&[]),
        kind: FieldKind::StringList,
        validator: None,
        presentation: None,
    },
    FieldSchema {
        key: "permission_mode",
        label: "Permission Mode",
        help: "Per-agent permission-flow override",
        default: DefaultValue::Str("default"),
        kind: FieldKind::Enum(PERMISSION_MODES),
        validator: None,
        presentation: None,
    },
    FieldSchema {
        key: "allowed_tools",
        label: "Allowed Tools",
        help: "Allowed-tools whitelist — empty means all tools",
        default: DefaultValue::StrList(&[]),
        kind: FieldKind::StringList,
        validator: None,
        presentation: None,
    },
    FieldSchema {
        key: "transport",
        label: "Transport",
        help: "Claude-only (#750): headless = one-shot --print; interactive = PTY REPL (keeps Pro/Max subscription billing after 2026-06-15)",
        default: DefaultValue::Str("headless"),
        kind: FieldKind::Enum(CLAUDE_TRANSPORTS),
        validator: None,
        presentation: None,
    },
    FieldSchema {
        key: "sandbox",
        label: "Sandbox",
        help: "Sandbox label (provider-specific)",
        default: DefaultValue::Str(""),
        kind: FieldKind::OptionalString,
        validator: None,
        presentation: None,
    },
    FieldSchema {
        key: "request_timeout_secs",
        label: "Request Timeout (sec)",
        help: "Per-request timeout in seconds for HTTP agents",
        default: DefaultValue::Int(120),
        kind: FieldKind::Int {
            min: 0,
            max: 86_400,
            step: 30,
        },
        validator: None,
        presentation: None,
    },
    FieldSchema {
        key: "api_key_env",
        label: "API Key Env Var",
        help: "Environment variable holding the API key",
        default: DefaultValue::Str(""),
        kind: FieldKind::OptionalString,
        validator: None,
        presentation: None,
    },
];

/// Entry fields for `[modes.<id>]`. 3 fields per spec §6.3.
pub(crate) const MODES_ENTRY_FIELDS: &[FieldSchema] = &[
    FieldSchema {
        key: "system_prompt",
        label: "System Prompt",
        help: "System-prompt override for this mode",
        default: DefaultValue::Str(""),
        kind: FieldKind::String,
        validator: None,
        presentation: None,
    },
    FieldSchema {
        key: "allowed_tools",
        label: "Allowed Tools",
        help: "Allowed-tools whitelist — empty means all tools",
        default: DefaultValue::StrList(&[]),
        kind: FieldKind::StringList,
        validator: None,
        presentation: None,
    },
    FieldSchema {
        key: "permission_mode",
        label: "Permission Mode",
        help: "Permission-flow override for this mode",
        default: DefaultValue::Str("default"),
        kind: FieldKind::Enum(PERMISSION_MODES),
        validator: None,
        presentation: None,
    },
];

/// Allowed `teams.<id>.primitive` values. Mirrors `Primitive` variants
/// in `src/orchestration/types.rs` (kebab-case via #[serde(rename_all)]).
/// A drift test in `schema_tests.rs` locks these against the Rust enum.
pub(crate) const TEAM_PRIMITIVES: &[&str] = &["pipeline", "fan-out", "single-pass", "verdict-only"];

/// Entry fields for `[teams.<id>]`. 5 fields per spec §6.3 + #803 + #872.
/// `bindings` is a `StringList` of `"role=agent"` pairs; the sync-time
/// adapter in `schema_tab/teams_bindings.rs` explodes each pair into a
/// top-level scalar key on `[teams.<id>]` so `TeamConfig.bindings`
/// (`#[serde(flatten)]`) round-trips losslessly. `role_overrides` is a
/// `FieldKind::Map { entry_fields: ROLE_OVERRIDE_FIELDS }` slot — the
/// schema locks it; PR-A renders it via the existing TextInput fallback
/// in `entry_state::build_widget` while round-trip is carried by the
/// parallel `Config → toml::Value` projection in `schema_tab/sync.rs`.
/// PR-B (follow-up) will lift that fallback to a true nested editor.
pub const TEAMS_ENTRY_FIELDS: &[FieldSchema] = &[
    FieldSchema {
        key: "extends",
        label: "Extends",
        help: "Parent preset name — empty means root (built-in)",
        default: DefaultValue::Str(""),
        kind: FieldKind::String,
        validator: None,
        presentation: None,
    },
    FieldSchema {
        key: "primitive",
        label: "Primitive",
        help: "Execution shape — pipeline / fan-out / single-pass / verdict-only",
        default: DefaultValue::Str("pipeline"),
        kind: FieldKind::Enum(TEAM_PRIMITIVES),
        validator: None,
        presentation: None,
    },
    FieldSchema {
        key: "min_agents",
        label: "Minimum Agents",
        help: "Agents that must be configured for the team to spawn",
        default: DefaultValue::StrList(&[]),
        kind: FieldKind::OptionalStringList,
        validator: None,
        presentation: None,
    },
    FieldSchema {
        key: "bindings",
        label: "Bindings",
        help: "Role → agent mappings as `role=agent` pairs (e.g. `coder=claude`)",
        default: DefaultValue::StrList(&[]),
        kind: FieldKind::StringList,
        validator: None,
        presentation: None,
    },
    FieldSchema {
        key: "role_overrides",
        label: "Role Overrides",
        help: "Per-role rich-form overrides — agent, mode, model, prompt, fallback",
        default: DefaultValue::Empty,
        kind: FieldKind::Map {
            entry_fields: ROLE_OVERRIDE_FIELDS,
        },
        validator: None,
        presentation: Some(Presentation::Subtabs),
    },
];

/// Entry fields for `[teams.<id>.role_overrides.<role>]`. 5 optional
/// fields mirroring `RoleOverride` in `src/orchestration/team.rs`. All
/// five are `OptionalString`: an empty widget is written back as an
/// absent key, so an unset override stays `None` (#1729).
pub(crate) const ROLE_OVERRIDE_FIELDS: &[FieldSchema] = &[
    FieldSchema {
        key: "agent",
        label: "Agent",
        help: "Agent override for this role — empty means inherit from bindings",
        default: DefaultValue::Str(""),
        kind: FieldKind::OptionalString,
        validator: None,
        presentation: None,
    },
    FieldSchema {
        key: "mode",
        label: "Mode",
        help: "Session-mode override for this role — empty means inherit",
        default: DefaultValue::Str(""),
        kind: FieldKind::OptionalString,
        validator: None,
        presentation: None,
    },
    FieldSchema {
        key: "model_override",
        label: "Model Override",
        help: "Per-role model identifier — empty means use the agent default",
        default: DefaultValue::Str(""),
        kind: FieldKind::OptionalString,
        validator: None,
        presentation: None,
    },
    FieldSchema {
        key: "prompt_addendum",
        label: "Prompt Addendum",
        help: "Extra system-prompt text appended for this role",
        default: DefaultValue::Str(""),
        kind: FieldKind::OptionalString,
        validator: None,
        presentation: None,
    },
    FieldSchema {
        key: "fallback_agent",
        label: "Fallback Agent",
        help: "Agent to retry with when the primary fails — empty disables fallback",
        default: DefaultValue::Str(""),
        kind: FieldKind::OptionalString,
        validator: None,
        presentation: None,
    },
];

/// Entry fields for `[[sessions.completion_gates.commands]]`. 3 fields per
/// spec §6.3. Renderer wires this through a `DynamicRowsWidget` appended at
/// the end of the Sessions tab.
pub(crate) const COMPLETION_GATE_ENTRY_FIELDS: &[FieldSchema] = &[
    FieldSchema {
        key: "name",
        label: "Name",
        help: "Activity-log display name (e.g. `fmt`, `clippy`)",
        default: DefaultValue::Str(""),
        kind: FieldKind::String,
        validator: Some(super::validate_non_empty),
        presentation: None,
    },
    FieldSchema {
        key: "run",
        label: "Run",
        help: "Shell command — exit code 0 means pass",
        default: DefaultValue::Str(""),
        kind: FieldKind::String,
        validator: Some(super::validate_non_empty),
        presentation: None,
    },
    FieldSchema {
        key: "required",
        label: "Required",
        help: "If true, failure blocks PR creation",
        default: DefaultValue::Bool(true),
        kind: FieldKind::Bool,
        validator: None,
        presentation: None,
    },
];
