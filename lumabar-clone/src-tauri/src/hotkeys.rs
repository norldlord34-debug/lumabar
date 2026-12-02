//! Process-local global hotkeys through `RegisterHotKey`.
//!
//! The original used a low-level keyboard hook. That is deliberately not
//! replicated. `RegisterHotKey` can own LumaBar's own combinations (Alt+T and
//! Alt+Space by default) without seeing every key the user types. Windows
//! reserves Win+T and Win+1…0, so those cannot be registered by an app and are
//! reported as unsupported instead of pretending to work.
//!
//! A single worker thread owns the registrations. It polls its thread message
//! queue for `WM_HOTKEY` and applies binding updates sent over a channel; no
//! window procedure or global hook is involved.

use serde_json::{json, Value};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::OnceLock;
use std::time::Duration;

use tauri::{AppHandle, Emitter};

const WM_HOTKEY: u32 = 0x0312;
const PM_REMOVE: u32 = 0x0001;
const MOD_ALT: u32 = 0x0001;
const MOD_CONTROL: u32 = 0x0002;
const MOD_SHIFT: u32 = 0x0004;
const MOD_WIN: u32 = 0x0008;
const MOD_NOREPEAT: u32 = 0x4000;

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Msg {
    hwnd: isize,
    message: u32,
    w_param: usize,
    l_param: isize,
    time: u32,
    pt: Point,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterHotKey(hwnd: isize, id: i32, modifiers: u32, key: u32) -> i32;
    fn UnregisterHotKey(hwnd: isize, id: i32) -> i32;
    fn PeekMessageW(
        message: *mut Msg,
        hwnd: isize,
        filter_min: u32,
        filter_max: u32,
        remove: u32,
    ) -> i32;
}

enum Job {
    Bind {
        bindings: Vec<(String, String)>,
        reply: Sender<Vec<Value>>,
    },
}

struct Registered {
    id: String,
    hotkey_id: i32,
}

static WORKER: OnceLock<Sender<Job>> = OnceLock::new();

/// Starts the hotkey thread. Called once from Tauri's setup; subsequent calls
/// are harmless.
pub fn start(app: AppHandle) {
    WORKER.get_or_init(|| {
        let (sender, receiver) = mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("lumabar-hotkeys".to_string())
            .spawn(move || worker_loop(app, receiver))
            .expect("start the LumaBar hotkey worker");
        sender
    });
}

fn worker_loop(app: AppHandle, receiver: Receiver<Job>) {
    let mut registered: Vec<Registered> = Vec::new();
    loop {
        let mut message: Msg = unsafe { std::mem::zeroed() };
        while unsafe { PeekMessageW(&mut message, 0, 0, 0, PM_REMOVE) } != 0 {
            if message.message == WM_HOTKEY {
                let hotkey_id = message.w_param as i32;
                if let Some(binding) = registered
                    .iter()
                    .find(|binding| binding.hotkey_id == hotkey_id)
                {
                    // The frontend listens for `hotkey` and receives the id as
                    // the payload, which is the contract of the original.
                    let _ = app.emit("hotkey", binding.id.clone());
                }
            }
        }

        while let Ok(job) = receiver.try_recv() {
            match job {
                Job::Bind { bindings, reply } => {
                    for binding in registered.drain(..) {
                        unsafe {
                            UnregisterHotKey(0, binding.hotkey_id);
                        }
                    }
                    let mut result = Vec::with_capacity(bindings.len());
                    for (index, (id, keys)) in bindings.into_iter().enumerate() {
                        let hotkey_id = index as i32 + 1;
                        match parse_binding(&keys) {
                            Ok((modifiers, key)) => {
                                if unsafe { RegisterHotKey(0, hotkey_id, modifiers, key) } != 0 {
                                    registered.push(Registered {
                                        id: id.clone(),
                                        hotkey_id,
                                    });
                                    result.push(json!({
                                        "id": id,
                                        "keys": keys,
                                        "error": Value::Null,
                                    }));
                                } else {
                                    result.push(json!({
                                        "id": id,
                                        "keys": keys,
                                        "error": format!(
                                            "Windows refused this shortcut ({}); it may be reserved by another app",
                                            std::io::Error::last_os_error()
                                        ),
                                    }));
                                }
                            }
                            Err(error) => result.push(json!({
                                "id": id,
                                "keys": keys,
                                "error": error,
                            })),
                        }
                    }
                    let _ = reply.send(result);
                }
            }
        }

        std::thread::sleep(Duration::from_millis(15));
    }
}

