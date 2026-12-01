use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Call {
    Create(u8, PadSpec),
    Destroy(u8),
    Input(u8, Vec<u8>),
    Activate(u8, u16, u16),
    Deactivate(u8),
    State(u8, XusbState),
}

#[derive(Debug, Clone)]
pub(super) struct FakeDevice {
    pub(super) calls: Arc<Mutex<Vec<Call>>>,
    pub(super) outputs: Arc<Mutex<Vec<DriverOutput>>>,
    pub(super) xusb: Vec<u8>,
    pub(super) reject_create: Arc<Mutex<bool>>,
    pub(super) rumble: Arc<Mutex<BTreeMap<u8, XusbRumble>>>,
}

impl FakeDevice {
    pub(super) fn with_xusb(slots: u8) -> Self {
        Self {
            calls: Arc::default(),
            outputs: Arc::default(),
            xusb: (0..slots).collect(),
            reject_create: Arc::default(),
            rumble: Arc::default(),
        }
    }

    pub(super) fn set_rumble(&self, xusb: u8, left: u8, right: u8) {
        let mut rumble = self.rumble.lock().unwrap();
        let entry = rumble.entry(xusb).or_default();
        entry.left = u16::from(left) * 257;
        entry.right = u16::from(right) * 257;
        entry.sequence += 1;
    }

    pub(super) fn reset_rumble(&self, xusb: u8) {
        let mut rumble = self.rumble.lock().unwrap();
        let entry = rumble.entry(xusb).or_default();
        entry.left = 0;
        entry.right = 0;
        entry.sequence += 1;
    }

    pub(super) fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }

    pub(super) fn clear(&self) {
        self.calls.lock().unwrap().clear();
    }

    pub(super) fn wait_for(&self, condition: impl Fn(&[Call]) -> bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < deadline {
            if condition(&self.calls.lock().unwrap()) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        false
    }

    pub(super) fn push(&self, call: Call) {
        self.calls.lock().unwrap().push(call);
    }
}

impl VhidDevice for FakeDevice {
    fn create(&mut self, pad: u8, spec: &PadSpec) -> Result<(), InputError> {
        assert!(pad < DRIVER_PADS);
        create_request(pad, spec)?;
        if *self.reject_create.lock().unwrap() && spec.vendor != 0 {
            return Err(InputError::Backend("VHF refuses".to_owned()));
        }
        self.push(Call::Create(pad, spec.clone()));
        Ok(())
    }

    fn destroy(&mut self, pad: u8) -> Result<(), InputError> {
        self.push(Call::Destroy(pad));
        Ok(())
    }

    fn input(&mut self, pad: u8, report: &[u8]) -> Result<(), InputError> {
        input_request(pad, report)?;
        self.push(Call::Input(pad, report.to_vec()));
        Ok(())
    }

    fn take_output(&mut self) -> Result<Option<DriverOutput>, InputError> {
        let mut outputs = self.outputs.lock().unwrap();
        Ok((!outputs.is_empty()).then(|| outputs.remove(0)))
    }

    fn xusb_slots(&self) -> Vec<u8> {
        self.xusb.clone()
    }

    fn xusb_activate(&mut self, slot: u8, vendor: u16, product: u16) -> Result<(), InputError> {
        assert!(self.xusb.contains(&slot));
        self.reset_rumble(slot);
        self.push(Call::Activate(slot, vendor, product));
        Ok(())
    }

    fn xusb_deactivate(&mut self, slot: u8) -> Result<(), InputError> {
        self.reset_rumble(slot);
        self.push(Call::Deactivate(slot));
        Ok(())
    }

    fn xusb_state(&mut self, slot: u8, state: &XusbState) -> Result<(), InputError> {
        self.push(Call::State(slot, *state));
        Ok(())
    }

    fn xusb_rumble(&mut self, slot: u8) -> Result<XusbRumble, InputError> {
        assert!(self.xusb.contains(&slot));
        Ok(self
            .rumble
            .lock()
            .unwrap()
            .get(&slot)
            .copied()
            .unwrap_or_default())
    }
}

pub(super) fn button(slot: u8, button: GamepadButton, pressed: bool) -> InputEvent {
    InputEvent::GamepadButton {
        slot,
        button,
        pressed,
    }
}

pub(super) fn axis(slot: u8, axis: GamepadAxis, value: i16) -> InputEvent {
    InputEvent::GamepadAxis { slot, axis, value }
}

pub(super) fn generic_neutral(pad: u8) -> Call {
    Call::Input(pad, PadReport::neutral().to_bytes().to_vec())
}
