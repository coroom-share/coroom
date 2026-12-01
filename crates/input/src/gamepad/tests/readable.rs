use std::path::{Path, PathBuf};

use super::super::readable::unreadable_joysticks;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("coroom-readable-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("class")).expect("class");
    std::fs::create_dir_all(dir.join("udev")).expect("udev");
    dir
}

fn device(dir: &Path, event: &str, minor: u32, joystick: bool) {
    let node = dir.join("class").join(event);
    std::fs::create_dir_all(&node).expect("node");
    std::fs::write(node.join("dev"), format!("13:{minor}\n")).expect("dev");
    let kind = if joystick { "JOYSTICK" } else { "KEYBOARD" };
    std::fs::write(
        dir.join("udev").join(format!("c13:{minor}")),
        format!("E:ID_INPUT=1\nE:ID_INPUT_{kind}=1\n"),
    )
    .expect("udev data");
}

#[test]
fn only_a_controller_the_system_sees_but_cannot_open_fails() {
    let dir = scratch("joystick");
    let check = || unreadable_joysticks(&dir.join("class"), &dir.join("udev"));
    assert_eq!(check(), Ok(()), "nothing connected");
    device(&dir, "event90001", 90001, false);
    assert_eq!(
        check(),
        Ok(()),
        "a keyboard that cannot be read does not count"
    );
    device(&dir, "event90002", 90002, true);
    let err = check().expect_err("a controller without a readable node");
    assert!(
        err.contains("event90002") && !err.contains("event90001"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_sysfs_counts_as_nothing_to_read() {
    let missing = Path::new("/nonexistent-coroom-class");
    assert_eq!(unreadable_joysticks(missing, missing), Ok(()));
}
