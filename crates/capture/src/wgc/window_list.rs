use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, TRUE};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GWL_EXSTYLE, GetWindow, GetWindowLongW, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, WS_EX_TOOLWINDOW,
};
use windows::core::{BOOL, PWSTR};

use super::{backend, hwnd};
use crate::{CaptureError, CaptureTarget};

unsafe extern "system" fn collect_window(window: HWND, data: LPARAM) -> BOOL {
    let list = unsafe { &mut *(data.0 as *mut Vec<u64>) };
    list.push(window.0 as usize as u64);
    TRUE
}

pub fn list_windows() -> Result<Vec<CaptureTarget>, CaptureError> {
    let mut handles: Vec<u64> = Vec::new();
    unsafe {
        EnumWindows(
            Some(collect_window),
            LPARAM(&mut handles as *mut Vec<u64> as isize),
        )
    }
    .map_err(|err| backend("EnumWindows", err))?;
    let own = std::process::id();
    let mut windows: Vec<(String, CaptureTarget)> = handles
        .into_iter()
        .filter_map(|id| shareable_window(id, own))
        .map(|target| {
            let key = match &target {
                CaptureTarget::Window { title, .. } => title.to_lowercase(),
                CaptureTarget::Monitor { name, .. } => name.to_lowercase(),
            };
            (key, target)
        })
        .collect();
    windows.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(windows.into_iter().map(|(_, target)| target).collect())
}

fn shareable_window(id: u64, own_pid: u32) -> Option<CaptureTarget> {
    let window = hwnd(id);
    unsafe {
        if !IsWindowVisible(window).as_bool() {
            return None;
        }
        if GetWindow(window, GW_OWNER).is_ok_and(|owner| !owner.is_invalid()) {
            return None;
        }
        if GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 {
            return None;
        }
    }
    let mut cloaked: u32 = 0;
    let cloaked_ok = unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut std::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
        )
    };
    if cloaked_ok.is_ok() && cloaked != 0 {
        return None;
    }
    let mut pid: u32 = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    if pid == 0 || pid == own_pid {
        return None;
    }
    let len = unsafe { GetWindowTextLengthW(window) };
    if len <= 0 {
        return None;
    }
    let mut buffer = vec![0u16; len as usize + 1];
    let copied = unsafe { GetWindowTextW(window, &mut buffer) };
    let copied = usize::try_from(copied).ok()?.min(buffer.len());
    let title = String::from_utf16_lossy(&buffer[..copied])
        .trim()
        .to_owned();
    if title.is_empty() {
        return None;
    }
    Some(CaptureTarget::Window {
        id,
        title,
        app: app_key_for_pid(pid),
    })
}

fn app_key_for_pid(pid: u32) -> Option<String> {
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buffer = [0u16; 1024];
    let mut size = buffer.len() as u32;
    let result = unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut size,
        )
    };
    unsafe {
        let _ = CloseHandle(process);
    }
    result.ok()?;
    let path = String::from_utf16_lossy(&buffer[..(size as usize).min(buffer.len())]);
    let name = path.rsplit(['\\', '/']).next()?.trim();
    (!name.is_empty()).then(|| name.to_lowercase())
}
