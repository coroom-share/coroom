use std::fs;
use std::io::Write;

use super::zip::*;

fn write_zip(path: &std::path::Path, entries: &[(&str, &[u8])]) {
    let file = fs::File::create(path).expect("zip");
    let mut writer = ::zip::ZipWriter::new(file);
    for (name, body) in entries {
        writer
            .start_file(*name, ::zip::write::SimpleFileOptions::default())
            .expect("entry");
        writer.write_all(body).expect("write");
    }
    writer.finish().expect("close");
}

fn read(path: &std::path::Path) -> String {
    fs::read_to_string(path).expect("read")
}

fn install(dir: &std::path::Path, version: &str) {
    fs::create_dir_all(dir.join("licenses")).expect("folder");
    for name in [
        "coroom.exe",
        "avcodec-62.dll",
        "avutil-60.dll",
        "README.txt",
    ] {
        fs::write(dir.join(name), format!("{name} {version}")).expect("file");
    }
    fs::write(dir.join("licenses/FFmpeg-LGPL.txt"), version).expect("licencia");
}

fn staged_210(dir: &std::path::Path) {
    let staged = dir.join(STAGING);
    fs::create_dir_all(staged.join("licenses")).expect("folder");
    fs::create_dir_all(staged.join("new")).expect("folder");
    for name in [
        "avcodec-62.dll",
        "coroom.exe",
        "licenses/FFmpeg-LGPL.txt",
        "new/x.txt",
    ] {
        fs::write(staged.join(name), "2.1.0").expect("file");
    }
    fs::write(dir.join(STAGED_MARKER), "2.1.0").expect("marker");
}

#[test]
fn zip_entry_paths_stay_inside_the_folder() {
    assert_eq!(entry_path("coroom.exe"), Some("coroom.exe".into()));
    assert_eq!(
        entry_path("licenses\\FFmpeg-LGPL.txt"),
        Some(["licenses", "FFmpeg-LGPL.txt"].iter().collect())
    );
    for bad in ["../x", "/etc/x", "C:\\x", "a/../../x", "licenses/", ""] {
        assert_eq!(entry_path(bad), None, "{bad}");
    }
}

#[test]
fn the_zip_is_extracted_with_or_without_a_top_folder() {
    let temp = tempfile::tempdir().expect("directory");
    let zip = temp.path().join("v.zip");
    write_zip(
        &zip,
        &[
            ("coroom.exe", b"new"),
            ("licenses\\FFmpeg-LGPL.txt", b"lgpl"),
        ],
    );
    let dest = temp.path().join("outside");
    extract(&zip, &dest).expect("extract");
    assert_eq!(read(&dest.join("coroom.exe")), "new");
    assert_eq!(read(&dest.join("licenses/FFmpeg-LGPL.txt")), "lgpl");

    write_zip(
        &zip,
        &[
            ("coroom-2.1.0-windows-x64/coroom.exe", b"new"),
            ("coroom-2.1.0-windows-x64/avutil-60.dll", b"dll"),
        ],
    );
    extract(&zip, &dest).expect("extract with a folder");
    assert_eq!(read(&dest.join("avutil-60.dll")), "dll");

    write_zip(&zip, &[("other.exe", b"x")]);
    assert!(extract(&zip, &dest).is_err(), "without coroom.exe");
    write_zip(&zip, &[("../outside.exe", b"x")]);
    assert!(extract(&zip, &dest).is_err(), "outside the folder");
    fs::write(&zip, b"not a zip").expect("write");
    assert!(extract(&zip, &dest).is_err());
}

#[test]
fn a_renamed_executable_keeps_its_name() {
    let temp = tempfile::tempdir().expect("directory");
    let dir = temp.path().join("coroom");
    fs::create_dir_all(&dir).expect("folder");
    fs::write(dir.join("game.exe"), "2.0.6").expect("file");
    let zip = temp.path().join("v.zip");
    write_zip(&zip, &[("coroom.exe", b"2.1.0"), ("README.txt", b"readme")]);
    stage(&zip, &dir, "2.1.0", "game.exe").expect("prepare");
    apply_staged(&dir).expect("install");
    assert_eq!(read(&dir.join("game.exe")), "2.1.0");
    assert!(!dir.join("coroom.exe").exists());
}

