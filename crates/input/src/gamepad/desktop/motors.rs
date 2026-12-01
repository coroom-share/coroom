use super::*;

pub struct GilrsMotors<'a> {
    pub gilrs: &'a mut Gilrs,
    pub id: GamepadId,
    pub effect: &'a mut Option<Effect>,
}

impl Motors for GilrsMotors<'_> {
    fn set(&mut self, rumble: Rumble) -> Result<(), String> {
        if !rumble.is_on() {
            *self.effect = None;
            return Ok(());
        }
        let motor = |kind| BaseEffect {
            kind,
            ..BaseEffect::default()
        };
        let effect = EffectBuilder::new()
            .add_effect(motor(BaseEffectType::Strong {
                magnitude: rumble.strong,
            }))
            .add_effect(motor(BaseEffectType::Weak {
                magnitude: rumble.weak,
            }))
            .gamepads(&[self.id])
            .finish(self.gilrs)
            .map_err(|err| match err {
                gilrs::ff::Error::FfNotSupported(_) => {
                    "it has no rumble (force feedback) or cannot be written to".to_owned()
                }
                gilrs::ff::Error::Disconnected(_) => "it disconnected".to_owned(),
                other => other.to_string(),
            })?;
        effect.play().map_err(|err| err.to_string())?;
        *self.effect = Some(effect);
        Ok(())
    }
}

pub const GILRS_FORCE_FEEDBACK: bool = !cfg!(target_os = "linux");

pub(super) fn gilrs_builder() -> GilrsBuilder {
    GilrsBuilder::new()
        .add_mappings(MAPPINGS)
        .with_force_feedback(GILRS_FORCE_FEEDBACK)
}

pub(super) struct SlotMotors {
    #[cfg(target_os = "linux")]
    pub(super) evdev: Option<EvdevMotors>,
    #[cfg(not(target_os = "linux"))]
    pub(super) effect: Option<Effect>,
}

impl SlotMotors {
    pub(super) fn new() -> Self {
        Self {
            #[cfg(target_os = "linux")]
            evdev: None,
            #[cfg(not(target_os = "linux"))]
            effect: None,
        }
    }

    pub(super) fn deliver(
        &mut self,
        state: &mut PadRumble,
        gilrs: &mut Gilrs,
        id: GamepadId,
        rumble: Rumble,
    ) {
        #[cfg(target_os = "linux")]
        {
            use gilrs::LinuxGamepadExt;
            let Some(node) = gilrs
                .connected_gamepad(id)
                .map(|pad| pad.devpath().to_owned())
            else {
                return;
            };
            let motors = self.evdev.get_or_insert_with(|| EvdevMotors::new(&node));
            if motors.node() != node {
                motors.follow(&node);
                state.forget();
            }
            state.deliver(motors, rumble);
        }
        #[cfg(not(target_os = "linux"))]
        state.deliver(
            &mut GilrsMotors {
                gilrs,
                id,
                effect: &mut self.effect,
            },
            rumble,
        );
    }
}

pub(super) fn rumble_help() -> &'static str {
    #[cfg(target_os = "linux")]
    {
        evdev_motors::RUMBLE_HELP
    }
    #[cfg(target_os = "windows")]
    {
        platform::RUMBLE_HELP
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        "this system does not make that gamepad vibrate"
    }
}

pub(super) fn slot_rumble(link: &dyn PadLink, slot: u8, raw: Option<&RawPad>) -> Rumble {
    if raw.is_some_and(|raw| raw.hid && link.raw(slot)) {
        Rumble::OFF
    } else {
        link.rumble(slot)
    }
}
