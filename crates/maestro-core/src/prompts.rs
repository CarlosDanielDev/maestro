use crate::config::Config;
use crate::provider::types::Issue;
use crate::session::image::image_section_for_prompt;
use std::path::{Path, PathBuf};

/// Detected project language for guardrail defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectLanguage {
    Rust,
    TypeScript,
    Python,
    Go,
    Unknown,
}

/// Detect project language from manifest files in the given directory.
pub fn detect_project_language(dir: &Path) -> ProjectLanguage {
    if dir.join("Cargo.toml").exists() {
        ProjectLanguage::Rust
    } else if dir.join("package.json").exists() {
        ProjectLanguage::TypeScript
    } else if dir.join("pyproject.toml").exists() || dir.join("requirements.txt").exists() {
        ProjectLanguage::Python
    } else if dir.join("go.mod").exists() {
        ProjectLanguage::Go
    } else {
        ProjectLanguage::Unknown
    }
}

/// Return the default guardrail prompt for a given project language.
///
/// `test_command` is the project's configured gate command
/// (`gates.test_command` in maestro.toml). When `None`, nothing is
/// configured, so the text must not assume specific tools (issue #1152).
pub fn default_guardrail(lang: ProjectLanguage, test_command: Option<&str>) -> String {
    match (lang, test_command) {
        (ProjectLanguage::Rust, _) => {
            "BEFORE completing your work:\n\
             1. Run `cargo fmt` to format all code\n\
             2. Run `cargo clippy -- -D warnings` and fix any warnings\n\
             3. Run `cargo test` and ensure all tests pass\n\
             4. Only commit after all three pass"
                .to_string()
        }
        (ProjectLanguage::TypeScript, _) => {
            "BEFORE completing your work:\n\
             1. Run the project linter (e.g., `npm run lint` or `npx eslint .`) and fix any issues\n\
             2. Run the formatter (e.g., `npm run format` or `npx prettier --write .`)\n\
             3. Run `npm test` and ensure all tests pass\n\
             4. Only commit after all checks pass"
                .to_string()
        }
        (ProjectLanguage::Go, _) => {
            "BEFORE completing your work:\n\
             1. Run `gofmt -w .` to format all code\n\
             2. Run `go vet ./...` and fix any issues\n\
             3. Run `go test ./...` and ensure all tests pass\n\
             4. Only commit after all checks pass"
                .to_string()
        }
        (ProjectLanguage::Python, Some(test_command)) => {
            format!(
                "BEFORE completing your work:\n\
                 1. Run the project's formatter and linter if configured\n\
                 2. Run `{test_command}` and ensure all tests pass\n\
                 3. Only commit after all checks pass"
            )
        }
        (ProjectLanguage::Python, None) | (ProjectLanguage::Unknown, _) => {
            "BEFORE completing your work:\n\
             1. Run the project's formatter and linter if configured\n\
             2. Run the test suite and ensure all tests pass\n\
             3. Only commit after all checks pass"
                .to_string()
        }
    }
}

/// Resolve the guardrail prompt: use custom if configured, otherwise auto-detect.
///
/// `test_command` is the project's configured gate command. When it is set
/// (non-empty and different from the serde default), the Python default names
/// it instead of assuming `pytest` (issue #1152).
pub fn resolve_guardrail(custom: Option<&str>, test_command: &str, project_dir: &Path) -> String {
    if let Some(prompt) = custom
        && !prompt.is_empty()
    {
        return prompt.to_string();
    }
    let configured = (!test_command.is_empty()
        && test_command != crate::config::GatesConfig::default().test_command)
        .then_some(test_command);
    let lang = detect_project_language(project_dir);
    default_guardrail(lang, configured)
}

/// Closing notice for autonomous runs: no human is at the terminal.
const UNATTENDED_NOTICE: &str = "IMPORTANT: You are running in unattended mode (no human at the terminal). \
     Do NOT use AskUserQuestion or ask for clarification — make your best judgment \
     and proceed autonomously.";

/// Closing notice for Interaction/Chat sessions (#1758): a human is present.
pub const INTERACTIVE_NOTICE: &str = "IMPORTANT: You are running in interactive mode. \
     A human is at the terminal and can answer you. If something is ambiguous or \
     needs a decision, ask the user before proceeding.";

/// Builds structured prompts for Claude sessions based on issue type and config.
pub struct PromptBuilder;

