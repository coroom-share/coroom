use super::*;

fn access(vendor: u16, product: u16) -> RawAccess {
    match find(vendor, product) {
        Some(info) if HidwinDevice::open(&info).is_ok() => RawAccess::Open,
        Some(_) => RawAccess::Refused,
        None => RawAccess::Missing,
    }
}

pub fn controllers(previous: &[HidController]) -> Vec<HidController> {
    let api = match HidApi::new() {
        Ok(api) => api,
        Err(err) => {
            tracing::warn!(error = %err, "could not list the HID devices");
            return Vec::new();
        }
    };
    api.device_list()
        .filter(|info| is_controller(info))
        .map(|info| {
            let (vendor, product) = (info.vendor_id(), info.product_id());
            let id = crate::hidtrace::hash(info.path().to_bytes());
            let known = previous
                .iter()
                .find(|seen| seen.id == id && seen.access == RawAccess::Open);
            HidController {
                id,
                key: PadKey {
                    vendor,
                    product,
                    name: usb_name(info.manufacturer_string(), info.product_string()),
                },
                bus: bus_code(info),
                from_device: HidOrigin::of(info.path()).is_some_and(|origin| origin.from_device()),
                access: match known {
                    Some(seen) => seen.access,
                    None if is_dualsense(vendor, product) => access(vendor, product),
                    None => RawAccess::Unprobed,
                },
            }
        })
        .collect()
}
