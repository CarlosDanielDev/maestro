//! Pins the README "Verify the download" block to the updater's trust anchor
//! (#1695). A key rotation that forgets the README, or an edit that drops the
//! verify commands, fails here instead of shipping stale instructions.

use super::TRUSTED_RELEASE_PUBLIC_KEYS;

const README: &str = include_str!("../../../../README.md");

/// The README section between `#### Verify the download` and the next heading.
/// Headings are `##`+; a lone `#` is a shell comment inside the code block.
fn verify_section() -> &'static str {
    let start = README
        .find("#### Verify the download")
        .expect("README has a `#### Verify the download` section");
    let rest = &README[start..];
    let end = rest[1..].find("\n##").map_or(rest.len(), |i| i + 1);
    &rest[..end]
}

/// Every `-P <key>` argument in the verify section.
fn keys_in_verify_section() -> Vec<&'static str> {
    verify_section()
        .split_whitespace()
        .collect::<Vec<_>>()
        .windows(2)
        .filter(|w| w[0] == "-P")
        .map(|w| w[1])
        .collect()
}

#[test]
fn readme_has_minisign_verify_block() {
    let section = verify_section();
    for needed in [
        "minisign -Vm sha256sums.txt -P ",
        "rsign verify -P ",
        "sha256sum -c -",
        "sha256sums.txt.minisig",
    ] {
        assert!(
            section.contains(needed),
            "README verify section lost `{needed}`:\n{section}"
        );
    }
}

#[test]
fn readme_key_matches_updater_key() {
    let keys = keys_in_verify_section();
    assert!(!keys.is_empty(), "no `-P <key>` in README verify section");
    for key in keys {
        assert_eq!(
            key, TRUSTED_RELEASE_PUBLIC_KEYS[0],
            "README verify key differs from the updater's trusted key"
        );
    }
}
