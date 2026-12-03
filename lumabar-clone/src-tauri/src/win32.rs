use base64::Engine;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32};
use std::sync::{Mutex, OnceLock};

pub type HWND = isize;
pub type BOOL = i32;
pub type HICON = isize;
pub type HBITMAP = isize;
pub type HDC = isize;
pub type HANDLE = isize;
pub type HRGN = isize;

#[repr(C)]
#[derive(Clone, Copy)]
struct GUID {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const CLSID_SHELL_LINK: GUID = GUID {
    data1: 0x0002_1401,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

const IID_ISHELL_FOLDER: GUID = GUID {
    data1: 0x0002_14E6,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

const IID_IDATA_OBJECT: GUID = GUID {
    data1: 0x0000_010E,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

const IID_ISHELL_LINK_W: GUID = GUID {
    data1: 0x0002_14F9,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

const IID_IPERSIST_FILE: GUID = GUID {
    data1: 0x0000_010B,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

pub static DOCK_HEADROOM: AtomicI32 = AtomicI32::new(0);
pub static DOCK_OPEN: AtomicBool = AtomicBool::new(false);
pub static DOCK_AT_TOP: AtomicBool = AtomicBool::new(false);
pub static DOCK_AUTOHIDE: AtomicBool = AtomicBool::new(false);
pub static DOCK_SMART_HIDE: AtomicBool = AtomicBool::new(false);
pub static DOCK_LIFT: AtomicI32 = AtomicI32::new(0);
pub static DOCK_IS_HIDDEN: AtomicBool = AtomicBool::new(false);
pub static CAPTURE_EXCLUDED: AtomicBool = AtomicBool::new(false);
static ATTENTION_APP: OnceLock<tauri::AppHandle> = OnceLock::new();
static ATTENTION_HWNDS: Mutex<Vec<isize>> = Mutex::new(Vec::new());

const SW_HIDE: i32 = 0;
const SW_SHOWNOACTIVATE: i32 = 4;
const GW_HWNDNEXT: u32 = 2;
const WS_POPUP: i32 = 0x8000_0000u32 as i32;
const WS_MAXIMIZE: i32 = 0x0100_0000;
const WDA_NONE: u32 = 0x0000_0000;
const WDA_EXCLUDEFROMCAPTURE: u32 = 0x0000_0011;
const ABM_GETSTATE: u32 = 0x0000_0004;
const ABM_SETSTATE: u32 = 0x0000_000A;
const ABS_AUTOHIDE: isize = 0x0000_0001;
// Shell AppBar protocol. Registering the dock reserves its strip in the
// monitor work area, which is what keeps maximized windows from covering it.
const ABM_NEW: u32 = 0x0000_0000;
const ABM_REMOVE: u32 = 0x0000_0001;
const ABM_QUERYPOS: u32 = 0x0000_0002;
const ABM_SETPOS: u32 = 0x0000_0003;
const ABE_TOP: u32 = 0x0000_0001;
const ABE_BOTTOM: u32 = 0x0000_0003;

const SW_RESTORE: i32 = 9;
const SW_MINIMIZE: i32 = 6;
const SW_SHOWNORMAL: i32 = 1;
const WM_CLOSE: u32 = 0x0010;
const GWL_EXSTYLE: i32 = -20;
const WS_EX_TOOLWINDOW: i32 = 0x00000080;
const KEYEVENTF_KEYUP: u32 = 0x0002;
const VK_LWIN: u8 = 0x5B;
const VK_D: u8 = 0x44;

const WM_GETICON: u32 = 0x007F;
const ICON_SMALL: usize = 0;
const ICON_BIG: usize = 1;
const ICON_SMALL2: usize = 2;
const GCLP_HICON: i32 = -14;
const GCLP_HICONSM: i32 = -34;
const SMTO_ABORTIFHUNG: u32 = 0x0002;
const DIB_RGB_COLORS: u32 = 0;
const BI_RGB: u32 = 0;
const SHGFI_ICON: u32 = 0x000000100;
const SHGFI_USEFILEATTRIBUTES: u32 = 0x000000010;
const FILE_ATTRIBUTE_NORMAL: u32 = 0x00000080;
const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x00000010;
const SHGFI_LARGEICON: u32 = 0x000000000;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

#[repr(C)]
#[derive(Default, Copy, Clone)]
pub struct ICONINFO {
    pub f_icon: BOOL,
    pub x_hotspot: u32,
    pub y_hotspot: u32,
    pub hbm_mask: HBITMAP,
    pub hbm_color: HBITMAP,
}

#[repr(C)]
#[derive(Default, Copy, Clone)]
pub struct BITMAP {
    pub bm_type: i32,
    pub bm_width: i32,
    pub bm_height: i32,
    pub bm_width_bytes: i32,
    pub bm_planes: u16,
    pub bm_bits_pixel: u16,
    pub bm_bits: *mut std::ffi::c_void,
}

#[repr(C)]
#[derive(Default, Copy, Clone)]
pub struct BITMAPINFOHEADER {
    pub bi_size: u32,
    pub bi_width: i32,
    pub bi_height: i32,
    pub bi_planes: u16,
    pub bi_bit_count: u16,
    pub bi_compression: u32,
    pub bi_size_image: u32,
    pub bi_x_pels_per_meter: i32,
    pub bi_y_pels_per_meter: i32,
    pub bi_clr_used: u32,
    pub bi_clr_important: u32,
}

#[repr(C)]
pub struct BITMAPINFO {
    pub bmi_header: BITMAPINFOHEADER,
    pub bmi_colors: [u32; 1],
}

#[repr(C)]
pub struct SHFILEINFOW {
    pub h_icon: HICON,
    pub i_icon: i32,
    pub dw_attributes: u32,
    pub sz_display_name: [u16; 260],
    pub sz_type_name: [u16; 80],
}

#[repr(C)]
#[derive(Default, Copy, Clone)]
pub struct SYSTEM_POWER_STATUS {
    pub ac_line_status: u8,
    pub battery_flag: u8,
    pub battery_life_percent: u8,
    pub system_status_flag: u8,
    pub battery_life_time: u32,
    pub battery_full_life_time: u32,
}

#[repr(C)]
#[derive(Default, Copy, Clone)]
pub struct MEMORYSTATUSEX {
    pub dw_length: u32,
    pub dw_memory_load: u32,
    pub ull_total_phys: u64,
    pub ull_avail_phys: u64,
    pub ull_total_page_file: u64,
    pub ull_avail_page_file: u64,
    pub ull_total_virtual: u64,
    pub ull_avail_virtual: u64,
    pub ull_avail_extended_virtual: u64,
}

#[repr(C)]
#[derive(Default, Copy, Clone)]
pub struct SHQUERYRBINFO {
    pub cb_size: u32,
    pub i64_size: i64,
    pub i64_num_items: i64,
}

#[repr(C)]
#[derive(Default, Copy, Clone, Debug, PartialEq)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Default, Copy, Clone)]
pub struct SIZE {
    pub cx: i32,
    pub cy: i32,
}

#[repr(C)]
#[derive(Default, Copy, Clone, Debug, PartialEq)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct MONITORINFO {
    pub cb_size: u32,
    pub rc_monitor: RECT,
    pub rc_work: RECT,
    pub dw_flags: u32,
}

impl Default for MONITORINFO {
    fn default() -> Self {
        Self {
            cb_size: std::mem::size_of::<Self>() as u32,
            rc_monitor: RECT::default(),
            rc_work: RECT::default(),
            dw_flags: 0,
        }
    }
}

pub const MONITOR_DEFAULTTONEAREST: u32 = 0x00000002;

#[repr(C)]
#[derive(Default, Copy, Clone)]
struct LUID {
    low_part: u32,
    high_part: i32,
}

#[repr(C)]
#[derive(Default, Copy, Clone)]
struct DISPLAYCONFIG_RATIONAL {
    numerator: u32,
    denominator: u32,
}

#[repr(C)]
#[derive(Default, Copy, Clone)]
struct DISPLAYCONFIG_PATH_SOURCE_INFO {
    adapter_id: LUID,
    id: u32,
    mode_info_idx: u32,
    status_flags: u32,
}

#[repr(C)]
#[derive(Default, Copy, Clone)]
struct DISPLAYCONFIG_PATH_TARGET_INFO {
    adapter_id: LUID,
    id: u32,
    mode_info_idx: u32,
    output_technology: u32,
    rotation: u32,
    scaling: u32,
    refresh_rate: DISPLAYCONFIG_RATIONAL,
    scan_line_ordering: u32,
    target_available: i32,
    status_flags: u32,
}

#[repr(C)]
#[derive(Default, Copy, Clone)]
struct DISPLAYCONFIG_PATH_INFO {
    source_info: DISPLAYCONFIG_PATH_SOURCE_INFO,
    target_info: DISPLAYCONFIG_PATH_TARGET_INFO,
    flags: u32,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct DISPLAYCONFIG_MODE_INFO {
    bytes: [u8; 64],
}

impl Default for DISPLAYCONFIG_MODE_INFO {
    fn default() -> Self {
        Self { bytes: [0; 64] }
    }
}

#[repr(C)]
#[derive(Default, Copy, Clone)]
struct DISPLAYCONFIG_DEVICE_INFO_HEADER {
    info_type: u32,
    size: u32,
    adapter_id: LUID,
    id: u32,
}

#[repr(C)]
#[derive(Default, Copy, Clone)]
struct DISPLAYCONFIG_SOURCE_DEVICE_NAME {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    view_gdi_device_name: [u16; 32],
}

#[repr(C)]
#[derive(Copy, Clone)]
struct DISPLAYCONFIG_TARGET_DEVICE_NAME {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    flags: u32,
    output_technology: u32,
    edid_manufacture_id: u16,
    edid_product_code_id: u16,
    connector_instance: u32,
    monitor_friendly_device_name: [u16; 64],
    monitor_device_path: [u16; 128],
}

impl Default for DISPLAYCONFIG_TARGET_DEVICE_NAME {
    fn default() -> Self {
        Self {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER::default(),
            flags: 0,
            output_technology: 0,
            edid_manufacture_id: 0,
            edid_product_code_id: 0,
            connector_instance: 0,
            monitor_friendly_device_name: [0; 64],
            monitor_device_path: [0; 128],
        }
    }
}

const QDC_ONLY_ACTIVE_PATHS: u32 = 0x0000_0002;
const DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME: u32 = 1;
const DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME: u32 = 2;

#[repr(C, packed)]
#[derive(Default, Copy, Clone)]
pub struct DWM_THUMBNAIL_PROPERTIES {
    pub dw_flags: u32,
    pub rc_destination: RECT,
    pub rc_source: RECT,
    pub opacity: u8,
    pub f_visible: BOOL,
    pub f_source_client_area_only: BOOL,
}

pub const DWM_TNP_RECTDESTINATION: u32 = 0x00000001;
pub const DWM_TNP_RECTSOURCE: u32 = 0x00000002;
pub const DWM_TNP_OPACITY: u32 = 0x00000004;
pub const DWM_TNP_VISIBLE: u32 = 0x00000008;
pub const DWM_TNP_SOURCECLIENTAREAONLY: u32 = 0x00000010;

pub const CF_UNICODETEXT: u32 = 13;
pub const CF_HDROP: u32 = 15;
pub const CF_DIB: u32 = 8;
pub const GMEM_MOVEABLE: u32 = 0x0002;
pub const SM_CXSCREEN: i32 = 0;
pub const SM_CYSCREEN: i32 = 1;
pub const SM_XVIRTUALSCREEN: i32 = 76;
pub const SM_YVIRTUALSCREEN: i32 = 77;
pub const SM_CXVIRTUALSCREEN: i32 = 78;
pub const SM_CYVIRTUALSCREEN: i32 = 79;
pub const SND_ASYNC: u32 = 0x0001;
pub const SND_NODEFAULT: u32 = 0x0002;
pub const SND_FILENAME: u32 = 0x00020000;

type WNDENUMPROC = unsafe extern "system" fn(HWND, isize) -> BOOL;
type SUBCLASSPROC = unsafe extern "system" fn(HWND, u32, usize, isize, usize, usize) -> isize;

const GWL_STYLE: i32 = -16;
const WS_MAXIMIZEBOX: i32 = 0x00010000;
const WS_MINIMIZEBOX: i32 = 0x00020000;
const WS_EX_APPWINDOW: i32 = 0x00040000;
const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_FRAMECHANGED: u32 = 0x0020;
const SWP_NOCOPYBITS: u32 = 0x0100;

#[link(name = "comctl32")]
extern "system" {
    fn GetDpiForWindow(hwnd: HWND) -> u32;
    fn SetWindowSubclass(
        hWnd: HWND,
        pfnSubclass: Option<SUBCLASSPROC>,
        uIdSubclass: usize,
        dwRefData: usize,
    ) -> BOOL;
    fn DefSubclassProc(hWnd: HWND, uMsg: u32, wParam: usize, lParam: isize) -> isize;
}

#[link(name = "user32")]
extern "system" {
    fn GetForegroundWindow() -> HWND;
    fn SetForegroundWindow(hWnd: HWND) -> BOOL;
    fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> BOOL;
    fn IsIconic(hWnd: HWND) -> BOOL;
    fn IsWindowVisible(hWnd: HWND) -> BOOL;
    fn GetWindowLongW(hWnd: HWND, nIndex: i32) -> i32;
    fn SetWindowLongW(hWnd: HWND, nIndex: i32, dwNewLong: i32) -> i32;
    fn SetWindowPos(
        hWnd: HWND,
        hWndInsertAfter: HWND,
        X: i32,
        Y: i32,
        cx: i32,
        cy: i32,
        uFlags: u32,
    ) -> BOOL;
    fn RegisterWindowMessageW(lpString: *const u16) -> u32;
    fn GetWindowTextW(hWnd: HWND, lpString: *mut u16, nMaxCount: i32) -> i32;
    fn PostMessageW(hWnd: HWND, Msg: u32, wParam: usize, lParam: isize) -> BOOL;
    fn EnumWindows(lpEnumFunc: WNDENUMPROC, lParam: isize) -> BOOL;
    fn keybd_event(bVk: u8, bScan: u8, dwFlags: u32, dwExtraInfo: usize);
    fn BringWindowToTop(hWnd: HWND) -> BOOL;
    fn GetAsyncKeyState(vKey: i32) -> i16;
    fn SystemParametersInfoW(
        uiAction: u32,
        uiParam: u32,
        pvParam: *mut std::ffi::c_void,
        fWinIni: u32,
    ) -> BOOL;
    fn GetIconInfo(hIcon: HICON, piconinfo: *mut ICONINFO) -> BOOL;
    fn DestroyIcon(hIcon: HICON) -> BOOL;
    fn CopyIcon(hIcon: HICON) -> HICON;
    fn GetDC(hWnd: HWND) -> HDC;
    fn ReleaseDC(hWnd: HWND, hDC: HDC) -> i32;
    fn SendMessageTimeoutW(
        hWnd: HWND,
        Msg: u32,
        wParam: usize,
        lParam: isize,
        fuFlags: u32,
        uTimeout: u32,
        lpdwResult: *mut usize,
    ) -> isize;
    fn GetClassLongPtrW(hWnd: HWND, nIndex: i32) -> usize;
    fn GetWindowThreadProcessId(hWnd: HWND, lpdwProcessId: *mut u32) -> u32;
    fn AttachThreadInput(idAttach: u32, idAttachTo: u32, fAttach: BOOL) -> BOOL;
    fn GetWindowRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    fn SetWindowRgn(hWnd: HWND, hRgn: HRGN, bRedraw: BOOL) -> i32;
    fn WindowFromPoint(point: POINT) -> HWND;
    fn GetAncestor(hwnd: HWND, gaFlags: u32) -> HWND;
    fn GetSystemMetrics(nIndex: i32) -> i32;
    fn OpenClipboard(hWndNewOwner: HWND) -> BOOL;
    fn CloseClipboard() -> BOOL;
    fn EmptyClipboard() -> BOOL;
    fn SetClipboardData(uFormat: u32, hMem: HANDLE) -> HANDLE;
    fn MonitorFromWindow(hwnd: HWND, dwFlags: u32) -> HANDLE;
    fn GetMonitorInfoW(hMonitor: HANDLE, lpmi: *mut MONITORINFO) -> BOOL;
    fn FindWindowExW(
        hWndParent: HWND,
        hWndChildAfter: HWND,
        lpszClass: *const u16,
        lpszWindow: *const u16,
    ) -> HWND;
    fn SetWindowDisplayAffinity(hWnd: HWND, dwAffinity: u32) -> BOOL;
    fn GetWindow(hWnd: HWND, uCmd: u32) -> HWND;
    fn GetDisplayConfigBufferSizes(
        flags: u32,
        num_path_array_elements: *mut u32,
        num_mode_info_array_elements: *mut u32,
    ) -> i32;
    fn QueryDisplayConfig(
        flags: u32,
        num_path_array_elements: *mut u32,
        path_array: *mut DISPLAYCONFIG_PATH_INFO,
        num_mode_info_array_elements: *mut u32,
        mode_info_array: *mut DISPLAYCONFIG_MODE_INFO,
        current_topology_id: *mut u32,
    ) -> i32;
    fn DisplayConfigGetDeviceInfo(request_packet: *mut DISPLAYCONFIG_DEVICE_INFO_HEADER) -> i32;
    fn SetWinEventHook(
        eventMin: u32,
        eventMax: u32,
        hmodWinEventProc: isize,
        pfnWinEventProc: Option<
            unsafe extern "system" fn(isize, u32, isize, i32, i32, u32, u32) -> (),
        >,
        idProcess: u32,
        idThread: u32,
        dwFlags: u32,
    ) -> isize;
    fn UnhookWinEvent(hWinEventHook: isize) -> BOOL;
}

#[link(name = "gdi32")]
extern "system" {
    fn GetObjectW(hgdiobj: HBITMAP, cbBuffer: i32, lpvObject: *mut std::ffi::c_void) -> i32;
    fn GetDIBits(
        hdc: HDC,
        hbm: HBITMAP,
        start: u32,
        cLines: u32,
        lpvBits: *mut std::ffi::c_void,
        lpbmi: *mut BITMAPINFO,
        usage: u32,
    ) -> i32;
    fn DeleteObject(ho: HBITMAP) -> BOOL;
    fn CreateRectRgn(x1: i32, y1: i32, x2: i32, y2: i32) -> HRGN;
    fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> HBITMAP;
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn SelectObject(hdc: HDC, h: HANDLE) -> HANDLE;
    fn BitBlt(
        hdc: HDC,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        hdcSrc: HDC,
        x1: i32,
        y1: i32,
        rop: u32,
    ) -> BOOL;
    fn DeleteDC(hdc: HDC) -> BOOL;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentThreadId() -> u32;
    fn GetSystemPowerStatus(lpSystemPowerStatus: *mut SYSTEM_POWER_STATUS) -> BOOL;
    fn GlobalMemoryStatusEx(lpBuffer: *mut MEMORYSTATUSEX) -> BOOL;
    fn OpenProcess(dwDesiredAccess: u32, bInheritHandle: BOOL, dwProcessId: u32) -> HANDLE;
    fn GetApplicationUserModelId(
        hProcess: HANDLE,
        applicationUserModelIdLength: *mut u32,
        applicationUserModelId: *mut u16,
    ) -> u32;
    fn QueryFullProcessImageNameW(
        hProcess: HANDLE,
        dwFlags: u32,
        lpExeName: *mut u16,
        lpdwSize: *mut u32,
    ) -> BOOL;
    fn CloseHandle(hObject: HANDLE) -> BOOL;
    fn GlobalAlloc(uFlags: u32, dwBytes: usize) -> HANDLE;
    fn GlobalLock(hMem: HANDLE) -> *mut std::ffi::c_void;
    fn GlobalUnlock(hMem: HANDLE) -> BOOL;
    fn GlobalFree(hMem: HANDLE) -> HANDLE;
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        hwnd: HWND,
        lpOperation: *const u16,
        lpFile: *const u16,
        lpParameters: *const u16,
        lpDirectory: *const u16,
        nShowCmd: i32,
    ) -> isize;
    fn SHQueryRecycleBinW(pszRootPath: *const u16, pSHQueryRBInfo: *mut SHQUERYRBINFO) -> i32;
    fn SHEmptyRecycleBinW(hwnd: HWND, pszRootPath: *const u16, dwFlags: u32) -> i32;
    fn SHParseDisplayName(
        pszName: *const u16,
        pbc: *mut std::ffi::c_void,
        ppidl: *mut *mut std::ffi::c_void,
        sfgaoIn: u32,
        psfgaoOut: *mut u32,
    ) -> i32;
    fn SHBindToParent(
        pidl: *const std::ffi::c_void,
        riid: *const GUID,
        ppv: *mut *mut std::ffi::c_void,
        ppidlLast: *mut *const std::ffi::c_void,
    ) -> i32;
    fn SHCreateDataObject(
        pidlFolder: *const std::ffi::c_void,
        cidl: u32,
        apidl: *const *const std::ffi::c_void,
        pdtInner: *mut std::ffi::c_void,
        riid: *const GUID,
        ppv: *mut *mut std::ffi::c_void,
    ) -> i32;
    fn SHDoDragDrop(
        hwnd: HWND,
        pdt: *mut std::ffi::c_void,
        pdsrc: *mut std::ffi::c_void,
        dwEffect: u32,
        pdwEffect: *mut u32,
    ) -> i32;
    fn SHGetFileInfoW(
        pszPath: *const u16,
        dwFileAttributes: u32,
        psfi: *mut SHFILEINFOW,
        cbFileInfo: u32,
        uFlags: u32,
    ) -> usize;
    fn SHAppBarMessage(dwMessage: u32, pData: *mut APPBARDATA) -> usize;
    fn SHFileOperationW(lpFileOp: *mut SHFILEOPSTRUCTW) -> i32;
    fn ExtractIconExW(
        lpszFile: *const u16,
        nIconIndex: i32,
        phiconLarge: *mut HICON,
        phiconSmall: *mut HICON,
        nIcons: u32,
    ) -> u32;
}

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(pvReserved: *mut std::ffi::c_void, dwCoInit: u32) -> i32;
    fn CoUninitialize();
    fn OleInitialize(pvReserved: *mut std::ffi::c_void) -> i32;
    fn OleUninitialize();
    fn CoCreateInstance(
        rclsid: *const GUID,
        pUnkOuter: *mut std::ffi::c_void,
        dwClsContext: u32,
        riid: *const GUID,
        ppv: *mut *mut std::ffi::c_void,
    ) -> i32;
    fn CoTaskMemFree(pv: *mut std::ffi::c_void);
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: HWND,
        dwAttribute: u32,
        pvAttribute: *const std::ffi::c_void,
        cbAttribute: u32,
    ) -> i32;
    fn DwmRegisterThumbnail(
        hwndDestination: HWND,
        hwndSource: HWND,
        phThumbnailId: *mut HANDLE,
    ) -> i32;
    fn DwmUpdateThumbnailProperties(
        hThumbnailId: HANDLE,
        ptnProperties: *const DWM_THUMBNAIL_PROPERTIES,
    ) -> i32;
    fn DwmQueryThumbnailSourceSize(hThumbnailId: HANDLE, pSize: *mut SIZE) -> i32;
    fn DwmFlush() -> i32;
    fn DwmUnregisterThumbnail(hThumbnailId: HANDLE) -> i32;
}

#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(pszSound: *const u16, hmod: HANDLE, fdwSound: u32) -> BOOL;
}

pub const VK_VOLUME_MUTE: u8 = 0xAD;
pub const VK_VOLUME_DOWN: u8 = 0xAE;
pub const VK_VOLUME_UP: u8 = 0xAF;
pub const VK_MEDIA_NEXT_TRACK: u8 = 0xB0;
pub const VK_MEDIA_PREV_TRACK: u8 = 0xB1;
pub const VK_MEDIA_STOP: u8 = 0xB2;
pub const VK_MEDIA_PLAY_PAUSE: u8 = 0xB3;

pub fn send_key(vk: u8) {
    unsafe {
        keybd_event(vk, 0, 0, 0);
        keybd_event(vk, 0, KEYEVENTF_KEYUP, 0);
    }
}

pub fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub fn get_foreground_window() -> HWND {
    unsafe { GetForegroundWindow() }
}

/// The native shell emits `EVENT_SYSTEM_ALERT` when a window asks for
/// attention (a taskbar flash). Keeping the hook out of process and forwarding
/// only the window handle is what fills the dock badge; no content is read.
pub fn attention_windows() -> Vec<isize> {
    ATTENTION_HWNDS
        .lock()
        .map(|list| list.clone())
        .unwrap_or_default()
}

unsafe extern "system" fn attention_callback(
    _hook: isize,
    _event: u32,
    hwnd: isize,
    _id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if hwnd == 0 {
        return;
    }
    let mut list = match ATTENTION_HWNDS.lock() {
        Ok(list) => list,
        Err(poisoned) => poisoned.into_inner(),
    };
    if !list.contains(&hwnd) {
        list.push(hwnd);
    }
    if list.len() > 32 {
        let drop = list.len() - 32;
        list.drain(0..drop);
    }
    if let Some(app) = ATTENTION_APP.get() {
        use tauri::Emitter;
        let _ = app.emit("window-attention", list.clone());
    }
}

pub fn start_attention_watcher(app: tauri::AppHandle) {
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, GetMessageW, TranslateMessage, MSG,
    };

