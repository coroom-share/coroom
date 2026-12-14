use std::fs;
use std::path::Path;
use std::process::Command;

use crate::common::{Seeds, chunks};

fn latest_json(version: &str) -> Vec<u8> {
    let dir = tempfile::tempdir().expect("directory");
    for name in [
        format!("coroom-{version}-windows-x64.zip"),
        format!("coroom-{version}-android.apk"),
    ] {
        fs::write(dir.path().join(name), version).expect("package");
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new(root.join("scripts/latest-json.sh"))
        .args([version, &dir.path().to_string_lossy()])
        .env("GITHUB_REPOSITORY", "coroom-share/coroom")
        .output()
        .expect("scripts/latest-json.sh");
    assert!(output.status.success(), "latest-json.sh");
    output.stdout
}

pub fn update(seeds: &mut Seeds) {
    let body = latest_json("2.1.0");
    for (name, current) in [
        ("newer", "2.0.6"),
        ("equal", "2.1.0"),
        ("pre", "2.1.0-rc.1"),
    ] {
        let seed = [chunks([current.as_bytes()]), body.clone()].concat();
        seeds.write("proto_update", name, &seed);
    }
    let seed = [chunks([b"v1.0.0+build".as_slice()]), b"{}".to_vec()].concat();
    seeds.write("proto_update", "empty", &seed);
}
