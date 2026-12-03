//! Satellite surface for LumaBar 1.2.31.
//!
//! The original ships `src/commands/satellite.rs` and creates one dock per
//! screen when Settings > Dock > Display is `All`. The clone keeps the same
//! persisted state (`dockDisplay`, `dockDisplayAll`, `dockDisplays`) and this
//! module owns the monitor snapshot and the `display-new` event the 1.2.31 UI
//! listens for.
//!
//! `sync` creates one `WebviewWindow` per extra screen when All mode is on;
//! `active-dock` routes popovers and hover labels to the focused dock. Each
//! satellite steps aside on its own monitor when a fullscreen window covers it;
//! AppBar reservation remains an explicit unknown (see the contract).

use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::time::Duration;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder,
};

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayInfo {
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    /// Native Windows DPI scale of this monitor. The dock's effective DPR is
    /// this scale times the Windows text scale; this value is also used to
    /// compute the logical-to-physical window height.
    pub scale: f64,
    pub current: bool,
    pub primary: bool,
}

fn monitor_name(name: Option<&str>, index: usize) -> String {
    if let Some(name) = name {
        if let Some((_, suffix)) = name.rsplit_once("DISPLAY") {
            let suffix = suffix.trim();
            if !suffix.is_empty() {
                return format!("Display {suffix}");
            }
        }
        let name = name.trim();
        if !name.is_empty() {
            return name.to_string();
        }
    }
    format!("Display {}", index + 1)
}

/// Live monitor list. `current` is the screen the dock window is on; `primary`
/// is Windows' primary screen. Names follow the same `DISPLAYn` shortening as
/// the Settings picker so persisted ids stay stable across restarts.
pub fn snapshot(app: &AppHandle) -> Vec<DisplayInfo> {
    let Some(window) = app.get_webview_window("main") else {
        return Vec::new();
    };
    let monitors = window.available_monitors().unwrap_or_default();
    let current = window.current_monitor().ok().flatten();
    let primary = window.primary_monitor().ok().flatten();
    let current_pos = current.as_ref().map(|monitor| *monitor.position());
    let primary_pos = primary.as_ref().map(|monitor| *monitor.position());
    let current_name = current.as_ref().and_then(|monitor| monitor.name().cloned());
    let primary_name = primary.as_ref().and_then(|monitor| monitor.name().cloned());

    monitors
        .iter()
        .enumerate()
        .map(|(index, monitor)| {
            let name = monitor.name().cloned().filter(|name| !name.is_empty());
            let id = name
                .clone()
                .unwrap_or_else(|| format!("display-{}", index + 1));
            let is_current = match (&current_name, &name) {
                (Some(a), Some(b)) => a == b,
                _ => current_pos == Some(*monitor.position()),
            };
            let is_primary = match (&primary_name, &name) {
                (Some(a), Some(b)) => a == b,
                _ => primary_pos == Some(*monitor.position()),
            };
            DisplayInfo {
                id,
                name: monitor_name(name.as_deref(), index),
                width: monitor.size().width,
                height: monitor.size().height,
                x: monitor.position().x,
                y: monitor.position().y,
                scale: monitor.scale_factor(),
                current: is_current,
                primary: is_primary,
            }
        })
        .collect()
}

/// Physical top-left for a dock of `dock_w`×`dock_h` on one monitor.
pub fn dock_origin(
    monitor_x: i32,
    monitor_y: i32,
    monitor_w: i32,
    monitor_h: i32,
    dock_w: i32,
    dock_h: i32,
    at_top: bool,
    lift: i32,
) -> (i32, i32) {
    let x = monitor_x + ((monitor_w - dock_w).max(0) / 2);
    let y = if at_top {
        monitor_y + lift
    } else {
        monitor_y + (monitor_h - dock_h).max(0) - lift
    };
    (x, y)
}

static ACTIVE: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

