use std::path::{Path, PathBuf};

const REAL_APPS: &[&str] = &["Firefox", "Discord", "Chrome", "Steam", "Spotify", "OBS"];

fn shot_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("directory") {
        let path = entry.expect("entry").path();
        let name = path.to_string_lossy().into_owned();
        if path.is_dir() {
            shot_sources(&path, out);
        } else if name.ends_with(".rs") && (name.contains("shots") || name.ends_with("samples.rs"))
        {
            out.push(path);
        }
    }
}

#[test]
fn screenshot_samples_name_no_real_app() {
    let mut files = Vec::new();
    shot_sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert!(files.len() > 10, "{}", files.len());
    let mut found = Vec::new();
    for file in files {
        let source = std::fs::read_to_string(&file).expect("source");
        for app in REAL_APPS {
            if source.contains(&format!("\"{app}")) {
                found.push(format!("{}: {app}", file.display()));
            }
        }
    }
    assert!(
        found.is_empty(),
        "real apps in samples:\n{}",
        found.join("\n")
    );
}
