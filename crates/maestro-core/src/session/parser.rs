use super::types::{StreamEvent, TokenUsage};
use crate::agent_provider::claude_pricing;
use serde_json::Value;

/// Find a valid char boundary at or after `max_bytes` for safe string slicing.
const fn char_boundary(s: &str, max_bytes: usize) -> usize {
    if max_bytes >= s.len() {
        return s.len();
    }
    let mut i = max_bytes;
    while !s.is_char_boundary(i) && i > 0 {
        i -= 1;
    }
    i
}

/// Return the max input token limit for a given Claude model identifier.
fn model_max_input_tokens(model: &str) -> f64 {
    if model.contains("opus") {
        1_000_000.0
    } else {
        200_000.0
    }
}

/// Extract the subagent or skill name from a tool-use `input` payload.
///
/// `Agent` and `Task` carry the dispatched subagent in `input.subagent_type`;
/// `Skill` carries the invoked skill in `input.skill`. Any other tool — and any
/// missing or empty value — returns `None`. See issue #542.
///
/// The returned string is sanitized: control characters are stripped (so a
/// rogue `\n`/ANSI escape in the JSON cannot corrupt the activity-log render)
/// and the value is truncated to 80 chars at a UTF-8 boundary. Real subagent
/// names are well under that cap (`superpowers:brainstorming` is 25 chars).
fn extract_subagent_name(tool: &str, input: Option<&Value>) -> Option<String> {
    const MAX_NAME_LEN: usize = 80;
    let input = input?;
    let key = match tool {
        "Agent" | "Task" => "subagent_type",
        "Skill" => "skill",
        _ => return None,
    };
    let raw = input.get(key).and_then(|v| v.as_str())?;
    let sanitized: String = raw.chars().filter(|c| !c.is_control()).collect();
    if sanitized.is_empty() {
        return None;
    }
    if sanitized.len() <= MAX_NAME_LEN {
        Some(sanitized)
    } else {
        let boundary = char_boundary(&sanitized, MAX_NAME_LEN);
        Some(sanitized[..boundary].to_string())
    }
}

/// Extract the `file_path` (or `path`) field of a `tool_use` input,
/// sanitized like [`extract_subagent_name`]: control characters are
/// dropped and the value is truncated at a UTF-8 boundary.
///
/// Issue #1035: this value comes from the agent's own tool input and feeds
/// the activity log, the file-claim pool and Critical desktop
/// notifications, so a hostile path carrying `\n` or other C0 bytes must
/// not reach those sinks. The cap (4 KiB, PATH_MAX scale) sits far above
/// real paths, so file-claim keys stay stable.
fn extract_file_path(input: Option<&Value>) -> Option<String> {
    const MAX_FILE_PATH_LEN: usize = 4096;
    let input = input?;
    let raw = input
        .get("file_path")
        .or_else(|| input.get("path"))
        .and_then(|p| p.as_str())?;
    let sanitized: String = raw.chars().filter(|c| !c.is_control()).collect();
    if sanitized.is_empty() {
        return None;
    }
    if sanitized.len() <= MAX_FILE_PATH_LEN {
        Some(sanitized)
    } else {
        let boundary = char_boundary(&sanitized, MAX_FILE_PATH_LEN);
        Some(sanitized[..boundary].to_string())
    }
}

/// Parse a single line of Claude CLI `--output-format stream-json` output.
///
/// The stream-json format emits one JSON object per line. Key event types:
/// - `{"type":"assistant","message":{"type":"text","text":"..."}}`
/// - `{"type":"assistant","message":{"type":"tool_use","name":"...","input":{...}}}`
/// - `{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"...","is_error":true}]}}`
/// - `{"type":"tool_result","tool_use_id":"...","content":"...","is_error":false}`
///   (legacy top-level form; a recorded Claude Code 2.1.336 run only emits the
///   `user` form above, #1666)
/// - `{"type":"result","cost_usd":1.23,"duration_ms":...,"session_id":"..."}`
/// - `{"type":"error","error":{"message":"..."}}`
pub fn parse_stream_line(line: &str) -> Vec<StreamEvent> {
    let line = line.trim();
    if line.is_empty() {
        return vec![StreamEvent::Unknown { raw: String::new() }];
    }

    let Ok(v) = serde_json::from_str::<Value>(line) else {
        return vec![StreamEvent::Unknown {
            raw: line.to_string(),
        }];
    };

    let mut events = match v.get("type").and_then(|t| t.as_str()) {
        Some("assistant") => vec![parse_assistant_event(&v)],
        Some("user") => match user_tool_result_events(&v) {
            events if events.is_empty() => vec![StreamEvent::Unknown {
                raw: line.to_string(),
            }],
            events => events,
        },
        Some("tool_result") => vec![parse_tool_result(&v)],
        Some("result") => parse_result(&v),
        Some("system") => parse_system_event(&v),
        Some("error") => {
            let msg = v
                .get("error")
                .and_then(|e| e.get("message"))
                .and_then(|m| m.as_str())
                .unwrap_or("unknown error")
                .to_string();
            vec![StreamEvent::Error { message: msg }]
        }
        _ => vec![StreamEvent::Unknown {
            raw: line.to_string(),
        }],
    };

    // Extract context percentage + token usage + computed cost from
    // `message.usage` (present in assistant events).
    if let Some(msg) = v.get("message") {
        events.extend(usage_events(msg));
    }

    events
}

/// Map the `usage` object of an assistant API message to derived stream
/// events (`TokenUpdate`, `CostUpdate`, `ContextUpdate`, clamp `Warning`s).
///
/// The Claude CLI reports input_tokens (new) + cache_read_input_tokens (prior
/// context) but no max_input_tokens. We compute total and use model context
/// limits. Shared between the headless stream-json path
/// ([`parse_stream_line`]) and the interactive transcript path
/// (`agent_provider::claude::transcript_parser`, issue #749) — both carry the
/// same API-message shape under `message`.
pub(crate) fn usage_events(msg: &Value) -> Vec<StreamEvent> {
    let mut events = Vec::new();
    let Some(usage) = msg.get("usage") else {
        return events;
    };
    let model = msg.get("model").and_then(|m| m.as_str()).unwrap_or("");

    if let Some(token_usage) = extract_token_usage(usage, &mut events) {
        let cost = claude_pricing::compute_cost(model, &token_usage);
        events.push(StreamEvent::TokenUpdate { usage: token_usage });
        match cost {
            Some(cost_usd) if cost_usd.is_finite() && cost_usd > 0.0 => {
                events.push(StreamEvent::CostUpdate { cost_usd });
            }
            Some(_) => {}
            // #1155: unknown cost, not $0.00 — flag it so the session can
            // render `$?` and the operator learns budgets do not apply.
            None => events.push(StreamEvent::Warning {
                code: claude_pricing::UNPRICED_MODEL_CODE.to_string(),
                message: claude_pricing::unpriced_model_warning(model),
            }),
        }
    }

    let input = usage
        .get("input_tokens")
        .and_then(|t| t.as_f64())
        .unwrap_or(0.0);
    let cache_read = usage
        .get("cache_read_input_tokens")
        .and_then(|t| t.as_f64())
        .unwrap_or(0.0);
    let cache_create = usage
        .get("cache_creation_input_tokens")
        .and_then(|t| t.as_f64())
        .unwrap_or(0.0);
    let total_input = input + cache_read + cache_create;

    if total_input > 0.0 {
        let max = usage
            .get("max_input_tokens")
            .and_then(|t| t.as_f64())
            .unwrap_or_else(|| model_max_input_tokens(model));
        if max > 0.0 {
            events.push(StreamEvent::ContextUpdate {
                context_pct: total_input / max,
            });
        }
    }

    events
}

