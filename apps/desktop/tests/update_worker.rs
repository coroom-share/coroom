use std::process::Command as Process;

use coroom_desktop::update::{
    Channel, Command, RoomGuard, Worker, downloads_dir, exe_dir, locks, restart_requested,
};

const CHILD: &str = "COROOM_ROOM_GUARD_CHILD";

#[test]
fn commands_without_a_download_report_nothing() {
    let worker = Worker::default();
    for command in [Command::Pause, Command::Discard] {
        worker.execute(command, Channel::Flatpak, |report| {
            panic!("unexpected report {report:?}")
        });
    }
    assert!(!restart_requested());
    worker.execute(Command::Restart, Channel::Flatpak, |_| {});
    assert!(restart_requested());
}

#[test]
fn the_executable_folder_holds_this_binary() {
    let exe = std::env::current_exe().expect("test executable");
    assert_eq!(exe_dir().as_deref(), exe.parent());
}

#[test]
fn a_room_guard_keeps_downloads_from_locking_the_room() {
    if std::env::var_os(CHILD).is_some() {
        let room = downloads_dir().join(locks::ROOM);
        let guard = RoomGuard::hold();
        assert!(locks::try_exclusive(&room).is_none());
        drop(guard);
        assert!(locks::try_exclusive(&room).is_some());
        return;
    }
    let data = tempfile::tempdir().expect("temporary directory");
    let status = Process::new(std::env::current_exe().expect("test executable"))
        .args([
            "--exact",
            "a_room_guard_keeps_downloads_from_locking_the_room",
        ])
        .env(CHILD, "1")
        .env("COROOM_DATA_DIR", data.path())
        .status()
        .expect("child test");
    assert!(status.success());
    assert!(data.path().join("updates").join(locks::ROOM).is_file());
}
