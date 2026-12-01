use super::*;

impl VirtualPad {
    pub(super) fn new(device: VirtualDevice) -> Self {
        Self {
            device,
            dpad: [false; 4],
            rumble: UinputRumble::default(),
            ff_warned: false,
        }
    }

    pub(super) fn service_ff(&mut self, now: Instant) -> Result<Option<Rumble>, InputError> {
        let failed = |err: std::io::Error| InputError::Backend(format!("uinput (rumble): {err}"));
        for _ in 0..FF_READS {
            let mut fds = [rustix::event::PollFd::new(
                &self.device,
                rustix::event::PollFlags::IN,
            )];
            let ready = rustix::event::poll(&mut fds, Some(&rustix::event::Timespec::default()))
                .map_err(|err| failed(err.into()))?;
            if ready == 0 {
                break;
            }
            let events: Vec<evdev::InputEvent> =
                self.device.fetch_events().map_err(failed)?.collect();
            if events.is_empty() {
                break;
            }
            for event in events {
                match event.destructure() {
                    EventSummary::UInput(request, UInputCode::UI_FF_UPLOAD, _) => {
                        let mut upload = self.device.process_ff_upload(request).map_err(failed)?;
                        let effect = upload.effect();
                        match effect.kind {
                            FFEffectKind::Rumble {
                                strong_magnitude,
                                weak_magnitude,
                            } => {
                                self.rumble.upload(
                                    upload.effect_id(),
                                    Rumble::new(strong_magnitude, weak_magnitude),
                                    effect.replay.length,
                                    effect.replay.delay,
                                );
                                upload.set_retval(0);
                            }
                            _ => upload.set_retval(-rustix::io::Errno::INVAL.raw_os_error()),
                        }
                    }
                    EventSummary::UInput(request, UInputCode::UI_FF_ERASE, _) => {
                        let erase = self.device.process_ff_erase(request).map_err(failed)?;
                        self.rumble
                            .erase(i16::try_from(erase.effect_id()).unwrap_or(-1));
                    }
                    EventSummary::ForceFeedback(_, FFEffectCode::FF_GAIN, value) => {
                        self.rumble.set_gain(value);
                    }
                    EventSummary::ForceFeedback(_, code, value) => {
                        self.rumble
                            .play(i16::try_from(code.0).unwrap_or(-1), value, now);
                    }
                    _ => {}
                }
            }
        }
        Ok(self.rumble.poll(now))
    }

    pub(super) fn queue(&mut self, event: &InputEvent, out: &mut Vec<evdev::InputEvent>) {
        match *event {
            InputEvent::GamepadButton {
                button, pressed, ..
            } => {
                if let Some(code) = button_code(button) {
                    out.push(evdev::InputEvent::new(
                        EventType::KEY.0,
                        code.0,
                        i32::from(pressed),
                    ));
                    return;
                }
                let index = match button {
                    GamepadButton::DPadUp => 0,
                    GamepadButton::DPadDown => 1,
                    GamepadButton::DPadLeft => 2,
                    _ => 3,
                };
                self.dpad[index] = pressed;
                let [up, down, left, right] = self.dpad.map(i32::from);
                out.push(evdev::InputEvent::new(
                    EventType::ABSOLUTE.0,
                    AbsoluteAxisCode::ABS_HAT0X.0,
                    right - left,
                ));
                out.push(evdev::InputEvent::new(
                    EventType::ABSOLUTE.0,
                    AbsoluteAxisCode::ABS_HAT0Y.0,
                    down - up,
                ));
            }
            InputEvent::GamepadAxis { axis, value, .. } => {
                let (code, value) = axis_value(axis, value);
                out.push(evdev::InputEvent::new(EventType::ABSOLUTE.0, code.0, value));
            }
            _ => {}
        }
    }

    pub(super) fn flush(&mut self, events: &mut Vec<evdev::InputEvent>) -> Result<(), InputError> {
        if events.is_empty() {
            return Ok(());
        }
        let result = self
            .device
            .emit(events)
            .map_err(|err| InputError::Backend(format!("uinput: {err}")));
        events.clear();
        result
    }

    #[cfg(test)]
    pub(super) fn emit(&mut self, event: &InputEvent) -> Result<(), InputError> {
        let mut events = Vec::with_capacity(2);
        self.queue(event, &mut events);
        self.flush(&mut events)
    }
}

#[derive(Debug)]
pub(super) enum RawPad {
    Uhid(UhidPad),
    Usb(UsbPad),
}

impl RawPad {
    pub(super) fn create(slot: u8, device: &GamepadDevice) -> Result<RawPad, InputError> {
        if let Some(pad) = UhidPad::create_bound(slot, device)? {
            return Ok(RawPad::Uhid(pad));
        }
        match UsbPad::attach(slot, device) {
            Ok(pad) => Ok(RawPad::Usb(pad)),
            Err(err) => {
                warn!(
                    name = %device.name,
                    error = %err,
                    "the host driver for this gamepad only accepts a real USB device and it could not \
                     be attached as virtual USB"
                );
                UhidPad::create_virtual(slot, device).map(RawPad::Uhid)
            }
        }
    }

    pub(super) fn input(&mut self, data: &[u8]) -> Result<(), InputError> {
        match self {
            RawPad::Uhid(pad) => pad.input(data),
            RawPad::Usb(pad) => pad.input(data),
        }
    }

    pub(super) fn take_outputs(&self) -> Vec<Vec<u8>> {
        match self {
            RawPad::Uhid(pad) => pad.take_outputs(),
            RawPad::Usb(pad) => pad.take_outputs(),
        }
    }
}
