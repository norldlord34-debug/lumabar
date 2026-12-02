//! Read-only aggregation of Claude Code's **local** token usage.
//!
//! Claude Code writes one JSONL transcript per session under
//! `~/.claude/projects`. This module reads only `timestamp`, `model` and the
//! `usage` counters from those lines; message content is never retained or
//! returned. When the directory does not exist, or has no assistant usage, the
//! widget receives an explicit `not_configured` contract instead of a fake
//! zero.

use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const FIVE_HOURS: u64 = 5 * 60 * 60;
const SEVEN_DAYS: u64 = 7 * 24 * 60 * 60;
const MAX_FILES: usize = 400;
const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Default)]
struct Totals {
    five_hour: u64,
    seven_day: u64,
    by_model: std::collections::HashMap<String, u64>,
    files: usize,
}

fn config_dir_from(env_dir: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    if let Some(dir) = env_dir.map(str::trim).filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    home.map(|h| PathBuf::from(h).join(".claude"))
}

fn config_dir() -> Option<PathBuf> {
    let env_dir = std::env::var("CLAUDE_CONFIG_DIR").ok();
    let home = std::env::var("USERPROFILE")
        .ok()
        .or_else(|| std::env::var("HOME").ok());
    config_dir_from(env_dir.as_deref(), home.as_deref())
}

fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(true)
}

fn collect_jsonl(dir: &Path, out: &mut Vec<PathBuf>) {
    if out.len() >= MAX_FILES {
        return;
    }
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        if out.len() >= MAX_FILES {
            return;
        }
        let path = entry.path();
        if is_symlink(&path) {
            continue;
        }
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => collect_jsonl(&path, out),
            Ok(kind) if kind.is_file() => {
                if path.extension().and_then(|e| e.to_str()) == Some("jsonl") {
                    out.push(path);
                }
            }
            _ => {}
        }
    }
}

/// Converts an RFC 3339 timestamp with a `Z` or `±HH:MM` offset to Unix
/// seconds. Returns `None` for anything that is not a real calendar date.
fn parse_rfc3339(value: &str) -> Option<u64> {
    let value = value.trim();
    let (date, rest) = value.split_once('T')?;
    let mut date_parts = date.split('-');
    let year: i64 = date_parts.next()?.parse().ok()?;
    let month: u32 = date_parts.next()?.parse().ok()?;
    let day: u32 = date_parts.next()?.parse().ok()?;
    if date_parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }

    let (time, offset_secs) = if let Some(time) = rest.strip_suffix('Z') {
        (time, 0i64)
    } else if let Some(time) = rest.strip_suffix("+00:00") {
        (time, 0i64)
    } else if let Some((time, offset)) = rest.rsplit_once('+') {
        (time, parse_offset(offset)?)
    } else if let Some((time, offset)) = rest.rsplit_once('-') {
        (time, -parse_offset(offset)?)
    } else {
        (rest, 0i64)
    };

    let mut clock = time.split(':');
    let hour: u32 = clock.next()?.parse().ok()?;
    let minute: u32 = clock.next()?.parse().ok()?;
    let seconds_part = clock.next()?;
    let second: u32 = seconds_part
        .split_once('.')
        .map(|(s, _)| s)
        .unwrap_or(seconds_part)
        .parse()
        .ok()?;
    if clock.next().is_some() || hour > 23 || minute > 59 || second > 60 {
        return None;
    }

    let days = days_from_civil(year, month, day);
    let seconds = days * 86_400 + hour as i64 * 3_600 + minute as i64 * 60 + second as i64;
    let adjusted = seconds.checked_sub(offset_secs)?;
    u64::try_from(adjusted).ok()
}

fn parse_offset(value: &str) -> Option<i64> {
    let (hours, minutes) = value.split_once(':')?;
    let hours: i64 = hours.parse().ok()?;
    let minutes: i64 = minutes.parse().ok()?;
    if hours > 23 || minutes > 59 {
        return None;
    }
    Some(hours * 3_600 + minutes * 60)
}

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant's
/// `days_from_civil`, public domain).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400;
    let month = month as i64;
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn usage_from_line(line: &str) -> Option<(u64, u64, Option<String>)> {
    let value: Value = serde_json::from_str(line).ok()?;
    let timestamp = value.get("timestamp")?.as_str()?;
    let when = parse_rfc3339(timestamp)?;
    let usage = value
        .get("message")
        .and_then(|message| message.get("usage"))
        .or_else(|| value.get("usage"))?;
    if !usage.is_object() {
        return None;
    }
    let count = |name: &str| usage.get(name).and_then(Value::as_u64).unwrap_or(0);
    let tokens = count("input_tokens")
        + count("output_tokens")
        + count("cache_creation_input_tokens")
        + count("cache_read_input_tokens");
    if tokens == 0 {
        return None;
    }
    let model = value
        .get("message")
        .and_then(|message| message.get("model"))
        .or_else(|| value.get("model"))
        .and_then(Value::as_str)
        .filter(|model| !model.is_empty())
        .map(str::to_string);
    Some((when, tokens, model))
}

