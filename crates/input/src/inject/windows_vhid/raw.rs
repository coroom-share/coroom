use super::*;

impl<D: VhidDevice> VhidGamepads<D> {
    pub fn connect_raw(&mut self, slot: u8, device: &GamepadDevice) -> Result<(), InputError> {
        let mut state = lock(&self.shared);
        let Some(current) = state.pads.get(&slot).map(|pad| pad.target) else {
            return Err(InputError::NoSuchSlot(slot));
        };
        if let GamepadTransport::Converted { reason } = &device.transport {
            return Err(InputError::Unsupported(reason.clone()));
        }
        let owner = state.pads.get(&slot).and_then(|pad| pad.owner);
        let summary = match &device.transport {
            GamepadTransport::Hid { descriptor, .. } => Some(
                hid::parse(descriptor).map_err(|err| InputError::Unsupported(err.to_string()))?,
            ),
            _ => None,
        };
        state.take_pad(slot);
        state.close_target(current)?;
        match &device.transport {
            GamepadTransport::Hid {
                descriptor,
                features,
            } => {
                let pad = driver_pad(slot)?;
                let spec = PadSpec {
                    vendor: device.vendor,
                    product: device.product,
                    version: device.version,
                    descriptor: descriptor.clone(),
                    neutral: Vec::new(),
                    features: features.iter().map(|(_, data)| data.clone()).collect(),
                };
                if let Err(err) = state.device.create(pad, &spec) {
                    state.reopen_converted(slot, owner)?;
                    return Err(err);
                }
                let mut raw = Pad::new(Target::Hid(pad));
                raw.owner = owner;
                raw.raw = summary.map(Raw::Hid);
                state.pads.insert(slot, raw);
                Ok(())
            }
            GamepadTransport::XInput => {
                let target = match state.open_target(slot, (device.vendor, device.product)) {
                    Ok(target) => target,
                    Err(err) => {
                        state.reopen_converted(slot, owner)?;
                        return Err(err);
                    }
                };
                let mut raw = Pad::new(target);
                raw.owner = owner;
                raw.raw = Some(Raw::XInput);
                state.pads.insert(slot, raw);
                let result = state.push(slot, Instant::now());
                self.shared.wake.notify_one();
                result
            }
            GamepadTransport::Converted { .. } => unreachable!("refused above"),
        }
    }

    pub fn raw_report(&mut self, slot: u8, data: &[u8]) -> Result<(), InputError> {
        let mut state = lock(&self.shared);
        let target = match state.pads.get(&slot) {
            Some(Pad {
                target,
                raw: Some(Raw::Hid(_)),
                ..
            }) => *target,
            _ => return Err(InputError::NoSuchSlot(slot)),
        };
        match target {
            Target::Hid(pad) => state.device.input(pad, data),
            Target::Xusb(_) => Ok(()),
        }
    }

    pub fn disconnect_raw(&mut self, slot: u8) -> Result<(), InputError> {
        let mut state = lock(&self.shared);
        let Some(pad) = state.pads.get(&slot) else {
            return Err(InputError::NoSuchSlot(slot));
        };
        if pad.raw.is_none() {
            return Ok(());
        }
        let (target, owner) = (pad.target, pad.owner);
        state.take_pad(slot);
        state.close_target(target)?;
        let result = state.reopen_converted(slot, owner);
        self.shared.wake.notify_one();
        result
    }
}
