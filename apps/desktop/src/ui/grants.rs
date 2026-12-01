use coroom_session::Permissions;
use coroom_session::input::capture::Allowed;

pub fn grants(keyboard_mouse: bool, slot: Option<u8>, voice: bool) -> String {
    let parts: Vec<String> = [
        keyboard_mouse.then(|| t!("grants-keyboard-mouse").to_owned()),
        slot.map(|slot| t!("grants-controller-slot", slot = slot)),
        voice.then(|| t!("grants-voice").to_owned()),
    ]
    .into_iter()
    .flatten()
    .collect();
    if parts.is_empty() {
        t!("grants-view-only").to_owned()
    } else {
        parts.join(", ")
    }
}

pub fn permissions(permissions: &Permissions) -> String {
    grants(
        permissions.keyboard_mouse,
        permissions.gamepad_slot,
        permissions.voice,
    )
}

pub fn allowed(allowed: &Allowed, voice: bool) -> String {
    grants(allowed.keyboard_mouse, allowed.gamepad_slot, voice)
}
