//! WhatsApp Desktop state read through UI Automation.
//!
//! The widget's WhatsApp tile and popover need the real window state, not a
//! synthesized message. This module finds the WhatsApp window, reads its UIA
//! tree, and only emits a message when the chat list exposes a clock for it.
//! `atMs` is therefore reconstructed from the visible time label (with a
//! day rollover when that clock would be in the future); when there is no time
//! label the message is omitted instead of inventing one.

use serde_json::{json, Value};

use crate::uia;
use crate::win32;

const UIA_LIST_ITEM: i32 = 50007;
const MAX_MESSAGES: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatMessage {
    pub at_ms: i64,
    pub title: String,
    pub text: String,
}

fn clock_in(token: &str) -> Option<(u32, u32)> {
    let token = token.trim_matches(|c: char| {
        !c.is_ascii_digit()
            && c != ':'
            && c != ' '
            && c != 'a'
            && c != 'p'
            && c != 'A'
            && c != 'P'
            && c != 'M'
            && c != 'm'
    });
    let (clock, suffix) = token
        .split_once(' ')
        .map(|(clock, suffix)| (clock, Some(suffix)))
        .unwrap_or((token, None));
    let (hour, minute) = clock.split_once(':')?;
    if minute.len() != 2 || hour.is_empty() || hour.len() > 2 {
        return None;
    }
    let mut hour: u32 = hour.parse().ok()?;
    let minute: u32 = minute.parse().ok()?;
    if minute > 59 {
        return None;
    }
    let suffix = suffix.map(str::trim).unwrap_or("").to_ascii_uppercase();
    if suffix == "PM" && hour < 12 {
        hour += 12;
    } else if suffix == "AM" && hour == 12 {
        hour = 0;
    }
    if hour > 23 {
        return None;
    }
    Some((hour, minute))
}

/// Finds a clock in a UIA label. Handles `12:34`, `2:05 PM` and labels such as
/// `Alice, see you, 12:34`.
pub fn parse_clock(text: &str) -> Option<(u32, u32)> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    for (index, token) in tokens.iter().enumerate() {
        let candidate = if token.contains(':') {
            match tokens.get(index + 1) {
                Some(suffix)
                    if suffix.eq_ignore_ascii_case("AM") || suffix.eq_ignore_ascii_case("PM") =>
                {
                    format!("{} {}", token, suffix)
                }
                _ => token.to_string(),
            }
        } else if index + 1 < tokens.len() && token.chars().all(|c| c.is_ascii_digit()) {
            format!("{} {}", token, tokens[index + 1])
        } else {
            continue;
        };
        if let Some(clock) = clock_in(&candidate) {
            return Some(clock);
        }
    }
    None
}

#[repr(C)]
#[derive(Clone, Copy)]
struct SystemTime {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FileTime {
    low: u32,
    high: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLocalTime(out: *mut SystemTime);
    fn TzSpecificLocalTimeToSystemTime(
        timezone: *const core::ffi::c_void,
        utc: *const SystemTime,
        out: *mut SystemTime,
    ) -> i32;
    fn SystemTimeToFileTime(time: *const SystemTime, out: *mut FileTime) -> i32;
}

fn previous_day(year: u16, month: u16, day: u16) -> (u16, u16, u16) {
    if day > 1 {
        return (year, month, day - 1);
    }
    if month > 1 {
        let previous_month = month - 1;
        let days = match previous_month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            _ => {
                if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                    29
                } else {
                    28
                }
            }
        };
        return (year, previous_month, days);
    }
    (year.saturating_sub(1), 12, 31)
}

/// Converts a local wall clock, optionally on a previous day, to Unix ms.
fn epoch_for_local_clock(hour: u32, minute: u32, days_back: u16) -> Option<i64> {
    unsafe {
        let mut local: SystemTime = std::mem::zeroed();
        GetLocalTime(&mut local);
        let mut year = local.year;
        let mut month = local.month;
        let mut day = local.day;
        for _ in 0..days_back {
            (year, month, day) = previous_day(year, month, day);
        }
        let local = SystemTime {
            year,
            month,
            day,
            hour: hour as u16,
            minute: minute as u16,
            second: 0,
            milliseconds: 0,
            ..local
        };
        let mut utc: SystemTime = std::mem::zeroed();
        if TzSpecificLocalTimeToSystemTime(std::ptr::null(), &local, &mut utc) == 0 {
            return None;
        }
        let mut file_time: FileTime = std::mem::zeroed();
        if SystemTimeToFileTime(&utc, &mut file_time) == 0 {
            return None;
        }
        let ticks = ((file_time.high as u64) << 32) | file_time.low as u64;
        let ms = ticks / 10_000;
        const EPOCH: u64 = 11_644_473_600_000;
        ms.checked_sub(EPOCH).map(|value| value as i64)
    }
}

fn now_ms() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