#[test]
fn staged_files_replace_the_old_ones_which_are_removed_on_the_next_start() {
    let temp = tempfile::tempdir().expect("directory");
    let dir = temp.path().join("coroom");
    install(&dir, "2.0.6");
    fs::create_dir_all(dir.join("saves")).expect("folder");
    fs::write(dir.join("saves/slot.old"), "the user's").expect("file");
    let zip = temp.path().join("v.zip");
    write_zip(
        &zip,
        &[
            ("coroom.exe", b"coroom.exe 2.1.0"),
            ("avcodec-62.dll", b"avcodec-62.dll 2.1.0"),
            ("swscale-9.dll", b"new"),
            ("licenses/FFmpeg-LGPL.txt", b"2.1.0"),
        ],
    );
    stage(&zip, &dir, "2.1.0", "coroom.exe").expect("prepare");
    assert_eq!(staged_version(&dir).as_deref(), Some("2.1.0"));
    apply_staged(&dir).expect("install");
    assert_eq!(read(&dir.join("coroom.exe")), "coroom.exe 2.1.0");
    assert_eq!(read(&dir.join("swscale-9.dll")), "new");
    assert_eq!(read(&dir.join("licenses/FFmpeg-LGPL.txt")), "2.1.0");
    assert_eq!(read(&dir.join("avutil-60.dll")), "avutil-60.dll 2.0.6");
    assert_eq!(read(&dir.join("coroom.exe.old")), "coroom.exe 2.0.6");
    assert_eq!(staged_version(&dir), None);
    assert!(!dir.join(STAGING).exists());
    assert_eq!(recover(&dir), Recovery::Nothing);
    assert!(!dir.join("coroom.exe.old").exists());
    assert!(!dir.join("licenses/FFmpeg-LGPL.txt.old").exists());
    assert!(dir.join("coroom.exe").exists());
    assert_eq!(read(&dir.join("saves/slot.old")), "the user's");
    assert!(!dir.join(JOURNAL).exists(), "nothing pending, no journal");
}

#[test]
fn a_failed_swap_leaves_the_folder_as_it_was() {
    let temp = tempfile::tempdir().expect("directory");
    let dir = temp.path().join("coroom");
    install(&dir, "2.0.6");
    let staged = temp.path().join("prepared");
    fs::create_dir_all(staged.join("licenses")).expect("folder");
    fs::create_dir_all(staged.join("new")).expect("folder");
    for name in [
        "avcodec-62.dll",
        "coroom.exe",
        "licenses/FFmpeg-LGPL.txt",
        "new/x.txt",
    ] {
        fs::write(staged.join(name), "2.1.0").expect("file");
    }
    for fail_at in 0..7 {
        let mut calls = 0;
        let result = swap_in_with(&dir, &staged, &mut |from, to| {
            calls += 1;
            if calls > fail_at {
                Err(std::io::Error::other("in use"))
            } else {
                fs::rename(from, to)
            }
        });
        assert!(result.is_err(), "fails at rename {fail_at}");
        for name in ["coroom.exe", "avcodec-62.dll", "avutil-60.dll"] {
            assert_eq!(read(&dir.join(name)), format!("{name} 2.0.6"), "{fail_at}");
        }
        assert_eq!(read(&dir.join("licenses/FFmpeg-LGPL.txt")), "2.0.6");
        assert!(!dir.join("new").exists(), "the created folder is removed");
        assert!(!dir.join("coroom.exe.old").exists());
        assert!(!dir.join(JOURNAL).exists(), "no journal");
        assert_eq!(
            read(&staged.join("coroom.exe")),
            "2.1.0",
            "the prepared version stays"
        );
    }
}

mod more;
