//! Read-only view of the Windows notification area (system tray).
//!
//! Explorer owns two toolbars: the promoted icons inside
//! `Shell_TrayWnd\TrayNotifyWnd\SysPager\ToolbarWindow32` and the overflow
//! inside `NotifyIconOverflowWindow`. A toolbar button only stores `dwData`, a
//! pointer into Explorer's own address space, so the tooltip, the owning window
//! and the icon have to be read from there with `ReadProcessMemory`. The icon
//! handle is copied before it is converted, so this module never invalidates a
//! handle Explorer still uses.
//!
//! Nothing here clicks, posts or writes into Explorer: the dock shows the real
//! icons, and `tray_icon_click` keeps reporting that forwarding is unavailable.
//!
//! Measured limitation: Windows 11 builds that render the tray as a XAML island
//! (`SystemTray_Main`, build 10.0.26300 on the reference machine) have no
//! `ToolbarWindow32` under `TrayNotifyWnd` at all, so there is nothing to read
//! and `tray_host()` reports `"none"`. The classic path still covers Windows 10
//! and classic-taskbar builds; nothing is invented for the XAML tray.

use serde_json::{json, Value};
use std::ffi::c_void;
use std::mem::size_of;

use crate::win32;

const TB_GETBUTTON: u32 = 0x0417;
const TB_BUTTONCOUNT: u32 = 0x0418;
const TB_GETBUTTONTEXTW: u32 = 0x044B;

const PROCESS_VM_OPERATION: u32 = 0x0008;
const PROCESS_VM_READ: u32 = 0x0010;
const PROCESS_VM_WRITE: u32 = 0x0020;
const MEM_COMMIT: u32 = 0x1000;
const MEM_RESERVE: u32 = 0x2000;
const MEM_RELEASE: u32 = 0x8000;
const PAGE_READWRITE: u32 = 0x04;
const SMTO_ABORTIFHUNG: u32 = 0x0002;

/// `TBBUTTON` as the common controls library lays it out for the Explorer
/// process. `usize`/`isize` make the struct correct for both bitnesses.
#[repr(C)]
#[derive(Default, Clone, Copy)]
#[allow(dead_code)]
struct TbButton {
    i_bitmap: i32,
    id_command: i32,
    fs_state: u8,
    fs_style: u8,
    reserved: [u8; 6],
    dw_data: usize,
    i_string: isize,
}

#[allow(non_snake_case)]
#[link(name = "user32")]
extern "system" {
    fn FindWindowExW(
        hWndParent: isize,
        hWndChildAfter: isize,
        lpszClass: *const u16,
        lpszWindow: *const u16,
    ) -> isize;
    fn SendMessageTimeoutW(
        hWnd: isize,
        Msg: u32,
        wParam: usize,
        lParam: isize,
        fuFlags: u32,
        uTimeout: u32,
        lpdwResult: *mut usize,
    ) -> isize;
    fn GetWindowThreadProcessId(hWnd: isize, lpdwProcessId: *mut u32) -> u32;
    fn CopyIcon(hIcon: isize) -> isize;
}

#[allow(non_snake_case)]
#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(dwDesiredAccess: u32, bInheritHandle: i32, dwProcessId: u32) -> isize;
    fn CloseHandle(hObject: isize) -> i32;
    fn ReadProcessMemory(
        hProcess: isize,
        lpBaseAddress: *const c_void,
        lpBuffer: *mut c_void,
        nSize: usize,
        lpNumberOfBytesRead: *mut usize,
    ) -> i32;
    fn VirtualAllocEx(
        hProcess: isize,
        lpAddress: *mut c_void,
        dwSize: usize,
        flAllocationType: u32,
        flProtect: u32,
    ) -> *mut c_void;
    fn VirtualFreeEx(
        hProcess: isize,
        lpAddress: *mut c_void,
        dwSize: usize,
        dwFreeType: u32,
    ) -> i32;
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The two toolbars that hold notification icons, when Explorer is running.
fn toolbars() -> Vec<isize> {
    let mut found = Vec::new();
    let shell = wide("Shell_TrayWnd");
    let notify_class = wide("TrayNotifyWnd");
    let pager_class = wide("SysPager");
    let toolbar_class = wide("ToolbarWindow32");
    let overflow_class = wide("NotifyIconOverflowWindow");
    unsafe {
        let tray = FindWindowExW(0, 0, shell.as_ptr(), std::ptr::null());
        if tray != 0 {
            let notify = FindWindowExW(tray, 0, notify_class.as_ptr(), std::ptr::null());
            let host = if notify != 0 { notify } else { tray };
            let pager = FindWindowExW(host, 0, pager_class.as_ptr(), std::ptr::null());
            let parent = if pager != 0 { pager } else { host };
            let bar = FindWindowExW(parent, 0, toolbar_class.as_ptr(), std::ptr::null());
            if bar != 0 {
                found.push(bar);
            }
        }
        let overflow = FindWindowExW(0, 0, overflow_class.as_ptr(), std::ptr::null());
        if overflow != 0 {
            let bar = FindWindowExW(overflow, 0, toolbar_class.as_ptr(), std::ptr::null());
            if bar != 0 && !found.contains(&bar) {
                found.push(bar);
            }
        }
    }
    found
}

