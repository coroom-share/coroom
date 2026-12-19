use std::fs;
use std::path::Path;
use std::process::Command;

use coroom_session::update::{DOWNLOADS, Package, newer_than, sha256_file};

fn script(version: &str, dir: &Path) -> std::process::Output {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    Command::new(root.join("scripts/latest-json.sh"))
        .args([version, &dir.to_string_lossy()])
        .env("GITHUB_REPOSITORY", "coroom-share/coroom")
        .output()
        .expect("scripts/latest-json.sh")
}

#[test]
fn the_release_script_writes_what_the_client_reads() {
    let dir = tempfile::tempdir().expect("directory");
    let zip = dir.path().join("coroom-2.1.0-windows-x64.zip");
    fs::write(&zip, b"zip body").expect("zip");
    fs::write(dir.path().join("coroom-2.1.0-android.apk"), b"apk").expect("apk");
    let output = script("2.1.0", dir.path());
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let release = newer_than("2.0.0", &output.stdout)
        .expect("valid latest.json")
        .expect("newer");
    assert_eq!(release.version, "2.1.0");
    assert_eq!(release.assets.len(), 2);
    let asset = release.asset(Package::WindowsZip).expect("zip");
    assert_eq!(asset.size, 8);
    assert_eq!(asset.sha256, sha256_file(&zip).expect("sha"));
    assert_eq!(
        asset.url,
        format!("{DOWNLOADS}v2.1.0/coroom-2.1.0-windows-x64.zip")
    );
    assert!(release.asset(Package::AndroidApk).is_some());
}

#[test]
fn the_release_script_refuses_bad_input() {
    let dir = tempfile::tempdir().expect("directory");
    assert!(!script("2.1.0", dir.path()).status.success(), "no packages");
    fs::write(dir.path().join("a b.zip"), b"x").expect("file");
    assert!(!script("2.1.0", dir.path()).status.success(), "unsafe name");
    assert!(
        !script("v2.1", dir.path()).status.success(),
        "not a version"
    );
}

#[test]
fn the_committed_fuzz_seed_is_what_the_release_script_writes() {
    let dir = tempfile::tempdir().expect("directory");
    for name in ["coroom-2.1.0-windows-x64.zip", "coroom-2.1.0-android.apk"] {
        fs::write(dir.path().join(name), "2.1.0").expect("package");
    }
    let output = script("2.1.0", dir.path());
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let seed = fs::read(root.join("fuzz/seeds/proto_update/newer")).expect("seed");
    let own = b"2.0.6";
    assert_eq!(&seed[..2], (own.len() as u16).to_be_bytes());
    assert_eq!(&seed[2..2 + own.len()], own);
    assert_eq!(
        String::from_utf8_lossy(&seed[2 + own.len()..]),
        String::from_utf8_lossy(&output.stdout)
    );
}