    const WINEVENT_OUTOFCONTEXT: u32 = 0x0000;
    const WINEVENT_SKIPOWNPROCESS: u32 = 0x0002;
    const EVENT_SYSTEM_ALERT: u32 = 0x0002;
    let _ = ATTENTION_APP.set(app);
    std::thread::spawn(|| {
        let hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_ALERT,
                EVENT_SYSTEM_ALERT,
                0,
                Some(attention_callback),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        if hook == 0 {
            return;
        }
        let mut message = MSG::default();
        loop {
            let result = unsafe { GetMessageW(&mut message, None, 0, 0) };
            if result.0 <= 0 {
                break;
            }
            unsafe {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        unsafe {
            let _ = UnhookWinEvent(hook);
        }
    });
}

pub fn is_left_mouse_down() -> bool {
    const VK_LBUTTON: i32 = 0x01;
    unsafe { (GetAsyncKeyState(VK_LBUTTON) as u16 & 0x8000) != 0 }
}

pub fn focus_window(hwnd: HWND) -> bool {
    if hwnd == 0 {
        return false;
    }
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        BringWindowToTop(hwnd);
        if SetForegroundWindow(hwnd) != 0 {
            return true;
        }
        let fg = GetForegroundWindow();
        if fg != 0 && fg != hwnd {
            let fg_tid = GetWindowThreadProcessId(fg, std::ptr::null_mut());
            let cur_tid = GetCurrentThreadId();
            if fg_tid != 0 && cur_tid != 0 && fg_tid != cur_tid {
                let attached = AttachThreadInput(cur_tid, fg_tid, 1) != 0;
                BringWindowToTop(hwnd);
                let ok = SetForegroundWindow(hwnd) != 0;
                if attached {
                    AttachThreadInput(cur_tid, fg_tid, 0);
                }
                return ok;
            }
        }
        false
    }
}

pub fn minimize_window(hwnd: HWND) -> bool {
    unsafe { ShowWindow(hwnd, SW_MINIMIZE) != 0 }
}

pub fn close_window(hwnd: HWND) -> bool {
    unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) != 0 }
}

pub fn open_start_menu() {
    unsafe {
        keybd_event(VK_LWIN, 0, 0, 0);
        keybd_event(VK_LWIN, 0, KEYEVENTF_KEYUP, 0);
    }
}

/// The real Show Desktop gesture (Win+D), not the Start menu.
pub fn show_desktop() {
    unsafe {
        keybd_event(VK_LWIN, 0, 0, 0);
        keybd_event(VK_D, 0, 0, 0);
        keybd_event(VK_D, 0, KEYEVENTF_KEYUP, 0);
        keybd_event(VK_LWIN, 0, KEYEVENTF_KEYUP, 0);
    }
}

/// Opens the Windows on-screen keyboard. `osk.exe` runs with UIAccess, so
/// `CreateProcess`/`Command::spawn` from an ordinary app can fail with access
/// denied; ShellExecute is the supported entry point. `TabTip.exe` covers
/// Windows 11 builds where the classic keyboard is unavailable.
pub fn toggle_onscreen_keyboard() -> bool {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
    let osk = std::path::PathBuf::from(&root)
        .join("System32")
        .join("osk.exe");
    if let Some(path) = osk.to_str() {
        if osk.exists() && shell_open(path, None) {
            return true;
        }
    }

    let tabtip = std::env::var("CommonProgramFiles")
        .map(|root| {
            std::path::PathBuf::from(root)
                .join("microsoft shared")
                .join("ink")
                .join("TabTip.exe")
        })
        .ok()
        .filter(|path| path.exists());

    tabtip
        .as_deref()
        .and_then(|path| path.to_str())
        .is_some_and(|path| shell_open(path, None))
}

pub fn shell_open(target: &str, params: Option<&str>) -> bool {
    let target_w = to_wide(target);
    let params_w = params.map(to_wide);
    let params_ptr = params_w
        .as_ref()
        .map(|v| v.as_ptr())
        .unwrap_or(std::ptr::null());
    let op_w = to_wide("open");

    let res = unsafe {
        ShellExecuteW(
            0,
            op_w.as_ptr(),
            target_w.as_ptr(),
            params_ptr,
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    res > 32
}

pub fn get_power_status() -> Option<SYSTEM_POWER_STATUS> {
    let mut status = SYSTEM_POWER_STATUS::default();
    let res = unsafe { GetSystemPowerStatus(&mut status) };
    if res != 0 {
        Some(status)
    } else {
        None
    }
}

pub fn get_memory_status() -> Option<MEMORYSTATUSEX> {
    let mut status = MEMORYSTATUSEX {
        dw_length: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    let res = unsafe { GlobalMemoryStatusEx(&mut status) };
    if res != 0 {
        Some(status)
    } else {
        None
    }
}

pub fn get_recycle_bin_info() -> (i64, i64) {
    let mut info = SHQUERYRBINFO {
        cb_size: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    let res = unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) };
    if res == 0 {
        (info.i64_num_items, info.i64_size)
    } else {
        (0, 0)
    }
}

pub fn get_recycle_bin_info_for_drive(root: &str) -> (i64, i64) {
    let root_w = to_wide(root);
    let mut info = SHQUERYRBINFO {
        cb_size: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    let res = unsafe { SHQueryRecycleBinW(root_w.as_ptr(), &mut info) };
    if res == 0 {
        (info.i64_num_items, info.i64_size)
    } else {
        (0, 0)
    }
}

pub fn empty_recycle_bin() -> bool {
    const SHERB_NOCONFIRMATION: u32 = 0x00000001;
    const SHERB_NOPROGRESSUI: u32 = 0x00000002;
    const SHERB_NOSOUND: u32 = 0x00000004;
    let res = unsafe {
        SHEmptyRecycleBinW(
            0,
            std::ptr::null(),
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
        )
    };
    res == 0
}

#[repr(C)]
struct SHFILEOPSTRUCTW {
    hwnd: HANDLE,
    w_func: u32,
    p_from: *const u16,
    p_to: *const u16,
    f_flags: u16,
    f_any_operations_aborted: BOOL,
    h_name_mappings: *mut std::ffi::c_void,
    lpsz_progress_title: *const u16,
}

/// Moves real paths to the Recycle Bin (undoable) and returns how many were
/// accepted. Missing paths are skipped, never invented. `FOF_ALLOWUNDO` is
/// what makes this a recycle instead of an unlink.
pub fn recycle_paths(paths: &[String]) -> usize {
    const FO_DELETE: u32 = 0x0003;
    const FOF_SILENT: u16 = 0x0004;
    const FOF_NOCONFIRMATION: u16 = 0x0010;
    const FOF_ALLOWUNDO: u16 = 0x0040;
    const FOF_NOERRORUI: u16 = 0x0400;

    let mut from: Vec<u16> = Vec::new();
    let mut requested = 0usize;
    for path in paths {
        if path.trim().is_empty() || !std::path::Path::new(path).exists() {
            continue;
        }
        from.extend(OsStr::new(path).encode_wide());
        from.push(0);
        requested += 1;
    }
    if requested == 0 {
        return 0;
    }
    // The shell expects a double-NUL terminated list.
    from.push(0);

    let mut operation = SHFILEOPSTRUCTW {
        hwnd: 0,
        w_func: FO_DELETE,
        p_from: from.as_ptr(),
        p_to: std::ptr::null(),
        f_flags: FOF_SILENT | FOF_NOCONFIRMATION | FOF_ALLOWUNDO | FOF_NOERRORUI,
        f_any_operations_aborted: 0,
        h_name_mappings: std::ptr::null_mut(),
        lpsz_progress_title: std::ptr::null(),
    };
    let result = unsafe { SHFileOperationW(&mut operation) };
    if result == 0 && operation.f_any_operations_aborted == 0 {
        requested
    } else {
        0
    }
}

const SPI_SETDESKWALLPAPER: u32 = 0x0014;
const SPI_GETDESKWALLPAPER: u32 = 0x0073;
const SPIF_UPDATEINIFILE: u32 = 0x0001;
const SPIF_SENDCHANGE: u32 = 0x0002;

pub fn set_desktop_wallpaper(path: &str) -> bool {
    let wide = to_wide(path);
    let res = unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            wide.as_ptr() as *mut std::ffi::c_void,
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    };
    res != 0
}

pub fn get_desktop_wallpaper() -> Option<String> {
    let mut buf = [0u16; 512];
    let res = unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            buf.as_mut_ptr() as *mut std::ffi::c_void,
            0,
        )
    };
    if res != 0 {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let path = String::from_utf16_lossy(&buf[..len]);
        let trimmed = path.trim();
        if !trimmed.is_empty() && std::path::Path::new(trimmed).exists() {
            return Some(trimmed.to_string());
        }
    }

    // Fallback: Windows Themes TranscodedWallpaper
    if let Ok(appdata) = std::env::var("APPDATA") {
        let p = std::path::PathBuf::from(appdata)
            .join("Microsoft")
            .join("Windows")
            .join("Themes")
            .join("TranscodedWallpaper");
        if p.exists() {
            if let Some(s) = p.to_str() {
                return Some(s.to_string());
            }
        }
    }

    None
}

#[repr(C)]
pub struct BITMAPINFO_MONO {
    pub bmi_header: BITMAPINFOHEADER,
    pub bmi_colors: [u32; 2],
}

unsafe extern "system" fn dock_subclass_proc(
    hwnd: HWND,
    msg: u32,
    w_param: usize,
    l_param: isize,
    _id_subclass: usize,
    _ref_data: usize,
) -> isize {
    const WM_ERASEBKGND: u32 = 0x0014;
    const WM_NCPAINT: u32 = 0x0085;
    const WM_NCACTIVATE: u32 = 0x0086;
    const WM_STYLECHANGING: u32 = 0x007C;
    match msg {
        WM_ERASEBKGND => 1,
        WM_NCPAINT => 0,
        WM_NCACTIVATE => 1,
        WM_STYLECHANGING if (w_param as i32) == GWL_EXSTYLE && l_param != 0 => {
            #[repr(C)]
            struct StyleStruct {
                style_old: u32,
                style_new: u32,
            }
            let ss = &mut *(l_param as *mut StyleStruct);
            ss.style_new = (ss.style_new | WS_EX_TOOLWINDOW as u32) & !(WS_EX_APPWINDOW as u32);
            DefSubclassProc(hwnd, msg, w_param, l_param)
        }
        _ => DefSubclassProc(hwnd, msg, w_param, l_param),
    }
}

/// Applies Win32 borderless tool-window flags, DWM peek exclusion, and background/non-client
/// paint suppression so transparent overlays never paint a white frame or erase background.
pub fn setup_dock_window_chrome(hwnd: HWND) {
    if hwnd == 0 {
        return;
    }
    const DOCK_SUBCLASS_ID: usize = 0x646f_636b; // 'dock'
    unsafe {
        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let new_ex_style = (ex_style | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW;
        if new_ex_style != ex_style {
            SetWindowLongW(hwnd, GWL_EXSTYLE, new_ex_style);
        }

        let style = GetWindowLongW(hwnd, GWL_STYLE);
        let new_style = style & !(WS_MINIMIZEBOX | WS_MAXIMIZEBOX);
        if new_style != style {
            SetWindowLongW(hwnd, GWL_STYLE, new_style);
        }

        SetWindowPos(
            hwnd,
            0,
            0,
            0,
            0,
            0,
            SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        SetWindowSubclass(hwnd, Some(dock_subclass_proc), DOCK_SUBCLASS_ID, 0);
        // Disable Windows 11 automatic 1px DWM window border if DWM falls back to frame rendering.
        const DWMWA_BORDER_COLOR: u32 = 34;
        const DWMWA_COLOR_NONE: u32 = 0xFFFFFFFE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &DWMWA_COLOR_NONE as *const _ as *const std::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
        );
    }
    let _ = set_window_excluded_from_peek(hwnd);
}

/// Effective DPI scale of a window (`GetDpiForWindow / 96`).
pub fn dpi_for_window(hwnd: HWND) -> Option<f64> {
    if hwnd == 0 {
        return None;
    }
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 {
        None
    } else {
        Some(dpi as f64 / 96.0)
    }
}

pub fn set_window_pos_dock(hwnd: HWND, x: i32, y: i32, width: i32, height: i32) -> bool {
    if hwnd == 0 {
        return false;
    }
    unsafe {
        SetWindowPos(
            hwnd,
            0,
            x,
            y,
            width.max(1),
            height.max(1),
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS,
        ) != 0
    }
}

pub fn set_window_excluded_from_peek(hwnd: HWND) -> bool {
    const DWMWA_EXCLUDED_FROM_PEEK: u32 = 12; // 0xC
    let exclude: BOOL = 1;
    let res = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_EXCLUDED_FROM_PEEK,
            &exclude as *const _ as *const std::ffi::c_void,
            std::mem::size_of::<BOOL>() as u32,
        )
    };
    res == 0
}

