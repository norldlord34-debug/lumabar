//! LumaBar 1.2.30 — local file index for Search.
//!
//! Reconstructed from the 1.2.30 command surface (`file_index_*`,
//! `file_search`): the names Search reads stay in a JSON list inside the app
//! data folder and nothing leaves the PC. A background thread walks the fixed
//! drives once, skipping hidden/system entries, Windows, Program Files and the
//! usual dependency folders; Settings can rebuild it or leave folders out.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::settings;
use crate::win32;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    pub path: String,
    pub name: String,
    pub parent: String,
    pub dir: String,
    pub kind: String,
    pub modified: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct IndexData {
    enabled: bool,
    exclusions: Vec<String>,
    entries: Vec<FileEntry>,
    built_at: u64,
    scanned: u64,
}

impl Default for IndexData {
    fn default() -> Self {
        Self {
            enabled: true,
            exclusions: Vec::new(),
            entries: Vec::new(),
            built_at: 0,
            scanned: 0,
        }
    }
}

static DATA: OnceLock<Mutex<IndexData>> = OnceLock::new();
static BUILDING: AtomicBool = AtomicBool::new(false);
static SCANNED: AtomicU64 = AtomicU64::new(0);
static WATCH_STARTED: std::sync::Once = std::sync::Once::new();

/// The enabled flag is process-wide, so tests in this module and in
/// `commands::tests` must not toggle it concurrently.
#[cfg(test)]
pub(crate) static TEST_LOCK: Mutex<()> = Mutex::new(());

const VIDEO_EXTS: &[&str] = &[
    "mp4", "mkv", "avi", "mov", "webm", "wmv", "m4v", "flv", "mpg", "mpeg", "ts", "m2ts",
];

const DEFAULT_EXCLUDED_NAMES: &[&str] = &[
    "windows",
    "program files",
    "program files (x86)",
    "programdata",
    "$recycle.bin",
    "system volume information",
    "recovery",
    "perflogs",
    "msocache",
    "config.msi",
    "node_modules",
    ".git",
    ".hg",
    ".svn",
    "target",
    "appdata",
    ".cargo",
    ".rustup",
    "windows.old",
    "$windows.~bt",
    "$windows.~ws",
    "$sysreset",
];

const DRIVE_FIXED: u32 = 3;
const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

fn state() -> &'static Mutex<IndexData> {
    DATA.get_or_init(|| Mutex::new(load_from_disk()))
}

fn lock() -> std::sync::MutexGuard<'static, IndexData> {
    match state().lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn index_path() -> PathBuf {
    settings::data_dir().join("file_index.json")
}

fn enabled_path() -> PathBuf {
    settings::data_dir().join("file_index.enabled")
}

fn load_enabled_override() -> Option<bool> {
    fs::read_to_string(enabled_path())
        .ok()
        .map(|value| matches!(value.trim(), "1" | "true"))
}

