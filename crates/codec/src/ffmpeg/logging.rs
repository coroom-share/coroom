use std::ffi::CString;
use std::sync::Once;

use rsmpeg::ffi;

static LOG_LEVEL: Once = Once::new();

pub(crate) fn default_log_level() -> i32 {
    match std::env::var("COROOM_FFMPEG_LOG").as_deref() {
        Ok("quiet") => ffi::AV_LOG_QUIET,
        Ok("error") => ffi::AV_LOG_ERROR as i32,
        Ok("warning") => ffi::AV_LOG_WARNING as i32,
        Ok("info") => ffi::AV_LOG_INFO as i32,
        Ok("verbose") => ffi::AV_LOG_VERBOSE as i32,
        Ok("debug") => ffi::AV_LOG_DEBUG as i32,
        _ => ffi::AV_LOG_FATAL as i32,
    }
}

pub(crate) fn log_warning(message: &str) {
    let Ok(text) = CString::new(message.replace('\0', " ")) else {
        return;
    };
    unsafe {
        ffi::av_log(
            std::ptr::null_mut(),
            ffi::AV_LOG_WARNING as i32,
            c"coroom: %s\n".as_ptr(),
            text.as_ptr(),
        );
    }
}

pub(crate) fn init_logging() {
    LOG_LEVEL.call_once(|| set_log_level(default_log_level()));
}

pub(crate) fn set_log_level(level: i32) {
    unsafe { ffi::av_log_set_level(level) }
}
