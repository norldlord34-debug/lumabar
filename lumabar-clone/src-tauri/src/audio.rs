//! Real Windows Core Audio endpoint control (IAudioEndpointVolume).
//!
//! Replaces the previous implementation, which only sent volume-up/down
//! keystrokes and kept its own counter in settings, so the reported volume was
//! never the system's actual volume.
//!
//! Every public function returns `Option`/`bool` instead of inventing a value:
//! when there is no default render endpoint (no audio device, service stopped)
//! the caller must report "unavailable" rather than a made-up number.

use std::ffi::c_void;

type HRESULT = i32;
type BOOL = i32;

const CLSCTX_ALL: u32 = 0x17;
const COINIT_APARTMENTTHREADED: u32 = 0x2;
const RPC_E_CHANGED_MODE: HRESULT = 0x8001_0106u32 as i32;

const E_RENDER: u32 = 0; // EDataFlow::eRender
const E_CONSOLE: u32 = 0; // ERole::eConsole

#[repr(C)]
#[derive(Copy, Clone, PartialEq, Eq)]
struct GUID {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const CLSID_MMDEVICEENUMERATOR: GUID = GUID {
    data1: 0xBCDE0395,
    data2: 0xE52F,
    data3: 0x467C,
    data4: [0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E],
};

const IID_IMMDEVICEENUMERATOR: GUID = GUID {
    data1: 0xA95664D2,
    data2: 0x9614,
    data3: 0x4F35,
    data4: [0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6],
};

const IID_IAUDIOENDPOINTVOLUME: GUID = GUID {
    data1: 0x5CDF2C82,
    data2: 0x841E,
    data3: 0x4546,
    data4: [0x97, 0x22, 0x0C, 0xF7, 0x40, 0x78, 0x22, 0x9A],
};

const IID_IAUDIOSESSIONMANAGER2: GUID = GUID {
    data1: 0x77AA_99A0,
    data2: 0x1BD6,
    data3: 0x484F,
    data4: [0x8B, 0xC7, 0x2C, 0x65, 0x4C, 0x9A, 0x9B, 0x6F],
};

const IID_IAUDIOSESSIONCONTROL2: GUID = GUID {
    data1: 0xBFB7_FF88,
    data2: 0x7239,
    data3: 0x4FC9,
    data4: [0x8F, 0xA2, 0x07, 0xC9, 0x50, 0xBE, 0x9C, 0x6D],
};

const IID_ISIMPLEAUDIOVOLUME: GUID = GUID {
    data1: 0x87CE_5498,
    data2: 0x68D6,
    data3: 0x44E5,
    data4: [0x92, 0x15, 0x6D, 0xA4, 0x7E, 0xF8, 0x83, 0xD8],
};

/// Undocumented but stable since Windows 7: the only supported way to change
/// the system default playback device without opening the Sound control panel.
const CLSID_POLICYCONFIGCLIENT: GUID = GUID {
    data1: 0x870A_F99C,
    data2: 0x171D,
    data3: 0x4F9E,
    data4: [0xAF, 0x0D, 0xE6, 0x3D, 0xF4, 0x0C, 0x2B, 0xC9],
};

const IID_IPOLICYCONFIG: GUID = GUID {
    data1: 0xF867_9F50,
    data2: 0x850A,
    data3: 0x41CF,
    data4: [0x9C, 0x72, 0x43, 0x0F, 0x29, 0x02, 0x90, 0xC8],
};

const PKEY_DEVICE_FRIENDLY_NAME: GUID = GUID {
    data1: 0xA45C_254E,
    data2: 0xDF1C,
    data3: 0x4EFD,
    data4: [0x80, 0x20, 0x67, 0xD1, 0x46, 0xA8, 0x50, 0xE0],
};

const E_CAPTURE: u32 = 1; // EDataFlow::eCapture
const DEVICE_STATE_ACTIVE: u32 = 0x0000_0001;
const STGM_READ: u32 = 0;
const VT_LPWSTR: u16 = 31;

#[repr(C)]
struct PropertyKey {
    fmtid: GUID,
    pid: u32,
}

/// 24 bytes on x64, matching PROPVARIANT. Only `VT_LPWSTR` is read here.
#[repr(C)]
struct PropVariant {
    vt: u16,
    reserved1: u16,
    reserved2: u16,
    reserved3: u16,
    data: [usize; 2],
}

impl PropVariant {
    fn zeroed() -> Self {
        Self {
            vt: 0,
            reserved1: 0,
            reserved2: 0,
            reserved3: 0,
            data: [0; 2],
        }
    }
}

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(pv_reserved: *mut c_void, co_init: u32) -> HRESULT;
    fn CoUninitialize();
    fn CoCreateInstance(
        rclsid: *const GUID,
        punk_outer: *mut c_void,
        cls_context: u32,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> HRESULT;
    fn CoTaskMemFree(mem: *mut c_void);
    fn PropVariantClear(pvar: *mut PropVariant) -> HRESULT;
}

type FnRelease = unsafe extern "system" fn(*mut c_void) -> u32;
type FnGetDefaultAudioEndpoint =
    unsafe extern "system" fn(*mut c_void, u32, u32, *mut *mut c_void) -> HRESULT;
type FnActivate = unsafe extern "system" fn(
    *mut c_void,
    *const GUID,
    u32,
    *mut c_void,
    *mut *mut c_void,
) -> HRESULT;
type FnGetScalar = unsafe extern "system" fn(*mut c_void, *mut f32) -> HRESULT;
type FnSetScalar = unsafe extern "system" fn(*mut c_void, f32, *const GUID) -> HRESULT;
type FnGetMute = unsafe extern "system" fn(*mut c_void, *mut BOOL) -> HRESULT;
type FnSetMute = unsafe extern "system" fn(*mut c_void, BOOL, *const GUID) -> HRESULT;
type FnQueryInterface =
    unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
type FnGetString = unsafe extern "system" fn(*mut c_void, *mut *mut u16) -> HRESULT;
type FnGetPid = unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT;
type FnGetI32 = unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT;
type FnGetStore = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> HRESULT;
type FnGetValue = unsafe extern "system" fn(
    *mut c_void,
    *const PropertyKey,
    *mut PropVariant,
) -> HRESULT;
type FnGetSessionEnumerator =
    unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT;
type FnGetSession = unsafe extern "system" fn(*mut c_void, i32, *mut *mut c_void) -> HRESULT;
type FnSetDefaultEndpoint = unsafe extern "system" fn(*mut c_void, *const u16, u32) -> HRESULT;

/// Resolves a vtable slot: 0..2 are IUnknown, the rest follow interface order.
unsafe fn vt_entry(obj: *mut c_void, index: usize) -> *const c_void {
    if obj.is_null() {
        return std::ptr::null();
    }
    let vtbl = *(obj as *const *const *const c_void);
    if vtbl.is_null() {
        return std::ptr::null();
    }
    *vtbl.add(index)
}

unsafe fn release(obj: *mut c_void) {
    let release: FnRelease = std::mem::transmute(vt_entry(obj, 2));
    release(obj);
}

fn wide_to_string(raw: *const u16) -> String {
    if raw.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    unsafe {
        while *raw.add(len) != 0 {
            len += 1;
            if len > 32_768 {
                return String::new();
            }
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(raw, len))
    }
}

/// Runs `f` with COM initialized for the calling thread, then tears it down.
fn with_com<T>(f: impl FnOnce() -> Option<T>) -> Option<T> {
    unsafe {
        let hr = CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED);
        let owned = hr >= 0;
        if !owned && hr != RPC_E_CHANGED_MODE {
            return None;
        }
        let result = f();
        if owned {
            CoUninitialize();
        }
        result
    }
}

