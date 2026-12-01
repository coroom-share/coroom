use super::super::*;

#[test]
fn a_system_gamepad_rests_when_the_window_loses_focus_where_it_needs_focus() {
    assert!(
        rests(true, true, false, false),
        "a pause rests every gamepad"
    );
    assert!(rests(false, false, true, true));
    assert!(!rests(false, true, true, true));
    assert!(
        !rests(false, false, true, false),
        "a gamepad read over HID, or none, keeps going"
    );
    assert!(
        !rests(false, false, false, true),
        "where input does not need focus"
    );
    assert_eq!(NEEDS_FOCUS, cfg!(target_os = "windows"));
}
