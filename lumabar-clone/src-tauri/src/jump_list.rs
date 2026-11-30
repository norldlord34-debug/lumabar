//! Jump lists through `IApplicationDocumentLists`.
//!
//! Windows keeps the automatically generated Recent and Frequent categories of
//! a jump list. The Shell exposes exactly those two categories through
//! `CLSID_ApplicationDocumentLists`; user-pinned entries are deliberately not
//! retrievable. The widget receives its existing contract:
//! `{ categories: [{ title, items: [{ title, icon, separatorBefore, target, args }] }] }`.
//! No AppUserModelID means no category list, and an empty list is returned
//! rather than a fabricated recent file.

use base64::Engine as _;
use serde_json::{json, Value};
use windows::core::{GUID, HSTRING};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::Win32::UI::Shell::Common::IObjectArray;
use windows::Win32::UI::Shell::{
    IApplicationDocumentLists, IShellItem, ADLT_FREQUENT, ADLT_RECENT, APPDOCLISTTYPE,
    SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY,
};

use crate::win32;

const CLSID_APPLICATION_DOCUMENT_LISTS: GUID = GUID {
    data1: 0x86be_c222,
    data2: 0x30f2,
    data3: 0x47e0,
    data4: [0x9f, 0x25, 0x60, 0xd1, 0x1c, 0xd7, 0x5c, 0x28],
};

const MAX_PER_CATEGORY: u32 = 20;

struct JumpItem {
    title: String,
    target: Option<String>,
    icon: Option<String>,
}

fn app_ids(payload: &Value) -> Vec<String> {
    let mut ids: Vec<String> = payload
        .get("appIds")
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    ids.dedup();
    ids
}

fn collect(list: &IApplicationDocumentLists, kind: APPDOCLISTTYPE) -> Vec<JumpItem> {
    let Ok(array) = (unsafe { list.GetList::<IObjectArray>(kind, MAX_PER_CATEGORY) }) else {
        return Vec::new();
    };
    let Ok(count) = (unsafe { array.GetCount() }) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for index in 0..count.min(MAX_PER_CATEGORY) {
        let Ok(item) = (unsafe { array.GetAt::<IShellItem>(index) }) else {
            continue;
        };
        let normal = unsafe { item.GetDisplayName(SIGDN_NORMALDISPLAY) }
            .ok()
            .and_then(|value| unsafe { value.to_string().ok() });
        let path = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }
            .ok()
            .and_then(|value| unsafe { value.to_string().ok() });
        let title = normal
            .clone()
            .or_else(|| path.as_deref().map(file_name))
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let icon = path
            .as_deref()
            .and_then(win32::get_file_icon_png)
            .map(|png| {
                let encoded = base64::engine::general_purpose::STANDARD.encode(png);
                format!("data:image/png;base64,{}", encoded)
            });
        items.push(JumpItem {
            title,
            target: path.or(normal),
            icon,
        });
    }
    items
}

fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/'])
        .next()
        .unwrap_or(path)
        .to_string()
}

fn category(title: &str, items: Vec<JumpItem>) -> Option<Value> {
    if items.is_empty() {
        return None;
    }
    Some(json!({
        "title": title,
        "items": items
            .into_iter()
            .map(|item| json!({
                "title": item.title,
                "icon": item.icon,
                "separatorBefore": false,
                "target": item.target,
                "args": Value::Null,
            }))
            .collect::<Vec<_>>(),
    }))
}

fn empty(reason: &str) -> Value {
    json!({
        "categories": [],
        "state": "unavailable",
        "reason": reason,
    })
}

