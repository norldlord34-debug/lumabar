use crate::audio;
use crate::win32;
use serde_json::json;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

/// PowerShell can take ~200-400 ms to spin up WinRT, and the dock polls the
/// media widget continuously. This keeps the last *real* reading for a short
/// window instead of spawning a process per frame.
static MEDIA_CACHE: Mutex<Option<(serde_json::Value, Instant)>> = Mutex::new(None);
const MEDIA_CACHE_TTL: Duration = Duration::from_millis(2500);

pub fn media_play_pause() -> serde_json::Value {
    win32::send_key(win32::VK_MEDIA_PLAY_PAUSE);
    serde_json::Value::Null
}

pub fn media_next() -> serde_json::Value {
    win32::send_key(win32::VK_MEDIA_NEXT_TRACK);
    serde_json::Value::Null
}

pub fn media_previous() -> serde_json::Value {
    win32::send_key(win32::VK_MEDIA_PREV_TRACK);
    serde_json::Value::Null
}

pub fn media_play() -> serde_json::Value {
    win32::send_key(win32::VK_MEDIA_PLAY_PAUSE);
    serde_json::Value::Null
}

pub fn media_pause() -> serde_json::Value {
    win32::send_key(win32::VK_MEDIA_PLAY_PAUSE);
    serde_json::Value::Null
}

/// Returns the resulting mute state as a **boolean**, which is what the
/// frontend assigns directly to its `muted` field. `null` when there is no
/// render endpoint.
pub fn toggle_mute() -> serde_json::Value {
    match audio::toggle_endpoint_mute() {
        Some(muted) => json!(muted),
        None => serde_json::Value::Null,
    }
}

/// Sets the real endpoint volume. No keystroke steps and no shadow counter.
pub fn set_volume(target_percent: u32) -> serde_json::Value {
    let bounded = target_percent.min(100);
    if !audio::set_endpoint_percent(bounded) {
        return json!({
            "available": false,
            "error": "no audio render endpoint available"
        });
    }
    // Unmute when the user drags the slider up, matching OS behaviour.
    if bounded > 0 {
        let _ = audio::set_endpoint_muted(false);
    }
    let state = audio::endpoint_state();
    json!({
        "volumePercent": state.map(|(p, _)| p).unwrap_or(bounded),
        "muted": state.map(|(_, m)| m).unwrap_or(false),
        "available": state.is_some()
    })
}

pub fn get_audio_state() -> serde_json::Value {
    match audio::endpoint_state() {
        Some((percent, muted)) => json!({
            "volumePercent": percent,
            "muted": muted,
            "available": true
        }),
        None => json!({
            "volumePercent": 0,
            "muted": false,
            "available": false
        }),
    }
}

/// Alert tones are real registered Windows sounds. `id` is what the frontend
/// stores, `alias` is what `PlaySound` resolves from the registry.
pub const ALERT_TONES: [(&str, &str, &str); 5] = [
    ("notify", "Notification", "SystemNotification"),
    ("asterisk", "Asterisk", "SystemAsterisk"),
    ("exclamation", "Exclamation", "SystemExclamation"),
    ("critical", "Critical Stop", "SystemHand"),
    ("default", "Default Beep", "SystemDefault"),
];

fn tone_alias(id: &str) -> Option<&'static str> {
    ALERT_TONES
        .iter()
        .find(|(tone, _, _)| *tone == id)
        .map(|(_, _, alias)| *alias)
}

/// Playback devices with their real friendly names and default marker.
pub fn list_audio_outputs() -> serde_json::Value {
    serde_json::Value::Array(audio::list_output_devices())
}

/// Switches the default playback device system-wide.
pub fn set_audio_output(id: &str) -> serde_json::Value {
    let ok = audio::set_default_output(id);
    json!({ "ok": ok })
}

/// Real per-application sessions on the default playback device.
pub fn list_audio_sessions() -> serde_json::Value {
    serde_json::Value::Array(audio::list_sessions())
}

pub fn set_session_volume(
    id: &str,
    volume_percent: Option<u32>,
    muted: Option<bool>,
) -> serde_json::Value {
    let ok = audio::set_session_volume(id, volume_percent, muted);
    json!({ "ok": ok })
}

/// The dock's microphone tile treats this as a boolean: `true` = muted.
/// `null` when the machine has no capture endpoint.
pub fn mic_state() -> serde_json::Value {
    match audio::capture_muted() {
        Some(muted) => json!(muted),
        None => serde_json::Value::Null,
    }
}

/// `on = true` unmutes the microphone; `on = false` mutes it.
pub fn set_mic(on: bool) -> serde_json::Value {
    let ok = audio::set_capture_muted(!on);
    json!({ "ok": ok, "muted": audio::capture_muted() })
}

