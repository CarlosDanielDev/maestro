//! Which permission a dispatched team role runs with (#1519): its mode's
//! own, else an allow-listed one inherited from its agent.

use crate::config::{AgentKind, Config};
use crate::orchestration::contracts::SubagentError;

/// A role whose mode sets no permission takes its agent's, the way a
/// `maestro run` session does (#1411, #1519): the agent's own keys, else
/// `[sessions]`. Without one, a headless stream-json run is refused.
///
/// A mode that sets a real permission mode or any allowed tools keeps
/// exactly what it set. Otherwise the agent's permission mode goes
/// through [`inherited_mode`]: an allow-list per provider, never a
/// deny-list, so an unknown value can not slip through.
pub(super) fn with_agent_permissions(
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
    let mode = agent.config.permission_mode.as_deref().map(str::trim);
    let inherited = match mode.filter(|m| !m.is_empty()) {
        None => None,
        Some(mode) => inherited_mode(agent.config.kind, mode).map_err(|()| {
            SubagentError::Other(format!(
                "agent `{}` runs with permission_mode `{mode}`, which a team role does \
                 not inherit: set permission_mode on the team mode/role explicitly",
                agent.id
            ))
        })?,
    };
    Ok((agent.config.allowed_tools, inherited.map(str::to_string)))
}

/// The permission mode a team role inherits from its agent's `mode`
/// (#1519). Matched after trim, ignoring case, and returned in the exact
/// spelling the provider maps, so a variant spelling never reaches it.
/// - Claude passes `--permission-mode` as is. Allowed: `default`,
///   `acceptEdits` (edits only), `plan` (read-only). Anything else,
///   `bypassPermissions`, `dontAsk` and `auto` included, becomes
///   `acceptEdits`.
/// - Codex adds `--yolo` (no approvals, no sandbox) for
///   `bypassPermissions`/`yolo` (`codex_yolo_enabled`). Allowed:
///   `default`, `acceptEdits`, `plan`. Anything else is refused (`Err`).
/// - Qwen maps `acceptEdits` to `auto_edit`, `bypassPermissions` to
///   `yolo` and passes other values through unchecked
///   (`qwen_approval_mode`). Allowed: `default`, `acceptEdits`. Anything
///   else is refused.
/// - opencode, ollama, minimax read no permission mode: nothing is
///   inherited and nothing is refused.
fn inherited_mode(kind: AgentKind, mode: &str) -> Result<Option<&'static str>, ()> {
    let known = match mode.to_ascii_lowercase().as_str() {
        "default" => Some("default"),
        "acceptedits" => Some("acceptEdits"),
        "plan" => Some("plan"),
        _ => None,
    };
    match (kind, known) {
        (AgentKind::Opencode | AgentKind::Ollama | AgentKind::Minimax, _) => Ok(None),
        (AgentKind::Claude | AgentKind::Codex, Some(listed)) => Ok(Some(listed)),
        (AgentKind::Qwen, Some(listed)) if listed != "plan" => Ok(Some(listed)),
        (AgentKind::Claude, _) => Ok(Some("acceptEdits")),
        (AgentKind::Codex | AgentKind::Qwen, _) => Err(()),
    }
}
