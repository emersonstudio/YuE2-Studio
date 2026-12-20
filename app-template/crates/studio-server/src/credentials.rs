//! Server-side credential storage for AI providers.
//!
//! Two non-negotiable rules prevent secret leaks:
//! 1. Environment variables (`OPENROUTER_API_KEY`, `LOCAL_OPENAI_API_KEY`) always
//!    take precedence so CI and scripted runs never touch a user's stored key.
//! 2. Raw API keys are never returned in HTTP responses, settings JSON, or logs;
//!    callers only observe `configured: bool` and `source`.

use std::{env, fs, path::Path};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

pub const OPENROUTER_ENV_VAR: &str = "OPENROUTER_API_KEY";
pub const LOCAL_OPENAI_ENV_VAR: &str = "LOCAL_OPENAI_API_KEY";

const OPENROUTER_KEY_FILE: &str = "openrouter-api-key";
const LOCAL_OPENAI_KEY_FILE: &str = "local-openai-api-key";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CredentialSource {
    Environment,
    LocalStore,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderCredentialStatus {
    pub configured: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<CredentialSource>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CredentialsStatus {
    pub openrouter: ProviderCredentialStatus,
    pub local_openai: ProviderCredentialStatus,
}

pub fn read_openrouter_key(data_root: &Path) -> Option<(String, CredentialSource)> {
    read_secret(data_root, OPENROUTER_ENV_VAR, OPENROUTER_KEY_FILE)
}

pub fn read_local_openai_key(data_root: &Path) -> Option<(String, CredentialSource)> {
    read_secret(data_root, LOCAL_OPENAI_ENV_VAR, LOCAL_OPENAI_KEY_FILE)
}

pub fn status(data_root: &Path) -> CredentialsStatus {
    let or = read_openrouter_key(data_root).map(|(_, source)| source);
    let local = read_local_openai_key(data_root).map(|(_, source)| source);
    CredentialsStatus {
        openrouter: ProviderCredentialStatus {
            configured: or.is_some(),
            source: or,
        },
        local_openai: ProviderCredentialStatus {
            configured: local.is_some(),
            source: local,
        },
    }
}

pub fn store_openrouter_key(
    data_root: &Path,
    api_key: Option<&str>,
) -> Result<ProviderCredentialStatus> {
    let source = store_secret(data_root, OPENROUTER_ENV_VAR, OPENROUTER_KEY_FILE, api_key)?;
    Ok(ProviderCredentialStatus {
        configured: source.is_some(),
        source,
    })
}

pub fn store_local_openai_key(
    data_root: &Path,
    api_key: Option<&str>,
) -> Result<ProviderCredentialStatus> {
    let source = store_secret(
        data_root,
        LOCAL_OPENAI_ENV_VAR,
        LOCAL_OPENAI_KEY_FILE,
        api_key,
    )?;
    Ok(ProviderCredentialStatus {
        configured: source.is_some(),
        source,
    })
}

fn read_secret(
    data_root: &Path,
    env_var: &str,
    filename: &str,
) -> Option<(String, CredentialSource)> {
    if let Some(value) = env::var(env_var)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
    {
        return Some((value, CredentialSource::Environment));
    }
    let stored = fs::read_to_string(data_root.join(filename))
        .ok()?
        .trim()
        .to_owned();
    (!stored.is_empty()).then_some((stored, CredentialSource::LocalStore))
}

fn store_secret(
    data_root: &Path,
    env_var: &str,
    filename: &str,
    api_key: Option<&str>,
) -> Result<Option<CredentialSource>> {
    if env::var(env_var).is_ok_and(|v| !v.trim().is_empty()) {
        bail!(
            "{env_var} is set in the process environment and takes precedence; unset it before changing the stored key."
        );
    }

    let path = data_root.join(filename);
    match api_key.map(str::trim).filter(|v| !v.is_empty()) {
        Some(key) => {
            if key.contains(['\r', '\n']) {
                bail!("API keys must be a single line.");
            }
            fs::create_dir_all(data_root)
                .with_context(|| format!("create {}", data_root.display()))?;
            fs::write(&path, key).with_context(|| format!("write {}", path.display()))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
            }
            Ok(Some(CredentialSource::LocalStore))
        }
        None => {
            match fs::remove_file(&path) {
                Ok(()) => {}
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(err) => return Err(err).with_context(|| format!("remove {}", path.display())),
            }
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_store_persists_and_clears_key_without_leaking_value() {
        let dir = tempfile::tempdir().expect("tempdir");
        let before = status(dir.path());
        assert!(!before.local_openai.configured);

        let saved = store_local_openai_key(dir.path(), Some("sk-test-123")).expect("save key");
        assert!(saved.configured);
        assert_eq!(saved.source, Some(CredentialSource::LocalStore));
        assert_eq!(
            read_local_openai_key(dir.path()),
            Some(("sk-test-123".into(), CredentialSource::LocalStore))
        );

        let cleared = store_local_openai_key(dir.path(), None).expect("clear key");
        assert!(!cleared.configured);
        assert_eq!(cleared.source, None);
    }
}
