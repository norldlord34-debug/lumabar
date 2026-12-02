//! Files shared with the official app.
//!
//! `screentime.db` is written by `screen_time`; this module creates the
//! remaining files the original leaves in `%APPDATA%\com.lumar.dock`:
//! `signals.db` (same DDL, empty until the clone produces signals) and
//! `dock_monitor.json` (same keys and real monitor interface IDs).

use serde::{Deserialize, Serialize};

/// Logical height of the dock window. The physical height is derived from the
/// monitor's native scale, so 155 logical px becomes 194 at 125%.
pub const DOCK_LOGICAL_HEIGHT: f64 = 155.0;

/// The popover/menu keep their native WebView DPR; the dock zoom is not global.
pub const POPOVER_ZOOM: f64 = 1.0;

fn normalized_scale(value: f64) -> f64 {
    if value.is_finite() && value > 0.25 {
        value
    } else {
        1.0
    }
}

/// Windows text scaling (Settings > Accessibility > Text size). WebView2
/// multiplies its DPR by this factor, so the effective DPR is the monitor
/// scale times this value, not a fixed constant.
#[cfg(windows)]
fn text_scale_factor() -> f64 {
    use std::ffi::c_void;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(
            hkey: isize,
            sub_key: *const u16,
            value: *const u16,
            flags: u32,
            value_type: *mut u32,
            data: *mut c_void,
            data_size: *mut u32,
        ) -> i32;
    }

    let mut sub_key: Vec<u16> = r"Software\Microsoft\Accessibility".encode_utf16().collect();
    sub_key.push(0);
    let mut value: Vec<u16> = r"TextScaleFactor".encode_utf16().collect();
    value.push(0);
    let mut data = 0u32;
    let mut data_size = std::mem::size_of::<u32>() as u32;
    let mut value_type = 0u32;
    let result = unsafe {
        RegGetValueW(
            0x8000_0001isize, // HKEY_CURRENT_USER
            sub_key.as_ptr(),
            value.as_ptr(),
            0x0000_0010, // RRF_RT_REG_DWORD
            &mut value_type,
            &mut data as *mut u32 as *mut c_void,
            &mut data_size,
        )
    };
    if result == 0 && (90..=225).contains(&data) {
        f64::from(data) / 100.0
    } else {
        1.0
    }
}

#[cfg(not(windows))]
fn text_scale_factor() -> f64 {
    1.0
}

/// Effective WebView DPR: the monitor's native Windows scale multiplied by the
/// Windows text scale (currently 1.25 × 1.07 = 1.3375 on this machine).
pub fn effective_dpr(monitor_scale: f64) -> f64 {
    effective_dpr_for_text(monitor_scale, text_scale_factor())
}

pub fn effective_dpr_for_text(monitor_scale: f64, text_scale: f64) -> f64 {
    normalized_scale(monitor_scale) * normalized_scale(text_scale)
}

/// Effective DPR of the dock on the given monitor. Kept as a named helper for
/// callers that previously asked for the dock DPR directly.
pub fn dock_dpr(monitor_scale: f64) -> f64 {
    effective_dpr(monitor_scale)
}

/// Physical window size at the monitor's real DPI. Official 1.2.31 spans the
/// full physical monitor width; the height is 155 logical pixels at the native
/// monitor scale (155 × 1.25 = 194 at 125%).
pub fn dock_physical_size(monitor_width: u32, monitor_scale: f64) -> (i32, i32) {
    dock_physical_size_for_text(monitor_width, monitor_scale, text_scale_factor())
}

pub fn dock_physical_size_for_text(
    monitor_width: u32,
    _monitor_scale: f64,
    _text_scale: f64,
) -> (i32, i32) {
    let width = monitor_width.max(1) as i32;
    let height = (DOCK_LOGICAL_HEIGHT * normalized_scale(_monitor_scale)).round() as i32;
    (width, height.max(1))
}

/// WebView already runs at the monitor's native DPR times the text scale, so
/// no extra page zoom is needed. This remains explicit to override a stale
/// persisted zoom on a recycled WebView.
pub fn dock_zoom(_monitor_scale: f64) -> f64 {
    1.0
}

const SIGNALS_SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS events (
  source TEXT NOT NULL, kind TEXT NOT NULL, key TEXT NOT NULL,
  title TEXT NOT NULL, at INTEGER NOT NULL, detail TEXT, recurring TEXT,
  PRIMARY KEY (source, kind, key));
CREATE TABLE IF NOT EXISTS fired (
  rule TEXT NOT NULL, key TEXT NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY (rule, key));
CREATE TABLE IF NOT EXISTS focus (
  started INTEGER NOT NULL, secs INTEGER NOT NULL, completed INTEGER NOT NULL,
  task_id TEXT, task TEXT);
