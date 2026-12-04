//! Report keys and sections in `maestro.toml` that serde ignores (#1684).
//!
//! A misspelled key (`max_concurent`) or section (`[turboqant]`) used to be
//! dropped silently. They stay warnings, not errors, so older configs keep
//! loading.

use super::{Config, has_legacy_azure_devops_flag, log_legacy_azure_devops_config};
use anyhow::{Context, Result};
use std::path::Path;

impl Config {
    /// Like [`Config::load`], and also returns every key or section the file
    /// sets that maestro does not know, as a dotted path with a close-match
    /// hint when one exists (`sessions.max_concurent (did you mean
    /// max_concurrent?)`). Each one is also logged as a warning.
    pub fn load_with_unknown_keys(path: &Path) -> Result<(Self, Vec<String>)> {
        let content =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let (config, unknown) =
            parse(&content).with_context(|| format!("parsing {}", path.display()))?;
        for key in &unknown {
            tracing::warn!("{}: unknown key {key} is ignored", path.display());
        }
        if has_legacy_azure_devops_flag(&content)
            && config.provider.kind != crate::provider::types::ProviderKind::AzureDevops
        {
            log_legacy_azure_devops_config(false);
        }
        config.validate()?;
        Ok((config, unknown))
    }
}

fn parse(content: &str) -> Result<(Config, Vec<String>)> {
    let mut unknown = Vec::new();
    let config: Config = serde_ignored::deserialize(toml::Deserializer::parse(content)?, |path| {
        unknown.push(path.to_string())
    })?;
    // The parsed config re-serialized lists the keys maestro knows; it only
    // feeds the hint, so a failure here just drops the hints.
    let known = toml::Table::try_from(&config).unwrap_or_default();
    let unknown = unknown.into_iter().map(|p| with_hint(&known, p)).collect();
    Ok((config, unknown))
}

/// Append `(did you mean X?)` when a sibling of the unknown key is a close
/// match.
// ponytail: walks tables only; keys inside arrays (`plugins.0.x`) get no hint.
fn with_hint(known: &toml::Table, path: String) -> String {
    let mut segments: Vec<&str> = path.split('.').filter(|s| *s != "?").collect();
    let Some(typo) = segments.pop() else {
        return path;
    };
    let mut table = Some(known);
    for segment in segments {
        table = table
            .and_then(|t| t.get(segment))
            .and_then(toml::Value::as_table);
    }
    let best = table
        .into_iter()
        .flat_map(|t| t.keys())
        .map(|key| (edit_distance(typo, key), key))
        .filter(|(d, _)| *d <= 2 && *d < typo.len())
        .min();
    match best {
        Some((_, key)) => format!("{path} (did you mean {key}?)"),
        None => path,
    }
}

/// Levenshtein distance between `a` and `b`, in chars.
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let substitute = prev[j] + usize::from(ca != *cb);
            cur.push(substitute.min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "[project]\nrepo = \"owner/repo\"\n[sessions]\nmax_concurrent = 2\n[budget]\nper_session_usd = 5.0\ntotal_usd = 50.0\nalert_threshold_pct = 80\n[notifications]\n";

    fn load(extra: &str) -> Vec<String> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("maestro.toml");
        std::fs::write(
            &path,
            BASE.replace("[budget]\n", &format!("{extra}[budget]\n")),
        )
        .unwrap();
        Config::load_with_unknown_keys(&path).unwrap().1
    }

    #[test]
    fn config_unknown_keys_reported() {
        assert!(load("").is_empty());
        let unknown = load("max_concurent = 3\n[turboqant]\nenabled = true\n");
        assert_eq!(unknown.len(), 2, "{unknown:?}");
        assert!(
            unknown[0].starts_with("sessions.max_concurent"),
            "{unknown:?}"
        );
        assert!(unknown[1].starts_with("turboqant"), "{unknown:?}");
    }

    #[test]
    fn config_unknown_key_suggests_match() {
        let unknown = load("max_concurent = 3\n[turboqant]\nenabled = true\n[zzz]\n");
        assert_eq!(
            unknown,
            [
                "sessions.max_concurent (did you mean max_concurrent?)",
                "turboqant (did you mean turboquant?)",
                "zzz",
            ]
        );
    }
}
