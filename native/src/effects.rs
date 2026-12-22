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

fn resolve_time_zone(display_time_zone: Option<&str>) -> jiff::tz::TimeZone {
    if let Some(tz_name) = display_time_zone.map(str::trim).filter(|s| !s.is_empty())
        && let Ok(tz) = jiff::tz::TimeZone::get(tz_name)
    {
        return tz;
    }
    jiff::tz::TimeZone::system()
}

/// Human-readable label for the active display timezone (IANA name or `"local"`).
pub fn display_time_zone_label(display_time_zone: Option<&str>) -> String {
    let tz = resolve_time_zone(display_time_zone);
    tz.iana_name().unwrap_or("local").to_string()
}

/// Format an ISO-8601 deadline for display in `display_time_zone` (or OS local zone).
///
/// Returns `None` if `iso` cannot be parsed so callers can distinguish invalid input
/// (e.g. inline editor validation) from valid dates.
pub fn format_deadline_display(
    iso: &str,
    display_time_zone: Option<&str>,
    now_epoch_ms: Option<i64>,
) -> Option<String> {
    let epoch_ms = ichor::nav::parse_iso_epoch_ms(iso)?;
    let tz = resolve_time_zone(display_time_zone);
    let offset_minutes =
        jiff::Timestamp::from_millisecond(epoch_ms).map_or(0, |ts| tz.to_offset(ts).seconds() / 60);
    let reference_year = now_epoch_ms
        .and_then(|ms| jiff::Timestamp::from_millisecond(ms).ok())
        .map(|ts| i64::from(ts.to_zoned(tz).year()));
    Some(ichor::nav::format_deadline(
        iso,
        offset_minutes,
        reference_year,
    ))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_deadline_in_iana_zones_with_dst() {
        let now_2026 = ichor::nav::parse_iso_epoch_ms("2026-06-15T12:00:00Z");

        // Summer PDT (-07:00)
        assert_eq!(
            format_deadline_display(
                "2026-07-01T20:00:00Z",
                Some("America/Los_Angeles"),
                now_2026
            ),
            Some("Due: Jul 1 13:00".to_string())
        );
        // Winter PST (-08:00)
        assert_eq!(
            format_deadline_display(
                "2026-01-15T20:00:00Z",
                Some("America/Los_Angeles"),
                now_2026
            ),
            Some("Due: Jan 15 12:00".to_string())
        );
        // Half-hour zone (+05:30) crossing into next year
        assert_eq!(
            format_deadline_display("2026-12-31T20:00:00Z", Some("Asia/Kolkata"), now_2026),
            Some("Due: Jan 1, 2027 01:30".to_string())
        );
        // Date-only preserves calendar date across negative offsets
        assert_eq!(
            format_deadline_display("2026-05-30", Some("America/Los_Angeles"), now_2026),
            Some("Due: May 30".to_string())
        );
        // Invalid ISO returns None for inline editor validation
        assert_eq!(
            format_deadline_display("tomorrowish", Some("UTC"), now_2026),
            None
        );
    }
}