unsafe fn create_enumerator() -> Option<*mut c_void> {
    let mut enumerator: *mut c_void = std::ptr::null_mut();
    let hr = CoCreateInstance(
        &CLSID_MMDEVICEENUMERATOR,
        std::ptr::null_mut(),
        CLSCTX_ALL,
        &IID_IMMDEVICEENUMERATOR,
        &mut enumerator,
    );
    if hr < 0 || enumerator.is_null() {
        None
    } else {
        Some(enumerator)
    }
}

unsafe fn default_endpoint(enumerator: *mut c_void, flow: u32) -> Option<*mut c_void> {
    let get_endpoint = vt_entry(enumerator, 4);
    if get_endpoint.is_null() {
        return None;
    }
    let get_endpoint: FnGetDefaultAudioEndpoint = std::mem::transmute(get_endpoint);
    let mut device: *mut c_void = std::ptr::null_mut();
    if get_endpoint(enumerator, flow, E_CONSOLE, &mut device) < 0 || device.is_null() {
        None
    } else {
        Some(device)
    }
}

/// Runs `f` with a live IAudioEndpointVolume pointer for the default render
/// device, tearing down every COM resource afterwards.
fn with_endpoint_volume_flow<T>(flow: u32, f: impl FnOnce(*mut c_void) -> Option<T>) -> Option<T> {
    unsafe {
        let hr = CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED);
        // S_OK / S_FALSE -> we own the uninitialize. RPC_E_CHANGED_MODE -> the
        // thread is already initialized in another model; usable, but we must
        // not uninitialize it.
        let owned = hr >= 0;
        if !owned && hr != RPC_E_CHANGED_MODE {
            return None;
        }

        let result = (|| {
            let mut enumerator: *mut c_void = std::ptr::null_mut();
            let hr = CoCreateInstance(
                &CLSID_MMDEVICEENUMERATOR,
                std::ptr::null_mut(),
                CLSCTX_ALL,
                &IID_IMMDEVICEENUMERATOR,
                &mut enumerator,
            );
            if hr < 0 || enumerator.is_null() {
                return None;
            }

            let release_enumerator = vt_entry(enumerator, 2);
            if release_enumerator.is_null() {
                return None;
            }
            let release_enumerator: FnRelease = std::mem::transmute(release_enumerator);

            // IMMDeviceEnumerator::GetDefaultAudioEndpoint is vtable slot 4.
            let device = default_endpoint(enumerator, flow);
            release_enumerator(enumerator);
            let device = device?;

            let release_device = vt_entry(device, 2);
            let activate = vt_entry(device, 3);
            if release_device.is_null() || activate.is_null() {
                return None;
            }
            let release_device: FnRelease = std::mem::transmute(release_device);
            let activate: FnActivate = std::mem::transmute(activate);

            let mut volume: *mut c_void = std::ptr::null_mut();
            let hr = activate(
                device,
                &IID_IAUDIOENDPOINTVOLUME,
                CLSCTX_ALL,
                std::ptr::null_mut(),
                &mut volume,
            );
            release_device(device);

            if hr < 0 || volume.is_null() {
                return None;
            }

            let release_volume = vt_entry(volume, 2);
            let out = f(volume);
            if !release_volume.is_null() {
                let release_volume: FnRelease = std::mem::transmute(release_volume);
                release_volume(volume);
            }
            out
        })();

        if owned {
            CoUninitialize();
        }
        result
    }
}

