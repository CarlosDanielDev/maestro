use crate::session::logger::{LogSummary, SessionLogger};
use crate::util::sanitize::{sanitize_log, strip_ansi};
use std::io::Write;

pub fn cmd_logs(session: Option<String>, export: Option<String>) -> anyhow::Result<()> {
    let logger = SessionLogger::new(SessionLogger::default_dir());
    run(&logger, session, export, &mut std::io::stdout().lock())
}

fn run(
    logger: &SessionLogger,
    session: Option<String>,
    export: Option<String>,
    out: &mut impl Write,
) -> anyhow::Result<()> {
    if let Some(query) = session {
        let session_id = resolve_session(logger, &query)?;
        let content = logger.read_log(session_id)?;

        if export.as_deref() == Some("json") {
            let json = serde_json::json!({
                "session_id": session_id.to_string(),
                "lines": export_lines(&content),
            });
            writeln!(out, "{}", serde_json::to_string_pretty(&json)?)?;
        } else {
            writeln!(out, "{}", render_log(&content))?;
        }
    } else {
        let logs = uuid_logs(logger)?;
        if logs.is_empty() {
            writeln!(out, "No session logs found.")?;
            return Ok(());
        }

        if export.as_deref() == Some("json") {
            let entries: Vec<serde_json::Value> = logs
                .iter()
                .map(|l| {
                    serde_json::json!({
                        "session_id": l.session_id,
                        "size_bytes": l.size_bytes,
                        "path": l.path.display().to_string(),
                    })
                })
                .collect();
            writeln!(out, "{}", serde_json::to_string_pretty(&entries)?)?;
        } else {
            writeln!(out, "{:<40} {:>10}", "Session ID", "Size")?;
            writeln!(out, "{}", "-".repeat(52))?;
            for log in &logs {
                writeln!(
                    out,
                    "{:<40} {:>10}",
                    log.session_id,
                    format_bytes(log.size_bytes)
                )?;
            }
            writeln!(out, "\n{} log(s) found.", logs.len())?;
        }
    }
    Ok(())
}

/// Strips ANSI/OSC escapes and C0 controls (except LF) from a persisted log
/// before it reaches the user's terminal. Logs keep raw agent output, so an
/// OSC 52 or cursor sequence would otherwise replay on `maestro logs` (#1043).
/// Tabs and CR are dropped too. Each line then goes through `sanitize_log`
/// so bidi and zero-width controls cannot reorder what the user sees (#1680);
/// it runs per line because it would also turn LF into a space.
fn render_log(content: &str) -> String {
    strip_ansi(content)
        .split('\n')
        .map(sanitize_log)
        .collect::<Vec<_>>()
        .join("\n")
}

/// JSON export lines: escapes stay as text (serde escapes C0), but every
/// control, bidi and zero-width char becomes a space, as in `render_log`.
fn export_lines(content: &str) -> Vec<String> {
    content.lines().map(sanitize_log).collect()
}

/// Logs named `<uuid>.log` only. A cloned repo can commit any file name under
/// `.maestro/logs`, and the name is printed as the session id, so a name with
/// escape bytes would reach the terminal (#1043, #1679).
fn uuid_logs(logger: &SessionLogger) -> anyhow::Result<Vec<LogSummary>> {
    let mut logs = logger.list_logs()?;
    logs.retain(|l| l.session_id.parse::<uuid::Uuid>().is_ok());
    Ok(logs)
}

/// Accepts a full session UUID or a unique prefix of a listed log's id, so
/// any id `maestro logs` prints can be passed back to `--session` (#1679).
fn resolve_session(logger: &SessionLogger, query: &str) -> anyhow::Result<uuid::Uuid> {
    if let Ok(id) = query.parse() {
        return Ok(id);
    }
    let prefix = query.to_ascii_lowercase();
    let logs = uuid_logs(logger)?;
    let mut matches = logs.iter().filter(|l| l.session_id.starts_with(&prefix));
    match (matches.next(), matches.next()) {
        (Some(log), None) => log
            .session_id
            .parse()
            .map_err(|_| anyhow::anyhow!("Invalid session ID: {}", log.session_id)),
        (Some(_), Some(_)) => {
            anyhow::bail!("Session ID prefix {query} is ambiguous; add more characters")
        }
        _ => anyhow::bail!("No session log matches: {query}"),
    }
}

fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{}B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1}KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1}MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OSC52_AND_CSI: &str = "[12:00:00] ASSISTANT: hello \x1b]52;c;ZXZpbA==\x07world\n\
                                 [12:00:01] UNKNOWN: \x1b[2J\x1b[31mred\x1b[0m done\n";

    #[test]
    fn render_log_strips_osc52_and_csi_escapes() {
        let out = render_log(OSC52_AND_CSI);
        assert!(!out.contains('\x1b'), "ESC byte leaked: {out:?}");
        assert!(!out.contains('\x07'), "BEL byte leaked: {out:?}");
    }

    #[test]
    fn render_log_keeps_plain_text_and_newlines() {
        let out = render_log(OSC52_AND_CSI);
        assert!(out.contains("[12:00:00] ASSISTANT: hello world"), "{out:?}");
        assert!(out.contains("[12:00:01] UNKNOWN: red done"), "{out:?}");
        assert_eq!(out.lines().count(), 2);
    }

    #[test]
    fn render_log_plain_log_unchanged() {
        let plain = "[12:00:00] ASSISTANT: plain text\n[12:00:01] DONE\n";
        assert_eq!(render_log(plain), plain);
    }

    const ID_A: &str = "11111111-2222-4333-8444-555555555555";
    const ID_B: &str = "11112222-2222-4333-8444-555555555555";

    fn logger_with_two_logs() -> (tempfile::TempDir, SessionLogger) {
        let dir = tempfile::tempdir().unwrap();
        for id in [ID_A, ID_B] {
            std::fs::write(
                dir.path().join(format!("{id}.log")),
                format!("log of {id}\n"),
            )
            .unwrap();
        }
        let logger = SessionLogger::new(dir.path().to_path_buf());
        (dir, logger)
    }

    fn run_to_string(
        logger: &SessionLogger,
        session: Option<&str>,
        export: Option<&str>,
    ) -> anyhow::Result<String> {
        let mut out = Vec::new();
        run(
            logger,
            session.map(str::to_string),
            export.map(str::to_string),
            &mut out,
        )?;
        Ok(String::from_utf8(out).unwrap())
    }

    #[test]
    fn logs_session_prefix_resolves() {
        let (_dir, logger) = logger_with_two_logs();
        let out = run_to_string(&logger, Some("11111111"), None).unwrap();
        assert!(out.contains(&format!("log of {ID_A}")), "{out:?}");

        let err = run_to_string(&logger, Some("1111"), None).unwrap_err();
        assert!(err.to_string().contains("ambiguous"), "{err}");

        assert!(run_to_string(&logger, Some("ffff"), None).is_err());
        assert!(run_to_string(&logger, Some(""), None).is_err());
    }

    #[test]
    fn logs_list_ids_roundtrip() {
        let (_dir, logger) = logger_with_two_logs();
        let listing = run_to_string(&logger, None, None).unwrap();
        let ids: Vec<&str> = listing
            .lines()
            .skip(2)
            .take_while(|l| !l.is_empty())
            .map(|l| l.split_whitespace().next().unwrap())
            .collect();
        assert_eq!(ids.len(), 2, "{listing:?}");
        for (id, want) in ids.iter().zip([ID_A, ID_B]) {
            let out = run_to_string(&logger, Some(id), None).unwrap();
            assert!(out.contains(&format!("log of {want}")), "{id}: {out:?}");
        }
    }

    #[test]
    fn logs_skip_non_uuid_log_names() {
        let (dir, logger) = logger_with_two_logs();
        std::fs::write(dir.path().join("\x1b]52;c;ZXZpbA==\x07.log"), "x").unwrap();
        for export in [None, Some("json")] {
            let out = run_to_string(&logger, None, export).unwrap();
            assert!(!out.contains("\x1b"), "ESC leaked: {out:?}");
            assert!(out.contains(ID_A) && out.contains(ID_B), "{out:?}");
        }
    }

    #[test]
    fn logs_export_json_real_id() {
        let (_dir, logger) = logger_with_two_logs();
        let list: serde_json::Value =
            serde_json::from_str(&run_to_string(&logger, None, Some("json")).unwrap()).unwrap();
        assert_eq!(list[0]["session_id"], ID_A);
        assert_eq!(list[1]["session_id"], ID_B);

        let one: serde_json::Value =
            serde_json::from_str(&run_to_string(&logger, Some("11112222"), Some("json")).unwrap())
                .unwrap();
        assert_eq!(one["session_id"], ID_B);
    }

    const BIDI_LINE: &str = "line1 \u{202E}evil\u{202C} zw:a\u{200B}b end\nline2\n";

    fn assert_no_bidi(s: &str) {
        for c in ['\u{202E}', '\u{202C}', '\u{200B}'] {
            assert!(!s.contains(c), "{:?} leaked: {s:?}", c);
        }
    }

    #[test]
    fn logs_render_strips_bidi_controls() {
        let out = render_log(BIDI_LINE);
        assert_no_bidi(&out);
        assert_eq!(out, "line1  evil  zw:a b end\nline2\n");
    }

    #[test]
    fn logs_export_json_strips_bidi_controls() {
        let lines = export_lines(BIDI_LINE);
        for line in &lines {
            assert_no_bidi(line);
        }
        assert_eq!(lines, ["line1  evil  zw:a b end", "line2"]);
    }
}