pub fn list(payload: &Value) -> Value {
    let ids = app_ids(payload);
    if ids.is_empty() {
        return json!({
            "categories": [],
            "state": "not_configured",
            "reason": "the app has no AppUserModelID",
        });
    }

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let lists: IApplicationDocumentLists =
        match unsafe { CoCreateInstance(&CLSID_APPLICATION_DOCUMENT_LISTS, None, CLSCTX_ALL) } {
            Ok(value) => value,
            Err(error) => return empty(&error.to_string()),
        };

    for id in &ids {
        let app_id = HSTRING::from(id);
        if let Err(error) = unsafe { lists.SetAppID(&app_id) } {
            return empty(&error.to_string());
        }
        let recent = collect(&lists, ADLT_RECENT);
        let frequent = collect(&lists, ADLT_FREQUENT);

        let mut seen: Vec<String> = recent
            .iter()
            .filter_map(|item| item.target.clone().or_else(|| Some(item.title.clone())))
            .collect();
        let frequent: Vec<JumpItem> = frequent
            .into_iter()
            .filter(|item| {
                let key = item.target.clone().unwrap_or_else(|| item.title.clone());
                if seen.contains(&key) {
                    false
                } else {
                    seen.push(key);
                    true
                }
            })
            .collect();

        let categories: Vec<Value> = [
            category("Recent", recent),
            category("Frequent", frequent),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !categories.is_empty() {
            return json!({ "categories": categories });
        }
    }

    json!({ "categories": [] })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_deduplicates_app_ids() {
        let payload = json!({
            "appIds": ["A", "A", " ", "B"],
            "exe": "C:\\Apps\\thing.exe",
        });
        assert_eq!(app_ids(&payload), vec!["A".to_string(), "B".to_string()]);
    }

    #[test]
    fn no_app_id_is_an_explicit_empty_list() {
        let value = list(&json!({ "exe": "C:\\Apps\\thing.exe" }));
        assert_eq!(value["categories"].as_array().map(Vec::len), Some(0));
        assert_eq!(value["state"], "not_configured");
    }

    #[test]
    fn empty_categories_are_omitted() {
        assert!(category("Recent", Vec::new()).is_none());
        let value = category(
            "Recent",
            vec![JumpItem {
                title: "notes.txt".to_string(),
                target: Some("C:\\notes.txt".to_string()),
                icon: None,
            }],
        )
        .expect("category");
        assert_eq!(value["title"], "Recent");
        assert_eq!(value["items"][0]["title"], "notes.txt");
        assert_eq!(value["items"][0]["separatorBefore"], false);
    }

    #[test]
    fn extracts_a_file_name_from_a_shell_path() {
        assert_eq!(file_name("C:\\Users\\me\\notes.txt"), "notes.txt");
    }

    /// Live probe: only runs with `cargo test -- --ignored` and prints whatever
    /// the Shell returns for this machine. It is not an assertion because the
    /// Recent list is per-user and may be empty.
    #[test]
    #[ignore]
    fn live_jump_list_for_calculator() {
        let value = list(&json!({
            "appIds": ["Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"]
        }));
        println!("jump_list = {value}");
    }

    /// Reports the COM result itself so an empty Recent category can be told
    /// apart from a failed `GetList` call.
    #[test]
    #[ignore]
    fn live_jump_list_com_probe() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let lists: windows::core::Result<IApplicationDocumentLists> = unsafe {
            CoCreateInstance(&CLSID_APPLICATION_DOCUMENT_LISTS, None, CLSCTX_ALL)
        };
        let lists = match lists {
            Ok(value) => value,
            Err(error) => {
                println!("CoCreateInstance failed: {error}");
                return;
            }
        };
        let app_id = HSTRING::from("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App");
        if let Err(error) = unsafe { lists.SetAppID(&app_id) } {
            println!("SetAppID failed: {error}");
            return;
        }
        for (label, kind) in [("recent", ADLT_RECENT), ("frequent", ADLT_FREQUENT)] {
            let array: windows::core::Result<IObjectArray> =
                unsafe { lists.GetList::<IObjectArray>(kind, 20) };
            match array.and_then(|array| unsafe { array.GetCount() }) {
                Ok(count) => println!("{label}: {count} items"),
                Err(error) => println!("{label} failed: {error}"),
            }
        }
    }
}
