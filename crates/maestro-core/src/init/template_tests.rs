//! Tests for `template.rs`. Extracted into a sibling file via `#[path]` so
//! `template.rs` itself stays under the repo's 400-line file-size guardrail.

use super::*;
use crate::init::DetectedStack;

#[test]
fn stack_defaults_rust() {
    let d = StackDefaults::for_stack(DetectedStack::Rust);
    assert_eq!(d.build_command, "cargo build");
    assert_eq!(d.test_command, "cargo test");
    assert_eq!(d.run_command, "cargo run");
}

#[test]
fn stack_defaults_node() {
    let d = StackDefaults::for_stack(DetectedStack::Node);
    assert_eq!(d.build_command, "npm run build");
    assert_eq!(d.test_command, "npm test");
    assert_eq!(d.run_command, "npm start");
}

#[test]
fn stack_defaults_python() {
    let d = StackDefaults::for_stack(DetectedStack::Python);
    assert_eq!(d.build_command, "python -m build");
    assert_eq!(d.test_command, "pytest");
    assert_eq!(d.run_command, "python main.py");
}

#[test]
fn stack_defaults_go() {
    let d = StackDefaults::for_stack(DetectedStack::Go);
    assert_eq!(d.build_command, "go build ./...");
    assert_eq!(d.test_command, "go test ./...");
    assert_eq!(d.run_command, "go run .");
}

#[test]
fn template_render_rust_contains_cargo_test() {
    let out = render(&[DetectedStack::Rust]);
    assert!(out.contains("language = \"rust\""), "{out}");
    assert!(out.contains("build_command = \"cargo build\""), "{out}");
    assert!(out.contains("test_command = \"cargo test\""), "{out}");
    assert!(out.contains("run_command = \"cargo run\""), "{out}");
}

#[test]
fn template_render_node_contains_npm_test() {
    let out = render(&[DetectedStack::Node]);
    assert!(out.contains("language = \"node\""), "{out}");
    assert!(out.contains("build_command = \"npm run build\""), "{out}");
    assert!(out.contains("test_command = \"npm test\""), "{out}");
    assert!(out.contains("run_command = \"npm start\""), "{out}");
}

#[test]
fn template_render_python_contains_pytest() {
    let out = render(&[DetectedStack::Python]);
    assert!(out.contains("language = \"python\""), "{out}");
    assert!(out.contains("test_command = \"pytest\""), "{out}");
}

#[test]
fn template_render_go_contains_go_test() {
    let out = render(&[DetectedStack::Go]);
    assert!(out.contains("language = \"go\""), "{out}");
    assert!(out.contains("test_command = \"go test ./...\""), "{out}");
}

#[test]
fn template_render_polyglot_lists_languages() {
    let out = render(&[DetectedStack::Rust, DetectedStack::Node]);
    assert!(out.contains("language = \"rust\""), "{out}");
    assert!(out.contains("languages = ["), "{out}");
    assert!(out.contains("\"rust\""), "{out}");
    assert!(out.contains("\"node\""), "{out}");
    assert!(out.contains("build_command = \"cargo build\""), "{out}");
}

#[test]
fn template_render_gates_test_command_matches_primary_stack() {
    let out = render(&[DetectedStack::Node]);
    let gates_idx = out.find("[gates]").expect("gates section");
    let after_gates = &out[gates_idx..];
    assert!(
        after_gates.contains("test_command = \"npm test\""),
        "expected gates.test_command = npm test in:\n{after_gates}"
    );
}

#[test]
fn template_render_omits_experimental_section() {
    let out = render(&[DetectedStack::Rust]);
    assert!(!out.contains("[experimental]"), "{out}");
    assert!(!out.contains("azure_devops"), "{out}");
}

#[test]
fn template_render_includes_github_provider_section() {
    let out = render(&[DetectedStack::Rust]);
    assert!(out.contains("[provider]"), "{out}");
    assert!(out.contains("kind = \"github\""), "{out}");
}

#[test]
fn template_render_azure_devops_provider_omits_experimental_opt_in() {
    let out = render_with_provider(
        &[DetectedStack::Rust],
        &ProviderTemplate::azure_devops("https://dev.azure.com/MyOrg".into(), "MyProject".into()),
    );
    assert!(out.contains("kind = \"azure_devops\""), "{out}");
    assert!(
        out.contains("organization = \"https://dev.azure.com/MyOrg\""),
        "{out}"
    );
    assert!(out.contains("az_project = \"MyProject\""), "{out}");
    assert!(!out.contains("[experimental]"), "{out}");
    assert!(!out.contains("azure_devops = true"), "{out}");
}

#[test]
fn template_render_empty_stacks_produces_generic_template() {
    let out = render(&[]);
    assert!(!out.contains("\"cargo build\""), "{out}");
    assert!(!out.contains("\"npm run build\""), "{out}");
    assert!(!out.contains("\"go build ./...\""), "{out}");
    assert!(!out.contains("\"pytest\""), "{out}");
    assert!(out.contains("# "), "{out}");
    assert!(out.contains("build_command"), "{out}");
}