pub fn update_dock_window_region(hwnd: HWND, headroom: i32, open: bool, dock_at_top: bool) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        if open || headroom <= 0 {
            // Clear region without synchronous redraw (bRedraw = 0) so DWM preserves alpha=0 pixels
            SetWindowRgn(hwnd, 0, 0);
        } else {
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect) != 0 {
                let width = rect.right - rect.left;
                let height = rect.bottom - rect.top;
                if width > 0 && height > 0 {
                    // The frontend headroom also covers expanded/magnified
                    // surfaces and can be larger than the actual bar top at
                    // smaller dock sizes. Never let it hide the bar itself:
                    // keep at least half of the window in the region.
                    let minimum_visible = (height / 2).max(10);
                    let clamped_headroom =
                        headroom.min(height.saturating_sub(minimum_visible)).max(0);
                    let (y_top, y_bottom) = if !dock_at_top {
                        // Dock at bottom: dock pill occupies [headroom..height]
                        (clamped_headroom, height)
                    } else {
                        // Dock at top: dock pill occupies [0..height - headroom]
                        (0, (height - clamped_headroom).max(10))
                    };
                    let hrgn = CreateRectRgn(0, y_top, width, y_bottom);
                    if hrgn != 0 {
                        // After a successful call to SetWindowRgn, the system owns the region handle
                        SetWindowRgn(hwnd, hrgn, 0);
                    }
                }
            }
        }
    }
}

pub fn extract_hicon_to_png(hicon: HICON) -> Option<Vec<u8>> {
    if hicon == 0 {
        return None;
    }

    struct GdiGuard {
        color: HBITMAP,
        mask: HBITMAP,
        icon: HICON,
    }

    impl Drop for GdiGuard {
        fn drop(&mut self) {
            unsafe {
                if self.color != 0 {
                    DeleteObject(self.color);
                }
                if self.mask != 0 {
                    DeleteObject(self.mask);
                }
                if self.icon != 0 {
                    DestroyIcon(self.icon);
                }
            }
        }
    }

    struct DcGuard(HDC);
    impl Drop for DcGuard {
        fn drop(&mut self) {
            if self.0 != 0 {
                unsafe {
                    ReleaseDC(0, self.0);
                }
            }
        }
    }

    let mut icon_info = ICONINFO::default();
    if unsafe { GetIconInfo(hicon, &mut icon_info) } == 0 {
        unsafe {
            DestroyIcon(hicon);
        }
        return None;
    }

    let _guard = GdiGuard {
        color: icon_info.hbm_color,
        mask: icon_info.hbm_mask,
        icon: hicon,
    };

    let target_bmp = if icon_info.hbm_color != 0 {
        icon_info.hbm_color
    } else {
        icon_info.hbm_mask
    };

    if target_bmp == 0 {
        return None;
    }

    let mut bmp = BITMAP::default();
    if unsafe {
        GetObjectW(
            target_bmp,
            std::mem::size_of::<BITMAP>() as i32,
            &mut bmp as *mut _ as *mut std::ffi::c_void,
        )
    } == 0
    {
        return None;
    }

    let width = bmp.bm_width;
    let height = if icon_info.hbm_color != 0 {
        bmp.bm_height
    } else {
        bmp.bm_height / 2
    };

    if width <= 0 || height <= 0 || width > 1024 || height > 1024 {
        return None;
    }

    let hdc_raw = unsafe { GetDC(0) };
    if hdc_raw == 0 {
        return None;
    }
    let hdc_guard = DcGuard(hdc_raw);
    let hdc = hdc_guard.0;

    let mut bi = BITMAPINFO {
        bmi_header: BITMAPINFOHEADER {
            bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            bi_width: width,
            bi_height: -height, // negative for top-down
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: BI_RGB,
            bi_size_image: 0,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        },
        bmi_colors: [0; 1],
    };

    let num_pixels = (width * height) as usize;
    let mut bgra_buf: Vec<u8> = vec![0u8; num_pixels * 4];
    let mut is_top_down = true;

    let lines = unsafe {
        GetDIBits(
            hdc,
            target_bmp,
            0,
            height as u32,
            bgra_buf.as_mut_ptr() as *mut std::ffi::c_void,
            &mut bi as *mut BITMAPINFO,
            DIB_RGB_COLORS,
        )
    };

    if lines == 0 {
        // Fallback to positive height (bottom-up)
        bi.bmi_header.bi_height = height;
        let lines_up = unsafe {
            GetDIBits(
                hdc,
                target_bmp,
                0,
                height as u32,
                bgra_buf.as_mut_ptr() as *mut std::ffi::c_void,
                &mut bi as *mut BITMAPINFO,
                DIB_RGB_COLORS,
            )
        };
        if lines_up == 0 {
            return None;
        }
        is_top_down = false;
    }

    if !is_top_down {
        let row_bytes = (width * 4) as usize;
        let mut flipped = vec![0u8; bgra_buf.len()];
        for y in 0..height as usize {
            let src_start = y * row_bytes;
            let dst_start = (height as usize - 1 - y) * row_bytes;
            flipped[dst_start..dst_start + row_bytes]
                .copy_from_slice(&bgra_buf[src_start..src_start + row_bytes]);
        }
        bgra_buf = flipped;
    }

    // Check if alpha channel has any nonzero bytes
    let mut has_alpha = false;
    for chunk in bgra_buf.chunks_exact(4) {
        if chunk[3] != 0 {
            has_alpha = true;
            break;
        }
    }

    if !has_alpha && icon_info.hbm_mask != 0 {
        let mask_row_bytes = ((width + 31) / 32 * 4) as usize;
        let mut mask_bits = vec![0u8; mask_row_bytes * height as usize];
        let mut mask_bi = BITMAPINFO_MONO {
            bmi_header: BITMAPINFOHEADER {
                bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                bi_width: width,
                bi_height: height, // bottom-up is standard and supported by Windows GDI for 1-bpp DIBs
                bi_planes: 1,
                bi_bit_count: 1,
                bi_compression: BI_RGB,
                bi_size_image: 0,
                bi_x_pels_per_meter: 0,
                bi_y_pels_per_meter: 0,
                bi_clr_used: 0,
                bi_clr_important: 0,
            },
            bmi_colors: [0x00000000, 0x00FFFFFF],
        };

        let mask_start_line = if icon_info.hbm_color == 0 {
            height as u32
        } else {
            0
        };

        let mut mask_is_top_down = false;
        let mut m_lines = unsafe {
            GetDIBits(
                hdc,
                icon_info.hbm_mask,
                mask_start_line,
                height as u32,
                mask_bits.as_mut_ptr() as *mut std::ffi::c_void,
                &mut mask_bi as *mut _ as *mut BITMAPINFO,
                DIB_RGB_COLORS,
            )
        };

        if m_lines == 0 {
            // Try top-down as fallback
            mask_bi.bmi_header.bi_height = -height;
            m_lines = unsafe {
                GetDIBits(
                    hdc,
                    icon_info.hbm_mask,
                    mask_start_line,
                    height as u32,
                    mask_bits.as_mut_ptr() as *mut std::ffi::c_void,
                    &mut mask_bi as *mut _ as *mut BITMAPINFO,
                    DIB_RGB_COLORS,
                )
            };
            if m_lines != 0 {
                mask_is_top_down = true;
            }
        }

        if m_lines != 0 {
            for y in 0..height as usize {
                let mask_y = if mask_is_top_down {
                    y
                } else {
                    height as usize - 1 - y
                };
                for x in 0..width as usize {
                    let byte_idx = mask_y * mask_row_bytes + (x / 8);
                    let bit_val = (mask_bits[byte_idx] >> (7 - (x % 8))) & 1;
                    let px_idx = (y * width as usize + x) * 4;
                    // 0 in AND-mask is opaque (255), 1 is transparent (0)
                    bgra_buf[px_idx + 3] = if bit_val == 0 { 255 } else { 0 };
                }
            }
        } else {
            for chunk in bgra_buf.chunks_exact_mut(4) {
                chunk[3] = 255;
            }
        }
    } else if !has_alpha {
        for chunk in bgra_buf.chunks_exact_mut(4) {
            chunk[3] = 255;
        }
    }

    // Convert BGRA to RGBA
    let mut rgba_buf = vec![0u8; num_pixels * 4];
    for (src, dst) in bgra_buf.chunks_exact(4).zip(rgba_buf.chunks_exact_mut(4)) {
        dst[0] = src[2]; // R
        dst[1] = src[1]; // G
        dst[2] = src[0]; // B
        dst[3] = src[3]; // A
    }

    let mut png_bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png_bytes, width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&rgba_buf).ok()?;
        let _ = writer.finish();
    }

    Some(png_bytes)
}

pub fn extract_hicon_to_base64_png(hicon: HICON) -> Option<String> {
    let png_bytes = extract_hicon_to_png(hicon)?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&png_bytes);
    Some(format!("data:image/png;base64,{}", b64))
}

pub fn get_window_process_path(hwnd: HWND) -> Option<String> {
    let pid = get_window_pid(hwnd);
    if pid == 0 {
        return None;
    }
    let hprocess = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if hprocess == 0 {
        return None;
    }
    let mut buf = [0u16; 1024];
    let mut size = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(hprocess, 0, buf.as_mut_ptr(), &mut size) };
    unsafe {
        CloseHandle(hprocess);
    }
    if ok != 0 && size > 0 {
        Some(String::from_utf16_lossy(&buf[..size as usize]))
    } else {
        None
    }
}

pub fn get_window_pid(hwnd: HWND) -> u32 {
    let mut pid: u32 = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
    }
    pid
}

/// The process AppUserModelID, when Windows has one. Unpackaged processes can
/// return `APPMODEL_ERROR_NO_APPLICATION`; the caller then falls back to the
/// executable path. No value is synthesized for a process without an identity.
pub fn process_application_id(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process == 0 {
        return None;
    }

    let mut length: u32 = 0;
    let first = unsafe { GetApplicationUserModelId(process, &mut length, std::ptr::null_mut()) };
    const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
    if first != ERROR_INSUFFICIENT_BUFFER || length == 0 || length > 4096 {
        unsafe {
            CloseHandle(process);
        }
        return None;
    }

    let mut buffer = vec![0u16; length as usize];
    let result = unsafe { GetApplicationUserModelId(process, &mut length, buffer.as_mut_ptr()) };
    unsafe {
        CloseHandle(process);
    }
    if result != 0 {
        return None;
    }
    let end = buffer
        .iter()
        .position(|value| *value == 0)
        .unwrap_or(buffer.len());
    let value = String::from_utf16_lossy(&buffer[..end]);
    if value.trim().is_empty() {
        None
    } else {
        Some(value)
    }
}

pub(crate) struct ComInitGuard {
    need_uninit: bool,
}

