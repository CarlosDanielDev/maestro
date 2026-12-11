//! L1 — subagent dispatch.
//!
//! Translates a `Task(role)` call from L2 into a provider session, captures
//! stream events, and parses the emitted payload into a typed
//! [`SubagentResult`]. See spec §5 (L1 dispatch flow) and §4 (role contracts).
//!
//! ## Design notes
//!
//! - **Provider lookup:** each dispatched role routes to the provider bound
//!   to its `RoleBinding` via `agent` → `fallback_agent` → factory default
//!   (#897). See [`agent_id_for_binding`] and the lookup at the call site.
//! - **`ManagedSession` is not used.** L1 dispatch is one-shot ("spawn →
//!   drain → return"); `ManagedSession`'s pause/resume/worktree lifecycle is
//!   TUI-coupled and out of scope for L1. This honors spec §5's intent (a
//!   real provider session) without coupling to TUI plumbing.
//! - **Channel choice:** `mpsc::unbounded_channel` matches the existing
//!   `AgentProvider::run` signature. The receiver drains synchronously inside
//!   `drive_provider`, so unbounded does not materially risk memory growth
//!   for a single dispatched call.

#![allow(dead_code)]

use crate::agent_provider::types::{
    AgentProvider, AgentProviderEvent, AgentProviderFactory, AgentRequest,
};
use crate::config::AgentKind;
use crate::config::Config;
use crate::modes::resolve_mode;
use crate::orchestration::contracts::{SubagentError, SubagentResult};
use crate::orchestration::team::{ResolvedTeam, RoleBinding};
use crate::orchestration::types::TeamRole;
use crate::session::types::StreamEvent;
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

/// Hard cap on accumulated assistant text per dispatch — guards against a
/// runaway provider OOMing the L1 caller. Typed `SubagentResult` payloads
/// never approach this; legitimate `Generic` JSON shouldn't either.
const MAX_ASSISTANT_TEXT_BYTES: usize = 1024 * 1024;

/// Carrier for everything `dispatch_subagent` needs that isn't the role or
/// instructions for *this* call. Built once per L2 issue run; reused across
/// every Task() call from that L2 session.
pub struct DispatchContext {
    pub team: ResolvedTeam,
    /// Optional Maestro config — used to resolve `[modes.<name>]` overrides.
    /// `None` is valid: built-in modes (`orchestrator`, `vibe`, `review`)
    /// still resolve.
    // Reason: Arc avoids deep-cloning Config across multiple DispatchContexts
    // sharing one issue run. Config is read-only after load, so no Mutex.
    pub config: Option<Arc<Config>>,
    /// Default model when a `RoleBinding.model_override` is `None`.
    pub default_model: String,
    /// Provider factory. Production code passes the config-derived factory;
    /// tests pass a fake-provider-backed factory through
    /// [`Self::with_provider_factory`].
    pub factory: AgentProviderFactory,
}

impl DispatchContext {
    pub fn new(
        team: ResolvedTeam,
        config: Option<Arc<Config>>,
        default_model: impl Into<String>,
    ) -> Self {
        Self {
            team,
            config,
            default_model: default_model.into(),
            factory: AgentProviderFactory::default(),
        }
    }

    /// Builder hook — used both in production (to inject a config-derived
    /// factory) and in tests (to inject a fake provider via
    /// `AgentProviderFactory::with_default_provider`).
    pub fn with_provider_factory(mut self, factory: AgentProviderFactory) -> Self {
        self.factory = factory;
        self
    }
}

/// Compose the prompt sent to the provider:
/// `mode_system_prompt + prompt_addendum + instructions`.
///
/// Empty sections collapse — no leading/trailing blank lines, no double
/// blank lines between adjacent non-empty sections. Internal whitespace
/// inside each section is preserved verbatim (so embedded code blocks or
/// indented lists survive).
pub fn compose_prompt(
    mode_system_prompt: &str,
    prompt_addendum: Option<&str>,
    instructions: &str,
) -> String {
    let mut sections: Vec<&str> = Vec::with_capacity(3);
    if !mode_system_prompt.is_empty() {
        sections.push(mode_system_prompt);
    }
    if let Some(a) = prompt_addendum
        && !a.is_empty()
    {
        sections.push(a);
    }
    if !instructions.is_empty() {
        sections.push(instructions);
    }
    sections.join("\n\n")
}