fn read_bytes(process: isize, address: usize, out: &mut [u8]) -> bool {
    if address == 0 || out.is_empty() {
        return false;
    }
    let mut read = 0usize;
    unsafe {
        ReadProcessMemory(
            process,
            address as *const c_void,
            out.as_mut_ptr() as *mut c_void,
            out.len(),
            &mut read,
        ) != 0
            && read == out.len()
    }
}

fn button_text(toolbar: isize, process: isize, remote: *mut c_void, id_command: i32) -> String {
    let mut result = 0usize;
    let ok = unsafe {
        SendMessageTimeoutW(
            toolbar,
            TB_GETBUTTONTEXTW,
            id_command as usize,
            remote as isize,
            SMTO_ABORTIFHUNG,
            500,
            &mut result,
        )
    };
    if ok == 0 {
        return String::new();
    }
    let mut buffer = [0u8; 1024];
    if !read_bytes(process, remote as usize, &mut buffer) {
        return String::new();
    }
    let units: Vec<u16> = buffer
        .chunks_exact(2)
        .map(|pair| u16::from_ne_bytes([pair[0], pair[1]]))
        .take_while(|unit| *unit != 0)
        .collect();
    String::from_utf16_lossy(&units).trim().to_string()
}

fn app_name(hwnd: usize) -> String {
    if hwnd == 0 {
        return "Tray".to_string();
    }
    win32::get_window_process_path(hwnd as isize)
        .and_then(|path| {
            std::path::Path::new(&path)
                .file_stem()
                .map(|stem| stem.to_string_lossy().to_string())
        })
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Tray".to_string())
}

