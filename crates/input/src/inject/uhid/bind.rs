use super::*;

pub(super) fn write_event(file: &mut File, event: &[u8]) -> Result<(), InputError> {
    match file.write(event) {
        Ok(written) if written == event.len() => Ok(()),
        Ok(written) => Err(InputError::Backend(format!(
            "UHID wrote {written} of {} bytes",
            event.len()
        ))),
        Err(err) => Err(uhid_error(err)),
    }
}

pub(super) fn open_bound(
    slot: u8,
    device: &GamepadDevice,
    phys: &str,
    descriptor: &[u8],
    features: &[(u8, Vec<u8>)],
) -> Result<Option<File>, InputError> {
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(UHID_PATH)
        .map_err(uhid_error)?;
    crate::hid_trace!(
        slot,
        name = %device.name,
        phys = %phys,
        uniq = "",
        rd_size = descriptor.len().min(DATA_MAX),
        bus = format_args!("{:04x}", device.bus),
        vendor = format_args!("{:04x}", device.vendor),
        product = format_args!("{:04x}", device.product),
        version = format_args!("{:04x}", device.version),
        country = 0,
        fingerprint = %crate::hidtrace::fingerprint(descriptor),
        features = ?features.iter().map(|(id, data)| (id, crate::hidtrace::hex(data))).collect::<Vec<_>>(),
        rd_data = %crate::hidtrace::hex(descriptor),
        "UHID_CREATE2"
    );
    write_event(&mut file, &create2_event(device, phys, descriptor))?;
    if wait_start(&mut file, BIND_WAIT)? {
        return Ok(Some(file));
    }
    crate::hid_trace!(
        slot,
        bus = format_args!("{:04x}", device.bus),
        device = ?bound_driver(phys),
        "no driver took the device"
    );
    let _ = write_event(&mut file, &event(UHID_DESTROY));
    Ok(None)
}

pub(super) fn wait_start(file: &mut File, wait: Duration) -> Result<bool, InputError> {
    let deadline = Instant::now() + wait;
    let mut buffer = vec![0u8; EVENT_SIZE];
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(false);
        }
        let left = left.min(Duration::from_millis(100));
        let timeout = rustix::time::Timespec {
            tv_sec: 0,
            tv_nsec: i64::from(left.subsec_nanos()).max(1),
        };
        let mut fds = [rustix::event::PollFd::new(
            &*file,
            rustix::event::PollFlags::IN,
        )];
        match rustix::event::poll(&mut fds, Some(&timeout)) {
            Ok(0) | Err(rustix::io::Errno::INTR) => continue,
            Ok(_) => {}
            Err(err) => return Err(InputError::Backend(format!("UHID: {err}"))),
        }
        let read = match file.read(&mut buffer) {
            Ok(read) => read,
            Err(err) if err.kind() == ErrorKind::WouldBlock => continue,
            Err(err) => return Err(uhid_error(err)),
        };
        trace_kernel_event(&buffer[..read]);
        if read >= 4 && get_u32(&buffer, 0) == UHID_START {
            return Ok(true);
        }
    }
}

pub(super) type Feature = (u8, Vec<u8>);

pub(super) fn hid_parts(device: &GamepadDevice) -> Result<(&[u8], &[Feature]), InputError> {
    match &device.transport {
        GamepadTransport::Hid {
            descriptor,
            features,
        } => Ok((descriptor, features)),
        _ => Err(InputError::Backend(
            "UHID only recreates HID gamepads".to_owned(),
        )),
    }
}

pub(super) fn no_driver(device: &GamepadDevice) -> InputError {
    InputError::Backend(format!(
        "UHID: no host driver took the gamepad \"{}\" ({:04x}:{:04x})",
        device.name, device.vendor, device.product
    ))
}
