#![allow(unsafe_code)]

use std::time::Duration;

use windows::Graphics::Capture::GraphicsCaptureSession;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::HMONITOR;

use crate::CaptureError;

mod area;
mod capturer;
mod clock;
mod copier;
mod cursor;
mod device;
mod monitors;
mod sample;
mod window_list;

pub use area::{ScreenArea, captured_area};
pub use capturer::WgcCapturer;
pub use window_list::list_windows;

const BUFFERS: i32 = 2;

const GPU_BUFFERS: i32 = 3;

const FULLSCREEN_GRACE: Duration = Duration::from_secs(2);

const WINDOW_POLL: Duration = Duration::from_millis(250);

fn backend(context: &str, err: windows::core::Error) -> CaptureError {
    CaptureError::Backend(format!("{context}: {err}"))
}

pub fn support_status() -> Result<String, CaptureError> {
    match GraphicsCaptureSession::IsSupported() {
        Ok(true) => Ok("Windows.Graphics.Capture supported".to_owned()),
        Ok(false) => Err(CaptureError::Unsupported(
            "this Windows does not support Windows.Graphics.Capture".into(),
        )),
        Err(err) => Err(backend("Windows.Graphics.Capture", err)),
    }
}

fn hwnd(id: u64) -> HWND {
    HWND(id as usize as *mut std::ffi::c_void)
}

fn hmonitor(id: u64) -> HMONITOR {
    HMONITOR(id as usize as *mut std::ffi::c_void)
}
