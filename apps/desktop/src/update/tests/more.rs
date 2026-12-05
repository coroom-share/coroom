use super::*;

#[test]
fn a_swap_cut_halfway_is_finished_at_the_next_start() {
    for cut_after in 0..7 {
        let temp = tempfile::tempdir().expect("directory");
        let dir = temp.path().join("coroom");
        install(&dir, "2.0.6");
        staged_210(&dir);
        let mut calls = 0;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            swap_in_with(&dir, &dir.join(STAGING), &mut |from, to| {
                calls += 1;
                if calls > cut_after {
                    panic!("cut");
                }
                fs::rename(from, to)
            })
        }));
        assert!(result.is_err(), "{cut_after}");
        assert!(dir.join(JOURNAL).exists(), "the journal was written first");
        assert_eq!(
            recover(&dir),
            Recovery::Finished(String::new()),
            "{cut_after}"
        );
        for name in [
            "coroom.exe",
            "avcodec-62.dll",
            "licenses/FFmpeg-LGPL.txt",
            "new/x.txt",
        ] {
            assert_eq!(read(&dir.join(name)), "2.1.0", "{cut_after}: {name}");
        }
        assert_eq!(read(&dir.join("avutil-60.dll")), "avutil-60.dll 2.0.6");
        assert_eq!(staged_version(&dir), None);
        assert_eq!(recover(&dir), Recovery::Nothing);
        assert!(!dir.join("coroom.exe.old").exists());
        assert!(!dir.join(JOURNAL).exists());
    }
}

#[test]
fn a_swap_that_cannot_be_finished_is_rolled_back() {
    let temp = tempfile::tempdir().expect("directory");
    let dir = temp.path().join("coroom");
    install(&dir, "2.0.6");
    staged_210(&dir);
    let mut calls = 0;
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        swap_in_with(&dir, &dir.join(STAGING), &mut |from, to| {
            calls += 1;
            if calls > 3 {
                panic!("cut");
            }
            fs::rename(from, to)
        })
    }));
    fs::remove_file(dir.join(STAGING).join("new/x.txt")).expect("delete");
    let Recovery::RolledBack { err, .. } = recover(&dir) else {
        panic!("it had to be undone");
    };
    assert!(err.contains("x.txt"), "{err}");
    for name in ["coroom.exe", "avcodec-62.dll", "avutil-60.dll"] {
        assert_eq!(read(&dir.join(name)), format!("{name} 2.0.6"));
    }
    assert!(!dir.join("coroom.exe.old").exists());
    assert!(!dir.join(JOURNAL).exists());
    assert_eq!(
        staged_version(&dir),
        None,
        "the prepared version is dropped"
    );
}

#[test]
fn an_old_file_in_use_gets_another_name() {
    let temp = tempfile::tempdir().expect("directory");
    let dir = temp.path().join("coroom");
    install(&dir, "2.0.6");
    fs::write(dir.join("coroom.exe.old"), "previous").expect("ocupado");
    let staged = temp.path().join("prepared");
    fs::create_dir_all(&staged).expect("folder");
    fs::write(staged.join("coroom.exe"), "2.1.0").expect("file");
    swap_in(&dir, &staged).expect("install");
    assert_eq!(read(&dir.join("coroom.exe")), "2.1.0");
    assert_eq!(read(&dir.join("coroom.exe.1.old")), "coroom.exe 2.0.6");
    assert_eq!(
        read(&dir.join("coroom.exe.old")),
        "previous",
        "not in the journal"
    );
}

#[test]
fn half_extracted_or_missing_versions_are_not_staged() {
    let temp = tempfile::tempdir().expect("directory");
    let dir = temp.path();
    fs::create_dir_all(dir.join(STAGING)).expect("folder");
    assert_eq!(
        staged_version(dir),
        None,
        "without the marker it is half done"
    );
    fs::write(dir.join(STAGED_MARKER), "2.1.0").expect("marker");
    assert_eq!(staged_version(dir).as_deref(), Some("2.1.0"));
    discard_staged(dir);
    assert_eq!(staged_version(dir), None);
}

#[test]
fn the_folder_must_let_the_executable_be_renamed() {
    let temp = tempfile::tempdir().expect("directory");
    let dir = temp.path();
    fs::write(dir.join("coroom.exe"), "exe").expect("file");
    assert!(check_writable(dir, "coroom.exe").is_ok());
    assert_eq!(read(&dir.join("coroom.exe")), "exe");
    assert_eq!(fs::read_dir(dir).expect("read").count(), 1, "no leftovers");
    assert!(check_writable(&dir.join("does-not-exist"), "coroom.exe").is_err());
    fs::rename(dir.join("coroom.exe"), dir.join("coroom.exe.coroom-probe")).expect("mover");
    assert_eq!(recover(dir), Recovery::Nothing);
    assert_eq!(read(&dir.join("coroom.exe")), "exe");
}

#[test]
fn locks_exclude_each_other() {
    let temp = tempfile::tempdir().expect("directory");
    let path = temp.path().join("x.lock");
    let shared = crate::update::locks::try_shared(&path).expect("shared");
    assert!(
        crate::update::locks::try_shared(&path).is_some(),
        "varios compartidos"
    );
    assert!(crate::update::locks::try_exclusive(&path).is_none());
    assert!(crate::update::locks::held_elsewhere(&path));
    drop(shared);
    assert!(!crate::update::locks::held_elsewhere(&path));
    let exclusive = crate::update::locks::try_exclusive(&path).expect("exclusivo");
    assert!(crate::update::locks::try_shared(&path).is_none());
    drop(exclusive);
}

#[test]
fn an_update_left_half_done_makes_the_next_start_check_again() {
    assert!(super::super::notes::unfinished(
        Some("999.0.0"),
        false,
        false
    ));
    assert!(!super::super::notes::unfinished(
        Some("0.0.1"),
        false,
        false
    ));
    assert!(!super::super::notes::unfinished(None, false, false));
    assert!(super::super::notes::unfinished(None, true, false));
    assert!(super::super::notes::unfinished(None, false, true));
}
