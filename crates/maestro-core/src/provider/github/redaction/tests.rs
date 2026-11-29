//! Tests for `redact_secrets`. Split out of `redaction.rs` to honor
//! the 400-line file cap (#1576).

use super::*;

#[test]
fn redacts_bearer_token() {
    let out = redact_secrets("Authorization: Bearer ghp_realtoken1234567890ABCDEFGH");
    assert!(!out.contains("ghp_realtoken1234567890ABCDEFGH"));
    assert!(out.contains("[REDACTED]"));
}

#[test]
fn redacts_pat_v2() {
    let out = redact_secrets("oops github_pat_11ABCDEFG_xxxxxxxxxxx leaked");
    assert!(!out.contains("github_pat_11ABCDEFG_xxxxxxxxxxx"));
}

#[test]
fn passes_through_clean_text() {
    let out = redact_secrets("plain error message with no secrets");
    assert_eq!(out, "plain error message with no secrets");
}

/// Table test for the shapes gate output actually leaks: LLM provider
/// keys, AWS access keys, bare `Bearer` tokens, and `KEY=value` lines
/// whose key names look secret (#1445).
#[test]
fn redact_secrets_common_shapes() {
    let cases = [
        (
            "anthropic key",
            "key sk-ant-api03-1234abcdefABCDEF-ghijklmnopq broke",
            "sk-ant-api03-1234abcdefABCDEF-ghijklmnopq",
            "[REDACTED]",
        ),
        (
            "openai key",
            "key sk-4fGh8iJk9Lm0nOp1qRs2tUv3wXyZ4aB5cD6eF7gH8iJk9Lm0 broke",
            "sk-4fGh8iJk9Lm0nOp1qRs2tUv3wXyZ4aB5cD6eF7gH8iJk9Lm0",
            "[REDACTED]",
        ),
        (
            "openai project key",
            "key sk-proj-3xYz9AbC2dEf1GhI5jKl6mNo7pQr8sTu broke",
            "sk-proj-3xYz9AbC2dEf1GhI5jKl6mNo7pQr8sTu",
            "[REDACTED]",
        ),
        (
            "aws access key",
            "key AKIAIOSFODNN7EXAMPLE in logs",
            "AKIAIOSFODNN7EXAMPLE",
            "[REDACTED]",
        ),
        (
            "aws temp key",
            "key ASIAQRSTUVWXYZ123456 in logs",
            "ASIAQRSTUVWXYZ123456",
            "[REDACTED]",
        ),
        (
            "bearer token",
            "Bearer eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dBjftJeZ4CVP",
            "eyJhbGciOiJIUzI1NiJ9",
            "[REDACTED]",
        ),
        (
            "env api key",
            "ANTHROPIC_API_KEY=sk-ant-api03-1234abcdefABCDEF-ghijklmnopq",
            "sk-ant-api03-1234abcdefABCDEF-ghijklmnopq",
            "ANTHROPIC_API_KEY=[REDACTED]",
        ),
        (
            "env aws secret",
            "AWS_SECRET_ACCESS_KEY=wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            "AWS_SECRET_ACCESS_KEY=[REDACTED]",
        ),
        (
            "env token",
            "GITHUB_TOKEN=ghs_somevalue123456",
            "ghs_somevalue123456",
            "GITHUB_TOKEN=[REDACTED]",
        ),
        (
            "env password",
            "DATABASE_PASSWORD=hunter2",
            "hunter2",
            "DATABASE_PASSWORD=[REDACTED]",
        ),
    ];
    for (label, input, secret, masked) in cases {
        let out = redact_secrets(input);
        assert!(!out.contains(secret), "{label}: secret survived: {out}");
        assert!(out.contains(masked), "{label}: expected {masked} in {out}");
    }
}

/// Cargo output full of hashes and SHAs must pass through untouched —
/// the new shapes must not over-mask (#1445).
#[test]
fn redact_secrets_keeps_plain_cargo_output() {
    let cargo = "\
   Compiling maestro-core v0.1.0 (/Users/carlos/projects/maestro-1445/crates/maestro-core)
warning: unused variable: `paddle`
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.42s
rustc 1.89.0 (dead00beef 2025-06-14)
commit 5f2a9c1d3e7b8a90f4e2d6c8b1a3f5e7d9c0b2a4
short a1b2c3d, 12 of 384 checks passed
";
    assert_eq!(redact_secrets(cargo), cargo);
}

