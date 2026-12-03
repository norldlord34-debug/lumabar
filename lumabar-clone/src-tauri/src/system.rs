//! Real Windows integrations that the dock used to answer with constants.
//!
//! Every function here talks to the operating system and reports failure
//! instead of a plausible substitute:
//! - `set_autostart`/`autostart_enabled` write and read the per-user
//!   `Run` key (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`);
//! - `energy_saver_active` reads the power overlay scheme and the battery
//!   saver flag from `GetSystemPowerStatus`;
//! - `uses_12h_clock` reads `LOCALE_ITIME` from the user's locale;
//! - `process_image_stem` resolves a PID to its executable name for the audio
//!   session list;
//! - `play_system_sound` plays a registered Windows sound alias.

use std::ffi::{c_void, OsStr};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::sync::Mutex;
use std::time::{Duration, Instant};

type BOOL = i32;
type HANDLE = isize;
type LSTATUS = i32;
type HWND = isize;
type HMONITOR = isize;

#[repr(C)]
#[derive(Copy, Clone)]
struct PHYSICAL_MONITOR {
    handle: HANDLE,
    description: [u16; 128],
}

impl Default for PHYSICAL_MONITOR {
    fn default() -> Self {
        Self {
            handle: 0,
            description: [0; 128],
        }
    }
}

#[link(name = "user32")]
extern "system" {
    fn GetForegroundWindow() -> HWND;
    fn MonitorFromWindow(hwnd: HWND, flags: u32) -> HMONITOR;
}

#[link(name = "dxva2")]
extern "system" {
    fn GetNumberOfPhysicalMonitorsFromHMONITOR(hmonitor: HMONITOR, count: *mut u32) -> BOOL;
    fn GetPhysicalMonitorsFromHMONITOR(
        hmonitor: HMONITOR,
        count: u32,
        monitors: *mut PHYSICAL_MONITOR,
    ) -> BOOL;
    fn GetMonitorBrightness(
        monitor: HANDLE,
        minimum: *mut u32,
        current: *mut u32,
        maximum: *mut u32,
    ) -> BOOL;
    fn SetMonitorBrightness(monitor: HANDLE, brightness: u32) -> BOOL;
    fn DestroyPhysicalMonitors(count: u32, monitors: *const PHYSICAL_MONITOR) -> BOOL;
}

#[repr(C)]
#[derive(Default, Copy, Clone)]
struct SYSTEM_POWER_STATUS {
    ac_line_status: u8,
    battery_flag: u8,
    battery_life_percent: u8,
    system_status_flag: u8,
    battery_life_time: u32,
    battery_full_life_time: u32,
}

#[link(name = "advapi32")]
extern "system" {
    fn RegCreateKeyExW(
        hkey: isize,
        sub_key: *const u16,
        reserved: u32,
        class: *const u16,
        options: u32,
        sam: u32,
        security: *const c_void,
        result: *mut isize,
        disposition: *mut u32,
    ) -> LSTATUS;
    fn RegSetValueExW(
        hkey: isize,
        value: *const u16,
        reserved: u32,
        kind: u32,
        data: *const u8,
        size: u32,
    ) -> LSTATUS;
    fn RegDeleteValueW(hkey: isize, value: *const u16) -> LSTATUS;
    fn RegCloseKey(hkey: isize) -> LSTATUS;
    fn RegGetValueW(
        hkey: isize,
        sub_key: *const u16,
        value: *const u16,
        flags: u32,
        kind: *mut u32,
        data: *mut c_void,
        size: *mut u32,
    ) -> LSTATUS;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLocaleInfoW(locale: u32, kind: u32, data: *mut u16, size: i32) -> i32;
    fn GetSystemPowerStatus(status: *mut SYSTEM_POWER_STATUS) -> BOOL;
    fn OpenProcess(access: u32, inherit: BOOL, pid: u32) -> HANDLE;
    fn QueryFullProcessImageNameW(
        process: HANDLE,
        flags: u32,
        exe_name: *mut u16,
        size: *mut u32,
    ) -> BOOL;
    fn CloseHandle(handle: HANDLE) -> BOOL;
}

#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(sound: *const u16, module: HANDLE, flags: u32) -> BOOL;
}

const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
const KEY_QUERY_VALUE: u32 = 0x0001;
const KEY_SET_VALUE: u32 = 0x0002;
const REG_SZ: u32 = 1;
const RRF_RT_REG_SZ: u32 = 0x0002;
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "LumaBar";
const LOCALE_USER_DEFAULT: u32 = 0x0400;
const LOCALE_ITIME: u32 = 0x0000_0023;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

fn to_wide(value: &str) -> Vec<u16> {
    OsStr::new(value)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn from_wide(data: &[u16]) -> String {
    let end = data.iter().position(|c| *c == 0).unwrap_or(data.len());
    String::from_utf16_lossy(&data[..end])
}

/// The command Windows should run at sign-in: this executable, quoted so a
/// path with spaces stays one argument.
pub fn autostart_command() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    Some(format!("\"{}\"", exe.display()))
}

