use std::fmt::Write as _;

use super::{Path, PathBuf, file_id};

const ENV: [&str; 8] = [
    "VK_ICD_FILENAMES",
    "VK_DRIVER_FILES",
    "VK_ADD_DRIVER_FILES",
    "LIBVA_DRIVER_NAME",
    "LIBVA_DRIVERS_PATH",
    "LD_LIBRARY_PATH",
    "__EGL_VENDOR_LIBRARY_FILENAMES",
    "COROOM_PROBE_IN_PROCESS",
];

const LIB_DIRS: [&str; 7] = [
    "/usr/lib/x86_64-linux-gnu",
    "/usr/lib/aarch64-linux-gnu",
    "/usr/lib64",
    "/usr/lib",
    "/lib64",
    "/app/lib",
    "/usr/lib/x86_64-linux-gnu/GL/default/lib",
];

pub(super) fn current() -> String {
    let mut out = String::new();
    super::write_header(&mut out);
    let _ = writeln!(out, "kernel {}", read("/proc/sys/kernel/osrelease"));
    let _ = writeln!(out, "nvidia {}", read("/sys/module/nvidia/version"));
    let _ = writeln!(out, "flatpak {}", read("/.flatpak-info"));
    for gpu in gpus() {
        let _ = writeln!(out, "gpu {gpu}");
    }
    super::write_env(&mut out, &ENV);
    for manifest in vulkan_manifests() {
        let _ = writeln!(out, "icd {}", file_id(Some(&manifest)));
        if let Some(library) = manifest_library(&manifest) {
            let _ = writeln!(out, "icd-lib {}", file_id(Some(&library)));
        }
    }
    for library in find_libs(|name| name == "libvulkan.so.1") {
        let _ = writeln!(out, "loader {}", file_id(Some(&library)));
    }
    for library in va_drivers() {
        let _ = writeln!(out, "va {}", file_id(Some(&library)));
    }
    out
}

fn read(path: &str) -> String {
    std::fs::read_to_string(path)
        .map(|text| text.trim().to_owned())
        .unwrap_or_default()
}

fn gpus() -> Vec<String> {
    let mut gpus: Vec<String> = std::fs::read_dir("/sys/class/drm")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.starts_with("card") && !name.contains('-')
        })
        .map(|entry| {
            let device = entry.path().join("device");
            let id = |file: &str| {
                std::fs::read_to_string(device.join(file))
                    .map(|text| text.trim().to_owned())
                    .unwrap_or_default()
            };
            format!("{}:{}", id("vendor"), id("device"))
        })
        .collect();
    gpus.sort();
    gpus.dedup();
    gpus
}

fn vulkan_manifests() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    for var in ["XDG_CONFIG_DIRS", "XDG_DATA_DIRS"] {
        if let Some(value) = std::env::var_os(var) {
            dirs.extend(std::env::split_paths(&value).map(|dir| dir.join("vulkan/icd.d")));
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join(".local/share/vulkan/icd.d"));
    }
    for dir in [
        "/etc/vulkan/icd.d",
        "/usr/share/vulkan/icd.d",
        "/usr/local/share/vulkan/icd.d",
    ] {
        dirs.push(PathBuf::from(dir));
    }
    let mut files: Vec<PathBuf> = dirs
        .iter()
        .flat_map(|dir| std::fs::read_dir(dir).into_iter().flatten().flatten())
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    files.extend(super::env_manifests());
    files.sort();
    files.dedup();
    files
}

fn manifest_library(manifest: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(manifest).ok()?;
    let library = super::icd_library(&text)?;
    super::resolve_library(manifest, &library, |name| {
        find_libs(|candidate| candidate == name).into_iter().next()
    })
}

fn lib_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("LD_LIBRARY_PATH")
        .map(|value| std::env::split_paths(&value).collect())
        .unwrap_or_default();
    dirs.extend(LIB_DIRS.iter().map(PathBuf::from));
    dirs
}

fn find_libs(matches: impl Fn(&str) -> bool) -> Vec<PathBuf> {
    lib_dirs()
        .iter()
        .flat_map(|dir| std::fs::read_dir(dir).into_iter().flatten().flatten())
        .filter(|entry| matches(&entry.file_name().to_string_lossy()))
        .map(|entry| entry.path())
        .collect()
}

fn va_drivers() -> Vec<PathBuf> {
    let dirs: Vec<PathBuf> = match std::env::var_os("LIBVA_DRIVERS_PATH") {
        Some(value) => std::env::split_paths(&value).collect(),
        None => lib_dirs().iter().map(|dir| dir.join("dri")).collect(),
    };
    let mut files: Vec<PathBuf> = dirs
        .iter()
        .flat_map(|dir| std::fs::read_dir(dir).into_iter().flatten().flatten())
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().ends_with("_drv_video.so"))
        })
        .collect();
    files.sort();
    files
}