pub fn set_active(label: &str) {
    if let Ok(mut active) = ACTIVE.lock() {
        *active = Some(label.to_string());
    }
}

pub fn active_label() -> String {
    ACTIVE
        .lock()
        .ok()
        .and_then(|active| active.clone())
        .unwrap_or_else(|| "main".to_string())
}

/// Window that owns the current interaction: the focused satellite dock or
/// `main`. Popovers, hover labels and native drag ghosts anchor to it.
pub fn active_window(app: &AppHandle) -> Option<tauri::WebviewWindow> {
    let label = active_label();
    app.get_webview_window(&label)
        .or_else(|| app.get_webview_window("main"))
}

/// `(main_x, main_y, scale, (mon_x, mon_y, mon_w, mon_h))` for the active dock.
pub fn anchor(app: &AppHandle) -> Option<(i32, i32, f64, (i32, i32, i32, i32))> {
    let window = active_window(app)?;
    let monitor = window.current_monitor().ok().flatten()?;
    let scale = window
        .scale_factor()
        .ok()
        .unwrap_or_else(|| monitor.scale_factor());
    let position = window.outer_position().ok()?;
    Some((
        position.x,
        position.y,
        scale,
        (
            monitor.position().x,
            monitor.position().y,
            monitor.size().width as i32,
            monitor.size().height as i32,
        ),
    ))
}

fn label_for(id: &str) -> String {
    // FNV-1a: a stable, label-safe id for a monitor whose native name contains
    // backslashes. The frontend only needs the `dock-` prefix; the hash keeps
    // the same monitor on the same label across syncs.
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in id.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("dock-{hash:016x}")
}

fn destroy_label(app: &AppHandle, label: &str) {
    if let Some(window) = app.get_webview_window(label) {
        if let Ok(hwnd) = window.hwnd() {
            crate::win32::remove_dock_appbar(hwnd.0 as crate::win32::HWND);
        }
        let _ = window.destroy();
    }
    if active_label() == label {
        set_active("main");
    }
}

fn dock_target(
    mon_x: i32,
    mon_y: i32,
    mon_w: i32,
    mon_h: i32,
    dock_w: i32,
    dock_h: i32,
    dpr: f64,
    at_top: bool,
    lift: i32,
    hidden: bool,
) -> (i32, i32) {
    let (x, visible_y) = dock_origin(mon_x, mon_y, mon_w, mon_h, dock_w, dock_h, at_top, lift);
    if !hidden {
        return (x, visible_y);
    }
    // Match the main dock's autohide position: leave only the hover edge on
    // screen so the pointer can bring it back, but reserve no work area.
    let edge = (4.0 * dpr).round() as i32;
    let hidden_y = if at_top {
        mon_y - dock_h + edge
    } else {
        mon_y + mon_h - edge
    };
    (x, hidden_y)
}

fn build_dock(app: &AppHandle, label: &str, display: &DisplayInfo) -> Option<()> {
    let native = if display.scale.is_finite() && display.scale > 0.25 {
        display.scale
    } else {
        1.0
    };
    let zoom = crate::official_data::dock_zoom(native);
    let dpr = crate::official_data::dock_dpr(native);
    let (dock_w, dock_h) = crate::official_data::dock_physical_size(display.width, native);
    let at_top = crate::win32::DOCK_AT_TOP.load(std::sync::atomic::Ordering::SeqCst);
    let lift = crate::win32::DOCK_LIFT.load(std::sync::atomic::Ordering::SeqCst);
    let hidden = crate::win32::DOCK_IS_HIDDEN.load(std::sync::atomic::Ordering::SeqCst);
    let (x, y) = dock_target(
        display.x,
        display.y,
        display.width as i32,
        display.height as i32,
        dock_w,
        dock_h,
        dpr,
        at_top,
        (lift as f64 * dpr).round() as i32,
        hidden,
    );
    let window = WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .title("lumabar")
        .inner_size(dock_w as f64 / native, dock_h as f64 / native)
        .position(x as f64 / native, y as f64 / native)
        .resizable(true)
        .transparent(true)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .visible(false)
        .build()
        .ok()?;
    crate::configure_transparent_window(&window);
    let _ = window.set_zoom(zoom);
    let _ = window.set_position(PhysicalPosition::new(x, y));
    let _ = window.set_size(PhysicalSize::new(dock_w as u32, dock_h as u32));
    let _ = window.show();
    if !hidden {
        if let Ok(hwnd) = window.hwnd() {
            crate::win32::set_dock_appbar(
                hwnd.0 as crate::win32::HWND,
                x,
                y,
                dock_w,
                dock_h,
                at_top,
            );
        }
    }
    Some(())
}

