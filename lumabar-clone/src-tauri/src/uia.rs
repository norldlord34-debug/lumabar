//! Shared UI Automation reader.
//!
//! Windows exposes the taskbar and WhatsApp's WinUI tree through UI
//! Automation. This module only reads: it creates `IUIAutomation`, walks
//! descendants of a window, and returns the properties the widgets need.
//! When the API is unavailable every caller returns an explicit empty state,
//! never a guessed value.

use windows::core::{BOOL, BSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, TreeScope_Descendants,
};
use windows::Win32::UI::WindowsAndMessaging::{EnumChildWindows, GetClassNameW};

pub struct ElementInfo {
    pub name: String,
    pub class_name: String,
    pub automation_id: String,
    pub item_status: String,
    pub help_text: String,
    pub control_type: i32,
    pub hwnd: isize,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

pub struct LightInfo {
    pub name: String,
    pub item_status: String,
    pub hwnd: isize,
}

pub struct BadgeInfo {
    pub name: String,
    pub item_status: String,
    pub automation_id: String,
    pub class_name: String,
    pub hwnd: isize,
}

pub struct ChildWindow {
    pub hwnd: isize,
    pub class_name: String,
}

unsafe extern "system" fn child_window_callback(
    hwnd: HWND,
    lparam: windows::Win32::Foundation::LPARAM,
) -> BOOL {
    let windows = &mut *(lparam.0 as *mut Vec<ChildWindow>);
    let mut buffer = [0u16; 256];
    let length = unsafe { GetClassNameW(hwnd, &mut buffer) };
    let class_name = if length > 0 {
        String::from_utf16_lossy(&buffer[..length as usize])
    } else {
        String::new()
    };
    windows.push(ChildWindow {
        hwnd: hwnd.0 as isize,
        class_name,
    });
    BOOL::from(true)
}

/// Every descendant window of `parent`, including XAML islands. The taskbar's
/// UIA content on Windows 11 lives under these child windows, not directly
/// under `Shell_TrayWnd`.
pub fn child_windows(parent: isize) -> Vec<ChildWindow> {
    let mut windows = Vec::new();
    unsafe {
        let _ = EnumChildWindows(
            Some(HWND(parent as *mut _)),
            Some(child_window_callback),
            windows::Win32::Foundation::LPARAM(&mut windows as *mut _ as isize),
        );
    }
    windows
}

/// Creates the UIA client for this thread. `CoInitializeEx` is idempotent
/// enough for our purposes: an already-initialized thread returns S_FALSE or
/// RPC_E_CHANGED_MODE, which we ignore because an STA/Tauri thread can still
/// use the client.
pub fn automation() -> Option<IUIAutomation> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL).ok()
    }
}

pub fn element_from_handle(
    automation: &IUIAutomation,
    hwnd: isize,
) -> Option<IUIAutomationElement> {
    if hwnd == 0 {
        return None;
    }
    unsafe { automation.ElementFromHandle(HWND(hwnd as *mut _)).ok() }
}

fn bstr(value: windows::core::Result<BSTR>) -> String {
    value
        .map(|value| value.to_string())
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// Every descendant in the UIA tree of `root`. Errors on a single element are
/// skipped so one broken peer does not hide the rest of the window.
pub fn descendants(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
) -> Vec<IUIAutomationElement> {
    unsafe {
        let Ok(condition) = automation.CreateTrueCondition() else {
            return Vec::new();
        };
        let Ok(array) = root.FindAll(TreeScope_Descendants, &condition) else {
            return Vec::new();
        };
        let Ok(length) = array.Length() else {
            return Vec::new();
        };
        (0..length)
            .filter_map(|index| array.GetElement(index).ok())
            .collect()
    }
}

pub fn info(element: &IUIAutomationElement) -> ElementInfo {
    unsafe {
        let name = bstr(element.CurrentName());
        let class_name = bstr(element.CurrentClassName());
        let automation_id = bstr(element.CurrentAutomationId());
        let item_status = bstr(element.CurrentItemStatus());
        let help_text = bstr(element.CurrentHelpText());
        let control_type = element
            .CurrentControlType()
            .map(|value| value.0)
            .unwrap_or(0);
        let hwnd = element
            .CurrentNativeWindowHandle()
            .map(|value| value.0 as isize)
            .unwrap_or(0);
        let (left, top, width, height) = element
            .CurrentBoundingRectangle()
            .map(|rect| {
                (
                    rect.left,
                    rect.top,
                    rect.right.saturating_sub(rect.left),
                    rect.bottom.saturating_sub(rect.top),
                )
            })
            .unwrap_or((0, 0, 0, 0));

        ElementInfo {
            name,
            class_name,
            automation_id,
            item_status,
            help_text,
            control_type,
            hwnd,
            left,
            top,
            width,
            height,
        }
    }
}

/// The three properties the taskbar badge scan needs. Reading only these keeps
/// a poll of the whole taskbar from making a dozen COM calls per element.
pub fn light_info(element: &IUIAutomationElement) -> LightInfo {
    unsafe {
        let hwnd = element
            .CurrentNativeWindowHandle()
            .map(|value| value.0 as isize)
            .unwrap_or(0);
        if hwnd == 0 {
            return LightInfo {
                name: String::new(),
                item_status: String::new(),
                hwnd,
            };
        }
        let name = bstr(element.CurrentName());
        let item_status = bstr(element.CurrentItemStatus());
        LightInfo {
            name,
            item_status,
            hwnd,
        }
    }
}

pub fn badge_info(element: &IUIAutomationElement) -> BadgeInfo {
    unsafe {
        BadgeInfo {
            name: bstr(element.CurrentName()),
            item_status: bstr(element.CurrentItemStatus()),
            automation_id: bstr(element.CurrentAutomationId()),
            class_name: bstr(element.CurrentClassName()),
            hwnd: element
                .CurrentNativeWindowHandle()
                .map(|value| value.0 as isize)
                .unwrap_or(0),
        }
    }
}

/// First non-empty value among the fields Windows puts user-visible text in.
pub fn text_of(info: &ElementInfo) -> Option<&str> {
    [&info.name, &info.item_status, &info.help_text]
        .into_iter()
        .map(String::as_str)
        .find(|value| !value.is_empty())
}