#[test]
fn template_render_contains_views_section_with_agent_graph_enabled() {
    let out = render(&[DetectedStack::Rust]);
    assert!(
        out.contains("[views]"),
        "template must emit a [views] section: {out}"
    );
    assert!(
        out.contains("agent_graph_enabled = true"),
        "template must default agent_graph_enabled = true: {out}"
    );
}

#[test]
fn rendered_template_has_no_uncommented_bypass_permissions() {
    // #1036: bypass is opt-in. The scaffolded `[sessions]` block must set
    // the safe default; `bypassPermissions` may appear only in comments
    // (the `# Options:` hint and the commented per-agent examples).
    let out = render(&[DetectedStack::Rust]);
    assert!(
        !out.contains("\npermission_mode = \"bypassPermissions\"")
            && !out.starts_with("permission_mode = \"bypassPermissions\""),
        "template must not assign an uncommented bypassPermissions: {out}"
    );
    assert!(out.contains("permission_mode = \"default\""), "{out}");
}

#[test]
fn template_render_turns_turboquant_on_by_default() {
    // #1162: new projects run with TurboQuant on, with the same settings
    // this repo uses. Parse the output so a commented-out section fails.
    let out = render(&[DetectedStack::Rust]);
    let cfg: crate::config::Config = toml::from_str(&out).expect("rendered template parses");
    assert!(cfg.turboquant.enabled, "{out}");
    assert_eq!(cfg.turboquant.bit_width, 4, "{out}");
    assert_eq!(
        cfg.turboquant.strategy,
        crate::config::QuantStrategy::TurboQuant,
        "{out}"
    );
    assert!(out.contains("[turboquant]\nenabled = true"), "{out}");
    assert!(out.contains("strategy = \"turboquant\""), "{out}");
}

#[test]
fn reinit_merge_keeps_existing_turboquant_opt_out() {
    // #1162: `maestro init` on a project that already says
    // `enabled = false` must not flip it on through the merge path.
    let existing = "[project]\nrepo = \"owner/repo\"\n[turboquant]\nenabled = false\n";
    let report =
        crate::init::merge::merge_preserving_user_keys(existing, &render(&[DetectedStack::Rust]))
            .expect("merge");
    let cfg: crate::config::Config = toml::from_str(&report.merged_toml).expect("merged parses");
    assert!(!cfg.turboquant.enabled, "{}", report.merged_toml);
}

#[test]
fn init_generic_has_no_empty_test_command() {
    // #1682: with no markers there is no test command to write; an empty
    // key would override the default and trip the trust prompt.
    let out = render(&[]);
    assert!(
        !out.lines()
            .any(|l| l.trim_start().starts_with("test_command = \"\"")),
        "{out}"
    );
}

#[test]
fn generic_init_needs_no_trust() {
    // #1682: a fresh generic config declares nothing a user must trust.
    let out = render(&[]);
    let cfg: crate::config::Config = toml::from_str(&out).expect("generic template parses");
    let findings = crate::config::trust::inventory(&cfg);
    assert!(findings.is_empty(), "{findings:?}\n{out}");
    // Pin the template side too: the trust exemption for `""` alone must
    // not be what keeps this list empty.
    assert_eq!(
        cfg.gates.test_command,
        crate::config::GatesConfig::default().test_command,
        "{out}"
    );
}

// #1677: since #1260 Ctrl+Q quits. Docs and the generated config must point
// at Settings › TurboQuant, not at Ctrl+q.
const README: &str = include_str!("../../../../README.md");
const TUI_DESIGN_SYSTEM: &str = include_str!("../../../../docs/tui-design-system.md");

/// Lines that name both `Ctrl+q` (any case) and TurboQuant.
fn ctrl_q_turboquant_lines(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|l| {
            let lower = l.to_lowercase();
            lower.contains("ctrl+q") && lower.contains("turboquant")
        })
        .collect()
}

#[test]
fn readme_no_ctrl_q_turboquant() {
    let stale = ctrl_q_turboquant_lines(README);
    assert!(
        stale.is_empty(),
        "README still says Ctrl+q toggles TurboQuant: {stale:#?}"
    );
}

#[test]
fn init_template_turboquant_comment_has_no_ctrl_q() {
    let out = render(&[DetectedStack::Rust]);
    let line = out
        .lines()
        .skip_while(|l| *l != "[turboquant]")
        .find(|l| l.starts_with("enabled"))
        .expect("[turboquant] has an enabled line");
    assert!(!line.to_lowercase().contains("ctrl+q"), "{line}");
    assert!(line.contains("Settings › TurboQuant"), "{line}");
}

#[test]
fn tui_design_system_ctrl_q_row_quits() {
    let row = TUI_DESIGN_SYSTEM
        .lines()
        .find(|l| l.starts_with("| `Ctrl+Q` |"))
        .expect("global keys table has a Ctrl+Q row");
    assert!(!row.contains("TurboQuant"), "{row}");
    assert!(row.contains("Quit"), "{row}");
}
