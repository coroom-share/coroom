use std::sync::atomic::AtomicU64;
use std::sync::{Mutex, PoisonError};

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsWindow};

use super::{hmonitor, hwnd};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenArea {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl ScreenArea {
    fn from_rect(rect: RECT) -> Option<Self> {
        let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
        (width > 0 && height > 0).then_some(Self {
            left: rect.left,
            top: rect.top,
            width,
            height,
        })
    }

    pub(super) fn covers(&self, other: &Self) -> bool {
        self.left <= other.left
            && self.top <= other.top
            && self.left + self.width >= other.left + other.width
            && self.top + self.height >= other.top + other.height
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    Monitor(u64),
    Window(u64),
}

impl Source {
    pub(super) fn area(self) -> Option<ScreenArea> {
        match self {
            Self::Monitor(id) => monitor_area(hmonitor(id)),
            Self::Window(id) => window_area(hwnd(id)),
        }
    }
}

pub(super) fn monitor_area(monitor: HMONITOR) -> Option<ScreenArea> {
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let ok = unsafe { GetMonitorInfoW(monitor, &mut info) };
    if ok.as_bool() {
        ScreenArea::from_rect(info.rcMonitor)
    } else {
        None
    }
}

pub(super) fn window_area(window: HWND) -> Option<ScreenArea> {
    if !unsafe { IsWindow(Some(window)) }.as_bool() {
        return None;
    }
    let mut rect = RECT::default();
    let dwm = unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut rect as *mut RECT as *mut std::ffi::c_void,
            std::mem::size_of::<RECT>() as u32,
        )
    };
    if dwm.is_err() {
        unsafe { GetWindowRect(window, &mut rect) }.ok()?;
    }
    ScreenArea::from_rect(rect)
}

pub(super) static ACTIVE: Mutex<Option<(u64, Source)>> = Mutex::new(None);

pub(super) static GENERATION: AtomicU64 = AtomicU64::new(1);

pub fn captured_area() -> Option<ScreenArea> {
    let source = ACTIVE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .map(|(_, source)| source)?;
    source.area()
}