fn persist_enabled(enabled: bool) {
    let _ = fs::write(enabled_path(), if enabled { b"1" } else { b"0" });
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn load_from_disk() -> IndexData {
    let mut data = fs::read(index_path())
        .ok()
        .and_then(|bytes| serde_json::from_slice::<IndexData>(&bytes).ok())
        .unwrap_or_default();
    if let Some(enabled) = load_enabled_override() {
        data.enabled = enabled;
    }
    data
}

fn persist(data: &IndexData) {
    let path = index_path();
    let tmp = path.with_extension("tmp");
    if let Ok(bytes) = serde_json::to_vec(data) {
        if fs::write(&tmp, &bytes).is_ok() {
            let _ = fs::rename(&tmp, &path);
        }
    }
}

pub fn status() -> serde_json::Value {
    let data = lock();
    let building = BUILDING.load(Ordering::SeqCst);
    let scanned = if building {
        SCANNED.load(Ordering::SeqCst)
    } else {
        data.scanned
    };
    let state = if !data.enabled {
        "off"
    } else if building {
        "building"
    } else if data.entries.is_empty() {
        "idle"
    } else {
        "ready"
    };
    serde_json::json!({
        "enabled": data.enabled,
        "state": state,
        "entries": data.entries.len(),
        "scanned": scanned,
        "builtAt": data.built_at,
        "refreshing": building,
    })
}

pub fn set_enabled(payload: &serde_json::Value) -> serde_json::Value {
    let enabled = payload
        .get("enabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    {
        let mut data = lock();
        data.enabled = enabled;
    }
    // The index can be hundreds of MB. Persisting the whole list here made
    // this switch block the UI for several seconds just to flip one boolean.
    persist_enabled(enabled);
    status()
}

pub fn exclusions() -> serde_json::Value {
    serde_json::json!(lock().exclusions)
}

pub fn set_exclusions(payload: &serde_json::Value) -> serde_json::Value {
    let paths: Vec<String> = payload
        .get("paths")
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    {
        let mut data = lock();
        data.exclusions = paths;
        persist(&data);
    }
    exclusions()
}

pub fn rebuild() -> serde_json::Value {
    {
        let mut data = lock();
        data.entries.clear();
        data.scanned = 0;
        data.built_at = 0;
        persist(&data);
    }
    start_build();
    status()
}

pub fn open() -> serde_json::Value {
    let dir = settings::data_dir();
    win32::shell_open(&dir.to_string_lossy(), None);
    serde_json::Value::Null
}

pub fn search(payload: &serde_json::Value) -> serde_json::Value {
    let query = payload
        .get("query")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_lowercase();
    let limit = payload
        .get("limit")
        .and_then(|v| v.as_u64())
        .unwrap_or(8)
        .clamp(1, 50) as usize;

    let enabled = lock().enabled;
    if enabled && !BUILDING.load(Ordering::SeqCst) && lock().built_at == 0 {
        start_build();
    }

    let (hits, state, scanned) = {
        let data = lock();
        let exclusions = data.exclusions.clone();
        let mut hits: Vec<&FileEntry> = if query.is_empty() {
            Vec::new()
        } else {
            data.entries
                .iter()
                .filter(|entry| !is_excluded_path(&entry.path, &exclusions))
                .filter(|entry| {
                    entry.name.to_lowercase().contains(&query)
                        || entry.path.to_lowercase().contains(&query)
                })
                .collect()
        };
        hits.sort_by(|a, b| {
            let a_start = a.name.to_lowercase().starts_with(&query);
            let b_start = b.name.to_lowercase().starts_with(&query);
            b_start
                .cmp(&a_start)
                .then_with(|| a.name.len().cmp(&b.name.len()))
                .then_with(|| b.modified.cmp(&a.modified))
        });
        let state = if !data.enabled {
            "off"
        } else if BUILDING.load(Ordering::SeqCst) {
            "building"
        } else if data.entries.is_empty() {
            "idle"
        } else {
            "ready"
        };
        let scanned = if BUILDING.load(Ordering::SeqCst) {
            SCANNED.load(Ordering::SeqCst)
        } else {
            data.scanned
        };
        (
            hits.into_iter()
                .take(limit)
                .cloned()
                .collect::<Vec<FileEntry>>(),
            state,
            scanned,
        )
    };

    serde_json::json!({ "hits": hits, "state": state, "scanned": scanned })
}

pub fn start_build() {
    if BUILDING.swap(true, Ordering::SeqCst) {
        return;
    }
    SCANNED.store(0, Ordering::SeqCst);
    let exclusions = lock().exclusions.clone();
    std::thread::spawn(move || {
        let mut entries: Vec<FileEntry> = Vec::new();
        let mut scanned = 0u64;
        let mut visited: HashSet<PathBuf> = HashSet::new();
        for root in scan_roots() {
            walk(
                &root,
                &exclusions,
                &mut entries,
                &mut scanned,
                &mut visited,
                0,
            );
        }
        let built_at = now_ms();
        {
            let mut data = lock();
            data.entries = entries;
            data.scanned = scanned;
            data.built_at = built_at;
            persist(&data);
        }
        BUILDING.store(false, Ordering::SeqCst);
    });
}

/// Watch each fixed drive for name/content changes and rebuild the index after
/// the burst settles. This is the live update behind Search typing a file that
/// was created or renamed after the first scan. The build is debounced and a
/// watcher failure is silently ignored: the manual rebuild still works.
pub fn init() {
    WATCH_STARTED.call_once(|| {
        for root in scan_roots() {
            std::thread::spawn(move || watch_root(root));
        }
    });
}

fn watch_root(root: PathBuf) {
    let root_text = root.to_string_lossy().to_string();
    let wide = win32::to_wide(&root_text);
    let handle = unsafe {
        CreateFileW(
            wide.as_ptr(),
            FILE_LIST_DIRECTORY,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null_mut(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            0,
        )
    };
    if handle == INVALID_HANDLE_VALUE || handle == 0 {
        return;
    }
    let mut buffer = [0u8; 16 * 1024];
    loop {
        let mut returned = 0u32;
        let ok = unsafe {
            ReadDirectoryChangesW(
                handle,
                buffer.as_mut_ptr() as *mut std::ffi::c_void,
                buffer.len() as u32,
                1,
                FILE_NOTIFY_CHANGE_FILE_NAME
                    | FILE_NOTIFY_CHANGE_DIR_NAME
                    | FILE_NOTIFY_CHANGE_LAST_WRITE
                    | FILE_NOTIFY_CHANGE_SIZE,
                &mut returned,
                std::ptr::null_mut(),
                None,
            )
        };
        if ok == 0 {
            break;
        }
        // One copy or save can raise several notifications; wait for the burst
        // to finish before paying for a full index rebuild.
        std::thread::sleep(std::time::Duration::from_millis(900));
        if lock().enabled {
            start_build();
        }
    }
    unsafe {
        CloseHandle(handle);
    }
}

fn scan_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for letter in b'C'..=b'Z' {
        let root = format!("{}:\\", letter as char);
        let wide = win32::to_wide(&root);
        let drive_type = unsafe { GetDriveTypeW(wide.as_ptr()) };
        if drive_type == DRIVE_FIXED {
            roots.push(PathBuf::from(root));
        }
    }
    roots
}

fn walk(
    dir: &Path,
    exclusions: &[String],
    entries: &mut Vec<FileEntry>,
    scanned: &mut u64,
    visited: &mut HashSet<PathBuf>,
    depth: usize,
) {
    if depth > 64 {
        return;
    }
    let Ok(read) = fs::read_dir(dir) else {
        return;
    };
    for item in read.flatten() {
        let path = item.path();
        let Ok(file_type) = item.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        let Ok(meta) = item.metadata() else {
            continue;
        };
        let attrs = meta.file_attributes();
        if attrs & FILE_ATTRIBUTE_HIDDEN != 0
            || attrs & FILE_ATTRIBUTE_SYSTEM != 0
            || attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0
        {
            continue;
        }
        let name = item.file_name().to_string_lossy().to_string();
        let lower = name.to_lowercase();
        if DEFAULT_EXCLUDED_NAMES.contains(&lower.as_str()) {
            continue;
        }
        if is_excluded_path(&path.to_string_lossy(), exclusions) {
            continue;
        }
        if file_type.is_dir() {
            if !visited.insert(path.clone()) {
                continue;
            }
            entries.push(entry(&path, &name, "folder", &meta));
            *scanned += 1;
            if *scanned % 512 == 0 {
                SCANNED.store(*scanned, Ordering::Relaxed);
            }
            walk(&path, exclusions, entries, scanned, visited, depth + 1);
        } else if file_type.is_file() {
            entries.push(entry(&path, &name, kind_of(&lower), &meta));
            *scanned += 1;
            if *scanned % 512 == 0 {
                SCANNED.store(*scanned, Ordering::Relaxed);
            }
        }
    }
}

fn entry(path: &Path, name: &str, kind: &str, meta: &fs::Metadata) -> FileEntry {
    let parent_path = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let parent = parent_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    FileEntry {
        path: path.to_string_lossy().to_string(),
        name: name.to_string(),
        parent,
        dir: parent_path.to_string_lossy().to_string(),
        kind: kind.to_string(),
        modified,
    }
}

fn kind_of(lower_name: &str) -> &'static str {
    let ext = lower_name.rsplit('.').next().unwrap_or("");
    if VIDEO_EXTS.contains(&ext) {
        "video"
    } else {
        "file"
    }
}