fn with_endpoint_volume<T>(f: impl FnOnce(*mut c_void) -> Option<T>) -> Option<T> {
    with_endpoint_volume_flow(E_RENDER, f)
}

/// `(percent 0..=100, muted)` of the default render endpoint.
pub fn endpoint_state() -> Option<(u32, bool)> {
    with_endpoint_volume(|volume| unsafe {
        // IAudioEndpointVolume::GetMasterVolumeLevelScalar -> slot 9
        let get_scalar = vt_entry(volume, 9);
        // IAudioEndpointVolume::GetMute -> slot 15
        let get_mute = vt_entry(volume, 15);
        if get_scalar.is_null() || get_mute.is_null() {
            return None;
        }
        let get_scalar: FnGetScalar = std::mem::transmute(get_scalar);
        let get_mute: FnGetMute = std::mem::transmute(get_mute);

        let mut scalar: f32 = 0.0;
        if get_scalar(volume, &mut scalar) < 0 {
            return None;
        }
        let mut muted: BOOL = 0;
        if get_mute(volume, &mut muted) < 0 {
            return None;
        }
        let percent = (scalar.clamp(0.0, 1.0) * 100.0).round() as u32;
        Some((percent, muted != 0))
    })
}

/// Sets the endpoint master volume (0..=100). Returns whether it succeeded.
pub fn set_endpoint_percent(percent: u32) -> bool {
    let bounded = percent.min(100) as f32 / 100.0;
    with_endpoint_volume(|volume| unsafe {
        // IAudioEndpointVolume::SetMasterVolumeLevelScalar -> slot 7
        let set_scalar = vt_entry(volume, 7);
        if set_scalar.is_null() {
            return None;
        }
        let set_scalar: FnSetScalar = std::mem::transmute(set_scalar);
        Some(set_scalar(volume, bounded, std::ptr::null()) >= 0)
    })
    .unwrap_or(false)
}

