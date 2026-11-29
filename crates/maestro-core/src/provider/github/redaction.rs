//! Scrub credentials from `gh` stderr/stdout before they reach error
//! messages, activity logs, or `maestro-state.json`.
//!
//! Lives in its own module so that lower layers (`types.rs`, anything
//! that rehydrates persisted state) can call it without depending on
//! the higher-layer `client.rs`. The redaction is gh-specific so it
//! belongs under `provider/github`, not `util`.

use std::sync::OnceLock;

/// Substitute `[REDACTED]` for any of:
/// - `Authorization: Bearer <token>` / `Authorization: token <token>`
///   (gh emits these when the user enables `GH_DEBUG=api`)
/// - bare `Bearer <token>` values (JWT/OAuth style)
/// - GitHub token prefixes: `ghp_`, `gho_`, `ghs_`, `ghu_`, `ghr_`,
///   and `github_pat_<v2>`
/// - Anthropic/OpenAI-style keys: `sk-` followed by 20+ key characters
///   (covers `sk-ant-…`, `sk-proj-…`, legacy `sk-…`)
/// - AWS access keys: `AKIA…` / `ASIA…` + 16 uppercase alphanumerics
/// - npm CLI tokens: `npm_` + 36 alphanumerics
///
/// `KEY=value` lines whose key names look secret keep the key name and
/// lose the value. The same goes for colon-separated values (a colon
/// plus optional space or tab: YAML `password: x`, JSON
/// `"api_key": "x"`, HTTP headers `X-Api-Key: x` — #1576); a name may
/// carry a closing single or double quote (JSON/YAML quoted names),
/// and an unquoted colon value masks through end of line (header
/// values can contain spaces) but cannot begin with `:` — so the
/// first colon of a Rust `::` path never opens a mask and cargo test
/// names and panic locations stay readable (#1576 round 2; the
/// second `:` of `::` is unreachable as a separator because the
/// separator must abut the name and the name class has no `:`).
/// A name qualifies when one of KEY(S),
/// TOKEN(S),
/// SECRET(S), PASSWORD(S), PASSWD(S), CREDENTIAL(S) or AUTH(S) appears
/// with any name characters before it (no underscore required, and the
/// name may start with `_` or a digit, so `APIKEY=`, `apikey=`,
/// `dbpassword=`, `:_authToken=` and `2FA_SECRET=` all match), and is
/// followed only by a `_`-run, digits, or the `=` (case-insensitive, so
/// `GITHUB_TOKEN=`, `db_password=` and lowercase `apikey=` all match,
/// while `AUTHOR=`, `KEYBOARD=` and `TOKENIZER=` stay readable). The
/// boundary is intentionally loose: `monkey=` and `hockey=` lose their
/// values too — accepted over-masking; a leak beats a false positive
/// (#1445 round 4).
/// The value may be bare, single- or double-quoted; a quoted value
/// masks through its closing quote (escaped quotes included) or
/// through end of line when the quote never closes.
pub fn redact_secrets(s: &str) -> String {
    static NAMED_VALUE: OnceLock<regex::Regex> = OnceLock::new();
    static TOKEN: OnceLock<regex::Regex> = OnceLock::new();
    let named_value = NAMED_VALUE.get_or_init(|| {
        regex::Regex::new(
            r#"\b((?:[A-Za-z0-9_][A-Za-z0-9_]*?)?(?i:KEYS?|TOKENS?|SECRETS?|PASSWORDS?|PASSWDS?|CREDENTIALS?|AUTHS?)(?:_[A-Za-z0-9_]*|[0-9]+)?["']?)(?:(=)(?:"(?:[^"\\\n]|\\.?)*(?:"|(?m:$))|'(?:[^'\\\n]|\\.?)*(?:'|(?m:$))|\S+)|(:[ \t]?)(?:"(?:[^"\\\n]|\\.?)*(?:"|(?m:$))|'(?:[^'\\\n]|\\.?)*(?:'|(?m:$))|[^\n:].*))"#,
        )
        .unwrap()
    });
    let token = TOKEN.get_or_init(|| {
        regex::Regex::new(
            r"(?i)(?:authorization:\s*(?:bearer|token)\s+\S+|bearer\s+[A-Za-z0-9._~+/=-]{16,}|gh[oprsu]_[A-Za-z0-9]+|github_pat_[A-Za-z0-9_]+|\bsk-[A-Za-z0-9_-]{20,}|\b(?:AKIA|ASIA)[0-9A-Z]{16}|\bnpm_[A-Za-z0-9]{36})",
        )
        .unwrap()
    });
    let named_masked = named_value.replace_all(s, "${1}${2}${3}[REDACTED]");
    token.replace_all(&named_masked, "[REDACTED]").into_owned()
}

#[cfg(test)]
mod tests;
