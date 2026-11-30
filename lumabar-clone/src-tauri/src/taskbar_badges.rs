//! Taskbar badges read through UI Automation.
//!
//! On Windows 11 the taskbar buttons are XAML peers under
//! `Windows.UI.Composition.DesktopWindowContentBridge`, not direct children of
//! `Shell_TrayWnd`. Their `AutomationId` is `Appid: <AppUserModelID>` and the
//! badge count, when present, is in `ItemStatus` or the accessible name. This
//! module scans those peers, resolves the owning window by AUMID / executable
//! path / visible label, and draws the overlay from the measured count.
//!
//! Window counts ("3 ventanas en ejecución") are explicitly not badges. A
//! machine with no badge returns `[]`; a count is never inferred from an icon.

use base64::Engine as _;
use serde_json::{json, Value};

use crate::uia;
use crate::win32;

const SIZE: u32 = 32;

fn first_number(text: &str) -> Option<u32> {
    let digits: String = text
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

/// Reads a badge count from the text Windows exposes.
///
/// A count needs an unread/notification marker, or to be the whole text. Window
/// counts (`3 ventanas en ejecución`) and app titles such as `7-Zip` are not
/// badges, so they are rejected before a number is used.
pub fn parse_badge_count(raw: &str) -> Option<u32> {
    let text = raw.trim();
    if text.is_empty() {
        return None;
    }
    let lower = text.to_lowercase();
    let marked = lower.contains("unread")
        || lower.contains("notification")
        || lower.contains("notificaci")
        || lower.contains("sin leer")
        || lower.contains("new message")
        || lower.contains("nuevo mensaje")
        || lower.contains("pending");
    if !marked && (lower.contains("ventana") || lower.contains("window")) {
        return None;
    }

    let number = first_number(text)?;
    if number == 0 || number > 9999 {
        return None;
    }
    if marked {
        return Some(number);
    }

    let cleaned = text.trim_end_matches('+').trim();
    if cleaned.chars().all(|c| c.is_ascii_digit()) && cleaned.len() <= 4 {
        return Some(number);
    }
    None
}

/// Combines entries for the same target window, keeping the largest count when
/// both taskbar roots (composition bridge and input site) expose the same peer.
pub fn merge_counts(entries: &[(isize, u32)]) -> Vec<(isize, u32)> {
    let mut merged: Vec<(isize, u32)> = Vec::new();
    for (hwnd, count) in entries {
        if *hwnd == 0 || *count == 0 {
            continue;
        }
        match merged.iter_mut().find(|(existing, _)| existing == hwnd) {
            Some((_, current)) => *current = (*current).max(*count),
            None => merged.push((*hwnd, *count)),
        }
    }
    merged.sort_by_key(|(hwnd, _)| *hwnd);
    merged
}

fn strip_state_suffix(name: &str) -> String {
    let mut value = name.trim().to_string();
    for suffix in [" anclado", " pinned"] {
        if value.to_lowercase().ends_with(suffix) {
            value.truncate(value.len() - suffix.len());
        }
    }
    // "App: 3 ventanas en ejecución" -> "App"
    if let Some((before, after)) = value.split_once(':') {
        let lower = after.to_lowercase();
        if lower.contains("ventana") || lower.contains("window") {
            value = before.to_string();
        }
    }
    // "Chrome (2)" is a window count in the accessible name, not a badge.
    let mut without_counts = String::new();
    let mut depth = 0;
    let mut buffer = String::new();
    for c in value.chars() {
        match c {
            '(' => {
                depth += 1;
                buffer.clear();
            }
            ')' if depth > 0 => {
                depth -= 1;
                if !buffer.chars().all(|value| value.is_ascii_digit()) {
                    without_counts.push('(');
                    without_counts.push_str(&buffer);
                    without_counts.push(')');
                }
                buffer.clear();
            }
            _ if depth > 0 => buffer.push(c),
            _ => without_counts.push(c),
        }
    }
    without_counts
        .trim()
        .trim_matches(|c: char| c == '-' || c == '–' || c == '—' || c == ':' || c == ',')
        .trim()
        .to_string()
}

struct WindowContext {
    hwnd: isize,
    title: String,
    app_name: String,
    process_path: String,
    aumid: Option<String>,
    stem: String,
}

fn context_from(window: &win32::WindowItem) -> WindowContext {
    let process_path = window.process_path.clone().unwrap_or_default();
    let stem = process_path
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("")
        .trim_end_matches(".exe")
        .to_ascii_lowercase();
    WindowContext {
        hwnd: window.hwnd as isize,
        title: window.title.to_lowercase(),
        app_name: window.app_name.to_lowercase(),
        process_path: process_path.to_lowercase(),
        aumid: win32::process_application_id(window.pid).map(|value| value.to_lowercase()),
        stem,
    }
}

fn label_matches(label: &str, window: &WindowContext) -> bool {
    if label.is_empty() {
        return false;
    }
    let label = label.to_lowercase();
    window.title == label
        || window.app_name == label
        || window.title.starts_with(&format!("{} -", label))
        || window.title.ends_with(&format!(" - {}", label))
}

fn stem_matches_app_id(stem: &str, app_id: &str) -> bool {
    if stem.len() < 4
        || matches!(
            stem,
            "app" | "exe" | "host" | "system" | "windows" | "application"
        )
    {
        return false;
    }
    app_id
        .split(['.', '!', '\\', '/', '_'])
        .any(|segment| segment.eq_ignore_ascii_case(stem))
}

/// Resolves the taskbar peer to the window(s) the dock can show a badge on.
/// The AUMID and executable path are exact. When an unpackaged process does not
/// publish an AUMID, the visible label and finally the executable name are used;
/// a grouped button can therefore badge every window of that process, which is
/// preferable to inventing a single owner.
fn resolve_targets(
    app_id: &str,
    label: &str,
    windows: &[WindowContext],
) -> Vec<isize> {
    let app_id = app_id.trim().to_ascii_lowercase();
    if app_id.is_empty() {
        return Vec::new();
    }

    let mut targets: Vec<isize> = windows
        .iter()
        .filter(|window| window.aumid.as_deref() == Some(app_id.as_str()))
        .map(|window| window.hwnd)
        .collect();
    if targets.is_empty() && (app_id.contains(":\\") || app_id.ends_with(".exe")) {
        targets = windows
            .iter()
            .filter(|window| window.process_path == app_id)
            .map(|window| window.hwnd)
            .collect();
    }
    if targets.is_empty() {
        targets = windows
            .iter()
            .filter(|window| label_matches(label, window))
            .map(|window| window.hwnd)
            .collect();
    }
    if targets.is_empty() {
        targets = windows
            .iter()
            .filter(|window| stem_matches_app_id(&window.stem, &app_id))
            .map(|window| window.hwnd)
            .collect();
    }
    targets.sort_unstable();
    targets.dedup();
    targets
}

fn count_of(info: &uia::BadgeInfo) -> Option<u32> {
    parse_badge_count(&info.item_status).or_else(|| parse_badge_count(&info.name))
}

const GLYPHS: [(char, [u8; 5]); 11] = [
    ('0', [0b111, 0b101, 0b101, 0b101, 0b111]),
    ('1', [0b010, 0b110, 0b010, 0b010, 0b111]),
    ('2', [0b111, 0b001, 0b111, 0b100, 0b111]),
    ('3', [0b111, 0b001, 0b111, 0b001, 0b111]),
    ('4', [0b101, 0b101, 0b111, 0b001, 0b001]),
    ('5', [0b111, 0b100, 0b111, 0b001, 0b111]),
    ('6', [0b111, 0b100, 0b111, 0b101, 0b111]),
    ('7', [0b111, 0b001, 0b001, 0b001, 0b001]),
    ('8', [0b111, 0b101, 0b111, 0b101, 0b111]),
    ('9', [0b111, 0b101, 0b111, 0b001, 0b111]),
    ('+', [0b000, 0b010, 0b111, 0b010, 0b000]),
];

fn glyph(c: char) -> [u8; 5] {
    GLYPHS
        .iter()
        .find(|(glyph, _)| *glyph == c)
        .map(|(_, rows)| *rows)
        .unwrap_or([0; 5])
}

fn badge_text(count: u32) -> String {
    if count > 99 {
        "99+".to_string()
    } else {
        count.to_string()
    }
}

/// Draws a red circular overlay with white digits. It is generated from the
/// measured count, so a badge never claims a number the taskbar did not report.
pub fn badge_png(count: u32) -> Option<Vec<u8>> {
    if count == 0 {
        return None;
    }
    let text = badge_text(count);
    let scale: i32 = match text.chars().count() {
        1 => 6,
        2 => 4,
        _ => 3,
    };
    let glyph_advance = 3 * scale;
    let gap = scale;
    let text_width = text.chars().count() as i32 * glyph_advance
        + (text.chars().count() as i32 - 1) * gap;
    let text_height = 5 * scale;
    let start_x = (SIZE as i32 - text_width) / 2;
    let start_y = (SIZE as i32 - text_height) / 2;

    let mut pixels = vec![0u8; (SIZE * SIZE * 4) as usize];
    let radius = 15.0f32;
    let center = 15.5f32;
    for y in 0..SIZE as i32 {
        for x in 0..SIZE as i32 {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            if dx * dx + dy * dy <= radius * radius {
                let index = ((y as u32 * SIZE + x as u32) * 4) as usize;
                pixels[index] = 255;
                pixels[index + 1] = 59;
                pixels[index + 2] = 48;
                pixels[index + 3] = 255;
            }
        }
    }

    for (position, c) in text.chars().enumerate() {
        let rows = glyph(c);
        let origin_x = start_x + position as i32 * (glyph_advance + gap);
        for (row, bits) in rows.iter().enumerate() {
            for column in 0..3 {
                if bits & (1 << (2 - column)) == 0 {
                    continue;
                }
                for sy in 0..scale {
                    for sx in 0..scale {
                        let x = origin_x + column * scale + sx;
                        let y = start_y + row as i32 * scale + sy;
                        if x < 0 || y < 0 || x >= SIZE as i32 || y >= SIZE as i32 {
                            continue;
                        }
                        let index = ((y as u32 * SIZE + x as u32) * 4) as usize;
                        pixels[index] = 255;
                        pixels[index + 1] = 255;
                        pixels[index + 2] = 255;
                        pixels[index + 3] = 255;
                    }
                }
            }
        }
    }

    let mut output = Vec::new();
    let mut encoder = png::Encoder::new(&mut output, SIZE, SIZE);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(&pixels).ok()?;
    writer.finish().ok()?;
    Some(output)
}

pub fn badge_data_url(count: u32) -> Option<String> {
    let png = badge_png(count)?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(png);
    Some(format!("data:image/png;base64,{}", encoded))
}

/// Reads every taskbar button and returns `{hwnd, icon}` for those that expose a
/// badge. The same peer can appear under two composition roots, so entries are
/// deduplicated by target window.
pub fn list() -> Vec<Value> {
    let Some(automation) = uia::automation() else {
        return Vec::new();
    };
    let windows: Vec<WindowContext> = win32::list_open_windows()
        .iter()
        .map(context_from)
        .collect();
    let mut entries: Vec<(isize, u32)> = Vec::new();

    for taskbar in win32::taskbar_windows() {
        let mut roots = vec![taskbar];
        roots.extend(
            uia::child_windows(taskbar)
                .into_iter()
                .filter(|child| {
                    child
                        .class_name
                        .contains("Windows.UI.Composition.DesktopWindowContentBridge")
                        || child.class_name.contains("MSTaskListWClass")
                })
                .map(|child| child.hwnd),
        );

        for root in roots {
            let Some(root) = uia::element_from_handle(&automation, root) else {
                continue;
            };
            for element in uia::descendants(&automation, &root) {
                let info = uia::badge_info(&element);
                if !info.class_name.contains("TaskListButton") {
                    continue;
                }
                let Some(count) = count_of(&info) else {
                    continue;
                };
                if info.hwnd != 0 {
                    entries.push((info.hwnd, count));
                    continue;
                }
                let app_id = info
                    .automation_id
                    .strip_prefix("Appid: ")
                    .unwrap_or("");
                let label = strip_state_suffix(&info.name);
                for target in resolve_targets(app_id, &label, &windows) {
                    entries.push((target, count));
                }
            }
        }
    }

    merge_counts(&entries)
        .into_iter()
        .filter_map(|(hwnd, count)| {
            badge_data_url(count).map(|icon| json!({ "hwnd": hwnd, "icon": icon }))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(
        hwnd: isize,
        title: &str,
        path: &str,
        aumid: Option<&str>,
    ) -> WindowContext {
        let stem = path
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or("")
            .trim_end_matches(".exe")
            .to_ascii_lowercase();
        WindowContext {
            hwnd,
            title: title.to_lowercase(),
            app_name: title.to_lowercase(),
            process_path: path.to_lowercase(),
            aumid: aumid.map(str::to_lowercase),
            stem,
        }
    }

    #[test]
    fn parses_measured_badge_text_only() {
        assert_eq!(parse_badge_count("3 unread messages"), Some(3));
        assert_eq!(parse_badge_count("WhatsApp: 3 notificaciones"), Some(3));
        assert_eq!(parse_badge_count("12"), Some(12));
        assert_eq!(parse_badge_count("99+"), Some(99));
        assert_eq!(parse_badge_count("9:41"), None);
        assert_eq!(parse_badge_count("7-Zip"), None);
        assert_eq!(parse_badge_count(""), None);
        assert_eq!(parse_badge_count("0 unread"), None);
        assert_eq!(
            parse_badge_count("Explorador de archivos: 3 ventanas en ejecución"),
            None
        );
        assert_eq!(parse_badge_count("Google Chrome (2) anclado"), None);
    }

    #[test]
    fn strips_taskbar_state_without_eating_the_app_name() {
        assert_eq!(
            strip_state_suffix("Explorador de archivos: 3 ventanas en ejecución anclado"),
            "Explorador de archivos"
        );
        assert_eq!(strip_state_suffix("Google Chrome (2) anclado"), "Google Chrome");
        assert_eq!(strip_state_suffix("WhatsApp anclado"), "WhatsApp");
        assert_eq!(strip_state_suffix("Outlook (new) anclado"), "Outlook (new)");
        assert_eq!(
            strip_state_suffix("2 - Brave: 1 ventana en ejecución"),
            "2 - Brave"
        );
    }

    #[test]
    fn merges_buttons_and_keeps_the_largest_count() {
        let entries = vec![(10, 2), (10, 5), (20, 7), (0, 9)];
        assert_eq!(merge_counts(&entries), vec![(10, 5), (20, 7)]);
    }

    #[test]
    fn resolves_packaged_windows_by_exact_aumid() {
        let windows = vec![
            window(
                10,
                "notes - Notepad",
                r"C:\Windows\Notepad.exe",
                Some("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App"),
            ),
            window(20, "Other", r"C:\Other\other.exe", None),
        ];
        assert_eq!(
            resolve_targets(
                "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App",
                "Bloc de notas",
                &windows
            ),
            vec![10]
        );
    }

    #[test]
    fn resolves_unpackaged_windows_by_label_or_process() {
        let windows = vec![
            window(10, "lulu - Brave", r"C:\Brave\brave.exe", None),
            window(20, "Media - Brave", r"C:\Brave\brave.exe", None),
        ];
        assert_eq!(
            resolve_targets("Brave.UserData.Profile1", "lulu - Brave", &windows),
            vec![10]
        );
        assert_eq!(
            resolve_targets("Brave.UserData.Profile28", "unknown", &windows),
            vec![10, 20]
        );
    }

    #[test]
    fn badge_is_a_32px_png_data_url() {
        let png = badge_png(7).expect("badge png");
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        let decoder = png::Decoder::new(std::io::Cursor::new(&png));
        let reader = decoder.read_info().expect("png info");
        assert_eq!(reader.info().width, SIZE);
        assert_eq!(reader.info().height, SIZE);

        let url = badge_data_url(7).expect("data url");
        assert!(url.starts_with("data:image/png;base64,"));
    }

    #[test]
    fn three_digits_use_99_plus() {
        assert_eq!(badge_text(120), "99+");
        assert!(badge_png(120).is_some());
    }

    /// Live probe: only runs with `cargo test -- --ignored`. It prints the
    /// taskbar peers and the badge entries actually resolved.
    #[test]
    #[ignore]
    fn live_taskbar_badges() {
        let badges = list();
        println!(
            "taskbar_windows = {}, badges = {}",
            win32::taskbar_windows().len(),
            badges.len()
        );
        println!("taskbar_badges = {}", serde_json::json!(badges));
    }

    /// Prints the taskbar peer tree, open-window AUMIDs and the badge resolution
    /// for every peer that reports a count. A zero-badge result can therefore be
    /// told apart from a taskbar that publishes nothing.
    #[test]
    #[ignore]
    fn live_taskbar_uia_sample() {
        let Some(automation) = uia::automation() else {
            println!("uia unavailable");
            return;
        };
        let windows: Vec<WindowContext> = win32::list_open_windows()
            .iter()
            .map(context_from)
            .collect();
        for taskbar in win32::taskbar_windows() {
            let mut roots = vec![taskbar];
            roots.extend(
                uia::child_windows(taskbar)
                    .into_iter()
                    .filter(|child| {
                        child
                            .class_name
                            .contains("Windows.UI.Composition.DesktopWindowContentBridge")
                            || child.class_name.contains("MSTaskListWClass")
                    })
                    .map(|child| child.hwnd),
            );
            for root in roots {
                let Some(root) = uia::element_from_handle(&automation, root) else {
                    continue;
                };
                for element in uia::descendants(&automation, &root) {
                    let info = uia::badge_info(&element);
                    if !info.class_name.contains("TaskListButton") {
                        continue;
                    }
                    let app_id = info
                        .automation_id
                        .strip_prefix("Appid: ")
                        .unwrap_or("");
                    let label = strip_state_suffix(&info.name);
                    let count = count_of(&info);
                    if count.is_some() {
                        println!(
                            "peer appid={:?} label={:?} count={:?} targets={:?}",
                            app_id,
                            label,
                            count,
                            resolve_targets(app_id, &label, &windows)
                        );
                    }
                }
            }
        }
    }
}