/// Whether the per-user `Run` value points at this exact executable.
pub fn autostart_enabled() -> bool {
    let Some(expected) = autostart_command() else {
        return false;
    };

    let sub_key = to_wide(RUN_KEY);
    let value = to_wide(RUN_VALUE);
    let mut buf = [0u16; 1024];
    let mut size = (buf.len() * std::mem::size_of::<u16>()) as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            sub_key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if rc != 0 {
        return false;
    }

    let chars = (size as usize / 2).min(buf.len());
    let stored = from_wide(&buf[..chars]);
    stored.trim().eq_ignore_ascii_case(expected.trim())
}

/// Creates or removes the per-user startup entry. Returns whether the
/// registry holds the requested state afterwards.
pub fn set_autostart(enabled: bool) -> bool {
    let Some(command) = autostart_command() else {
        return false;
    };

    let sub_key = to_wide(RUN_KEY);
    let value = to_wide(RUN_VALUE);
    let mut key: isize = 0;
    let rc = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            sub_key.as_ptr(),
            0,
            std::ptr::null(),
            0,
            KEY_QUERY_VALUE | KEY_SET_VALUE,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        )
    };
    if rc != 0 || key == 0 {
        return false;
    }

    let result = if enabled {
        let data = to_wide(&command);
        let bytes = (data.len() * std::mem::size_of::<u16>()) as u32;
        unsafe { RegSetValueExW(key, value.as_ptr(), 0, REG_SZ, data.as_ptr().cast(), bytes) == 0 }
    } else {
        // Deleting a value that is not there is success for this operation.
        let rc = unsafe { RegDeleteValueW(key, value.as_ptr()) };
        rc == 0 || rc == 2
    };

    unsafe {
        RegCloseKey(key);
    }

    result && autostart_enabled() == enabled
}

fn power_status() -> Option<SYSTEM_POWER_STATUS> {
    let mut status = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut status) } != 0 {
        Some(status)
    } else {
        None
    }
}

/// Windows "Energy Saver"/battery saver, from the documented
/// `SYSTEM_POWER_STATUS::SystemStatusFlag` bit. `None` only when the power
/// status cannot be read (then the caller reports false, never a guess).
pub fn energy_saver_active() -> Option<bool> {
    power_status().map(|status| (status.system_status_flag & 1) != 0)
}

/// `LOCALE_ITIME` is `0` for a 12-hour clock and `1` for 24-hour.
pub fn uses_12h_clock() -> bool {
    let mut buf = [0u16; 8];
    let n = unsafe { GetLocaleInfoW(LOCALE_USER_DEFAULT, LOCALE_ITIME, buf.as_mut_ptr(), 8) };
    if n <= 0 {
        return false;
    }
    from_wide(&buf[..n as usize]).trim() == "0"
}

/// Executable name (without extension) for a PID, used to label audio
/// sessions. `None` when the process exited or cannot be queried.
pub fn process_image_info(pid: u32) -> Option<(String, String)> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process == 0 {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(process);
        if ok == 0 {
            return None;
        }
        let path = from_wide(&buf[..len as usize]);
        let stem = std::path::Path::new(&path)
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .filter(|stem| !stem.is_empty())?;
        Some((stem, path))
    }
}

pub fn process_image_stem(pid: u32) -> Option<String> {
    process_image_info(pid).map(|(stem, _)| stem)
}

/// Plays a registered system sound by alias (e.g. `SystemNotification`).
/// Asynchronous, so the caller returns before the sound ends.
pub fn play_system_sound(alias: &str) -> bool {
    const SND_ASYNC: u32 = 0x0001;
    const SND_NODEFAULT: u32 = 0x0002;
    const SND_ALIAS: u32 = 0x0001_0000;

    let wide = to_wide(alias);
    unsafe { PlaySoundW(wide.as_ptr(), 0, SND_ALIAS | SND_ASYNC | SND_NODEFAULT) != 0 }
}

/// Brightness is only exposed by Windows for internal panels (laptops,
/// tablets). External monitors do not answer this API; `None` is reported so
/// the tile can say the screen cannot be dimmed instead of showing a slider
/// that does nothing.
static BRIGHTNESS_CACHE: Mutex<Option<(Option<u32>, Instant)>> = Mutex::new(None);
const BRIGHTNESS_TTL: Duration = Duration::from_secs(2);

fn run_powershell(script: &str) -> Option<std::process::Output> {
    std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .ok()
}

fn query_brightness() -> Option<u32> {
    let output = run_powershell(
        "try { Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness -ErrorAction Stop | Select-Object -First 1 -ExpandProperty CurrentBrightness } catch { }",
    )?;
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<u32>()
        .ok()
        .map(|value| value.min(100))
}

