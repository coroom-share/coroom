mod registry;

use std::fmt::Write as _;

use ::windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ERROR_NOT_FOUND, IDXGIAdapter, IDXGIAdapter1, IDXGIDevice,
    IDXGIFactory1,
};
use ::windows::core::Interface;

use super::{Path, PathBuf, file_id};
use registry::Key;

const ENV: [&str; 6] = [
    "VK_ICD_FILENAMES",
    "VK_DRIVER_FILES",
    "VK_ADD_DRIVER_FILES",
    "VK_LOADER_DRIVERS_SELECT",
    "VK_LOADER_DRIVERS_DISABLE",
    "COROOM_PROBE_IN_PROCESS",
];

const DLLS: [&str; 10] = [
    "vulkan-1.dll",
    "nvEncodeAPI64.dll",
    "nvcuvid.dll",
    "nvcuda.dll",
    "amfrt64.dll",
    "libmfx64-gen.dll",
    "libmfxhw64.dll",
    "libvpl.dll",
    "d3d11.dll",
    "d3d12.dll",
];

const WINDOWS_VERSION_KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";

const VULKAN_DRIVERS_KEY: &str = r"SOFTWARE\Khronos\Vulkan\Drivers";

const DISPLAY_CLASS_KEY: &str =
    r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";

pub(super) fn current() -> String {
    let mut out = String::new();
    super::write_header(&mut out);
    let _ = writeln!(out, "windows {}", windows_version());
    match gpus() {
        Ok(gpus) => {
            for gpu in gpus {
                let _ = writeln!(out, "gpu {gpu}");
            }
        }
        Err(err) => {
            let _ = writeln!(out, "gpu-error {err}");
        }
    }
    for driver in display_drivers() {
        let _ = writeln!(out, "driver {driver}");
    }
    super::write_env(&mut out, &ENV);
    let mut lib_dirs = vec![system32()];
    for manifest in vulkan_manifests(&mut out) {
        let _ = writeln!(out, "icd {}", file_id(Some(&manifest)));
        if let Some(library) = manifest_library(&manifest) {
            let _ = writeln!(out, "icd-lib {}", file_id(Some(&library)));
            if let Some(dir) = library.parent()
                && !lib_dirs.iter().any(|known| known == dir)
            {
                lib_dirs.push(dir.to_path_buf());
            }
        }
    }
    for name in DLLS {
        let mut found = false;
        for dir in &lib_dirs {
            let path = dir.join(name);
            if path.is_file() {
                found = true;
                let _ = writeln!(out, "dll {}", file_id(Some(&path)));
            }
        }
        if !found {
            let _ = writeln!(out, "dll {name} -");
        }
    }
    out
}

fn system32() -> PathBuf {
    let root = std::env::var_os("SystemRoot")
        .or_else(|| std::env::var_os("windir"))
        .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    root.join("System32")
}

fn windows_version() -> String {
    match Key::open(WINDOWS_VERSION_KEY) {
        Ok(key) => format!(
            "{}.{} ({})",
            key.value_text("CurrentBuild"),
            key.value_text("UBR"),
            key.value_text("DisplayVersion")
        ),
        Err(err) => format!("error {err}"),
    }
}

fn gpus() -> Result<Vec<String>, String> {
    let factory: IDXGIFactory1 =
        unsafe { CreateDXGIFactory1() }.map_err(|err| format!("CreateDXGIFactory1: {err}"))?;
    let mut gpus = Vec::new();
    for index in 0.. {
        let adapter: IDXGIAdapter1 = match unsafe { factory.EnumAdapters1(index) } {
            Ok(adapter) => adapter,
            Err(err) if err.code() == DXGI_ERROR_NOT_FOUND => break,
            Err(err) => return Err(format!("EnumAdapters1({index}): {err}")),
        };
        let desc =
            unsafe { adapter.GetDesc1() }.map_err(|err| format!("GetDesc1({index}): {err}"))?;
        let base: &IDXGIAdapter = (&adapter).into();
        let umd = match unsafe { base.CheckInterfaceSupport(&IDXGIDevice::IID) } {
            Ok(version) => super::text::umd_version(version),
            Err(err) => format!("error:{}", err.code().0),
        };
        gpus.push(format!(
            "{} {:04x}:{:04x}:{:08x}:{:02x} flags={} umd={umd}",
            super::text::utf16_until_nul(&desc.Description),
            desc.VendorId,
            desc.DeviceId,
            desc.SubSysId,
            desc.Revision,
            desc.Flags,
        ));
    }
    Ok(gpus)
}

fn display_drivers() -> Vec<String> {
    let Ok(class) = Key::open(DISPLAY_CLASS_KEY) else {
        return Vec::new();
    };
    class
        .subkeys()
        .into_iter()
        .filter_map(|name| {
            let key = Key::open(&format!(r"{DISPLAY_CLASS_KEY}\{name}")).ok()?;
            Some(format!(
                "{name} {} {}",
                key.value_text("DriverVersion"),
                key.value_text("DriverDate")
            ))
        })
        .collect()
}

fn vulkan_manifests(out: &mut String) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = Vec::new();
    match Key::open(VULKAN_DRIVERS_KEY) {
        Ok(key) => {
            for name in key.value_names() {
                let _ = writeln!(out, "icd-reg {name}={}", key.value_text(&name));
                files.push(PathBuf::from(name));
            }
        }
        Err(err) => {
            let _ = writeln!(out, "icd-reg-error {err}");
        }
    }
    if let Ok(class) = Key::open(DISPLAY_CLASS_KEY) {
        for name in class.subkeys() {
            if let Ok(key) = Key::open(&format!(r"{DISPLAY_CLASS_KEY}\{name}")) {
                files.extend(
                    key.value_strings("VulkanDriverName")
                        .into_iter()
                        .map(PathBuf::from),
                );
            }
        }
    }
    files.extend(super::env_manifests());
    files.sort();
    files.dedup();
    files
}

fn manifest_library(manifest: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(manifest).ok()?;
    let library = super::icd_library(&text)?;
    super::resolve_library(manifest, &library, |name| {
        let path = system32().join(name);
        path.is_file().then_some(path)
    })
}
