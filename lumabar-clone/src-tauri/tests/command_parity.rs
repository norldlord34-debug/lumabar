//! Gate: every command the shipped frontend invokes must be routed by the backend.
//!
//! The webview calls the backend as `I(`name`, payload)`. `scripts/forensics/
//! command_parity.py` reports the same measurement; this test makes it part of
//! `cargo test` so a rebuild cannot silently drop a command.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// The main bundle is the largest `index-*.js`; its name changes on rebuild.
fn bundle_path() -> PathBuf {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../dist/assets");
    let mut best: Option<(u64, PathBuf)> = None;
    let entries = fs::read_dir(&assets)
        .unwrap_or_else(|err| panic!("cannot read {}: {err}", assets.display()));
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !(name.starts_with("index-") && name.ends_with(".js")) {
            continue;
        }
        let len = entry.metadata().map(|m| m.len()).unwrap_or(0);
        if best
            .as_ref()
            .map(|(current, _)| len > *current)
            .unwrap_or(true)
        {
            best = Some((len, path));
        }
    }
    best.expect("no index-*.js bundle under dist/assets").1
}

fn bundle_commands(source: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut rest = source;
    while let Some(pos) = rest.find("I(`") {
        rest = &rest[pos + 3..];
        let Some(end) = rest.find('`') else { break };
        let name = &rest[..end];
        if !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        {
            out.insert(name.to_string());
        }
    }
    out
}

/// Quoted lowercase identifiers on a match-arm line (or alternation chain).
fn quoted_slugs(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = source.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'"' {
            i += 1;
            continue;
        }
        let start = i + 1;
        let mut end = start;
        while end < bytes.len() && bytes[end] != b'"' {
            end += 1;
        }
        let word = &source[start..end];
        if !word.is_empty()
            && word
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        {
            out.push(word.to_string());
        }
        i = end + 1;
    }
    out
}

fn rust_handled(source: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();

    // Match arms: keep accumulating until the arm's `=>`, because an
    // alternation such as `"a" | "b"\n | "c" =>` spans several lines.
    let mut chunk = String::new();
    for line in source.lines() {
        chunk.push_str(line);
        chunk.push('\n');
        if line.contains("=>") {
            out.extend(quoted_slugs(&chunk));
            chunk.clear();
        }
    }

    // Raw IPC handlers in lib.rs compare `cmd == "name"` directly.
    let mut rest = source;
    while let Some(pos) = rest.find("cmd == \"") {
        rest = &rest[pos + 8..];
        if let Some(end) = rest.find('"') {
            out.insert(rest[..end].to_string());
        }
    }
    out
}

#[test]
fn every_frontend_command_has_a_handler() {
    let bundle = bundle_path();
    let js = fs::read_to_string(&bundle)
        .unwrap_or_else(|err| panic!("cannot read {}: {err}", bundle.display()));
    let commands = bundle_commands(&js);
    assert!(
        commands.len() >= 240,
        "unexpectedly few commands in {}: {}",
        bundle.display(),
        commands.len()
    );

    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut handled = BTreeSet::new();
    for file in ["src/commands.rs", "src/lib.rs"] {
        let source = fs::read_to_string(manifest.join(file))
            .unwrap_or_else(|err| panic!("cannot read {file}: {err}"));
        handled.extend(rust_handled(&source));
    }

    let missing: Vec<String> = commands
        .iter()
        .filter(|name| !handled.contains(*name))
        .cloned()
        .collect();

    assert!(
        missing.is_empty(),
        "the frontend invokes {} command(s) the backend does not route: {:?}",
        missing.len(),
        missing
    );
}
