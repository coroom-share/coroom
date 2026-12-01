use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use toml::Table;

pub struct Member {
    pub package: String,
    pub manifest: PathBuf,
    pub workspace_deps: BTreeSet<String>,
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn read_manifest(path: &Path) -> Table {
    let text = fs::read_to_string(path).unwrap_or_else(|err| panic!("{path:?}: {err}"));
    text.parse::<Table>()
        .unwrap_or_else(|err| panic!("{path:?}: {err}"))
}

fn dependency_packages(table: Option<&toml::Value>) -> Vec<String> {
    let Some(table) = table.and_then(toml::Value::as_table) else {
        return Vec::new();
    };
    table
        .iter()
        .map(|(key, spec)| {
            spec.get("package")
                .and_then(toml::Value::as_str)
                .unwrap_or(key)
                .to_owned()
        })
        .collect()
}

pub fn normal_dependencies(manifest: &Table) -> Vec<String> {
    let mut deps = Vec::new();
    for section in ["dependencies", "build-dependencies"] {
        deps.extend(dependency_packages(manifest.get(section)));
    }
    if let Some(targets) = manifest.get("target").and_then(toml::Value::as_table) {
        for target in targets.values() {
            for section in ["dependencies", "build-dependencies"] {
                deps.extend(dependency_packages(target.get(section)));
            }
        }
    }
    deps
}

pub fn members() -> BTreeMap<String, Member> {
    let root = workspace_root();
    let mut manifests = Vec::new();
    for group in ["crates", "apps"] {
        let dir = root.join(group);
        for entry in fs::read_dir(&dir).unwrap_or_else(|err| panic!("{dir:?}: {err}")) {
            let path = entry.expect("directory entry").path();
            let manifest = path.join("Cargo.toml");
            if manifest.is_file() {
                let name = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .expect("UTF-8 directory name");
                manifests.push((format!("{group}/{name}"), manifest));
            }
        }
    }

    let parsed: Vec<(String, PathBuf, Table)> = manifests
        .into_iter()
        .map(|(dir, path)| {
            let table = read_manifest(&path);
            (dir, path, table)
        })
        .collect();
    let packages: BTreeMap<String, String> = parsed
        .iter()
        .map(|(dir, path, table)| {
            let package = table
                .get("package")
                .and_then(|package| package.get("name"))
                .and_then(toml::Value::as_str)
                .unwrap_or_else(|| panic!("{path:?}: package.name is missing"));
            (package.to_owned(), dir.clone())
        })
        .collect();

    parsed
        .into_iter()
        .map(|(dir, manifest, table)| {
            let workspace_deps = normal_dependencies(&table)
                .into_iter()
                .filter_map(|dep| packages.get(&dep).cloned())
                .collect();
            let package = table
                .get("package")
                .and_then(|package| package.get("name"))
                .and_then(toml::Value::as_str)
                .unwrap_or_default()
                .to_owned();
            (
                dir,
                Member {
                    package,
                    manifest,
                    workspace_deps,
                },
            )
        })
        .collect()
}

pub fn assert_allowed(members: &BTreeMap<String, Member>, dir: &str, allowed: &[&str]) {
    let member = members
        .get(dir)
        .unwrap_or_else(|| panic!("the member {dir} is missing"));
    let allowed: BTreeSet<String> = allowed
        .iter()
        .map(|name| format!("crates/{name}"))
        .collect();
    let forbidden: Vec<&String> = member.workspace_deps.difference(&allowed).collect();
    assert!(
        forbidden.is_empty(),
        "{} ({:?}) depends on {forbidden:?}, outside its layer \
         (`docs/development/architecture.md` §5)",
        member.package,
        member.manifest
    );
}