/// Satellites to create for a topology. `main` owns the current screen; every
/// other screen gets one dock unless `dockDisplays` says it is off. Single
/// screen mode has no satellites at all.
fn plan_satellites(
    displays: &[DisplayInfo],
    all: bool,
    docked: &HashMap<String, bool>,
) -> Vec<(String, DisplayInfo)> {
    if !all {
        return Vec::new();
    }
    displays
        .iter()
        .filter(|display| !display.current)
        .filter(|display| docked.get(&display.id).copied().unwrap_or(true))
        .map(|display| (label_for(&display.id), display.clone()))
        .collect()
}

fn main_is_docked(displays: &[DisplayInfo], all: bool, docked: &HashMap<String, bool>) -> bool {
    if !all {
        return true;
    }
    displays
        .iter()
        .find(|display| display.current)
        .map(|display| docked.get(&display.id).copied().unwrap_or(true))
        .unwrap_or(true)
}

/// Reposition existing satellites after an edge/lift/auto-hide change without
/// creating or destroying windows.
pub fn reposition(app: &AppHandle) {
    let at_top = crate::win32::DOCK_AT_TOP.load(std::sync::atomic::Ordering::SeqCst);
    let lift = crate::win32::DOCK_LIFT.load(std::sync::atomic::Ordering::SeqCst);
    let hidden = crate::win32::DOCK_IS_HIDDEN.load(std::sync::atomic::Ordering::SeqCst);
    for (label, window) in app.webview_windows() {
        if !label.starts_with("dock-") {
            continue;
        }
        let Ok(Some(monitor)) = window.current_monitor() else {
            continue;
        };
        let native = monitor.scale_factor();
        let _ = window.set_zoom(crate::official_data::dock_zoom(native));
        let (dock_w, dock_h) =
            crate::official_data::dock_physical_size(monitor.size().width, native);
        let dpr = crate::official_data::dock_dpr(native);
        let (x, y) = dock_target(
            monitor.position().x,
            monitor.position().y,
            monitor.size().width as i32,
            monitor.size().height as i32,
            dock_w,
            dock_h,
            dpr,
            at_top,
            (lift as f64 * dpr).round() as i32,
            hidden,
        );
        let _ = window.set_position(PhysicalPosition::new(x, y));
        let _ = window.set_size(PhysicalSize::new(dock_w as u32, dock_h as u32));
        if let Ok(hwnd) = window.hwnd() {
            if hidden {
                crate::win32::remove_dock_appbar(hwnd.0 as crate::win32::HWND);
            } else {
                crate::win32::set_dock_appbar(
                    hwnd.0 as crate::win32::HWND,
                    x,
                    y,
                    dock_w,
                    dock_h,
                    at_top,
                );
            }
        }
    }
}