/// Sets the endpoint mute state. Returns whether it succeeded.
pub fn set_endpoint_muted(muted: bool) -> bool {
    with_endpoint_volume(|volume| unsafe {
        // IAudioEndpointVolume::SetMute -> slot 14
        let set_mute = vt_entry(volume, 14);
        if set_mute.is_null() {
            return None;
        }
        let set_mute: FnSetMute = std::mem::transmute(set_mute);
        Some(set_mute(volume, if muted { 1 } else { 0 }, std::ptr::null()) >= 0)
    })
    .unwrap_or(false)
}

/// Flips the endpoint mute state and returns the resulting state.
pub fn toggle_endpoint_mute() -> Option<bool> {
    let (_, muted) = endpoint_state()?;
    let target = !muted;
    if set_endpoint_muted(target) {
        Some(target)
    } else {
        None
    }
}

/// Mute state of the default microphone (`eCapture` endpoint).
pub fn capture_muted() -> Option<bool> {
    with_endpoint_volume_flow(E_CAPTURE, |volume| unsafe {
        let get_mute = vt_entry(volume, 15);
        if get_mute.is_null() {
            return None;
        }
        let get_mute: FnGetMute = std::mem::transmute(get_mute);
        let mut muted: BOOL = 0;
        if get_mute(volume, &mut muted) < 0 {
            return None;
        }
        Some(muted != 0)
    })
}

/// Sets the default microphone's mute state. Returns whether it succeeded.
pub fn set_capture_muted(muted: bool) -> bool {
    with_endpoint_volume_flow(E_CAPTURE, |volume| unsafe {
        let set_mute = vt_entry(volume, 14);
        if set_mute.is_null() {
            return None;
        }
        let set_mute: FnSetMute = std::mem::transmute(set_mute);
        Some(set_mute(volume, if muted { 1 } else { 0 }, std::ptr::null()) >= 0)
    })
    .unwrap_or(false)
}

unsafe fn device_id(device: *mut c_void) -> Option<String> {
    // IMMDevice::GetId -> slot 5 (Activate 3, OpenPropertyStore 4).
    let get_id = vt_entry(device, 5);
    if get_id.is_null() {
        return None;
    }
    let get_id: FnGetString = std::mem::transmute(get_id);
    let mut raw: *mut u16 = std::ptr::null_mut();
    if get_id(device, &mut raw) < 0 || raw.is_null() {
        return None;
    }
    let id = wide_to_string(raw);
    CoTaskMemFree(raw.cast());
    if id.is_empty() {
        None
    } else {
        Some(id)
    }
}

