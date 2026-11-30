//! Real Windows radio control through the WinRT `Windows.Devices.Radios` API.
//!
//! `netsh` can report an adapter but not the radio kill switch, and the old
//! implementation never changed anything. This module reads the actual radio
//! objects and sets their state without requiring administrator rights.
//!
//! WinRT objects and their asynchronous operations must be created and dropped
//! on a COM-initialized thread. Tauri dispatches commands from a thread pool,
//! so all radio work is serialized on one dedicated MTA thread. Calling the
//! API directly from successive test threads caused an access violation.

use serde_json::{json, Value};
use std::sync::mpsc::{self, Sender};
use std::sync::OnceLock;
use std::time::Duration;
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

enum Job {
    States(Sender<Value>),
    Set {
        kind: String,
        on: bool,
        reply: Sender<Value>,
    },
}

static WORKER: OnceLock<Sender<Job>> = OnceLock::new();

fn worker() -> &'static Sender<Job> {
    WORKER.get_or_init(|| {
        let (sender, receiver) = mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("lumabar-radios".to_string())
            .spawn(move || {
                // One initialization for the lifetime of the worker. The thread
                // exits with the process, so there is nothing to uninitialize.
                let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
                while let Ok(job) = receiver.recv() {
                    match job {
                        Job::States(reply) => {
                            let _ = reply.send(states_inner());
                        }
                        Job::Set { kind, on, reply } => {
                            let _ = reply.send(set_state_inner(&kind, on));
                        }
                    }
                }
            })
            .expect("start the LumaBar radio worker");
        sender
    })
}

fn states_inner() -> Value {
    let radios = match enumerate() {
        Ok(radios) => radios,
        Err(error) => {
            return json!([
                {
                    "kind": "wifi",
                    "label": "Wi-Fi",
                    "isOn": false,
                    "supported": false,
                    "message": error
                },
                {
                    "kind": "bluetooth",
                    "label": "Bluetooth",
                    "isOn": false,
                    "supported": false,
                    "message": error
                }
            ]);
        }
    };

    let mut wifi = json!({
        "kind": "wifi",
        "label": "Wi-Fi",
        "isOn": false,
        "supported": false
    });
    let mut bluetooth = json!({
        "kind": "bluetooth",
        "label": "Bluetooth",
        "isOn": false,
        "supported": false
    });

    for radio in &radios {
        let Some(key) = radio.Kind().ok().and_then(kind_key) else {
            continue;
        };
        let entry = if key == "wifi" {
            &mut wifi
        } else {
            &mut bluetooth
        };
        if let Ok(state) = state_of(radio) {
            entry["isOn"] = json!(state == RadioState::On);
            entry["supported"] = json!(true);
        }
    }

    json!([wifi, bluetooth])
}

fn set_state_inner(kind: &str, on: bool) -> Value {
    if kind != "wifi" && kind != "bluetooth" {
        return json!({
            "ok": false,
            "supported": false,
            "kind": kind,
            "message": "this build only controls the Wi-Fi and Bluetooth radios"
        });
    }

    let radio = match find_radio(kind) {
        Ok(Some(radio)) => radio,
        Ok(None) => {
            return json!({
                "ok": false,
                "supported": false,
                "kind": kind,
                "message": format!("no {} radio was found", label(kind))
            });
        }
        Err(error) => {
            return json!({
                "ok": false,
                "supported": false,
                "kind": kind,
                "message": error
            });
        }
    };

    let access = Radio::RequestAccessAsync()
        .and_then(|operation| operation.join())
        .unwrap_or(RadioAccessStatus::Unspecified);
    if access == RadioAccessStatus::DeniedByUser || access == RadioAccessStatus::DeniedBySystem {
        return json!({
            "ok": false,
            "supported": false,
            "kind": kind,
            "message": "Windows denied radio access; allow radio control in Settings > Privacy"
        });
    }

    let target = if on { RadioState::On } else { RadioState::Off };
    if let Err(error) = radio
        .SetStateAsync(target)
        .and_then(|operation| operation.join())
    {
        return json!({
            "ok": false,
            "supported": true,
            "kind": kind,
            "requested": on,
            "message": error.to_string()
        });
    }

    // Some drivers acknowledge SetStateAsync before the radio actually moves.
    let mut current = state_of(&radio).unwrap_or(if on { RadioState::Off } else { RadioState::On });
    for _ in 0..15 {
        if current == target {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
        if let Ok(state) = state_of(&radio) {
            current = state;
        }
    }

    json!({
        "ok": current == target,
        "supported": true,
        "kind": kind,
        "requested": on,
        "isOn": current == RadioState::On,
        "message": if current == target {
            Value::Null
        } else {
            json!("Windows did not apply the radio change")
        }
    })
}

fn ensure_winrt() {
    // A command runs on a worker thread. RoInitialize is idempotent for an
    // already-initialized thread and returns RPC_E_CHANGED_MODE when the
    // thread was initialized as STA, which is still usable for these calls.
    let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
}

fn kind_key(kind: RadioKind) -> Option<&'static str> {
    if kind == RadioKind::WiFi {
        Some("wifi")
    } else if kind == RadioKind::Bluetooth {
        Some("bluetooth")
    } else {
        None
    }
}

