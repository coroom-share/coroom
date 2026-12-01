use super::*;

pub(super) const X_USERS: usize = 4;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct XReading {
    pub(super) buttons: u16,
    pub(super) left_trigger: u8,
    pub(super) right_trigger: u8,
    pub(super) thumbs: [i16; 4],
}

pub(super) const X_BUTTONS: [(u16, GamepadButton); 15] = [
    (0x0001, GamepadButton::DPadUp),
    (0x0002, GamepadButton::DPadDown),
    (0x0004, GamepadButton::DPadLeft),
    (0x0008, GamepadButton::DPadRight),
    (0x0010, GamepadButton::Start),
    (0x0020, GamepadButton::Back),
    (0x0040, GamepadButton::LeftStick),
    (0x0080, GamepadButton::RightStick),
    (0x0100, GamepadButton::LeftBumper),
    (0x0200, GamepadButton::RightBumper),
    (0x0400, GamepadButton::Guide),
    (0x1000, GamepadButton::A),
    (0x2000, GamepadButton::B),
    (0x4000, GamepadButton::X),
    (0x8000, GamepadButton::Y),
];

pub(super) fn x_axes(reading: &XReading) -> [(GamepadAxis, i16); 6] {
    let stick = |value: i16| stick_value(f32::from(value) / f32::from(i16::MAX));
    let trigger = |value: u8| trigger_value(f32::from(value) / f32::from(u8::MAX));
    let [lx, ly, rx, ry] = reading.thumbs;
    [
        (GamepadAxis::LeftX, stick(lx)),
        (GamepadAxis::LeftY, stick(ly)),
        (GamepadAxis::RightX, stick(rx)),
        (GamepadAxis::RightY, stick(ry)),
        (GamepadAxis::LeftTrigger, trigger(reading.left_trigger)),
        (GamepadAxis::RightTrigger, trigger(reading.right_trigger)),
    ]
}

pub(super) fn x_changes(slot: u8, before: &XReading, now: &XReading) -> Vec<InputEvent> {
    let buttons = X_BUTTONS
        .into_iter()
        .filter(|(bit, _)| (before.buttons ^ now.buttons) & bit != 0)
        .map(|(bit, button)| InputEvent::GamepadButton {
            slot,
            button,
            pressed: now.buttons & bit != 0,
        });
    let axes = x_axes(before)
        .into_iter()
        .zip(x_axes(now))
        .filter(|((_, old), (_, new))| old != new)
        .map(|(_, (axis, value))| InputEvent::GamepadAxis { slot, axis, value });
    buttons.chain(axes).collect()
}

pub(super) fn x_user(
    connected: [bool; X_USERS],
    moved: [bool; X_USERS],
    system_moved: bool,
    current: Option<usize>,
) -> Option<usize> {
    if let Some(user) = current.filter(|user| connected[*user]) {
        return Some(user);
    }
    let only = |flags: [bool; X_USERS]| {
        let mut set = (0..X_USERS).filter(|user| flags[*user]);
        match (set.next(), set.next()) {
            (Some(user), None) => Some(user),
            _ => None,
        }
    };
    only(connected).or_else(|| {
        let moved = std::array::from_fn(|user| moved[user] && connected[user]);
        system_moved.then(|| only(moved)).flatten()
    })
}
