//! Real Screen Time tracking.
//!
//! A sampler in the main process records the foreground application once per
//! second while the user is at the keyboard. Five minutes without input is not
//! counted, so an idle machine does not inflate the day. Samples are aggregated
//! per local day, hour and executable, then persisted to
//! `%APPDATA%\com.lumabar.dock\screentime.db` using the original schema.
//!
//! When there is no data the payloads contain zeros because nothing has been
//! measured yet, not because a value was invented. Keys are lowercase
//! executable stems, which is what the frontend uses as `app.key`.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

const SCHEMA: &str = "
PRAGMA journal_mode=WAL;
CREATE TABLE IF NOT EXISTS usage (
  day TEXT NOT NULL, hour INTEGER NOT NULL, app TEXT NOT NULL, secs INTEGER NOT NULL,
  PRIMARY KEY (day, hour, app));
CREATE TABLE IF NOT EXISTS apps (app TEXT PRIMARY KEY, name TEXT NOT NULL, path TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS days (
  day TEXT PRIMARY KEY, switches INTEGER NOT NULL DEFAULT 0,
  longest_secs INTEGER NOT NULL DEFAULT 0, longest_app TEXT, first_secs INTEGER);
CREATE TABLE IF NOT EXISTS sites (
  day TEXT NOT NULL, site TEXT NOT NULL, secs INTEGER NOT NULL, PRIMARY KEY (day, site));
CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
";

#[derive(Default, Serialize, Deserialize, Clone)]
struct Store {
    /// day (`YYYY-MM-DD`) -> app key -> seconds in each of the 24 local hours
    days: HashMap<String, HashMap<String, [u64; 24]>>,
    /// app stem -> real executable path
    #[serde(default)]
    paths: HashMap<String, String>,
    #[serde(default)]
    switches: HashMap<String, u32>,
    /// seconds since local midnight of the first sample of the day
    #[serde(default)]
    first: HashMap<String, u32>,
    #[serde(default)]
    sites: HashMap<String, HashMap<String, u64>>,
    #[serde(default)]
    sites_on: bool,
    #[serde(skip)]
    last_app: Option<String>,
    #[serde(skip)]
    last_day: Option<String>,
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);
static CONN: Mutex<Option<rusqlite::Connection>> = Mutex::new(None);

fn db_path() -> std::path::PathBuf {
    crate::settings::official_dir().join("screentime.db")
}

/// One long-lived connection: keeping it open is what keeps `-wal` and `-shm`
/// alive while the app runs, exactly like the original.
fn with_conn<T>(f: impl FnOnce(&mut rusqlite::Connection) -> Option<T>) -> Option<T> {
    let mut guard = CONN.lock().ok()?;
    if guard.is_none() {
        let conn = rusqlite::Connection::open(db_path()).ok()?;
        let _ = conn.busy_timeout(Duration::from_millis(2500));
        conn.execute_batch(SCHEMA).ok()?;
        *guard = Some(conn);
    }
    f(guard.as_mut()?)
}

fn stem_from_key(key: &str, path: Option<&str>) -> String {
    let source = path.filter(|value| !value.trim().is_empty()).unwrap_or(key);
    std::path::Path::new(source)
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_lowercase())
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| key.to_lowercase())
}

fn db_key(stem: &str, paths: &HashMap<String, String>) -> String {
    paths
        .get(stem)
        .map(|path| path.trim().to_lowercase())
        .filter(|path| !path.is_empty())
        .unwrap_or_else(|| stem.to_string())
}

fn load() -> Store {
    let mut store = Store::default();
    let _ = with_conn(|conn| {
        let mut key_to_stem: HashMap<String, String> = HashMap::new();
        if let Ok(mut stmt) = conn.prepare("SELECT app, path FROM apps") {
            if let Ok(rows) = stmt.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            }) {
                for (app, path) in rows.flatten() {
                    let stem = stem_from_key(&app, Some(&path));
                    key_to_stem.insert(app, stem.clone());
                    if !path.trim().is_empty() {
                        store.paths.insert(stem, path);
                    }
                }
            }
        }
        if let Ok(mut stmt) = conn.prepare("SELECT day, hour, app, secs FROM usage") {
            if let Ok(rows) = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            }) {
                for (day, hour, app, secs) in rows.flatten() {
                    if (0..24).contains(&hour) && secs > 0 {
                        let stem = key_to_stem
                            .get(&app)
                            .cloned()
                            .unwrap_or_else(|| stem_from_key(&app, None));
                        store
                            .days
                            .entry(day)
                            .or_default()
                            .entry(stem)
                            .or_insert([0u64; 24])[hour as usize] = secs as u64;
                    }
                }
            }
        }
        if let Ok(mut stmt) = conn.prepare("SELECT day, switches, first_secs FROM days") {
            if let Ok(rows) = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, Option<i64>>(2)?,
                ))
            }) {
                for (day, switches, first_secs) in rows.flatten() {
                    if switches > 0 {
                        store.switches.insert(day.clone(), switches as u32);
                    }
                    if let Some(secs) = first_secs.filter(|value| *value >= 0) {
                        store.first.insert(day, secs.min(u32::MAX as i64) as u32);
                    }
                }
            }
        }
        if let Ok(mut stmt) = conn.prepare("SELECT day, site, secs FROM sites") {
            if let Ok(rows) = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            }) {
                for (day, site, secs) in rows.flatten() {
                    if secs > 0 {
                        store
                            .sites
                            .entry(day)
                            .or_default()
                            .entry(site)
                            .and_modify(|value| *value += secs as u64)
                            .or_insert(secs as u64);
                    }
                }
            }
        }
        store.sites_on = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'sites'",
                [],
                |row| row.get::<_, String>(0),
            )
            .ok()
            .map(|value| value == "1")
            .unwrap_or(false);
        Some(())
    });

    if store.days.is_empty() {
        let legacy = crate::settings::data_dir().join("screen_time.json");
        if let Some(old) = std::fs::read(legacy)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Store>(&bytes).ok())
        {
            if !old.days.is_empty() {
                store.days = old.days;
                store.paths = old.paths;
                store.switches = old.switches;
                store.first = old.first;
                store.sites = old.sites;
                store.sites_on = old.sites_on;
            }
        }
    }
    store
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
    let snapshot = with_store(|store| store.clone());
    flush_store(&snapshot);
}

