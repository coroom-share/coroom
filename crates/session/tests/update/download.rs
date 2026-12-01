use std::fs;

use coroom_session::update::{
    Asset, DownloadControl, Downloaded, UpdateError, download, part_name, sha256_file,
    verify_sha256,
};
use sha2::{Digest, Sha256};

fn asset(body: &[u8], sha: Option<[u8; 32]>) -> Asset {
    Asset {
        name: "coroom-2.1.0-windows-x64.zip".to_owned(),
        url: "https://github.com/coroom-share/coroom/releases/download/v2.1.0/x.zip".to_owned(),
        size: body.len() as u64,
        sha256: sha,
    }
}

#[test]
fn sha256_of_a_file_is_checked() {
    let dir = tempfile::tempdir().expect("directory");
    let path = dir.path().join("x");
    fs::write(&path, b"abc").expect("write");
    let abc = [
        0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae, 0x22,
        0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61, 0xf2, 0x00,
        0x15, 0xad,
    ];
    assert_eq!(sha256_file(&path).expect("hash"), abc);
    assert!(verify_sha256(&path, &abc, "x").is_ok());
    assert!(
        verify_sha256(&path, &[0; 32], "x")
            .expect_err("mismatch")
            .contains("SHA-256")
    );
}

#[test]
fn a_verified_package_on_disk_is_not_downloaded_again() {
    let dir = tempfile::tempdir().expect("directory");
    let body = b"sample package".to_vec();
    let sha: [u8; 32] = Sha256::digest(&body).into();
    let asset = asset(&body, Some(sha));
    fs::write(dir.path().join(&asset.name), &body).expect("write");
    let mut seen = Vec::new();
    let control = DownloadControl::new();
    let result = download(&asset, dir.path(), "coroom/test", &control, &mut |d, t| {
        seen.push((d, t));
    });
    assert_eq!(result, Ok(Downloaded::Done(dir.path().join(&asset.name))));
    assert_eq!(seen, [(body.len() as u64, body.len() as u64)]);
}

#[test]
fn a_paused_control_stops_before_touching_the_network() {
    let dir = tempfile::tempdir().expect("directory");
    let body = vec![7u8; 1000];
    let sha: [u8; 32] = Sha256::digest(&body).into();
    let asset = asset(&body, Some(sha));
    fs::write(dir.path().join(part_name(&asset, &sha)), &body[..300]).expect("part");
    let control = DownloadControl::new();
    control.pause();
    let result = download(&asset, dir.path(), "coroom/test", &control, &mut |_, _| {});
    assert_eq!(
        result,
        Ok(Downloaded::Paused {
            done: 300,
            total: 1000
        })
    );
}

#[test]
fn other_versions_are_removed_and_parts_carry_the_digest() {
    let dir = tempfile::tempdir().expect("directory");
    let body = b"sample package".to_vec();
    let sha: [u8; 32] = Sha256::digest(&body).into();
    let asset = asset(&body, Some(sha));
    assert!(part_name(&asset, &sha).starts_with("coroom-2.1.0-windows-x64.zip."));
    assert_ne!(part_name(&asset, &sha), part_name(&asset, &[0; 32]));
    let older = dir.path().join("coroom-2.0.9-windows-x64.zip");
    let older_part = dir
        .path()
        .join("coroom-2.0.9-windows-x64.zip.0011223344556677.part");
    let note = dir.path().join("failure.txt");
    for path in [&older, &older_part, &note] {
        fs::write(path, b"x").expect("write");
    }
    fs::write(dir.path().join(&asset.name), &body).expect("write");
    let control = DownloadControl::new();
    assert_eq!(
        download(&asset, dir.path(), "ua", &control, &mut |_, _| {}),
        Ok(Downloaded::Done(dir.path().join(&asset.name)))
    );
    assert!(
        !older.exists() && !older_part.exists(),
        "other versions are removed"
    );
    assert!(note.exists(), "anything that is not a download stays");
}

#[test]
fn a_complete_part_is_verified_and_a_wrong_one_discarded() {
    let dir = tempfile::tempdir().expect("directory");
    let body = vec![9u8; 2048];
    let sha: [u8; 32] = Sha256::digest(&body).into();
    let good = asset(&body, Some(sha));
    let part = dir.path().join(part_name(&good, &sha));
    fs::write(&part, &body).expect("part");
    let control = DownloadControl::new();
    assert_eq!(
        download(&good, dir.path(), "ua", &control, &mut |_, _| {}),
        Ok(Downloaded::Done(dir.path().join(&good.name)))
    );
    assert!(!part.exists());

    let bad = asset(&body, Some([1; 32]));
    let _ = fs::remove_file(dir.path().join(&bad.name));
    let part = dir.path().join(part_name(&bad, &[1; 32]));
    fs::write(&part, &body).expect("part");
    let err = download(&bad, dir.path(), "ua", &control, &mut |_, _| {}).expect_err("mismatch");
    assert!(
        matches!(&err, UpdateError::Damaged(what) if what.contains("SHA-256")),
        "{err:?}"
    );
    assert!(!part.exists(), "a mismatching part is deleted");

    let unsigned = asset(&body, None);
    assert!(matches!(
        download(&unsigned, dir.path(), "ua", &control, &mut |_, _| {}),
        Err(UpdateError::Damaged(what)) if what.contains("SHA-256")
    ));
}
