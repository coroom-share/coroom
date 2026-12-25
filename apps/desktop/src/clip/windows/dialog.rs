#![allow(unsafe_code)]

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
    CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_ALLOWMULTISELECT, FOS_FORCEFILESYSTEM, FileOpenDialog, FileSaveDialog, IFileDialog,
    IFileOpenDialog, IFileSaveDialog, IShellItem, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use windows::core::{HRESULT, HSTRING, Interface, PCWSTR, Result};

pub(super) fn open(label: &str, patterns: &str) -> std::result::Result<Vec<PathBuf>, String> {
    in_apartment(|| {
        let dialog: IFileOpenDialog =
            unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) }?;
        unsafe { dialog.SetOptions(dialog.GetOptions()? | FOS_ALLOWMULTISELECT) }?;
        if !shown(&dialog.cast()?, label, patterns)? {
            return Ok(Vec::new());
        }
        let items = unsafe { dialog.GetResults() }?;
        let count = unsafe { items.GetCount() }?;
        (0..count)
            .map(|index| path_of(&unsafe { items.GetItemAt(index) }?))
            .collect()
    })
}

pub(super) fn save(name: &str) -> std::result::Result<Option<PathBuf>, String> {
    in_apartment(|| {
        let dialog: IFileSaveDialog =
            unsafe { CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER) }?;
        let name = name.replace(['<', '>', ':', '"', '/', '\\', '|', '?', '*', '%'], "-");
        let extension = Path::new(&name)
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or_default();
        unsafe { dialog.SetFileName(&HSTRING::from(&name)) }?;
        unsafe { dialog.SetDefaultExtension(&HSTRING::from(extension)) }?;
        let patterns = format!("*.{extension}");
        if !shown(&dialog.cast()?, t!("clip-filter-pictures"), &patterns)? {
            return Ok(None);
        }
        path_of(&unsafe { dialog.GetResult() }?).map(Some)
    })
}

fn in_apartment<T>(work: impl FnOnce() -> Result<T>) -> std::result::Result<T, String> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }
        .ok()
        .map_err(|err| err.to_string())?;
    let done = work().map_err(|err| err.to_string());
    unsafe { CoUninitialize() };
    done
}

fn shown(dialog: &IFileDialog, label: &str, patterns: &str) -> Result<bool> {
    let label = HSTRING::from(label);
    let patterns = HSTRING::from(patterns);
    let filter = COMDLG_FILTERSPEC {
        pszName: PCWSTR(label.as_ptr()),
        pszSpec: PCWSTR(patterns.as_ptr()),
    };
    unsafe {
        dialog.SetFileTypes(&[filter])?;
        dialog.SetOptions(dialog.GetOptions()? | FOS_FORCEFILESYSTEM)?;
    }
    match unsafe { dialog.Show(own_window()) } {
        Ok(()) => Ok(true),
        Err(err) if err.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => Ok(false),
        Err(err) => Err(err),
    }
}

fn own_window() -> Option<HWND> {
    let window = unsafe { GetForegroundWindow() };
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    (process == std::process::id()).then_some(window)
}

fn path_of(item: &IShellItem) -> Result<PathBuf> {
    let name = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }?;
    let path = OsString::from_wide(unsafe { name.as_wide() }).into();
    unsafe { CoTaskMemFree(Some(name.as_ptr().cast())) };
    Ok(path)
}