impl Drop for ComInitGuard {
    fn drop(&mut self) {
        if self.need_uninit {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

pub(crate) fn ensure_com() -> ComInitGuard {
    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const COINIT_DISABLE_OLE1DDE: u32 = 0x4;
    let hr = unsafe {
        CoInitializeEx(
            std::ptr::null_mut(),
            COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE,
        )
    };
    ComInitGuard {
        need_uninit: hr == 0,
    }
}

pub fn get_file_hicon(path: &str) -> HICON {
    // The shell APIs are strict about separators; dropped paths can arrive with
    // forward slashes from the webview while Explorer itself uses backslashes.
    let normalized = path.replace('/', "\\");
    let wide = to_wide(&normalized);
    let _com = ensure_com();
    let mut shfi = SHFILEINFOW {
        h_icon: 0,
        i_icon: 0,
        dw_attributes: 0,
        sz_display_name: [0; 260],
        sz_type_name: [0; 80],
    };
    let res = unsafe {
        SHGetFileInfoW(
            wide.as_ptr(),
            0,
            &mut shfi,
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        )
    };
    if res != 0 && shfi.h_icon != 0 {
        return shfi.h_icon;
    }

    // Existing folders/files can still miss the per-item shell lookup on a
    // worker thread. The attribute-based lookup paints the correct generic
    // folder/document icon instead of leaving the tile blank.
    let attributes = if std::path::Path::new(&normalized).is_dir() {
        FILE_ATTRIBUTE_DIRECTORY
    } else {
        FILE_ATTRIBUTE_NORMAL
    };
    let mut fallback = SHFILEINFOW {
        h_icon: 0,
        i_icon: 0,
        dw_attributes: 0,
        sz_display_name: [0; 260],
        sz_type_name: [0; 80],
    };
    let res = unsafe {
        SHGetFileInfoW(
            wide.as_ptr(),
            attributes,
            &mut fallback,
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON | SHGFI_USEFILEATTRIBUTES,
        )
    };
    if res != 0 && fallback.h_icon != 0 {
        fallback.h_icon
    } else {
        // Fallback to ExtractIconExW
        let mut large_icon: HICON = 0;
        let extracted =
            unsafe { ExtractIconExW(wide.as_ptr(), 0, &mut large_icon, std::ptr::null_mut(), 1) };
        if extracted > 0 && large_icon != 0 {
            large_icon
        } else {
            0
        }
    }
}

pub fn get_file_icon_data_url(path: &str) -> Option<String> {
    let hicon = get_file_hicon(path);
    if hicon != 0 {
        extract_hicon_to_base64_png(hicon)
    } else {
        None
    }
}

/// 1.2.30 `file_thumbnail`: the same shell icon as raw PNG bytes, which is
/// what the Search tile receives over the binary IPC reply.
pub fn get_file_icon_png(path: &str) -> Option<Vec<u8>> {
    let hicon = get_file_hicon(path);
    if hicon != 0 {
        extract_hicon_to_png(hicon)
    } else {
        None
    }
}

// --- 1.2.30: folder and picture pickers --------------------------------

const CLSID_FILE_OPEN_DIALOG: GUID = GUID {
    data1: 0xDC1C_5A9C,
    data2: 0xE88A,
    data3: 0x4DDE,
    data4: [0xA5, 0xA1, 0x60, 0xF8, 0x2A, 0x20, 0xAE, 0xF7],
};

const IID_IFILE_OPEN_DIALOG: GUID = GUID {
    data1: 0xD57C_7288,
    data2: 0xD4AD,
    data3: 0x4768,
    data4: [0xBE, 0x02, 0x9D, 0x96, 0x95, 0x32, 0xD9, 0x60],
};

const SIGDN_FILESYSPATH: u32 = 0x8005_8000;
const FOS_PICKFOLDERS: u32 = 0x20;
const FOS_FORCEFILESYSTEM: u32 = 0x40;
const FOS_PATHMUSTEXIST: u32 = 0x800;
const FOS_FILEMUSTEXIST: u32 = 0x1000;

#[repr(C)]
struct COMDLG_FILTERSPEC {
    name: *const u16,
    spec: *const u16,
}

type FnDialogShow = unsafe extern "system" fn(*mut std::ffi::c_void, HWND) -> i32;
type FnDialogSetOptions = unsafe extern "system" fn(*mut std::ffi::c_void, u32) -> i32;
type FnDialogSetTitle = unsafe extern "system" fn(*mut std::ffi::c_void, *const u16) -> i32;
type FnDialogSetFileTypes =
    unsafe extern "system" fn(*mut std::ffi::c_void, u32, *const COMDLG_FILTERSPEC) -> i32;
type FnDialogGetResult =
    unsafe extern "system" fn(*mut std::ffi::c_void, *mut *mut std::ffi::c_void) -> i32;
type FnShellItemGetDisplayName =
    unsafe extern "system" fn(*mut std::ffi::c_void, u32, *mut *mut u16) -> i32;

fn shell_item_display_path(item: *mut std::ffi::c_void) -> Option<String> {
    let vtbl = unsafe { *(item as *const *const usize) };
    let get_display_name: FnShellItemGetDisplayName = unsafe { std::mem::transmute(*vtbl.add(5)) };
    let mut ptr: *mut u16 = std::ptr::null_mut();
    let hr = unsafe { get_display_name(item, SIGDN_FILESYSPATH, &mut ptr) };
    if hr < 0 || ptr.is_null() {
        return None;
    }
    let mut len = 0usize;
    unsafe {
        while *ptr.add(len) != 0 {
            len += 1;
        }
    }
    let value = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(ptr, len) });
    unsafe { CoTaskMemFree(ptr as *mut std::ffi::c_void) };
    Some(value)
}

/// 1.2.30 `pick_folder`: the shell's folder picker, used by the file-index
/// exclusions in Settings.
pub fn pick_folder(hwnd: HWND) -> Option<String> {
    let _com = ensure_com();
    let mut dialog: *mut std::ffi::c_void = std::ptr::null_mut();
    let hr = unsafe {
        CoCreateInstance(
            &CLSID_FILE_OPEN_DIALOG,
            std::ptr::null_mut(),
            1, // CLSCTX_INPROC_SERVER
            &IID_IFILE_OPEN_DIALOG,
            &mut dialog,
        )
    };
    if hr < 0 || dialog.is_null() {
        return None;
    }

    let vtbl = unsafe { *(dialog as *const *const usize) };
    let release: FnRelease = unsafe { std::mem::transmute(*vtbl.add(2)) };
    let show: FnDialogShow = unsafe { std::mem::transmute(*vtbl.add(3)) };
    let set_options: FnDialogSetOptions = unsafe { std::mem::transmute(*vtbl.add(9)) };
    let set_title: FnDialogSetTitle = unsafe { std::mem::transmute(*vtbl.add(17)) };
    let get_result: FnDialogGetResult = unsafe { std::mem::transmute(*vtbl.add(20)) };

    unsafe {
        set_options(
            dialog,
            FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST,
        );
    }
    let title = to_wide("Choose a folder");
    unsafe {
        set_title(dialog, title.as_ptr());
    }

    let hr = unsafe { show(dialog, hwnd) };
    if hr < 0 {
        unsafe { release(dialog) };
        return None;
    }

    let mut item: *mut std::ffi::c_void = std::ptr::null_mut();
    let hr = unsafe { get_result(dialog, &mut item) };
    unsafe { release(dialog) };
    if hr < 0 || item.is_null() {
        return None;
    }

    let path = shell_item_display_path(item);
    unsafe { release(item) };
    path
}

/// 1.2.30 `pick_image_file`: the picture picker; the raw bytes are the binary
/// IPC reply the wallpaper flow expects.
pub fn pick_image_file(hwnd: HWND) -> Option<Vec<u8>> {
    let _com = ensure_com();
    let mut dialog: *mut std::ffi::c_void = std::ptr::null_mut();
    let hr = unsafe {
        CoCreateInstance(
            &CLSID_FILE_OPEN_DIALOG,
            std::ptr::null_mut(),
            1, // CLSCTX_INPROC_SERVER
            &IID_IFILE_OPEN_DIALOG,
            &mut dialog,
        )
    };
    if hr < 0 || dialog.is_null() {
        return None;
    }

    let vtbl = unsafe { *(dialog as *const *const usize) };
    let release: FnRelease = unsafe { std::mem::transmute(*vtbl.add(2)) };
    let show: FnDialogShow = unsafe { std::mem::transmute(*vtbl.add(3)) };
    let set_file_types: FnDialogSetFileTypes = unsafe { std::mem::transmute(*vtbl.add(4)) };
    let set_options: FnDialogSetOptions = unsafe { std::mem::transmute(*vtbl.add(9)) };
    let set_title: FnDialogSetTitle = unsafe { std::mem::transmute(*vtbl.add(17)) };
    let get_result: FnDialogGetResult = unsafe { std::mem::transmute(*vtbl.add(20)) };

    let filter_name = to_wide("Images");
    let filter_spec = to_wide("*.png;*.jpg;*.jpeg;*.webp;*.bmp;*.gif;*.ico");
    let filter = COMDLG_FILTERSPEC {
        name: filter_name.as_ptr(),
        spec: filter_spec.as_ptr(),
    };
    unsafe {
        set_file_types(dialog, 1, &filter);
        set_options(
            dialog,
            FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | FOS_PATHMUSTEXIST,
        );
    }
    let title = to_wide("Choose a picture");
    unsafe {
        set_title(dialog, title.as_ptr());
    }

    let hr = unsafe { show(dialog, hwnd) };
    if hr < 0 {
        unsafe { release(dialog) };
        return None;
    }

    let mut item: *mut std::ffi::c_void = std::ptr::null_mut();
    let hr = unsafe { get_result(dialog, &mut item) };
    unsafe { release(dialog) };
    if hr < 0 || item.is_null() {
        return None;
    }

    let path = shell_item_display_path(item);
    unsafe { release(item) };
    std::fs::read(path?).ok()
}

type FnQueryInterface = unsafe extern "system" fn(
    *mut std::ffi::c_void,
    *const GUID,
    *mut *mut std::ffi::c_void,
) -> i32;
type FnRelease = unsafe extern "system" fn(*mut std::ffi::c_void) -> u32;
type FnPersistLoad = unsafe extern "system" fn(*mut std::ffi::c_void, *const u16, u32) -> i32;
type FnPersistSave = unsafe extern "system" fn(*mut std::ffi::c_void, *const u16, i32) -> i32;
type FnShellLinkSetPath = unsafe extern "system" fn(*mut std::ffi::c_void, *const u16) -> i32;
type FnShellLinkSetWorkingDirectory =
    unsafe extern "system" fn(*mut std::ffi::c_void, *const u16) -> i32;
type FnShellLinkSetDescription =
    unsafe extern "system" fn(*mut std::ffi::c_void, *const u16) -> i32;
type FnShellLinkSetIconLocation =
    unsafe extern "system" fn(*mut std::ffi::c_void, *const u16, i32) -> i32;
type FnShellLinkGetPath = unsafe extern "system" fn(
    *mut std::ffi::c_void,
    *mut u16,
    i32,
    *mut std::ffi::c_void,
    u32,
) -> i32;
type FnShellLinkGetArguments =
    unsafe extern "system" fn(*mut std::ffi::c_void, *mut u16, i32) -> i32;
type FnShellLinkGetIconLocation =
    unsafe extern "system" fn(*mut std::ffi::c_void, *mut u16, i32, *mut i32) -> i32;

#[link(name = "kernel32")]
extern "system" {
    fn ExpandEnvironmentStringsW(lpSrc: *const u16, lpDst: *mut u16, nSize: u32) -> u32;
}

fn expand_environment_strings(value: &str) -> String {
    let wide = to_wide(value);
    let mut out = [0u16; 1024];
    let len =
        unsafe { ExpandEnvironmentStringsW(wide.as_ptr(), out.as_mut_ptr(), out.len() as u32) };
    if len == 0 || len as usize > out.len() {
        return value.to_string();
    }
    String::from_utf16_lossy(&out[..len.saturating_sub(1) as usize])
}

/// Resolve a Windows `.lnk` to the executable it launches and its arguments.
///
/// Pinned apps are shortcuts, but running processes report the target `.exe`.
/// Without this resolution the dock cannot tell that both describe one app and
/// renders a second icon for every open window.
pub fn resolve_shortcut(path: &str) -> Option<(String, Option<String>)> {
    let _com = ensure_com();
    let mut link: *mut std::ffi::c_void = std::ptr::null_mut();

    let hr = unsafe {
        CoCreateInstance(
            &CLSID_SHELL_LINK,
            std::ptr::null_mut(),
            1, // CLSCTX_INPROC_SERVER
            &IID_ISHELL_LINK_W,
            &mut link,
        )
    };
    if hr < 0 || link.is_null() {
        return None;
    }

    let mut persist: *mut std::ffi::c_void = std::ptr::null_mut();
    let link_vtbl = unsafe { *(link as *const *const usize) };
    let query_interface: FnQueryInterface = unsafe { std::mem::transmute(*link_vtbl) };
    let release_link: FnRelease = unsafe { std::mem::transmute(*link_vtbl.add(2)) };
    let hr = unsafe { query_interface(link, &IID_IPERSIST_FILE, &mut persist) };
    if hr < 0 || persist.is_null() {
        unsafe { release_link(link) };
        return None;
    }

    let persist_vtbl = unsafe { *(persist as *const *const usize) };
    let load: FnPersistLoad = unsafe { std::mem::transmute(*persist_vtbl.add(5)) };
    let release_persist: FnRelease = unsafe { std::mem::transmute(*persist_vtbl.add(2)) };
    let wide_path = to_wide(path);
    let load_hr = unsafe { load(persist, wide_path.as_ptr(), 0) }; // STGM_READ

    let mut target = String::new();
    let mut arguments = None;
    if load_hr >= 0 {
        let get_path: FnShellLinkGetPath = unsafe { std::mem::transmute(*link_vtbl.add(3)) };
        let get_arguments: FnShellLinkGetArguments =
            unsafe { std::mem::transmute(*link_vtbl.add(10)) };

        let mut target_buf = [0u16; 1024];
        let path_hr = unsafe {
            get_path(
                link,
                target_buf.as_mut_ptr(),
                target_buf.len() as i32,
                std::ptr::null_mut(),
                0,
            )
        };
        if path_hr >= 0 {
            let len = target_buf.iter().position(|&c| c == 0).unwrap_or(0);
            target = String::from_utf16_lossy(&target_buf[..len])
                .trim()
                .to_string();
        }

        // Special shell shortcuts (notably the taskbar's File Explorer entry)
        // have no target path; their icon location still names the executable.
        if target.is_empty() {
            let get_icon_location: FnShellLinkGetIconLocation =
                unsafe { std::mem::transmute(*link_vtbl.add(16)) };
            let mut icon_buf = [0u16; 1024];
            let mut icon_index = 0i32;
            let icon_hr = unsafe {
                get_icon_location(
                    link,
                    icon_buf.as_mut_ptr(),
                    icon_buf.len() as i32,
                    &mut icon_index,
                )
            };
            if icon_hr >= 0 {
                let len = icon_buf.iter().position(|&c| c == 0).unwrap_or(0);
                let icon = String::from_utf16_lossy(&icon_buf[..len]);
                let candidate = icon.split(',').next().unwrap_or("").trim();
                let expanded = expand_environment_strings(candidate);
                if expanded.to_ascii_lowercase().ends_with(".exe") {
                    target = expanded;
                }
            }
        }

        let mut args_buf = [0u16; 1024];
        let args_hr = unsafe { get_arguments(link, args_buf.as_mut_ptr(), args_buf.len() as i32) };
        if args_hr >= 0 {
            let len = args_buf.iter().position(|&c| c == 0).unwrap_or(0);
            let text = String::from_utf16_lossy(&args_buf[..len])
                .trim()
                .to_string();
            if !text.is_empty() {
                arguments = Some(text);
            }
        }
    }

    unsafe {
        release_persist(persist);
        release_link(link);
    }

    if target.is_empty() {
        None
    } else {
        Some((target, arguments))
    }
}

pub fn get_window_hicon(hwnd: HWND, process_path: Option<&str>) -> HICON {
    // 1. SendMessageTimeoutW WM_GETICON ICON_BIG
    let mut icon_res: usize = 0;
    let res = unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_GETICON,
            ICON_BIG,
            0,
            SMTO_ABORTIFHUNG,
            100,
            &mut icon_res as *mut usize,
        )
    };
    if res != 0 && icon_res != 0 {
        let copy = unsafe { CopyIcon(icon_res as HICON) };
        if copy != 0 {
            return copy;
        }
    }

    // 2. SendMessageTimeoutW WM_GETICON ICON_SMALL2
    icon_res = 0;
    let res = unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_GETICON,
            ICON_SMALL2,
            0,
            SMTO_ABORTIFHUNG,
            100,
            &mut icon_res as *mut usize,
        )
    };
    if res != 0 && icon_res != 0 {
        let copy = unsafe { CopyIcon(icon_res as HICON) };
        if copy != 0 {
            return copy;
        }
    }

    // 3. SendMessageTimeoutW WM_GETICON ICON_SMALL
    icon_res = 0;
    let res = unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_GETICON,
            ICON_SMALL,
            0,
            SMTO_ABORTIFHUNG,
            100,
            &mut icon_res as *mut usize,
        )
    };
    if res != 0 && icon_res != 0 {
        let copy = unsafe { CopyIcon(icon_res as HICON) };
        if copy != 0 {
            return copy;
        }
    }

    // 4. GetClassLongPtrW GCLP_HICON
    let class_icon = unsafe { GetClassLongPtrW(hwnd, GCLP_HICON) };
    if class_icon != 0 {
        let copy = unsafe { CopyIcon(class_icon as HICON) };
        if copy != 0 {
            return copy;
        }
    }

    // 5. GetClassLongPtrW GCLP_HICONSM
    let class_icon_sm = unsafe { GetClassLongPtrW(hwnd, GCLP_HICONSM) };
    if class_icon_sm != 0 {
        let copy = unsafe { CopyIcon(class_icon_sm as HICON) };
        if copy != 0 {
            return copy;
        }
    }

    // 6. Via executable path with SHGetFileInfoW
    if let Some(path) = process_path {
        let hicon = get_file_hicon(path);
        if hicon != 0 {
            return hicon;
        }
    }

    0
}

pub fn get_window_icon_data_url(hwnd: HWND, process_path: Option<&str>) -> Option<String> {
    let hicon = get_window_hicon(hwnd, process_path);
    if hicon != 0 {
        extract_hicon_to_base64_png(hicon)
    } else {
        None
    }
}

#[derive(serde::Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WindowItem {
    pub hwnd: i64,
    pub pid: u32,
    pub title: String,
    pub app_name: String,
    pub process_path: Option<String>,
    pub is_foreground: bool,
    pub is_minimized: bool,
    pub icon_data_url: Option<String>,
}

unsafe extern "system" fn enum_windows_callback(hwnd: HWND, lparam: isize) -> BOOL {
    let list = &mut *(lparam as *mut Vec<WindowItem>);

    if IsWindowVisible(hwnd) == 0 {
        return 1;
    }

    let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE);
    if (ex_style & WS_EX_TOOLWINDOW) != 0 {
        return 1;
    }

    let mut buf = [0u16; 512];
    let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    if len <= 0 {
        return 1;
    }

    let title = String::from_utf16_lossy(&buf[..len as usize])
        .trim()
        .to_string();
    if title.is_empty()
        || title == "Program Manager"
        || title == "lumabar"
        || title == "lumabar popover"
        || title == "lumabar menu"
    {
        return 1;
    }

    let fg = GetForegroundWindow();
    let is_foreground = hwnd == fg;
    let is_minimized = IsIconic(hwnd) != 0;

    let process_path = get_window_process_path(hwnd);
    if let Some(ref path) = process_path {
        let file = path
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        // Shell surfaces (input panel, Start, search, lock screen) are visible
        // top-level windows but not applications; listing them fills the dock
        // with icons that cannot be launched or switched to.
        if matches!(
            file.as_str(),
            "textinputhost.exe"
                | "shellexperiencehost.exe"
                | "startmenuexperiencehost.exe"
                | "searchhost.exe"
                | "lockapp.exe"
                | "widgets.exe"
                | "useroobebroker.exe"
        ) {
            return 1;
        }
    }
    let icon_data_url = get_window_icon_data_url(hwnd, process_path.as_deref());

    list.push(WindowItem {
        hwnd: hwnd as i64,
        pid: get_window_pid(hwnd),
        app_name: title.clone(),
        title,
        process_path,
        is_foreground,
        is_minimized,
        icon_data_url,
    });

    1
}

pub fn list_open_windows() -> Vec<WindowItem> {
    let mut list = Vec::new();
    unsafe {
        EnumWindows(
            enum_windows_callback,
            &mut list as *mut Vec<WindowItem> as isize,
        );
    }
    list
}

pub fn pinned_taskbar_dir() -> Option<PathBuf> {
    std::env::var("APPDATA").ok().map(|appdata| {
        PathBuf::from(appdata)
            .join("Microsoft")
            .join("Internet Explorer")
            .join("Quick Launch")
            .join("User Pinned")
            .join("TaskBar")
    })
}

fn shortcut_stem(path: &std::path::Path) -> String {
    let raw = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("App")
        .trim();
    let cleaned: String = raw
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let cleaned = cleaned.trim_matches(|c| c == ' ' || c == '.').trim();
    if cleaned.is_empty() {
        "App".to_string()
    } else {
        cleaned.chars().take(96).collect()
    }
}

fn unique_shortcut_path(dir: &std::path::Path, stem: &str) -> PathBuf {
    let mut candidate = dir.join(format!("{stem}.lnk"));
    let mut suffix = 2;
    while candidate.exists() {
        candidate = dir.join(format!("{stem} ({suffix}).lnk"));
        suffix += 1;
    }
    candidate
}

/// Windows accepts either slash in shell paths, but string comparisons do
/// not. Normalize before matching a dropped path against a pinned shortcut.
fn path_key(path: &str) -> String {
    path.replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

/// Create a Windows `.lnk` for a dropped executable. Shell links are created
/// with the same `IShellLinkW`/`IPersistFile` pair used by `resolve_shortcut`,
/// so the pinned target resolves exactly like a taskbar shortcut created by
/// Explorer.
fn create_shortcut(target: &str, link_path: &std::path::Path) -> bool {
    let _com = ensure_com();
    let mut link: *mut std::ffi::c_void = std::ptr::null_mut();
    let hr = unsafe {
        CoCreateInstance(
            &CLSID_SHELL_LINK,
            std::ptr::null_mut(),
            1, // CLSCTX_INPROC_SERVER
            &IID_ISHELL_LINK_W,
            &mut link,
        )
    };
    if hr < 0 || link.is_null() {
        return false;
    }

    let link_vtbl = unsafe { *(link as *const *const usize) };
    let set_path: FnShellLinkSetPath = unsafe { std::mem::transmute(*link_vtbl.add(20)) };
    let set_working_directory: FnShellLinkSetWorkingDirectory =
        unsafe { std::mem::transmute(*link_vtbl.add(9)) };
    let set_description: FnShellLinkSetDescription =
        unsafe { std::mem::transmute(*link_vtbl.add(7)) };
    let set_icon: FnShellLinkSetIconLocation = unsafe { std::mem::transmute(*link_vtbl.add(17)) };
    let query_interface: FnQueryInterface = unsafe { std::mem::transmute(*link_vtbl) };
    let release_link: FnRelease = unsafe { std::mem::transmute(*link_vtbl.add(2)) };

    let target_wide = to_wide(target);
    let mut ok = unsafe { set_path(link, target_wide.as_ptr()) } >= 0;
    if let Some(parent) = std::path::Path::new(target).parent() {
        let parent_wide = to_wide(&parent.to_string_lossy());
        let _ = unsafe { set_working_directory(link, parent_wide.as_ptr()) };
    }
    let description = shortcut_stem(std::path::Path::new(target));
    let description_wide = to_wide(&description);
    let _ = unsafe { set_description(link, description_wide.as_ptr()) };
    let _ = unsafe { set_icon(link, target_wide.as_ptr(), 0) };

    let mut persist: *mut std::ffi::c_void = std::ptr::null_mut();
    let hr = unsafe { query_interface(link, &IID_IPERSIST_FILE, &mut persist) };
    if hr < 0 || persist.is_null() {
        unsafe { release_link(link) };
        return false;
    }
    let persist_vtbl = unsafe { *(persist as *const *const usize) };
    let save: FnPersistSave = unsafe { std::mem::transmute(*persist_vtbl.add(6)) };
    let release_persist: FnRelease = unsafe { std::mem::transmute(*persist_vtbl.add(2)) };
    let link_wide = to_wide(&link_path.to_string_lossy());
    // IPersistFile::Save(path, fRemember = TRUE)
    ok &= unsafe { save(persist, link_wide.as_ptr(), 1) } >= 0;

    unsafe {
        release_persist(persist);
        release_link(link);
    }
    ok
}

/// Pin a dropped `.exe`/`.lnk` into the current user's taskbar-pinned folder.
/// The dock reads that same folder through `get_pinned_taskbar_apps`, so the
/// new tile appears immediately without restarting Explorer.
pub fn pin_dropped_app(path: &str) -> Result<serde_json::Value, String> {
    let source = PathBuf::from(path);
    if !source.exists() {
        return Err("only apps can be pinned".to_string());
    }
    let extension = source
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if extension != "exe" && extension != "lnk" {
        return Err("only apps can be pinned".to_string());
    }

    let dir = pinned_taskbar_dir().ok_or_else(|| "no per-user app data folder".to_string())?;
    std::fs::create_dir_all(&dir)
        .map_err(|err| format!("could not create pinned folder: {err}"))?;

    let source_key = path_key(&source.to_string_lossy());
    let existing = get_pinned_taskbar_apps().into_iter().find(|item| {
        item.get("path")
            .and_then(|value| value.as_str())
            .map(|value| path_key(value) == source_key)
            .unwrap_or(false)
            || item
                .get("shortcut")
                .and_then(|value| value.as_str())
                .map(|value| path_key(value) == source_key)
                .unwrap_or(false)
    });
    if let Some(item) = existing {
        return Ok(item);
    }

    let stem = shortcut_stem(&source);
    let destination = unique_shortcut_path(&dir, &stem);
    if extension == "lnk" {
        std::fs::copy(&source, &destination)
            .map_err(|err| format!("could not copy shortcut: {err}"))?;
    } else if !create_shortcut(path, &destination) {
        return Err("could not create shortcut".to_string());
    }

    let shortcut_key = destination.to_string_lossy().to_string();
    if let Some(item) = get_pinned_taskbar_apps().into_iter().find(|item| {
        item.get("shortcut")
            .and_then(|value| value.as_str())
            .map(|value| path_key(value) == path_key(&shortcut_key))
            .unwrap_or(false)
    }) {
        return Ok(item);
    }

    let (launch_path, args) = if extension == "lnk" {
        resolve_shortcut(&shortcut_key).unwrap_or((path.to_string(), None))
    } else {
        (path.to_string(), None)
    };
    let icon = get_file_icon_data_url(&launch_path);
    Ok(serde_json::json!({
        "name": stem,
        "path": launch_path,
        "shortcut": shortcut_key,
        "appId": serde_json::Value::Null,
        "args": args,
        "icon": icon.clone(),
        "iconDataUrl": icon
    }))
}

/// Remove a pinned app shortcut. Returns 0 when a shortcut was deleted, 1
/// when it was not found; the frontend expects that integer contract.
pub fn unpin_taskbar_app(target_path: &str, args: Option<&str>, shortcut: Option<&str>) -> i32 {
    let Some(dir) = pinned_taskbar_dir() else {
        return 1;
    };

    if let Some(shortcut) = shortcut {
        let candidate = PathBuf::from(shortcut);
        let inside_pinned = candidate
            .parent()
            .map(|parent| path_key(&parent.to_string_lossy()) == path_key(&dir.to_string_lossy()))
            .unwrap_or(false);
        if inside_pinned
            && candidate
                .extension()
                .and_then(|value| value.to_str())
                .map(|value| value.eq_ignore_ascii_case("lnk"))
                .unwrap_or(false)
            && std::fs::remove_file(&candidate).is_ok()
        {
            return 0;
        }
    }

    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path
                .extension()
                .and_then(|value| value.to_str())
                .map(|value| value.eq_ignore_ascii_case("lnk"))
                .unwrap_or(false)
            {
                continue;
            }
            let path_string = path.to_string_lossy().to_string();
            let Some((resolved_path, resolved_args)) = resolve_shortcut(&path_string) else {
                continue;
            };
            if path_key(&resolved_path) == path_key(target_path)
                && (args.is_none() || resolved_args.as_deref() == args)
            {
                if std::fs::remove_file(&path).is_ok() {
                    return 0;
                }
            }
        }
    }
    1
}

