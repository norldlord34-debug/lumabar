//! Local journal for focus sessions and numeric history series.
//!
//! The bundle uses `focus_log` / `focus_summary` / `focus_stretches` for the
//! Pomodoro and Day Timeline widgets, and `history_append` / `history_series`
//! for trends such as the Storage projection. Both are written by the app
//! itself, so they live in one DPAPI-free file of measured values:
//! `%LOCALAPPDATA%\lumabar\journal.json`. Nothing here is sampled or invented;
//! an empty store returns zeros and empty lists, and every point comes from a
//! real session or a real measurement.
//!
//! Contract read from the 1.2.30 bundle:
//! - `focus_log`        `{started, secs, completed, taskId?, task?}`
//! - `focus_summary`    `{rounds, secs}` (rounds = completed sessions)
//! - `focus_stretches`  `[{started, secs, completed, taskId?, task?}]`
//! - `history_append`   `{points: [{series, at, value}]}`
//! - `history_series`   `[[at, value]]`

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

const MAX_HISTORY_PER_SERIES: usize = 10_000;
const MAX_FOCUS_SESSIONS: usize = 5_000;
const HOUR_MS: i64 = 3_600_000;

#[derive(Default, Serialize, Deserialize)]
struct Store {
    #[serde(default)]
    history: BTreeMap<String, Vec<(i64, f64)>>,
    #[serde(default)]
    focus: Vec<FocusSession>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FocusSession {
    started: i64,
    secs: i64,
    #[serde(default)]
    completed: bool,
    #[serde(default)]
    task_id: Option<String>,
    #[serde(default)]
    task: Option<String>,
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);

fn store_path() -> PathBuf {
    crate::settings::data_dir().join("journal.json")
}

fn load() -> Store {
    std::fs::read(store_path())
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Store>(&bytes).ok())
        .unwrap_or_default()
}

fn with_store<T>(f: impl FnOnce(&mut Store) -> T) -> T {
    let mut guard = match STORE.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    if guard.is_none() {
        *guard = Some(load());
    }
    f(guard.as_mut().expect("journal store"))
}

