use coroom_desktop::update::zip::PORTABLE_MARKER;

#[test]
fn the_portable_marker_is_a_file_the_zip_ships() {
    let script = include_str!("../../../packaging/msix/build.ps1");
    let written = format!("(Join-Path $stage '{PORTABLE_MARKER}')");
    assert!(
        script.contains(&written),
        "packaging/msix/build.ps1 does not write {PORTABLE_MARKER} next to coroom.exe, so the portable zip would never update itself"
    );
}
