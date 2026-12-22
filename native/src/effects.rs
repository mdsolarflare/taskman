//! Native filesystem effect helpers (zero extra crates).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Embedded sample document (single source of truth shared with `frontend/`).
pub const SAMPLE_YAML: &str = include_str!("../../frontend/public/sample.yaml");

/// Current wall-clock time in Unix epoch milliseconds (lives outside `ichor`).
pub fn now_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// Resolve the OS-appropriate config directory for persisting `model.json`.
pub fn state_file_path() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
        && !xdg.trim().is_empty()
    {
        return Some(PathBuf::from(xdg).join("taskman").join("model.json"));
    }
    if let Ok(appdata) = std::env::var("APPDATA")
        && !appdata.trim().is_empty()
    {
        return Some(PathBuf::from(appdata).join("taskman").join("model.json"));
    }
    if let Ok(home) = std::env::var("HOME")
        && !home.trim().is_empty()
    {
        return Some(
            PathBuf::from(home)
                .join(".config")
                .join("taskman")
                .join("model.json"),
        );
    }
    None
}

/// Read persisted `model.json` if present.
pub fn read_persisted_state() -> Option<String> {
    let path = state_file_path()?;
    fs::read_to_string(path).ok()
}

/// Atomically persist `json` to the config `model.json` file (write temp + rename).
pub fn write_persisted_state(json: &str) -> Result<(), String> {
    let path =
        state_file_path().ok_or_else(|| "Could not determine config directory.".to_string())?;
    atomic_write(&path, json)
}

/// Atomically write UTF-8 text to `path` via a sibling `.tmp` file.
pub fn atomic_write(path: &Path, contents: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create directory '{}': {e}", parent.display()))?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, contents).map_err(|e| format!("Failed to write '{}': {e}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|e| format!("Failed to finalize '{}': {e}", path.display()))?;
    Ok(())
}

/// Read a YAML file from disk.
pub fn read_yaml_file(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("Failed to read '{}': {e}", path.display()))
}

/// Return a display filename for a path.
pub fn display_file_name(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .map_or_else(|| path.display().to_string(), str::to_string)
}

/// Default directory for native Open / Save dialogs.
pub fn default_dialog_dir() -> PathBuf {
    std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
}
