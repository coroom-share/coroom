use sha2::{Digest, Sha256};

use crate::common::{Seeds, chunks};

fn latest_json(version: &str) -> Vec<u8> {
    let sha: String = Sha256::digest(version)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let base = "https://github.com/coroom-share/coroom/releases";
    let size = version.len();
    let asset = |name: String| {
        format!(
            r#"    {{"name": "{name}", "url": "{base}/download/v{version}/{name}", "size": {size}, "sha256": "{sha}"}}"#
        )
    };
    let assets = [
        asset(format!("coroom-{version}-android.apk")),
        asset(format!("coroom-{version}-windows-x64.zip")),
    ]
    .join(",\n");
    format!(
        "{{\n  \"format\": 1,\n  \"version\": \"{version}\",\n  \"url\": \"{base}/tag/v{version}\",\n  \"assets\": [\n{assets}\n  ]\n}}\n"
    )
    .into_bytes()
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
