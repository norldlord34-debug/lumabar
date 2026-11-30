use serde_json::json;
use std::process::Command;
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const CREATE_NO_WINDOW: u32 = 0x08000000;

fn run_netsh(args: &[&str]) -> Option<String> {
    let output = Command::new("netsh")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&output.stdout).to_string())
}

fn run_powershell(script: &str) -> Option<String> {
    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let trimmed = stdout.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn parse_json_or_array(raw: &str) -> Vec<serde_json::Value> {
    if raw.trim().is_empty() || raw.trim() == "null" {
        return Vec::new();
    }
    match serde_json::from_str::<serde_json::Value>(raw) {
        Ok(serde_json::Value::Array(items)) => items,
        Ok(value @ serde_json::Value::Object(_)) => vec![value],
        _ => Vec::new(),
    }
}

fn split_field(line: &str) -> Option<&str> {
    line.split_once(':').map(|(_, value)| value.trim())
}

fn parse_percent(line: &str) -> Option<u32> {
    let value = split_field(line)?;
    value
        .trim_end_matches('%')
        .trim()
        .parse::<u32>()
        .ok()
        .map(|p| p.min(100))
}

#[derive(Default, Debug, Clone)]
struct WifiBlock {
    ssid: String,
    signal: Option<u32>,
    secured: bool,
    connected: bool,
    saved: bool,
}

/// Real connected interface + saved profiles + visible networks.
/// Returns an empty list when the machine has no WLAN adapter or the WLAN
/// service is stopped. Nothing is invented.
pub fn wifi_networks(_rescan: bool) -> serde_json::Value {
    let mut networks: Vec<WifiBlock> = Vec::new();
    let mut connected_ssid: Option<String> = None;

    // Saved profiles first: this is the only reliable way to know whether a
    // network is "saved" (netsh wlan show profiles works without the location
    // permission that blocks interface/network queries on Windows 11).
    let mut saved_profiles: std::collections::HashSet<String> = std::collections::HashSet::new();
    if let Some(stdout) = run_netsh(&["wlan", "show", "profiles"]) {
        for raw in stdout.lines() {
            let line = raw.trim();
            let is_profile = line.contains("All User Profile")
                || line.contains("Perfil de todos los usuarios")
                || line.contains("User Profile")
                || line.contains("Perfil de usuario");
            if is_profile {
                if let Some(ssid) = split_field(line) {
                    if !ssid.is_empty() {
                        saved_profiles.insert(ssid.to_string());
                    }
                }
            }
        }
    }

    // 1. Connected interface (may fail without location permission).
    if let Some(stdout) = run_netsh(&["wlan", "show", "interfaces"]) {
        let mut current: Option<WifiBlock> = None;
        for raw in stdout.lines() {
            let line = raw.trim();
            if line.starts_with("SSID") && !line.contains("BSSID") {
                if let Some(block) = current.take() {
                    push_network(&mut networks, block);
                }
                if let Some(value) = split_field(line) {
                    if !value.is_empty() {
                        connected_ssid = Some(value.to_string());
                        current = Some(WifiBlock {
                            ssid: value.to_string(),
                            signal: None,
                            secured: true,
                            connected: true,
                            saved: saved_profiles.contains(value),
                        });
                    }
                }
            } else if let Some(block) = current.as_mut() {
                // The signal is the only percentage in the block; matching on
                // the localised label fails because netsh writes the OEM
                // codepage and accented keys do not survive UTF-8 decoding.
                if let Some(percent) = parse_percent(line) {
                    if line.contains('%') {
                        block.signal = Some(percent);
                    }
                }
            }
        }
        if let Some(block) = current.take() {
            push_network(&mut networks, block);
        }
    }

    // Fallback for Windows 11 location restrictions: the connection profile
    // still reports the active SSID, but not its signal.
    if connected_ssid.is_none() {
        let script = "(Get-NetConnectionProfile | Where-Object { $_.InterfaceAlias -like '*Wi-Fi*' -or $_.InterfaceAlias -like '*WLAN*' }).Name";
        if let Some(name) = run_powershell(script) {
            let name = name.lines().next().unwrap_or("").trim().to_string();
            if !name.is_empty() {
                networks.push(WifiBlock {
                    saved: saved_profiles.contains(&name),
                    ssid: name.clone(),
                    signal: None,
                    secured: true,
                    connected: true,
                });
                connected_ssid = Some(name);
            }
        }
    }

    // 2. Saved profiles that are not visible in the area.
    for ssid in &saved_profiles {
        if !networks.iter().any(|n| &n.ssid == ssid) {
            networks.push(WifiBlock {
                ssid: ssid.clone(),
                signal: None,
                secured: true,
                connected: false,
                saved: true,
            });
        }
    }

    // 3. Visible networks, with their real signal and security.
    if let Some(stdout) = run_netsh(&["wlan", "show", "networks"]) {
        let mut current: Option<WifiBlock> = None;
        for raw in stdout.lines() {
            let line = raw.trim();
            if line.starts_with("SSID") && !line.contains("BSSID") {
                if let Some(block) = current.take() {
                    push_network(&mut networks, block);
                }
                if let Some(ssid) = split_field(line) {
                    if !ssid.is_empty() {
                        current = Some(WifiBlock {
                            saved: saved_profiles.contains(ssid),
                            ssid: ssid.to_string(),
                            signal: None,
                            secured: false,
                            connected: connected_ssid.as_deref() == Some(ssid),
                        });
                    }
                }
            } else if let Some(block) = current.as_mut() {
                if line.contains('%') {
                    if let Some(percent) = parse_percent(line) {
                        block.signal = Some(percent);
                    }
                } else if line.contains("utenticaci") || line.contains("Authentication") {
                    // ASCII-safe substring: "Autenticación" loses its accent in
                    // the OEM codepage conversion.
                    if let Some(value) = split_field(line) {
                        block.secured = !value.eq_ignore_ascii_case("Open")
                            && !value.eq_ignore_ascii_case("Abierta");
                    }
                }
            }
        }
        if let Some(block) = current.take() {
            push_network(&mut networks, block);
        }
    }

    let payload: Vec<serde_json::Value> = networks
        .into_iter()
        .map(|n| {
            json!({
                "id": n.ssid,
                "ssid": n.ssid,
                "signalPercent": n.signal,
                "connected": n.connected,
                "secured": n.secured,
                "saved": n.saved,
                "supported": true
            })
        })
        .collect();

    serde_json::Value::Array(payload)
}

fn push_network(networks: &mut Vec<WifiBlock>, block: WifiBlock) {
    if block.ssid.is_empty() {
        return;
    }
    if let Some(existing) = networks.iter_mut().find(|n| n.ssid == block.ssid) {
        if existing.signal.is_none() {
            existing.signal = block.signal;
        }
        existing.secured |= block.secured;
        existing.connected |= block.connected;
        existing.saved |= block.saved;
        return;
    }
    networks.push(block);
}

fn normalize_ssid(value: &str) -> Option<String> {
    let trimmed = value.trim();
    // Never let an SSID inject extra arguments into netsh.
    if trimmed.is_empty()
        || trimmed.contains('"')
        || trimmed.contains('\n')
        || trimmed.contains('\r')
        || trimmed.len() > 64
    {
        return None;
    }
    Some(trimmed.to_string())
}

fn current_wifi_ssid() -> Option<String> {
    if let Some(stdout) = run_netsh(&["wlan", "show", "interfaces"]) {
        for raw in stdout.lines() {
            let line = raw.trim();
            if line.starts_with("SSID") && !line.contains("BSSID") {
                if let Some(value) = split_field(line) {
                    if !value.is_empty() {
                        return Some(value.to_string());
                    }
                }
            }
        }
    }

    // Windows 11 can block WLAN queries without the Location permission, but
    // the connection profile still names the active network.
    let script = "(Get-NetConnectionProfile | Where-Object { $_.InterfaceAlias -like '*Wi-Fi*' -or $_.InterfaceAlias -like '*WLAN*' }).Name";
    run_powershell(script).and_then(|name| {
        name.lines()
            .next()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    })
}

fn profile_exists(ssid: &str) -> bool {
    match run_netsh(&["wlan", "show", "profiles"]) {
        Some(stdout) => stdout
            .lines()
            .map(|l| l.trim())
            .any(|l| split_field(l).map(|v| v == ssid).unwrap_or(false)),
        None => false,
    }
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn valid_wifi_password(password: &str) -> bool {
    let length = password.chars().count();
    (8..=63).contains(&length) && !password.contains('\n') && !password.contains('\r')
}

/// Adds a WPA2 profile from a user-supplied password. The key is written to a
/// temporary file (never a command line), and the file is removed immediately.
fn add_wifi_profile(ssid: &str, password: &str) -> bool {
    if !valid_wifi_password(password) {
        return false;
    }

    let profile = format!(
        r#"<?xml version="1.0"?>
<WLANProfile xmlns="http://www.microsoft.com/networking/WLAN/profile/v1">
  <name>{ssid}</name>
  <SSIDConfig><SSID><name>{ssid}</name></SSID></SSIDConfig>
  <connectionType>ESS</connectionType>
  <connectionMode>auto</connectionMode>
  <MSM><security>
    <authEncryption><authentication>WPA2PSK</authentication><encryption>AES</encryption><useOneX>false</useOneX></authEncryption>
    <sharedKey><keyType>passPhrase</keyType><protected>false</protected><keyMaterial>{password}</keyMaterial></sharedKey>
  </security></MSM>
</WLANProfile>"#,
        ssid = xml_escape(ssid),
        password = xml_escape(password)
    );

    let path = std::env::temp_dir().join(format!(
        "lumabar-wlan-{}-{}.xml",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_nanos())
            .unwrap_or_default()
    ));
    if std::fs::write(&path, profile).is_err() {
        return false;
    }

    let filename_arg = format!("filename={}", path.display());
    let output = Command::new("netsh")
        .args(["wlan", "add", "profile", &filename_arg, "user=current"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let _ = std::fs::remove_file(&path);
    output.map(|out| out.status.success()).unwrap_or(false)
}

/// Connects to a saved Wi-Fi profile, or creates one from a supplied password,
/// and verifies the real result.
///
/// The original frontend expects one of these exact strings:
/// `connected` | `needs_password` | `wrong_password` | `unsupported`, and shows
/// "Couldn't join <ssid>" for anything else.
pub fn wifi_connect(id: &str, password: Option<&str>) -> serde_json::Value {
    let ssid = match normalize_ssid(id) {
        Some(s) => s,
        None => return json!("unsupported"),
    };

    let mut created_profile = false;
    if !profile_exists(&ssid) {
        match password {
            Some(password) if valid_wifi_password(password) => {
                if !add_wifi_profile(&ssid, password) {
                    return json!("wrong_password");
                }
                created_profile = true;
            }
            Some(_) => return json!("wrong_password"),
            None => return json!("needs_password"),
        }
    }

    let name_arg = format!("name={}", ssid);
    let output = match Command::new("netsh")
        .args(["wlan", "connect", &name_arg])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        Ok(out) => out,
        Err(_) => return json!("failed"),
    };

    let stdout = String::from_utf8_lossy(&output.stdout).to_lowercase();
    if !output.status.success() || stdout.contains("failed") || stdout.contains("no se pudo") {
        if created_profile {
            let _ = Command::new("netsh")
                .args(["wlan", "delete", "profile", &name_arg])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }
        return json!("failed");
    }

    // Verify the association instead of trusting the command exit code.
    let deadline = Instant::now() + Duration::from_secs(6);
    while Instant::now() < deadline {
        if current_wifi_ssid().as_deref() == Some(ssid.as_str()) {
            return json!("connected");
        }
        std::thread::sleep(Duration::from_millis(300));
    }

    if created_profile {
        let _ = Command::new("netsh")
            .args(["wlan", "delete", "profile", &name_arg])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        json!("wrong_password")
    } else {
        json!("failed")
    }
}

pub fn wifi_disconnect() -> serde_json::Value {
    let had_connection = current_wifi_ssid().is_some();
    let _ = Command::new("netsh")
        .args(["wlan", "disconnect"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    json!({
        "ok": true,
        "status": if had_connection { "disconnected" } else { "already_disconnected" }
    })
}

/// Real Bluetooth PnP devices, including the battery level Windows exposes.
/// Battery stays `null` when the device does not report it.
pub fn bluetooth_devices() -> serde_json::Value {
    let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$exclude = 'Wireless Bluetooth|Bluetooth.*Adapter|Transporte|Transport|Servicio|Service|Enumerad|Microsoft|Generic|Adapter|Perfil|Profile|Protocol|TDI|RFCOMM|Enumerator'
$devices = Get-PnpDevice -Class Bluetooth -Status OK | Where-Object { $_.FriendlyName -notmatch $exclude }
$out = @()
foreach ($d in $devices) {
  $battery = $null
  try {
    $prop = Get-PnpDeviceProperty -InstanceId $d.InstanceId -KeyName '{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2' -ErrorAction Stop
    if ($null -ne $prop.Data) { $battery = [int]$prop.Data }
  } catch { $battery = $null }
  $out += [pscustomobject]@{ name = $d.FriendlyName; instanceId = $d.InstanceId; battery = $battery }
}
if ($out.Count -eq 0) { '[]' } else { $out | ConvertTo-Json -Compress }
"#;

    let raw = match run_powershell(script) {
        Some(r) => r,
        None => return serde_json::Value::Array(Vec::new()),
    };
    let items = parse_json_or_array(&raw);

    let mut devices = Vec::new();
    for item in items {
        let name = item["name"].as_str().unwrap_or("").trim().to_string();
        if name.is_empty() {
            continue;
        }
        if devices
            .iter()
            .any(|d: &serde_json::Value| d["name"] == name)
        {
            continue;
        }
        let instance = item["instanceId"].as_str().unwrap_or("");
        devices.push(json!({
            "address": extract_bluetooth_address(instance),
            "name": name,
            "connected": true,
            "battery": item["battery"].as_i64(),
            "kind": classify_bluetooth_kind(&name)
        }));
    }

    serde_json::Value::Array(devices)
}

/// Connecting/disconnecting a paired Bluetooth device is not exposed through a
/// supported Win32 API. The previous implementation returned success without
/// doing anything; this reports the real limitation.
pub fn bluetooth_set_connected(address: &str, connected: bool) -> serde_json::Value {
    json!({
        "ok": false,
        "supported": false,
        "address": address,
        "requestedState": connected,
        "message": "connecting paired Bluetooth devices is not supported by this build"
    })
}

pub fn ethernet_adapters() -> serde_json::Value {
    let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$adapters = Get-NetAdapter -Physical | Where-Object { $_.InterfaceType -ne 'Wireless' -and $_.InterfaceType -ne 'Loopback' }
$out = @()
foreach ($a in $adapters) {
  $out += [pscustomobject]@{
    name = $a.Name
    description = $a.InterfaceDescription
    up = ($a.Status -eq 'Up')
    linkSpeed = "$($a.LinkSpeed)"
  }
}
if ($out.Count -eq 0) { '[]' } else { $out | ConvertTo-Json -Compress }
"#;

    let raw = match run_powershell(script) {
        Some(r) => r,
        None => return serde_json::Value::Array(Vec::new()),
    };
    let items = parse_json_or_array(&raw);

    let adapters: Vec<serde_json::Value> = items
        .into_iter()
        .map(|item| {
            let name = item["name"].as_str().unwrap_or("").to_string();
            json!({
                "id": name,
                "name": item["description"].as_str().unwrap_or(&name),
                "connected": item["up"].as_bool().unwrap_or(false),
                "speed": item["linkSpeed"].as_str().unwrap_or("unknown")
            })
        })
        .collect();

    serde_json::Value::Array(adapters)
}

/// Real network state used by the dock's status widget.
pub fn net_status() -> serde_json::Value {
    let wifi = wifi_networks(false);
    if let Some(ssid) = wifi
        .as_array()
        .and_then(|list| list.iter().find(|n| n["connected"] == true))
        .and_then(|n| n["ssid"].as_str())
    {
        return json!({
            "connected": true,
            "kind": "wifi",
            "ssid": ssid
        });
    }

    let ethernet = ethernet_adapters();
    if let Some(adapter) = ethernet
        .as_array()
        .and_then(|list| list.iter().find(|a| a["connected"] == true))
        .and_then(|a| a["name"].as_str())
    {
        return json!({
            "connected": true,
            "kind": "ethernet",
            "ssid": serde_json::Value::Null,
            "adapter": adapter
        });
    }

    json!({
        "connected": false,
        "kind": "offline",
        "ssid": serde_json::Value::Null
    })
}

/// Wi-Fi/Bluetooth radio availability, read from the actual Windows radio
/// objects rather than from the presence of an adapter.
pub fn radio_states() -> serde_json::Value {
    crate::radios::states()
}

fn classify_bluetooth_kind(name: &str) -> &'static str {
    let lower = name.to_lowercase();
    if lower.contains("mouse") || lower.contains("trackball") || lower.contains("pebble") {
        "mouse"
    } else if lower.contains("keyboard") || lower.contains("keys") {
        "keyboard"
    } else if lower.contains("headphone")
        || lower.contains("earbuds")
        || lower.contains("buds")
        || lower.contains("airpod")
        || lower.contains("wh-")
        || lower.contains("wf-")
    {
        "headphones"
    } else if lower.contains("controller") || lower.contains("xbox") || lower.contains("dualsense")
    {
        "gamepad"
    } else if lower.contains("phone")
        || lower.contains("galaxy")
        || lower.contains("tab ")
        || lower.contains("iphone")
        || lower.contains("macbook")
        || lower.contains("gt-")
    {
        "phone"
    } else {
        "other"
    }
}

/// Extracts the Bluetooth MAC from a PnP instance id. Returns null when the
/// id does not contain a full address (never a placeholder address).
fn extract_bluetooth_address(id: &str) -> serde_json::Value {
    let upper = id.to_uppercase();

    let candidate = if let Some(pos) = upper.find("DEV_") {
        let after = &upper[pos + 4..];
        let hex: String = after
            .chars()
            .take_while(|c| c.is_ascii_hexdigit())
            .collect();
        if hex.len() >= 12 {
            Some(hex[..12].to_string())
        } else {
            None
        }
    } else {
        let mut current = String::new();
        let mut found = None;
        for c in upper.chars() {
            if c.is_ascii_hexdigit() {
                current.push(c);
                if current.len() == 12 {
                    found = Some(current.clone());
                    break;
                }
            } else {
                current.clear();
            }
        }
        found
    };

    match candidate {
        Some(hex) => json!(format!(
            "{}:{}:{}:{}:{}:{}",
            &hex[0..2],
            &hex[2..4],
            &hex[4..6],
            &hex[6..8],
            &hex[8..10],
            &hex[10..12]
        )),
        None => serde_json::Value::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wifi_networks_are_real_or_empty() {
        let nets = wifi_networks(false);
        let arr = nets.as_array().unwrap();
        for n in arr {
            assert!(n["ssid"].as_str().map(|s| !s.is_empty()).unwrap_or(false));
            // Signal is either a real percentage or unknown; never a fixed 65/75/90.
            if let Some(value) = n["signalPercent"].as_u64() {
                assert!(value <= 100);
            }
        }
    }

    #[test]
    fn test_bluetooth_devices_have_no_fabricated_entries() {
        let devices = bluetooth_devices();
        let arr = devices.as_array().unwrap();
        for d in arr {
            assert!(d["name"].as_str().map(|s| !s.is_empty()).unwrap_or(false));
            // battery must be null when the device does not report it
            assert!(d["battery"].is_null() || d["battery"].is_i64());
        }
    }

    #[test]
    fn test_extract_bluetooth_address() {
        let id = r#"BTHENUM\DEV_88034CFC6983\7&1427D6F7&1&BLUETOOTHDEVICE_88034CFC6983"#;
        assert_eq!(extract_bluetooth_address(id), json!("88:03:4C:FC:69:83"));

        let id_le = r#"BTHLE\DEV_54986E3687DD\7&390D5796&1&54986E3687DD"#;
        assert_eq!(extract_bluetooth_address(id_le), json!("54:98:6E:36:87:DD"));

        assert!(extract_bluetooth_address("BTHENUM\\SOMETHING").is_null());
    }

    #[test]
    fn test_ssid_rejects_argument_injection() {
        assert!(normalize_ssid("MyNet").is_some());
        assert!(normalize_ssid("My\"Net").is_none());
        assert!(normalize_ssid("My\nNet").is_none());
        assert!(normalize_ssid("   ").is_none());
    }

    #[test]
    fn test_ethernet_adapters_are_real_or_empty() {
        let eth = ethernet_adapters();
        let arr = eth.as_array().unwrap();
        for a in arr {
            assert!(a["name"].as_str().map(|s| !s.is_empty()).unwrap_or(false));
            assert!(a["connected"].is_boolean());
        }
    }
}
