use super::*;
use crate::gamepad::dualsense::{PadState, is_dualsense};

pub(super) struct RawFlags {
    pub(super) stop: Arc<AtomicBool>,
    pub(super) paused: Arc<AtomicBool>,
    pub(super) declared: Arc<Mutex<Option<PadData>>>,
}

pub(super) fn raw_loop(
    mut reader: platform::Device,
    info: platform::Info,
    slot: u8,
    link: &Arc<dyn PadLink>,
    flags: &RawFlags,
    direct: bool,
) {
    let RawFlags {
        stop,
        paused,
        declared,
    } = flags;
    let direct = direct && is_dualsense(info.vendor, info.product);
    let mut converted = PadState::default();
    let features = reader.read_features(&info.summary);
    for (id, data) in &features {
        crate::hid_trace!(slot, id, bytes = data.len(), data = %crate::hidtrace::hex(data), "feature report read");
    }
    crate::hid_trace!(
        slot,
        name = %info.name,
        vendor = format_args!("{:04x}", info.vendor),
        product = format_args!("{:04x}", info.product),
        version = format_args!("{:04x}", info.version),
        bus = info.bus,
        bytes = info.descriptor.len(),
        fingerprint = %crate::hidtrace::fingerprint(&info.descriptor),
        "identity sent to the host"
    );
    info!(
        slot,
        name = %info.name,
        vendor = format_args!("{:04x}", info.vendor),
        product = format_args!("{:04x}", info.product),
        bytes = info.descriptor.len(),
        "gamepad in the slot, raw over HID"
    );
    let device = PadData::Device {
        slot,
        device: GamepadDevice {
            name: info.name.clone(),
            vendor: info.vendor,
            product: info.product,
            version: info.version,
            bus: info.bus,
            transport: GamepadTransport::Hid {
                descriptor: info.descriptor.clone(),
                features,
            },
        },
    };
    *declared.lock().unwrap_or_else(PoisonError::into_inner) = Some(device.clone());
    link.pad(device);
    let mut buffer = vec![0u8; coroom_proto::hid::MAX_REPORT_BYTES];
    let mut last: Option<Vec<u8>> = None;
    let mut since = std::time::Instant::now();
    let mut traced = 0u32;
    while !stop.load(Ordering::Acquire) {
        let timeout = RESEND.as_millis() as u32;
        match reader.read_report(&mut buffer, timeout) {
            Ok(Some(len)) => {
                let data = buffer[..len].to_vec();
                if traced < crate::hidtrace::REPORTS {
                    traced += 1;
                    crate::hid_trace!(slot, n = traced, sent = link.raw(slot), data = %crate::hidtrace::hex(&data), "input report read from the gamepad");
                }
                let (raw, live) = (link.raw(slot), !paused.load(Ordering::Acquire));
                if raw && live {
                    link.pad(PadData::Report {
                        slot,
                        data: data.clone(),
                    });
                }
                if direct {
                    let sends = live && !raw;
                    let next = if sends {
                        PadState::decode(info.bus, &data)
                    } else {
                        Some(PadState::default())
                    };
                    if let Some(next) = next {
                        if sends {
                            converted.changes(slot, &next, |event| link.event(event));
                        }
                        converted = next;
                    }
                }
                last = Some(data);
                since = std::time::Instant::now();
            }
            Ok(None) => {}
            Err(err) => {
                crate::hid_trace!(slot, error = %err, "raw reading broke (was the gamepad enumerated again?)");
                warn!(
                    error = %err,
                    name = %info.name,
                    "the gamepad is no longer read raw: nothing arrives from it until it is \
                     reconnected"
                );
                return;
            }
        }
        if since.elapsed() >= RESEND
            && let Some(data) = &last
            && link.raw(slot)
            && !paused.load(Ordering::Acquire)
        {
            link.pad(PadData::Report {
                slot,
                data: data.clone(),
            });
            since = std::time::Instant::now();
        }
    }
}