unsafe fn device_friendly_name(device: *mut c_void) -> Option<String> {
    // IMMDevice::OpenPropertyStore -> slot 4.
    let open_store = vt_entry(device, 4);
    if open_store.is_null() {
        return None;
    }
    let open_store: FnGetStore = std::mem::transmute(open_store);
    let mut store: *mut c_void = std::ptr::null_mut();
    if open_store(device, STGM_READ, &mut store) < 0 || store.is_null() {
        return None;
    }

    // IPropertyStore::GetValue -> slot 5.
    let get_value = vt_entry(store, 5);
    let mut name = None;
    if !get_value.is_null() {
        let get_value: FnGetValue = std::mem::transmute(get_value);
        let key = PropertyKey {
            fmtid: PKEY_DEVICE_FRIENDLY_NAME,
            pid: 14,
        };
        let mut value = PropVariant::zeroed();
        if get_value(store, &key, &mut value) >= 0 {
            if value.vt == VT_LPWSTR && value.data[0] != 0 {
                name = Some(wide_to_string(value.data[0] as *const u16));
            }
            PropVariantClear(&mut value);
        }
    }

    release(store);
    name.filter(|n| !n.is_empty())
}

/// Every active playback endpoint, with the friendly name Windows shows and
/// which one is the current default.
pub fn list_output_devices() -> Vec<serde_json::Value> {
    with_com(|| unsafe {
        let enumerator = create_enumerator()?;
        let default_id = default_endpoint(enumerator, E_RENDER).and_then(|device| {
            let id = device_id(device);
            release(device);
            id
        });

        // IMMDeviceEnumerator::EnumAudioEndpoints -> slot 3.
        let enum_endpoints = vt_entry(enumerator, 3);
        if enum_endpoints.is_null() {
            release(enumerator);
            return Some(Vec::new());
        }
        let enum_endpoints: unsafe extern "system" fn(
            *mut c_void,
            u32,
            u32,
            *mut *mut c_void,
        ) -> HRESULT = std::mem::transmute(enum_endpoints);
        let mut collection: *mut c_void = std::ptr::null_mut();
        if enum_endpoints(enumerator, E_RENDER, DEVICE_STATE_ACTIVE, &mut collection) < 0
            || collection.is_null()
        {
            release(enumerator);
            return Some(Vec::new());
        }
        release(enumerator);

        let get_count = vt_entry(collection, 3);
        let get_item = vt_entry(collection, 4);
        if get_count.is_null() || get_item.is_null() {
            release(collection);
            return Some(Vec::new());
        }
        let get_count: FnGetI32 = std::mem::transmute(get_count);
        let get_item: FnGetSession = std::mem::transmute(get_item);

        let mut count = 0i32;
        let mut devices = Vec::new();
        if get_count(collection, &mut count) >= 0 {
            for index in 0..count {
                let mut device: *mut c_void = std::ptr::null_mut();
                if get_item(collection, index, &mut device) < 0 || device.is_null() {
                    continue;
                }
                if let Some(id) = device_id(device) {
                    let name = device_friendly_name(device).unwrap_or_else(|| id.clone());
                    let is_default = default_id.as_deref() == Some(id.as_str());
                    devices.push(serde_json::json!({
                        "id": id,
                        "name": name,
                        "isDefault": is_default,
                    }));
                }
                release(device);
            }
        }

        release(collection);
        Some(devices)
    })
    .unwrap_or_default()
}

/// Switches the default playback device for every role (console, multimedia,
/// communications), which is what the Windows Sound panel does.
pub fn set_default_output(id: &str) -> bool {
    if id.is_empty() {
        return false;
    }
    with_com(|| unsafe {
        let mut policy: *mut c_void = std::ptr::null_mut();
        if CoCreateInstance(
            &CLSID_POLICYCONFIGCLIENT,
            std::ptr::null_mut(),
            CLSCTX_ALL,
            &IID_IPOLICYCONFIG,
            &mut policy,
        ) < 0
            || policy.is_null()
        {
            return None;
        }

        // IPolicyConfig::SetDefaultEndpoint is slot 13 after IUnknown.
        let set_default = vt_entry(policy, 13);
        if set_default.is_null() {
            release(policy);
            return None;
        }
        let set_default: FnSetDefaultEndpoint = std::mem::transmute(set_default);
        let wide = crate::win32::to_wide(id);
        let mut ok = true;
        for role in [0u32, 1, 2] {
            if set_default(policy, wide.as_ptr(), role) < 0 {
                ok = false;
            }
        }
        release(policy);
        Some(ok)
    })
    .unwrap_or(false)
}

