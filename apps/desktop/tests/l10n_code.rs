use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use coroom_desktop::l10n;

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

fn uses() -> BTreeMap<String, BTreeSet<String>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&dir, &mut files);
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for path in files {
        let source = read_source(&path);
        let mut rest = source.as_str();
        while let Some(at) = rest.find("t!(") {
            let boundary = rest[..at]
                .chars()
                .next_back()
                .is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
            let after = &rest[at + 3..];
            let call = after.trim_start();
            if !boundary || !call.starts_with('"') {
                rest = after;
                continue;
            }
            let call = &call[1..];
            let Some(close) = call.find('"') else { break };
            let id = call[..close].to_owned();
            let mut names = BTreeSet::new();
            let mut depth = 0i32;
            let args = &call[close + 1..];
            let mut end = args.len();
            for (index, c) in args.char_indices() {
                match c {
                    '(' | '[' | '{' => depth += 1,
                    ')' | ']' | '}' if depth == 0 => {
                        end = index;
                        break;
                    }
                    ')' | ']' | '}' => depth -= 1,
                    _ => {}
                }
            }
            let mut level = 0i32;
            let mut token = String::new();
            for c in args[..end].chars() {
                match c {
                    '(' | '[' | '{' => level += 1,
                    ')' | ']' | '}' => level -= 1,
                    ',' if level == 0 => token.clear(),
                    '=' if level == 0 => {
                        let name = token.trim().to_owned();
                        if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')
                        {
                            names.insert(name);
                        }
                        token.clear();
                    }
                    _ => token.push(c),
                }
            }
            if id != "id" {
                out.entry(id).or_default().extend(names);
            }
            rest = &call[close..];
        }
    }
    out
}

#[test]
fn code_and_catalog_match() {
    let uses = uses();
    let catalog: BTreeMap<String, BTreeSet<String>> = l10n::sources(l10n::SOURCE_LANGUAGE)
        .iter()
        .flat_map(|source| l10n::messages(source))
        .collect();
    assert!(uses.len() > 300, "{} ids in the code", uses.len());
    let mut problems = Vec::new();
    for (id, names) in &uses {
        match catalog.get(id) {
            None => problems.push(format!("`{id}` is not in the catalog")),
            Some(variables) if variables != names => problems.push(format!(
                "`{id}`: the code passes {names:?}, the catalog uses {variables:?}"
            )),
            Some(_) => {}
        }
    }
    for id in catalog.keys() {
        if !uses.contains_key(id) {
            problems.push(format!("`{id}` of the catalog is unused"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