/// Paths that no longer exist, for the dock's desktop-file tiles.
pub fn dock_files_gone(paths: &[String]) -> Vec<String> {
    paths
        .iter()
        .filter(|path| !std::path::Path::new(path).exists())
        .cloned()
        .collect()
}

/// The shell icon for one dropped file/folder, encoded for an `<img>` tile.
pub fn dock_item_image(path: &str) -> Option<String> {
    get_file_icon_data_url(path)
}

/// Up to four child icons for a dropped folder tile.
pub fn dock_folder_preview(path: &str, limit: usize) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(path) else {
        return Vec::new();
    };
    let mut previews = Vec::new();
    for entry in entries.flatten().take(limit.clamp(1, 8)) {
        if let Some(icon) = get_file_icon_data_url(&entry.path().to_string_lossy()) {
            previews.push(icon);
        }
    }
    previews
}

pub fn get_pinned_taskbar_apps() -> Vec<serde_json::Value> {
    let mut apps = Vec::new();

    // Check user pinned taskbar shortcuts
    if let Some(taskbar_path) = pinned_taskbar_dir() {
        if let Ok(entries) = std::fs::read_dir(&taskbar_path) {
            for entry in entries.flatten() {
                let path = entry.path();
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if ext == "lnk" || ext == "exe" {
                    let name = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("App")
                        .to_string();
                    let path_str = path.to_string_lossy().to_string();
                    let shortcut = path_str.to_ascii_lowercase().ends_with(".lnk");
                    let (launch_path, resolved_args) = if shortcut {
                        match resolve_shortcut(&path_str) {
                            Some((target, args)) => (target, args),
                            None => (path_str.clone(), None),
                        }
                    } else {
                        (path_str.clone(), None)
                    };
                    // Extract from the target, not the .lnk: the shell adds a
                    // shortcut arrow to a link's icon, which does not belong
                    // on a dock tile.
                    let icon_data_url = get_file_icon_data_url(&launch_path);
                    apps.push(serde_json::json!({
                        "name": name,
                        "path": launch_path,
                        "shortcut": if shortcut { serde_json::json!(path_str) } else { serde_json::Value::Null },
                        // A display name is not an AppUserModelID. Sending one
                        // makes the webview compare it against real windows and
                        // treat every window as a separate app.
                        "appId": serde_json::Value::Null,
                        "args": resolved_args,
                        "icon": icon_data_url.clone(),
                        "iconDataUrl": icon_data_url
                    }));
                }
            }
        }
    }

    // No invented shortcuts: an empty taskbar list is reported as empty.

    apps
}

static ACTIVE_THUMBNAILS: Mutex<Vec<HANDLE>> = Mutex::new(Vec::new());

pub fn clear_all_dwm_thumbnails() {
    let mut list = match ACTIVE_THUMBNAILS.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    for &h in list.iter() {
        if h != 0 {
            unsafe {
                let _ = DwmUnregisterThumbnail(h);
            }
        }
    }
    list.clear();
}

pub fn register_dwm_thumbnail(dest: HWND, src: HWND, dest_rect: RECT) -> Option<HANDLE> {
    if dest == 0 || src == 0 {
        return None;
    }
    let mut thumb_id: HANDLE = 0;
    let res = unsafe { DwmRegisterThumbnail(dest, src, &mut thumb_id) };
    if res == 0 && thumb_id != 0 {
        // DWM stretches the live preview to `rc_destination`. Querying the
        // source size lets the preview keep the window's aspect ratio inside the
        // dock tile instead of squashing it to the tile's shape.
        let mut source_size = SIZE::default();
        let mut destination = dest_rect;
        if unsafe { DwmQueryThumbnailSourceSize(thumb_id, &mut source_size) } == 0
            && source_size.cx > 0
            && source_size.cy > 0
        {
            let dest_w = (dest_rect.right - dest_rect.left).max(1);
            let dest_h = (dest_rect.bottom - dest_rect.top).max(1);
            let scale =
                (dest_w as f64 / source_size.cx as f64).min(dest_h as f64 / source_size.cy as f64);
            let fit_w = (source_size.cx as f64 * scale).round() as i32;
            let fit_h = (source_size.cy as f64 * scale).round() as i32;
            let left = dest_rect.left + (dest_w - fit_w) / 2;
            let top = dest_rect.top + (dest_h - fit_h) / 2;
            destination = RECT {
                left,
                top,
                right: left + fit_w,
                bottom: top + fit_h,
            };
        }
        let props = DWM_THUMBNAIL_PROPERTIES {
            dw_flags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
            rc_destination: destination,
            rc_source: RECT::default(),
            opacity: 255,
            f_visible: 1,
            f_source_client_area_only: 0,
        };
        let _ = unsafe { DwmUpdateThumbnailProperties(thumb_id, &props) };
        let _ = unsafe { DwmFlush() };
        if let Ok(mut list) = ACTIVE_THUMBNAILS.lock() {
            list.push(thumb_id);
        }
        Some(thumb_id)
    } else {
        None
    }
}

pub fn unregister_dwm_thumbnail(handle: HANDLE) {
    if handle != 0 {
        unsafe {
            let _ = DwmUnregisterThumbnail(handle);
        }
        if let Ok(mut list) = ACTIVE_THUMBNAILS.lock() {
            list.retain(|&h| h != handle);
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct WindowRectInfo {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub title: String,
}

pub fn get_window_rect_at(x: i32, y: i32) -> Option<WindowRectInfo> {
    let pt = POINT { x, y };
    let hwnd = unsafe { WindowFromPoint(pt) };
    if hwnd == 0 {
        return None;
    }
    let root_hwnd = unsafe { GetAncestor(hwnd, 2) }; // GA_ROOT = 2
    let target_hwnd = if root_hwnd != 0 { root_hwnd } else { hwnd };

    let mut rect = RECT::default();
    let ok = unsafe { GetWindowRect(target_hwnd, &mut rect) };
    if ok == 0 {
        return None;
    }

    let mut title_buf = [0u16; 512];
    let len = unsafe { GetWindowTextW(target_hwnd, title_buf.as_mut_ptr(), 512) };
    let title = if len > 0 {
        String::from_utf16_lossy(&title_buf[..len as usize])
    } else {
        String::new()
    };

    Some(WindowRectInfo {
        x: rect.left,
        y: rect.top,
        width: (rect.right - rect.left).max(0),
        height: (rect.bottom - rect.top).max(0),
        title,
    })
}

fn capture_bgra_rect(x: i32, y: i32, width: i32, height: i32) -> Option<Vec<u8>> {
    if width <= 0 || height <= 0 {
        return None;
    }
    unsafe {
        let hdc_screen = GetDC(0);
        if hdc_screen == 0 {
            return None;
        }
        let hdc_mem = CreateCompatibleDC(hdc_screen);
        if hdc_mem == 0 {
            ReleaseDC(0, hdc_screen);
            return None;
        }
        let hbm = CreateCompatibleBitmap(hdc_screen, width, height);
        if hbm == 0 {
            DeleteDC(hdc_mem);
            ReleaseDC(0, hdc_screen);
            return None;
        }
        let old_bm = SelectObject(hdc_mem, hbm);
        BitBlt(hdc_mem, 0, 0, width, height, hdc_screen, x, y, 0x00CC0020); // SRCCOPY
        SelectObject(hdc_mem, old_bm);

        let mut bmi = BITMAPINFO {
            bmi_header: BITMAPINFOHEADER {
                bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                bi_width: width,
                bi_height: -height, // top-down DIB
                bi_planes: 1,
                bi_bit_count: 32,
                bi_compression: BI_RGB,
                bi_size_image: 0,
                bi_x_pels_per_meter: 0,
                bi_y_pels_per_meter: 0,
                bi_clr_used: 0,
                bi_clr_important: 0,
            },
            bmi_colors: [0; 1],
        };

        let mut bgra_buf = vec![0u8; (width * height * 4) as usize];
        let lines = GetDIBits(
            hdc_mem,
            hbm,
            0,
            height as u32,
            bgra_buf.as_mut_ptr() as *mut std::ffi::c_void,
            &mut bmi,
            DIB_RGB_COLORS,
        );

        DeleteObject(hbm);
        DeleteDC(hdc_mem);
        ReleaseDC(0, hdc_screen);

        if lines == 0 {
            return None;
        }

        Some(bgra_buf)
    }
}

/// Clip a physical-pixel rect to the virtual screen; `None` when nothing is left.
fn clip_to_screen(x: i32, y: i32, width: i32, height: i32) -> Option<(i32, i32, i32, i32)> {
    let (vx, vy, vw, vh) = get_screen_bounds();
    let left = x.max(vx);
    let top = y.max(vy);
    let right = (x + width).min(vx + vw);
    let bottom = (y + height).min(vy + vh);
    (right > left && bottom > top).then_some((left, top, right - left, bottom - top))
}

/// Encode a BGRA buffer as an opaque RGBA PNG.
fn bgra_to_png(bgra: &[u8], width: i32, height: i32) -> Option<Vec<u8>> {
    let mut rgba = vec![0u8; bgra.len()];
    for i in (0..bgra.len()).step_by(4) {
        rgba[i] = bgra[i + 2]; // R
        rgba[i + 1] = bgra[i + 1]; // G
        rgba[i + 2] = bgra[i]; // B
        rgba[i + 3] = 255; // A
    }
    let mut png_bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut png_bytes, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().ok()?.write_image_data(&rgba).ok()?;
    Some(png_bytes)
}

pub fn capture_screen_area(x: i32, y: i32, width: i32, height: i32) -> Option<Vec<u8>> {
    bgra_to_png(&capture_bgra_rect(x, y, width, height)?, width, height)
}

/// Wire format read by the dock's `capture_glass_frame` caller:
/// `[elapsed_ms, source]` + `[x, y, width, height, image_w, image_h]` (all i32
/// little-endian) + BGRA pixels. `source` 1 = DXGI duplication, 2 = GDI.
fn pack_glass_frame(
    elapsed_ms: i32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    pixels: &[u8],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(32 + pixels.len());
    out.extend_from_slice(&elapsed_ms.to_le_bytes());
    out.extend_from_slice(&2i32.to_le_bytes());
    for value in [x, y, width, height, width, height] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.extend_from_slice(pixels);
    out
}

/// Capture the desktop behind the dock for the liquid-glass theme. The caller
/// passes physical pixels, so the region is captured 1:1 and returned as BGRA.
/// A failed or empty region returns the 8-byte "no frame" reply.
pub fn capture_glass_frame(x: i32, y: i32, width: i32, height: i32) -> Vec<u8> {
    let started = std::time::Instant::now();
    let Some((left, top, w, h)) = clip_to_screen(x, y, width, height) else {
        return vec![0u8; 8];
    };
    let Some(pixels) = capture_bgra_rect(left, top, w, h) else {
        return vec![0u8; 8];
    };
    let elapsed = started.elapsed().as_millis().min(i32::MAX as u128) as i32;
    pack_glass_frame(elapsed, left, top, w, h, &pixels)
}

/// Box-filter downscale of a BGRA buffer by an integer factor. Returns the
/// smaller buffer and its size; the source does not have to divide evenly.
fn downscale_bgra(src: &[u8], width: i32, height: i32, factor: i32) -> (Vec<u8>, i32, i32) {
    let (dw, dh) = ((width / factor).max(1), (height / factor).max(1));
    let mut out = vec![0u8; (dw * dh * 4) as usize];
    for dy in 0..dh {
        for dx in 0..dw {
            let mut acc = [0u32; 4];
            let mut count = 0u32;
            for oy in 0..factor {
                let sy = dy * factor + oy;
                if sy >= height {
                    continue;
                }
                for ox in 0..factor {
                    let sx = dx * factor + ox;
                    if sx >= width {
                        continue;
                    }
                    let i = ((sy * width + sx) * 4) as usize;
                    for c in 0..4 {
                        acc[c] += src[i + c] as u32;
                    }
                    count += 1;
                }
            }
            if count == 0 {
                continue;
            }
            let o = ((dy * dw + dx) * 4) as usize;
            for c in 0..4 {
                out[o + c] = (acc[c] / count) as u8;
            }
        }
    }
    (out, dw, dh)
}

/// Capture the desktop behind a popover and return it as a PNG data URL.
/// `scale` downsamples the shot; the popover blurs it anyway and this keeps
/// the base64 payload small.
pub fn capture_backdrop_data_url(x: i32, y: i32, width: i32, height: i32, scale: u32) -> String {
    use base64::Engine as _;

    let Some((left, top, w, h)) = clip_to_screen(x, y, width, height) else {
        return String::new();
    };
    let Some(bgra) = capture_bgra_rect(left, top, w, h) else {
        return String::new();
    };
    let (small, dw, dh) = downscale_bgra(&bgra, w, h, scale.clamp(1, 8) as i32);
    let Some(png) = bgra_to_png(&small, dw, dh) else {
        return String::new();
    };
    format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&png)
    )
}

pub fn capture_and_save_rect(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) -> Option<(String, i32, i32)> {
    let (left, top, w, h) = clip_to_screen(x, y, width, height)?;
    let bgra = capture_bgra_rect(left, top, w, h)?;
    let bytes = bgra_to_png(&bgra, w, h)?;
    // The native screenshot toast says the image is on the clipboard, so the
    // saved PNG and the clipboard DIB must come from the same frame. A
    // clipboard failure does not discard the saved file.
    let _ = copy_bgra_to_clipboard(&bgra, w, h);
    let app_data = std::env::var("APPDATA")
        .unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().to_string());
    let captures_dir = PathBuf::from(app_data).join("lumabar").join("captures");
    let _ = std::fs::create_dir_all(&captures_dir);
    let now_ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let filename = format!("capture_{}.png", now_ts);
    let path = captures_dir.join(filename);
    if std::fs::write(&path, &bytes).is_ok() {
        Some((path.to_string_lossy().to_string(), w, h))
    } else {
        None
    }
}

/// Publish a BGRA frame as `CF_DIB` so Ctrl+V in Paint, Teams, Word or the
/// Snipping Tool pastes the screenshot itself. The DIB is bottom-up because
/// most clipboard consumers still expect a positive `biHeight`.
pub fn copy_bgra_to_clipboard(bgra: &[u8], width: i32, height: i32) -> bool {
    if width <= 0 || height <= 0 || bgra.len() < (width * height * 4) as usize {
        return false;
    }
    let header_size = std::mem::size_of::<BITMAPINFOHEADER>();
    let pixels_size = (width as usize) * (height as usize) * 4;
    let total = header_size + pixels_size;
    unsafe {
        if OpenClipboard(0) == 0 {
            return false;
        }
        EmptyClipboard();
        let h_mem = GlobalAlloc(GMEM_MOVEABLE, total);
        if h_mem == 0 {
            CloseClipboard();
            return false;
        }
        let ptr = GlobalLock(h_mem) as *mut u8;
        if ptr.is_null() {
            GlobalFree(h_mem);
            CloseClipboard();
            return false;
        }
        let header = BITMAPINFOHEADER {
            bi_size: header_size as u32,
            bi_width: width,
            bi_height: height,
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: BI_RGB,
            bi_size_image: pixels_size as u32,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        };
        std::ptr::copy_nonoverlapping(
            &header as *const BITMAPINFOHEADER as *const u8,
            ptr,
            header_size,
        );
        let source = std::slice::from_raw_parts(bgra.as_ptr(), pixels_size);
        let out = std::slice::from_raw_parts_mut(ptr.add(header_size), pixels_size);
        for row in 0..height as usize {
            let source_row = (height as usize - 1 - row) * width as usize * 4;
            let target_row = row * width as usize * 4;
            out[target_row..target_row + width as usize * 4]
                .copy_from_slice(&source[source_row..source_row + width as usize * 4]);
        }
        for alpha in (3..pixels_size).step_by(4) {
            out[alpha] = 255;
        }
        GlobalUnlock(h_mem);
        if SetClipboardData(CF_DIB, h_mem) == 0 {
            GlobalFree(h_mem);
            CloseClipboard();
            return false;
        }
        CloseClipboard();
    }
    true
}