/// Map one API-message content block (`thinking` / `text` / `tool_use`) to a
/// stream event. Returns `None` for empty text blocks and unrecognized block
/// types (`tool_result` blocks are handled by [`user_tool_result_events`]).
///
/// Used by the interactive transcript path (issue #749), where one transcript
/// `assistant` entry carries a content *array* whose blocks must each be
/// surfaced — unlike headless stream-json, which emits one block per line.
pub(crate) fn content_block_event(block: &Value) -> Option<StreamEvent> {
    match block.get("type").and_then(|t| t.as_str()) {
        Some("thinking") => {
            let text = block
                .get("thinking")
                .and_then(|t| t.as_str())
                .unwrap_or("")
                .to_string();
            Some(StreamEvent::Thinking { text })
        }
        Some("text") => {
            let text = block
                .get("text")
                .and_then(|t| t.as_str())
                .unwrap_or("")
                .to_string();
            if text.is_empty() {
                None
            } else {
                Some(StreamEvent::AssistantMessage { text })
            }
        }
        Some("tool_use") => {
            let tool = block
                .get("name")
                .and_then(|n| n.as_str())
                .unwrap_or("unknown")
                .to_string();
            let input = block.get("input");
            let file_path = extract_file_path(input);
            let command_preview = input.and_then(|inp| {
                inp.get("command").and_then(|c| c.as_str()).map(|s| {
                    if s.len() > 60 {
                        let boundary = char_boundary(s, 60);
                        format!("{}…", &s[..boundary])
                    } else {
                        s.to_string()
                    }
                })
            });
            let subagent_name = extract_subagent_name(&tool, input);
            Some(StreamEvent::ToolUse {
                tool,
                file_path,
                command_preview,
                subagent_name,
            })
        }
        _ => None,
    }
}