/// Reconcile satellite windows with Settings > Dock > Display.
///
/// * `All` keeps `main` on its current screen and creates one dock window per
///   remaining screen (minus screens explicitly undocked in `dockDisplays`).
/// * Single-screen mode destroys every satellite; `main` is moved by
///   `set_dock_display`.
///
/// Safe to call repeatedly: existing labels are only repositioned, missing
/// ones are created, and stale `dock-*` windows are destroyed.
pub fn sync(app: &AppHandle) {
    let settings = crate::settings::load_settings();
    let all = settings.dock_display_all.unwrap_or(false);
    let displays = snapshot(app);
    let desired: HashMap<String, DisplayInfo> =
        plan_satellites(&displays, all, &settings.dock_displays)
            .into_iter()
            .collect();

    // In All mode the current screen is still `main`, and its row is just as
    // toggleable as the others: hide it when the user unchecks that screen.
    let main_docked = main_is_docked(&displays, all, &settings.dock_displays);
    if let Some(main) = app.get_webview_window("main") {
        if main_docked {
            let _ = main.show();
            if let Ok(hwnd) = main.hwnd() {
                let at_top = crate::win32::DOCK_AT_TOP.load(std::sync::atomic::Ordering::SeqCst);
                let hidden = crate::win32::DOCK_IS_HIDDEN.load(std::sync::atomic::Ordering::SeqCst);
                crate::win32::sync_dock_appbar(hwnd.0 as crate::win32::HWND, !hidden, at_top);
            }
        } else {
            let _ = main.hide();
            if let Ok(hwnd) = main.hwnd() {
                crate::win32::remove_dock_appbar(hwnd.0 as crate::win32::HWND);
            }
            if active_label() == "main" {
                if let Some(label) = desired.keys().next() {
                    set_active(label);
                }
            }
        }
    }

    let existing: Vec<String> = app
        .webview_windows()
        .keys()
        .filter(|label| label.starts_with("dock-") && label.as_str() != "dock")
        .cloned()
        .collect();
    for label in existing
        .iter()
        .filter(|label| !desired.contains_key(*label))
    {
        destroy_label(app, label);
    }
    for (label, display) in desired {
        if let Some(window) = app.get_webview_window(&label) {
            let native = if display.scale.is_finite() && display.scale > 0.25 {
                display.scale
            } else {
                1.0
            };
            let (dock_w, dock_h) = crate::official_data::dock_physical_size(display.width, native);
            let at_top = crate::win32::DOCK_AT_TOP.load(std::sync::atomic::Ordering::SeqCst);
            let lift = crate::win32::DOCK_LIFT.load(std::sync::atomic::Ordering::SeqCst);
            let hidden = crate::win32::DOCK_IS_HIDDEN.load(std::sync::atomic::Ordering::SeqCst);
            let dpr = crate::official_data::dock_dpr(native);
            let (x, y) = dock_target(
                display.x,
                display.y,
                display.width as i32,
                display.height as i32,
                dock_w,
                dock_h,
                dpr,
                at_top,
                (lift as f64 * dpr).round() as i32,
                hidden,
            );
            let _ = window.set_position(PhysicalPosition::new(x, y));
            let _ = window.set_size(PhysicalSize::new(dock_w as u32, dock_h as u32));
            if let Ok(hwnd) = window.hwnd() {
                if hidden {
                    crate::win32::remove_dock_appbar(hwnd.0 as crate::win32::HWND);
                } else {
                    crate::win32::set_dock_appbar(
                        hwnd.0 as crate::win32::HWND,
                        x,
                        y,
                        dock_w,
                        dock_h,
                        at_top,
                    );
                }
            }
        } else if build_dock(app, &label, &display).is_none() {
            log::warn!("[dock:satellite] could not open a dock on {}", display.name);
        }
    }
}