/// Validate the provider's raw output against `role.allowed_results()`.
///
/// Algorithm:
/// 1. Parse `raw` as `serde_json::Value`. Failure → `ResultShapeMismatch`
///    (the raw text is not JSON at all — that's a role-contract violation,
///    not a transport problem).
/// 2. Deserialize the `Value` into a typed `SubagentResult`. Success →
///    check the variant's kind against `role.allowed_results()`. If the
///    kind isn't allowed, return `ResultShapeMismatch`.
/// 3. Typed deserialization failure → if `role.allowed_results()` includes
///    `"generic"`, wrap the parsed `Value` as `SubagentResult::Generic`.
///    Otherwise return `ResultShapeMismatch`.
pub fn parse_result(role: TeamRole, raw: &str) -> Result<SubagentResult, SubagentError> {
    let trimmed = raw.trim();
    let allowed = role.allowed_results();
    let allows_generic = allowed.contains(&"generic");
    let expected = format!("one of {allowed:?}");

    let value: serde_json::Value = match serde_json::from_str(trimmed) {
        Ok(v) => v,
        Err(_) => {
            return Err(SubagentError::ResultShapeMismatch {
                role,
                expected,
                got: "non-JSON text".into(),
            });
        }
    };

    match serde_json::from_value::<SubagentResult>(value.clone()) {
        Ok(parsed) => {
            let kind = parsed.kind();
            if allowed.contains(&kind) {
                Ok(parsed)
            } else {
                Err(SubagentError::ResultShapeMismatch {
                    role,
                    expected,
                    got: kind.into(),
                })
            }
        }
        Err(_) if allows_generic => Ok(SubagentResult::Generic { json: value }),
        Err(_) => Err(SubagentError::ResultShapeMismatch {
            role,
            expected,
            got: "unrecognized JSON shape".into(),
        }),
    }
}

/// L1 entrypoint: dispatch one subagent invocation.
pub async fn dispatch_subagent(
    ctx: &DispatchContext,
    role: TeamRole,
    instructions: &str,
) -> Result<SubagentResult, SubagentError> {
    let binding = binding_for(&ctx.team, role)?;
    let agent_id = agent_id_for_binding(binding);
    let (mode_prompt, allowed_tools, permission_mode) =
        resolve_role_mode(binding, ctx.config.as_deref(), role)?;
    let (allowed_tools, permission_mode) = with_agent_permissions(
        ctx.config.as_deref(),
        agent_id,
        allowed_tools,
        permission_mode,
    )?;

    let full_prompt = compose_prompt(
        &mode_prompt,
        binding.prompt_addendum.as_deref(),
        instructions,
    );
    let request = build_request(
        binding,
        &ctx.default_model,
        full_prompt,
        allowed_tools,
        permission_mode,
    );

    let provider = ctx.factory.provider_for_agent_id(agent_id);

    let raw = drive_provider(provider, request).await?;
    parse_result(role, &raw)
}

/// Resolve the agent id for a role's binding, mirroring #881's L2 chain
/// (`Scheduler::agent_for_issue`): primary `agent` → `fallback_agent` →
/// empty string. Returning `""` (rather than a hardcoded default) keeps the
/// last-resort decision inside the factory's `provider_for_agent_id`, so the
/// default provider lives in one place.
fn agent_id_for_binding(binding: &RoleBinding) -> &str {
    if !binding.agent.is_empty() {
        return &binding.agent;
    }
    match binding.fallback_agent.as_deref() {
        Some(fallback) if !fallback.is_empty() => fallback,
        _ => "",
    }
}

fn resolve_role_mode(
    binding: &RoleBinding,
    config: Option<&Config>,
    role: TeamRole,
) -> Result<(String, Vec<String>, Option<String>), SubagentError> {
    let Some(name) = binding.mode.as_deref() else {
        return Ok((String::new(), Vec::new(), None));
    };
    let Some(mode) = resolve_mode(name, config) else {
        return Err(SubagentError::Other(format!(
            "mode `{name}` not found for role {role:?}"
        )));
    };
    Ok((mode.system_prompt, mode.allowed_tools, mode.permission_mode))
}

/// A role whose mode sets no permission takes its agent's, the way a
/// `maestro run` session does (#1411, #1519): the agent's own keys, else
/// `[sessions]`. Without one, a headless stream-json run is refused.
///
/// A mode that sets a real permission mode or any allowed tools keeps
/// exactly what it set. Otherwise the role inherits the agent's mode only
/// if [`inheritable`] lists it for that provider. Any other agent mode is
/// never passed on: Claude's becomes `acceptEdits`; a provider with no
/// verified edit-only mode refuses the dispatch before anything spawns.
fn with_agent_permissions(
    config: Option<&Config>,
    agent_id: &str,
    allowed_tools: Vec<String>,
    permission_mode: Option<String>,
) -> Result<(Vec<String>, Option<String>), SubagentError> {
    // "default" passes no flag, so it does not count as a permission.
    let mode_sets_permission = permission_mode
        .as_deref()
        .is_some_and(|mode| !matches!(mode.trim(), "" | "default"));
    if mode_sets_permission || !allowed_tools.is_empty() {
        return Ok((allowed_tools, permission_mode));
    }
    let id = Some(agent_id).filter(|id| !id.is_empty());
    let Some(agent) = config.and_then(|c| c.resolve_agent(id).ok()) else {
        return Ok((allowed_tools, permission_mode));
    };
    let kind = agent.config.kind;
    let inherited = match agent.config.permission_mode.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(mode) if inheritable(kind, mode) => Some(mode.to_string()),
        Some(_) if kind == AgentKind::Claude => Some("acceptEdits".to_string()),
        Some(mode) => {
            return Err(SubagentError::Other(format!(
                "agent `{}` runs with permission_mode `{mode}`, which a team role does \
                 not inherit: set permission_mode on the team mode/role explicitly",
                agent.id
            )));
        }
    };
    Ok((agent.config.allowed_tools, inherited))
}

