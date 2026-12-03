//! Persistent signals, focus sessions and numeric history, written to the
//! original `signals.db` (same tables and columns) through one long-lived WAL
//! connection. Rows only come from real app activity: focus sessions logged by
//! the dock, measured history points, and events explicitly added by the UI.

use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::Duration;

const SCHEMA: &str = "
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

static CONN: Mutex<Option<Connection>> = Mutex::new(None);

fn db_path() -> std::path::PathBuf {
    crate::settings::official_dir().join("signals.db")
}

fn with_conn<T>(f: impl FnOnce(&mut Connection) -> Option<T>) -> Option<T> {
    let mut guard = CONN.lock().ok()?;
    if guard.is_none() {
        let conn = Connection::open(db_path()).ok()?;
        let _ = conn.busy_timeout(Duration::from_millis(2500));
        conn.execute_batch("PRAGMA journal_mode=WAL;").ok()?;
        conn.execute_batch(SCHEMA).ok()?;
        *guard = Some(conn);
    }
    f(guard.as_mut()?)
}

pub fn init() {
    let _ = with_conn(|_| Some(()));
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn text(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(str::to_string)
        .or_else(|| (!value.is_null()).then(|| value.to_string()))
}

fn insert_event(conn: &Connection, source: &str, event: &Value) -> bool {
    let kind = event.get("kind").and_then(Value::as_str).unwrap_or("event");
    let title = event
        .get("title")
        .and_then(Value::as_str)
        .or_else(|| event.get("key").and_then(Value::as_str))
        .unwrap_or(kind);
    let key = event.get("key").and_then(Value::as_str).unwrap_or(title);
    let at = event
        .get("at")
        .and_then(Value::as_i64)
        .unwrap_or_else(now_ms);
    let source = event
        .get("source")
        .and_then(Value::as_str)
        .unwrap_or(source);
    let detail = event.get("detail").and_then(text);
    let recurring = event.get("recurring").and_then(text);
    conn.execute(
        "INSERT OR REPLACE INTO events (source, kind, key, title, at, detail, recurring)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![source, kind, key, title, at, detail, recurring],
    )
    .is_ok()
}

pub fn add(payload: &Value) -> Value {
    let source = payload
        .get("source")
        .and_then(Value::as_str)
        .unwrap_or("app");
    let events = payload
        .get("events")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let added = with_conn(|conn| {
        let mut added = 0;
        for event in &events {
            if insert_event(conn, source, event) {
                added += 1;
            }
        }
        Some(added)
    })
    .unwrap_or(0);
    json!({ "ok": true, "added": added })
}

fn replace_events(payload: &Value, prefix: Option<&str>) -> Value {
    let source = payload
        .get("source")
        .and_then(Value::as_str)
        .unwrap_or("app");
    let events = payload
        .get("events")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let added = with_conn(|conn| {
        let tx = conn.transaction().ok()?;
        match prefix {
            Some(prefix) => tx
                .execute(
                    "DELETE FROM events WHERE source = ?1 AND key LIKE ?2",
                    params![source, format!("{}%", prefix)],
                )
                .ok()?,
            None => tx
                .execute("DELETE FROM events WHERE source = ?1", params![source])
                .ok()?,
        };
        let mut added = 0;
        for event in &events {
            if insert_event(&tx, source, event) {
                added += 1;
            }
        }
        tx.commit().ok()?;
        Some(added)
    })
    .unwrap_or(0);
    json!({ "ok": true, "added": added })
}

pub fn sync(payload: &Value) -> Value {
    replace_events(payload, None)
}

/// Replace only the rows owned by one feed. Calendar sync uses a key prefix
/// (`ics:<feed-id>:`) so a failed feed keeps its last good events while the
/// other feeds still update and a removed feed can delete just its own rows.
pub fn replace_feed(payload: &Value) -> Value {
    let prefix = payload.get("prefix").and_then(Value::as_str).unwrap_or("");
    if prefix.is_empty() {
        return sync(payload);
    }
    replace_events(payload, Some(prefix))
}

pub fn events(payload: &Value) -> Value {
    let from = payload.get("from").and_then(Value::as_i64).unwrap_or(0);
    let to = payload
        .get("to")
        .and_then(Value::as_i64)
        .unwrap_or_else(now_ms);
    let rows = with_conn(|conn| {
        let mut stmt = conn
            .prepare(
                "SELECT source, kind, key, title, at, detail, recurring
                 FROM events WHERE at >= ?1 AND at <= ?2 ORDER BY at",
            )
            .ok()?;
        let mapped = stmt
            .query_map(params![from, to], |row| {
                Ok(json!({
                    "source": row.get::<_, String>(0)?,
                    "kind": row.get::<_, String>(1)?,
                    "key": row.get::<_, String>(2)?,
                    "title": row.get::<_, String>(3)?,
                    "at": row.get::<_, i64>(4)?,
                    "detail": row.get::<_, Option<String>>(5)?,
                    "recurring": row.get::<_, Option<String>>(6)?,
                }))
            })
            .ok()?;
        Some(mapped.flatten().collect::<Vec<Value>>())
    })
    .unwrap_or_default();
    Value::Array(rows)
}

pub fn claim(payload: &Value) -> Value {
    let rule = payload
        .get("rule")
        .and_then(Value::as_str)
        .unwrap_or("rule");
    let keys: Vec<String> = payload
        .get("keys")
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let cooldown = payload
        .get("cooldownMs")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .max(0);
    let now = now_ms();
    let claimed = with_conn(|conn| {
        let mut claimed = Vec::new();
        for key in &keys {
            let previous: Option<i64> = conn
                .query_row(
                    "SELECT at FROM fired WHERE rule = ?1 AND key = ?2",
                    params![rule, key],
                    |row| row.get(0),
                )
                .ok();
            if previous.map_or(true, |at| now - at >= cooldown) {
                let _ = conn.execute(
                    "INSERT OR REPLACE INTO fired (rule, key, at) VALUES (?1, ?2, ?3)",
                    params![rule, key, now],
                );
                claimed.push(key.clone());
            }
        }
        Some(claimed)
    })
    .unwrap_or_default();
    // The frontend calls `.includes(key)` on this result, so the wire shape is
    // a bare array of the keys this call actually claimed.
    json!(claimed)
}

pub fn record_focus(
    started: i64,
    secs: i64,
    completed: bool,
    task_id: Option<&str>,
    task: Option<&str>,
) {
    let _ = with_conn(|conn| {
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM focus
                 WHERE started = ?1 AND secs = ?2 AND IFNULL(task_id, '') = IFNULL(?3, '')",
                params![started, secs, task_id],
                |row| row.get(0),
            )
            .unwrap_or(0);
        if exists == 0 {
            let _ = conn.execute(
                "INSERT INTO focus (started, secs, completed, task_id, task)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![started, secs, completed as i64, task_id, task],
            );
        }
        Some(())
    });
}

pub fn record_history(series: &str, at: i64, value: f64) {
    let _ = with_conn(|conn| {
        let _ = conn.execute(
            "INSERT OR REPLACE INTO history (series, at, value) VALUES (?1, ?2, ?3)",
            params![series, at, value],
        );
        Some(())
    });
}
