use super::*;

pub(super) fn bound_driver(phys: &str) -> Option<(String, Option<String>)> {
    let entries = std::fs::read_dir("/sys/bus/hid/devices").ok()?;
    entries.flatten().find_map(|entry| {
        let uevent = std::fs::read_to_string(entry.path().join("uevent")).ok()?;
        uevent
            .lines()
            .any(|line| line.strip_prefix("HID_PHYS=") == Some(phys))
            .then(|| {
                let driver = std::fs::read_link(entry.path().join("driver"))
                    .ok()
                    .and_then(|link| {
                        link.file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                    });
                (entry.file_name().to_string_lossy().into_owned(), driver)
            })
    })
}

pub(super) fn uhid_error(err: std::io::Error) -> InputError {
    match err.kind() {
        ErrorKind::PermissionDenied | ErrorKind::NotFound => {
            InputError::Uinput(UHID_HELP.to_owned())
        }
        _ => InputError::Backend(format!("UHID: {err}")),
    }
}

pub struct UhidPad {
    file: File,
    stop: Arc<AtomicBool>,
    reader: Option<JoinHandle<()>>,
    outputs: Receiver<Vec<u8>>,
    reports: u32,
    slot: u8,
}

impl std::fmt::Debug for UhidPad {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UhidPad").finish_non_exhaustive()
    }
}

impl UhidPad {
    pub fn create(slot: u8, device: &GamepadDevice) -> Result<UhidPad, InputError> {
        match Self::create_bound(slot, device)? {
            Some(pad) => Ok(pad),
            None => Self::create_virtual(slot, device),
        }
    }

    pub fn create_bound(slot: u8, device: &GamepadDevice) -> Result<Option<UhidPad>, InputError> {
        let (descriptor, features) = hid_parts(device)?;
        let phys = format!("coroom/slot-{slot}");
        let Some(file) = open_bound(slot, device, &phys, descriptor, features)? else {
            return Ok(None);
        };
        Self::start(slot, device, &phys, file, features).map(Some)
    }

    pub fn create_virtual(slot: u8, device: &GamepadDevice) -> Result<UhidPad, InputError> {
        let (descriptor, features) = hid_parts(device)?;
        let phys = format!("coroom/slot-{slot}");
        let mut virtual_device = device.clone();
        virtual_device.bus = BUS_VIRTUAL;
        let Some(file) = open_bound(slot, &virtual_device, &phys, descriptor, features)? else {
            return Err(no_driver(device));
        };
        info!(
            slot,
            name = %device.name,
            vendor = format_args!("{:04x}", device.vendor),
            product = format_args!("{:04x}", device.product),
            "{NO_DRIVER_ON_USB}"
        );
        Self::start(slot, &virtual_device, &phys, file, features)
    }

    pub(super) fn start(
        slot: u8,
        device: &GamepadDevice,
        phys: &str,
        file: File,
        features: &[(u8, Vec<u8>)],
    ) -> Result<UhidPad, InputError> {
        crate::hid_trace!(
            slot,
            bus = format_args!("{:04x}", device.bus),
            device = ?bound_driver(phys),
            "host driver for the gamepad"
        );
        let features: BTreeMap<u8, Vec<u8>> = features.iter().cloned().collect();
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, outputs) = unbounded();
        let reader = {
            let file = file.try_clone().map_err(uhid_error)?;
            let stop = Arc::clone(&stop);
            thread::Builder::new()
                .name("uhid".into())
                .spawn(move || serve(file, &features, &stop, &tx))
                .map_err(|err| InputError::Backend(format!("uhid thread: {err}")))?
        };
        debug!(slot, name = %device.name, bus = device.bus, "raw gamepad over UHID");
        Ok(UhidPad {
            file,
            stop,
            reader: Some(reader),
            outputs,
            reports: 0,
            slot,
        })
    }

    pub fn input(&mut self, data: &[u8]) -> Result<(), InputError> {
        let result = write_event(&mut self.file, &input2_event(data));
        if self.reports < crate::hidtrace::REPORTS || result.is_err() {
            self.reports = self.reports.saturating_add(1);
            crate::hid_trace!(
                slot = self.slot,
                n = self.reports,
                error = ?result.as_ref().err(),
                data = %crate::hidtrace::hex(data),
                "UHID_INPUT2"
            );
        }
        result
    }

    pub fn take_outputs(&self) -> Vec<Vec<u8>> {
        self.outputs.try_iter().collect()
    }
}

impl Drop for UhidPad {
    fn drop(&mut self) {
        crate::hid_trace!(slot = self.slot, "UHID_DESTROY");
        let _ = write_event(&mut self.file, &event(UHID_DESTROY));
        self.stop.store(true, Ordering::Release);
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}
