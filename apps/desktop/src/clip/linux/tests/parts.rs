use std::fs::{File, Permissions};
use std::io::{ErrorKind, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ashpd::Error;
use ashpd::desktop::ResponseError;

use super::super::kinds::{PICTURES, among, key, listed};
use super::super::{pipe, portal, within};

#[test]
fn kinds_match_whole_or_with_a_file_name() {
    let offered = [
        "image/pngx",
        "image/png",
        "application/octet-stream;name=\"a.gif\"",
        "application/octet-stream;charset=binary",
    ]
    .map(str::to_owned);
    let found: Vec<_> = among(&PICTURES, &offered).collect();
    assert_eq!(found, [&offered[2], &offered[1]]);
}

#[test]
fn lists_name_only_local_files() {
    let list = b"# comment\r\nfile:///tmp/%C3%B1and%C3%BA%20%231.png\r\nhttps://coroom.example.com/a.png\r\nfile://other/b.png\nfile:///c.gif\0";
    let files = ["/tmp/ñandú #1.png", "/c.gif"].map(PathBuf::from);
    assert_eq!(listed(list), files);
    assert_eq!(listed(b""), [""; 0].map(PathBuf::from));
}

#[test]
fn a_transfer_key_ends_at_its_first_nul() {
    assert_eq!(key(b"1234\0").as_deref(), Some("1234"));
    assert_eq!(key(b" 1234\r\n").as_deref(), Some("1234"));
    assert_eq!(key(b"12\0\x0134").as_deref(), Some("12"));
    assert_eq!(key(b"\0 1234"), None);
    assert_eq!(key(b""), None);
    assert_eq!(key(&[b'1'; 5_000]), None, "it could be sent only in part");
}

#[test]
fn a_pipe_is_read_to_its_end_or_just_past_the_limit() {
    let sent = |bytes: usize, limit: usize| {
        let (reader, mut writer) = std::io::pipe().expect("pipe");
        std::thread::spawn(move || writer.write_all(&vec![1; bytes]));
        let read = pipe::read(reader, limit, Instant::now() + Duration::from_secs(30));
        read.map(|bytes| bytes.len()).map_err(|err| err.kind())
    };
    assert_eq!(sent(300_000, 300_000), Ok(300_000));
    assert!(sent(300_000, 100_000).is_ok_and(|read| read > 100_000 && read < 200_000));
    assert_eq!(sent(0, 10), Err(ErrorKind::UnexpectedEof));
}

#[test]
fn a_silent_or_endless_pipe_runs_out_of_patience() {
    let (reader, writer) = std::io::pipe().expect("pipe");
    let soon = || Instant::now() + Duration::from_millis(50);
    let gave_up = |reader, limit| pipe::read(reader, limit, soon()).map_err(|err| err.kind());
    assert_eq!(gave_up(reader, 10), Err(ErrorKind::TimedOut));
    drop(writer);
    let (reader, mut writer) = std::io::pipe().expect("pipe");
    std::thread::spawn(move || {
        while writer.write_all(b".").is_ok() {
            std::thread::yield_now();
        }
    });
    assert_eq!(gave_up(reader, usize::MAX), Err(ErrorKind::TimedOut));
}

#[test]
fn bytes_taken_back_from_the_pipe_do_not_hold_the_reader() {
    let thieves: Vec<_> = (0..40)
        .map(|_| {
            let (reader, mut writer) = std::io::pipe().expect("pipe");
            let own = format!("/proc/self/fd/{}", reader.as_raw_fd());
            let mut thief = File::open(own).expect("second reader");
            rustix::io::ioctl_fionbio(&thief, true).expect("thief");
            std::thread::spawn(move || {
                let until = Instant::now() + Duration::from_millis(20);
                while Instant::now() < until {
                    writer.write_all(b".").expect("byte");
                    let _ = thief.read(&mut [0; 8]);
                }
                std::thread::park_timeout(Duration::from_secs(20));
                drop(writer);
            });
            let until = Instant::now() + Duration::from_millis(100);
            within(Instant::now() + Duration::from_secs(10), move || {
                let _ = pipe::read(reader, 1_000_000, until);
            })
        })
        .collect();
    assert!(
        thieves.iter().all(Option::is_some),
        "a reader waits for ever"
    );
}

#[test]
fn a_job_that_never_answers_is_left_behind() {
    let soon = Instant::now() + Duration::from_millis(50);
    let stuck = within(soon, || std::thread::park_timeout(Duration::from_secs(20)));
    assert_eq!(stuck, None);
    assert_eq!(
        within(Instant::now() + Duration::from_secs(20), || 7),
        Some(7)
    );
}

#[test]
fn a_closed_dialog_is_silent_and_a_failed_one_is_not() {
    for quiet in [ResponseError::Cancelled, ResponseError::Other] {
        assert_eq!(portal::chosen(Err(Error::Response(quiet))), Ok(Vec::new()));
    }
    assert!(portal::chosen(Err(Error::NoResponse)).is_err());
}

#[test]
fn a_file_in_a_closed_folder_is_saved_in_place() {
    let folder = tempfile::tempdir().expect("folder");
    let path = folder.path().join("image.gif");
    std::fs::write(&path, b"old").expect("old");
    let mode = |mode| std::fs::set_permissions(folder.path(), Permissions::from_mode(mode));
    mode(0o555).expect("closed");
    let saved = portal::write(&path, b"new");
    mode(0o755).expect("open");
    saved.expect("saved");
    assert_eq!(std::fs::read(&path).expect("read"), b"new");
}

#[test]
fn a_save_follows_links_and_keeps_permissions() {
    let folder = tempfile::tempdir().expect("folder");
    let (real, link) = (
        folder.path().join("real.gif"),
        folder.path().join("link.gif"),
    );
    std::fs::write(&real, b"old").expect("old");
    std::fs::set_permissions(&real, Permissions::from_mode(0o600)).expect("private");
    std::os::unix::fs::symlink(&real, &link).expect("link");
    portal::write(&link, b"new").expect("saved");
    assert!(link.is_symlink());
    assert_eq!(std::fs::read(&real).expect("read"), b"new");
    let mode = std::fs::metadata(&real)
        .expect("metadata")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn a_saved_image_replaces_the_old_file_whole() {
    let folder = tempfile::tempdir().expect("folder");
    let path = folder.path().join("image.gif");
    portal::write(&path, b"first and longer").expect("saved");
    let old = File::open(&path).expect("old");
    portal::write(&path, b"second").expect("saved");
    assert_eq!(std::fs::read(&path).expect("read"), b"second");
    let old = std::io::read_to_string(old).expect("old");
    assert_eq!(old, "first and longer", "the old file is never emptied");
    let left = std::fs::read_dir(folder.path()).expect("folder").count();
    assert_eq!(left, 1, "no draft stays behind");
    assert!(portal::write(&folder.path().join("missing/image.gif"), b"x").is_err());
    let taken = folder.path().join("folder");
    std::fs::create_dir(&taken).expect("folder");
    assert!(portal::write(&taken, b"x").is_err());
    let left = std::fs::read_dir(folder.path()).expect("folder").count();
    assert_eq!(left, 2, "a failed save cleans up");
}
