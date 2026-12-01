use super::*;

pub(super) fn trace_collection(info: &DeviceInfo, why: &str) {
    if !crate::hidtrace::enabled() {
        return;
    }
    let origin = HidOrigin::of(info.path());
    crate::hid_trace!(
        why,
        vendor = format_args!("{:04x}", info.vendor_id()),
        product = format_args!("{:04x}", info.product_id()),
        version_number = format_args!("{:04x}", info.release_number()),
        usb_revision = ?origin.as_ref().and_then(HidOrigin::usb_revision).map(|rev| format!("{rev:04x}")),
        manufacturer = ?info.manufacturer_string(),
        product_string = ?info.product_string(),
        serial = info.serial_number().is_some_and(|serial| !serial.is_empty()),
        usage_page = format_args!("{:04x}", info.usage_page()),
        usage = format_args!("{:04x}", info.usage()),
        interface = info.interface_number(),
        bus = ?info.bus_type(),
        controller = is_controller(info),
        xinput = is_xinput_path(info.path().to_bytes()),
        parent = ?origin.as_ref().map(|origin| &origin.parent),
        parent_service = ?origin.as_ref().and_then(|origin| origin.service.as_deref()),
        parent_hardware_ids = ?origin.as_ref().map(|origin| &origin.hardware_ids),
        from_device = origin.as_ref().is_some_and(HidOrigin::from_device),
        path = %info.path().to_string_lossy(),
        "HID collection"
    );
}

pub fn snapshot() -> Vec<(u16, u16, String)> {
    let Ok(api) = HidApi::new() else {
        return Vec::new();
    };
    api.device_list()
        .filter(|info| is_controller(info))
        .map(|info| {
            (
                info.vendor_id(),
                info.product_id(),
                info.path().to_string_lossy().into_owned(),
            )
        })
        .collect()
}

pub fn report() -> Vec<String> {
    let Ok(api) = HidApi::new() else {
        return vec!["could not list the HID devices".to_owned()];
    };
    let lines: Vec<String> = api
        .device_list()
        .filter(|info| is_controller(info))
        .map(|info| {
            let name = info.product_string().unwrap_or_default();
            let id = format!("{:04x}:{:04x}", info.vendor_id(), info.product_id());
            let xinput = if is_xinput_path(info.path().to_bytes()) {
                ", marked for XInput"
            } else {
                ""
            };
            match HidOrigin::of(info.path()) {
                Some(origin) => format!(
                    "\"{name}\" {id}{xinput}: parent {} (class {:?}, driver {}): {}",
                    origin.parent,
                    origin.class,
                    origin.service.as_deref().unwrap_or("?"),
                    if origin.from_device() {
                        "the gamepad provides it, it goes as is"
                    } else if xinput.is_empty() {
                        "another driver built it, it goes converted"
                    } else {
                        "another driver built it, it goes as Xbox 360 (XInput)"
                    }
                ),
                None => format!("\"{name}\" {id}{xinput}: Windows does not say whose it is"),
            }
        })
        .collect();
    if lines.is_empty() {
        vec!["no HID gamepad connected".to_owned()]
    } else {
        lines
    }
}