fn flush_store(store: &Store) {
    let _ = with_conn(|conn| {
        let tx = conn.transaction().ok()?;
        tx.execute("DELETE FROM usage", []).ok()?;
        tx.execute("DELETE FROM days", []).ok()?;
        tx.execute("DELETE FROM sites", []).ok()?;
        for (day, apps) in &store.days {
            let mut longest: Option<(&str, u64)> = None;
            for (stem, hours) in apps {
                let total: u64 = hours.iter().sum();
                if total > 0 && longest.map_or(true, |(_, secs)| total > secs) {
                    longest = Some((stem.as_str(), total));
                }
                let key = db_key(stem, &store.paths);
                for (hour, secs) in hours.iter().enumerate() {
                    if *secs == 0 {
                        continue;
                    }
                    let _ = tx.execute(
                        "INSERT OR REPLACE INTO usage (day, hour, app, secs) VALUES (?1, ?2, ?3, ?4)",
                        rusqlite::params![day, hour as i64, key, *secs as i64],
                    );
                }
                let path = store.paths.get(stem).cloned().unwrap_or_default();
                let _ = tx.execute(
                    "INSERT OR REPLACE INTO apps (app, name, path) VALUES (?1, ?2, ?3)",
                    rusqlite::params![key, display_name(stem), path],
                );
            }
            let (longest_secs, longest_app) = longest
                .map(|(stem, secs)| (secs as i64, Some(db_key(stem, &store.paths))))
                .unwrap_or((0, None));
            let switches = *store.switches.get(day).unwrap_or(&0) as i64;
            let first = store.first.get(day).map(|value| *value as i64);
            let _ = tx.execute(
                "INSERT OR REPLACE INTO days (day, switches, longest_secs, longest_app, first_secs) VALUES (?1, ?2, ?3, ?4, ?5)",
                rusqlite::params![day, switches, longest_secs, longest_app, first],
            );
        }
        for (day, sites) in &store.sites {
            for (site, secs) in sites {
                if *secs > 0 {
                    let _ = tx.execute(
                        "INSERT OR REPLACE INTO sites (day, site, secs) VALUES (?1, ?2, ?3)",
                        rusqlite::params![day, site, *secs as i64],
                    );
                }
            }
        }
        if store.sites_on {
            let _ = tx.execute(
                "INSERT OR REPLACE INTO settings (key, value) VALUES ('sites', '1')",
                [],
            );
        } else {
            let _ = tx.execute("DELETE FROM settings WHERE key = 'sites'", []);
        }
        tx.commit().ok()?;
        Some(())
    });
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

fn local_now() -> (String, usize, u32) {
    let mut time = SystemTime::default();
    unsafe { GetLocalTime(&mut time) };
    let hour = (time.hour as usize).min(23);
    (
        format!("{:04}-{:02}-{:02}", time.year, time.month, time.day),
        hour,
        hour as u32 * 3600 + time.minute as u32 * 60 + time.second as u32,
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
pub fn record(app: &str, path: &str) {
    let key = app.trim().to_lowercase();
    if key.is_empty() {
        return;
    }
    let path = path.trim();
    let (day, hour, second) = local_now();
    with_store(|store| {
        store.first.entry(day.clone()).or_insert(second);
        if store.last_day.as_deref() != Some(day.as_str()) {
            store.last_day = Some(day.clone());
            store.last_app = None;
        }
        if let Some(previous) = store.last_app.replace(key.clone()) {
            if previous != key {
                *store.switches.entry(day.clone()).or_default() += 1;
            }
        }
        if !path.is_empty() {
            store.paths.insert(key.clone(), path.to_string());
        }
        let apps = store.days.entry(day).or_default();
        let hours = apps.entry(key).or_insert([0u64; 24]);
        hours[hour] += 1;
    });
}

/// Browser process stems whose window titles are used (like the original) to
/// count sites by name. Unknown titles fall into "Other pages"; no URL or page
/// title is stored.
const BROWSER_STEMS: &[&str] = &[
    "chrome",
    "msedge",
    "brave",
    "firefox",
    "opera",
    "vivaldi",
    "arc",
    "zen",
    "librewolf",
    "waterfox",
    "chromium",
    "thorium",
];

const SITE_NAMES: &[&str] = &[
    "Google Docs",
    "Google Drive",
    "Google Calendar",
    "Google Maps",
    "Stack Overflow",
    "Hacker News",
    "ChatGPT",
    "Claude",
    "YouTube",
    "GitHub",
    "Google",
    "Gmail",
    "Twitter",
    "Reddit",
    "Facebook",
    "Instagram",
    "LinkedIn",
    "Netflix",
    "Twitch",
    "Discord",
    "WhatsApp",
    "Wikipedia",
    "Amazon",
    "Notion",
    "Figma",
    "Spotify",
    "Kick",
    "TikTok",
    "Pinterest",
    "Medium",
    "Substack",
    "Outlook",
    "Teams",
    "Slack",
    "Trello",
    "Jira",
    "Linear",
    "Vercel",
    "Netlify",
    "Cloudflare",
    "Microsoft",
    "Apple",
];

pub fn record_title(app: &str, title: &str) {
    if !BROWSER_STEMS.contains(&app.trim().to_lowercase().as_str()) {
        return;
    }
    let Some(site) = site_from_title(title) else {
        return;
    };
    let (day, _, _) = local_now();
    with_store(|store| {
        if store.sites_on {
            *store.sites.entry(day).or_default().entry(site).or_insert(0) += 1;
        }
    });
}

fn site_from_title(title: &str) -> Option<String> {
    let title = title.trim();
    if title.is_empty() {
        return None;
    }
    let lower = title.to_lowercase();
    for name in SITE_NAMES {
        if lower.contains(&name.to_lowercase()) {
            return Some((*name).to_string());
        }
    }
    Some("Other pages".to_string())
}

pub fn set_sites(on: bool) {
    with_store(|store| {
        store.sites_on = on;
        if !on {
            store.sites.clear();
        }
    });
    flush();
}

pub fn sites_enabled() -> bool {
    with_store(|store| store.sites_on)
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

    let (apps, previous_total, switches, first_secs, sites, sites_on) = with_store(|store| {
        let apps = store.days.get(&day).cloned().unwrap_or_default();
        let previous_total = previous
            .as_ref()
            .and_then(|date| store.days.get(date))
            .map(totals)
            .unwrap_or(0);
        let switches = *store.switches.get(&day).unwrap_or(&0);
        let first_secs = store.first.get(&day).copied();
        let mut sites: Vec<(String, u64)> = store
            .sites
            .get(&day)
            .map(|values| {
                values
                    .iter()
                    .map(|(site, secs)| (site.clone(), *secs))
                    .collect()
            })
            .unwrap_or_default();
        sites.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        (
            apps,
            previous_total,
            switches,
            first_secs,
            sites,
            store.sites_on,
        )
    });

    let total = totals(&apps);
    let longest = apps
        .iter()
        .map(|(key, hours)| (key, hours.iter().sum::<u64>()))
        .max_by_key(|(_, secs)| *secs)
        .filter(|(_, secs)| *secs > 0)
        .map(|(key, secs)| (key.clone(), secs));

    serde_json::json!({
        "day": day,
        "totalSecs": total,
        "previousTotalSecs": previous_total,
        "longestApp": longest.as_ref().map(|(key, _)| key.clone()),
        "longestSecs": longest.as_ref().map(|(_, secs)| *secs).unwrap_or(0),
        "switches": switches,
        "firstSecs": first_secs,
        "sitesOn": sites_on,
        "sites": sites
            .into_iter()
            .map(|(site, secs)| serde_json::json!({ "site": site, "secs": secs }))
            .collect::<Vec<_>>(),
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
    let (day, _, _) = local_now();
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
        record("lumabar-screen-time-test", "");
        let (day, hour, _) = local_now();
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

#[cfg(test)]
mod site_tests {
    use super::site_from_title;

    #[test]
    fn browser_titles_map_to_known_site_names() {
        assert_eq!(
            site_from_title("GitHub - user/repo - Brave").as_deref(),
            Some("GitHub")
        );
        assert_eq!(
            site_from_title("Absi Live Stream - Watch Live on KICK - Brave").as_deref(),
            Some("Kick")
        );
        assert_eq!(
            site_from_title("Google Docs - Brave").as_deref(),
            Some("Google Docs")
        );
    }

    #[test]
    fn unknown_titles_are_bucketed_without_leaking_the_title() {
        assert_eq!(
            site_from_title("A private page - Chrome").as_deref(),
            Some("Other pages")
        );
        assert_eq!(site_from_title("   "), None);
    }
}