pub fn get_sound_settings() -> serde_json::Value {
    let settings = crate::settings::load_settings();
    let tone = settings
        .alert_sound_tone
        .as_deref()
        .filter(|id| tone_alias(id).is_some())
        .unwrap_or(ALERT_TONES[0].0);
    let tones: Vec<serde_json::Value> = ALERT_TONES
        .iter()
        .map(|(id, name, _)| json!({ "id": id, "name": name }))
        .collect();

    json!({
        "available": true,
        "enabled": settings.alert_sound_enabled.unwrap_or(true),
        "tone": tone,
        "tones": tones
    })
}

pub fn set_sound_settings(enabled: Option<bool>, tone: Option<&str>) -> serde_json::Value {
    let valid_tone = tone
        .filter(|id| tone_alias(id).is_some())
        .map(str::to_string);
    crate::settings::save_settings(|settings| {
        if let Some(enabled) = enabled {
            settings.alert_sound_enabled = Some(enabled);
        }
        if let Some(tone) = &valid_tone {
            settings.alert_sound_tone = Some(tone.clone());
        }
    });
    get_sound_settings()
}

/// Plays one tone even when alert sounds are disabled (settings preview).
pub fn preview_alert_tone(tone: &str) -> serde_json::Value {
    let played = tone_alias(tone)
        .map(crate::system::play_system_sound)
        .unwrap_or(false);
    json!({ "ok": played })
}

/// Plays the configured tone, but only when the user enabled alert sounds.
pub fn play_alert_sound() -> serde_json::Value {
    let settings = crate::settings::load_settings();
    if !settings.alert_sound_enabled.unwrap_or(true) {
        return json!({ "ok": false, "reason": "alert sounds are disabled" });
    }
    let tone = settings
        .alert_sound_tone
        .as_deref()
        .filter(|id| tone_alias(id).is_some())
        .unwrap_or(ALERT_TONES[0].0);
    let played = tone_alias(tone)
        .map(crate::system::play_system_sound)
        .unwrap_or(false);
    json!({ "ok": played })
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Reads the real Windows session via GSMTC (Windows.Media.Control).
///
/// Returns `sessionActive: false` with null fields when nothing is playing.
/// There is no hardcoded title: an empty session is reported as empty.
fn query_media_session() -> Option<serde_json::Value> {
    let script = r#"
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$asTask = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
  $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'
})[0]
function Await($op, $type) {
  $task = $asTask.MakeGenericMethod($type).Invoke($null, @($op))
  $task.Wait(-1) | Out-Null
  $task.Result
}
[void][Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager,Windows.Media.Control,ContentType=WindowsRuntime]
$mgr = Await ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]::RequestAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager])
$s = $mgr.GetCurrentSession()
if ($null -eq $s) { '{"sessionActive":false}'; exit 0 }
$p = Await ($s.TryGetMediaPropertiesAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties])
$info = $s.GetPlaybackInfo()
$tl = $s.GetTimelineProperties()
$thumb = ''
try {
  $ref = $p.Thumbnail
  if ($null -ne $ref) {
    $stream = Await ($ref.OpenReadAsync()) ([Windows.Storage.Streams.IRandomAccessStreamWithContentType])
    $size = [int]$stream.Size
    if ($size -gt 0 -and $size -le 524288) {
      $reader = [Windows.Storage.Streams.DataReader]::new($stream)
      [void](Await ($reader.LoadAsync([uint32]$size)) ([uint32]))
      $bytes = New-Object byte[] $size
      $reader.ReadBytes($bytes)
      $thumb = [Convert]::ToBase64String($bytes)
      $reader.Dispose()
      $stream.Dispose()
    }
  }
} catch { $thumb = '' }
$status = "$($info.PlaybackStatus)".ToLower()
$obj = @{
  sessionActive = $true
  playbackStatus = $status
  title = "$($p.Title)"
  artist = "$($p.Artist)"
  album = "$($p.AlbumTitle)"
  sourceApp = "$($s.SourceAppUserModelId)"
  durationMs = [int64]$tl.EndTime.TotalMilliseconds
  positionMs = [int64]$tl.Position.TotalMilliseconds
  thumbnailBase64 = $thumb
}
$obj | ConvertTo-Json -Compress
"#;

    let output = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .output()
        .ok()?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout
        .lines()
        .map(|l| l.trim())
        .find(|l| l.starts_with('{'))?;
    let parsed: serde_json::Value = serde_json::from_str(line).ok()?;
    Some(parsed)
}

