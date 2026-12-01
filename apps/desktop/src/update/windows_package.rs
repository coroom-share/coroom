#![allow(unsafe_code)]

use windows::Win32::Foundation::{APPMODEL_ERROR_NO_PACKAGE, ERROR_INSUFFICIENT_BUFFER};
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;

pub fn is_msix() -> bool {
    let mut length = 0u32;
    let result = unsafe { GetCurrentPackageFullName(&mut length, None) };
    if result == APPMODEL_ERROR_NO_PACKAGE {
        return false;
    }
    result == ERROR_INSUFFICIENT_BUFFER
}
