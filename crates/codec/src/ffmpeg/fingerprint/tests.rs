use std::path::{Path, PathBuf};

#[test]
#[cfg(any(target_os = "linux", target_os = "windows"))]
fn the_fingerprint_is_stable_and_names_the_executable() {
    let first = super::current().expect("Linux and Windows have a fingerprint");
    assert_eq!(super::current().as_deref(), Some(first.as_str()));
    assert!(first.starts_with("coroom "), "{first}");
    assert!(first.contains("\nffmpeg "), "{first}");
}

#[test]
fn file_id_marks_missing_files() {
    assert_eq!(super::file_id(None), "-");
    let missing = Path::new("/definitely/does/not/exist.dll");
    assert_eq!(
        super::file_id(Some(missing)),
        format!("{} -", missing.display())
    );
}

#[test]
fn icd_manifests_from_linux_and_windows_are_parsed() {
    let linux = r#"{"file_format_version":"1.0.1","ICD":{"library_path":"libvulkan_nvidia.so.0","api_version":"1.4.303"}}"#;
    assert_eq!(
        super::icd_library(linux).as_deref(),
        Some("libvulkan_nvidia.so.0")
    );
    let windows = r#"{"file_format_version":"1.0.1","ICD":{"library_path":".\\nvoglv64.dll","api_version":"1.4.303","is_portability_driver":false}}"#;
    assert_eq!(
        super::icd_library(windows).as_deref(),
        Some(r".\nvoglv64.dll")
    );
    assert_eq!(super::icd_library(r#"{"ICD":{}}"#), None);
    assert_eq!(super::icd_library("not json"), None);
}

#[test]
fn libraries_resolve_relative_to_the_manifest_or_by_name() {
    let manifest = Path::new("/drivers/nvidia/nv_icd.json");
    let by_name = |name: &str| Some(PathBuf::from("/lib").join(name));
    assert_eq!(
        super::resolve_library(manifest, "libvulkan_nvidia.so.0", by_name),
        Some(PathBuf::from("/lib/libvulkan_nvidia.so.0"))
    );
    assert_eq!(
        super::resolve_library(manifest, r".\nvoglv64.dll", by_name),
        Some(PathBuf::from("/drivers/nvidia").join(r".\nvoglv64.dll"))
    );
    assert_eq!(
        super::resolve_library(manifest, "./libvulkan_radeon.so", by_name),
        Some(PathBuf::from("/drivers/nvidia/./libvulkan_radeon.so"))
    );
    assert_eq!(
        super::resolve_library(manifest, "/usr/lib/libvulkan_intel.so", by_name),
        Some(PathBuf::from("/usr/lib/libvulkan_intel.so"))
    );
    assert_eq!(super::resolve_library(manifest, "nothing", |_| None), None);
}

#[test]
fn the_umd_version_has_four_words() {
    let version = (32i64 << 48) | (15i64 << 16) | 6094;
    assert_eq!(super::text::umd_version(version), "32.0.15.6094");
    assert_eq!(super::text::umd_version(0), "0.0.0.0");
    assert_eq!(super::text::umd_version(-1), "65535.65535.65535.65535");
}

#[test]
fn utf16_stops_at_the_first_nul() {
    let mut description = [0u16; 8];
    for (slot, unit) in description.iter_mut().zip("GPU".encode_utf16()) {
        *slot = unit;
    }
    assert_eq!(super::text::utf16_until_nul(&description), "GPU");
    assert_eq!(super::text::utf16_until_nul(&[]), "");
    let without_nul: Vec<u16> = "Radeon".encode_utf16().collect();
    assert_eq!(super::text::utf16_until_nul(&without_nul), "Radeon");
}

#[test]
fn multi_sz_splits_on_nul_and_drops_the_terminator() {
    let mut bytes = Vec::new();
    for text in ["a.json", "b.json", ""] {
        for unit in text.encode_utf16().chain(std::iter::once(0)) {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
    }
    assert_eq!(super::text::reg_multi_sz(&bytes), ["a.json", "b.json"]);
    assert!(super::text::reg_multi_sz(&[]).is_empty());
    assert!(super::text::reg_multi_sz(&[0, 0]).is_empty());
}
