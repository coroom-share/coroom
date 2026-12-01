use windows::Win32::Foundation::{LPARAM, RECT, TRUE};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;
use windows::core::BOOL;

use crate::CaptureError;

#[derive(Debug, Clone)]
pub(super) struct Monitor {
    pub(super) handle: HMONITOR,
    pub(super) name: String,
    primary: bool,
}

unsafe extern "system" fn collect_monitor(
    monitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let list = unsafe { &mut *(data.0 as *mut Vec<HMONITOR>) };
    list.push(monitor);
    TRUE
}

pub(super) fn list_monitors() -> Result<Vec<Monitor>, CaptureError> {
    let mut handles: Vec<HMONITOR> = Vec::new();
    let ok = unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(collect_monitor),
            LPARAM(&mut handles as *mut Vec<HMONITOR> as isize),
        )
    };
    if !ok.as_bool() {
        return Err(CaptureError::Backend(
            "EnumDisplayMonitors could not enumerate the monitors".into(),
        ));
    }
    let mut monitors = Vec::with_capacity(handles.len());
    for (index, handle) in handles.into_iter().enumerate() {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        let ok = unsafe {
            GetMonitorInfoW(handle, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO)
        };
        let (name, primary) = if ok.as_bool() {
            let len = info
                .szDevice
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(info.szDevice.len());
            let device = String::from_utf16_lossy(&info.szDevice[..len]);
            (
                device.trim_start_matches(r"\\.\").to_owned(),
                info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            )
        } else {
            (format!("Monitor {}", index + 1), false)
        };
        let name = if primary {
            format!("{name} (primary)")
        } else {
            name
        };
        monitors.push(Monitor {
            handle,
            name,
            primary,
        });
    }
    monitors.sort_by_key(|monitor| !monitor.primary);
    Ok(monitors)
}
