use std::collections::BTreeMap;

use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CM_Get_Device_Interface_List_SizeW,
    CM_Get_Device_Interface_ListW, CR_BUFFER_SMALL, CR_SUCCESS,
};
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::core::{GUID, PCWSTR};

use super::{
    DriverInfo, DriverOp, DriverOutput, INTERFACE_GUID, KIND_CONTROL, KIND_XUSB, MAX_REPORT,
    PROTOCOL_VERSION, PadSpec, VhidDevice, VhidGamepads, XusbRumble, XusbState, create_request,
    driver_error, input_request, ioctl, not_installed_error, parse_output, size,
};
use crate::InputError;

mod device;
mod handle;
use handle::*;

#[derive(Debug)]
pub struct DriverHandle {
    control: OwnedHandle,
    xusb: BTreeMap<u8, OwnedHandle>,
}

impl DriverHandle {
    pub fn open() -> Result<Self, InputError> {
        let mut control = None;
        let mut xusb = BTreeMap::new();
        let mut problem = None;
        for path in interfaces()? {
            let handle = match open_path(&path) {
                Ok(handle) => handle,
                Err(err) => {
                    problem = Some(driver_error(
                        DriverOp::Open,
                        None,
                        win32_code(&err),
                        &err.message(),
                    ));
                    continue;
                }
            };
            match info(&handle) {
                Ok(info) if info.kind == KIND_CONTROL => control = Some(handle),
                Ok(info) if info.kind == KIND_XUSB => {
                    xusb.insert(info.slot, handle);
                }
                Ok(_) => {}
                Err(err) => problem = Some(err),
            }
        }
        match control {
            Some(control) => Ok(Self { control, xusb }),
            None => Err(problem.unwrap_or_else(not_installed_error)),
        }
    }

    fn xusb(&self, slot: u8) -> Result<&OwnedHandle, InputError> {
        self.xusb
            .get(&slot)
            .ok_or_else(|| InputError::NoSuchSlot(slot + 1))
    }
}

pub fn open() -> Result<VhidGamepads<DriverHandle>, InputError> {
    let device = DriverHandle::open()?;
    tracing::info!(
        "virtual gamepad: coroomvhid driver, protocol {PROTOCOL_VERSION}, Xbox 360 {:?}",
        device.xusb_slots()
    );
    VhidGamepads::with_device(device)
}

pub fn ready() -> Result<(), String> {
    DriverHandle::open()
        .map(drop)
        .map_err(|err| err.to_string())
}

pub fn status() -> String {
    match DriverHandle::open() {
        Ok(device) => format!(
            "gamepads: coroomvhid driver (protocol {PROTOCOL_VERSION}): raw gamepads (HID) \
             and {} Xbox 360 gamepads",
            device.xusb_slots().len()
        ),
        Err(err) => format!("gamepads: {err}"),
    }
}
