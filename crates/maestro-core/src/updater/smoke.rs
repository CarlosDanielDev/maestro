//! Pre-install smoke run of a downloaded binary (#1694).

use crate::updater::error::UpdateError;
use std::path::Path;

const SMOKE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// Run `<candidate> --version` and require a `maestro …` answer (#1694), so
/// an asset that cannot start (e.g. a newer glibc) never replaces the binary.
pub(crate) fn smoke_run(candidate: &Path) -> Result<(), UpdateError> {
    use std::process::{Command, Stdio};

    let fail = |reason: String| UpdateError::SmokeTestFailed { reason };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Owner-only exec: the world-exec bit waits for `finalize_target`.
        std::fs::set_permissions(candidate, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| fail(format!("chmod candidate: {e}")))?;
    }
    let mut child = Command::new(candidate)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| fail(e.to_string()))?;
    // ponytail: poll every 50 ms; `--version` exits at once on a good binary.
    let deadline = std::time::Instant::now() + SMOKE_TIMEOUT;
    while child.try_wait().map_err(|e| fail(e.to_string()))?.is_none() {
        if std::time::Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(fail(format!(
                "no answer to --version after {SMOKE_TIMEOUT:?}"
            )));
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let out = child.wait_with_output().map_err(|e| fail(e.to_string()))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    if out.status.success() && stdout.trim_start().starts_with("maestro") {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    let first_line = stderr
        .lines()
        .chain(stdout.lines())
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("no output");
    Err(fail(format!("{} ({})", first_line, out.status)))
}

#[cfg(test)]
mod tests {
    use crate::updater::error::UpdateError;
    use crate::updater::replace::{AtomicBinaryReplacer, BinaryReplacer};
    use std::path::Path;
    use tempfile::tempdir;

    fn names_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .expect("readdir")
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn updater_smoke_runs_new_binary() {
        let dir = tempdir().expect("tempdir");
        let dest = dir.path().join("maestro");
        std::fs::write(&dest, b"old binary").expect("write original");
        let argv = dir.path().join("argv");
        let script = format!(
            "#!/bin/sh\necho \"$@\" > '{}'\necho \"maestro 9.9.9\"\n",
            argv.display()
        );

        AtomicBinaryReplacer::new()
            .replace(&dest, script.as_bytes())
            .expect("replace ok");

        let args = std::fs::read_to_string(&argv).expect("candidate was never run");
        assert_eq!(args.trim(), "--version");
    }

    #[test]
    fn updater_smoke_rejects_unexpected_version_output() {
        let dir = tempdir().expect("tempdir");
        let dest = dir.path().join("maestro");
        std::fs::write(&dest, b"old binary").expect("write original");

        let result = AtomicBinaryReplacer::new().replace(&dest, b"#!/bin/sh\necho hello\n");

        assert!(
            matches!(result, Err(UpdateError::SmokeTestFailed { .. })),
            "expected SmokeTestFailed, got: {result:?}"
        );
        assert_eq!(std::fs::read(&dest).expect("read dest"), b"old binary");
    }

    #[test]
    fn updater_failed_smoke_keeps_old_binary() {
        let dir = tempdir().expect("tempdir");
        let dest = dir.path().join("maestro");
        std::fs::write(&dest, b"old binary").expect("write original");
        let broken = b"#!/bin/sh\necho \"maestro: version 'GLIBC_2.43' not found\" >&2\necho \"second line\" >&2\nexit 1\n";

        let result = AtomicBinaryReplacer::new().replace(&dest, broken);

        match result {
            Err(UpdateError::SmokeTestFailed { reason }) => {
                assert!(reason.contains("GLIBC_2.43"), "reason: {reason}");
                assert!(
                    !reason.contains('\n'),
                    "reason must be one line: {reason:?}"
                );
            }
            other => panic!("expected SmokeTestFailed, got: {other:?}"),
        }
        assert_eq!(std::fs::read(&dest).expect("read dest"), b"old binary");
        assert_eq!(names_in(dir.path()), vec!["maestro".to_string()]);
    }
}
