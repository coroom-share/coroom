use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|err| panic!("{path}: {err}"))
}

#[test]
fn the_icon_files_exist() {
    for path in [
        "packaging/icons/coroom.svg",
        "packaging/icons/coroom-256.png",
        "packaging/icons/coroom.ico",
        "packaging/msix/Assets/Square44x44Logo.png",
        "packaging/msix/Assets/Square150x150Logo.png",
        "packaging/msix/Assets/StoreLogo.png",
        "packaging/android/app/src/main/res/mipmap-anydpi/ic_launcher.xml",
        "packaging/android/app/src/main/res/drawable/ic_launcher_foreground.xml",
    ] {
        assert!(root().join(path).is_file(), "{path} is missing");
    }
}

#[test]
fn the_ico_carries_every_windows_size() {
    let ico = std::fs::read(root().join("packaging/icons/coroom.ico")).expect("coroom.ico");
    assert_eq!(&ico[..4], &[0, 0, 1, 0], "not an ICO file");
    let count = usize::from(u16::from_le_bytes([ico[4], ico[5]]));
    let sizes: Vec<u32> = (0..count)
        .map(|i| match ico[6 + i * 16] {
            0 => 256,
            side => u32::from(side),
        })
        .collect();
    for side in [16, 24, 32, 48, 256] {
        assert!(
            sizes.contains(&side),
            "coroom.ico lacks {side}×{side}: {sizes:?}"
        );
    }
}

#[test]
fn the_windows_executable_declares_its_icon() {
    let build = read("apps/desktop/build.rs");
    assert!(build.contains("winresource::WindowsResource::new()"));
    assert!(build.contains(r#"set_icon("../../packaging/icons/coroom.ico")"#));
    let manifest = read("apps/desktop/Cargo.toml");
    let build_deps = manifest
        .split("[build-dependencies]")
        .nth(1)
        .expect("[build-dependencies]");
    assert!(build_deps.contains("winresource"));
}

#[test]
fn the_window_icon_decodes() {
    assert!(coroom_desktop::icon::window_icon().is_some());
}

#[test]
fn every_package_ships_the_icon() {
    let flatpak = read("packaging/flatpak/io.github.coroom_share.coroom.yml");
    assert!(flatpak.contains("packaging/icons/coroom.svg"));
    let msix = read("packaging/msix/AppxManifest.xml");
    assert!(msix.contains(r"Assets\Square44x44Logo.png"));
    let android = read("packaging/android/app/src/main/AndroidManifest.xml");
    assert!(android.contains("@mipmap/ic_launcher"));
    let admin = read("apps/server/static/admin/index.html");
    assert!(admin.contains(r#"<link rel="icon" href="data:image/svg+xml"#));
}