fn flush() {
    let bytes = with_store(|store| serde_json::to_vec(store).ok());
    if let Some(bytes) = bytes {
        let path = store_path();
        let tmp = path.with_extension("tmp");
        if std::fs::write(&tmp, bytes).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn value_as_i64(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_f64().map(|number| number.round() as i64))
}

/// Appends one point unless the newest point already covers the same bucket.
/// `min_gap_ms` keeps a frequently-read series (for example `storage.free`)
/// at one sample per bucket instead of one per poll. Returns whether the store
/// changed.
fn push_point(points: &mut Vec<(i64, f64)>, at: i64, value: f64, min_gap_ms: i64) -> bool {
    if !value.is_finite() || at <= 0 {
        return false;
    }
    if let Some(last) = points.last_mut() {
        if at < last.0 {
            // Out-of-order samples are ignored rather than reordering history.
            return false;
        }
        if min_gap_ms > 0 && at - last.0 < min_gap_ms {
            if at / min_gap_ms == last.0 / min_gap_ms {
                // One measurement per bucket: keep the first real sample so a
                // frequently polled series does not rewrite the file on every
                // small change.
                return false;
            }
        }
        if last.0 == at {
            if last.1 == value {
                return false;
            }
            last.1 = value;
            return true;
        }
    }
    points.push((at, value));
    if points.len() > MAX_HISTORY_PER_SERIES {
        let excess = points.len() - MAX_HISTORY_PER_SERIES;
        points.drain(0..excess);
    }
    true
}

/// Records a measured point from backend code (for example the system drive's
/// free bytes). Values inside the same `min_gap_ms` bucket replace each other.
pub fn record_history(series: &str, at: i64, value: f64, min_gap_ms: i64) {
    let series = series.trim();
    if series.is_empty() {
        return;
    }
    let changed = with_store(|store| {
        push_point(
            store.history.entry(series.to_string()).or_default(),
            at,
            value,
            min_gap_ms,
        )
    });
    if changed {
        crate::signals::record_history(series, at, value);
        flush();
    }
}

fn series_values(points: &[(i64, f64)], from: i64, to: i64) -> Vec<Value> {
    points
        .iter()
        .filter(|(at, _)| *at >= from && *at <= to)
        .map(|(at, value)| serde_json::json!([at, value]))
        .collect()
}

pub fn history_append(payload: &Value) -> Value {
    let points = payload
        .get("points")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut appended = 0usize;

    with_store(|store| {
        for point in points {
            let Some(series) = point.get("series").and_then(Value::as_str) else {
                continue;
            };
            let series = series.trim();
            if series.is_empty() {
                continue;
            }
            let Some(at) = point.get("at").and_then(value_as_i64) else {
                continue;
            };
            let Some(value) = point.get("value").and_then(Value::as_f64) else {
                continue;
            };
            if push_point(
                store.history.entry(series.to_string()).or_default(),
                at,
                value,
                0,
            ) {
                crate::signals::record_history(series, at, value);
                appended += 1;
            }
        }
    });

    if appended > 0 {
        flush();
    }
    serde_json::json!({ "ok": true, "appended": appended })
}

pub fn history_series(payload: &Value) -> Value {
    let series = payload
        .get("series")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if series.is_empty() {
        return serde_json::json!([]);
    }
    let from = payload.get("from").and_then(value_as_i64).unwrap_or(0);
    let to = payload
        .get("to")
        .and_then(value_as_i64)
        .unwrap_or_else(now_ms);

    with_store(|store| {
        store
            .history
            .get(&series)
            .map(|points| Value::Array(series_values(points, from, to)))
            .unwrap_or_else(|| serde_json::json!([]))
    })
}

pub fn focus_log(payload: &Value) -> Value {
    let started = payload
        .get("started")
        .and_then(value_as_i64)
        .unwrap_or_else(now_ms);
    let secs = payload
        .get("secs")
        .and_then(value_as_i64)
        .unwrap_or(0)
        .clamp(0, 86_400);
    if secs == 0 {
        return serde_json::json!({ "ok": true });
    }
    let completed = payload
        .get("completed")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let task_id = payload
        .get("taskId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let task = payload
        .get("task")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);

    crate::signals::record_focus(
        started,
        secs,
        completed,
        task_id.as_deref(),
        task.as_deref(),
    );
    with_store(|store| {
        store.focus.push(FocusSession {
            started,
            secs,
            completed,
            task_id,
            task,
        });
        if store.focus.len() > MAX_FOCUS_SESSIONS {
            let excess = store.focus.len() - MAX_FOCUS_SESSIONS;
            store.focus.drain(0..excess);
        }
    });
    flush();
    serde_json::json!({ "ok": true })
}

fn summarize(sessions: &[FocusSession], from: i64, to: i64) -> (u64, i64) {
    let in_range = sessions
        .iter()
        .filter(|session| session.started >= from && session.started <= to);
    let rounds = in_range.clone().filter(|session| session.completed).count() as u64;
    let secs = in_range.map(|session| session.secs).sum();
    (rounds, secs)
}

fn stretch_values(sessions: &[FocusSession], from: i64, to: i64) -> Vec<Value> {
    sessions
        .iter()
        .filter(|session| session.started >= from && session.started <= to)
        .map(|session| {
            serde_json::json!({
                "started": session.started,
                "secs": session.secs,
                "completed": session.completed,
                "taskId": session.task_id,
                "task": session.task,
            })
        })
        .collect()
}

fn range(payload: &Value) -> (i64, i64) {
    let from = payload.get("from").and_then(value_as_i64).unwrap_or(0);
    let to = payload
        .get("to")
        .and_then(value_as_i64)
        .unwrap_or_else(now_ms);
    (from, to)
}

pub fn focus_summary(payload: &Value) -> Value {
    let (from, to) = range(payload);
    with_store(|store| {
        let (rounds, secs) = summarize(&store.focus, from, to);
        serde_json::json!({ "rounds": rounds, "secs": secs })
    })
}

pub fn focus_stretches(payload: &Value) -> Value {
    let (from, to) = range(payload);
    with_store(|store| Value::Array(stretch_values(&store.focus, from, to)))
}

/// One sample per hour, used by `storage.free` in `get_storage_info`.
pub const HISTORY_HOURLY: i64 = HOUR_MS;

#[cfg(test)]
mod tests {
    use super::*;

    fn session(started: i64, secs: i64, completed: bool) -> FocusSession {
        FocusSession {
            started,
            secs,
            completed,
            task_id: None,
            task: None,
        }
    }

    #[test]
    fn focus_summary_counts_completed_rounds_and_measured_seconds() {
        let sessions = vec![
            session(1_000, 1_500, true),
            session(2_000, 600, false),
            session(3_000, 900, true),
            session(9_000, 300, true),
        ];
        // `secs` is measured focus time (including a skipped round); `rounds`
        // only counts sessions the user completed, which is what the UI labels
        // "focus rounds".
        assert_eq!(summarize(&sessions, 0, 5_000), (2, 3_000));
        assert_eq!(summarize(&sessions, 0, 2_500), (1, 2_100));
        assert_eq!(summarize(&sessions, 10_000, 20_000), (0, 0));
    }

    #[test]
    fn stretches_expose_the_fields_the_timeline_reads() {
        let sessions = vec![session(1_000, 1_500, true)];
        let values = stretch_values(&sessions, 0, 2_000);
        assert_eq!(values.len(), 1);
        assert_eq!(values[0]["started"], 1_000);
        assert_eq!(values[0]["secs"], 1_500);
        assert_eq!(values[0]["completed"], true);
        assert!(values[0]["taskId"].is_null());
    }

    #[test]
    fn history_points_stay_ordered_and_deduplicated() {
        let mut points = Vec::new();
        assert!(push_point(&mut points, 1_000, 10.0, 0));
        assert!(!push_point(&mut points, 1_000, 10.0, 0));
        assert!(push_point(&mut points, 1_000, 11.0, 0));
        assert_eq!(points, vec![(1_000, 11.0)]);
        assert!(push_point(&mut points, 2_000, 20.0, 0));
        assert!(!push_point(&mut points, 1_500, 15.0, 0));
        assert_eq!(points.len(), 2);
    }

    #[test]
    fn hourly_points_keep_the_first_sample_inside_the_bucket() {
        let mut points = Vec::new();
        assert!(push_point(&mut points, 3_600_000, 100.0, HISTORY_HOURLY));
        assert!(!push_point(
            &mut points,
            3_600_000 + 60_000,
            101.0,
            HISTORY_HOURLY
        ));
        assert_eq!(points, vec![(3_600_000, 100.0)]);
        assert!(push_point(&mut points, 7_200_000, 102.0, HISTORY_HOURLY));
        assert_eq!(points.len(), 2);
    }

    #[test]
    fn history_series_returns_timestamp_value_pairs_in_range() {
        let points = vec![(1_000, 10.0), (2_000, 20.0), (3_000, 30.0)];
        let values = series_values(&points, 1_500, 3_000);
        assert_eq!(
            values,
            vec![
                serde_json::json!([2_000, 20.0]),
                serde_json::json!([3_000, 30.0])
            ]
        );
    }
}
