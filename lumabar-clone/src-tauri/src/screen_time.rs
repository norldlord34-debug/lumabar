//! Real Screen Time tracking.
//!
//! A sampler in the main process records the foreground application once per
//! second while the user is at the keyboard. Five minutes without input is not
//! counted, so an idle machine does not inflate the day. Samples are aggregated
//! per local day, hour and executable, then persisted to
//! `%LOCALAPPDATA%\lumabar\screen_time.json`.
//!
//! When there is no data the payloads contain zeros because nothing has been
//! measured yet, not because a value was invented. Keys are lowercase
//! executable stems, which is what the frontend uses as `app.key`.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Default, Serialize, Deserialize)]
struct Store {
    /// day (`YYYY-MM-DD`) -> app key -> seconds in each of the 24 local hours
    days: HashMap<String, HashMap<String, [u64; 24]>>,
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);

fn store_path() -> std::path::PathBuf {
    crate::settings::data_dir().join("screen_time.json")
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
    f(guard.as_mut().expect("screen time store"))
}

/// Persists the in-memory samples. Called every minute by the sampler and from
/// the command that reads a day, so an abrupt exit loses at most a minute.
pub fn flush() {
    let bytes = with_store(|store| serde_json::to_vec(store).ok());
    if let Some(bytes) = bytes {
        let path = store_path();
        let tmp = path.with_extension("tmp");
        if std::fs::write(&tmp, bytes).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

#[repr(C)]
#[derive(Default)]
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

#[link(name = "kernel32")]
extern "system" {
    fn GetLocalTime(time: *mut SystemTime);
}

fn local_now() -> (String, usize) {
    let mut time = SystemTime::default();
    unsafe { GetLocalTime(&mut time) };
    (
        format!("{:04}-{:02}-{:02}", time.year, time.month, time.day),
        (time.hour as usize).min(23),
    )
}

/// Adds `delta` days to a `YYYY-MM-DD` string using the civil-date algorithm.
fn shift_day(day: &str, delta: i64) -> Option<String> {
    let mut parts = day.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: i64 = parts.next()?.parse().ok()?;
    let date: i64 = parts.next()?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&date) {
        return None;
    }

    // Howard Hinnant's days_from_civil / civil_from_days.
    let y = year - i64::from(month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + date - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let z = era * 146_097 + doe - 719_468 + delta;

    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + i64::from(m <= 2);

    Some(format!("{y:04}-{m:02}-{d:02}"))
}

fn valid_day(day: &str) -> bool {
    let mut parts = day.split('-');
    matches!(
        (parts.next(), parts.next(), parts.next(), parts.next()),
        (Some(y), Some(m), Some(d), None)
            if y.len() == 4
                && m.len() == 2
                && d.len() == 2
                && y.chars().all(|c| c.is_ascii_digit())
                && m.chars().all(|c| c.is_ascii_digit())
                && d.chars().all(|c| c.is_ascii_digit())
    )
}

/// Records one second of foreground use for `app` at the current local time.
pub fn record(app: &str) {
    let key = app.trim().to_lowercase();
    if key.is_empty() {
        return;
    }
    let (day, hour) = local_now();
    with_store(|store| {
        let apps = store.days.entry(day).or_default();
        let hours = apps.entry(key).or_insert([0u64; 24]);
        hours[hour] += 1;
    });
}

fn display_name(key: &str) -> String {
    let mut chars = key.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => key.to_string(),
    }
}

fn totals(apps: &HashMap<String, [u64; 24]>) -> u64 {
    apps.values().flat_map(|hours| hours.iter()).sum()
}

fn app_list(apps: &HashMap<String, [u64; 24]>) -> Vec<serde_json::Value> {
    let mut list: Vec<(&String, u64)> = apps
        .iter()
        .map(|(key, hours)| (key, hours.iter().sum::<u64>()))
        .filter(|(_, secs)| *secs > 0)
        .collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    list.into_iter()
        .map(|(key, secs)| {
            serde_json::json!({
                "key": key,
                "name": display_name(key),
                "secs": secs,
                "iconDataUrl": serde_json::Value::Null,
            })
        })
        .collect()
}

fn hour_list(apps: &HashMap<String, [u64; 24]>) -> Vec<serde_json::Value> {
    (0..24)
        .map(|hour| {
            let mut per_app: Vec<(&String, u64)> = apps
                .iter()
                .filter_map(|(key, hours)| {
                    let secs = hours[hour];
                    (secs > 0).then_some((key, secs))
                })
                .collect();
            per_app.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
            let secs: u64 = per_app.iter().map(|(_, secs)| *secs).sum();
            let apps: Vec<serde_json::Value> = per_app
                .into_iter()
                .map(|(key, secs)| serde_json::json!([key, secs]))
                .collect();
            serde_json::json!({ "hour": hour, "secs": secs, "apps": apps })
        })
        .collect()
}

/// Payload of `screen_time_day`: totals, the previous day's total and the
/// per-hour breakdown the timeline reads.
pub fn day_payload(requested: Option<&str>) -> serde_json::Value {
    flush();
    let today = local_now().0;
    let day = requested
        .filter(|value| valid_day(value))
        .map(str::to_string)
        .unwrap_or_else(|| today.clone());
    let previous = shift_day(&day, -1);

    let (apps, previous_total) = with_store(|store| {
        let apps = store.days.get(&day).cloned().unwrap_or_default();
        let previous_total = previous
            .as_ref()
            .and_then(|date| store.days.get(date))
            .map(totals)
            .unwrap_or(0);
        (apps, previous_total)
    });

    let total = totals(&apps);
    let longest = apps
        .iter()
        .map(|(key, hours)| (key, hours.iter().sum::<u64>()))
        .max_by_key(|(_, secs)| *secs)
        .filter(|(_, secs)| *secs > 0)
        .map(|(key, _)| key.clone());

    serde_json::json!({
        "day": day,
        "totalSecs": total,
        "previousTotalSecs": previous_total,
        "longestApp": longest,
        "hours": hour_list(&apps),
        "apps": app_list(&apps),
    })
}

/// `screen_time_hours` returns the same 24-entry timeline.
pub fn hours_payload(day: Option<&str>) -> serde_json::Value {
    day_payload(day)["hours"].clone()
}

/// Seven days ending at `end`, plus the total of the seven before them.
pub fn week_payload(end: Option<&str>) -> serde_json::Value {
    let today = local_now().0;
    let end = end
        .filter(|value| valid_day(value))
        .map(str::to_string)
        .unwrap_or(today);

    let mut days = Vec::new();
    let mut previous_total = 0u64;
    for offset in -13..=0i64 {
        let Some(date) = shift_day(&end, offset) else {
            continue;
        };
        let total = with_store(|store| store.days.get(&date).map(totals).unwrap_or(0));
        if offset < -6 {
            previous_total += total;
        } else {
            days.push(serde_json::json!({ "date": date, "totalSecs": total }));
        }
    }

    serde_json::json!({
        "end": end,
        "days": days,
        "previousTotalSecs": previous_total,
    })
}

/// Dock tile: today's total (optionally for one app) and 24 hourly numbers,
/// which is exactly what the sparkline indexes.
pub fn tile_payload(app: Option<&str>) -> serde_json::Value {
    let (day, _) = local_now();
    let filter = app
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_lowercase);

    let apps = with_store(|store| store.days.get(&day).cloned().unwrap_or_default());
    let secs = match filter.as_deref() {
        Some(key) => apps.get(key).map(|hours| hours.iter().sum()).unwrap_or(0),
        None => totals(&apps),
    };
    let hours: Vec<u64> = (0..24)
        .map(|hour| match filter.as_deref() {
            Some(key) => apps.get(key).map(|hours| hours[hour]).unwrap_or(0),
            None => apps.values().map(|hours| hours[hour]).sum(),
        })
        .collect();

    serde_json::json!({
        "app": filter.as_deref().map(|key| serde_json::json!({
            "key": key,
            "name": display_name(key),
            "iconDataUrl": serde_json::Value::Null,
        })),
        "secs": secs,
        "hours": hours,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_arithmetic_crosses_months_and_years() {
        assert_eq!(shift_day("2024-03-01", -1).as_deref(), Some("2024-02-29"));
        assert_eq!(shift_day("2023-03-01", -1).as_deref(), Some("2023-02-28"));
        assert_eq!(shift_day("2024-12-31", 1).as_deref(), Some("2025-01-01"));
        assert_eq!(shift_day("2025-01-01", -1).as_deref(), Some("2024-12-31"));
        assert!(shift_day("not-a-date", 0).is_none());
    }

    #[test]
    fn payloads_have_the_shapes_the_ui_reads() {
        let day = day_payload(Some("2024-05-06"));
        assert_eq!(day["day"], "2024-05-06");
        assert_eq!(day["hours"].as_array().unwrap().len(), 24);
        assert!(day["totalSecs"].is_u64());
        assert!(day["previousTotalSecs"].is_u64());
        assert!(day["apps"].is_array());

        let week = week_payload(Some("2024-05-06"));
        assert_eq!(week["days"].as_array().unwrap().len(), 7);
        assert!(week["previousTotalSecs"].is_u64());

        let hours = hours_payload(Some("2024-05-06"));
        assert_eq!(hours.as_array().unwrap().len(), 24);

        let tile = tile_payload(None);
        assert_eq!(tile["hours"].as_array().unwrap().len(), 24);
        assert!(tile["secs"].is_u64());
        assert!(tile["app"].is_null());
    }

    #[test]
    fn recorded_seconds_are_attributed_to_the_current_hour() {
        // A key no other test uses, attributed through the same public path.
        record("lumabar-screen-time-test");
        let (day, hour) = local_now();
        let payload = day_payload(Some(&day));
        let entry = payload["hours"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["hour"].as_u64() == Some(hour as u64))
            .expect("current hour");
        assert!(entry["secs"].as_u64().unwrap() >= 1);

        // Clean the synthetic sample so it cannot skew a later read.
        with_store(|store| {
            if let Some(apps) = store.days.get_mut(&day) {
                apps.remove("lumabar-screen-time-test");
            }
        });
        flush();
    }
}