fn is_excluded_path(path: &str, exclusions: &[String]) -> bool {
    if exclusions.is_empty() {
        return false;
    }
    let lower = path.to_lowercase().replace('/', "\\");
    exclusions.iter().any(|excluded| {
        let excluded = excluded.to_lowercase().replace('/', "\\");
        let excluded = excluded.trim_end_matches('\\');
        !excluded.is_empty() && (lower == excluded || lower.starts_with(&format!("{}\\", excluded)))
    })
}

#[link(name = "kernel32")]
extern "system" {
    fn GetDriveTypeW(lpRootPathName: *const u16) -> u32;
    fn CreateFileW(
        lpFileName: *const u16,
        dwDesiredAccess: u32,
        dwShareMode: u32,
        lpSecurityAttributes: *mut std::ffi::c_void,
        dwCreationDisposition: u32,
        dwFlagsAndAttributes: u32,
        hTemplateFile: isize,
    ) -> isize;
    fn ReadDirectoryChangesW(
        hDirectory: isize,
        lpBuffer: *mut std::ffi::c_void,
        nBufferLength: u32,
        bWatchSubtree: i32,
        dwNotifyFilter: u32,
        lpBytesReturned: *mut u32,
        lpOverlapped: *mut std::ffi::c_void,
        lpCompletionRoutine: Option<
            unsafe extern "system" fn(u32, u32, *mut std::ffi::c_void) -> (),
        >,
    ) -> i32;
    fn CloseHandle(hObject: isize) -> i32;
}

