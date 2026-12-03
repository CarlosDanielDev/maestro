//! #1610: the real Network diagnostics probe. One `gh api rate_limit`
//! call (the endpoint does not count against the rate limit), timed.
//! It blocks, so the app runs it on the blocking pool, never on the
//! draw path. Tests cover only `reading_from`, the mapping from one
//! `gh` run to a result, so no test touches the network.

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::{Auth, NetworkProbe, ProbeReading, ProbeResult, Reach};
use crate::provider::github::transport::{is_auth_error, redact_secrets};

/// Past this, GitHub counts as not reached and the child is killed, so
/// no stuck `gh` is left on the blocking pool.
const GH_PROBE_TIMEOUT: Duration = Duration::from_secs(10);

/// The probe the app runs outside tests.
pub struct GhProbe;

impl NetworkProbe for GhProbe {
    fn measure(&self) -> ProbeResult {
        reading_from(run_gh_api_rate_limit())
    }
}

fn run_gh_api_rate_limit() -> GhRun {
    let started = Instant::now();
    let mut child = match Command::new("gh")
        .args(["api", "rate_limit"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(e) => return GhRun::NotStarted(e.to_string()),
    };
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let elapsed = started.elapsed();
                let mut stderr = String::new();
                if let Some(mut pipe) = child.stderr.take() {
                    let _ = pipe.read_to_string(&mut stderr);
                }
                return GhRun::Exited {
                    success: status.success(),
                    stderr,
                    elapsed,
                };
            }
            Ok(None) if started.elapsed() < GH_PROBE_TIMEOUT => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return GhRun::TimedOut;
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return GhRun::WaitFailed(e.to_string());
            }
        }
    }
}

/// How one `gh` run ended.
pub(crate) enum GhRun {
    Exited {
        success: bool,
        stderr: String,
        elapsed: Duration,
    },
    TimedOut,
    NotStarted(String),
    /// Waiting on the child failed locally; GitHub was never asked.
    WaitFailed(String),
}

/// Maps one `gh` run to what it measured. Only a run that got an answer
/// carries a latency; a failure carries a one-line reason instead.
pub(crate) fn reading_from(run: GhRun) -> ProbeResult {
    match run {
        GhRun::Exited {
            success: true,
            elapsed,
            ..
        } => Ok(ProbeReading {
            reach: Some(Reach::Reached),
            latency: Some(elapsed),
            auth: Auth::SignedIn,
        }),
        GhRun::Exited { stderr, .. } if is_auth_error(&stderr) => Ok(ProbeReading {
            reach: None,
            latency: None,
            auth: Auth::NotSignedIn,
        }),
        GhRun::Exited { stderr, .. } => {
            let stderr = redact_secrets(&stderr);
            match stderr.lines().map(str::trim).find(|l| !l.is_empty()) {
                Some(line) => Err(format!("gh failed: {line}")),
                None => Err("gh failed with no message".into()),
            }
        }
        GhRun::TimedOut => Ok(ProbeReading {
            reach: Some(Reach::NotReached),
            latency: None,
            auth: Auth::Unknown,
        }),
        GhRun::NotStarted(reason) => Err(format!("gh could not start: {reason}")),
        GhRun::WaitFailed(reason) => Err(format!("gh wait failed: {reason}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exited(success: bool, stderr: &str) -> GhRun {
        GhRun::Exited {
            success,
            stderr: stderr.into(),
            elapsed: Duration::from_millis(120),
        }
    }

    #[test]
    fn success_is_reached_signed_in_with_latency() {
        assert_eq!(
            reading_from(exited(true, "")),
            Ok(ProbeReading {
                reach: Some(Reach::Reached),
                latency: Some(Duration::from_millis(120)),
                auth: Auth::SignedIn,
            })
        );
    }

    #[test]
    fn auth_error_is_not_signed_in_and_measures_nothing_else() {
        assert_eq!(
            reading_from(exited(
                false,
                "To get started with GitHub CLI, please run:  gh auth login"
            )),
            Ok(ProbeReading {
                reach: None,
                latency: None,
                auth: Auth::NotSignedIn,
            })
        );
    }

    #[test]
    fn timeout_is_not_reached_without_latency() {
        assert_eq!(
            reading_from(GhRun::TimedOut),
            Ok(ProbeReading {
                reach: Some(Reach::NotReached),
                latency: None,
                auth: Auth::Unknown,
            })
        );
    }

    #[test]
    fn other_failure_is_the_first_stderr_line() {
        assert_eq!(
            reading_from(exited(
                false,
                "error connecting to api.github.com\ncheck your internet"
            )),
            Err("gh failed: error connecting to api.github.com".into())
        );
    }

    #[test]
    fn failure_with_empty_stderr_still_has_a_reason() {
        assert_eq!(
            reading_from(exited(false, "  ")),
            Err("gh failed with no message".into())
        );
    }

    #[test]
    fn gh_missing_is_a_failure_with_reason() {
        assert_eq!(
            reading_from(GhRun::NotStarted("No such file or directory".into())),
            Err("gh could not start: No such file or directory".into())
        );
    }

    #[test]
    fn probe_wait_error_is_not_measured() {
        assert_eq!(
            reading_from(GhRun::WaitFailed("Interrupted system call".into())),
            Err("gh wait failed: Interrupted system call".into())
        );
    }
}
