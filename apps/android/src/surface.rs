use jni::Env;
use jni::objects::JObject;

use crate::guest::Devices;

#[cfg(target_os = "android")]
#[allow(unsafe_code)]
pub fn set(env: &Env<'_>, surface: &JObject<'_>, devices: &Devices) -> Result<(), String> {
    use coroom_session::codec::mediacodec::OutputSurface;
    if surface.is_null() {
        devices.surface.clear();
        return Ok(());
    }
    let window = unsafe {
        ndk::native_window::NativeWindow::from_surface(
            env.get_raw().cast(),
            surface.as_raw().cast(),
        )
    };
    match window {
        Some(window) => {
            devices.surface.set(OutputSurface::new(window));
            Ok(())
        }
        None => Err("the video view has no surface".to_owned()),
    }
}

#[cfg(not(target_os = "android"))]
pub fn set(_env: &Env<'_>, surface: &JObject<'_>, devices: &Devices) -> Result<(), String> {
    if surface.is_null() {
        devices.surface.clear();
        Ok(())
    } else {
        Err("without Android there is no video surface".to_owned())
    }
}

#[cfg(target_os = "android")]
#[allow(unsafe_code)]
pub fn uptime_ms() -> Option<u64> {
    let mut now = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    let status = unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut now) };
    if status != 0 {
        return None;
    }
    let secs = u64::try_from(now.tv_sec).ok()?;
    let nanos = u64::try_from(now.tv_nsec).ok()?;
    Some(secs * 1000 + nanos / 1_000_000)
}

#[cfg(not(target_os = "android"))]
pub fn uptime_ms() -> Option<u64> {
    None
}
