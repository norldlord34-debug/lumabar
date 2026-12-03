use crate::secret;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub leetcode_username: Option<String>,
    pub unsplash_access_key: Option<String>,
    pub unsplash_auto_every: Option<String>,
    pub unsplash_auto_theme: Option<String>,
    pub ai_keys: HashMap<String, String>,
    pub github_token: Option<String>,
    pub github_login: Option<String>,
    pub volume_percent: Option<u32>,
    pub is_muted: Option<bool>,
    pub is_light: Option<bool>,
    pub brightness: Option<u32>,
    pub taskbar_mode: Option<String>,
    pub alert_sound_enabled: Option<bool>,
    pub alert_sound_tone: Option<String>,
    pub dnd: Option<bool>,
    #[serde(default)]
    pub stocks_api_key: Option<String>,
    #[serde(default)]
    pub stocks_watchlist: Vec<String>,
    #[serde(default)]
    pub stocks_primary: Option<String>,
    /// Native dock placement, added in 1.2.31. `dockDisplay` is the id chosen
    /// in Settings > Dock > Display; `dockDisplayAll` puts a dock on every
    /// screen; `dockDisplays` records the per-screen docked state.
    #[serde(default)]
    pub dock_display: Option<String>,
    #[serde(default)]
    pub dock_display_all: Option<bool>,
    #[serde(default)]
    pub dock_displays: HashMap<String, bool>,
    /// Gmail OAuth. The client id/secret are the user's own Google Cloud
    /// desktop-app client. Tokens are DPAPI-protected by the settings file and
    /// are never returned through IPC.
    #[serde(default)]
    pub gmail_client_id: Option<String>,
    #[serde(default)]
    pub gmail_client_secret: Option<String>,
    #[serde(default)]
    pub gmail_refresh_token: Option<String>,
    #[serde(default)]
    pub gmail_access_token: Option<String>,
    #[serde(default)]
    pub gmail_access_expires_at: Option<i64>,
    #[serde(default)]
    pub gmail_email: Option<String>,
    /// Outlook device-code OAuth. Microsoft requires an application (client)
    /// id; public clients do not use a secret.
    #[serde(default)]
    pub outlook_refresh_token: Option<String>,
    #[serde(default)]
    pub outlook_access_token: Option<String>,
    #[serde(default)]
    pub outlook_access_expires_at: Option<i64>,
    #[serde(default)]
    pub outlook_email: Option<String>,
    /// Google Search Console OAuth, separate from the Gmail client so scopes
    /// and consent stay independent.
    #[serde(default)]
    pub search_console_client_id: Option<String>,
    #[serde(default)]
    pub search_console_client_secret: Option<String>,
    #[serde(default)]
    pub search_console_refresh_token: Option<String>,
    #[serde(default)]
    pub search_console_access_token: Option<String>,
    #[serde(default)]
    pub search_console_access_expires_at: Option<i64>,
    #[serde(default)]
    pub search_console_site: Option<String>,
}

static SETTINGS: Mutex<Option<AppSettings>> = Mutex::new(None);

/// File magic:
/// `LMB1` = DPAPI blob (normal), `LMB0` = plaintext fallback if DPAPI failed.
const MAGIC_PROTECTED: &[u8] = b"LMB1";
const MAGIC_PLAIN: &[u8] = b"LMB0";

/// Private state of the clone (settings, journal, file index). The original
/// keeps these in its WebView2 profile/localStorage, so they must not land in
/// the shared official data directory.
pub fn data_dir() -> PathBuf {
    let path = if let Ok(local) = std::env::var("LOCALAPPDATA") {
        PathBuf::from(local).join("lumabar")
    } else if let Ok(user) = std::env::var("USERPROFILE") {
        PathBuf::from(user).join(".lumabar")
    } else {
        PathBuf::from(".lumabar")
    };
    let _ = fs::create_dir_all(&path);
    path
}

/// Same data directory as the official app: `%APPDATA%\com.lumabar.dock`.
/// Tests isolate it by redirecting `APPDATA`, never by touching the real one.
pub fn official_dir() -> PathBuf {
    let path = if let Ok(appdata) = std::env::var("APPDATA") {
        PathBuf::from(appdata).join("com.lumabar.dock")
    } else if let Ok(user) = std::env::var("USERPROFILE") {
        PathBuf::from(user)
            .join("AppData")
            .join("Roaming")
            .join("com.lumabar.dock")
    } else {
        PathBuf::from("com.lumabar.dock")
    };
    let _ = fs::create_dir_all(&path);
    path
}

