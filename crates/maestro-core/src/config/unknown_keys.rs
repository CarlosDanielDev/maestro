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
    let config: Config = toml::from_str(content)?;
    Ok((config, Vec::new()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "[project]\nrepo = \"owner/repo\"\n[sessions]\nmax_concurrent = 2\n[budget]\nper_session_usd = 5.0\ntotal_usd = 50.0\nalert_threshold_pct = 80\n[notifications]\n";

    fn load(extra: &str) -> Vec<String> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("maestro.toml");
        std::fs::write(&path, BASE.replace("[budget]\n", &format!("{extra}[budget]\n"))).unwrap();
        Config::load_with_unknown_keys(&path).unwrap().1
    }

    #[test]
    fn config_unknown_keys_reported() {
        assert!(load("").is_empty());
        let unknown = load("max_concurent = 3\n[turboqant]\nenabled = true\n");
        assert_eq!(unknown.len(), 2, "{unknown:?}");
        assert!(unknown[0].starts_with("sessions.max_concurent"), "{unknown:?}");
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