pub fn get_screen_bounds() -> (i32, i32, i32, i32) {
    let mut x = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
    let mut y = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
    let mut w = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) };
    let mut h = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) };
    if w <= 0 || h <= 0 {
        x = 0;
        y = 0;
        w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    }
    if w <= 0 {
        w = 1920;
    }
    if h <= 0 {
        h = 1080;
    }
    (x, y, w, h)
}

fn monitor_info_for_hwnd(hwnd: HWND) -> Option<MONITORINFO> {
    if hwnd == 0 {
        return None;
    }
    unsafe {
        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if hmon == 0 {
            return None;
        }
        let mut mi = MONITORINFO::default();
        if GetMonitorInfoW(hmon, &mut mi) != 0 {
            Some(mi)
        } else {
            None
        }
    }
}

/// Returns `(x, y, width, height)` in physical pixels for the monitor work area containing `hwnd`.
pub fn get_monitor_work_area_for_hwnd(hwnd: HWND) -> (i32, i32, i32, i32) {
    if let Some(mi) = monitor_info_for_hwnd(hwnd) {
        let r = mi.rc_work;
        let w = (r.right - r.left).max(1);
        let h = (r.bottom - r.top).max(1);
        return (r.left, r.top, w, h);
    }
    let w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1920);
    let h = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(1080);
    (0, 0, w, h)
}

/// Returns `(x, y, width, height)` in physical pixels for the full monitor bounds containing `hwnd`.
pub fn get_monitor_bounds_for_hwnd(hwnd: HWND) -> (i32, i32, i32, i32) {
    if let Some(mi) = monitor_info_for_hwnd(hwnd) {
        let r = mi.rc_monitor;
        let w = (r.right - r.left).max(1);
        let h = (r.bottom - r.top).max(1);
        return (r.left, r.top, w, h);
    }
    let w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1920);
    let h = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(1080);
    (0, 0, w, h)
}

static APP_CATALOG_CACHE: Mutex<Option<serde_json::Value>> = Mutex::new(None);

fn collect_start_menu_apps(
    dir: &std::path::Path,
    depth: u8,
    out: &mut Vec<serde_json::Value>,
    seen: &mut std::collections::HashSet<String>,
) {
    if depth > 3 || out.len() >= 80 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= 80 {
            break;
        }
        let path = entry.path();
        if path.is_dir() {
            collect_start_menu_apps(&path, depth + 1, out, seen);
            continue;
        }
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext != "lnk" {
            continue;
        }
        let name = match path.file_stem().and_then(|s| s.to_str()) {
            Some(s) if !s.trim().is_empty() => s.trim().to_string(),
            _ => continue,
        };
        let lower = name.to_ascii_lowercase();
        if lower.contains("uninstall")
            || lower.contains("desinstalar")
            || lower.contains("help")
            || lower.contains("readme")
        {
            continue;
        }
        if !seen.insert(lower) {
            continue;
        }
        let path_str = path.to_string_lossy().to_string();
        let (launch_path, resolved_args) = match resolve_shortcut(&path_str) {
            Some((target, args)) => (target, args),
            None => (path_str.clone(), None),
        };
        let icon_data_url = get_file_icon_data_url(&launch_path);
        out.push(serde_json::json!({
            "name": name,
            "path": launch_path,
            "shortcut": path_str,
            "args": resolved_args,
            "appId": serde_json::Value::Null,
            "iconDataUrl": icon_data_url
        }));
    }
}

/// Enumerate installed applications and known user folders for the Widget Center Apps & Files section.
pub fn get_app_catalog() -> serde_json::Value {
    if let Ok(guard) = APP_CATALOG_CACHE.lock() {
        if let Some(ref cached) = *guard {
            return cached.clone();
        }
    }

    let mut apps: Vec<serde_json::Value> = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for pin in get_pinned_taskbar_apps() {
        if let Some(name) = pin.get("name").and_then(|v| v.as_str()) {
            let key = name.to_ascii_lowercase();
            if seen.insert(key) {
                apps.push(serde_json::json!({
                    "name": name,
                    "path": pin.get("path").cloned().unwrap_or(serde_json::Value::Null),
                    "shortcut": pin.get("shortcut").cloned().unwrap_or(serde_json::Value::Null),
                    "args": pin.get("args").cloned().unwrap_or(serde_json::Value::Null),
                    "appId": pin.get("appId").cloned().unwrap_or_else(|| serde_json::json!(name)),
                    "iconDataUrl": pin.get("iconDataUrl").cloned().unwrap_or(serde_json::Value::Null)
                }));
            }
        }
    }

    if let Ok(appdata) = std::env::var("APPDATA") {
        let p = PathBuf::from(appdata)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs");
        collect_start_menu_apps(&p, 0, &mut apps, &mut seen);
    }
    if let Ok(progdata) = std::env::var("ProgramData") {
        let p = PathBuf::from(progdata)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs");
        collect_start_menu_apps(&p, 0, &mut apps, &mut seen);
    }

    // Start Menu shortcuts only cover classic desktop apps. Store/MSIX apps
    // (Calculator, Photos, Settings, …) are registered with the shell but do
    // not always have a .lnk; `Get-StartApps` is the same catalog Explorer
    // uses and returns their real AppUserModelID so they can be launched.
    collect_store_apps(&mut apps, &mut seen);

    for (name, path) in [
        ("File Explorer", "C:\\Windows\\explorer.exe"),
        ("Notepad", "C:\\Windows\\System32\\notepad.exe"),
        ("Command Prompt", "C:\\Windows\\System32\\cmd.exe"),
        (
            "Windows PowerShell",
            "C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe",
        ),
        ("Task Manager", "C:\\Windows\\System32\\Taskmgr.exe"),
    ] {
        if seen.insert(name.to_ascii_lowercase()) && std::path::Path::new(path).exists() {
            let icon_data_url = get_file_icon_data_url(path);
            apps.push(serde_json::json!({
                "name": name,
                "path": path,
                "args": serde_json::Value::Null,
                "appId": serde_json::Value::Null,
                "iconDataUrl": icon_data_url
            }));
        }
    }

    apps.sort_by(|a, b| {
        let an = a
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let bn = b
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        an.cmp(&bn)
    });

    let mut folders: Vec<serde_json::Value> = Vec::new();
    if let Ok(home) = std::env::var("USERPROFILE") {
        let candidates = [
            ("Desktop", PathBuf::from(&home).join("Desktop")),
            ("Downloads", PathBuf::from(&home).join("Downloads")),
            ("Documents", PathBuf::from(&home).join("Documents")),
            ("Pictures", PathBuf::from(&home).join("Pictures")),
            ("Music", PathBuf::from(&home).join("Music")),
            ("Videos", PathBuf::from(&home).join("Videos")),
            ("Home", PathBuf::from(&home)),
        ];
        for (name, p) in candidates {
            if p.exists() {
                let p_str = p.to_string_lossy().to_string();
                let icon_data_url = get_file_icon_data_url(&p_str);
                folders.push(serde_json::json!({
                    "name": name,
                    "path": p_str,
                    "iconDataUrl": icon_data_url
                }));
            }
        }
    }

    let catalog = serde_json::json!({
        "apps": apps,
        "folders": folders
    });

    if let Ok(mut guard) = APP_CATALOG_CACHE.lock() {
        *guard = Some(catalog.clone());
    }
    catalog
}

fn collect_store_apps(
    apps: &mut Vec<serde_json::Value>,
    seen: &mut std::collections::HashSet<String>,
) {
    use std::os::windows::process::CommandExt;

    let output = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            "Get-StartApps | Select-Object Name,AppID | ConvertTo-Json -Compress",
        ])
        .creation_flags(0x0800_0000)
        .output();
    let Ok(output) = output else {
        return;
    };
    if !output.status.success() {
        return;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let text = text.trim();
    if text.is_empty() {
        return;
    }
    let parsed: serde_json::Value = match serde_json::from_str(text) {
        Ok(value) => value,
        Err(_) => return,
    };
    let rows = parsed.as_array().cloned().unwrap_or_else(|| vec![parsed]);
    for row in rows {
        if apps.len() >= 160 {
            break;
        }
        let name = row
            .get("Name")
            .and_then(|value| value.as_str())
            .map(str::trim)
            .unwrap_or("");
        let app_id = row
            .get("AppID")
            .and_then(|value| value.as_str())
            .map(str::trim)
            .unwrap_or("");
        if name.is_empty() || app_id.is_empty() {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        if lower.contains("uninstall") || lower.contains("readme") {
            continue;
        }
        if !seen.insert(lower) {
            continue;
        }
        let path = format!("shell:AppsFolder\\{app_id}");
        apps.push(serde_json::json!({
            "name": name,
            "path": path,
            "shortcut": serde_json::Value::Null,
            "args": serde_json::Value::Null,
            "appId": app_id,
            "iconDataUrl": serde_json::Value::Null
        }));
    }
}

/// Installers run their bootstrap from a temporary `\installer\{GUID}\` folder.
/// When that temp executable is dropped on the dock, map it to the installed
/// shortcut with the same executable name so the dock pins the real app instead
/// of a path that disappears when the installer closes. Unmatched paths are
/// omitted rather than guessed.
pub fn installer_stub_programs(stubs: &[String]) -> serde_json::Value {
    if stubs.is_empty() {
        return serde_json::json!({});
    }
    let mut installed: HashMap<String, String> = HashMap::new();
    let mut menus = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        menus.push(
            PathBuf::from(appdata)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }
    if let Ok(progdata) = std::env::var("ProgramData") {
        menus.push(
            PathBuf::from(progdata)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }
    for menu in menus {
        collect_shortcut_targets(&menu, 0, &mut installed);
    }
    let mut mapped = serde_json::Map::new();
    for stub in stubs {
        let stem = std::path::Path::new(stub)
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if stem.is_empty() {
            continue;
        }
        if let Some(target) = installed.get(&stem) {
            mapped.insert(stub.clone(), serde_json::json!(target));
        }
    }
    serde_json::Value::Object(mapped)
}

fn collect_shortcut_targets(dir: &std::path::Path, depth: u8, out: &mut HashMap<String, String>) {
    if depth > 3 || out.len() >= 300 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_shortcut_targets(&path, depth + 1, out);
            continue;
        }
        if path.extension().and_then(|value| value.to_str()) != Some("lnk") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|value| value.to_str()) else {
            continue;
        };
        let Some((target, _)) = resolve_shortcut(&path.to_string_lossy()) else {
            continue;
        };
        if !std::path::Path::new(&target).exists() {
            continue;
        }
        out.entry(stem.to_ascii_lowercase()).or_insert(target);
    }
}

pub fn set_clipboard_text(text: &str) -> bool {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * std::mem::size_of::<u16>();
    unsafe {
        if OpenClipboard(0) == 0 {
            return false;
        }
        EmptyClipboard();
        let h_mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if h_mem != 0 {
            let ptr = GlobalLock(h_mem) as *mut u16;
            if !ptr.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
                GlobalUnlock(h_mem);
                SetClipboardData(CF_UNICODETEXT, h_mem);
            }
        }
        CloseClipboard();
    }
    true
}

#[repr(C)]
struct DROPFILES {
    p_files: u32,
    pt: POINT,
    f_nc: BOOL,
    f_wide: BOOL,
}

/// Put real file paths on the Windows clipboard as CF_HDROP. This is the same
/// payload Explorer publishes, so Ctrl+V in another app pastes files rather
/// than a string of paths. Missing paths are skipped; the count is the number
/// of files actually placed on the clipboard.
pub fn copy_files_to_clipboard(paths: &[String]) -> usize {
    let mut wide_paths: Vec<u16> = Vec::new();
    let mut copied = 0usize;
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for path in paths {
        let trimmed = path.trim();
        if trimmed.is_empty() || !std::path::Path::new(trimmed).exists() {
            continue;
        }
        let key = trimmed.to_ascii_lowercase();
        if !seen.insert(key) {
            continue;
        }
        wide_paths.extend(OsStr::new(trimmed).encode_wide());
        wide_paths.push(0);
        copied += 1;
    }
    if copied == 0 {
        return 0;
    }
    wide_paths.push(0);

    let header_len = std::mem::size_of::<DROPFILES>();
    let bytes = header_len + wide_paths.len() * std::mem::size_of::<u16>();
    unsafe {
        if OpenClipboard(0) == 0 {
            return 0;
        }
        EmptyClipboard();
        let h_mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if h_mem == 0 {
            CloseClipboard();
            return 0;
        }
        let ptr = GlobalLock(h_mem) as *mut u8;
        if ptr.is_null() {
            GlobalFree(h_mem);
            CloseClipboard();
            return 0;
        }
        let header = DROPFILES {
            p_files: header_len as u32,
            pt: POINT::default(),
            f_nc: 0,
            f_wide: 1,
        };
        std::ptr::copy_nonoverlapping(&header as *const DROPFILES as *const u8, ptr, header_len);
        std::ptr::copy_nonoverlapping(
            wide_paths.as_ptr() as *const u8,
            ptr.add(header_len),
            wide_paths.len() * std::mem::size_of::<u16>(),
        );
        GlobalUnlock(h_mem);
        if SetClipboardData(CF_HDROP, h_mem) == 0 {
            GlobalFree(h_mem);
            copied = 0;
        }
        CloseClipboard();
    }
    copied
}

unsafe fn release_com(object: *mut std::ffi::c_void) {
    if object.is_null() {
        return;
    }
    let vtbl = *(object as *const *const usize);
    let release: unsafe extern "system" fn(*mut std::ffi::c_void) -> u32 =
        std::mem::transmute(*vtbl.add(2));
    release(object);
}

/// Start a real shell drag for one path. The frontend calls `file_drag` with a
/// single path from a pointer drag; the clipboard payload is also populated so
/// dropping onto a target that does not accept OLE still leaves the files
/// available for Ctrl+V. Returns whether the drag started or the clipboard was
/// populated.
pub fn drag_files(paths: &[String]) -> bool {
    let copied = copy_files_to_clipboard(paths);
    let Some(path) = paths
        .iter()
        .find(|path| !path.trim().is_empty() && std::path::Path::new(path).exists())
    else {
        return copied > 0;
    };

    let _com = ensure_com();
    let ole = unsafe { OleInitialize(std::ptr::null_mut()) };
    let mut pidl: *mut std::ffi::c_void = std::ptr::null_mut();
    let mut parent: *mut std::ffi::c_void = std::ptr::null_mut();
    let mut child: *const std::ffi::c_void = std::ptr::null();
    let mut data: *mut std::ffi::c_void = std::ptr::null_mut();
    let mut effect: u32 = 5; // DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK
    let mut started = false;
    unsafe {
        let wide = to_wide(path);
        if SHParseDisplayName(
            wide.as_ptr(),
            std::ptr::null_mut(),
            &mut pidl,
            0,
            std::ptr::null_mut(),
        ) >= 0
            && !pidl.is_null()
            && SHBindToParent(pidl, &IID_ISHELL_FOLDER, &mut parent, &mut child) >= 0
            && !parent.is_null()
            && !child.is_null()
            && SHCreateDataObject(
                parent,
                1,
                &child,
                std::ptr::null_mut(),
                &IID_IDATA_OBJECT,
                &mut data,
            ) >= 0
            && !data.is_null()
        {
            let hr = SHDoDragDrop(0, data, std::ptr::null_mut(), effect, &mut effect);
            started = hr >= 0;
        }
        release_com(data);
        release_com(parent);
        if !pidl.is_null() {
            CoTaskMemFree(pidl);
        }
        if ole >= 0 {
            OleUninitialize();
        }
    }
    started || copied > 0
}

pub fn play_sound_file(path: &str) -> bool {
    let trimmed = path.trim();
    if trimmed.is_empty() || !std::path::Path::new(trimmed).exists() {
        return false;
    }
    let wide = to_wide(trimmed);
    unsafe { PlaySoundW(wide.as_ptr(), 0, SND_ASYNC | SND_NODEFAULT | SND_FILENAME) != 0 }
}

pub fn stop_sound() {
    unsafe {
        PlaySoundW(std::ptr::null(), 0, 0);
    }
}

// --- Taskbar mode, fullscreen detection and live-glass helpers ----------

#[repr(C)]
struct APPBARDATA {
    cb_size: u32,
    hwnd: HWND,
    callback_message: u32,
    edge: u32,
    rect: RECT,
    l_param: isize,
}

impl APPBARDATA {
    fn new() -> Self {
        Self {
            cb_size: std::mem::size_of::<Self>() as u32,
            hwnd: 0,
            callback_message: 0,
            edge: 0,
            rect: RECT::default(),
            l_param: 0,
        }
    }
}

/// Exclude the dock from screen captures. This is what lets the glass layer
/// sample the desktop behind it instead of recursively sampling itself, and it
/// is also the default "Keep in recordings = off" behaviour of the original.
pub fn set_window_capture_affinity(hwnd: HWND, excluded: bool) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        SetWindowDisplayAffinity(
            hwnd,
            if excluded {
                WDA_EXCLUDEFROMCAPTURE
            } else {
                WDA_NONE
            },
        );
    }
}

pub fn set_capture_exclusion(hwnd: HWND, excluded: bool) {
    CAPTURE_EXCLUDED.store(excluded, std::sync::atomic::Ordering::SeqCst);
    set_window_capture_affinity(hwnd, excluded);
}

pub fn capture_is_excluded() -> bool {
    CAPTURE_EXCLUDED.load(std::sync::atomic::Ordering::SeqCst)
}

pub fn window_rect(hwnd: HWND) -> Option<(i32, i32, i32, i32)> {
    if hwnd == 0 {
        return None;
    }
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
        return None;
    }
    Some((
        rect.left,
        rect.top,
        rect.right - rect.left,
        rect.bottom - rect.top,
    ))
}

pub fn set_window_visible(hwnd: HWND, visible: bool) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        ShowWindow(hwnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
    }
}

pub fn taskbar_windows() -> Vec<HWND> {
    let mut hwnds = Vec::new();
    for class in ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"] {
        let class: Vec<u16> = OsStr::new(class)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut hwnd = unsafe { FindWindowExW(0, 0, class.as_ptr(), std::ptr::null()) };
        while hwnd != 0 {
            hwnds.push(hwnd);
            hwnd = unsafe { FindWindowExW(0, hwnd, class.as_ptr(), std::ptr::null()) };
        }
    }
    hwnds
}

fn appbar_get_state() -> isize {
    let mut data = APPBARDATA::new();
    unsafe { SHAppBarMessage(ABM_GETSTATE, &mut data) as isize }
}

fn appbar_set_state(state: isize) {
    let mut data = APPBARDATA::new();
    data.l_param = state;
    unsafe {
        SHAppBarMessage(ABM_SETSTATE, &mut data);
    }
}

