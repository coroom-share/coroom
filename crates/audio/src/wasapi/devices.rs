use wasapi::{AudioClient, DeviceEnumerator, Direction};

use super::endpoint::backend;
use crate::{AudioError, DeviceInfo, DeviceKind};

pub fn list_devices() -> Result<Vec<DeviceInfo>, AudioError> {
    let _ = wasapi::initialize_mta();
    let enumerator = DeviceEnumerator::new().map_err(backend)?;
    let mut out = Vec::new();
    for (direction, kind) in [
        (Direction::Render, DeviceKind::Sink),
        (Direction::Capture, DeviceKind::Source),
    ] {
        let default_id = enumerator
            .get_default_device(&direction)
            .and_then(|device| device.get_id())
            .ok();
        let collection = enumerator
            .get_device_collection(&direction)
            .map_err(backend)?;
        for device in &collection {
            let Ok(device) = device else {
                continue;
            };
            let name = device.get_friendlyname().unwrap_or_default();
            let id = device.get_id().ok();
            let description = if name.is_empty() {
                device.get_description().unwrap_or_default()
            } else {
                name.clone()
            };
            out.push(DeviceInfo {
                description,
                name,
                kind,
                default: id.is_some() && id == default_id,
            });
        }
    }
    Ok(out)
}

pub fn process_loopback_status() -> String {
    let _ = wasapi::initialize_mta();
    match AudioClient::new_application_loopback_client(std::process::id(), false) {
        Ok(_) => "per-process loopback: available (--audio process PID)".to_owned(),
        Err(err) => {
            format!("per-process loopback: unavailable ({err}); it needs Windows 10 20348 or later")
        }
    }
}

pub fn app_key_for_pid(pid: u32) -> Option<String> {
    let path = process_image(pid)?;
    exe_file_name(&path).map(str::to_lowercase)
}

pub(super) fn exe_file_name(path: &str) -> Option<&str> {
    let name = path.rsplit(['\\', '/']).next()?.trim();
    (!name.is_empty()).then_some(name)
}

pub(super) fn exe_stem(key: &str) -> &str {
    key.len()
        .checked_sub(4)
        .filter(|&cut| key.is_char_boundary(cut) && key[cut..].eq_ignore_ascii_case(".exe"))
        .map_or(key, |cut| &key[..cut])
}

pub(super) fn display_name(session_name: &str, key: &str) -> String {
    let name = session_name.trim();
    if name.is_empty() || name.starts_with('@') {
        exe_stem(key).to_owned()
    } else {
        name.to_owned()
    }
}

#[allow(unsafe_code)]
fn process_image(pid: u32) -> Option<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::core::PWSTR;

    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buffer = vec![0u16; 32_768];
    let mut len = buffer.len() as u32;
    let queried = unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        )
    };
    let _ = unsafe { CloseHandle(process) };
    queried.ok()?;
    let len = (len as usize).min(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..len]))
}