pub fn wallpapers_dir() -> PathBuf {
    let dir = data_dir().join("wallpapers");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn settings_file_path() -> PathBuf {
    data_dir().join("settings.dat")
}

fn legacy_settings_path() -> PathBuf {
    data_dir().join("settings.json")
}

fn decode(bytes: &[u8]) -> Option<AppSettings> {
    if let Some(rest) = bytes.strip_prefix(MAGIC_PROTECTED) {
        let plain = secret::unprotect(rest)?;
        return serde_json::from_slice::<AppSettings>(&plain).ok();
    }
    if let Some(rest) = bytes.strip_prefix(MAGIC_PLAIN) {
        return serde_json::from_slice::<AppSettings>(rest).ok();
    }
    // Unprefixed file: legacy plaintext written by earlier builds.
    serde_json::from_slice::<AppSettings>(bytes).ok()
}

fn write_settings(settings: &AppSettings) -> std::io::Result<()> {
    let plain = serde_json::to_vec_pretty(settings)?;

    let (magic, body) = match secret::protect(&plain) {
        Some(blob) => (MAGIC_PROTECTED, blob),
        // DPAPI is always available on Windows; if it ever fails we still
        // persist, but the file is explicitly marked as unprotected so it can
        // be detected rather than silently assumed safe.
        None => (MAGIC_PLAIN, plain),
    };

    let mut out = Vec::with_capacity(magic.len() + body.len());
    out.extend_from_slice(magic);
    out.extend_from_slice(&body);

    // Write-then-rename so a crash cannot truncate the settings file.
    let path = settings_file_path();
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, &out)?;
    fs::rename(&tmp, &path)
}

fn read_from_disk() -> AppSettings {
    let path = settings_file_path();
    if let Ok(bytes) = fs::read(&path) {
        if let Some(settings) = decode(&bytes) {
            return settings;
        }
    }

    // Migrate a previous plaintext settings.json and remove it.
    let legacy = legacy_settings_path();
    if let Ok(bytes) = fs::read(&legacy) {
        if let Some(settings) = decode(&bytes) {
            let _ = write_settings(&settings);
            let _ = fs::remove_file(&legacy);
            return settings;
        }
    }

    AppSettings::default()
}

pub fn load_settings() -> AppSettings {
    let mut lock = match SETTINGS.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    if let Some(ref settings) = *lock {
        return settings.clone();
    }
    let loaded = read_from_disk();
    *lock = Some(loaded.clone());
    loaded
}

pub fn save_settings<F>(mut update: F) -> AppSettings
where
    F: FnMut(&mut AppSettings),
{
    let mut lock = match SETTINGS.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    let mut settings = lock.clone().unwrap_or_else(read_from_disk);
    update(&mut settings);
    *lock = Some(settings.clone());
    let _ = write_settings(&settings);
    settings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_settings_persistence_is_encrypted() {
        let s = save_settings(|s| {
            s.leetcode_username = Some("unit_test_settings".to_string());
        });
        assert_eq!(s.leetcode_username.as_deref(), Some("unit_test_settings"));

        let path = settings_file_path();
        let raw = fs::read(&path).expect("settings file not written");
        // The file must never contain the plaintext value.
        let as_text = String::from_utf8_lossy(&raw);
        assert!(
            !as_text.contains("unit_test_settings"),
            "settings file stores values in plaintext"
        );
        assert!(raw.starts_with(MAGIC_PROTECTED) || raw.starts_with(MAGIC_PLAIN));

        let loaded = load_settings();
        assert_eq!(
            loaded.leetcode_username.as_deref(),
            Some("unit_test_settings")
        );
    }

    #[test]
    fn test_roundtrip_through_disk() {
        let saved = save_settings(|s| {
            s.ai_keys
                .insert("unit_provider".to_string(), "secret-value".to_string());
        });
        assert_eq!(
            saved.ai_keys.get("unit_provider").map(String::as_str),
            Some("secret-value")
        );
        let raw = fs::read(settings_file_path()).unwrap();
        assert!(!String::from_utf8_lossy(&raw).contains("secret-value"));
    }
}
