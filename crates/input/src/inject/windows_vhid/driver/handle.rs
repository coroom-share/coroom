use super::*;

pub(super) fn win32_code(err: &windows::core::Error) -> Option<u32> {
    let code = err.code().0 as u32;
    (code & 0xFFFF_0000 == 0x8007_0000).then_some(code & 0xFFFF)
}

#[derive(Debug)]
pub(super) struct OwnedHandle(HANDLE);

unsafe impl Send for OwnedHandle {}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

pub(super) fn open_path(path: &[u16]) -> Result<OwnedHandle, windows::core::Error> {
    unsafe {
        CreateFileW(
            PCWSTR(path.as_ptr()),
            (GENERIC_READ | GENERIC_WRITE).0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    }
    .map(OwnedHandle)
}

pub(super) fn control(
    handle: &OwnedHandle,
    code: u32,
    input: &[u8],
    output: &mut [u8],
) -> Result<usize, windows::core::Error> {
    let mut returned = 0u32;
    unsafe {
        DeviceIoControl(
            handle.0,
            code,
            (!input.is_empty()).then_some(input.as_ptr().cast()),
            input.len() as u32,
            (!output.is_empty()).then_some(output.as_mut_ptr().cast()),
            output.len() as u32,
            Some(&mut returned),
            None,
        )
    }?;
    Ok(returned as usize)
}

pub(super) fn interfaces() -> Result<Vec<Vec<u16>>, InputError> {
    let guid = GUID::from_u128(INTERFACE_GUID);
    for _ in 0..4 {
        let mut len = 0u32;
        let result = unsafe {
            CM_Get_Device_Interface_List_SizeW(
                &mut len,
                &guid,
                PCWSTR::null(),
                CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
            )
        };
        if result != CR_SUCCESS {
            return Err(InputError::Backend(format!(
                "virtual gamepad: could not list the driver devices (CONFIGRET {})",
                result.0
            )));
        }
        let mut buffer = vec![0u16; len as usize];
        let result = unsafe {
            CM_Get_Device_Interface_ListW(
                &guid,
                PCWSTR::null(),
                &mut buffer,
                CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
            )
        };
        if result == CR_BUFFER_SMALL {
            continue;
        }
        if result != CR_SUCCESS {
            return Err(InputError::Backend(format!(
                "virtual gamepad: could not list the driver devices (CONFIGRET {})",
                result.0
            )));
        }
        return Ok(buffer
            .split(|&unit| unit == 0)
            .filter(|path| !path.is_empty())
            .map(|path| path.iter().copied().chain(Some(0)).collect())
            .collect());
    }
    Err(InputError::Backend(
        "virtual gamepad: the device list kept changing".to_owned(),
    ))
}

pub(super) fn info(handle: &OwnedHandle) -> Result<DriverInfo, InputError> {
    let mut out = [0u8; size::INFO];
    let len = control(handle, ioctl::GET_INFO, &[], &mut out)
        .map_err(|err| driver_error(DriverOp::Info, None, win32_code(&err), &err.message()))?;
    let info = DriverInfo::parse(&out[..len])?;
    info.check()?;
    Ok(info)
}