/// Opens the render device's session enumerator and runs `f` on it.
fn with_session_enumerator<T>(f: impl FnOnce(*mut c_void) -> T) -> Option<T> {
    with_com(|| unsafe {
        let enumerator = create_enumerator()?;
        let Some(device) = default_endpoint(enumerator, E_RENDER) else {
            release(enumerator);
            return None;
        };

        // IMMDevice::Activate -> slot 3.
        let activate = vt_entry(device, 3);
        let mut manager: *mut c_void = std::ptr::null_mut();
        let mut activated = false;
        if !activate.is_null() {
            let activate: FnActivate = std::mem::transmute(activate);
            activated = activate(
                device,
                &IID_IAUDIOSESSIONMANAGER2,
                CLSCTX_ALL,
                std::ptr::null_mut(),
                &mut manager,
            ) >= 0
                && !manager.is_null();
        }
        release(device);
        release(enumerator);
        if !activated {
            return None;
        }

        // IAudioSessionManager2::GetSessionEnumerator -> slot 5.
        let get_enumerator = vt_entry(manager, 5);
        let mut sessions: *mut c_void = std::ptr::null_mut();
        let mut opened = false;
        if !get_enumerator.is_null() {
            let get_enumerator: FnGetSessionEnumerator = std::mem::transmute(get_enumerator);
            opened = get_enumerator(manager, &mut sessions) >= 0 && !sessions.is_null();
        }
        release(manager);
        if !opened {
            return None;
        }

        let out = f(sessions);
        release(sessions);
        Some(out)
    })
}

unsafe fn session_identifier(control: *mut c_void) -> Option<String> {
    // IAudioSessionControl2::GetSessionIdentifier -> slot 12.
    let get_id = vt_entry(control, 12);
    if get_id.is_null() {
        return None;
    }
    let get_id: FnGetString = std::mem::transmute(get_id);
    let mut raw: *mut u16 = std::ptr::null_mut();
    if get_id(control, &mut raw) < 0 || raw.is_null() {
        return None;
    }
    let id = wide_to_string(raw);
    CoTaskMemFree(raw.cast());
    if id.is_empty() {
        None
    } else {
        Some(id)
    }
}

unsafe fn session_pid(control: *mut c_void) -> Option<u32> {
    // IAudioSessionControl2::GetProcessId -> slot 14.
    let get_pid = vt_entry(control, 14);
    if get_pid.is_null() {
        return None;
    }
    let get_pid: FnGetPid = std::mem::transmute(get_pid);
    let mut pid = 0u32;
    if get_pid(control, &mut pid) < 0 {
        None
    } else {
        Some(pid)
    }
}