impl PromptBuilder {
    /// Build a structured prompt for an issue-based session with optional image references.
    pub fn build_issue_prompt_with_images(
        issue: &Issue,
        config: &Config,
        image_relative_paths: &[PathBuf],
    ) -> String {
        let base = Self::build_issue_prompt(issue, config);
        match image_section_for_prompt(image_relative_paths) {
            Some(section) => format!("{base}\n\n{section}"),
            None => base,
        }
    }

    /// Build a structured prompt for an issue-based session.
    pub fn build_issue_prompt(issue: &Issue, config: &Config) -> String {
        Self::issue_prompt_with_notice(issue, config, UNATTENDED_NOTICE)
    }

    /// Build the issue prompt for an Interaction/Chat session (#1758): a human
    /// is at the terminal, so the agent may ask before deciding.
    pub fn build_interaction_prompt(issue: &Issue, config: &Config) -> String {
        Self::issue_prompt_with_notice(issue, config, INTERACTIVE_NOTICE)
    }

    fn issue_prompt_with_notice(issue: &Issue, config: &Config, notice: &str) -> String {
        let task_type = Self::detect_task_type(issue);
        let phase_instructions = Self::phase_instructions(&task_type);
        let safety_guards = Self::safety_guards();
        let reasoning_steps = Self::structured_reasoning();

        format!(
            "Work on GitHub issue #{issue_number}.\n\n\
             Title: {title}\n\n\
             Description:\n{body}\n\n\
             ## Task Type: {task_type_label}\n\n\
             {phase_instructions}\n\n\
             ## Safety Guards\n\n\
             {safety_guards}\n\n\
             ## Approach\n\n\
             {reasoning_steps}\n\n\
             ## Runtime Context\n\n\
             - Base branch: {base_branch}\n\
             - Model: {model}\n\
             - Mode: {mode}\n\n\
             {notice}",
            issue_number = issue.number,
            title = issue.title,
            body = issue.body,
            task_type_label = task_type,
            phase_instructions = phase_instructions,
            safety_guards = safety_guards,
            reasoning_steps = reasoning_steps,
            base_branch = config.project.base_branch,
            model = config.effective_default_model(),
            mode = config.sessions.default_mode,
        )
    }

    /// Detect the task type from issue labels.
    fn detect_task_type(issue: &Issue) -> String {
        for label in &issue.labels {
            match label.as_str() {
                "type:docs" | "documentation" => return "Documentation".into(),
                "type:refactor" | "refactor" => return "Refactoring".into(),
                "type:bug" | "bug" => return "Bug Fix".into(),
                "type:test" | "test" => return "Testing".into(),
                "type:feature" | "enhancement" => return "Feature".into(),
                "type:backend" => return "Backend".into(),
                _ => {}
            }
        }
        "General".into()
    }

    /// Phase-specific instructions based on task type.
    fn phase_instructions(task_type: &str) -> String {
        match task_type {
            "Documentation" => "Focus on documentation quality:\n\
                 - Read existing docs to understand the style and conventions\n\
                 - Update or create documentation files as needed\n\
                 - Ensure code examples are accurate and tested\n\
                 - Do NOT modify source code unless fixing doc comments"
                .into(),
            "Refactoring" => "Focus on preserving existing behavior:\n\
                 - Run tests BEFORE making any changes to establish a baseline\n\
                 - Make incremental changes, running tests after each step\n\
                 - Do NOT change public API signatures unless explicitly requested\n\
                 - Do NOT add new features — only restructure existing code"
                .into(),
            "Bug Fix" => "Follow a reproduce-first approach:\n\
                 - First, understand the bug by reading related code and tests\n\
                 - Write a failing test that reproduces the bug\n\
                 - Fix the bug with the minimum change necessary\n\
                 - Verify the fix by running all tests\n\
                 - Do NOT refactor surrounding code — fix only the bug"
                .into(),
            "Testing" => "Focus on test coverage:\n\
                 - Read the source code to understand the behavior to test\n\
                 - Write tests for edge cases and error conditions\n\
                 - Ensure tests are deterministic and do not depend on external state\n\
                 - Do NOT modify source code — only add or update tests"
                .into(),
            _ => "Follow standard development practices:\n\
                 - Read and understand the codebase before making changes\n\
                 - Write tests for new functionality\n\
                 - Keep changes focused on the issue scope"
                .into(),
        }
    }

