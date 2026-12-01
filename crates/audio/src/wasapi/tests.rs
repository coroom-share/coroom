use super::clock::capture_gap;
use super::devices::{display_name, exe_file_name, exe_stem};
use super::sessions::has_ancestor_in;
use super::*;

#[test]
fn a_discontinuity_is_measured_by_the_device_position() {
    assert_eq!(capture_gap(Some(960), 1_440, true), Some(480));
    assert_eq!(
        capture_gap(Some(960), 1_440, false),
        None,
        "without the flag"
    );
    assert_eq!(capture_gap(None, 1_440, true), None, "first packet");
    assert_eq!(capture_gap(Some(960), 960, true), None, "no jump");
    assert_eq!(capture_gap(Some(960), 0, true), None, "backwards");
}

#[test]
fn keys_and_names_come_from_the_executable() {
    assert_eq!(
        exe_file_name(r"C:\Games\Example Game\ExampleGame.exe"),
        Some("ExampleGame.exe")
    );
    assert_eq!(exe_file_name(r"C:\Games\"), None);
    assert_eq!(exe_stem("examplegame.exe"), "examplegame");
    assert_eq!(exe_stem("tool"), "tool");
    assert_eq!(display_name("", "examplegame.exe"), "examplegame");
    assert_eq!(
        display_name("@%SystemRoot%\\System32\\x.dll,-1", "x.exe"),
        "x"
    );
    assert_eq!(display_name("Player", "player.exe"), "Player");
}

#[test]
fn this_process_has_a_key() {
    let key = app_key_for_pid(std::process::id()).expect("key of this process");
    assert!(key.ends_with(".exe"));
    assert_eq!(key, key.to_lowercase());
}

#[test]
fn a_process_whose_ancestor_is_captured_is_left_to_it() {
    let parents = std::collections::HashMap::from([(30, 20), (20, 10), (10, 0), (40, 10)]);
    let set = std::collections::HashSet::from([10, 30]);
    assert!(
        has_ancestor_in(30, &parents, &set),
        "its grandparent 10 already covers it"
    );
    assert!(!has_ancestor_in(10, &parents, &set));
    let only_child = std::collections::HashSet::from([30]);
    assert!(!has_ancestor_in(30, &parents, &only_child));
    let cycle = std::collections::HashMap::from([(1, 2), (2, 1)]);
    assert!(!has_ancestor_in(
        1,
        &cycle,
        &std::collections::HashSet::from([3])
    ));
}

#[test]
fn coroom_never_lists_itself() {
    use crate::apps::AppBackend;
    if let Ok(apps) = AppSessions.playing() {
        let own = std::process::id().to_string();
        assert!(apps.iter().all(|app| !app.streams.contains(&own)));
    }
}