/// Per-application audio sessions on the default playback device, with their
/// real volume and mute state. Expired sessions are skipped.
pub fn list_sessions() -> Vec<serde_json::Value> {
    with_session_enumerator(|sessions| unsafe {
        let mut out = Vec::new();
        let get_count = vt_entry(sessions, 3);
        let get_session = vt_entry(sessions, 4);
        if get_count.is_null() || get_session.is_null() {
            return out;
        }
        let get_count: FnGetI32 = std::mem::transmute(get_count);
        let get_session: FnGetSession = std::mem::transmute(get_session);

        let mut count = 0i32;
        if get_count(sessions, &mut count) < 0 {
            return out;
        }

        let mut seen = std::collections::HashSet::new();
        for index in 0..count {
            let mut control: *mut c_void = std::ptr::null_mut();
            if get_session(sessions, index, &mut control) < 0 || control.is_null() {
                continue;
            }

            // IAudioSessionControl::GetState -> slot 3; 2 = Expired.
            let get_state = vt_entry(control, 3);
            let mut state = 0i32;
            let expired = !get_state.is_null()
                && {
                    let get_state: FnGetI32 = std::mem::transmute(get_state);
                    get_state(control, &mut state) >= 0 && state == 2
                };
            if expired {
                release(control);
                continue;
            }

            // The enum returns IAudioSessionControl; the object also implements
            // Control2, which exposes the identifier and process id.
            let query = vt_entry(control, 0);
            let mut control2: *mut c_void = std::ptr::null_mut();
            if !query.is_null() {
                let query: FnQueryInterface = std::mem::transmute(query);
                if query(control, &IID_IAUDIOSESSIONCONTROL2, &mut control2) < 0 {
                    control2 = std::ptr::null_mut();
                }
            }
            // Without Control2 the identifier/pid slots are not callable.
            if control2.is_null() {
                release(control);
                continue;
            }
            let source = control2;

            let mut simple: *mut c_void = std::ptr::null_mut();
            if !query.is_null() {
                let query: FnQueryInterface = std::mem::transmute(query);
                query(source, &IID_ISIMPLEAUDIOVOLUME, &mut simple);
            }

            if !simple.is_null() {
                let get_volume = vt_entry(simple, 4);
                let get_mute = vt_entry(simple, 6);
                if !get_volume.is_null() && !get_mute.is_null() {
                    let get_volume: FnGetScalar = std::mem::transmute(get_volume);
                    let get_mute: FnGetMute = std::mem::transmute(get_mute);
                    let mut scalar = 1.0f32;
                    let mut muted: BOOL = 0;
                    if get_volume(simple, &mut scalar) >= 0 && get_mute(simple, &mut muted) >= 0 {
                        let pid = session_pid(source).unwrap_or(0);
                        let id = session_identifier(source)
                            .unwrap_or_else(|| format!("pid:{pid}"));
                        if seen.insert(id.clone()) {
                            let name = crate::system::process_image_stem(pid)
                                .unwrap_or_else(|| "System Sounds".to_string());
                            out.push(serde_json::json!({
                                "id": id,
                                "name": name,
                                "volumePercent": (scalar.clamp(0.0, 1.0) * 100.0).round() as u32,
                                "muted": muted != 0,
                                "iconDataUrl": serde_json::Value::Null,
                            }));
                        }
                    }
                }
                release(simple);
            }

            if !control2.is_null() {
                release(control2);
            }
            release(control);
        }

        out
    })
    .unwrap_or_default()
}

