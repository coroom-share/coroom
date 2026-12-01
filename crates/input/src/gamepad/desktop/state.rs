use super::*;

pub(super) fn instant_of(time: SystemTime) -> Instant {
    let now = Instant::now();
    match SystemTime::now().duration_since(time) {
        Ok(age) => now.checked_sub(age).unwrap_or(now),
        Err(_) => now,
    }
}

pub(super) fn key_of(gilrs: &Gilrs, id: GamepadId) -> PadKey {
    let pad = gilrs.gamepad(id);
    PadKey {
        vendor: pad.vendor_id().unwrap_or(0),
        product: pad.product_id().unwrap_or(0),
        name: pad.name().to_owned(),
    }
}

pub(super) type Held = (Vec<GamepadButton>, Vec<(GamepadAxis, i16)>);

pub(super) fn pause_events(slot: u8, held: Option<Held>) -> Vec<InputEvent> {
    let resumed = held.is_some();
    let (buttons, values) = held.unwrap_or_default();
    let released = GamepadButton::ALL
        .into_iter()
        .filter(|button| !resumed || buttons.contains(button))
        .map(|button| InputEvent::GamepadButton {
            slot,
            button,
            pressed: resumed,
        });
    let axes = GamepadAxis::ALL
        .into_iter()
        .map(|axis| InputEvent::GamepadAxis {
            slot,
            axis,
            value: values
                .iter()
                .find(|(held, _)| *held == axis)
                .map_or(0, |(_, value)| *value),
        });
    released.chain(axes).collect()
}

pub(super) fn held(gilrs: &Gilrs, id: GamepadId) -> Held {
    let pad = gilrs.gamepad(id);
    let buttons = [
        Button::South,
        Button::East,
        Button::West,
        Button::North,
        Button::LeftTrigger,
        Button::RightTrigger,
        Button::Select,
        Button::Start,
        Button::Mode,
        Button::LeftThumb,
        Button::RightThumb,
        Button::DPadUp,
        Button::DPadDown,
        Button::DPadLeft,
        Button::DPadRight,
    ]
    .into_iter()
    .filter(|held| pad.is_pressed(*held))
    .filter_map(button)
    .collect();
    let mut axes: Vec<(GamepadAxis, i16)> = [
        Axis::LeftStickX,
        Axis::LeftStickY,
        Axis::RightStickX,
        Axis::RightStickY,
    ]
    .into_iter()
    .filter_map(|held| Some((axis(held)?, stick_value(pad.value(held)))))
    .collect();
    for (trigger, held) in [
        (Button::LeftTrigger2, GamepadAxis::LeftTrigger),
        (Button::RightTrigger2, GamepadAxis::RightTrigger),
    ] {
        if let Some(data) = pad.button_data(trigger) {
            axes.push((held, trigger_value(data.value())));
        }
    }
    axes.retain(|(_, value)| *value != 0);
    (buttons, axes)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    Gilrs(GamepadId),
    Direct(u64),
}

pub(super) const NEEDS_FOCUS: bool = cfg!(target_os = "windows");

pub(super) fn rests(paused: bool, focused: bool, needs_focus: bool, system_pad: bool) -> bool {
    paused || (!focused && needs_focus && system_pad)
}

pub(super) type Listed = (GamepadId, PadKey, PadLooks);

pub(super) type Connected = (Source, PadKey, PadLooks);

pub(super) fn pick(
    choice: &PadChoice,
    connected: &[Connected],
    current: Option<Source>,
) -> Option<Source> {
    let current = current.and_then(|current| connected.iter().position(|(id, ..)| *id == current));
    pick_or_ask(
        choice,
        connected.iter().map(|(_, key, looks)| (key, *looks)),
        current,
    )
    .map(|index| connected[index].0)
}

pub(super) fn looks_of(gilrs: &Gilrs, id: GamepadId) -> PadLooks {
    #[cfg(target_os = "linux")]
    {
        use gilrs::LinuxGamepadExt;
        let pad = gilrs.gamepad(id);
        let mapped = pad.mapping_source() == gilrs::MappingSource::SdlMappings;
        let node = pad.devpath().to_owned();
        match evdev::Device::open(&node) {
            Ok(device) => PadLooks::from_codes(
                device
                    .supported_keys()
                    .into_iter()
                    .flat_map(|keys| keys.iter())
                    .map(|key| key.code()),
                mapped,
            ),
            Err(err) => {
                debug!(error = %err, node = %node.display(), "could not read which buttons it declares");
                PadLooks::Gamepad
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let pad = gilrs.gamepad(id);
        let mapped = pad.mapping_source() == gilrs::MappingSource::SdlMappings;
        if mapped || pad.uuid() == [0; 16] {
            PadLooks::Gamepad
        } else {
            PadLooks::Joystick
        }
    }
}