pub fn get_media_state() -> serde_json::Value {
    if let Ok(guard) = MEDIA_CACHE.lock() {
        if let Some((value, at)) = guard.as_ref() {
            if at.elapsed() < MEDIA_CACHE_TTL {
                return value.clone();
            }
        }
    }

    let value = match query_media_session() {
        Some(session) if session["sessionActive"].as_bool().unwrap_or(false) => {
            let thumb = session["thumbnailBase64"].as_str().unwrap_or("");
            json!({
                "sessionActive": true,
                "playbackStatus": session["playbackStatus"].as_str().unwrap_or("unknown"),
                "title": session["title"].as_str().unwrap_or(""),
                "artist": session["artist"].as_str().unwrap_or(""),
                "album": session["album"].as_str().filter(|a| !a.is_empty()),
                "sourceApp": session["sourceApp"].as_str().filter(|s| !s.is_empty()),
                "durationMs": session["durationMs"].as_i64().unwrap_or(0),
                "positionMs": session["positionMs"].as_i64().unwrap_or(0),
                "timestampMs": now_ms(),
                "thumbnailDataUrl": if thumb.is_empty() {
                    serde_json::Value::Null
                } else if thumb.starts_with("data:") {
                    json!(thumb)
                } else {
                    json!(format!("data:image/png;base64,{}", thumb))
                },
                "error": serde_json::Value::Null
            })
        }
        Some(_) => json!({
            "sessionActive": false,
            "playbackStatus": "stopped",
            "title": serde_json::Value::Null,
            "artist": serde_json::Value::Null,
            "album": serde_json::Value::Null,
            "sourceApp": serde_json::Value::Null,
            "durationMs": 0,
            "positionMs": 0,
            "timestampMs": now_ms(),
            "thumbnailDataUrl": serde_json::Value::Null,
            "error": serde_json::Value::Null
        }),
        None => json!({
            "sessionActive": false,
            "playbackStatus": "unavailable",
            "title": serde_json::Value::Null,
            "artist": serde_json::Value::Null,
            "album": serde_json::Value::Null,
            "sourceApp": serde_json::Value::Null,
            "durationMs": 0,
            "positionMs": 0,
            "timestampMs": now_ms(),
            "thumbnailDataUrl": serde_json::Value::Null,
            "error": "GSMTC session manager unavailable"
        }),
    };

    if let Ok(mut guard) = MEDIA_CACHE.lock() {
        *guard = Some((value.clone(), Instant::now()));
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_audio_state_is_real_or_explicitly_unavailable() {
        let state = get_audio_state();
        assert!(state["available"].is_boolean());
        if state["available"] == true {
            assert!(state["volumePercent"].as_u64().unwrap() <= 100);
        }
    }

    #[test]
    fn test_media_state_never_invents_a_track() {
        let state = get_media_state();
        let active = state["sessionActive"].as_bool().unwrap();
        if !active {
            // An idle player must not report a fabricated title.
            assert!(
                state["title"].is_null(),
                "idle media state must not invent a title"
            );
        } else {
            assert!(state["sourceApp"].is_string());
        }
    }

    #[test]
    fn test_set_volume_matches_reported_state() {
        if let Some((original, _)) = audio::endpoint_state() {
            let applied = set_volume(original);
            assert_eq!(applied["available"], true);
            assert_eq!(applied["volumePercent"], original);
        }
    }

    #[test]
    fn audio_devices_and_sessions_are_real_or_empty() {
        let outputs = list_audio_outputs();
        assert!(outputs.is_array());
        for device in outputs.as_array().unwrap() {
            assert!(device["id"].is_string());
            assert!(device["name"].is_string());
            assert!(device["isDefault"].is_boolean());
        }

        let sessions = list_audio_sessions();
        assert!(sessions.is_array());
        for session in sessions.as_array().unwrap() {
            assert!(session["volumePercent"].as_u64().unwrap() <= 100);
            assert!(session["muted"].is_boolean());
        }
    }

    #[test]
    fn microphone_reports_boolean_or_null() {
        let state = mic_state();
        assert!(state.is_boolean() || state.is_null());
    }

    #[test]
    fn sound_settings_round_trip() {
        let original = get_sound_settings();
        let tone = ALERT_TONES[1].0;
        let saved = set_sound_settings(Some(false), Some(tone));
        assert_eq!(saved["enabled"], false);
        assert_eq!(saved["tone"], tone);
        assert_eq!(saved["tones"].as_array().unwrap().len(), ALERT_TONES.len());

        // Unknown ids never overwrite a valid setting.
        let invalid = set_sound_settings(None, Some("not-a-real-tone"));
        assert_eq!(invalid["tone"], tone);

        let _ = set_sound_settings(original["enabled"].as_bool(), original["tone"].as_str());
    }
}
