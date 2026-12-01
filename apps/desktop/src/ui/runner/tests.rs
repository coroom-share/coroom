use super::*;

#[test]
fn keys_have_short_names() {
    assert_eq!(key_name(KeyCode::KeyA), "A");
    assert_eq!(key_name(KeyCode::Digit5), "5");
    assert_eq!(key_name(KeyCode::F12), "F12");
    assert_eq!(key_name(KeyCode::CapsLock), "CapsLock");
    assert!(keycode_from_name(&key_name(KeyCode::CapsLock)).is_some());
    let keys = shortcut_keys(&Shortcuts {
        immersive: 'K',
        ..Shortcuts::default()
    });
    assert_eq!(keys.immersive, KeyCode::KeyK);
    assert_eq!(keys.overlay, KeyCode::KeyS);
    assert_eq!(keys.chat, KeyCode::KeyC);
    assert_eq!(keys.release, KeyCode::KeyR);
}