const FILE_LIST_DIRECTORY: u32 = 0x0001;
const FILE_SHARE_READ: u32 = 0x0001;
const FILE_SHARE_WRITE: u32 = 0x0002;
const FILE_SHARE_DELETE: u32 = 0x0004;
const OPEN_EXISTING: u32 = 3;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const FILE_NOTIFY_CHANGE_FILE_NAME: u32 = 0x0001;
const FILE_NOTIFY_CHANGE_DIR_NAME: u32 = 0x0002;
const FILE_NOTIFY_CHANGE_SIZE: u32 = 0x0008;
const FILE_NOTIFY_CHANGE_LAST_WRITE: u32 = 0x0010;
const INVALID_HANDLE_VALUE: isize = -1;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_file_entry_has_frontend_fields() {
        let entry = FileEntry {
            path: "C:\\a\\b.txt".into(),
            name: "b.txt".into(),
            parent: "a".into(),
            dir: "C:\\a".into(),
            kind: "file".into(),
            modified: 1,
        };
        let json = serde_json::to_value(&entry).unwrap();
        for key in ["path", "name", "parent", "dir", "kind", "modified"] {
            assert!(json.get(key).is_some(), "missing {}", key);
        }
    }

    #[test]
    fn test_search_shape_and_disabled_state() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let _ = set_enabled(&serde_json::json!({ "enabled": false }));
        let result = search(&serde_json::json!({ "query": "abc", "limit": 8 }));
        assert!(result["hits"].is_array());
        assert_eq!(result["state"], "off");
        assert!(result["scanned"].is_number());
        let _ = set_enabled(&serde_json::json!({ "enabled": true }));
    }

    #[test]
    fn test_exclusions_roundtrip() {
        let result = set_exclusions(&serde_json::json!({ "paths": ["C:\\private"] }));
        assert_eq!(result[0], "C:\\private");
        let _ = set_exclusions(&serde_json::json!({ "paths": [] }));
    }

    #[test]
    fn test_excluded_path_prefix() {
        let list = vec!["C:\\private".to_string()];
        assert!(is_excluded_path("C:\\private\\a.txt", &list));
        assert!(is_excluded_path("c:/private/a.txt", &list));
        assert!(!is_excluded_path("C:\\private2\\a.txt", &list));
    }
}