/// Dock HWNDs currently registered as shell AppBars. Keeping this registry
/// lets us update a reservation in place and guarantees that a hidden or
/// destroyed dock does not leave a dead strip reserved on the desktop.
static APPBAR_DOCKS: Mutex<Option<HashMap<isize, u32>>> = Mutex::new(None);

fn appbar_registry() -> std::sync::MutexGuard<'static, Option<HashMap<isize, u32>>> {
    match APPBAR_DOCKS.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// Registers or updates the dock's AppBar reservation on its own monitor.
/// `x/y/w/h` are physical screen coordinates. Returns `true` when the shell
/// accepted the position. A failure is non-fatal: the dock still works as a
/// floating window, it simply does not reserve work area.
pub fn set_dock_appbar(hwnd: HWND, x: i32, y: i32, width: i32, height: i32, at_top: bool) -> bool {
    if hwnd == 0 || width <= 0 || height <= 0 {
        return false;
    }
    let (edge, rect) = dock_appbar_geometry(x, y, width, height, at_top);

    let mut registry = appbar_registry();
    let registered = registry
        .as_ref()
        .map(|map| map.contains_key(&hwnd))
        .unwrap_or(false);

    let mut newly_added = false;
    if !registered {
        let mut add = APPBARDATA::new();
        add.hwnd = hwnd;
        add.callback_message = appbar_callback_message();
        add.edge = edge;
        add.rect = rect;
        let added = unsafe { SHAppBarMessage(ABM_NEW, &mut add) != 0 };
        // Some shells return FALSE when the same HWND is already registered.
        // Continue with SETPOS in that case; the reservation is still valid.
        if !added && !registered {
            log::warn!("[dock:appbar] ABM_NEW failed for hwnd={}", hwnd);
        }
        newly_added = added;
    }

    let mut query = APPBARDATA::new();
    query.hwnd = hwnd;
    query.edge = edge;
    query.rect = rect;
    let queried = unsafe { SHAppBarMessage(ABM_QUERYPOS, &mut query) != 0 };
    if !queried {
        log::warn!("[dock:appbar] ABM_QUERYPOS failed for hwnd={}", hwnd);
    }

    let mut set = APPBARDATA::new();
    set.hwnd = hwnd;
    set.edge = edge;
    // `ABM_QUERYPOS` may trim against another AppBar/taskbar. Use its answer
    // when available, but never let it collapse the dock to an empty strip.
    set.rect =
        if queried && query.rect.right > query.rect.left && query.rect.bottom > query.rect.top {
            query.rect
        } else {
            rect
        };
    let positioned = unsafe { SHAppBarMessage(ABM_SETPOS, &mut set) != 0 };
    if !positioned {
        log::warn!("[dock:appbar] ABM_SETPOS failed for hwnd={}", hwnd);
        if newly_added {
            let mut remove = APPBARDATA::new();
            remove.hwnd = hwnd;
            unsafe {
                SHAppBarMessage(ABM_REMOVE, &mut remove);
            }
        }
        return false;
    }

    registry.get_or_insert_with(HashMap::new).insert(hwnd, edge);
    drop(registry);

    if set.rect.left != rect.left
        || set.rect.top != rect.top
        || set.rect.right != rect.right
        || set.rect.bottom != rect.bottom
    {
        unsafe {
            SetWindowPos(
                hwnd,
                0,
                set.rect.left,
                set.rect.top,
                set.rect.right.saturating_sub(set.rect.left),
                set.rect.bottom.saturating_sub(set.rect.top),
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
    true
}

fn appbar_callback_message() -> u32 {
    static MESSAGE: OnceLock<u32> = OnceLock::new();
    *MESSAGE.get_or_init(|| unsafe {
        let name = to_wide("LumabarAppBar");
        let id = RegisterWindowMessageW(name.as_ptr());
        if id == 0 {
            0x8001
        } else {
            id
        }
    })
}

fn dock_appbar_geometry(x: i32, y: i32, width: i32, height: i32, at_top: bool) -> (u32, RECT) {
    (
        if at_top { ABE_TOP } else { ABE_BOTTOM },
        RECT {
            left: x,
            top: y,
            right: x.saturating_add(width),
            bottom: y.saturating_add(height),
        },
    )
}

/// Removes one dock's shell reservation. Safe to call for unregistered HWNDs.
pub fn remove_dock_appbar(hwnd: HWND) {
    if hwnd == 0 {
        return;
    }
    let mut registry = appbar_registry();
    let was_registered = registry
        .as_mut()
        .map(|map| map.remove(&hwnd).is_some())
        .unwrap_or(false);
    if !was_registered {
        return;
    }
    let mut data = APPBARDATA::new();
    data.hwnd = hwnd;
    unsafe {
        SHAppBarMessage(ABM_REMOVE, &mut data);
    }
}

/// Removes every reservation owned by this process. Called when the app exits
/// and before restoring the taskbar; a stale AppBar leaves a dead work-area
/// strip until the shell restarts.
pub fn remove_all_dock_appbars() {
    let hwnds: Vec<HWND> = {
        let registry = appbar_registry();
        registry
            .as_ref()
            .map(|map| map.keys().copied().collect())
            .unwrap_or_default()
    };
    for hwnd in hwnds {
        remove_dock_appbar(hwnd);
    }
}

/// Update or remove the reservation from the current native window rect.
pub fn sync_dock_appbar(hwnd: HWND, visible: bool, at_top: bool) -> bool {
    if !visible {
        remove_dock_appbar(hwnd);
        return false;
    }
    match window_rect(hwnd) {
        Some((x, y, w, h)) => set_dock_appbar(hwnd, x, y, w, h, at_top),
        None => false,
    }
}

struct TaskbarSnapshot {
    abs_state: isize,
    visible: Vec<(HWND, bool)>,
}

static TASKBAR_SNAPSHOT: Mutex<Option<TaskbarSnapshot>> = Mutex::new(None);

/// Mirrors the original's `set_taskbar_mode`: `hidden` removes the Windows
/// taskbar while lumabar runs, `autoHide` leaves it on auto-hide instead. The
/// state of the shell is snapshotted once so it can be put back on quit.
pub fn apply_taskbar_mode(hidden: bool) {
    let windows = taskbar_windows();
    {
        let mut snapshot = match TASKBAR_SNAPSHOT.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        if snapshot.is_none() {
            let visible = windows
                .iter()
                .map(|hwnd| (*hwnd, unsafe { IsWindowVisible(*hwnd) != 0 }))
                .collect();
            *snapshot = Some(TaskbarSnapshot {
                abs_state: appbar_get_state(),
                visible,
            });
        }
    }

    for hwnd in &windows {
        unsafe {
            ShowWindow(*hwnd, SW_SHOWNOACTIVATE);
        }
    }

    if hidden {
        for hwnd in &windows {
            unsafe {
                ShowWindow(*hwnd, SW_HIDE);
            }
        }
    } else {
        appbar_set_state(ABS_AUTOHIDE);
    }
}

pub fn restore_taskbar() {
    let snapshot = {
        let mut guard = match TASKBAR_SNAPSHOT.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.take()
    };
    let Some(snapshot) = snapshot else {
        return;
    };
    appbar_set_state(snapshot.abs_state);
    for (hwnd, was_visible) in snapshot.visible {
        unsafe {
            ShowWindow(
                hwnd,
                if was_visible {
                    SW_SHOWNOACTIVATE
                } else {
                    SW_HIDE
                },
            );
        }
    }
}

/// Restores the shell when dropped. Holding one for the whole lifetime of
/// `run` covers every return path, including a failed startup, without
/// repeating `restore_taskbar()` at each exit site.
pub struct TaskbarGuard;

impl Drop for TaskbarGuard {
    fn drop(&mut self) {
        remove_all_dock_appbars();
        restore_taskbar();
    }
}

/// True when the diagnostic override explicitly allows capturing the dock.
/// It exists so the glass can be inspected in screenshots during development.
pub fn capture_allowed() -> bool {
    std::env::var_os("LUMABAR_ALLOW_CAPTURE").is_some()
}

/// True when the foreground window is a game/video-style fullscreen window.
/// Maximized desktop windows are deliberately not treated as fullscreen; the
/// dock only steps aside for popup/borderless fullscreen surfaces.
pub fn foreground_covers_dock(dock: HWND) -> bool {
    unsafe {
        // Hidden Tauri helper windows can hold the foreground while a game is
        // in front, so walk down the z-order to the first visible window that
        // does not belong to lumabar.
        let our_pid = std::process::id();
        let mut foreground = GetForegroundWindow();
        let mut hops = 0;
        while foreground != 0 && hops < 8 {
            hops += 1;
            let mut pid = 0u32;
            GetWindowThreadProcessId(foreground, &mut pid);
            if pid != our_pid && IsWindowVisible(foreground) != 0 {
                break;
            }
            foreground = GetWindow(foreground, GW_HWNDNEXT);
        }
        if foreground == 0 || IsWindowVisible(foreground) == 0 || IsIconic(foreground) != 0 {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(foreground, &mut pid);
        if pid == our_pid {
            return false;
        }
        let mut rect = RECT::default();
        if GetWindowRect(foreground, &mut rect) == 0 {
            return false;
        }
        // Compare against the dock's monitor: a fullscreen game on a second
        // monitor must not hide a dock that lives on the first one.
        let monitor = MonitorFromWindow(dock, MONITOR_DEFAULTTONEAREST);
        if monitor == 0 {
            return false;
        }
        let mut info = MONITORINFO::default();
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return false;
        }
        let monitor = info.rc_monitor;
        let covers_monitor = rect.left <= monitor.left + 2
            && rect.top <= monitor.top + 2
            && rect.right >= monitor.right - 2
            && rect.bottom >= monitor.bottom - 2;
        if !covers_monitor {
            return false;
        }
        let style = GetWindowLongW(foreground, GWL_STYLE);
        let popup = (style & WS_POPUP) != 0;
        let maximized = (style & WS_MAXIMIZE) != 0;
        popup || !maximized
    }
}

/// Small RGB signature of the desktop behind the dock (1 sample every 8 px).
/// RGB, not just luminance: a hue-only change (a wallpaper, a video) must also
/// wake the live glass. The caller compares consecutive signatures and emits
/// `glass-backdrop-dirty` when they differ.
pub fn backdrop_signature(x: i32, y: i32, width: i32, height: i32) -> Option<Vec<u8>> {
    let (left, top, w, h) = clip_to_screen(x, y, width, height)?;
    if w < 16 || h < 16 {
        return None;
    }
    let bgra = capture_bgra_rect(left, top, w, h)?;
    let step = 8i32;
    let mut signature = Vec::with_capacity(((w / step + 1) * (h / step + 1) * 3) as usize);
    let mut yy = 0;
    while yy < h {
        let mut xx = 0;
        while xx < w {
            let offset = ((yy * w + xx) * 4) as usize;
            signature.push(bgra[offset + 2]);
            signature.push(bgra[offset + 1]);
            signature.push(bgra[offset]);
            xx += step;
        }
        yy += step;
    }
    Some(signature)
}

pub fn signature_differs(previous: &[u8], current: &[u8]) -> bool {
    if previous.is_empty() || previous.len() != current.len() {
        return false;
    }
    let total: u64 = previous
        .iter()
        .zip(current)
        .map(|(a, b)| (*a as i32 - *b as i32).unsigned_abs() as u64)
        .sum();
    total as f64 / previous.len() as f64 > 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ignored by default: it touches the live Windows shell. Run explicitly
    /// with `cargo test --lib taskbar_mode_roundtrip_restores_shell -- --ignored`
    /// to prove that hiding the taskbar is undone by `restore_taskbar`.
    #[test]
    #[ignore = "touches the live Windows taskbar"]
    fn taskbar_mode_roundtrip_restores_shell() {
        let before = taskbar_windows()
            .first()
            .map(|hwnd| unsafe { IsWindowVisible(*hwnd) != 0 });
        let Some(before) = before else {
            return;
        };
        apply_taskbar_mode(true);
        let visible_while_hidden = taskbar_is_visible();
        assert!(
            !visible_while_hidden,
            "taskbar was not hidden by apply_taskbar_mode(true)"
        );
        restore_taskbar();
        let after = taskbar_windows()
            .first()
            .map(|hwnd| unsafe { IsWindowVisible(*hwnd) != 0 });
        assert_eq!(after, Some(before), "taskbar visibility was not restored");
    }

    fn taskbar_is_visible() -> bool {
        taskbar_windows()
            .first()
            .map(|hwnd| unsafe { IsWindowVisible(*hwnd) != 0 })
            .unwrap_or(true)
    }

    /// Ignored by default: touches the live shell. Proves the RAII guard, not
    /// just `restore_taskbar`, puts the taskbar back when `run` returns early.
    #[test]
    #[ignore = "touches the live Windows taskbar"]
    fn taskbar_guard_restores_on_drop() {
        let before = taskbar_is_visible();
        {
            let _guard = TaskbarGuard;
            apply_taskbar_mode(true);
            assert!(!taskbar_is_visible(), "taskbar was not hidden");
        }
        assert_eq!(
            taskbar_is_visible(),
            before,
            "TaskbarGuard::drop did not restore the taskbar"
        );
    }

    #[test]
    fn signature_detects_hue_only_changes() {
        // Same luma (76), different hue: the old luma-only signature saw these
        // as identical and left the glass frozen on a wallpaper/hue change.
        let red = [255u8, 0, 0, 255, 0, 0];
        let green = [0u8, 130, 0, 0, 130, 0];
        assert!(signature_differs(&red, &green));
        assert!(!signature_differs(&red, &red));
        assert!(!signature_differs(&red, &green[..5]));
    }

    #[test]
    fn test_memory_status() {
        let mem = get_memory_status();
        assert!(mem.is_some());
        let m = mem.unwrap();
        assert!(m.dw_memory_load <= 100);
        assert!(m.ull_total_phys > 0);
    }

    #[test]
    fn recycle_paths_is_a_safe_noop_for_empty_or_missing_paths() {
        assert_eq!(recycle_paths(&[]), 0);
        assert_eq!(
            recycle_paths(&["Z:\\lumabar-does-not-exist".to_string()]),
            0
        );
        assert_eq!(recycle_paths(&[String::new()]), 0);
    }

    #[test]
    fn test_recycle_bin() {
        let (items, bytes) = get_recycle_bin_info();
        assert!(items >= 0);
        assert!(bytes >= 0);
    }

    #[test]
    fn test_list_open_windows() {
        let windows = list_open_windows();
        // There should be open desktop windows on a running system
        for w in &windows {
            assert!(!w.title.is_empty());
            assert!(w.hwnd != 0);
            if let Some(ref icon) = w.icon_data_url {
                assert!(icon.starts_with("data:image/png;base64,"));
            }
        }
    }

    #[test]
    fn test_pinned_apps() {
        let apps = get_pinned_taskbar_apps();
        assert!(!apps.is_empty());
        for app in &apps {
            assert!(app["name"].is_string());
            assert!(app["path"].is_string());
        }
    }

    #[test]
    fn pinned_shortcuts_resolve_to_their_targets() {
        let apps = get_pinned_taskbar_apps();
        assert!(!apps.is_empty());
        let mut resolved = 0;
        for app in &apps {
            let path = app["path"].as_str().unwrap_or("");
            let shortcut = app["shortcut"].as_str().unwrap_or("");
            if !shortcut.is_empty() && path != shortcut {
                assert!(
                    path.to_ascii_lowercase().ends_with(".exe"),
                    "resolved shortcut target should be an executable: {path}"
                );
                resolved += 1;
            }
        }
        assert!(
            resolved > 0,
            "at least one pinned shortcut must resolve to an .exe"
        );
    }

    #[test]
    fn file_explorer_shortcut_resolves_to_explorer_exe() {
        let apps = get_pinned_taskbar_apps();
        if let Some(app) = apps
            .iter()
            .find(|app| app["name"].as_str() == Some("File Explorer"))
        {
            let path = app["path"].as_str().unwrap_or("");
            assert!(
                path.to_ascii_lowercase().ends_with("explorer.exe"),
                "File Explorer must resolve through its icon location, got {path}"
            );
        }
    }

    #[test]
    fn test_is_left_mouse_down() {
        // Calling mouse status safely returns a bool
        let _ = is_left_mouse_down();
    }

    #[test]
    fn test_extract_hicon_null() {
        assert!(extract_hicon_to_base64_png(0).is_none());
    }

    #[test]
    fn test_extract_system_icon() {
        let icon_url = get_file_icon_data_url("C:\\Windows\\explorer.exe");
        assert!(icon_url.is_some());
        let url = icon_url.unwrap();
        assert!(url.starts_with("data:image/png;base64,"));
        assert!(url.len() > 100);
        let b64 = &url["data:image/png;base64,".len()..];
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(b64)
            .expect("valid base64");
        // Verify PNG magic header
        assert_eq!(
            &bytes[0..8],
            &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]
        );
        // Verify IEND chunk (4-byte length 0, 4-byte "IEND", 4-byte CRC)
        assert!(bytes.len() >= 12);
        assert_eq!(&bytes[bytes.len() - 12..bytes.len() - 8], &[0, 0, 0, 0]);
        assert_eq!(&bytes[bytes.len() - 8..bytes.len() - 4], b"IEND");
        assert_eq!(&bytes[bytes.len() - 4..], &[0xAE, 0x42, 0x60, 0x82]);
    }

    #[test]
    fn test_extract_cmd_icon() {
        let icon_url = get_file_icon_data_url("C:\\Windows\\System32\\cmd.exe");
        assert!(icon_url.is_some());
        let url = icon_url.unwrap();
        assert!(url.starts_with("data:image/png;base64,"));
        let b64 = &url["data:image/png;base64,".len()..];
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(b64)
            .expect("valid base64");
        assert_eq!(
            &bytes[0..8],
            &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]
        );
    }

    #[test]
    fn test_pinned_apps_icons() {
        let apps = get_pinned_taskbar_apps();
        assert!(!apps.is_empty());
        let mut count_with_icons = 0;
        for app in &apps {
            if let Some(url) = app.get("iconDataUrl").and_then(|v| v.as_str()) {
                assert!(url.starts_with("data:image/png;base64,"));
                assert_eq!(app.get("icon").and_then(|v| v.as_str()), Some(url));
                count_with_icons += 1;
            }
        }
        assert!(
            count_with_icons > 0,
            "At least one pinned app must have an icon data URL"
        );
    }

    #[test]
    fn test_set_window_excluded_from_peek() {
        // Calling with dummy HWND should not panic
        let _ = set_window_excluded_from_peek(0);
        setup_dock_window_chrome(0);
        assert!(!set_window_pos_dock(0, 0, 0, 100, 100));
    }

    #[test]
    fn test_update_dock_window_region() {
        // Calling with dummy HWND should not panic
        update_dock_window_region(0, 50, false, false);
        update_dock_window_region(0, 0, true, true);
        update_dock_window_region(0, 80, false, true);
    }

    #[test]
    fn test_dwm_thumbnails_lifecycle() {
        assert_eq!(std::mem::size_of::<DWM_THUMBNAIL_PROPERTIES>(), 45);
        // Safe registration with dummy handles returns None
        assert!(register_dwm_thumbnail(0, 0, RECT::default()).is_none());
        clear_all_dwm_thumbnails();
        unregister_dwm_thumbnail(0);
    }

    #[test]
    fn installer_stub_without_paths_is_empty() {
        assert_eq!(installer_stub_programs(&[]), serde_json::json!({}));
    }

    #[test]
    fn test_get_window_rect_at() {
        // Querying desktop coordinates should safely succeed or return valid rect
        let rect_info = get_window_rect_at(100, 100);
        if let Some(info) = rect_info {
            assert!(info.width >= 0);
            assert!(info.height >= 0);
        }
    }

    #[test]
    fn test_capture_screen_area() {
        // Small 10x10 capture
        let bytes = capture_screen_area(0, 0, 10, 10);
        assert!(bytes.is_some());
        let b = bytes.unwrap();
        assert_eq!(&b[0..8], &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]);
    }

    #[test]
    fn test_glass_frame_wire_format_matches_frontend_reader() {
        let pixels = vec![1u8, 2, 3, 4, 5, 6, 7, 8];
        let bytes = pack_glass_frame(7, 100, 200, 2, 1, &pixels);
        assert_eq!(bytes.len(), 32 + pixels.len());
        let read = |i: usize| i32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!(read(0), 7); // rustMs
        assert_eq!(read(1), 2); // source: gdi
        assert_eq!(read(2), 100); // x
        assert_eq!(read(3), 200); // y
        assert_eq!(read(4), 2); // width
        assert_eq!(read(5), 1); // height
        assert_eq!(read(6), 2); // image width
        assert_eq!(read(7), 1); // image height
        assert_eq!(&bytes[32..], &pixels[..]);
    }

    #[test]
    fn test_downscale_bgra_averages_pixels_and_reports_its_size() {
        let src = vec![
            0u8, 0, 0, 255, 10, 10, 10, 255, //
            20, 20, 20, 255, 30, 30, 30, 255,
        ];
        let (out, w, h) = downscale_bgra(&src, 2, 2, 2);
        assert_eq!((w, h), (1, 1));
        assert_eq!(out, vec![15, 15, 15, 255]);
    }

    #[test]
    fn test_screen_bounds_and_clipboard() {
        let (x, y, w, h) = get_screen_bounds();
        assert!(w > 0);
        assert!(h > 0);
        let _ = (x, y);

        let ok = set_clipboard_text("lumabar_clone_test_copy");
        assert!(ok);
    }

    #[test]
    fn test_play_sound_file_empty() {
        // Non-existent or empty path returns false without panicking
        assert!(!play_sound_file(""));
        assert!(!play_sound_file("C:\\invalid_dummy_path_12345.wav"));
    }
}