/// Quoted values with spaces, and lowercase names — underscored or
/// concatenated — must be fully masked (#1445 rounds 2 and 4).
#[test]
fn redacts_quoted_values_and_lowercase_names() {
    let cases = [
        (
            "single-quoted with spaces",
            "PASSWORD='my secret pass'",
            "my secret pass",
            "PASSWORD=[REDACTED]",
        ),
        (
            "double-quoted with spaces",
            "SECRET_KEY=\"two words here\"",
            "two words here",
            "SECRET_KEY=[REDACTED]",
        ),
        (
            "lowercase .env name",
            "db_password=hunter2",
            "hunter2",
            "db_password=[REDACTED]",
        ),
        (
            "lowercase api key",
            "api_key=abc123def",
            "abc123def",
            "api_key=[REDACTED]",
        ),
        (
            "lowercase quoted with spaces",
            "db_password='two words'",
            "two words",
            "db_password=[REDACTED]",
        ),
        (
            "lowercase concatenated api key",
            "apikey=abc123def",
            "abc123def",
            "apikey=[REDACTED]",
        ),
        (
            "lowercase concatenated token",
            "authtoken=xyz",
            "xyz",
            "authtoken=[REDACTED]",
        ),
        (
            "lowercase concatenated password",
            "dbpassword=hunter2",
            "hunter2",
            "dbpassword=[REDACTED]",
        ),
    ];
    for (label, input, _secret, masked) in cases {
        let out = redact_secrets(input);
        // Exact equality: a partial mask (e.g. `\S+` stopping at the
        // first space) must fail, not just a full leak.
        assert_eq!(out, masked, "{label}: expected {masked}, got {out}");
    }
}

/// Look-alikes of the new shapes must stay readable (#1445 rounds
/// 2–4): short `sk-` words, bare `bearer` in prose, names whose
/// keyword is followed by bare letters before the `=`, and
/// lowercase words starting with `asia` (the AWS branch is
/// case-insensitive and needs 16 key characters after the prefix,
/// so a 19-char word stays readable). `monkey=`/`hockey=` are NOT
/// here: their values are masked too — accepted over-masking
/// (#1445 round 4, safe side).
#[test]
fn redact_secrets_keeps_lookalikes() {
    let lookalikes = "\
sk-test is a local fake key
bearer authentication required
AUTHOR=carlos
CARGO_PKG_AUTHORS=Carlos Daniel <carlos@example.com>
KEYBOARD=us
TOKENIZER=qwen
asianfoodmarket street food
asianstreetfoodfair saturday
";
    assert_eq!(redact_secrets(lookalikes), lookalikes);
}

/// The bare-`Bearer` floor is 16 characters: 15 chars stay readable,
/// 16 get masked (#1445 round 2).
#[test]
fn bare_bearer_floor_is_sixteen_chars() {
    let kept = redact_secrets("Bearer AbCdEf123456789");
    assert_eq!(kept, "Bearer AbCdEf123456789");
    let masked = redact_secrets("Bearer AbCdEf1234567890");
    assert!(!masked.contains("AbCdEf1234567890"));
    assert!(masked.contains("[REDACTED]"));
}

/// Digit suffixes after the keyword are still secret-looking
/// (`PASSWORD1=`), and a value that opens with a quote masks through
/// its closing quote — escaped quotes included — or through end of
/// line when the quote never closes (#1445 round 2).
#[test]
fn redacts_digit_suffixes_and_open_ended_quotes() {
    let cases = [
        ("digit suffix", "PASSWORD1=hunter2", "PASSWORD1=[REDACTED]"),
        (
            "escaped quote inside value",
            "API_KEY=\"a\\\"b\" rest",
            "API_KEY=[REDACTED] rest",
        ),
        (
            "unterminated quote",
            "SECRET='two open words",
            "SECRET=[REDACTED]",
        ),
    ];
    for (label, input, masked) in cases {
        let out = redact_secrets(input);
        assert_eq!(out, masked, "{label}: expected {masked}, got {out}");
    }
}

/// A quoted value with a space whose line ends in a lone backslash
/// (shell line-continuation style) must still mask through end of
/// line — the escape part must consume a trailing backslash instead
/// of failing the whole quoted branch and falling back to `\S+`
/// (#1445 round 3).
#[test]
fn redacts_unclosed_quote_with_trailing_backslash() {
    let cases = [
        (
            "double-quoted trailing backslash",
            "SECRET_KEY=\"two words\\",
            "SECRET_KEY=[REDACTED]",
        ),
        (
            "single-quoted trailing backslash",
            "SECRET='two words\\",
            "SECRET=[REDACTED]",
        ),
    ];
    for (label, input, masked) in cases {
        let out = redact_secrets(input);
        assert_eq!(out, masked, "{label}: expected {masked}, got {out}");
    }
}

/// Uppercase concatenated names (`APIKEY=`, `MYTOKEN=`,
/// `DBPASSWORD=`) are secret-looking too: the prefix may be an
/// uppercase run even without an underscore (#1445 round 3).
#[test]
fn redacts_uppercase_concatenated_names() {
    let cases = [
        (
            "concatenated api key",
            "APIKEY=hunter2",
            "APIKEY=[REDACTED]",
        ),
        ("concatenated token", "MYTOKEN=abc", "MYTOKEN=[REDACTED]"),
        (
            "concatenated db password",
            "DBPASSWORD=x",
            "DBPASSWORD=[REDACTED]",
        ),
    ];
    for (label, input, masked) in cases {
        let out = redact_secrets(input);
        assert_eq!(out, masked, "{label}: expected {masked}, got {out}");
    }
}

