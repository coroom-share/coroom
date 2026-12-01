use super::*;

#[derive(Debug, Clone)]
pub(super) enum Raw {
    Hid(HidSummary),
    XInput,
}

#[derive(Debug)]
pub(super) struct Pad {
    pub(super) target: Target,
    pub(super) report: PadReport,
    pub(super) pacer: ReportPacer,
    pub(super) owner: Option<GuestId>,
    pub(super) raw: Option<Raw>,
    pub(super) rumble_seen: Option<u32>,
    pub(super) rumble: Rumble,
}

impl Pad {
    pub(super) fn new(target: Target) -> Self {
        Self {
            target,
            report: PadReport::neutral(),
            pacer: ReportPacer::default(),
            owner: None,
            raw: None,
            rumble_seen: None,
            rumble: Rumble::OFF,
        }
    }

    pub(super) fn wire(&self) -> Wire {
        match self.target {
            Target::Xusb(_) => Wire::Xusb(self.report.to_xusb().to_bytes()),
            Target::Hid(_) => Wire::Hid(self.report.to_bytes()),
        }
    }

    pub(super) fn paced(&self) -> bool {
        !matches!(self.raw, Some(Raw::Hid(_)))
    }
}

pub(super) struct State<D> {
    pub(super) device: D,
    pub(super) pads: BTreeMap<u8, Pad>,
    pub(super) keepalive: Duration,
    pub(super) stop: bool,
    pub(super) outputs_failing: bool,
    pub(super) rumble_failing: bool,
    pub(super) rumble_stops: Vec<(u8, Rumble)>,
}

pub(super) struct Shared<D> {
    pub(super) state: Mutex<State<D>>,
    pub(super) wake: Condvar,
}

pub(super) fn lock<D>(shared: &Shared<D>) -> MutexGuard<'_, State<D>> {
    shared.state.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn send<D: VhidDevice>(
    device: &mut D,
    target: Target,
    wire: &Wire,
) -> Result<(), InputError> {
    match (target, wire) {
        (Target::Xusb(slot), Wire::Xusb(bytes)) => {
            let state = XusbState {
                buttons: u16::from_le_bytes([bytes[0], bytes[1]]),
                left_trigger: bytes[2],
                right_trigger: bytes[3],
                thumb_lx: i16::from_le_bytes([bytes[4], bytes[5]]),
                thumb_ly: i16::from_le_bytes([bytes[6], bytes[7]]),
                thumb_rx: i16::from_le_bytes([bytes[8], bytes[9]]),
                thumb_ry: i16::from_le_bytes([bytes[10], bytes[11]]),
            };
            device.xusb_state(slot, &state)
        }
        (Target::Hid(pad), Wire::Hid(bytes)) => device.input(pad, bytes),
        _ => Ok(()),
    }
}

impl<D: VhidDevice> State<D> {
    pub(super) fn push(&mut self, slot: u8, now: Instant) -> Result<(), InputError> {
        let State { device, pads, .. } = self;
        let Some(pad) = pads.get_mut(&slot) else {
            return Err(InputError::NoSuchSlot(slot));
        };
        if !pad.paced() {
            return Ok(());
        }
        if let Some(report) = pad.pacer.offer(pad.wire(), now) {
            send(device, pad.target, &report)?;
            pad.pacer.sent(report, now);
        }
        Ok(())
    }

    pub(super) fn flush_due(&mut self, now: Instant) -> Option<Instant> {
        let State {
            device,
            pads,
            keepalive,
            ..
        } = self;
        for (slot, pad) in pads.iter_mut().filter(|(_, pad)| pad.paced()) {
            let due = pad
                .pacer
                .take_due(now)
                .or_else(|| pad.pacer.take_keepalive(now, *keepalive));
            if let Some(report) = due {
                match send(device, pad.target, &report) {
                    Ok(()) => pad.pacer.sent(report, now),
                    Err(err) => tracing::warn!("virtual gamepad of slot {slot}: {err}"),
                }
            }
        }
        pads.values()
            .filter(|pad| pad.paced())
            .filter_map(|pad| {
                pad.pacer
                    .deadline()
                    .or_else(|| pad.pacer.keepalive_deadline(*keepalive))
            })
            .min()
    }

    pub(super) fn take_pad(&mut self, slot: u8) -> Option<Pad> {
        let pad = self.pads.remove(&slot)?;
        if pad.rumble.is_on() {
            self.rumble_stops.push((slot, Rumble::OFF));
        }
        Some(pad)
    }

    pub(super) fn free_xusb(&self) -> Option<u8> {
        self.device.xusb_slots().into_iter().find(|slot| {
            !self
                .pads
                .values()
                .any(|pad| pad.target == Target::Xusb(*slot))
        })
    }

    pub(super) fn open_target(
        &mut self,
        slot: u8,
        identity: (u16, u16),
    ) -> Result<Target, InputError> {
        if let Some(xusb) = self.free_xusb() {
            self.device.xusb_activate(xusb, identity.0, identity.1)?;
            return Ok(Target::Xusb(xusb));
        }
        if identity != (XBOX360_VENDOR, XBOX360_PRODUCT) {
            return Err(InputError::Unsupported(
                "no free Xbox 360 gamepad left on the host".to_owned(),
            ));
        }
        let pad = driver_pad(slot)?;
        self.device.create(pad, &PadSpec::generic())?;
        Ok(Target::Hid(pad))
    }

    pub(super) fn close_target(&mut self, target: Target) -> Result<(), InputError> {
        match target {
            Target::Xusb(slot) => self.device.xusb_deactivate(slot),
            Target::Hid(pad) => self.device.destroy(pad),
        }
    }

    pub(super) fn reopen_converted(
        &mut self,
        slot: u8,
        owner: Option<GuestId>,
    ) -> Result<(), InputError> {
        let target = self.open_target(slot, (XBOX360_VENDOR, XBOX360_PRODUCT))?;
        let mut pad = Pad::new(target);
        pad.owner = owner;
        self.pads.insert(slot, pad);
        self.push(slot, Instant::now())
    }
}