// --- Input language (real keyboard layouts) -------------------------------

#[link(name = "user32")]
extern "system" {
    fn GetKeyboardLayoutList(nBuff: i32, lpList: *mut isize) -> i32;
    fn GetKeyboardLayout(idThread: u32) -> isize;
    fn ActivateKeyboardLayout(hkl: isize, flags: u32) -> isize;
    fn GetKeyboardLayoutNameW(klid: *mut u16) -> BOOL;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLocaleInfoW(locale: u32, lcType: u32, lpLCData: *mut u16, cchData: i32) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(
        hkey: isize,
        sub_key: *const u16,
        value: *const u16,
        flags: u32,
        kind: *mut u32,
        data: *mut std::ffi::c_void,
        size: *mut u32,
    ) -> i32;
}

const HKEY_LOCAL_MACHINE: isize = 0x8000_0002u32 as i32 as isize;
const RRF_RT_REG_SZ: u32 = 0x0000_0002;
const LOCALE_SLOCALIZEDDISPLAYNAME: u32 = 0x0000_0002;
const LOCALE_SABBREVLANGNAME: u32 = 0x0000_0003;
const LOCALE_SNAME: u32 = 0x0000_005C;
const WM_INPUTLANGCHANGEREQUEST: u32 = 0x0050;

fn locale_info(langid: u32, kind: u32) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetLocaleInfoW(langid, kind, buf.as_mut_ptr(), buf.len() as i32) };
    if n <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..(n as usize).saturating_sub(1)])
}

fn layout_locale(hkl: isize) -> String {
    locale_info((hkl as usize & 0xFFFF) as u32, LOCALE_SNAME)
}

/// `Layout Text` for a KLID (`0000040A`): the human name of the layout, which
/// tells apart two layouts of the same language. Empty when not published.
fn registry_layout_text(klid: &[u16; 9]) -> String {
    let klid = String::from_utf16_lossy(&klid[..8]);
    if klid.is_empty() {
        return String::new();
    }

    let sub_key = to_wide(&format!(
        "SYSTEM\\CurrentControlSet\\Control\\Keyboard Layouts\\{klid}"
    ));
    let value = to_wide("Layout Text");
    let mut buf = [0u16; 256];
    let mut size = (buf.len() * 2) as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            sub_key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if rc != 0 {
        return String::new();
    }
    let chars = (size as usize / 2).saturating_sub(1).min(buf.len());
    String::from_utf16_lossy(&buf[..chars])
}

/// The name of one installed layout. `GetKeyboardLayoutNameW` only reports the
/// calling thread's layout, so each layout is activated for the read, then the
/// previous one is restored. Results are cached: the switch happens once.
fn layout_name(hkl: isize) -> String {
    static CACHE: Mutex<Vec<(isize, String)>> = Mutex::new(Vec::new());

    if let Some((_, cached)) = CACHE
        .lock()
        .expect("layout cache")
        .iter()
        .find(|(key, _)| *key == hkl)
    {
        return cached.clone();
    }

    let previous = unsafe { ActivateKeyboardLayout(hkl, 0) };
    let name = if previous == 0 {
        String::new()
    } else {
        let mut klid = [0u16; 9];
        let ok = unsafe { GetKeyboardLayoutNameW(klid.as_mut_ptr()) };
        unsafe { ActivateKeyboardLayout(previous, 0) };
        if ok == 0 {
            String::new()
        } else {
            registry_layout_text(&klid)
        }
    };

    CACHE
        .lock()
        .expect("layout cache")
        .push((hkl, name.clone()));
    name
}

fn installed_layouts() -> Vec<isize> {
    unsafe {
        let count = GetKeyboardLayoutList(0, std::ptr::null_mut());
        if count <= 0 {
            return Vec::new();
        }
        let mut list = vec![0isize; count as usize];
        let n = GetKeyboardLayoutList(count, list.as_mut_ptr());
        list.truncate(n.max(0) as usize);
        list
    }
}

/// Every keyboard layout installed on the machine and which one is active.
pub fn input_language_state() -> serde_json::Value {
    let current = unsafe { GetKeyboardLayout(0) };
    let mut layouts = installed_layouts();
    if !layouts.contains(&current) {
        layouts.push(current);
    }

    let names: Vec<String> = layouts
        .iter()
        .map(|hkl| {
            let langid = (*hkl as usize & 0xFFFF) as u32;
            let name = locale_info(langid, LOCALE_SLOCALIZEDDISPLAYNAME);
            if name.is_empty() {
                layout_locale(*hkl)
            } else {
                name
            }
        })
        .collect();

    let languages: Vec<serde_json::Value> = layouts
        .iter()
        .zip(names.iter())
        .map(|(hkl, name)| {
            let langid = (*hkl as usize & 0xFFFF) as u32;
            let locale = layout_locale(*hkl);
            let id = if locale.is_empty() {
                format!("{langid:04X}")
            } else {
                locale
            };
            // The dock tile and the popover list both print `code`; it used to
            // be missing from this payload, so the tile rendered `-` with a
            // perfectly hydrated store. ISO 639-2 abbreviates Spanish as ESP.
            let mut code = locale_info(langid, LOCALE_SABBREVLANGNAME);
            if code.is_empty() {
                code = id.split('-').next().unwrap_or_default().to_uppercase();
            }
            serde_json::json!({
                "id": id,
                "code": code,
                "name": name,
                "layout": layout_name(*hkl),
                "sharesLanguage": names.iter().filter(|other| *other == name).count() > 1,
                "active": *hkl == current,
            })
        })
        .collect();

    serde_json::json!({
        "languages": languages,
        "current": layout_locale(current),
    })
}

/// Switch the foreground window to the layout whose locale is `id`.
pub fn input_language_set(id: &str) -> serde_json::Value {
    if !id.is_empty() {
        if let Some(hkl) = installed_layouts()
            .into_iter()
            .find(|hkl| layout_locale(*hkl).eq_ignore_ascii_case(id))
        {
            unsafe {
                let fg = GetForegroundWindow();
                if fg != 0 {
                    PostMessageW(fg, WM_INPUTLANGCHANGEREQUEST, 0, hkl);
                }
                ActivateKeyboardLayout(hkl, 0);
            }
        }
    }
    input_language_state()
}

// --- Foreground activity (Screen Time) ------------------------------------

#[repr(C)]
#[derive(Default)]
struct LASTINPUTINFO {
    cb_size: u32,
    dw_time: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetTickCount64() -> u64;
    fn GetLastInputInfo(info: *mut LASTINPUTINFO) -> BOOL;
}

/// Seconds since the last keyboard or mouse input (system-wide).
pub fn idle_seconds() -> u64 {
    let mut info = LASTINPUTINFO {
        cb_size: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dw_time: 0,
    };
    unsafe {
        if GetLastInputInfo(&mut info) == 0 {
            return 0;
        }
        GetTickCount64().saturating_sub(info.dw_time as u64) / 1000
    }
}

/// Executable name (without extension) of the foreground application.
fn wide_string(buf: &[u16]) -> String {
    let len = buf
        .iter()
        .position(|value| *value == 0)
        .unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len]).trim().to_string()
}

/// Active display paths, exactly as the official backend obtains them:
/// `QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS)` followed by the source and
/// target device-name requests. Disconnected monitors that still appear in
/// `EnumDisplayDevices` are not part of an active path and are excluded.
pub fn display_interface_ids() -> Vec<(String, String)> {
    unsafe {
        let mut path_count = 0u32;
        let mut mode_count = 0u32;
        let buffer_result =
            GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count);
        if buffer_result != 0 || path_count == 0 {
            return Vec::new();
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count.max(1) as usize];
        // Windows rejects QDC_ONLY_ACTIVE_PATHS with a non-null topology
        // pointer (ERROR_INVALID_PARAMETER). The topology ID is only an
        // output for QDC_DATABASE_CURRENT, so pass null here.
        let query_result = QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut path_count,
            paths.as_mut_ptr(),
            &mut mode_count,
            modes.as_mut_ptr(),
            std::ptr::null_mut(),
        );
        if query_result != 0 {
            eprintln!(
                "[dock] QueryDisplayConfig rc={query_result} paths={path_count} modes={mode_count}"
            );
            return Vec::new();
        }
        paths.truncate(path_count as usize);
        let mut pairs = Vec::new();
        for path in &paths {
            let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            source.header.info_type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            source.header.size = std::mem::size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
            source.header.adapter_id = path.source_info.adapter_id;
            source.header.id = path.source_info.id;
            if DisplayConfigGetDeviceInfo(&mut source.header) != 0 {
                continue;
            }
            let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            target.header.info_type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            target.header.size = std::mem::size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
            target.header.adapter_id = path.target_info.adapter_id;
            target.header.id = path.target_info.id;
            if DisplayConfigGetDeviceInfo(&mut target.header) != 0 {
                continue;
            }
            let adapter_name = wide_string(&source.view_gdi_device_name);
            let interface_id = wide_string(&target.monitor_device_path);
            if !adapter_name.is_empty() && !interface_id.is_empty() {
                pairs.push((adapter_name, interface_id));
            }
        }
        pairs
    }
}

pub fn foreground_app() -> Option<String> {
    foreground_app_details().map(|(stem, _, _)| stem)
}

/// Foreground executable plus its real path and the window title. The title is
/// only used by Screen Time to derive a site name for browsers.
pub fn foreground_app_details() -> Option<(String, String, String)> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd == 0 {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return None;
        }
        let (stem, path) = crate::system::process_image_info(pid)?;
        let mut buf = [0u16; 512];
        let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        let title = if len > 0 {
            String::from_utf16_lossy(&buf[..len as usize])
        } else {
            String::new()
        };
        Some((stem, path, title))
    }
}

// --- Removable drives (USB eject) ------------------------------------------

const DRIVE_REMOVABLE: u32 = 2;
const GENERIC_READ_WRITE: u32 = 0xC000_0000;
const FILE_SHARE_READ_WRITE: u32 = 0x0000_0003;
const OPEN_EXISTING: u32 = 3;
const INVALID_HANDLE_VALUE: isize = -1;
// CTL_CODE(IOCTL_STORAGE_BASE=0x2D, 0x0202, METHOD_BUFFERED, FILE_READ_ACCESS)
const IOCTL_STORAGE_EJECT_MEDIA: u32 = 0x002D_0808;

#[link(name = "kernel32")]
extern "system" {
    fn GetLogicalDrives() -> u32;
    fn GetDriveTypeW(root_path_name: *const u16) -> u32;
    fn CreateFileW(
        file_name: *const u16,
        desired_access: u32,
        share_mode: u32,
        security_attributes: *mut std::ffi::c_void,
        creation_disposition: u32,
        flags_and_attributes: u32,
        template_file: isize,
    ) -> isize;
    fn FlushFileBuffers(handle: isize) -> BOOL;
    fn DeviceIoControl(
        handle: isize,
        io_control_code: u32,
        in_buffer: *mut std::ffi::c_void,
        in_buffer_size: u32,
        out_buffer: *mut std::ffi::c_void,
        out_buffer_size: u32,
        bytes_returned: *mut u32,
        overlapped: *mut std::ffi::c_void,
    ) -> BOOL;
}

fn drive_letter_for_bit(bit: u32) -> Option<char> {
    if (2..=25).contains(&bit) {
        Some((b'A' + bit as u8) as char)
    } else {
        None
    }
}

fn drive_root_path(letter: char) -> String {
    let mut path = String::with_capacity(3);
    path.push(letter);
    path.push(':');
    path.push(std::path::MAIN_SEPARATOR);
    path
}

/// Letters of removable volumes, e.g. `['E']`. USB hard disks that Windows
/// classifies as fixed drives are intentionally excluded.
pub fn removable_drive_letters() -> Vec<char> {
    let mask = unsafe { GetLogicalDrives() };
    (2..=25)
        .filter(|bit| mask & (1 << bit) != 0)
        .filter_map(drive_letter_for_bit)
        .filter(|letter| {
            let root = to_wide(&drive_root_path(*letter));
            unsafe { GetDriveTypeW(root.as_ptr()) == DRIVE_REMOVABLE }
        })
        .collect()
}

/// Flushes and ejects the first removable volume. This is deliberately
/// one-way: Windows has no supported "attach" call for a physical drive.
pub fn eject_removable_drive() -> serde_json::Value {
    let Some(letter) = removable_drive_letters().into_iter().next() else {
        return serde_json::json!({
            "ok": false,
            "supported": true,
            "kind": "usb",
            "isOn": false,
            "message": "No removable drive is connected"
        });
    };

    let path = to_wide(&format!("\\\\.\\{letter}:"));
    let handle = unsafe {
        CreateFileW(
            path.as_ptr(),
            GENERIC_READ_WRITE,
            FILE_SHARE_READ_WRITE,
            std::ptr::null_mut(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            0,
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return serde_json::json!({
            "ok": false,
            "supported": true,
            "kind": "usb",
            "letter": letter.to_string(),
            "isOn": true,
            "message": format!(
                "Windows could not open {letter}: for eject ({}); close files on the drive and try again",
                std::io::Error::last_os_error()
            )
        });
    }

    // A flush failure is not fatal by itself; the eject call below is the
    // authoritative check and reports open handles or write protection.
    unsafe {
        let _ = FlushFileBuffers(handle);
    }
    let mut returned = 0u32;
    let ejected = unsafe {
        DeviceIoControl(
            handle,
            IOCTL_STORAGE_EJECT_MEDIA,
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
            0,
            &mut returned,
            std::ptr::null_mut(),
        )
    } != 0;
    unsafe {
        CloseHandle(handle);
    }

    if ejected {
        serde_json::json!({
            "ok": true,
            "supported": true,
            "kind": "usb",
            "letter": letter.to_string(),
            "isOn": false,
            "message": format!("{letter}: can now be removed")
        })
    } else {
        serde_json::json!({
            "ok": false,
            "supported": true,
            "kind": "usb",
            "letter": letter.to_string(),
            "isOn": true,
            "message": format!(
                "Windows refused to eject {letter}: ({}); close open files and try again",
                std::io::Error::last_os_error()
            )
        })
    }
}

#[cfg(test)]
mod removable_drive_tests {
    use super::*;

    #[test]
    fn drive_letters_only_cover_a_to_z() {
        assert_eq!(drive_letter_for_bit(0), None);
        assert_eq!(drive_letter_for_bit(2), Some('C'));
        assert_eq!(drive_letter_for_bit(25), Some('Z'));
        assert_eq!(drive_letter_for_bit(26), None);
    }

    #[test]
    #[ignore = "live probe: lists drives on the current machine"]
    fn live_removable_drives() {
        println!("removable drives: {:?}", removable_drive_letters());
    }
}

#[cfg(test)]
mod appbar_geometry_tests {
    use super::*;

    #[test]
    fn top_dock_reserves_the_top_edge_with_the_window_rect() {
        let (edge, rect) = dock_appbar_geometry(-1920, 0, 1920, 64, true);
        assert_eq!(edge, ABE_TOP);
        assert_eq!(
            (rect.left, rect.top, rect.right, rect.bottom),
            (-1920, 0, 0, 64)
        );
    }

    #[test]
    fn bottom_dock_reserves_the_bottom_edge_with_the_window_rect() {
        let (edge, rect) = dock_appbar_geometry(1920, 1016, 1920, 64, false);
        assert_eq!(edge, ABE_BOTTOM);
        assert_eq!(
            (rect.left, rect.top, rect.right, rect.bottom),
            (1920, 1016, 3840, 1080)
        );
    }

    #[test]
    fn zero_or_negative_dock_size_is_rejected_before_shell_calls() {
        assert!(!set_dock_appbar(1, 0, 0, 0, 64, false));
        assert!(!set_dock_appbar(1, 0, 0, 1920, -1, false));
        assert!(!set_dock_appbar(0, 0, 0, 1920, 64, true));
    }
}