/// Plural keyword names (`SECRETS=`, `KEYS=`, `PASSWORDS=`) are
/// still secret-looking and keep their values out of logs
/// (#1445 round 2).
#[test]
fn redacts_plural_keyword_names() {
    let cases = [
        ("plural secrets", "SECRETS=x", "SECRETS=[REDACTED]"),
        ("plural keys", "KEYS=x", "KEYS=[REDACTED]"),
        ("plural passwords", "PASSWORDS=x", "PASSWORDS=[REDACTED]"),
    ];
    for (label, input, masked) in cases {
        let out = redact_secrets(input);
        assert_eq!(out, masked, "{label}: expected {masked}, got {out}");
    }
}

/// Names starting with `_` or a digit must mask too: `_` is a word
/// character, so `\b` never lands before the keyword inside
/// `_authToken` (an `.npmrc` line), and the prefix used to require
/// a leading letter (#1445 round 5).
#[test]
fn redacts_names_starting_with_underscore_or_digit() {
    let cases = [
        (
            "npmrc auth token",
            "//registry.npmjs.org/:_authToken=npm_abcdefghijklmnop1234",
            "//registry.npmjs.org/:_authToken=[REDACTED]",
        ),
        ("leading underscore", "_TOKEN=x", "_TOKEN=[REDACTED]"),
        ("double underscore", "__SECRET=x", "__SECRET=[REDACTED]"),
        ("leading digit", "2FA_SECRET=x", "2FA_SECRET=[REDACTED]"),
    ];
    for (label, input, masked) in cases {
        let out = redact_secrets(input);
        assert_eq!(out, masked, "{label}: expected {masked}, got {out}");
    }
}

/// npm CLI tokens (`npm_` + 36 alphanumerics) are masked; a short
/// `npm_` name (`npm_package_name=`) stays readable (#1445 round 5).
#[test]
fn redacts_npm_tokens_keeps_short_npm_names() {
    let out = redact_secrets("saved npm_A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8 ok");
    assert_eq!(out, "saved [REDACTED] ok");
    let kept = "npm_package_name=maestro";
    assert_eq!(redact_secrets(kept), kept);
}

/// Colon-separated values are masked too: YAML (`password: x`),
/// JSON (`"api_key": "x"`) and HTTP headers (`X-Api-Key: x`) leak
/// through gate output the same way `KEY=value` lines do (#1576).
/// Exact equality: a partial mask must fail, not just a full leak —
/// a quoted name (`'api_key': …`) and an unquoted multi-word header
/// value mask through end of line, nothing survives after the mask.
#[test]
fn redacts_colon_separated_secret_values() {
    let cases = [
        ("yaml password", "password: hunter2", "password: [REDACTED]"),
        (
            "json api key",
            "\"api_key\": \"x\"",
            "\"api_key\": [REDACTED]",
        ),
        ("header api key", "X-Api-Key: x", "X-Api-Key: [REDACTED]"),
        (
            "yaml quoted with spaces",
            "db_password: 'two words'",
            "db_password: [REDACTED]",
        ),
        (
            "single-quoted name",
            "'api_key': 'x'",
            "'api_key': [REDACTED]",
        ),
        (
            "header multi-word value",
            "X-Api-Key: abc def ghi",
            "X-Api-Key: [REDACTED]",
        ),
        (
            "escaped quote",
            "password: \"a\\\"b\" rest",
            "password: [REDACTED] rest",
        ),
        (
            "unclosed quote",
            "secret: 'two open words",
            "secret: [REDACTED]",
        ),
        (
            "trailing backslash",
            "secret: 'two words\\",
            "secret: [REDACTED]",
        ),
    ];
    for (label, input, masked) in cases {
        let out = redact_secrets(input);
        assert_eq!(out, masked, "{label}: expected {masked}, got {out}");
    }
}

/// Colon lines with no secret-looking name stay readable — Rust `::`
/// paths must not open a mask, or test names/panic locations vanish.
#[test]
fn keeps_non_secret_colon_lines() {
    let kept = "\
name: maestro
\"version\": \"1.0\"
Content-Type: text/plain
see https://example.com for details
test tui::screens::dashboard::tokens::tests::foo ... FAILED
thread 'app::gh_auth_tests::x' panicked at crates/x/src/gh_auth_tests.rs:12:5:
quota::credentials::load
crate::keymap::Key
";
    assert_eq!(redact_secrets(kept), kept);
}