CREATE TABLE IF NOT EXISTS history (
  series TEXT NOT NULL, at INTEGER NOT NULL, value REAL NOT NULL,
  PRIMARY KEY (series, at));
CREATE INDEX IF NOT EXISTS events_at ON events (at);
CREATE INDEX IF NOT EXISTS focus_started ON focus (started);
";

pub fn init() {
    let dir = crate::settings::official_dir();
    if let Ok(conn) = rusqlite::Connection::open(dir.join("signals.db")) {
        let _ = conn.execute_batch(SIGNALS_SCHEMA);
    }

    sync_dock_monitor();
}

#[derive(Default, Serialize, Deserialize)]
struct DockMonitorFile {
    #[serde(default)]
    id: String,
    #[serde(default)]
    all: bool,
    #[serde(default)]
    off: Vec<String>,
    #[serde(default)]
    seen: Vec<String>,
}

fn monitor_interface_id(display_id: &str, pairs: &[(String, String)]) -> String {
    pairs
        .iter()
        .find(|(adapter, _)| adapter.eq_ignore_ascii_case(display_id))
        .map(|(_, interface_id)| interface_id.clone())
        .unwrap_or_else(|| display_id.to_string())
}

/// Writes the same four fields as the official app, using the monitors Windows
/// currently reports. `seen` is cumulative: a disconnected screen stays in the
/// list, exactly like the original, and is not replaced by a guessed ID.
pub fn sync_dock_monitor() {
    let path = crate::settings::official_dir().join("dock_monitor.json");
    let pairs = crate::win32::display_interface_ids();
    if pairs.is_empty() {
        return;
    }
    let settings = crate::settings::load_settings();
    let mut file: DockMonitorFile = std::fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    // `seen` is not "every active display": the official file keeps one
    // interface ID and does not grow when a virtual/mirrored target appears.
    // Seed a new file with the first active target (the physical monitor) and
    // append only the display the user explicitly chose afterwards.
    if file.seen.is_empty() {
        if let Some((_, interface_id)) = pairs.first() {
            file.seen.push(interface_id.clone());
        }
    }
    if let Some(dock_display) = settings.dock_display.as_deref() {
        let selected = monitor_interface_id(dock_display, &pairs);
        if selected != dock_display && !file.seen.iter().any(|seen| seen == &selected) {
            file.seen.push(selected);
        }
    }
    file.id = settings
        .dock_display
        .as_deref()
        .map(|id| monitor_interface_id(id, &pairs))
        .unwrap_or_default();
    file.all = settings.dock_display_all.unwrap_or(false);
    file.off = settings
        .dock_displays
        .iter()
        .filter(|(_, docked)| !**docked)
        .map(|(id, _)| monitor_interface_id(id, &pairs))
        .collect();
    if let Ok(bytes) = serde_json::to_vec(&file) {
        if std::fs::read(&path).ok().as_deref() != Some(bytes.as_slice()) {
            let _ = std::fs::write(path, bytes);
        }
    }
}

#[cfg(test)]
mod geometry_tests {
    use super::*;

    #[test]
    fn this_machine_matches_official_1_2_31_geometry() {
        let native = 1.25;
        let text = 1.07;
        let dpr = effective_dpr_for_text(native, text);
        let (physical_w, physical_h) = dock_physical_size_for_text(1920, native, text);
        assert!((dpr - 1.3375).abs() < 1e-12, "effective DPR was {dpr}");
        assert_eq!((physical_w, physical_h), (1920, 194));
        assert_eq!((physical_w as f64 / dpr).ceil() as i32, 1436);
        assert_eq!((physical_h as f64 / dpr).ceil() as i32, 146);
    }

    #[test]
    fn dpr_and_height_follow_monitor_dpi() {
        for native in [1.0f64, 1.25, 1.5, 2.0] {
            for text in [1.0f64, 1.07, 1.25] {
                let dpr = effective_dpr_for_text(native, text);
                let (_, physical_h) = dock_physical_size_for_text(1920, native, text);
                assert!((dpr - native * text).abs() < 1e-12);
                assert_eq!(physical_h, (DOCK_LOGICAL_HEIGHT * native).round() as i32);
                let css_h = (physical_h as f64 / dpr).ceil() as i32;
                let expected_h = (DOCK_LOGICAL_HEIGHT / text).ceil() as i32;
                assert!(
                    (css_h - expected_h).abs() <= 1,
                    "native {native} text {text}: {css_h} vs {expected_h}"
                );
            }
        }
    }

    #[test]
    fn physical_width_spans_the_monitor() {
        for width in [1366u32, 1600, 1920, 2560, 3440, 3840] {
            let (physical_w, _) = dock_physical_size_for_text(width, 1.25, 1.07);
            assert_eq!(physical_w, width as i32);
        }
    }
}
