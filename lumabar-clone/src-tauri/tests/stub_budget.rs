//! Gate: the silent-empty budget is exact (plan F1).
//!
//! A query arm that answers `serde_json::json!([])` or
//! `serde_json::Value::Null` cannot tell a widget "there is nothing" from "this
//! is not implemented". `scripts/forensics/stub-budget.json` is the declared
//! list of commands still doing that; this test recomputes it from
//! `src/commands.rs` and fails when the two differ, in either direction:
//!
//! * a new silent arm means a widget now lies by omission;
//! * an arm that was fixed but is still listed means the budget overstates the
//!   remaining work.
//!
//! After fixing a stub, regenerate the file with
//! `python scripts/forensics/stub_report.py --write-budget`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Quoted lowercase identifiers on the left of an arm's `=>`.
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

fn compact(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

fn literal(body: &str) -> Option<&'static str> {
    match body {
        "serde_json::json!([])" => Some("[]"),
        "serde_json::Value::Null" => Some("null"),
        _ => None,
    }
}

/// A match pattern made only of quoted slugs and `|`: `"a" | "b"`, `| "c"`.
/// JSON object keys and nested `None =>` arms do not survive this shape.
fn is_pattern(fragment: &str) -> bool {
    let mut rest = fragment;
    if let Some(stripped) = rest.strip_prefix('|') {
        rest = stripped;
    }
    let bytes = rest.as_bytes();
    let mut i = 0;
    let mut expect_slug = true;
    while i < bytes.len() {
        match bytes[i] {
            b'"' if expect_slug => {
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i] != b'"' {
                    let c = bytes[i];
                    if !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_') {
                        return false;
                    }
                    i += 1;
                }
                if i == start || i >= bytes.len() {
                    return false;
                }
                i += 1;
                expect_slug = false;
            }
            b'|' if !expect_slug => {
                expect_slug = true;
                i += 1;
            }
            b'|' => i += 1,
            _ => return false,
        }
    }
    !expect_slug || rest.ends_with('|')
}

/// command -> the literal empty its arm returns.
fn silent_stubs(source: &str) -> BTreeMap<String, &'static str> {
    let mut out = BTreeMap::new();
    // Pattern fragments of an alternation whose `=>` is on a later line.
    let mut pending = String::new();
    let lines: Vec<&str> = source.lines().collect();
    for (index, line) in lines.iter().enumerate() {
        let line = *line;
        if !line.contains("=>") {
            let fragment = compact(line);
            if !fragment.is_empty() && is_pattern(&fragment) {
                pending.push_str(line);
                pending.push('\n');
            } else {
                pending.clear();
            }
            continue;
        }

        let (head, tail) = line.split_once("=>").unwrap();
        let candidate = format!("{pending}{head}");
        pending.clear();
        let body = compact(tail.split("//").next().unwrap_or(tail));
        let body = body.trim_end_matches(',');
        // rustfmt expands `=> { literal }` into three lines. Look through the
        // short block so the gate still sees that arm.
        let body = if body == "{" {
            lines
                .iter()
                .skip(index + 1)
                .take(3)
                .map(|look| compact(look.split("//").next().unwrap_or(look)))
                .find(|inner| literal(inner.trim_end_matches(',')).is_some())
                .map(|inner| inner.trim_end_matches(',').to_string())
                .unwrap_or_default()
        } else {
            body.to_string()
        };
        let Some(literal) = literal(&body) else {
            continue;
        };
        if !is_pattern(&compact(&candidate)) {
            continue;
        }
        for name in quoted_slugs(&candidate) {
            out.insert(name, literal);
        }
    }
    out
}

fn budget_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/forensics/stub-budget.json")
}

fn declared_budget() -> BTreeSet<String> {
    let path = budget_path();
    let raw = fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("cannot read {}: {err}", path.display()));
    let json: serde_json::Value = serde_json::from_str(&raw)
        .unwrap_or_else(|err| panic!("{} is not valid JSON: {err}", path.display()));
    json.get("allowed")
        .and_then(|value| value.as_array())
        .unwrap_or_else(|| panic!("{} has no \"allowed\" array", path.display()))
        .iter()
        .filter_map(|value| value.as_str().map(str::to_string))
        .collect()
}

#[test]
fn silent_empty_budget_is_exact() {
    let source = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/commands.rs"))
        .expect("cannot read src/commands.rs");

    let stubs = silent_stubs(&source);
    let found: BTreeSet<String> = stubs.keys().cloned().collect();
    let allowed = declared_budget();

    let new: Vec<&String> = found.difference(&allowed).collect();
    let fixed: Vec<&String> = allowed.difference(&found).collect();

    assert!(
        new.is_empty(),
        "{} command(s) answer with a silent empty and are not in the budget: {:?}\n\
         Give them their explicit state, or declare them in {}.",
        new.len(),
        new,
        budget_path().display()
    );
    assert!(
        fixed.is_empty(),
        "{} budgeted command(s) no longer answer with a silent empty: {:?}\n\
         Regenerate the budget with `python scripts/forensics/stub_report.py --write-budget`.",
        fixed.len(),
        fixed
    );
}