/// Applies a list of `{id, keys}` bindings. The result is one entry per id with
/// `error: null` on success, matching what the settings UI stores.
pub fn set_bindings(bindings: Vec<(String, String)>) -> Value {
    let Some(worker) = WORKER.get() else {
        return json!(bindings
            .into_iter()
            .map(|(id, keys)| json!({
                "id": id,
                "keys": keys,
                "error": "the hotkey service was not started"
            }))
            .collect::<Vec<_>>());
    };
    let (reply, result) = mpsc::channel();
    if worker.send(Job::Bind { bindings, reply }).is_err() {
        return json!([{
            "id": "hotkeys",
            "keys": "",
            "error": "the hotkey worker stopped"
        }]);
    }
    match result.recv_timeout(Duration::from_secs(3)) {
        Ok(value) => json!(value),
        Err(_) => json!([{
            "id": "hotkeys",
            "keys": "",
            "error": "the hotkey worker did not answer"
        }]),
    }
}

fn parse_binding(keys: &str) -> Result<(u32, u32), String> {
    let parts: Vec<&str> = keys
        .split('+')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    if parts.len() < 2 {
        return Err("use a modifier plus a key, for example Alt+T".to_string());
    }
    let mut modifiers = MOD_NOREPEAT;
    for part in &parts[..parts.len() - 1] {
        modifiers |= match part.to_ascii_lowercase().as_str() {
            "alt" => MOD_ALT,
            "ctrl" | "control" => MOD_CONTROL,
            "shift" => MOD_SHIFT,
            "win" | "super" | "meta" => MOD_WIN,
            other => return Err(format!("unknown modifier: {other}")),
        };
    }
    if modifiers == MOD_NOREPEAT {
        return Err("a modifier is required".to_string());
    }
    let key = parse_key(parts[parts.len() - 1])?;
    Ok((modifiers, key))
}

fn parse_key(key: &str) -> Result<u32, String> {
    let upper = key.to_ascii_uppercase();
    if upper.len() == 1 {
        let value = upper.as_bytes()[0];
        if value.is_ascii_alphanumeric() {
            return Ok(value as u32);
        }
    }
    if let Some(number) = upper.strip_prefix('F') {
        if let Ok(number) = number.parse::<u32>() {
            if (1..=24).contains(&number) {
                return Ok(0x70 + number - 1);
            }
        }
    }
    let value = match upper.as_str() {
        "SPACE" => 0x20,
        "TAB" => 0x09,
        "ESC" | "ESCAPE" => 0x1B,
        "ENTER" | "RETURN" => 0x0D,
        "BACKSPACE" => 0x08,
        "DELETE" | "DEL" => 0x2E,
        "INSERT" | "INS" => 0x2D,
        "HOME" => 0x24,
        "END" => 0x23,
        "PAGEUP" | "PGUP" => 0x21,
        "PAGEDOWN" | "PGDN" => 0x22,
        "UP" => 0x26,
        "DOWN" => 0x28,
        "LEFT" => 0x25,
        "RIGHT" => 0x27,
        _ => return Err(format!("unknown key: {key}")),
    };
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_bindings() {
        assert_eq!(
            parse_binding("Alt+T"),
            Ok((MOD_ALT | MOD_NOREPEAT, 'T' as u32))
        );
        assert_eq!(
            parse_binding("Alt+Space"),
            Ok((MOD_ALT | MOD_NOREPEAT, 0x20))
        );
        assert_eq!(
            parse_binding("Ctrl+Shift+F12"),
            Ok((MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, 0x7B))
        );
    }

    #[test]
    fn rejects_invalid_or_reserved_forms() {
        assert!(parse_binding("T").is_err());
        assert!(parse_binding("Alt+NotAKey").is_err());
        assert!(parse_binding("Hyper+T").is_err());
    }

    #[test]
    fn not_started_is_an_explicit_error_per_binding() {
        let result = set_bindings(vec![("todos".to_string(), "Alt+T".to_string())]);
        let list = result.as_array().expect("array");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["id"], "todos");
        assert!(list[0]["error"].as_str().is_some());
    }
}
