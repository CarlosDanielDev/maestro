use super::*;

#[test]
fn provider_kind_default_is_github() {
    assert_eq!(ProviderKind::default(), ProviderKind::Github);
}

#[test]
fn provider_kind_serializes_github() {
    let s = serde_json::to_string(&ProviderKind::Github).unwrap();
    assert_eq!(s, "\"github\"");
}

#[test]
fn provider_kind_serializes_azure_devops() {
    let s = serde_json::to_string(&ProviderKind::AzureDevops).unwrap();
    assert_eq!(s, "\"azure_devops\"");
}

#[test]
fn provider_kind_deserializes_github() {
    let k: ProviderKind = serde_json::from_str("\"github\"").unwrap();
    assert_eq!(k, ProviderKind::Github);
}

#[test]
fn provider_kind_deserializes_azure_devops() {
    let k: ProviderKind = serde_json::from_str("\"azure_devops\"").unwrap();
    assert_eq!(k, ProviderKind::AzureDevops);
}

#[test]
fn provider_kind_unknown_returns_err() {
    assert!(serde_json::from_str::<ProviderKind>("\"gitlab\"").is_err());
}

fn issue_1758() -> Issue {
    Issue {
        number: 1758,
        title: "Title".into(),
        body: "Body".into(),
        labels: vec![],
        state: "open".into(),
        html_url: String::new(),
        milestone: None,
        assignees: vec![],
    }
}

#[test]
fn interactive_prompt_swaps_only_the_unattended_paragraph() {
    let issue = issue_1758();
    let unattended = issue.unattended_prompt();
    let interactive = issue.interactive_prompt();
    let expected = unattended.replace(
        "IMPORTANT: You are running in unattended mode (no human at the terminal). \
         Do NOT use AskUserQuestion or ask for clarification — make your best judgment \
         and proceed autonomously.",
        crate::prompts::INTERACTIVE_NOTICE,
    );
    assert_ne!(
        expected, unattended,
        "the unattended paragraph must be found"
    );
    assert_eq!(interactive, expected);
    assert!(
        interactive
            .ends_with("Read relevant source files first, then implement the required changes.")
    );
}
