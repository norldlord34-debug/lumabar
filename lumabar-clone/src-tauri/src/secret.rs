//! User-scoped DPAPI helpers used to protect **this application's own**
//! settings file.
//!
//! This is the legitimate direction of DPAPI: the current user protects data
//! that belongs to them. The original binary did the opposite — it decrypted
//! *other applications'* credential stores. Nothing here reads another app's
//! files.

use std::ffi::c_void;

#[repr(C)]
struct DataBlob {
    cb_data: u32,
    pb_data: *mut u8,
}

const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

#[link(name = "crypt32")]
extern "system" {
    fn CryptProtectData(
        data_in: *const DataBlob,
        data_descr: *const u16,
        optional_entropy: *const DataBlob,
        reserved: *mut c_void,
        prompt_struct: *mut c_void,
        flags: u32,
        data_out: *mut DataBlob,
    ) -> i32;

    fn CryptUnprotectData(
        data_in: *const DataBlob,
        data_descr: *mut *mut u16,
        optional_entropy: *const DataBlob,
        reserved: *mut c_void,
        prompt_struct: *mut c_void,
        flags: u32,
        data_out: *mut DataBlob,
    ) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn LocalFree(mem: *mut c_void) -> *mut c_void;
}

fn blob_from(bytes: &[u8]) -> DataBlob {
    DataBlob {
        cb_data: bytes.len() as u32,
        pb_data: bytes.as_ptr() as *mut u8,
    }
}

unsafe fn take_output(out: DataBlob) -> Option<Vec<u8>> {
    if out.pb_data.is_null() || out.cb_data == 0 {
        return None;
    }
    let slice = std::slice::from_raw_parts(out.pb_data, out.cb_data as usize);
    let owned = slice.to_vec();
    LocalFree(out.pb_data as *mut c_void);
    Some(owned)
}

/// Encrypts `plaintext` for the current Windows user.
pub fn protect(plaintext: &[u8]) -> Option<Vec<u8>> {
    if plaintext.is_empty() {
        return None;
    }
    unsafe {
        let input = blob_from(plaintext);
        let mut output = DataBlob {
            cb_data: 0,
            pb_data: std::ptr::null_mut(),
        };
        let ok = CryptProtectData(
            &input,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        );
        if ok == 0 {
            return None;
        }
        take_output(output)
    }
}

/// Decrypts a blob produced by [`protect`] for the current Windows user.
pub fn unprotect(ciphertext: &[u8]) -> Option<Vec<u8>> {
    if ciphertext.is_empty() {
        return None;
    }
    unsafe {
        let input = blob_from(ciphertext);
        let mut output = DataBlob {
            cb_data: 0,
            pb_data: std::ptr::null_mut(),
        };
        let mut description: *mut u16 = std::ptr::null_mut();
        let ok = CryptUnprotectData(
            &input,
            &mut description,
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        );
        if !description.is_null() {
            LocalFree(description as *mut c_void);
        }
        if ok == 0 {
            return None;
        }
        take_output(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        let secret = b"{\"github_token\":\"ghp_example\"}";
        let protected = protect(secret).expect("DPAPI protect failed");
        assert_ne!(protected.as_slice(), secret.as_slice());
        let restored = unprotect(&protected).expect("DPAPI unprotect failed");
        assert_eq!(restored.as_slice(), secret.as_slice());
    }

    #[test]
    fn test_garbage_is_rejected() {
        assert!(unprotect(b"not-a-dpapi-blob").is_none());
        assert!(unprotect(b"").is_none());
    }
}
