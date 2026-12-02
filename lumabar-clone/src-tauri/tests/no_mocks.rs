//! Enforces the project's "no mock data" policy.
//!
//! Every entry below is a literal that used to fabricate a measurement, a
//! device or a credential. If one comes back, `cargo test` fails.

use std::fs;
use std::path::{Path, PathBuf};

/// (literal, why it is forbidden)
const FORBIDDEN: &[(&str, &str)] = &[
    (
        "S25 de Jhon",
        "invented Bluetooth device (and a personal name)",
    ),
    ("MX Master 3S", "invented Bluetooth device"),
    ("WH-1000XM5", "invented Bluetooth device"),
    ("lumabar-wifi-primary", "invented Wi-Fi network"),
    ("lumabar-wifi-guest", "invented Wi-Fi network"),
    ("00:11:22:33:44:55", "placeholder Bluetooth address"),
    ("fallback_stats", "invented LeetCode profile"),
    ("fallback_contributions", "invented GitHub contributions"),
    ("curated_fallback_search", "invented Unsplash photos"),
    ("get_fallback_ticker", "invented crypto prices"),
    ("fallback_rate", "invented FX rates"),
    ("unwrap_or(42.0)", "invented CPU temperature"),
    ("Nothing playing", "hardcoded media title"),
    ("luma_dev_code_fallback", "fake GitHub device code"),
    ("outlook_dev_code", "fake Microsoft device code"),
    ("MSFT-1234", "fake Microsoft user code"),
    ("datafast.io", "fake DataFast connection"),
    ("18450", "invented AI token count"),
    ("520000", "invented AI token count"),
    ("512_000_000_000", "invented 512 GB disk"),
];

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_rs_files(&path, out);
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                out.push(path);
            }
        }
    }
}

/// Test modules are allowed to mention old values in regression assertions.
fn strip_test_modules(source: &str) -> &str {
    match source.find("#[cfg(test)]") {
        Some(index) => &source[..index],
        None => source,
    }
}

#[test]
fn source_has_no_fabricated_data() {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    collect_rs_files(&src, &mut files);
    assert!(!files.is_empty(), "no source files found under {:?}", src);

    let mut violations = Vec::new();

    for file in files {
        let raw = fs::read_to_string(&file).unwrap_or_default();
        let source = strip_test_modules(&raw);
        for (literal, reason) in FORBIDDEN {
            if source.contains(literal) {
                violations.push(format!(
                    "{} contains {:?} ({})",
                    file.display(),
                    literal,
                    reason
                ));
            }
        }
    }

    assert!(
        violations.is_empty(),
        "fabricated data detected:\n{}",
        violations.join("\n")
    );
}

#[test]
fn no_credential_harvesting_calls() {
    // The original binary read other applications' credential stores. None of
    // these may ever appear in this codebase.
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    collect_rs_files(&src, &mut files);

    let banned = [
        "state.vscdb",
        "WorkosCursorSessionToken",
        "os_crypt",
        "SetWindowsHookEx",
        "WH_KEYBOARD_LL",
        "claude-code/2.0.0",
    ];

    let mut violations = Vec::new();
    for file in files {
        let raw = fs::read_to_string(&file).unwrap_or_default();
        let source = strip_test_modules(&raw);
        for needle in banned {
            if source.contains(needle) {
                violations.push(format!("{} contains {:?}", file.display(), needle));
            }
        }
    }

    assert!(
        violations.is_empty(),
        "credential-harvesting or key-hook code detected:\n{}",
        violations.join("\n")
    );
}
