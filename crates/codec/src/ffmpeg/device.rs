use rsmpeg::avutil::AVHWDeviceContext;
use rsmpeg::ffi;

use super::{describe, init_logging};

pub const LIBVA_MIN_VERSION: &str = "2.21";

fn device_label(device: ffi::AVHWDeviceType) -> String {
    rsmpeg::avutil::hwdevice_get_type_name(device).map_or_else(
        || format!("{device}"),
        |name| name.to_string_lossy().into_owned(),
    )
}

pub(crate) fn create_device(device: ffi::AVHWDeviceType) -> Result<AVHWDeviceContext, String> {
    init_logging();
    if device == ffi::AV_HWDEVICE_TYPE_VAAPI {
        libva_check()?;
    }
    AVHWDeviceContext::create(device, None, None, 0).map_err(|err| {
        format!(
            "could not create the {} device: {}",
            device_label(device),
            describe(&err)
        )
    })
}

#[cfg(target_os = "linux")]
pub fn libva_check() -> Result<(), String> {
    use std::sync::OnceLock;
    static RESULT: OnceLock<Result<(), String>> = OnceLock::new();
    RESULT
        .get_or_init(|| unsafe {
            let handle = libc::dlopen(c"libva.so.2".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL);
            if handle.is_null() {
                return Err(format!(
                    "libva.so.2 not found (libva ≥ {LIBVA_MIN_VERSION} is required)"
                ));
            }
            let symbol = libc::dlsym(handle, c"vaMapBuffer2".as_ptr());
            let found = !symbol.is_null();
            libc::dlclose(handle);
            if found {
                Ok(())
            } else {
                Err(format!(
                    "the system libva is older than {LIBVA_MIN_VERSION} (no `vaMapBuffer2`): \
                         FFmpeg 8.1 would abort when opening VA-API; update libva or use Vulkan \
                         Video"
                ))
            }
        })
        .clone()
}

#[cfg(not(target_os = "linux"))]
pub fn libva_check() -> Result<(), String> {
    Ok(())
}
