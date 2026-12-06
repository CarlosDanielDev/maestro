//! Pre-install smoke run of a downloaded binary (#1694).

use crate::updater::error::UpdateError;
use std::path::Path;
use std::process::{Child, Command, Stdio};

const SMOKE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
/// `ETXTBSY` (#1719): a child forked by another thread at the same moment
/// still holds a write fd on the new file until it execs. It clears fast.
const TEXT_FILE_BUSY: i32 = 26;
const SPAWN_RETRIES: u32 = 5;
const SPAWN_RETRY_DELAY: std::time::Duration = std::time::Duration::from_millis(20);

/// Run `<candidate> --version` and require a `maestro …` answer (#1694), so
/// an asset that cannot start (e.g. a newer glibc) never replaces the binary.
pub(crate) fn smoke_run(candidate: &Path) -> Result<(), UpdateError> {
    smoke_run_with(candidate, Command::spawn)
}

/// `smoke_run` with the spawn step injected, so tests can fake spawn errors.
fn smoke_run_with(
    candidate: &Path,
    mut spawn: impl FnMut(&mut Command) -> std::io::Result<Child>,
) -> Result<(), UpdateError> {
    let fail = |reason: String| UpdateError::SmokeTestFailed { reason };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Owner-only exec: the world-exec bit waits for `finalize_target`.
        std::fs::set_permissions(candidate, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| fail(format!("chmod candidate: {e}")))?;
    }
    let mut cmd = Command::new(candidate);
    cmd.arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut retries = 0;
    let mut child = loop {
        match spawn(&mut cmd) {
            Err(e) if e.raw_os_error() == Some(TEXT_FILE_BUSY) && retries < SPAWN_RETRIES => {
                retries += 1;
                std::thread::sleep(SPAWN_RETRY_DELAY);
            }
            other => break other.map_err(|e| fail(e.to_string()))?,
        }
    };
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
    use super::smoke_run_with;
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

    #[cfg(unix)]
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

    #[cfg(unix)]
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

    #[cfg(unix)]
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

    fn etxtbsy() -> std::io::Error {
        std::io::Error::from_raw_os_error(26)
    }

    #[cfg(unix)]
    #[test]
    fn updater_smoke_retries_text_file_busy_then_succeeds() {
        let dir = tempdir().expect("tempdir");
        let candidate = dir.path().join("maestro");
        std::fs::write(&candidate, b"#!/bin/sh\necho \"maestro 9.9.9\"\n").expect("write");
        let mut calls = 0;

        let result = smoke_run_with(&candidate, |cmd| {
            calls += 1;
            if calls <= 2 {
                Err(etxtbsy())
            } else {
                cmd.spawn()
            }
        });

        assert!(result.is_ok(), "expected Ok, got: {result:?}");
        // The real spawn on call 3 can itself hit ETXTBSY and be retried.
        assert!(calls >= 3, "expected at least 3 spawn calls, got {calls}");
    }

    #[test]
    fn updater_smoke_gives_up_after_five_text_file_busy_retries() {
        let dir = tempdir().expect("tempdir");
        let candidate = dir.path().join("maestro");
        std::fs::write(&candidate, b"unused").expect("write");
        let mut calls = 0;

        let result = smoke_run_with(&candidate, |_| {
            calls += 1;
            Err(etxtbsy())
        });

        assert!(
            matches!(result, Err(UpdateError::SmokeTestFailed { .. })),
            "expected SmokeTestFailed, got: {result:?}"
        );
        assert_eq!(calls, 6, "one try plus five retries");
    }

    #[test]
    fn updater_smoke_does_not_retry_other_spawn_errors() {
        let dir = tempdir().expect("tempdir");
        let candidate = dir.path().join("maestro");
        std::fs::write(&candidate, b"unused").expect("write");
        let mut calls = 0;

        let result = smoke_run_with(&candidate, |_| {
            calls += 1;
            Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
        });

        assert!(
            matches!(result, Err(UpdateError::SmokeTestFailed { .. })),
            "expected SmokeTestFailed, got: {result:?}"
        );
        assert_eq!(calls, 1);
    }
}
