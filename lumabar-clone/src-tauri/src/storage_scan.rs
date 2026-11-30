//! Real Storage scan for the Storage widget.
//!
//! The 1.2.30 bundle asks `storage_top_items` for the largest direct children
//! of a drive and `storage_scan_cached` for the last result. The payload shape
//! it reads is:
//!
//! ```text
//! { root, items: [{name, path, bytes, isDir}],
//!   done, measured, total, truncated, scannedAt }
//! ```
//!
//! `measured`/`total` count the drive's direct children; they are what the
//! "Scanning… X of Y" line renders. A scan that runs out of its time budget
//! reports `truncated: true` instead of pretending the numbers are complete.
//! Only sizes returned by the filesystem are used; reparse points are skipped
//! so a junction cannot loop or double-count.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const CACHE_TTL_MS: i64 = 5 * 60 * 1000;
const DEFAULT_BUDGET: Duration = Duration::from_secs(6);
const MAX_DEPTH: usize = 64;

#[derive(Clone)]
struct CacheEntry {
    root: String,
    at: i64,
    payload: Value,
}

static CACHE: Mutex<Option<CacheEntry>> = Mutex::new(None);

fn normalize_drive(value: &str) -> Option<String> {
    let trimmed = value.trim().trim_matches('"');
    if trimmed.is_empty() {
        return None;
    }
    let path = Path::new(trimmed);
    if (trimmed.contains('\\') || trimmed.contains('/')) && path.is_dir() {
        return Some(format!("{}\\", trimmed.trim_end_matches(['\\', '/'])));
    }
    let letter = trimmed
        .chars()
        .find(|character| character.is_ascii_alphabetic())?
        .to_ascii_uppercase();
    Some(format!("{letter}:\\"))
}

fn system_drive() -> String {
    let raw = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
    normalize_drive(&raw).unwrap_or_else(|| "C:\\".to_string())
}

pub fn resolve_root(drive: Option<&str>) -> String {
    drive
        .and_then(normalize_drive)
        .unwrap_or_else(system_drive)
}

/// Returns the cached scan only while it is fresh for the requested drive.
pub fn cached(payload: &Value) -> Value {
    let root = resolve_root(payload.get("drive").and_then(Value::as_str));
    let cache = match CACHE.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    match cache.as_ref() {
        Some(entry)
            if entry.root == root && crate::journal::now_ms() - entry.at < CACHE_TTL_MS =>
        {
            entry.payload.clone()
        }
        _ => Value::Null,
    }
}

/// Performs a bounded scan. `force` false reuses a fresh cache; the widget's
/// "Scan now" button sends `force: true`.
pub fn top_items(payload: &Value) -> Value {
    let root = resolve_root(payload.get("drive").and_then(Value::as_str));
    let force = payload
        .get("force")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if !force {
        let cached = cached(payload);
        if !cached.is_null() {
            return cached;
        }
    }

    let limit = payload
        .get("limit")
        .and_then(Value::as_u64)
        .unwrap_or(10)
        .clamp(1, 50) as usize;
    let result = scan(&root, limit, DEFAULT_BUDGET);
    let at = crate::journal::now_ms();
    if let Ok(mut cache) = CACHE.lock() {
        *cache = Some(CacheEntry {
            root,
            at,
            payload: result.clone(),
        });
    }
    result
}

fn dir_size(path: &Path, deadline: Instant, depth: usize, truncated: &mut bool) -> u64 {
    if depth > MAX_DEPTH || *truncated {
        *truncated = true;
        return 0;
    }
    let entries = match std::fs::read_dir(path) {
        Ok(entries) => entries,
        Err(_) => return 0,
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        if Instant::now() >= deadline {
            *truncated = true;
            break;
        }
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(_) => continue,
        };
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            total = total.saturating_add(dir_size(
                &entry.path(),
                deadline,
                depth + 1,
                truncated,
            ));
        } else if file_type.is_file() {
            total = total.saturating_add(entry.metadata().map(|meta| meta.len()).unwrap_or(0));
        }
    }
    total
}

