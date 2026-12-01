#[cfg(target_os = "linux")]
mod linux;
#[cfg(test)]
mod tests;
#[cfg(any(test, target_os = "windows"))]
mod text;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(any(target_os = "linux", target_os = "windows"))]
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

pub fn current() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        Some(linux::current())
    }
    #[cfg(target_os = "windows")]
    {
        Some(windows::current())
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        None
    }
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn write_header(out: &mut String) {
    let _ = writeln!(
        out,
        "coroom {}",
        file_id(std::env::current_exe().ok().as_deref())
    );
    let _ = writeln!(
        out,
        "ffmpeg {} {}",
        crate::ffmpeg::version(),
        crate::ffmpeg::library_dir()
    );
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn write_env(out: &mut String, vars: &[&str]) {
    for var in vars {
        if let Some(value) = std::env::var_os(var) {
            let _ = writeln!(out, "env {var}={}", value.to_string_lossy());
        }
    }
}

fn file_id(path: Option<&Path>) -> String {
    let Some(path) = path else {
        return "-".to_owned();
    };
    match std::fs::metadata(path) {
        Ok(meta) => {
            let modified = meta
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |since| since.as_nanos());
            format!("{} {} {modified}", path.display(), meta.len())
        }
        Err(_) => format!("{} -", path.display()),
    }
}

fn icd_library(manifest: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(manifest).ok()?;
    json.get("ICD")?
        .get("library_path")?
        .as_str()
        .map(str::to_owned)
}

fn resolve_library(
    manifest: &Path,
    library: &str,
    by_name: impl FnOnce(&str) -> Option<PathBuf>,
) -> Option<PathBuf> {
    let path = Path::new(library);
    if path.is_absolute() {
        return Some(path.to_path_buf());
    }
    if library.contains(['/', '\\']) {
        return manifest.parent().map(|dir| dir.join(path));
    }
    by_name(library)
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn env_manifests() -> Vec<PathBuf> {
    ["VK_ICD_FILENAMES", "VK_DRIVER_FILES", "VK_ADD_DRIVER_FILES"]
        .into_iter()
        .filter_map(std::env::var_os)
        .flat_map(|value| std::env::split_paths(&value).collect::<Vec<_>>())
        .collect()
}
