use std::sync::PoisonError;

use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsWindow};

use super::WgcCapturer;
use crate::wgc::area::{monitor_area, window_area};
use crate::wgc::{FULLSCREEN_GRACE, hwnd};
use crate::{CaptureError, Capturer};

impl WgcCapturer {
    pub(super) fn check_window(&mut self) -> Result<(), CaptureError> {
        let Some(running) = &mut self.running else {
            return Ok(());
        };
        let Some(id) = running.window else {
            return Ok(());
        };
        let window = hwnd(id);
        if !unsafe { IsWindow(Some(window)) }.as_bool() {
            return Err(CaptureError::TargetLost);
        }
        let Some((started, watch)) = &running.fullscreen_watch else {
            return Ok(());
        };
        let (frames, content) = {
            let watch = watch.lock().unwrap_or_else(PoisonError::into_inner);
            (watch.frames, watch.content)
        };
        if content || (running.gpu && frames > 0) {
            running.fullscreen_watch = None;
            return Ok(());
        }
        if started.elapsed() < FULLSCREEN_GRACE {
            return Ok(());
        }
        let foreground = unsafe { GetForegroundWindow() };
        if foreground != window {
            return Ok(());
        }
        let monitor = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) };
        let (Some(window_area), Some(monitor_area)) = (window_area(window), monitor_area(monitor))
        else {
            return Ok(());
        };
        if !window_area.covers(&monitor_area) {
            return Ok(());
        }
        tracing::warn!(
            "the captured window shows no image after {} s and fills its monitor (exclusive \
             fullscreen?): switching to capturing the monitor",
            FULLSCREEN_GRACE.as_secs()
        );
        self.stop();
        self.start_monitor(monitor.0 as usize as u64, Some(id))
    }
}