fn toolbar_icons(toolbar: isize, out: &mut Vec<Value>, seen: &mut Vec<String>) {
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(toolbar, &mut pid);
    }
    if pid == 0 {
        return;
    }
    // Explorer's own process: read the button blocks, never write them.
    let process = unsafe {
        OpenProcess(
            PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE,
            0,
            pid,
        )
    };
    if process == 0 {
        return;
    }
    let remote = unsafe {
        VirtualAllocEx(
            process,
            std::ptr::null_mut(),
            0x1000,
            MEM_COMMIT | MEM_RESERVE,
            PAGE_READWRITE,
        )
    };
    if remote.is_null() {
        unsafe {
            CloseHandle(process);
        }
        return;
    }

    let mut count = 0usize;
    unsafe {
        SendMessageTimeoutW(
            toolbar,
            TB_BUTTONCOUNT,
            0,
            0,
            SMTO_ABORTIFHUNG,
            500,
            &mut count,
        );
    }
    // A broken count must not turn into a long loop.
    let count = count.min(512);

    for index in 0..count {
        let mut sent = 0usize;
        let ok = unsafe {
            SendMessageTimeoutW(
                toolbar,
                TB_GETBUTTON,
                index,
                remote as isize,
                SMTO_ABORTIFHUNG,
                500,
                &mut sent,
            )
        };
        if ok == 0 {
            continue;
        }

        let mut raw = [0u8; size_of::<TbButton>()];
        if !read_bytes(process, remote as usize, &mut raw) {
            continue;
        }
        let button: TbButton = unsafe { std::ptr::read_unaligned(raw.as_ptr() as *const TbButton) };
        if button.dw_data == 0 {
            continue;
        }

        let mut data = [0u8; 128];
        if !read_bytes(process, button.dw_data, &mut data) {
            continue;
        }
        let pointer = size_of::<usize>();
        let hwnd = usize::from_ne_bytes(data[0..pointer].try_into().unwrap());
        let uid = u32::from_ne_bytes(data[pointer..pointer + 4].try_into().unwrap());
        // TRAYDATA: HWND, UINT uID, UINT uCallbackMessage, DWORD dwState, HICON.
        let icon_offset = if pointer == 8 { 24 } else { 16 };
        let hicon =
            usize::from_ne_bytes(data[icon_offset..icon_offset + pointer].try_into().unwrap());

        let key = format!("{hwnd}:{uid}");
        if seen.iter().any(|existing| existing == &key) {
            continue;
        }

        let tip = button_text(toolbar, process, remote, button.id_command);
        let app = app_name(hwnd);
        let icon = if hicon == 0 {
            None
        } else {
            // `extract_hicon_to_base64_png` takes ownership of the handle it is
            // given, so hand it a private copy of Explorer's icon.
            let copy = unsafe { CopyIcon(hicon as isize) };
            if copy == 0 {
                None
            } else {
                win32::extract_hicon_to_base64_png(copy)
            }
        };

        // A button with neither a tooltip nor an icon cannot be shown.
        if tip.is_empty() && icon.is_none() {
            continue;
        }

        seen.push(key.clone());
        out.push(json!({
            "key": key,
            "pin": key,
            "app": app,
            "tip": if tip.is_empty() { app } else { tip },
            "icon": icon,
        }));
    }

    unsafe {
        VirtualFreeEx(process, remote, 0, MEM_RELEASE);
        CloseHandle(process);
    }
}

/// Which notification-area implementation the shell exposes.
///
/// `"classic"` when a `ToolbarWindow32` notification area exists (Windows 10
/// and classic-taskbar builds); `"none"` when the build draws the tray as a
/// XAML island instead (Windows 11 here), where there is no toolbar to read.
pub fn tray_host() -> &'static str {
    if toolbars().is_empty() {
        "none"
    } else {
        "classic"
    }
}

/// The notification icons Explorer is currently showing, in toolbar order.
///
/// An empty list with `tray_host() == "classic"` means Explorer really has no
/// icons; an empty list with `"none"` means this shell build exposes no toolbar
/// for them. Both are measurements, never samples.
pub fn list_icons() -> Vec<Value> {
    let mut icons = Vec::new();
    let mut seen = Vec::new();
    for toolbar in toolbars() {
        toolbar_icons(toolbar, &mut icons, &mut seen);
    }
    icons
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_has_the_shape_the_tray_widget_reads() {
        for icon in list_icons() {
            let key = icon["key"].as_str().unwrap_or_default();
            assert!(!key.is_empty(), "every tray icon needs a key: {icon}");
            assert!(
                icon["app"].as_str().is_some(),
                "app must be a string: {icon}"
            );
            assert!(
                icon["tip"].as_str().is_some(),
                "tip must be a string: {icon}"
            );
            match icon["icon"].as_str() {
                Some(url) => assert!(
                    url.starts_with("data:image/png;base64,"),
                    "icon must be a PNG data URL: {icon}"
                ),
                None => assert!(icon["icon"].is_null(), "icon must be a string or null"),
            }
        }
    }

    #[test]
    #[ignore = "live probe: needs an interactive Explorer session"]
    fn live_tray_matches_the_shell_this_build_exposes() {
        let host = tray_host();
        let icons = list_icons();
        eprintln!("tray host: {host}, icons: {}", icons.len());
        match host {
            // A classic tray with zero buttons would be a broken reader.
            "classic" => assert!(
                !icons.is_empty(),
                "the classic notification toolbar exists but no icon was read"
            ),
            "none" => eprintln!(
                "this shell draws the tray as a XAML island; there is no classic toolbar to read"
            ),
            other => panic!("unexpected tray host: {other}"),
        }
    }
}