/// Emit `display-new` once per newly connected screen and reconcile satellites
/// when the monitor topology changes. The 1.2.31 UI turns the event into
/// "A dock on this screen too?" / "Dock on every screen". A screen that is
/// disconnected and reconnected is announced again, matching the original.
pub fn watch(app: AppHandle) {
    std::thread::spawn(move || {
        let mut seen: Option<HashSet<String>> = None;
        loop {
            let displays = snapshot(&app);
            let ids: HashSet<String> = displays.iter().map(|display| display.id.clone()).collect();
            match &seen {
                None => seen = Some(ids.clone()),
                Some(previous) if previous != &ids => {
                    for display in displays
                        .iter()
                        .filter(|display| !previous.contains(&display.id))
                    {
                        let _ = app.emit(
                            "display-new",
                            serde_json::json!({
                                "name": display.name,
                                "width": display.width,
                                "height": display.height,
                                "primary": display.primary
                            }),
                        );
                    }
                    sync(&app);
                    seen = Some(ids);
                }
                Some(_) => {}
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bottom_dock_sits_on_the_monitor_bottom_without_negative_offset() {
        assert_eq!(dock_origin(0, 0, 1920, 1080, 880, 92, false, 0), (520, 988));
        // A dock taller than the screen is pinned at the top, not off-screen.
        assert_eq!(dock_origin(0, 0, 800, 80, 880, 92, false, 0), (0, 0));
    }

    #[test]
    fn top_dock_uses_lift_and_second_monitor_origin() {
        assert_eq!(
            dock_origin(1920, -200, 2560, 1440, 1000, 92, true, 12),
            (2700, -188)
        );
    }

    #[test]
    fn autohide_keeps_only_the_hover_edge_on_screen() {
        // Top: 4px at the top edge; bottom: 4px at the bottom edge.
        assert_eq!(
            dock_target(0, 0, 1920, 1080, 880, 92, 1.0, true, 0, true),
            (520, -88)
        );
        assert_eq!(
            dock_target(1920, 0, 1920, 1080, 880, 92, 1.0, false, 0, true),
            (2440, 1076)
        );
        assert_eq!(
            dock_target(0, 0, 1920, 1080, 880, 92, 1.0, false, 0, false),
            (520, 988)
        );
    }

    #[test]
    fn monitor_labels_keep_display_numbers_and_fall_back_to_index() {
        assert_eq!(monitor_name(Some("\\\\.\\DISPLAY2"), 0), "Display 2");
        assert_eq!(monitor_name(Some("Primary"), 0), "Primary");
        assert_eq!(monitor_name(None, 2), "Display 3");
    }

    fn display(id: &str, current: bool) -> DisplayInfo {
        DisplayInfo {
            id: id.to_string(),
            name: id.to_string(),
            width: 1920,
            height: 1080,
            x: 0,
            y: 0,
            scale: 1.25,
            current,
            primary: current,
        }
    }

    #[test]
    fn all_mode_creates_one_satellite_per_other_screen_only() {
        let displays = vec![display("DISPLAY1", true), display("DISPLAY2", false)];
        let empty = HashMap::new();
        let plan = plan_satellites(&displays, true, &empty);
        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].1.id, "DISPLAY2");
        assert!(plan[0].0.starts_with("dock-"));
        assert!(plan_satellites(&displays, false, &empty).is_empty());
    }

    #[test]
    fn all_mode_respects_per_screen_toggles() {
        let displays = vec![
            display("DISPLAY1", true),
            display("DISPLAY2", false),
            display("DISPLAY3", false),
        ];
        let mut docked = HashMap::new();
        docked.insert("DISPLAY2".to_string(), false);
        let plan = plan_satellites(&displays, true, &docked);
        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].1.id, "DISPLAY3");
        assert!(main_is_docked(&displays, true, &docked));

        docked.insert("DISPLAY1".to_string(), false);
        assert!(!main_is_docked(&displays, true, &docked));
        assert!(main_is_docked(&displays, false, &docked));
    }

    #[test]
    fn satellite_labels_are_stable_and_label_safe() {
        let first = label_for("\\\\.\\DISPLAY2");
        assert_eq!(first, label_for("\\\\.\\DISPLAY2"));
        assert_ne!(first, label_for("\\\\.\\DISPLAY3"));
        assert!(first.starts_with("dock-"));
        assert!(first.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
    }
}