/// Resolves a visible clock to a timestamp. WhatsApp shows `HH:MM` for today
/// and the same format for yesterday when the label says so. A clock that is
/// ahead of now by more than a minute belongs to the previous day.
fn resolve_clock(text: &str, now: i64, days_back: u16) -> Option<i64> {
    let (hour, minute) = parse_clock(text)?;
    let mut days_back = days_back;
    let mut timestamp = epoch_for_local_clock(hour, minute, days_back)?;
    if timestamp > now + 60_000 {
        days_back += 1;
        timestamp = epoch_for_local_clock(hour, minute, days_back)?;
    }
    Some(timestamp)
}

/// Splits the accessible name of a chat-list item. WhatsApp exposes the title,
/// preview and clock either on separate lines or separated by commas.
fn split_chat_label(name: &str) -> Option<(String, String, String)> {
    let lines: Vec<&str> = name
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    if lines.len() >= 3 {
        let time = lines[lines.len() - 1];
        if !is_time_label(time) {
            return None;
        }
        return Some((
            lines[0].to_string(),
            lines[1..lines.len() - 1].join(" "),
            time.to_string(),
        ));
    }
    if lines.len() == 2 {
        if !is_time_label(lines[1]) {
            return None;
        }
        return Some((lines[0].to_string(), String::new(), lines[1].to_string()));
    }

    let parts: Vec<&str> = name.split(',').map(str::trim).collect();
    if parts.len() >= 3 {
        let time = parts[parts.len() - 1].to_string();
        if is_time_label(&time) {
            return Some((
                parts[0].to_string(),
                parts[1..parts.len() - 1].join(", "),
                time,
            ));
        }
    }
    let tokens: Vec<&str> = name.split_whitespace().collect();
    if let Some(time) = tokens.last() {
        if tokens.len() > 1 && is_time_label(time) {
            return Some((
                tokens[..tokens.len() - 1].join(" "),
                String::new(),
                (*time).to_string(),
            ));
        }
    }
    None
}

/// True only for a field that is essentially just a time, not for a message
/// preview that happens to mention a clock. This is what keeps `atMs` from
/// being invented from text such as “nos vemos a las 5:30”.
fn is_time_label(text: &str) -> bool {
    let lower = text.trim().to_lowercase();
    if lower.is_empty() {
        return false;
    }
    let without_day = lower
        .replace("yesterday", "")
        .replace("ayer", "")
        .trim()
        .to_string();
    if without_day.is_empty() || parse_clock(&without_day).is_none() {
        return false;
    }
    without_day
        .chars()
        .filter(|c| c.is_alphabetic() && !matches!(c.to_ascii_lowercase(), 'a' | 'p' | 'm'))
        .collect::<String>()
        .trim()
        .is_empty()
}

pub fn parse_chat_entry(name: &str, now: i64) -> Option<ChatMessage> {
    let (title, text, time_text) = split_chat_label(name)?;
    if title.is_empty() {
        return None;
    }
    let lower = name.to_lowercase();
    let days_back = if lower.contains("yesterday") { 1 } else { 0 };
    let at_ms = resolve_clock(&time_text, now, days_back)?;
    Some(ChatMessage { at_ms, title, text })
}

pub fn parse_unread_from_title(title: &str) -> u32 {
    let bytes: Vec<char> = title.chars().collect();
    for (index, c) in bytes.iter().enumerate() {
        if *c != '(' && *c != '[' {
            continue;
        }
        let closing = if *c == '(' { ')' } else { ']' };
        let mut digits = String::new();
        for next in bytes.iter().skip(index + 1) {
            if *next == closing {
                if let Ok(value) = digits.parse::<u32>() {
                    return value;
                }
                break;
            }
            if !next.is_ascii_digit() {
                break;
            }
            digits.push(*next);
        }
    }
    0
}

fn unread_marker(text: &str) -> Option<u32> {
    let lower = text.to_lowercase();
    if !lower.contains("unread") && !lower.contains("new message") {
        return None;
    }
    lower
        .split(|c: char| !c.is_ascii_digit())
        .find_map(|part| part.parse::<u32>().ok())
        .filter(|value| *value > 0)
}

pub fn empty_state() -> Value {
    json!({
        "found": false,
        "unread": 0,
        "icon": Value::Null,
        "messages": [],
    })
}

fn is_whatsapp_window(process: &str, title: &str) -> bool {
    let process = process.to_ascii_lowercase();
    if process == "whatsapp.exe" {
        return true;
    }
    // A browser tab titled "WhatsApp" is not the desktop app. Accept an exact
    // title only for a non-browser host (for example ApplicationFrameHost).
    title.trim().eq_ignore_ascii_case("whatsapp")
        && !matches!(
            process.as_str(),
            "chrome.exe"
                | "msedge.exe"
                | "brave.exe"
                | "firefox.exe"
                | "opera.exe"
                | "vivaldi.exe"
                | "arc.exe"
        )
}

fn whatsapp_window() -> Option<win32::WindowItem> {
    win32::list_open_windows().into_iter().find(|window| {
        let process = window
            .process_path
            .as_deref()
            .unwrap_or("")
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or("");
        is_whatsapp_window(process, &window.title)
    })
}