fn label(kind: &str) -> &'static str {
    if kind == "wifi" {
        "Wi-Fi"
    } else {
        "Bluetooth"
    }
}

fn enumerate() -> Result<Vec<Radio>, String> {
    ensure_winrt();
    let operation = Radio::GetRadiosAsync().map_err(|e| e.to_string())?;
    let radios = operation.join().map_err(|e| e.to_string())?;
    let size = radios.Size().map_err(|e| e.to_string())?;
    let mut result = Vec::new();
    for index in 0..size {
        result.push(radios.GetAt(index).map_err(|e| e.to_string())?);
    }
    Ok(result)
}

fn find_radio(kind: &str) -> Result<Option<Radio>, String> {
    let wanted = match kind {
        "wifi" => RadioKind::WiFi,
        "bluetooth" => RadioKind::Bluetooth,
        _ => return Ok(None),
    };
    Ok(enumerate()?
        .into_iter()
        .find(|radio| radio.Kind().map(|value| value == wanted).unwrap_or(false)))
}

fn state_of(radio: &Radio) -> Result<RadioState, String> {
    radio.State().map_err(|e| e.to_string())
}

fn request_states() -> Option<Value> {
    let (reply, result) = mpsc::channel();
    if worker().send(Job::States(reply)).is_err() {
        return None;
    }
    result.recv_timeout(Duration::from_secs(8)).ok()
}

fn request_set(kind: &str, on: bool) -> Option<Value> {
    let (reply, result) = mpsc::channel();
    if worker()
        .send(Job::Set {
            kind: kind.to_string(),
            on,
            reply,
        })
        .is_err()
    {
        return None;
    }
    result.recv_timeout(Duration::from_secs(8)).ok()
}

/// The real state of every radio Windows exposes. Missing hardware is reported
/// as `supported: false`; it is never represented as an offline fake device.
pub fn states() -> Value {
    request_states().unwrap_or_else(|| {
        json!([
            {
                "kind": "wifi",
                "label": "Wi-Fi",
                "isOn": false,
                "supported": false,
                "message": "the Windows radio service did not respond"
            },
            {
                "kind": "bluetooth",
                "label": "Bluetooth",
                "isOn": false,
                "supported": false,
                "message": "the Windows radio service did not respond"
            }
        ])
    })
}

/// Change a radio and verify the resulting state instead of trusting the call's
/// completion alone.
pub fn set_state(kind: &str, on: bool) -> Value {
    request_set(kind, on).unwrap_or_else(|| {
        json!({
            "ok": false,
            "supported": false,
            "kind": kind,
            "message": "the Windows radio service did not respond"
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_are_real_or_explicitly_unsupported() {
        let states = states();
        let list = states.as_array().expect("radio states must be an array");
        assert_eq!(list.len(), 2);
        for state in list {
            assert!(state["kind"] == "wifi" || state["kind"] == "bluetooth");
            assert!(state["isOn"].is_boolean());
            if state["supported"] == true {
                assert!(state["label"]
                    .as_str()
                    .is_some_and(|value| !value.is_empty()));
            }
        }
    }

    #[test]
    fn unknown_radio_is_rejected() {
        let result = set_state("airplane", true);
        assert_eq!(result["ok"], false);
        assert_eq!(result["supported"], false);
    }

    #[test]
    fn setting_the_current_wifi_state_is_a_real_noop() {
        let states = states();
        let Some(wifi) = states
            .as_array()
            .and_then(|list| list.iter().find(|state| state["kind"] == "wifi"))
        else {
            return;
        };
        if wifi["supported"] != true {
            return;
        }
        let before = wifi["isOn"].as_bool().unwrap_or(false);
        let result = set_state("wifi", before);
        assert_eq!(
            result["supported"], true,
            "Wi-Fi radio exists but the toggle path is unsupported: {result}"
        );
        assert_eq!(
            result["ok"], true,
            "setting Wi-Fi to its current state failed: {result}"
        );
        assert_eq!(result["isOn"], before);
    }
}
