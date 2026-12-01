use coroom_desktop::ui::grants::{grants, permissions};
use coroom_session::Permissions;

#[test]
fn grants_are_said_with_catalog_words() {
    assert_eq!(grants(false, None, false), "view only");
    assert_eq!(grants(false, None, true), "voice");
    assert_eq!(
        grants(true, Some(2), true),
        "keyboard and mouse, controller as player 2, voice"
    );
    let host_view = Permissions {
        keyboard_mouse: true,
        gamepad_slot: None,
        voice: false,
        gamepad_raw: false,
    };
    assert_eq!(permissions(&host_view), "keyboard and mouse");
}
