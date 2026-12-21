//! Unit tests for `worktree.rs`, split out to keep that file under the
//! 400-line cap.

use super::*;

#[test]
fn mock_exists_false_for_unknown() {
    let mock = MockWorktreeManager::new();
    assert!(!mock.exists("nonexistent"));
}

#[test]
fn mock_exists_true_after_create() {
    let mock = MockWorktreeManager::new();
    mock.create("my-slug").unwrap();
    assert!(mock.exists("my-slug"));
}

#[test]
fn mock_exists_false_after_remove() {
    let mock = MockWorktreeManager::new();
    mock.create("temp").unwrap();
    mock.remove("temp").unwrap();
    assert!(!mock.exists("temp"));
}

#[test]
fn mock_create_returns_path_with_slug() {
    let mock = MockWorktreeManager::new();
    let path = mock.create("feature-slug").unwrap();
    assert!(path.to_string_lossy().contains("feature-slug"));
}

#[test]
fn mock_create_duplicate_returns_error() {
    let mock = MockWorktreeManager::new();
    mock.create("dup").unwrap();
    assert!(mock.create("dup").is_err());
}

#[test]
fn mock_remove_nonexistent_returns_error() {
    let mock = MockWorktreeManager::new();
    assert!(mock.remove("ghost").is_err());
}

#[test]
fn mock_can_be_set_to_fail_create() {
    let mock = MockWorktreeManager::new();
    mock.set_create_error(true);
    assert!(mock.create("any").is_err());
}

#[test]
fn mock_tracks_created_slugs() {
    let mock = MockWorktreeManager::new();
    mock.create("a").unwrap();
    mock.create("b").unwrap();
    let slugs = mock.created_slugs();
    assert_eq!(slugs, vec!["a", "b"]);
}

#[test]
fn create_rejects_path_traversal() {
    let mock = MockWorktreeManager::new();
    assert!(mock.create("../../../etc").is_err());
}

#[test]
fn create_rejects_slashes() {
    let mock = MockWorktreeManager::new();
    assert!(mock.create("foo/bar").is_err());
}

#[test]
fn create_rejects_empty_slug() {
    let mock = MockWorktreeManager::new();
    assert!(mock.create("").is_err());
}

#[test]
fn exists_returns_false_for_invalid_slug() {
    let mock = MockWorktreeManager::new();
    assert!(!mock.exists("../escape"));
}

// #938: the destructive step of `GitWorktreeManager::remove` now routes
// through the guarded `wipe_worktree` primitive. `guarded_remove` is that
// exact teardown function, so exercising it with an unsafe root proves the
// site refuses `/` (and, by the primitive, `$HOME`).
#[test]
fn guarded_remove_refuses_root_slash() {
    let result = GitWorktreeManager::guarded_remove(Path::new("/etc"), "maestro/x", Path::new("/"));
    assert!(
        matches!(result, Err(TeardownError::UnsafeRoot(_))),
        "expected UnsafeRoot for `/` root, got {result:?}"
    );
}

#[test]
fn guarded_remove_refuses_empty_root() {
    let result = GitWorktreeManager::guarded_remove(Path::new("wt"), "maestro/x", Path::new(""));
    assert!(
        matches!(result, Err(TeardownError::UnsafeRoot(_))),
        "expected UnsafeRoot for empty root, got {result:?}"
    );
}
