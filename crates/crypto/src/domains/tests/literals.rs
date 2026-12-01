use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::super::labels;

#[test]
fn every_coroom_literal_in_the_sources_is_registered() {
    let registered: HashSet<Vec<u8>> = labels().iter().map(|l| l.bytes.to_vec()).collect();
    let allowed: &[&str] = &["coroom"];
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    collect_sources(&src, &mut files);
    assert!(files.len() > 1, "no sources found under {}", src.display());
    let mut unregistered = Vec::new();
    for path in files.iter().filter(|path| !skipped(&src, path)) {
        let source = std::fs::read_to_string(path).expect("source");
        let code = source.split("#[cfg(test)]").next().unwrap_or_default();
        for literal in literals(code) {
            let unescaped = unescape(&literal);
            if !unescaped.starts_with(b"coroom")
                && !unescaped.starts_with(b"\x01coroom")
                && !unescaped.starts_with(b"\x02coroom")
            {
                continue;
            }
            if registered.contains(&unescaped)
                || allowed.iter().any(|a| a.as_bytes() == unescaped.as_slice())
            {
                continue;
            }
            unregistered.push(format!("{}: {literal}", path.display()));
        }
    }
    unregistered.retain(|entry| !entry.contains("coroom-test"));
    assert!(
        unregistered.is_empty(),
        "literals not registered in crypto::domains: {unregistered:#?}"
    );
}

fn collect_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("src") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            collect_sources(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

fn skipped(src: &Path, path: &Path) -> bool {
    let relative = path.strip_prefix(src).expect("under src");
    let top = relative
        .components()
        .next()
        .and_then(|component| Path::new(component.as_os_str()).file_stem())
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();
    top == "domains"
        || (top == "hybrid" && !cfg!(feature = "pq-sign"))
        || relative
            .components()
            .any(|component| matches!(component.as_os_str().to_str(), Some("tests" | "tests.rs")))
}

fn literals(code: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = code.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'\'' => {
                if bytes.get(i + 2) == Some(&b'\'') {
                    i += 3;
                } else if bytes.get(i + 1) == Some(&b'\\') {
                    i += 4;
                } else {
                    i += 1;
                }
            }
            b'"' => {
                let start = i + 1;
                i += 1;
                while i < bytes.len() && bytes[i] != b'"' {
                    if bytes[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
                out.push(String::from_utf8_lossy(&bytes[start..i.min(bytes.len())]).into_owned());
                i += 1;
            }
            _ => i += 1,
        }
    }
    out
}

fn unescape(literal: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let bytes = literal.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            match bytes[i + 1] {
                b'0' => out.push(0),
                b'n' => out.push(b'\n'),
                b'x' if i + 3 < bytes.len() => {
                    let hex = std::str::from_utf8(&bytes[i + 2..i + 4]).unwrap_or("00");
                    out.push(u8::from_str_radix(hex, 16).unwrap_or(0));
                    i += 2;
                }
                other => out.push(other),
            }
            i += 2;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    out
}