fn scan_at(dir: &Path, now: u64) -> Totals {
    let mut totals = Totals::default();
    let projects = dir.join("projects");
    let mut files = Vec::new();
    collect_jsonl(&projects, &mut files);
    // Also accept a flat directory, useful for tests and future Claude versions.
    if files.is_empty() {
        collect_jsonl(dir, &mut files);
    }
    totals.files = files.len();

    for path in files {
        let metadata = match fs::metadata(&path) {
            Ok(metadata) => metadata,
            Err(_) => continue,
        };
        if metadata.len() > MAX_FILE_BYTES {
            continue;
        }
        let content = match fs::read_to_string(&path) {
            Ok(content) => content,
            Err(_) => continue,
        };
        for line in content.lines().filter(|line| !line.trim().is_empty()) {
            let (when, tokens, model) = match usage_from_line(line) {
                Some(parsed) => parsed,
                None => continue,
            };
            if when > now || when + SEVEN_DAYS < now {
                continue;
            }
            totals.seven_day = totals.seven_day.saturating_add(tokens);
            if when + FIVE_HOURS >= now {
                totals.five_hour = totals.five_hour.saturating_add(tokens);
            }
            if let Some(model) = model {
                *totals.by_model.entry(model).or_insert(0) += tokens;
            }
        }
    }
    totals
}

fn contract(dir: Option<&Path>, now: u64) -> Value {
    let totals = match dir {
        Some(dir) if dir.is_dir() => scan_at(dir, now),
        _ => Totals::default(),
    };

    if totals.files == 0 {
        return json!({
            "status": "not_configured",
            "source": "claude-code",
            "fiveHourTokens": 0,
            "sevenDayTokens": 0,
            "topModel": serde_json::Value::Null,
            "topModelTokens": 0,
            "costUsd": serde_json::Value::Null,
            "message": "Claude Code has not written local usage on this computer"
        });
    }

    let (top_model, top_tokens) = totals
        .by_model
        .iter()
        .max_by_key(|(_, tokens)| **tokens)
        .map(|(model, tokens)| (Some(model.clone()), *tokens))
        .unwrap_or((None, 0));

    json!({
        "status": "ok",
        "source": "claude-code",
        "fiveHourTokens": totals.five_hour,
        "sevenDayTokens": totals.seven_day,
        "topModel": top_model,
        "topModelTokens": top_tokens,
        "costUsd": serde_json::Value::Null,
        "message": if totals.seven_day == 0 {
            json!("Claude Code has no usage in the last seven days")
        } else {
            Value::Null
        }
    })
}

pub fn local_usage() -> Value {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    contract(config_dir().as_deref(), now)
}

/// Whether Claude Code has written any transcript on this computer. Used only
/// for the explicit disconnected state; no transcript content is inspected.
pub fn has_local_session() -> bool {
    let dir = match config_dir() {
        Some(dir) => dir,
        None => return false,
    };
    let mut files = Vec::new();
    collect_jsonl(&dir.join("projects"), &mut files);
    !files.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("lumabar-claude-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("projects").join("demo")).unwrap();
        dir
    }

    #[test]
    fn parses_utc_and_offsets() {
        assert_eq!(parse_rfc3339("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(
            parse_rfc3339("2026-11-30T12:00:00.123Z"),
            Some(1_796_040_000)
        );
        assert_eq!(
            parse_rfc3339("2026-11-30T13:00:00+01:00"),
            Some(1_796_040_000)
        );
        assert_eq!(parse_rfc3339("not-a-date"), None);
    }

    #[test]
    fn sums_only_recent_usage_and_model() {
        let dir = fixture_dir("recent");
        let now = parse_rfc3339("2026-11-30T13:00:00Z").unwrap();
        fs::write(
            dir.join("projects/demo/session.jsonl"),
            [
                r#"{"timestamp":"2026-11-30T12:59:00Z","message":{"model":"claude-sonnet-4","usage":{"input_tokens":10,"output_tokens":5,"cache_read_input_tokens":100}}}"#,
                r#"{"timestamp":"2026-11-30T08:00:00Z","message":{"model":"claude-sonnet-4","usage":{"input_tokens":1,"output_tokens":1}}}"#,
                r#"{"timestamp":"2026-11-28T08:00:00Z","message":{"model":"claude-sonnet-4","usage":{"input_tokens":10,"output_tokens":0}}}"#,
                r#"{"timestamp":"2026-11-01T08:00:00Z","message":{"model":"claude-opus-4","usage":{"input_tokens":999,"output_tokens":999}}}"#,
                r#"{"timestamp":"2026-11-30T12:58:00Z","type":"user","message":{"role":"user","content":"must not be read"}}"#,
            ]
            .join("\n"),
        )
        .unwrap();

        let value = contract(Some(&dir), now);
        assert_eq!(value["status"], "ok");
        assert_eq!(value["fiveHourTokens"], 117);
        assert_eq!(value["sevenDayTokens"], 127);
        assert_eq!(value["topModel"], "claude-sonnet-4");
        assert_eq!(value["topModelTokens"], 127);
        assert_eq!(value["source"], "claude-code");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_directory_is_explicit() {
        let dir = fixture_dir("missing");
        let value = contract(Some(&dir.join("does-not-exist")), 0);
        assert_eq!(value["status"], "not_configured");
        assert_eq!(value["fiveHourTokens"], 0);
        assert_eq!(value["sevenDayTokens"], 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn empty_transcripts_are_not_a_fake_zero_session() {
        let dir = fixture_dir("empty");
        fs::write(dir.join("projects/demo/session.jsonl"), "").unwrap();
        let value = contract(Some(&dir), 0);
        assert_eq!(value["status"], "ok");
        assert_eq!(value["sevenDayTokens"], 0);
        assert!(value["message"].as_str().unwrap().contains("no usage"));
        let _ = fs::remove_dir_all(&dir);
    }
}