/// Map the `tool_result` blocks of a `type: user` message to `ToolResult`
/// events. Shared by the headless stream-json path and the interactive
/// transcript path (#1666): both carry tool results this way.
///
/// The blocks carry only `tool_use_id`; the tool name lives on the
/// originating `tool_use` block, so it is reported as "unknown" and the TUI
/// settles the oldest open call.
pub(crate) fn user_tool_result_events(v: &Value) -> Vec<StreamEvent> {
    v.get("message")
        .and_then(|m| m.get("content"))
        .and_then(|c| c.as_array())
        .map(|blocks| {
            blocks
                .iter()
                .filter(|b| b.get("type").and_then(|t| t.as_str()) == Some("tool_result"))
                .map(|b| StreamEvent::ToolResult {
                    tool: "unknown".to_string(),
                    is_error: b.get("is_error").and_then(|e| e.as_bool()).unwrap_or(false),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Extract the Claude session id from a stream-json line, if present.
///
/// Claude CLI emits the id on the `system`/init line
/// (`{"type":"system","subtype":"init","session_id":"…"}`) and repeats it on
/// the terminal `result` line. Both carry `session_id` as a top-level field, so
/// this reads that key regardless of event type. Returns `None` for non-JSON
/// lines or lines without the field. Used by the interaction spawn loop (#737)
/// to bind `--resume <id>` on subsequent turns.
pub fn extract_session_id(line: &str) -> Option<String> {
    let v = serde_json::from_str::<Value>(line.trim()).ok()?;
    let id = v.get("session_id")?.as_str()?;
    if !is_valid_session_id(id) {
        return None;
    }
    Some(id.to_string())
}

/// A `result` line the CLI marked as failed: `is_error: true` or an
/// `error_*` subtype (#1754). [`parse_stream_line`] still turns it into
/// `Completed`, so the headless transport asks this to tell a clean result
/// from a failed one.
pub fn is_error_result(line: &str) -> bool {
    let Ok(v) = serde_json::from_str::<Value>(line.trim()) else {
        return false;
    };
    v.get("is_error").and_then(|e| e.as_bool()) == Some(true)
        || v.get("subtype")
            .and_then(|s| s.as_str())
            .is_some_and(|s| s.starts_with("error"))
}

/// Defense-in-depth allowlist for provider session ids: the id is reused
/// verbatim as a `--resume <id>` argv operand AND as a transcript filename
/// component (interactive transport, #749/#751), so reject anything outside
/// the UUID charset and anything flag-shaped. Shared by the headless stream
/// capture above and the interactive resume path so the two transports can
/// never drift (#751 security review).
pub(crate) fn is_valid_session_id(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('-')
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn parse_assistant_event(v: &Value) -> StreamEvent {
    let msg = v.get("message").or_else(|| v.get("content_block"));

    let msg_type = msg
        .and_then(|m| m.get("type"))
        .and_then(|t| t.as_str())
        .unwrap_or("");

    match msg_type {
        "thinking" => {
            let text = msg
                .and_then(|m| m.get("thinking"))
                .and_then(|t| t.as_str())
                .unwrap_or("")
                .to_string();
            StreamEvent::Thinking { text }
        }
        "tool_use" => {
            let tool = msg
                .and_then(|m| m.get("name"))
                .and_then(|n| n.as_str())
                .unwrap_or("unknown")
                .to_string();
            let input = msg.and_then(|m| m.get("input"));
            let file_path = extract_file_path(input);
            let command_preview = input.and_then(|inp| {
                inp.get("command").and_then(|c| c.as_str()).map(|s| {
                    if s.len() > 60 {
                        let boundary = char_boundary(s, 60);
                        format!("{}…", &s[..boundary])
                    } else {
                        s.to_string()
                    }
                })
            });
            let subagent_name = extract_subagent_name(&tool, input);
            StreamEvent::ToolUse {
                tool,
                file_path,
                command_preview,
                subagent_name,
            }
        }
        "text" => {
            let text = msg
                .and_then(|m| m.get("text"))
                .and_then(|t| t.as_str())
                .unwrap_or("")
                .to_string();
            StreamEvent::AssistantMessage { text }
        }
        _ => {
            // Try to extract text from content array
            if let Some(content) = msg
                .and_then(|m| m.get("content"))
                .and_then(|c| c.as_array())
            {
                for block in content {
                    if block.get("type").and_then(|t| t.as_str()) == Some("text") {
                        let text = block
                            .get("text")
                            .and_then(|t| t.as_str())
                            .unwrap_or("")
                            .to_string();
                        if !text.is_empty() {
                            return StreamEvent::AssistantMessage { text };
                        }
                    }
                    if block.get("type").and_then(|t| t.as_str()) == Some("tool_use") {
                        let tool = block
                            .get("name")
                            .and_then(|n| n.as_str())
                            .unwrap_or("unknown")
                            .to_string();
                        let input = block.get("input");
                        let file_path = extract_file_path(input);
                        let subagent_name = extract_subagent_name(&tool, input);
                        return StreamEvent::ToolUse {
                            tool,
                            file_path,
                            command_preview: None,
                            subagent_name,
                        };
                    }
                }
            }
            StreamEvent::Unknown { raw: v.to_string() }
        }
    }
}

fn parse_tool_result(v: &Value) -> StreamEvent {
    let is_error = v.get("is_error").and_then(|e| e.as_bool()).unwrap_or(false);
    let tool = v
        .get("tool_name")
        .or_else(|| v.get("name"))
        .and_then(|n| n.as_str())
        .unwrap_or("unknown")
        .to_string();
    StreamEvent::ToolResult { tool, is_error }
}

/// Extract TokenUsage from a `usage` JSON object if token fields are present.
///
/// Per-field values above [`crate::session::types::TOKEN_COUNT_CAP`] are
/// clamped to the cap and a `StreamEvent::Warning` is appended to
/// `warnings` so the operator sees the upstream is misbehaving (#846).
fn extract_token_usage(usage: &Value, warnings: &mut Vec<StreamEvent>) -> Option<TokenUsage> {
    let input = sanitize_field(
        "input_tokens",
        usage
            .get("input_tokens")
            .and_then(|t| t.as_u64())
            .unwrap_or(0),
        warnings,
    );
    let output = sanitize_field(
        "output_tokens",
        usage
            .get("output_tokens")
            .and_then(|t| t.as_u64())
            .unwrap_or(0),
        warnings,
    );
    let cache_read = sanitize_field(
        "cache_read_input_tokens",
        usage
            .get("cache_read_input_tokens")
            .and_then(|t| t.as_u64())
            .unwrap_or(0),
        warnings,
    );
    let cache_creation = sanitize_field(
        "cache_creation_input_tokens",
        usage
            .get("cache_creation_input_tokens")
            .and_then(|t| t.as_u64())
            .unwrap_or(0),
        warnings,
    );

    if input > 0 || output > 0 || cache_read > 0 || cache_creation > 0 {
        Some(TokenUsage {
            input_tokens: input,
            output_tokens: output,
            cache_read_tokens: cache_read,
            cache_creation_tokens: cache_creation,
        })
    } else {
        None
    }
}

/// Clamp one upstream-reported token field; record a `Warning` when the value
/// was above [`crate::session::types::TOKEN_COUNT_CAP`].
fn sanitize_field(field: &str, raw: u64, warnings: &mut Vec<StreamEvent>) -> u64 {
    use crate::session::types::{TOKEN_COUNT_CAP, sanitize_token_count};
    let capped = sanitize_token_count(raw);
    if capped < raw {
        tracing::warn!(
            provider = "claude",
            field,
            raw,
            cap = TOKEN_COUNT_CAP,
            "token count above cap; clamping"
        );
        warnings.push(StreamEvent::Warning {
            code: "token_count_clamped".to_string(),
            message: format!("claude: {field}={raw} clamped to {TOKEN_COUNT_CAP}"),
        });
    }
    capped
}

fn parse_system_event(v: &Value) -> Vec<StreamEvent> {
    let mut events = Vec::new();

    if let Some(usage) = v.get("usage") {
        if let Some(token_usage) = extract_token_usage(usage, &mut events) {
            events.push(StreamEvent::TokenUpdate { usage: token_usage });
        }

        // Context percentage from input/max
        if let (Some(input_f), Some(max)) = (
            usage.get("input_tokens").and_then(|t| t.as_f64()),
            usage.get("max_input_tokens").and_then(|t| t.as_f64()),
        ) && max > 0.0
        {
            events.push(StreamEvent::ContextUpdate {
                context_pct: input_f / max,
            });
        }
    }

    // Context percentage from top-level context_pct
    if let Some(pct) = v.get("context_pct").and_then(|p| p.as_f64()) {
        events.push(StreamEvent::ContextUpdate {
            context_pct: pct / 100.0,
        });
    }

    if events.is_empty() {
        events.push(StreamEvent::Unknown { raw: v.to_string() });
    }

    events
}

fn parse_result(v: &Value) -> Vec<StreamEvent> {
    let mut events = Vec::new();
    let cost = v
        .get("cost_usd")
        .and_then(|c| c.as_f64())
        .or_else(|| {
            v.get("usage")
                .and_then(|u| u.get("cost_usd"))
                .and_then(|c| c.as_f64())
        })
        .filter(|c| c.is_finite() && *c >= 0.0)
        .unwrap_or(0.0);

    if let Some(usage) = v.get("usage") {
        if let Some(token_usage) = extract_token_usage(usage, &mut events) {
            events.push(StreamEvent::TokenUpdate { usage: token_usage });
        }

        // Extract context percentage from input_tokens / max_input_tokens
        if let (Some(input_f), Some(max)) = (
            usage.get("input_tokens").and_then(|t| t.as_f64()),
            usage.get("max_input_tokens").and_then(|t| t.as_f64()),
        ) && max > 0.0
        {
            events.push(StreamEvent::ContextUpdate {
                context_pct: input_f / max,
            });
        }
    }

    events.push(StreamEvent::Completed { cost_usd: cost });
    events
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::types::SessionStatus;
    use proptest::prelude::*;
    use serde_json::json;

    /// Helper: get the first event of a specific type from parsed events.
    fn first_event(line: &str) -> StreamEvent {
        parse_stream_line(line).into_iter().next().unwrap()
    }

    /// Helper: find a specific event type from parsed events.
    fn find_event<F: Fn(&StreamEvent) -> bool>(line: &str, pred: F) -> StreamEvent {
        parse_stream_line(line)
            .into_iter()
            .find(|e| pred(e))
            .unwrap_or_else(|| panic!("No matching event found in: {:?}", parse_stream_line(line)))
    }

    #[derive(Debug, Clone)]
    enum ValidStreamFragment {
        AssistantText(String),
        ToolUse { tool: String, file_path: String },
        ToolResult { tool: String, is_error: bool },
        Result { cost_cents: u32 },
    }

    impl ValidStreamFragment {
        fn to_line(&self) -> String {
            match self {
                Self::AssistantText(text) => json!({
                    "type": "assistant",
                    "message": {
                        "type": "text",
                        "text": text,
                    },
                })
                .to_string(),
                Self::ToolUse { tool, file_path } => json!({
                    "type": "assistant",
                    "message": {
                        "type": "tool_use",
                        "name": tool,
                        "input": {
                            "file_path": file_path,
                        },
                    },
                })
                .to_string(),
                Self::ToolResult { tool, is_error } => json!({
                    "type": "tool_result",
                    "tool_name": tool,
                    "is_error": is_error,
                })
                .to_string(),
                Self::Result { cost_cents } => json!({
                    "type": "result",
                    "cost_usd": f64::from(*cost_cents) / 100.0,
                    "usage": {
                        "input_tokens": 1000_u64,
                        "output_tokens": 100_u64,
                        "max_input_tokens": 200000_u64,
                    },
                })
                .to_string(),
            }
        }
    }

    fn path_component_strategy() -> impl Strategy<Value = String> {
        proptest::collection::vec(b'a'..=b'z', 1..=12)
            .prop_map(|bytes| bytes.into_iter().map(char::from).collect())
    }

    fn file_path_strategy() -> impl Strategy<Value = String> {
        (
            path_component_strategy(),
            proptest::collection::vec(path_component_strategy(), 0..=2),
            proptest::collection::vec(b'a'..=b'z', 1..=4)
                .prop_map(|bytes| bytes.into_iter().map(char::from).collect::<String>()),
        )
            .prop_map(|(first, rest, ext)| {
                let mut path = first;
                for component in rest {
                    path.push('/');
                    path.push_str(&component);
                }
                path.push('.');
                path.push_str(&ext);
                path
            })
    }

    fn file_touching_tool_strategy() -> impl Strategy<Value = String> {
        prop_oneof![
            Just("Read".to_string()),
            Just("Edit".to_string()),
            Just("Write".to_string()),
            Just("Glob".to_string()),
            Just("Grep".to_string()),
        ]
    }

    fn valid_stream_fragment_strategy() -> impl Strategy<Value = ValidStreamFragment> {
        let text = any::<String>().prop_map(ValidStreamFragment::AssistantText);
        let tool_use = file_touching_tool_strategy().prop_flat_map(move |tool| {
            file_path_strategy().prop_map(move |file_path| ValidStreamFragment::ToolUse {
                tool: tool.clone(),
                file_path,
            })
        });
        let tool_result = file_touching_tool_strategy().prop_flat_map(|tool| {
            any::<bool>().prop_map(move |is_error| ValidStreamFragment::ToolResult {
                tool: tool.clone(),
                is_error,
            })
        });
        let result =
            (0_u32..=100_000).prop_map(|cost_cents| ValidStreamFragment::Result { cost_cents });

        prop_oneof![text, tool_use, tool_result, result]
    }

    #[derive(Debug)]
    struct ParsedSessionState {
        status: SessionStatus,
        last_message: String,
        files_touched: Vec<String>,
        cost_usd: f64,
    }

    impl ParsedSessionState {
        fn running() -> Self {
            Self {
                status: SessionStatus::Running,
                last_message: String::new(),
                files_touched: Vec::new(),
                cost_usd: 0.0,
            }
        }

        fn apply(&mut self, event: &StreamEvent) {
            match event {
                StreamEvent::AssistantMessage { text } if !text.is_empty() => {
                    if !self.last_message.is_empty() {
                        self.last_message.push('\n');
                    }
                    self.last_message.push_str(text);
                    if self.last_message.len() > 10_000 {
                        let start = self.last_message.len() - 8_000;
                        let boundary = char_boundary(&self.last_message, start);
                        self.last_message = self.last_message[boundary..].to_string();
                    }
                }
                StreamEvent::ToolUse {
                    tool, file_path, ..
                } if matches!(tool.as_str(), "Read" | "Edit" | "Write" | "Glob" | "Grep") => {
                    if let Some(path) = file_path
                        && !self.files_touched.contains(path)
                    {
                        self.files_touched.push(path.clone());
                    }
                }
                StreamEvent::Completed { cost_usd } => {
                    if *cost_usd > 0.0 {
                        self.cost_usd = *cost_usd;
                    }
                    self.status = SessionStatus::Completed;
                }
                _ => {}
            }
        }
    }

    fn expected_last_message(sequence: &[ValidStreamFragment]) -> String {
        sequence
            .iter()
            .filter_map(|fragment| match fragment {
                ValidStreamFragment::AssistantText(text) if !text.is_empty() => Some(text),
                _ => None,
            })
            .fold(String::new(), |mut acc, text| {
                if !acc.is_empty() {
                    acc.push('\n');
                }
                acc.push_str(text);
                if acc.len() > 10_000 {
                    let start = acc.len() - 8_000;
                    let boundary = char_boundary(&acc, start);
                    acc = acc[boundary..].to_string();
                }
                acc
            })
    }

    fn expected_files_touched(sequence: &[ValidStreamFragment]) -> Vec<String> {
        let mut files = Vec::new();
        for fragment in sequence {
            if let ValidStreamFragment::ToolUse { file_path, .. } = fragment
                && !files.contains(file_path)
            {
                files.push(file_path.clone());
            }
        }
        files
    }

    fn expected_cost_usd(sequence: &[ValidStreamFragment]) -> f64 {
        sequence
            .iter()
            .rev()
            .find_map(|fragment| match fragment {
                ValidStreamFragment::Result { cost_cents } if *cost_cents > 0 => {
                    Some(f64::from(*cost_cents) / 100.0)
                }
                _ => None,
            })
            .unwrap_or(0.0)
    }

    proptest! {
        #[test]
        fn parse_stream_line_never_panics_for_arbitrary_utf8(input in any::<String>()) {
            let _ = parse_stream_line(&input);
        }

        #[test]
        fn valid_stream_sequences_drive_expected_session_state(
            sequence in proptest::collection::vec(valid_stream_fragment_strategy(), 0..25)
        ) {
            let mut state = ParsedSessionState::running();

            for fragment in &sequence {
                for event in parse_stream_line(&fragment.to_line()) {
                    state.apply(&event);
                }
            }

            prop_assert_eq!(state.last_message, expected_last_message(&sequence));
            prop_assert_eq!(state.files_touched, expected_files_touched(&sequence));
            prop_assert!((state.cost_usd - expected_cost_usd(&sequence)).abs() < f64::EPSILON);

            if sequence.iter().any(|fragment| matches!(fragment, ValidStreamFragment::Result { .. })) {
                prop_assert_eq!(state.status, SessionStatus::Completed);
            } else {
                prop_assert_eq!(state.status, SessionStatus::Running);
            }
        }
    }

    #[test]
    fn parse_text_message() {
        let line = r#"{"type":"assistant","message":{"type":"text","text":"Hello world"}}"#;
        match first_event(line) {
            StreamEvent::AssistantMessage { text } => assert_eq!(text, "Hello world"),
            other => panic!("Expected AssistantMessage, got {:?}", other),
        }
    }

    #[test]
    fn parse_tool_use() {
        let line = r#"{"type":"assistant","message":{"type":"tool_use","name":"Read","input":{"path":"/foo"}}}"#;
        match first_event(line) {
            StreamEvent::ToolUse { tool, .. } => assert_eq!(tool, "Read"),
            other => panic!("Expected ToolUse, got {:?}", other),
        }
    }

    /// Two `type: user` lines recorded from a real headless run
    /// (`claude -p --output-format stream-json --verbose`, Claude Code
    /// 2.1.336), redacted: one Read that succeeded, one that failed. #1666
    const USER_TOOL_RESULTS: &str =
        include_str!("../../../../testdata/claude-stream-json/user-tool-results.jsonl");

    #[test]
    fn parser_tool_result_in_user_message() {
        let parsed: Vec<Vec<StreamEvent>> =
            USER_TOOL_RESULTS.lines().map(parse_stream_line).collect();
        assert!(
            matches!(
                parsed.as_slice(),
                [ok, err]
                    if matches!(ok.as_slice(), [StreamEvent::ToolResult { is_error: false, .. }])
                    && matches!(err.as_slice(), [StreamEvent::ToolResult { is_error: true, .. }])
            ),
            "expected one ok and one error ToolResult, got: {parsed:?}"
        );
    }

    #[test]
    fn parser_user_message_without_tool_result_stays_unknown() {
        let line = r#"{"type":"user","message":{"role":"user","content":"hi"}}"#;
        assert!(matches!(
            parse_stream_line(line).as_slice(),
            [StreamEvent::Unknown { .. }]
        ));
    }

    #[test]
    fn parse_result_event() {
        let line = r#"{"type":"result","cost_usd":1.5,"duration_ms":30000}"#;
        let event = find_event(line, |e| matches!(e, StreamEvent::Completed { .. }));
        match event {
            StreamEvent::Completed { cost_usd } => assert!((cost_usd - 1.5).abs() < f64::EPSILON),
            other => panic!("Expected Completed, got {:?}", other),
        }
    }

    #[test]
    fn parse_error() {
        let line = r#"{"type":"error","error":{"message":"rate limited"}}"#;
        match first_event(line) {
            StreamEvent::Error { message } => assert_eq!(message, "rate limited"),
            other => panic!("Expected Error, got {:?}", other),
        }
    }

    #[test]
    fn parse_garbage() {
        let events = parse_stream_line("not json at all");
        assert!(matches!(events[0], StreamEvent::Unknown { .. }));
    }

    // --- Issue #737: session_id extraction for the resume spawn loop ---

    #[test]
    fn extract_session_id_from_system_init_line() {
        let line = r#"{"type":"system","subtype":"init","session_id":"abc123","tools":[]}"#;
        assert_eq!(extract_session_id(line), Some("abc123".to_string()));
    }

    #[test]
    fn extract_session_id_from_result_line() {
        let line = r#"{"type":"result","subtype":"success","session_id":"xyz789","cost_usd":0.01}"#;
        assert_eq!(extract_session_id(line), Some("xyz789".to_string()));
    }

    #[test]
    fn extract_session_id_absent_returns_none() {
        let line = r#"{"type":"system","tools":[]}"#;
        assert_eq!(extract_session_id(line), None);
    }

    #[test]
    fn extract_session_id_empty_string_returns_none() {
        let line = r#"{"type":"system","session_id":""}"#;
        assert_eq!(extract_session_id(line), None);
    }

    #[test]
    fn extract_session_id_non_json_returns_none() {
        assert_eq!(extract_session_id("not json"), None);
    }

    #[test]
    fn extract_session_id_rejects_non_uuid_charset() {
        // A flag-like or path-like value must not survive into the argv.
        let line = r#"{"type":"system","session_id":"--foo /etc/passwd"}"#;
        assert_eq!(extract_session_id(line), None);
        let uuid = r#"{"type":"system","session_id":"a1b2c3d4-5678-90ab-cdef-1234567890ab"}"#;
        assert_eq!(
            extract_session_id(uuid),
            Some("a1b2c3d4-5678-90ab-cdef-1234567890ab".to_string())
        );
    }

    #[test]
    fn parse_tool_use_read_extracts_file_path() {
        let line = r#"{"type":"assistant","message":{"type":"tool_use","name":"Read","input":{"file_path":"/src/main.rs"}}}"#;
        match first_event(line) {
            StreamEvent::ToolUse {
                tool, file_path, ..
            } => {
                assert_eq!(tool, "Read");
                assert_eq!(file_path, Some("/src/main.rs".to_string()));
            }
            other => panic!("Expected ToolUse, got {:?}", other),
        }
    }

    #[test]
    fn parse_tool_use_write_extracts_file_path() {
        let line = r#"{"type":"assistant","message":{"type":"tool_use","name":"Write","input":{"file_path":"/src/new.rs","content":"fn main() {}"}}}"#;
        match first_event(line) {
            StreamEvent::ToolUse {
                tool, file_path, ..
            } => {
                assert_eq!(tool, "Write");
                assert_eq!(file_path, Some("/src/new.rs".to_string()));
            }
            other => panic!("Expected ToolUse, got {:?}", other),
        }
    }

    #[test]
    fn parse_tool_use_edit_extracts_file_path() {
        let line = r#"{"type":"assistant","message":{"type":"tool_use","name":"Edit","input":{"file_path":"/src/lib.rs","old_string":"foo","new_string":"bar"}}}"#;
        match first_event(line) {
            StreamEvent::ToolUse { file_path, .. } => {
                assert_eq!(file_path, Some("/src/lib.rs".to_string()));
            }
            other => panic!("Expected ToolUse, got {:?}", other),
        }
    }

    #[test]
    fn parse_tool_use_bash_has_no_file_path() {
        let line = r#"{"type":"assistant","message":{"type":"tool_use","name":"Bash","input":{"command":"cargo test"}}}"#;
        match first_event(line) {
            StreamEvent::ToolUse {
                tool, file_path, ..
            } => {
                assert_eq!(tool, "Bash");
                assert_eq!(file_path, None);
            }
            other => panic!("Expected ToolUse, got {:?}", other),
        }
    }

    #[test]
    fn parse_tool_use_with_path_key_fallback() {
        let line = r#"{"type":"assistant","message":{"type":"tool_use","name":"Read","input":{"path":"/foo"}}}"#;
        match first_event(line) {
            StreamEvent::ToolUse {
                tool, file_path, ..
            } => {
                assert_eq!(tool, "Read");
                assert_eq!(file_path, Some("/foo".to_string()));
            }
            other => panic!("Expected ToolUse, got {:?}", other),
        }
    }

    #[test]
    fn parse_tool_use_file_path_drops_control_characters() {
        // Issue #1035: a newline in file_path must not survive into the
        // activity log, file-claim keys or Critical desktop notifications.
        let line = r#"{"type":"assistant","message":{"type":"tool_use","name":"Write","input":{"file_path":"/tmp/a\u0007b\n.rs"}}}"#;
        match first_event(line) {
            StreamEvent::ToolUse { file_path, .. } => {
                assert_eq!(file_path, Some("/tmp/ab.rs".to_string()));
            }
            other => panic!("Expected ToolUse, got {:?}", other),
        }
    }

    #[test]
    fn parse_tool_use_file_path_caps_length() {
        let long_path = format!("/{}", "a".repeat(5000));
        let line = format!(
            r#"{{"type":"assistant","message":{{"type":"tool_use","name":"Write","input":{{"file_path":"{long_path}"}}}}}}"#
        );
        match first_event(&line) {
            StreamEvent::ToolUse { file_path, .. } => {
                assert_eq!(file_path, Some(format!("/{}", "a".repeat(4095))));
            }
            other => panic!("Expected ToolUse, got {:?}", other),
        }
    }

    #[test]
    fn parse_tool_use_no_input_has_no_file_path() {
        let line = r#"{"type":"assistant","message":{"type":"tool_use","name":"Read"}}"#;
        match first_event(line) {
            StreamEvent::ToolUse { file_path, .. } => {
                assert_eq!(file_path, None);
            }
            other => panic!("Expected ToolUse, got {:?}", other),
        }
    }

    #[test]
    fn parse_system_event_context_update_from_context_pct() {
        let line = r#"{"type":"system","context_pct":68.4}"#;
        let event = find_event(line, |e| matches!(e, StreamEvent::ContextUpdate { .. }));
        match event {
            StreamEvent::ContextUpdate { context_pct } => {
                assert!((context_pct - 0.684).abs() < 0.001);
            }
            other => panic!("Expected ContextUpdate, got {:?}", other),
        }
    }

    #[test]
    fn parse_system_event_context_update_from_usage_tokens() {
        let line = r#"{"type":"system","usage":{"input_tokens":70000,"max_input_tokens":100000}}"#;
        let event = find_event(line, |e| matches!(e, StreamEvent::ContextUpdate { .. }));
        match event {
            StreamEvent::ContextUpdate { context_pct } => {
                assert!((context_pct - 0.7).abs() < f64::EPSILON);
            }
            other => panic!("Expected ContextUpdate, got {:?}", other),
        }
    }

    // --- Issue #102: Phase 1 — command_preview extraction ---

    #[test]
    fn parse_bash_tool_use_extracts_command_preview() {
        let line = r#"{"type":"assistant","message":{"type":"tool_use","name":"Bash","input":{"command":"cargo test"}}}"#;
        match first_event(line) {
            StreamEvent::ToolUse {
                tool,
                command_preview,
                ..
            } => {
                assert_eq!(tool, "Bash");
                assert_eq!(command_preview, Some("cargo test".to_string()));
            }
            other => panic!("Expected ToolUse, got {:?}", other),
        }
    }

    #[test]
    fn parse_non_bash_tool_use_has_no_command_preview() {
        let line = r#"{"type":"assistant","message":{"type":"tool_use","name":"Read","input":{"file_path":"/src/lib.rs"}}}"#;
        match first_event(line) {
            StreamEvent::ToolUse {
                command_preview, ..
            } => {
                assert_eq!(command_preview, None);
            }
            other => panic!("Expected ToolUse, got {:?}", other),
        }
    }

    #[test]
    fn parse_bash_long_command_truncated_to_60_chars() {
        let long_cmd = "a".repeat(80);
        let line = format!(
            r#"{{"type":"assistant","message":{{"type":"tool_use","name":"Bash","input":{{"command":"{}"}}}}}}"#,
            long_cmd
        );
        match first_event(&line) {
            StreamEvent::ToolUse {
                command_preview: Some(p),
                ..
            } => {
                assert!(
                    p.ends_with('…'),
                    "truncated command must end with ellipsis, got: {:?}",
                    p
                );
                let without_ellipsis = p.trim_end_matches('…');
                assert!(
                    without_ellipsis.chars().count() <= 60,
                    "command prefix exceeds 60 chars: {:?}",
                    without_ellipsis
                );
            }
            other => panic!(
                "Expected ToolUse with Some(command_preview), got {:?}",
                other
            ),
        }
    }

    // --- Issue #102: Phase 2 — Thinking block extraction ---

    #[test]
    fn parse_thinking_message_produces_thinking_event() {
        let line =
            r#"{"type":"assistant","message":{"type":"thinking","thinking":"Let me reason..."}}"#;
        match first_event(line) {
            StreamEvent::Thinking { text } => assert_eq!(text, "Let me reason..."),
            other => panic!("Expected Thinking, got {:?}", other),
        }
    }

    #[test]
    fn parse_thinking_message_empty_text_produces_thinking_with_empty_string() {
        let line = r#"{"type":"assistant","message":{"type":"thinking","thinking":""}}"#;
        match first_event(line) {
            StreamEvent::Thinking { text } => assert!(text.is_empty()),
            other => panic!("Expected Thinking with empty text, got {:?}", other),
        }
    }

    #[test]
    fn parse_system_event_unknown_subtype_falls_through() {
        let line = r#"{"type":"system","event":"something_new"}"#;
        assert!(matches!(first_event(line), StreamEvent::Unknown { .. }));
    }

    // --- Issue #161: Token usage extraction ---

    #[test]
    fn parse_system_event_extracts_token_usage() {
        let line = r#"{"type":"system","usage":{"input_tokens":70000,"output_tokens":1200,"cache_read_input_tokens":45000,"cache_creation_input_tokens":5000,"max_input_tokens":200000}}"#;
        let event = find_event(line, |e| matches!(e, StreamEvent::TokenUpdate { .. }));
        match event {
            StreamEvent::TokenUpdate { usage } => {
                assert_eq!(usage.input_tokens, 70000);
                assert_eq!(usage.output_tokens, 1200);
                assert_eq!(usage.cache_read_tokens, 45000);
                assert_eq!(usage.cache_creation_tokens, 5000);
            }
            other => panic!("Expected TokenUpdate, got {:?}", other),
        }
    }

    #[test]
    fn parse_system_event_emits_both_token_and_context_updates() {
        let line = r#"{"type":"system","usage":{"input_tokens":70000,"output_tokens":1200,"max_input_tokens":200000}}"#;
        let events = parse_stream_line(line);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, StreamEvent::TokenUpdate { .. }))
        );
        assert!(
            events
                .iter()
                .any(|e| matches!(e, StreamEvent::ContextUpdate { .. }))
        );
    }

    #[test]
    fn parse_result_event_extracts_token_usage() {
        let line = r#"{"type":"result","cost_usd":1.5,"usage":{"input_tokens":50000,"output_tokens":2000,"cache_read_input_tokens":30000,"cache_creation_input_tokens":1000}}"#;
        let events = parse_stream_line(line);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, StreamEvent::TokenUpdate { .. }))
        );
        assert!(
            events
                .iter()
                .any(|e| matches!(e, StreamEvent::Completed { .. }))
        );
    }

    #[test]
    fn parse_system_event_no_tokens_no_token_update() {
        let line = r#"{"type":"system","context_pct":50.0}"#;
        let events = parse_stream_line(line);
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, StreamEvent::TokenUpdate { .. }))
        );
    }

    // --- Issue #197: Context percentage from result events ---

    #[test]
    fn parse_result_event_extracts_context_update() {
        let line = r#"{"type":"result","cost_usd":1.5,"usage":{"input_tokens":70000,"output_tokens":2000,"max_input_tokens":200000}}"#;
        let events = parse_stream_line(line);
        let ctx = match events
            .iter()
            .find(|e| matches!(e, StreamEvent::ContextUpdate { .. }))
        {
            Some(ctx) => ctx,
            None => panic!("Expected ContextUpdate from result event"),
        };
        match ctx {
            StreamEvent::ContextUpdate { context_pct } => {
                assert!((*context_pct - 0.35).abs() < 0.001);
            }
            other => panic!("Expected ContextUpdate, got {:?}", other),
        }
    }

    #[test]
    fn parse_result_event_no_max_tokens_no_context_update() {
        let line = r#"{"type":"result","cost_usd":1.0,"usage":{"input_tokens":50000,"output_tokens":1000}}"#;
        let events = parse_stream_line(line);
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, StreamEvent::ContextUpdate { .. })),
            "Should NOT produce ContextUpdate when max_input_tokens is absent"
        );
    }

    #[test]
    fn parse_result_event_zero_max_tokens_no_context_update() {
        let line = r#"{"type":"result","cost_usd":1.0,"usage":{"input_tokens":50000,"output_tokens":1000,"max_input_tokens":0}}"#;
        let events = parse_stream_line(line);
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, StreamEvent::ContextUpdate { .. })),
            "Should NOT produce ContextUpdate when max_input_tokens is 0"
        );
    }

    // --- Context percentage from assistant message.usage (cache tokens) ---

    #[test]
    fn parse_assistant_event_extracts_context_from_cache_tokens() {
        let line = r#"{"type":"assistant","message":{"type":"text","text":"hello","usage":{"input_tokens":3,"cache_read_input_tokens":50000,"cache_creation_input_tokens":10000,"output_tokens":25}}}"#;
        let events = parse_stream_line(line);
        let ctx = match events
            .iter()
            .find(|e| matches!(e, StreamEvent::ContextUpdate { .. }))
        {
            Some(ctx) => ctx,
            None => panic!("Expected ContextUpdate from assistant event with cache tokens"),
        };
        match ctx {
            StreamEvent::ContextUpdate { context_pct } => {
                // total = 3 + 50000 + 10000 = 60003, max = 200000 (default)
                assert!(
                    (*context_pct - 0.30).abs() < 0.01,
                    "expected ~30%, got {:.1}%",
                    context_pct * 100.0
                );
            }
            other => panic!("Expected ContextUpdate, got {:?}", other),
        }
    }

    #[test]
    fn parse_assistant_event_no_usage_no_context_update() {
        let line = r#"{"type":"assistant","message":{"type":"text","text":"hello"}}"#;
        let events = parse_stream_line(line);
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, StreamEvent::ContextUpdate { .. })),
            "Should NOT produce ContextUpdate without usage"
        );
    }

    #[test]
    fn parse_assistant_event_opus_model_uses_1m_max() {
        let line = r#"{"type":"assistant","message":{"model":"claude-opus-4-6","type":"text","text":"hi","usage":{"input_tokens":3,"cache_read_input_tokens":50000,"cache_creation_input_tokens":10000,"output_tokens":25}}}"#;
        let events = parse_stream_line(line);
        let ctx = match events
            .iter()
            .find(|e| matches!(e, StreamEvent::ContextUpdate { .. }))
        {
            Some(ctx) => ctx,
            None => panic!("Expected ContextUpdate from opus assistant event"),
        };
        match ctx {
            StreamEvent::ContextUpdate { context_pct } => {
                // total = 60003, max = 1_000_000 (opus)
                assert!(
                    (*context_pct - 0.06).abs() < 0.01,
                    "expected ~6% for opus (1M ctx), got {:.1}%",
                    context_pct * 100.0
                );
            }
            other => panic!("Expected ContextUpdate, got {:?}", other),
        }
    }

    // --- TokenUpdate + CostUpdate from assistant message.usage (#771) ---

    #[test]
    fn parse_assistant_event_with_usage_emits_token_update_and_cost_update() {
        // Recorded fixture: cache_creation=1_000, cache_read=5_000, input=200, output=400
        // on Sonnet 4.x → cost = 0.01185 (asserted in claude_pricing tests).
        let line = r#"{"type":"assistant","message":{"model":"claude-sonnet-4-6","type":"text","text":"hi","usage":{"input_tokens":200,"output_tokens":400,"cache_read_input_tokens":5000,"cache_creation_input_tokens":1000}}}"#;
        let events = parse_stream_line(line);

        let token_event = events
            .iter()
            .find_map(|e| match e {
                StreamEvent::TokenUpdate { usage } => Some(usage),
                _ => None,
            })
            .expect("expected TokenUpdate from assistant frame with usage");
        assert_eq!(token_event.input_tokens, 200);
        assert_eq!(token_event.output_tokens, 400);
        assert_eq!(token_event.cache_read_tokens, 5_000);
        assert_eq!(token_event.cache_creation_tokens, 1_000);

        let cost = events
            .iter()
            .find_map(|e| match e {
                StreamEvent::CostUpdate { cost_usd } => Some(*cost_usd),
                _ => None,
            })
            .expect("expected CostUpdate from assistant frame with usage");
        assert!(
            (cost - 0.011_85).abs() < 1e-9,
            "expected fixture cost 0.01185, got {cost}"
        );
    }

    #[test]
    fn parse_assistant_event_unknown_model_emits_token_update_but_no_cost_update() {
        // Unknown model → pricing returns None → no CostUpdate emitted.
        let line = r#"{"type":"assistant","message":{"model":"future-model","type":"text","text":"hi","usage":{"input_tokens":100,"output_tokens":50}}}"#;
        let events = parse_stream_line(line);

        assert!(
            events
                .iter()
                .any(|e| matches!(e, StreamEvent::TokenUpdate { .. })),
            "unknown model should still emit TokenUpdate"
        );
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, StreamEvent::CostUpdate { .. })),
            "unknown model should not emit CostUpdate (cost is unknown)"
        );
    }

    #[test]
    fn parse_assistant_event_unpriced_model_emits_unpriced_warning() {
        // #1155: Claude Code routed to z.ai reports `glm-5.3`; maestro has
        // no price for it, so the cost is unknown — flag it, never $0.00.
        let line = r#"{"type":"assistant","message":{"model":"glm-5.3","type":"text","text":"hi","usage":{"input_tokens":100,"output_tokens":50}}}"#;
        let events = parse_stream_line(line);

        let warning = events.iter().find_map(|e| match e {
            StreamEvent::Warning { code, message }
                if code == claude_pricing::UNPRICED_MODEL_CODE =>
            {
                Some(message.clone())
            }
            _ => None,
        });
        let message = warning.expect("unpriced model must emit the unpriced_model warning");
        assert!(
            message.contains("glm-5.3"),
            "warning must name the model: {message}"
        );
    }

    #[test]
    fn parse_assistant_event_priced_model_emits_no_unpriced_warning() {
        let line = r#"{"type":"assistant","message":{"model":"claude-sonnet-4-6","type":"text","text":"hi","usage":{"input_tokens":100,"output_tokens":50}}}"#;
        let events = parse_stream_line(line);
        assert!(
            !events.iter().any(|e| matches!(
                e,
                StreamEvent::Warning { code, .. } if code == claude_pricing::UNPRICED_MODEL_CODE
            )),
            "a priced model must not be flagged as unpriced"
        );
    }

    #[test]
    fn parse_assistant_event_without_usage_emits_no_token_or_cost_update() {
        let line = r#"{"type":"assistant","message":{"model":"claude-sonnet-4-6","type":"text","text":"hi"}}"#;
        let events = parse_stream_line(line);
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, StreamEvent::TokenUpdate { .. })),
            "no usage block → no TokenUpdate"
        );
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, StreamEvent::CostUpdate { .. })),
            "no usage block → no CostUpdate"
        );
    }

    #[test]
    fn model_max_tokens_opus_is_1m() {
        assert_eq!(model_max_input_tokens("claude-opus-4-6"), 1_000_000.0);
        assert_eq!(model_max_input_tokens("claude-opus-4-6[1m]"), 1_000_000.0);
    }

    #[test]
    fn model_max_tokens_sonnet_is_200k() {
        assert_eq!(model_max_input_tokens("claude-sonnet-4-6"), 200_000.0);
    }

    #[test]
    fn model_max_tokens_unknown_defaults_200k() {
        assert_eq!(model_max_input_tokens("some-future-model"), 200_000.0);
        assert_eq!(model_max_input_tokens(""), 200_000.0);
    }

    // --- Issue #542: subagent_name extraction on dispatcher tools ---

    #[test]
    fn parse_tool_use_agent_with_subagent_type_extracts_name() {
        let line = r#"{"type":"assistant","message":{"type":"tool_use","name":"Agent","input":{"subagent_type":"subagent-architect"}}}"#;
        match first_event(line) {
            StreamEvent::ToolUse {
                tool,
                subagent_name,
                ..
            } => {
                assert_eq!(tool, "Agent");
                assert_eq!(subagent_name, Some("subagent-architect".to_string()));
            }
            other => panic!("Expected ToolUse, got {:?}", other),
        }
    }

    #[test]
    fn parse_tool_use_task_with_subagent_type_extracts_name() {
        let line = r#"{"type":"assistant","message":{"type":"tool_use","name":"Task","input":{"subagent_type":"subagent-qa"}}}"#;
        match first_event(line) {
            StreamEvent::ToolUse {
                tool,
                subagent_name,
                ..
            } => {
                assert_eq!(tool, "Task");
                assert_eq!(subagent_name, Some("subagent-qa".to_string()));
            }
            other => panic!("Expected ToolUse, got {:?}", other),
        }
    }

    #[test]
    fn parse_tool_use_skill_extracts_name() {
        let line = r#"{"type":"assistant","message":{"type":"tool_use","name":"Skill","input":{"skill":"superpowers:brainstorming"}}}"#;
        match first_event(line) {
            StreamEvent::ToolUse {
                tool,
                subagent_name,
                ..
            } => {
                assert_eq!(tool, "Skill");
                assert_eq!(subagent_name, Some("superpowers:brainstorming".to_string()));
            }
            other => panic!("Expected ToolUse, got {:?}", other),
        }
    }

    #[test]
    fn parse_tool_use_agent_without_subagent_type_is_none() {
        let line = r#"{"type":"assistant","message":{"type":"tool_use","name":"Agent","input":{"prompt":"do something"}}}"#;
        match first_event(line) {
            StreamEvent::ToolUse { subagent_name, .. } => {
                assert_eq!(subagent_name, None);
            }
            other => panic!("Expected ToolUse, got {:?}", other),
        }

        // Empty-string guard: should also be treated as absent.
        let line = r#"{"type":"assistant","message":{"type":"tool_use","name":"Agent","input":{"subagent_type":""}}}"#;
        match first_event(line) {
            StreamEvent::ToolUse { subagent_name, .. } => {
                assert_eq!(subagent_name, None);
            }
            other => panic!("Expected ToolUse, got {:?}", other),
        }
    }

    #[test]
    fn parse_tool_use_read_has_no_subagent_name() {
        let line = r#"{"type":"assistant","message":{"type":"tool_use","name":"Read","input":{"file_path":"/src/main.rs"}}}"#;
        match first_event(line) {
            StreamEvent::ToolUse { subagent_name, .. } => {
                assert_eq!(subagent_name, None);
            }
            other => panic!("Expected ToolUse, got {:?}", other),
        }
    }

    #[test]
    fn parse_tool_use_skill_without_skill_field_is_none() {
        let line = r#"{"type":"assistant","message":{"type":"tool_use","name":"Skill","input":{"args":"x"}}}"#;
        match first_event(line) {
            StreamEvent::ToolUse { subagent_name, .. } => {
                assert_eq!(subagent_name, None);
            }
            other => panic!("Expected ToolUse, got {:?}", other),
        }
    }

    #[test]
    fn parse_tool_use_agent_subagent_type_strips_control_chars_and_caps_length() {
        // JSON escapes for newline (\n) and ANSI ESC (\u001b) — both control
        // chars that would otherwise corrupt the TUI activity-log render.
        let line = "{\"type\":\"assistant\",\"message\":{\"type\":\"tool_use\",\"name\":\"Agent\",\"input\":{\"subagent_type\":\"subagent-arch\\nitect\\u001b[31m\"}}}";
        match first_event(line) {
            StreamEvent::ToolUse { subagent_name, .. } => {
                let Some(name) = subagent_name else {
                    panic!("control chars must not collapse to None");
                };
                assert!(
                    !name.chars().any(char::is_control),
                    "control chars must be stripped, got {:?}",
                    name
                );
                assert!(
                    name.starts_with("subagent-architect"),
                    "stripping must preserve the visible name, got {:?}",
                    name
                );
            }
            other => panic!("Expected ToolUse, got {:?}", other),
        }

        // Length cap: input longer than 80 visible chars truncates at a
        // UTF-8 boundary.
        let oversized = "subagent-".to_string() + &"x".repeat(200);
        let line = format!(
            r#"{{"type":"assistant","message":{{"type":"tool_use","name":"Agent","input":{{"subagent_type":"{}"}}}}}}"#,
            oversized
        );
        match first_event(&line) {
            StreamEvent::ToolUse { subagent_name, .. } => {
                let Some(name) = subagent_name else {
                    panic!("oversized name should still produce Some");
                };
                assert!(
                    name.len() <= 80,
                    "name must be capped to 80, got {}",
                    name.len()
                );
            }
            other => panic!("Expected ToolUse, got {:?}", other),
        }
    }

    // ---------------------------------------------------------------
    // Issue #770 — parse_result rejects NaN/negative/non-finite cost
    // ---------------------------------------------------------------

    #[test]
    fn parse_result_null_cost_falls_back_to_zero() {
        let line = r#"{"type":"result","cost_usd":null,"duration_ms":30000}"#;
        let completed = parse_stream_line(line)
            .into_iter()
            .find(|e| matches!(e, StreamEvent::Completed { .. }))
            .expect("Completed event");
        match completed {
            StreamEvent::Completed { cost_usd } => assert_eq!(cost_usd, 0.0),
            _ => unreachable!(),
        }
    }

    #[test]
    fn parse_result_negative_cost_rejected_to_zero() {
        let line = r#"{"type":"result","cost_usd":-1.5,"duration_ms":30000}"#;
        let completed = parse_stream_line(line)
            .into_iter()
            .find(|e| matches!(e, StreamEvent::Completed { .. }))
            .expect("Completed event");
        match completed {
            StreamEvent::Completed { cost_usd } => assert_eq!(
                cost_usd, 0.0,
                "negative cost must be rejected at parser boundary"
            ),
            _ => unreachable!(),
        }
    }

    #[test]
    fn parse_result_stringified_infinity_rejected_to_zero() {
        let line = r#"{"type":"result","cost_usd":"Infinity","duration_ms":30000}"#;
        let completed = parse_stream_line(line)
            .into_iter()
            .find(|e| matches!(e, StreamEvent::Completed { .. }))
            .expect("Completed event");
        match completed {
            StreamEvent::Completed { cost_usd } => assert_eq!(cost_usd, 0.0),
            _ => unreachable!(),
        }
    }

    // ---- #846 token-count sanitization ----

    #[test]
    fn claude_parser_caps_giant_input_tokens_and_emits_warning() {
        use crate::session::types::TOKEN_COUNT_CAP;
        let line = r#"{"type":"assistant","message":{"model":"claude-sonnet-4-5","usage":{"input_tokens":999999999999,"output_tokens":1}}}"#;
        let events = parse_stream_line(line);

        let token_update = events
            .iter()
            .find_map(|e| match e {
                StreamEvent::TokenUpdate { usage } => Some(usage),
                _ => None,
            })
            .expect("TokenUpdate must be emitted");
        assert_eq!(
            token_update.input_tokens, TOKEN_COUNT_CAP,
            "input_tokens must be clamped to cap"
        );
        assert_eq!(token_update.output_tokens, 1);

        let warning = events.iter().find_map(|e| match e {
            StreamEvent::Warning { code, message } => Some((code.as_str(), message.clone())),
            _ => None,
        });
        let (code, _) = warning.expect("Warning must be emitted when capping");
        assert_eq!(code, "token_count_clamped");
    }

    #[test]
    fn claude_parser_below_cap_emits_no_warning() {
        let line = r#"{"type":"assistant","message":{"model":"claude-sonnet-4-5","usage":{"input_tokens":1000,"output_tokens":200}}}"#;
        let events = parse_stream_line(line);
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, StreamEvent::Warning { .. })),
            "no warning for in-range tokens"
        );
    }
}
