use std::path::{Path, PathBuf};

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("directory") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

fn read_source(path: &std::path::Path) -> String {
    std::fs::read_to_string(path)
        .expect("source")
        .replace("\r\n", "\n")
}

fn without_tests(source: &str) -> &str {
    let mut end = source.len();
    for marker in [
        "\n#[cfg(test)]\nmod ",
        "\n#[cfg(test)]\npub(crate) mod ",
        "\npub(crate) mod shots {",
    ] {
        if let Some(at) = source.find(marker) {
            end = end.min(at);
        }
    }
    &source[..end]
}

fn literals(code: &str) -> Vec<(usize, String, String)> {
    let bytes = code.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'\'' => {
                let rest = &code[i + 1..];
                let mut chars = rest.chars();
                match (chars.next(), chars.next()) {
                    (Some('\\'), _) => {
                        let close = rest[1..].find('\'').map_or(1, |at| at + 2);
                        i += 1 + close;
                    }
                    (Some(c), Some('\'')) => i += 2 + c.len_utf8(),
                    _ => i += 1,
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
                let line_start = code[..start].rfind('\n').map_or(0, |at| at + 1);
                let context_start = code[..line_start.saturating_sub(1)]
                    .rfind('\n')
                    .map_or(0, |at| at + 1);
                let line = code[..start].matches('\n').count() + 1;
                out.push((
                    line,
                    code[start..i.min(bytes.len())].to_owned(),
                    code[context_start..start].to_owned(),
                ));
                i += 1;
            }
            _ => i += 1,
        }
    }
    out
}

fn is_spanish(text: &str) -> bool {
    text.chars().any(|c| "áéíóúüñÁÉÍÓÚÜÑ¿¡".contains(c))
}

#[test]
fn no_visible_text_is_left_outside_the_catalog() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
    let mut files = Vec::new();
    sources(&dir, &mut files);
    let mut loose = Vec::new();
    for path in files {
        let scenes_or_tests = |name: &std::ffi::OsStr| {
            ["shots", "shots.rs", "tests", "tests.rs"].contains(&name.to_str().unwrap_or(""))
        };
        if path
            .strip_prefix(&dir)
            .is_ok_and(|rel| rel.iter().any(scenes_or_tests))
        {
            continue;
        }
        let source = read_source(&path);
        for (line, text, context) in literals(without_tests(&source)) {
            if !is_spanish(&text) {
                continue;
            }
            let logging = ["debug!(", "info!(", "warn!(", "error!(", "trace!("]
                .iter()
                .any(|m| context.contains(m));
            if logging
                || context
                    .trim_end_matches('"')
                    .trim_end()
                    .ends_with(".contains(")
            {
                continue;
            }
            loose.push(format!("{}:{line}: {text:?}", path.display()));
        }
    }
    assert!(
        loose.is_empty(),
        "user-facing text outside the catalogs:\n{}",
        loose.join("\n")
    );
}