fn scan(root: &str, limit: usize, budget: Duration) -> Value {
    let deadline = Instant::now() + budget;
    let root_path = PathBuf::from(root);
    let entries = match std::fs::read_dir(&root_path) {
        Ok(entries) => entries.filter_map(Result::ok).collect::<Vec<_>>(),
        Err(error) => {
            return json!({
                "root": root,
                "items": [],
                "done": true,
                "measured": 0,
                "total": 0,
                "truncated": false,
                "scannedAt": crate::journal::now_ms(),
                "error": error.to_string(),
            });
        }
    };

    let total = entries.len() as u64;
    let mut measured = 0u64;
    let mut truncated = false;
    let mut items = Vec::new();

    for entry in entries {
        if Instant::now() >= deadline {
            truncated = true;
            break;
        }
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(_) => continue,
        };
        let is_dir = file_type.is_dir();
        let bytes = if is_dir {
            dir_size(&entry.path(), deadline, 0, &mut truncated)
        } else if file_type.is_file() {
            entry.metadata().map(|meta| meta.len()).unwrap_or(0)
        } else {
            0
        };
        let name = entry.file_name().to_string_lossy().to_string();
        if name.is_empty() {
            continue;
        }
        items.push(json!({
            "name": name,
            "path": entry.path().to_string_lossy(),
            "bytes": bytes,
            "isDir": is_dir,
        }));
        measured += 1;
    }

    items.sort_by(|left, right| {
        right["bytes"]
            .as_u64()
            .unwrap_or(0)
            .cmp(&left["bytes"].as_u64().unwrap_or(0))
            .then_with(|| {
                left["name"]
                    .as_str()
                    .unwrap_or("")
                    .cmp(right["name"].as_str().unwrap_or(""))
            })
    });
    items.truncate(limit);

    json!({
        "root": root,
        "items": items,
        "done": !truncated,
        "measured": measured,
        "total": total,
        "truncated": truncated,
        "scannedAt": crate::journal::now_ms(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(label: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "lumabar-storage-test-{}-{label}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn scan_measures_a_real_tree_and_sorts_the_largest_first() {
        let root = temp_root("tree");
        std::fs::create_dir_all(root.join("alpha")).unwrap();
        std::fs::create_dir_all(root.join("beta").join("nested")).unwrap();
        std::fs::write(root.join("alpha").join("a.bin"), vec![0u8; 1_000]).unwrap();
        std::fs::write(root.join("beta").join("b.bin"), vec![0u8; 3_000]).unwrap();
        std::fs::write(
            root.join("beta").join("nested").join("c.bin"),
            vec![0u8; 500],
        )
        .unwrap();
        std::fs::write(root.join("root.bin"), vec![0u8; 250]).unwrap();

        let value = scan(root.to_str().unwrap(), 10, Duration::from_secs(5));
        let items = value["items"].as_array().unwrap();
        assert_eq!(items.len(), 3);
        assert_eq!(items[0]["name"], "beta");
        assert_eq!(items[0]["bytes"], 3_500);
        assert_eq!(items[1]["name"], "alpha");
        assert_eq!(items[1]["bytes"], 1_000);
        assert_eq!(items[2]["name"], "root.bin");
        assert_eq!(items[2]["bytes"], 250);
        assert_eq!(value["total"], 3);
        assert_eq!(value["measured"], 3);
        assert_eq!(value["done"], true);
        assert_eq!(value["truncated"], false);
        assert!(value["items"][0]["path"].is_string());
        assert_eq!(value["items"][0]["isDir"], true);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn drive_letters_and_paths_normalize_to_a_root() {
        assert_eq!(normalize_drive("c"), Some("C:\\".to_string()));
        assert_eq!(normalize_drive("C:"), Some("C:\\".to_string()));
        assert_eq!(normalize_drive(" D: "), Some("D:\\".to_string()));
        assert!(normalize_drive("").is_none());

        let root = temp_root("path");
        let normalized = normalize_drive(root.to_str().unwrap()).expect("temp path");
        assert!(normalized.ends_with('\\'));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn unreadable_root_is_reported_not_faked() {
        let missing = std::env::temp_dir().join("lumabar-storage-test-does-not-exist");
        let _ = std::fs::remove_dir_all(&missing);
        let value = scan(missing.to_str().unwrap(), 10, Duration::from_secs(1));
        assert_eq!(value["items"].as_array().unwrap().len(), 0);
        assert_eq!(value["total"], 0);
        assert!(value["error"].is_string());
    }
}