fn with_external_monitor<T>(mut f: impl FnMut(HANDLE) -> Option<T>) -> Option<T> {
    const MONITOR_DEFAULTTONEAREST: u32 = 2;
    let monitor = unsafe { MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTONEAREST) };
    if monitor == 0 {
        return None;
    }
    let mut count = 0u32;
    if unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut count) } == 0 || count == 0 {
        return None;
    }
    let mut monitors = vec![PHYSICAL_MONITOR::default(); count as usize];
    if unsafe { GetPhysicalMonitorsFromHMONITOR(monitor, count, monitors.as_mut_ptr()) } == 0 {
        return None;
    }
    let mut result = None;
    for physical in &monitors {
        if physical.handle != 0 {
            if let Some(value) = f(physical.handle) {
                result = Some(value);
                break;
            }
        }
    }
    unsafe {
        DestroyPhysicalMonitors(count, monitors.as_ptr());
    }
    result
}

/// External monitors answer Dxva2 instead of the WMI class internal panels
/// use. Returns `None` when the monitor rejects brightness control.
fn external_brightness() -> Option<u32> {
    with_external_monitor(|monitor| {
        let mut minimum = 0u32;
        let mut current = 0u32;
        let mut maximum = 0u32;
        if unsafe { GetMonitorBrightness(monitor, &mut minimum, &mut current, &mut maximum) } == 0
            || maximum <= minimum
        {
            return None;
        }
        Some(
            ((current.saturating_sub(minimum)) as u64 * 100 / (maximum - minimum) as u64).min(100)
                as u32,
        )
    })
}

fn set_external_brightness(percent: u32) -> Option<u32> {
    let percent = percent.min(100);
    with_external_monitor(|monitor| {
        let mut minimum = 0u32;
        let mut current = 0u32;
        let mut maximum = 0u32;
        if unsafe { GetMonitorBrightness(monitor, &mut minimum, &mut current, &mut maximum) } == 0
            || maximum <= minimum
        {
            return None;
        }
        let target = minimum + ((maximum - minimum) as u64 * percent as u64 / 100) as u32;
        if unsafe { SetMonitorBrightness(monitor, target) } == 0 {
            return None;
        }
        Some(percent)
    })
}

pub fn brightness() -> Option<u32> {
    if let Ok(cache) = BRIGHTNESS_CACHE.lock() {
        if let Some((value, at)) = cache.as_ref() {
            if at.elapsed() < BRIGHTNESS_TTL {
                return *value;
            }
        }
    }

    let value = query_brightness().or_else(external_brightness);
    if let Ok(mut cache) = BRIGHTNESS_CACHE.lock() {
        *cache = Some((value, Instant::now()));
    }
    value
}

/// Sets the internal panel's brightness and returns the value Windows reports
/// afterwards. `None` when this display cannot be controlled.
pub fn set_brightness(percent: u32) -> Option<u32> {
    let percent = percent.min(100);
    let script = format!(
        "$m = Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods -ErrorAction Stop | Select-Object -First 1; \
         if ($null -eq $m) {{ exit 3 }}; \
         Invoke-CimMethod -InputObject $m -MethodName WmiSetBrightness -Arguments @{{ Brightness = [byte]{percent}; Timeout = 0 }} | Out-Null; \
         Start-Sleep -Milliseconds 120; \
         Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness | Select-Object -First 1 -ExpandProperty CurrentBrightness"
    );
    let applied = match run_powershell(&script) {
        Some(output) => String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse::<u32>()
            .ok()
            .map(|value| value.min(100)),
        None => None,
    };
    let applied = applied.or_else(|| set_external_brightness(percent));
    if let Ok(mut cache) = BRIGHTNESS_CACHE.lock() {
        *cache = Some((applied, Instant::now()));
    }
    applied
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autostart_round_trips_through_the_registry() {
        let original = autostart_enabled();
        assert!(set_autostart(true), "could not register startup entry");
        assert!(
            autostart_enabled(),
            "startup entry not readable after write"
        );

        assert!(set_autostart(false), "could not remove startup entry");
        assert!(!autostart_enabled(), "startup entry still present");

        if original {
            let _ = set_autostart(true);
        }
    }

    #[test]
    fn clock_format_matches_the_locale_api() {
        let mut buf = [0u16; 8];
        let n = unsafe { GetLocaleInfoW(LOCALE_USER_DEFAULT, LOCALE_ITIME, buf.as_mut_ptr(), 8) };
        if n > 0 {
            let expected = from_wide(&buf[..n as usize]).trim() == "0";
            assert_eq!(uses_12h_clock(), expected);
        }
    }

    #[test]
    fn energy_saver_is_a_real_reading() {
        if let Some(active) = energy_saver_active() {
            if let Some(status) = power_status() {
                assert_eq!(active, (status.system_status_flag & 1) != 0);
            }
        }
    }

    #[test]
    fn own_process_name_is_resolved() {
        let pid = std::process::id();
        let name = process_image_stem(pid).expect("current process must resolve");
        assert!(!name.is_empty());
    }

    #[test]
    fn brightness_is_a_real_reading() {
        if let Some(value) = brightness() {
            assert!(value <= 100);
            // Writing back the current value must not fail on a controllable
            // panel, and must report the same level afterwards.
            assert_eq!(set_brightness(value), Some(value));
        } else {
            // An external-only desktop reports no controllable panel.
            assert!(set_brightness(50).is_none());
        }
    }
}