    /// Safety guards common to all task types.
    fn safety_guards() -> &'static str {
        "- Do NOT delete existing test files\n\
         - Run tests before committing changes\n\
         - Do NOT modify files outside the issue scope\n\
         - Do NOT introduce breaking changes to public APIs without explicit instruction\n\
         - Do NOT add unnecessary dependencies"
    }

    /// Structured reasoning steps.
    fn structured_reasoning() -> &'static str {
        "1. Read and understand the relevant codebase sections\n\
         2. Plan your approach — identify which files need changes\n\
         3. Implement changes incrementally\n\
         4. Run tests to verify your changes\n\
         5. Review your changes for correctness and completeness"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_issue(labels: &[&str]) -> Issue {
        Issue {
            number: 42,
            title: "Test issue".into(),
            body: "Fix the thing".into(),
            labels: labels.iter().map(|s| s.to_string()).collect(),
            state: "open".into(),
            html_url: String::new(),
            milestone: None,
            assignees: vec![],
        }
    }

    fn make_config() -> Config {
        toml::from_str(
            r#"
            [project]
            repo = "owner/repo"
            base_branch = "main"
            [sessions]
            [budget]
            [github]
            [notifications]
            "#,
        )
        .unwrap()
    }

    #[test]
    fn build_issue_prompt_contains_issue_number_and_title() {
        let issue = make_issue(&[]);
        let config = make_config();
        let prompt = PromptBuilder::build_issue_prompt(&issue, &config);
        assert!(prompt.contains("#42"));
        assert!(prompt.contains("Test issue"));
        assert!(prompt.contains("Fix the thing"));
    }

    #[test]
    fn build_issue_prompt_contains_safety_guards() {
        let issue = make_issue(&[]);
        let config = make_config();
        let prompt = PromptBuilder::build_issue_prompt(&issue, &config);
        assert!(prompt.contains("Do NOT delete existing test files"));
        assert!(prompt.contains("Run tests before committing"));
    }

    #[test]
    fn build_issue_prompt_contains_unattended_mode() {
        let issue = make_issue(&[]);
        let config = make_config();
        let prompt = PromptBuilder::build_issue_prompt(&issue, &config);
        assert!(prompt.contains("unattended mode"));
    }

    #[test]
    fn chat_prompt_is_attended() {
        let issue = make_issue(&[]);
        let config = make_config();
        let prompt = PromptBuilder::build_interaction_prompt(&issue, &config);
        assert!(prompt.contains(
            "IMPORTANT: You are running in interactive mode. A human is at the terminal \
             and can answer you. If something is ambiguous or needs a decision, ask the \
             user before proceeding."
        ));
        assert!(!prompt.contains("unattended mode"));
        assert!(!prompt.contains("Do NOT use AskUserQuestion"));
        assert!(prompt.contains("Work on GitHub issue #42."));
    }

    #[test]
    fn detect_task_type_docs() {
        let issue = make_issue(&["type:docs"]);
        assert_eq!(PromptBuilder::detect_task_type(&issue), "Documentation");
    }

    #[test]
    fn detect_task_type_bug() {
        let issue = make_issue(&["type:bug"]);
        assert_eq!(PromptBuilder::detect_task_type(&issue), "Bug Fix");
    }

    #[test]
    fn detect_task_type_refactor() {
        let issue = make_issue(&["type:refactor"]);
        assert_eq!(PromptBuilder::detect_task_type(&issue), "Refactoring");
    }

    #[test]
    fn detect_task_type_feature() {
        let issue = make_issue(&["type:feature"]);
        assert_eq!(PromptBuilder::detect_task_type(&issue), "Feature");
    }

    #[test]
    fn detect_task_type_default_general() {
        let issue = make_issue(&["priority:P0"]);
        assert_eq!(PromptBuilder::detect_task_type(&issue), "General");
    }

    #[test]
    fn bug_prompt_contains_reproduce_first() {
        let issue = make_issue(&["type:bug"]);
        let config = make_config();
        let prompt = PromptBuilder::build_issue_prompt(&issue, &config);
        assert!(prompt.contains("reproduce-first"));
    }

    #[test]
    fn refactor_prompt_contains_preserve_behavior() {
        let issue = make_issue(&["type:refactor"]);
        let config = make_config();
        let prompt = PromptBuilder::build_issue_prompt(&issue, &config);
        assert!(prompt.contains("preserving existing behavior"));
    }

    #[test]
    fn docs_prompt_contains_documentation_focus() {
        let issue = make_issue(&["type:docs"]);
        let config = make_config();
        let prompt = PromptBuilder::build_issue_prompt(&issue, &config);
        assert!(prompt.contains("documentation quality"));
    }

    #[test]
    fn prompt_contains_base_branch() {
        let issue = make_issue(&[]);
        let config = make_config();
        let prompt = PromptBuilder::build_issue_prompt(&issue, &config);
        assert!(prompt.contains("Base branch: main"));
    }

    // Language detection tests

    #[test]
    fn detect_rust_from_cargo_toml() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Cargo.toml"), "").unwrap();
        assert_eq!(detect_project_language(dir.path()), ProjectLanguage::Rust);
    }

    #[test]
    fn detect_typescript_from_package_json() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("package.json"), "").unwrap();
        assert_eq!(
            detect_project_language(dir.path()),
            ProjectLanguage::TypeScript
        );
    }

    #[test]
    fn detect_python_from_pyproject_toml() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("pyproject.toml"), "").unwrap();
        assert_eq!(detect_project_language(dir.path()), ProjectLanguage::Python);
    }

    #[test]
    fn detect_python_from_requirements_txt() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("requirements.txt"), "").unwrap();
        assert_eq!(detect_project_language(dir.path()), ProjectLanguage::Python);
    }

    #[test]
    fn detect_go_from_go_mod() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("go.mod"), "").unwrap();
        assert_eq!(detect_project_language(dir.path()), ProjectLanguage::Go);
    }

    #[test]
    fn detect_unknown_when_no_manifest() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            detect_project_language(dir.path()),
            ProjectLanguage::Unknown
        );
    }

    // Default guardrail tests

    #[test]
    fn default_guardrail_rust_mentions_cargo_fmt() {
        let g = default_guardrail(ProjectLanguage::Rust, None);
        assert!(g.contains("cargo fmt"));
        assert!(g.contains("cargo clippy"));
        assert!(g.contains("cargo test"));
    }

    #[test]
    fn default_guardrail_typescript_mentions_lint() {
        let g = default_guardrail(ProjectLanguage::TypeScript, None);
        assert!(g.contains("lint"));
        assert!(g.contains("npm test"));
    }

    // Issue #1152: the Python guardrail follows the project's configured commands.

    #[test]
    fn default_guardrail_python_uses_configured_test_command() {
        let g = default_guardrail(
            ProjectLanguage::Python,
            Some("python3 -m unittest discover -s tests -t ."),
        );
        assert!(g.contains("python3 -m unittest discover -s tests -t ."));
        assert!(!g.contains("pytest"));
    }

    #[test]
    fn default_guardrail_python_without_commands_names_no_tools() {
        let g = default_guardrail(ProjectLanguage::Python, None);
        assert!(!g.contains("pytest"));
        assert!(!g.contains("black"));
        assert!(!g.contains("ruff"));
        assert!(!g.contains("flake8"));
    }

    #[test]
    fn default_guardrail_go_mentions_gofmt() {
        let g = default_guardrail(ProjectLanguage::Go, None);
        assert!(g.contains("gofmt"));
        assert!(g.contains("go test"));
    }

    #[test]
    fn default_guardrail_unknown_is_generic() {
        let g = default_guardrail(ProjectLanguage::Unknown, None);
        assert!(g.contains("test suite"));
    }

    // resolve_guardrail tests

    /// The serde default of `gates.test_command` — what a caller sees when the
    /// user never set it in maestro.toml.
    fn gates_default_test_command() -> String {
        crate::config::GatesConfig::default().test_command
    }

    #[test]
    fn resolve_guardrail_uses_custom_when_provided() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Cargo.toml"), "").unwrap();
        let result = resolve_guardrail(
            Some("Run my custom checks"),
            &gates_default_test_command(),
            dir.path(),
        );
        assert_eq!(result, "Run my custom checks");
    }

    #[test]
    fn resolve_guardrail_auto_detects_when_none() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Cargo.toml"), "").unwrap();
        let result = resolve_guardrail(None, &gates_default_test_command(), dir.path());
        assert!(result.contains("cargo fmt"));
    }

    #[test]
    fn resolve_guardrail_auto_detects_when_empty_string() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("go.mod"), "").unwrap();
        let result = resolve_guardrail(Some(""), &gates_default_test_command(), dir.path());
        assert!(result.contains("gofmt"));
    }

    #[test]
    fn resolve_guardrail_python_names_configured_test_command() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("pyproject.toml"), "").unwrap();
        let result = resolve_guardrail(
            None,
            "python3 -m unittest discover -s tests -t .",
            dir.path(),
        );
        assert!(result.contains("python3 -m unittest discover -s tests -t ."));
        assert!(!result.contains("pytest"));
    }

    #[test]
    fn resolve_guardrail_python_without_explicit_test_command_names_no_tools() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("pyproject.toml"), "").unwrap();
        let result = resolve_guardrail(None, &gates_default_test_command(), dir.path());
        assert!(!result.contains("pytest"));
        assert!(!result.contains("black"));
        assert!(!result.contains("ruff"));
        assert!(!result.contains("flake8"));
    }

    /// An explicitly empty `test_command` in maestro.toml counts as
    /// unconfigured — same rule as an empty custom prompt.
    #[test]
    fn resolve_guardrail_python_with_empty_test_command_is_unconfigured() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("pyproject.toml"), "").unwrap();
        let result = resolve_guardrail(None, "", dir.path());
        assert!(result.contains("test suite"));
    }

    // --- Tests for PromptBuilder enrichment (Issue #52) ---

    #[test]
    fn build_issue_prompt_contains_model_from_config() {
        let issue = make_issue(&[]);
        let config = make_config();
        let prompt = PromptBuilder::build_issue_prompt(&issue, &config);
        assert!(prompt.contains("Model:"));
        assert!(prompt.contains(&config.sessions.default_model));
    }

    #[test]
    fn build_issue_prompt_contains_mode_from_config() {
        let issue = make_issue(&[]);
        let config = make_config();
        let prompt = PromptBuilder::build_issue_prompt(&issue, &config);
        assert!(prompt.contains("Mode:"));
    }

    #[test]
    fn build_issue_prompt_supersedes_unattended_prompt_for_feature_issues() {
        let issue = make_issue(&["type:feature"]);
        let config = make_config();
        let prompt = PromptBuilder::build_issue_prompt(&issue, &config);
        assert!(prompt.contains("Feature"));
        // Phrase that belongs exclusively to the old unattended_prompt — must NOT leak in
        assert!(!prompt.contains("Read relevant source files first, then implement"));
    }

    // --- image prompt tests (issue #42) ---

    fn make_image_paths(names: &[&str]) -> Vec<std::path::PathBuf> {
        names.iter().map(std::path::PathBuf::from).collect()
    }

    #[test]
    fn build_issue_prompt_with_images_includes_image_section_when_paths_provided() {
        let issue = make_issue(&[]);
        let config = make_config();
        let images = make_image_paths(&["screenshot.png"]);
        let prompt = PromptBuilder::build_issue_prompt_with_images(&issue, &config, &images);
        assert!(prompt.contains("Attached Images"));
    }

    #[test]
    fn build_issue_prompt_with_images_lists_all_image_filenames() {
        let issue = make_issue(&[]);
        let config = make_config();
        let images = make_image_paths(&["before.png", "after.jpg"]);
        let prompt = PromptBuilder::build_issue_prompt_with_images(&issue, &config, &images);
        assert!(prompt.contains("before.png"));
        assert!(prompt.contains("after.jpg"));
    }

    #[test]
    fn build_issue_prompt_with_images_omits_image_section_when_no_images() {
        let issue = make_issue(&[]);
        let config = make_config();
        let prompt = PromptBuilder::build_issue_prompt_with_images(&issue, &config, &[]);
        assert!(!prompt.contains("Attached Images"));
    }

    #[test]
    fn build_issue_prompt_with_images_preserves_existing_prompt_content() {
        let issue = make_issue(&[]);
        let config = make_config();
        let images = make_image_paths(&["ui.png"]);
        let prompt = PromptBuilder::build_issue_prompt_with_images(&issue, &config, &images);
        assert!(prompt.contains("#42"));
        assert!(prompt.contains("unattended mode"));
        assert!(prompt.contains("Attached Images"));
    }

    #[test]
    fn build_issue_prompt_structured_reasoning_section_present() {
        let issue = make_issue(&[]);
        let config = make_config();
        let prompt = PromptBuilder::build_issue_prompt(&issue, &config);
        assert!(prompt.contains("## Approach"));
        assert!(prompt.contains("1. Read and understand"));
    }
}
