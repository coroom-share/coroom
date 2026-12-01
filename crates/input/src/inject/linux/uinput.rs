use super::*;

pub(super) struct VirtualPad {
    pub(super) device: VirtualDevice,
    pub(super) dpad: [bool; 4],
    pub(super) rumble: UinputRumble,
    pub(super) ff_warned: bool,
}

pub const FF_EFFECTS_MAX: u32 = 16;

pub(super) const FF_READS: usize = 8;

pub(super) fn uinput_error(err: std::io::Error) -> InputError {
    match err.kind() {
        std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::NotFound => {
            InputError::Uinput(UINPUT_HELP.to_owned())
        }
        _ => InputError::Uinput(format!("could not create the virtual gamepad: {err}")),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PadIdentity {
    pub name: String,
    pub vendor: u16,
    pub product: u16,
    pub version: u16,
}

impl PadIdentity {
    pub fn converted(slot: u8) -> Self {
        Self {
            name: format!("coroom Gamepad {slot}"),
            vendor: GAMEPAD_VENDOR,
            product: GAMEPAD_PRODUCT,
            version: 0x0110,
        }
    }
}

pub fn create_gamepad(slot: u8) -> Result<VirtualDevice, InputError> {
    create_gamepad_as(&PadIdentity::converted(slot))
}

pub const UINPUT_NAME_MAX: usize = 78;

pub fn uinput_name(name: &str) -> String {
    let name = coroom_proto::control::display_text(name, UINPUT_NAME_MAX);
    if name.trim().is_empty() {
        "coroom Gamepad".to_owned()
    } else {
        name
    }
}

pub fn create_gamepad_as(identity: &PadIdentity) -> Result<VirtualDevice, InputError> {
    let name = uinput_name(&identity.name);
    let mut keys = AttributeSet::<KeyCode>::new();
    for key in [
        KeyCode::BTN_SOUTH,
        KeyCode::BTN_EAST,
        KeyCode::BTN_NORTH,
        KeyCode::BTN_WEST,
        KeyCode::BTN_TL,
        KeyCode::BTN_TR,
        KeyCode::BTN_SELECT,
        KeyCode::BTN_START,
        KeyCode::BTN_MODE,
        KeyCode::BTN_THUMBL,
        KeyCode::BTN_THUMBR,
    ] {
        keys.insert(key);
    }
    let stick = AbsInfo::new(0, -32768, 32767, 16, 128, 0);
    let trigger = AbsInfo::new(0, 0, 255, 0, 0, 0);
    let hat = AbsInfo::new(0, -1, 1, 0, 0, 0);
    let mut builder = VirtualDevice::builder()
        .map_err(uinput_error)?
        .name(&name)
        .input_id(InputId::new(
            BusType::BUS_USB,
            identity.vendor,
            identity.product,
            identity.version,
        ))
        .with_keys(&keys)
        .map_err(uinput_error)?;
    for (axis, info) in [
        (AbsoluteAxisCode::ABS_X, stick),
        (AbsoluteAxisCode::ABS_Y, stick),
        (AbsoluteAxisCode::ABS_RX, stick),
        (AbsoluteAxisCode::ABS_RY, stick),
        (AbsoluteAxisCode::ABS_Z, trigger),
        (AbsoluteAxisCode::ABS_RZ, trigger),
        (AbsoluteAxisCode::ABS_HAT0X, hat),
        (AbsoluteAxisCode::ABS_HAT0Y, hat),
    ] {
        builder = builder
            .with_absolute_axis(&evdev::UinputAbsSetup::new(axis, info))
            .map_err(uinput_error)?;
    }
    let mut ff = AttributeSet::<FFEffectCode>::new();
    ff.insert(FFEffectCode::FF_RUMBLE);
    ff.insert(FFEffectCode::FF_GAIN);
    builder = builder
        .with_ff(&ff)
        .map_err(uinput_error)?
        .with_ff_effects_max(FF_EFFECTS_MAX);
    builder.build().map_err(uinput_error)
}

pub(super) fn button_code(button: GamepadButton) -> Option<KeyCode> {
    Some(match button {
        GamepadButton::A => KeyCode::BTN_SOUTH,
        GamepadButton::B => KeyCode::BTN_EAST,
        GamepadButton::X => KeyCode::BTN_NORTH,
        GamepadButton::Y => KeyCode::BTN_WEST,
        GamepadButton::LeftBumper => KeyCode::BTN_TL,
        GamepadButton::RightBumper => KeyCode::BTN_TR,
        GamepadButton::Back => KeyCode::BTN_SELECT,
        GamepadButton::Start => KeyCode::BTN_START,
        GamepadButton::Guide => KeyCode::BTN_MODE,
        GamepadButton::LeftStick => KeyCode::BTN_THUMBL,
        GamepadButton::RightStick => KeyCode::BTN_THUMBR,
        GamepadButton::DPadUp
        | GamepadButton::DPadDown
        | GamepadButton::DPadLeft
        | GamepadButton::DPadRight => return None,
    })
}

pub fn axis_value(axis: GamepadAxis, value: i16) -> (AbsoluteAxisCode, i32) {
    let flip = |value: i16| -i32::from(value).clamp(-32767, 32767);
    match axis {
        GamepadAxis::LeftX => (AbsoluteAxisCode::ABS_X, i32::from(value)),
        GamepadAxis::LeftY => (AbsoluteAxisCode::ABS_Y, flip(value)),
        GamepadAxis::RightX => (AbsoluteAxisCode::ABS_RX, i32::from(value)),
        GamepadAxis::RightY => (AbsoluteAxisCode::ABS_RY, flip(value)),
        GamepadAxis::LeftTrigger => (
            AbsoluteAxisCode::ABS_Z,
            i32::from(value.max(0)) * 255 / 32767,
        ),
        GamepadAxis::RightTrigger => (
            AbsoluteAxisCode::ABS_RZ,
            i32::from(value.max(0)) * 255 / 32767,
        ),
    }
}
