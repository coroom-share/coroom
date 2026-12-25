#![allow(unsafe_code)]

use std::path::PathBuf;

use clipboard_win::formats::{CF_BITMAP, CF_DIB, CF_DIBV5};
use clipboard_win::{EnumFormats, is_format_avail, raw, register_format};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE,
};
use windows::core::w;

use crate::clip::contents::{Contents, Format};

const OPEN_TRIES: usize = 100;

pub(super) struct Clipboard {
    _open: clipboard_win::Clipboard,
    _window: Window,
}

struct Window(HWND);

impl Drop for Window {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

impl Clipboard {
    pub(super) fn open() -> Result<Self, String> {
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                None,
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
        };
        let window = Window(window.map_err(|err| err.to_string())?);
        let open = clipboard_win::Clipboard::new_attempts_for(window.0.0, OPEN_TRIES);
        Ok(Self {
            _open: open.map_err(|err| err.to_string())?,
            _window: window,
        })
    }
}

impl Contents for Clipboard {
    fn files(&self) -> Vec<PathBuf> {
        let mut files = Vec::new();
        if !is_format_avail(registered("application/x-moz-nativeimage")) {
            let _ = raw::get_file_list_path(&mut files);
        }
        files
    }

    fn writing(&self) -> String {
        let mut text = Vec::new();
        if is_format_avail(registered("Rich Text Format")) {
            let _ = raw::get_string(&mut text);
        }
        String::from_utf8(text).unwrap_or_default()
    }

    fn copies(&self, format: Format) -> impl Iterator<Item = Vec<u8>> {
        let formats = match format {
            Format::Gif => vec![registered("GIF")],
            Format::Png => vec![registered("PNG")],
            Format::Bitmap => bitmaps(),
        };
        formats.into_iter().filter_map(|format| {
            let mut bytes = Vec::new();
            raw::get_vec(format, &mut bytes).ok().map(|_| bytes)
        })
    }
}

fn bitmaps() -> Vec<u32> {
    let placed = EnumFormats::new().find(|one| [CF_BITMAP, CF_DIB, CF_DIBV5].contains(one));
    if placed == Some(CF_DIBV5) {
        vec![CF_DIBV5, CF_DIB]
    } else {
        vec![CF_DIB, CF_DIBV5]
    }
}

pub(super) fn registered(name: &str) -> u32 {
    register_format(name).map_or(0, u32::from)
}