/// Changes one application's volume and/or mute state. `None` leaves that
/// property untouched, which is what the UI sends for the other field.
pub fn set_session_volume(
    id: &str,
    volume_percent: Option<u32>,
    muted: Option<bool>,
) -> bool {
    if id.is_empty() {
        return false;
    }
    with_session_enumerator(|sessions| unsafe {
        let get_count = vt_entry(sessions, 3);
        let get_session = vt_entry(sessions, 4);
        if get_count.is_null() || get_session.is_null() {
            return false;
        }
        let get_count: FnGetI32 = std::mem::transmute(get_count);
        let get_session: FnGetSession = std::mem::transmute(get_session);

        let mut count = 0i32;
        if get_count(sessions, &mut count) < 0 {
            return false;
        }

        for index in 0..count {
            let mut control: *mut c_void = std::ptr::null_mut();
            if get_session(sessions, index, &mut control) < 0 || control.is_null() {
                continue;
            }

            let query = vt_entry(control, 0);
            let mut control2: *mut c_void = std::ptr::null_mut();
            if !query.is_null() {
                let query: FnQueryInterface = std::mem::transmute(query);
                if query(control, &IID_IAUDIOSESSIONCONTROL2, &mut control2) < 0 {
                    control2 = std::ptr::null_mut();
                }
            }
            let matches = !control2.is_null()
                && session_identifier(control2).as_deref() == Some(id);

            let mut applied = false;
            if matches {
                let mut simple: *mut c_void = std::ptr::null_mut();
                if !query.is_null() && !control2.is_null() {
                    let query: FnQueryInterface = std::mem::transmute(query);
                    query(control2, &IID_ISIMPLEAUDIOVOLUME, &mut simple);
                }
                if !simple.is_null() {
                    if let Some(percent) = volume_percent {
                        let set_volume = vt_entry(simple, 3);
                        if !set_volume.is_null() {
                            let set_volume: FnSetScalar = std::mem::transmute(set_volume);
                            let scalar = percent.min(100) as f32 / 100.0;
                            applied = set_volume(simple, scalar, std::ptr::null()) >= 0;
                        }
                    }
                    if let Some(mute) = muted {
                        let set_mute = vt_entry(simple, 5);
                        if !set_mute.is_null() {
                            let set_mute: FnSetMute = std::mem::transmute(set_mute);
                            applied = set_mute(
                                simple,
                                if mute { 1 } else { 0 },
                                std::ptr::null(),
                            ) >= 0;
                        }
                    }
                    release(simple);
                }
            }

            if !control2.is_null() {
                release(control2);
            }
            release(control);

            if matches {
                return applied;
            }
        }

        false
    })
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vt_entry_null_is_safe() {
        assert!(unsafe { vt_entry(std::ptr::null_mut(), 9) }.is_null());
    }

    #[test]
    fn test_endpoint_state_is_consistent() {
        // A machine without an audio endpoint must report None, never a
        // fabricated volume.
        if let Some((percent, _muted)) = endpoint_state() {
            assert!(percent <= 100);
            assert!(set_endpoint_percent(percent));
            let after = endpoint_state().expect("endpoint disappeared mid-test");
            assert_eq!(after.0, percent);
        }
    }

    #[test]
    fn test_set_percent_reports_failure_without_endpoint() {
        // Purely contractual: the return value must reflect the real result.
        let before = endpoint_state();
        if before.is_none() {
            assert!(!set_endpoint_percent(50));
        }
    }

    #[test]
    fn output_devices_are_real_or_empty() {
        let devices = list_output_devices();
        assert_eq!(
            devices.iter().filter(|d| d["isDefault"] == true).count(),
            usize::from(!devices.is_empty()),
            "exactly one active output must be the default"
        );
        for device in devices {
            assert!(device["id"].as_str().is_some_and(|id| !id.is_empty()));
            assert!(device["name"].as_str().is_some_and(|name| !name.is_empty()));
            assert!(device["isDefault"].is_boolean());
        }
    }

    #[test]
    fn sessions_report_real_ranges() {
        for session in list_sessions() {
            assert!(session["id"].as_str().is_some_and(|id| !id.is_empty()));
            assert!(session["name"].as_str().is_some_and(|name| !name.is_empty()));
            assert!(session["volumePercent"].as_u64().unwrap() <= 100);
            assert!(session["muted"].is_boolean());
        }
    }

    #[test]
    fn microphone_state_is_a_real_reading() {
        if let Some(muted) = capture_muted() {
            assert_eq!(set_capture_muted(muted), true);
            assert_eq!(capture_muted(), Some(muted));
        } else {
            assert!(!set_capture_muted(false));
        }
    }

    #[test]
    fn switching_to_the_current_default_succeeds() {
        // Selecting the device that is already default must be a no-op that
        // IPolicyConfig accepts, without changing the user's output.
        if let Some(default) = list_output_devices()
            .iter()
            .find(|device| device["isDefault"] == true)
        {
            let id = default["id"].as_str().expect("default device id");
            assert!(set_default_output(id), "IPolicyConfig rejected the current default");
            assert!(list_output_devices()
                .iter()
                .any(|device| device["id"] == id && device["isDefault"] == true));
        }
    }

    #[test]
    fn session_volume_accepts_the_current_value() {
        // Writing the existing level back verifies ISimpleAudioVolume without
        // altering what the user hears.
        if let Some(session) = list_sessions().first() {
            let id = session["id"].as_str().expect("session id");
            let volume = session["volumePercent"].as_u64().expect("volume") as u32;
            assert!(set_session_volume(id, Some(volume), None));
        }
    }
}