/// Agent permission modes a team role may inherit, per provider mapping.
/// Claude passes `--permission-mode` as is: `acceptEdits` is edits only,
/// `plan` read-only; `bypassPermissions`, `dontAsk`, `auto` are unlisted.
/// Codex adds `--yolo` (no approvals, no sandbox) for `bypassPermissions`
/// and `yolo` (`codex_yolo_enabled`), no flag for anything else. Qwen maps
/// `acceptEdits` to `auto_edit`, `bypassPermissions` to `yolo`, and passes
/// other values through unchecked (`qwen_approval_mode`). opencode, ollama
/// and minimax read no permission mode.
fn inheritable(kind: AgentKind, mode: &str) -> bool {
    match kind {
        AgentKind::Claude | AgentKind::Codex => {
            matches!(mode, "default" | "acceptEdits" | "plan")
        }
        AgentKind::Qwen => matches!(mode, "default" | "acceptEdits"),
        AgentKind::Opencode | AgentKind::Ollama | AgentKind::Minimax => true,
    }
}

fn binding_for(team: &ResolvedTeam, role: TeamRole) -> Result<&RoleBinding, SubagentError> {
    team.bindings.get(&role).ok_or_else(|| {
        SubagentError::Other(format!(
            "no binding for role {role:?} in team `{}`",
            team.name
        ))
    })
}

fn build_request(
    binding: &RoleBinding,
    default_model: &str,
    full_prompt: String,
    mode_allowed_tools: Vec<String>,
    mode_permission: Option<String>,
) -> AgentRequest {
    let model = binding
        .model_override
        .clone()
        .unwrap_or_else(|| default_model.to_string());
    // Stream-json, the session path's transport (#1519): `drive_provider`
    // reads `AssistantMessage` events, which the text format never emits.
    let mut request = AgentRequest::stream_json(full_prompt, model);
    request.permission_mode = mode_permission;
    request.allowed_tools = mode_allowed_tools;
    request
}

async fn drive_provider(
    provider: Arc<dyn AgentProvider>,
    request: AgentRequest,
) -> Result<String, SubagentError> {
    let (events_tx, mut events_rx) = mpsc::unbounded_channel::<AgentProviderEvent>();
    let cancel = CancellationToken::new();
    let cancel_for_run = cancel.clone();
    let provider_id = provider.id().to_string();

    let run_handle =
        tokio::spawn(async move { provider.run(request, events_tx, cancel_for_run).await });

    let mut assistant_text = String::new();
    let mut last_message = String::new();
    let mut saw_assistant = false;
    let mut stream_error: Option<String> = None;

    while let Some(event) = events_rx.recv().await {
        match event {
            AgentProviderEvent::Stream(StreamEvent::AssistantMessage { text }) => {
                assistant_text.push_str(&text);
                last_message = text;
                saw_assistant = true;
                if assistant_text.len() > MAX_ASSISTANT_TEXT_BYTES {
                    stream_error = Some(format!(
                        "assistant output exceeded {MAX_ASSISTANT_TEXT_BYTES} bytes"
                    ));
                    cancel.cancel();
                }
            }
            AgentProviderEvent::Stream(StreamEvent::Error { message }) => {
                stream_error = Some(message);
                cancel.cancel();
            }
            _ => {}
        }
    }

    let join_result = run_handle.await;

    if let Some(message) = stream_error {
        return Err(SubagentError::Provider(message));
    }

    match join_result {
        Err(join_err) => Err(SubagentError::Other(format!(
            "provider task panicked: {join_err}"
        ))),
        Ok(Err(agent_err)) => Err(agent_err.into()),
        // Name the provider and its exit (#1519): a silent crash is the
        // provider's failure, not a parser one.
        Ok(Ok(run)) if !saw_assistant => {
            let exit = run.exit_code.map_or("no exit code".to_string(), |code| {
                format!("exit code {code}")
            });
            Err(SubagentError::Provider(format!(
                "{provider_id} ended with {exit} and no assistant message"
            )))
        }
        Ok(Ok(_)) => Ok(role_payload(assistant_text, last_message)),
    }
}

/// The role result (#1519): a real run narrates and calls tools before it
/// prints the JSON, each in its own assistant message, so the last message
/// is the payload when it is JSON. Otherwise all messages joined, for a
/// JSON split across messages.
fn role_payload(joined: String, last: String) -> String {
    if serde_json::from_str::<serde_json::Value>(last.trim()).is_ok() {
        last
    } else {
        joined
    }
}

#[cfg(test)]
#[path = "dispatch_tests.rs"]
mod tests;

#[cfg(all(test, unix))]
#[path = "dispatch_stream_tests.rs"]
mod stream_tests;