pub fn state() -> Value {
    let Some(window) = whatsapp_window() else {
        return empty_state();
    };

    let icon =
        win32::get_window_icon_data_url(window.hwnd as isize, window.process_path.as_deref());
    let title_unread = parse_unread_from_title(&window.title);
    let mut messages: Vec<ChatMessage> = Vec::new();
    let mut unread = title_unread;

    if let Some(automation) = uia::automation() {
        if let Some(root) = uia::element_from_handle(&automation, window.hwnd as isize) {
            let now = now_ms();
            let mut rows: Vec<(i32, ChatMessage)> = Vec::new();
            for element in uia::descendants(&automation, &root) {
                let info = uia::info(&element);
                if info.name.is_empty() {
                    continue;
                }
                if let Some(value) = unread_marker(&info.item_status) {
                    unread = unread.max(value);
                }
                if let Some(value) = unread_marker(&info.name) {
                    unread = unread.max(value);
                }
                if info.control_type != UIA_LIST_ITEM {
                    continue;
                }
                if let Some(message) = parse_chat_entry(&info.name, now) {
                    rows.push((info.top, message));
                }
            }
            rows.sort_by_key(|(top, message)| (*top, -message.at_ms));
            let mut seen: Vec<(String, String, i64)> = Vec::new();
            for (_, message) in rows {
                let key = (message.title.clone(), message.text.clone(), message.at_ms);
                if seen.contains(&key) {
                    continue;
                }
                seen.push(key);
                messages.push(message);
                if messages.len() == MAX_MESSAGES {
                    break;
                }
            }
        }
    }

    json!({
        "found": true,
        "unread": unread,
        "icon": icon,
        "messages": messages
            .into_iter()
            .map(|message| json!({
                "atMs": message.at_ms,
                "title": message.title,
                "text": message.text,
            }))
            .collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_unread_from_window_title() {
        assert_eq!(parse_unread_from_title("(3) WhatsApp"), 3);
        assert_eq!(parse_unread_from_title("WhatsApp"), 0);
        assert_eq!(parse_unread_from_title("WhatsApp (12)"), 12);
        assert_eq!(parse_unread_from_title("[4] WhatsApp"), 4);
    }

    #[test]
    fn parses_twelve_and_twenty_four_hour_clocks() {
        assert_eq!(parse_clock("12:34"), Some((12, 34)));
        assert_eq!(parse_clock("2:05 PM"), Some((14, 5)));
        assert_eq!(parse_clock("12:05 AM"), Some((0, 5)));
        assert_eq!(parse_clock("Alice, see you, 09:15"), Some((9, 15)));
        assert_eq!(parse_clock("12/05/2026"), None);
        assert_eq!(parse_clock("no time here"), None);
    }

    #[test]
    fn requires_a_visible_clock_for_a_message() {
        let now = now_ms();
        assert!(parse_chat_entry("Alice\nHello there", now).is_none());
        let message = parse_chat_entry("Alice\nHello there\n14:05", now).expect("message");
        assert_eq!(message.title, "Alice");
        assert_eq!(message.text, "Hello there");
        assert!(message.at_ms <= now + 60_000);
        assert!(message.at_ms > now - 25 * 60 * 60 * 1000);
    }

    #[test]
    fn a_clock_inside_the_preview_is_not_a_message_time() {
        let now = now_ms();
        assert!(parse_chat_entry("Alice\nLet's meet at 5:30", now).is_none());
        assert!(parse_chat_entry("Alice\nVemonos ás 5:30", now).is_none());
        let message = parse_chat_entry("Alice\nVemonos ás 5:30\n14:05", now).expect("message");
        assert_eq!(message.text, "Vemonos ás 5:30");
    }

    #[test]
    fn comma_separated_chat_labels_keep_the_preview() {
        let now = now_ms();
        let message = parse_chat_entry("Bob, on my way, 08:30", now).expect("message");
        assert_eq!(message.title, "Bob");
        assert_eq!(message.text, "on my way");
    }

    #[test]
    fn empty_state_is_explicit() {
        let state = empty_state();
        assert_eq!(state["found"], false);
        assert_eq!(state["unread"], 0);
        assert!(state["icon"].is_null());
        assert_eq!(state["messages"].as_array().map(Vec::len), Some(0));
    }

    #[test]
    fn browser_tabs_are_not_the_desktop_window() {
        assert!(is_whatsapp_window("WhatsApp.exe", "(3) WhatsApp"));
        assert!(is_whatsapp_window("ApplicationFrameHost.exe", "WhatsApp"));
        assert!(!is_whatsapp_window("chrome.exe", "WhatsApp"));
        assert!(!is_whatsapp_window("brave.exe", "WhatsApp Web"));
    }

    /// Live probe: only runs with `cargo test -- --ignored`. It never fails the
    /// suite when WhatsApp is not installed or closed; it prints the observed
    /// state so the reader can see the real payload.
    #[test]
    #[ignore]
    fn live_whatsapp_state() {
        let state = state();
        println!("whatsapp_state = {state}");
    }
}
