//! Deterministic runtime data directory resolution.
//!
//! Mutable studio data (SQLite database, downloaded AI model weights, logs,
//! caches) must never be derived from the process working directory, because
//! desktop shortcuts and launchers do not guarantee a stable working directory.

use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{APP_ID, APP_NAME, DATA_ROOT_ENV_VAR, MODELS_ROOT_ENV_VAR};

/// Resolved runtime paths used by both the Tauri shell and the Axum server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimePaths {
    pub data_root: PathBuf,
    pub database_path: PathBuf,
    pub models_dir: PathBuf,
    pub portable: bool,
}

impl RuntimePaths {
    /// Resolve paths according to precedence:
    /// 1. Explicit `STUDIO_DATA_ROOT` environment variable
    /// 2. Portable mode (`portable.flag` beside the executable)
    /// 3. Writable adjacent `data/` directory (non-macOS)
    /// 4. OS profile data directory (`LOCALAPPDATA` / `Application Support` / `XDG_DATA_HOME`)
    pub fn resolve() -> Self {
        let mut paths = if let Some(explicit) = std::env::var_os(DATA_ROOT_ENV_VAR) {
            Self::from_root(PathBuf::from(explicit), false)
        } else {
            let exe_dir = executable_directory();
            let adjacent = exe_dir.join("data");
            let portable_marker = exe_dir.join("portable.flag");
            if portable_marker.is_file()
                || (!cfg!(target_os = "macos") && directory_is_writable(&adjacent))
            {
                Self::from_root(adjacent, true)
            } else {
                Self::from_root(profile_data_directory(), false)
            }
        };

        if let Some(models_override) = std::env::var_os(MODELS_ROOT_ENV_VAR) {
            paths.models_dir = PathBuf::from(models_override);
        }

        paths
    }

    /// Construct runtime paths anchored at an explicit directory (useful for tests).
    pub fn from_root(data_root: PathBuf, portable: bool) -> Self {
        let database_path = data_root.join("studio.sqlite");
        let models_dir = data_root.join("models");
        Self {
            data_root,
            database_path,
            models_dir,
            portable,
        }
    }
}

pub fn executable_directory() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn profile_data_directory() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(root) = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("APPDATA"))
        {
            return PathBuf::from(root).join(APP_NAME);
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join(APP_NAME);
        }
    }

    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        if let Some(root) = std::env::var_os("XDG_DATA_HOME") {
            return PathBuf::from(root).join(APP_ID);
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(".local").join("share").join(APP_ID);
        }
    }

    let _ = APP_NAME;
    std::env::temp_dir().join(APP_ID)
}

fn directory_is_writable(dir: &Path) -> bool {
    if !dir.exists() {
        return false;
    }
    let probe = dir.join(format!(".write-probe-{}", std::process::id()));
    match fs::OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_root_builds_expected_database_and_models_paths() {
        let root = PathBuf::from("/tmp/example-studio-data");
        let paths = RuntimePaths::from_root(root.clone(), true);
        assert_eq!(paths.data_root, root);
        assert_eq!(paths.database_path, root.join("studio.sqlite"));
        assert_eq!(paths.models_dir, root.join("models"));
        assert!(paths.portable);
    }
}
