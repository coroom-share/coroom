use std::ffi::{CStr, CString};

use coroom_proto::hid::{self, HidSummary};
use hidapi::{BusType, DeviceInfo, HidApi, HidDevice};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_PropertyW, CM_Get_Device_Interface_PropertyW, CM_Get_Parent,
    CM_LOCATE_DEVNODE_NORMAL, CM_Locate_DevNodeW, CONFIGRET, CR_SUCCESS, GUID_DEVCLASS_HIDCLASS,
};
use windows::Win32::Devices::Properties::{
    DEVPKEY_Device_ClassGuid, DEVPKEY_Device_HardwareIds, DEVPKEY_Device_InstanceId,
    DEVPKEY_Device_Service, DEVPROPTYPE,
};
use windows::Win32::Foundation::DEVPROPKEY;
use windows::core::{GUID, PCWSTR};

use crate::InputError;
use crate::gamepad::dualsense::is_dualsense;
use crate::gamepad::{HidController, PadKey, RawAccess, is_xinput_path, usb_name};

mod device;
mod diagnostics;
mod origin;
mod scan;
pub use device::HidwinDevice;
use diagnostics::trace_collection;
pub use diagnostics::{report, snapshot};
pub use origin::HidOrigin;
pub use scan::controllers;

pub const HIDWIN_HELP: &str = "cannot open the gamepad raw and it goes converted; if another \
     app that manages controllers is open on this machine, close it (it may change the gamepad \
     mode) and reconnect it";

const GENERIC_DESKTOP: u16 = 0x01;
const CONTROLLER_USAGES: [u16; 3] = [0x04, 0x05, 0x08];

fn is_controller(info: &DeviceInfo) -> bool {
    info.usage_page() == GENERIC_DESKTOP && CONTROLLER_USAGES.contains(&info.usage())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HidwinInfo {
    pub path: CString,
    pub name: String,
    pub bus: u16,
    pub vendor: u16,
    pub product: u16,
    pub version: u16,
    pub descriptor: Vec<u8>,
    pub summary: HidSummary,
}

fn bus_code(info: &DeviceInfo) -> u16 {
    match info.bus_type() {
        BusType::Usb => 3,
        BusType::Bluetooth => 5,
        _ => 0,
    }
}

fn backend(err: impl std::fmt::Display) -> InputError {
    InputError::Backend(format!("hid: {err}"))
}

pub fn find(vendor: u16, product: u16) -> Option<HidwinInfo> {
    let api = HidApi::new().ok()?;
    if crate::hidtrace::enabled() {
        crate::hid_trace!(
            vendor = format_args!("{vendor:04x}"),
            product = format_args!("{product:04x}"),
            "looking for the raw gamepad"
        );
        for info in api.device_list().filter(|info| info.vendor_id() == vendor) {
            trace_collection(info, "of the vendor");
        }
    }
    let found = api
        .device_list()
        .filter(|info| info.vendor_id() == vendor && info.product_id() == product)
        .filter(|info| is_controller(info))
        .filter(|info| HidOrigin::of(info.path()).is_some_and(|origin| origin.from_device()))
        .find_map(|info| {
            let device = info.open_device(&api).ok()?;
            let mut buffer = vec![0u8; hid::MAX_DESCRIPTOR];
            let len = device.get_report_descriptor(&mut buffer).ok()?;
            buffer.truncate(len);
            let summary = hid::parse(&buffer).ok()?;
            if !summary.has_controller() {
                return None;
            }
            crate::hid_trace!(
                vendor = format_args!("{vendor:04x}"),
                product = format_args!("{product:04x}"),
                bytes = buffer.len(),
                fingerprint = %crate::hidtrace::fingerprint(&buffer),
                max_input = summary.max_input,
                report_ids = summary.report_ids,
                outputs = ?summary.outputs,
                features = ?summary.features,
                descriptor = %crate::hidtrace::hex(&buffer),
                "rebuilt descriptor of the chosen collection"
            );
            Some(HidwinInfo {
                path: info.path().to_owned(),
                name: usb_name(info.manufacturer_string(), info.product_string()),
                bus: bus_code(info),
                vendor,
                product,
                version: HidOrigin::of(info.path())
                    .and_then(|origin| origin.usb_revision())
                    .unwrap_or_else(|| info.release_number()),
                descriptor: buffer,
                summary,
            })
        });
    if found.is_none() {
        crate::hid_trace!(
            vendor = format_args!("{vendor:04x}"),
            product = format_args!("{product:04x}"),
            "no gamepad collection of that VID/PID could be opened raw"
        );
    }
    found
}

pub fn is_xinput(vendor: u16, product: u16) -> bool {
    HidApi::new().is_ok_and(|api| {
        api.device_list().any(|info| {
            info.vendor_id() == vendor
                && info.product_id() == product
                && is_xinput_path(info.path().to_bytes())
        })
    })
}
