#![allow(unsafe_code)]

pub mod decoder;
mod device;
pub mod encoder;
mod error;
pub(crate) mod filter;
pub mod fingerprint;
pub(crate) mod hw;
pub(crate) mod import;
mod logging;
mod names;
pub(crate) mod probe;
pub mod probe_child;
pub(crate) mod scale;
#[cfg(test)]
mod tests;
pub(crate) mod vulkan;

use rsmpeg::ffi;

pub use decoder::FfmpegDecoder;
pub(crate) use device::create_device;
pub use device::{LIBVA_MIN_VERSION, libva_check};
pub use encoder::FfmpegEncoder;
pub(crate) use error::{backend_error, describe, describe_code, open_codec};
pub(crate) use logging::{default_log_level, init_logging, log_warning, set_log_level};
pub(crate) use names::{
    decoder_device, decoder_name, encoder_device, encoder_name, hw_pixel_format,
};

pub fn version() -> String {
    rsmpeg::avutil::version_info()
        .to_string_lossy()
        .into_owned()
}

pub fn library_dir() -> String {
    loaded_library_dir().unwrap_or_else(|| env!("COROOM_FFMPEG_LIB_DIR").to_owned())
}

fn loaded_library_dir() -> Option<String> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let maps = std::fs::read_to_string("/proc/self/maps").ok()?;
    maps.lines()
        .filter_map(|line| line.split_whitespace().nth(5))
        .find(|path| path.contains("/libavcodec.so"))
        .and_then(|path| std::path::Path::new(path).parent())
        .map(|dir| dir.display().to_string())
}

#[allow(clippy::unnecessary_cast)]
pub(crate) const HW_CONFIG_DEVICE_CTX: i32 = ffi::AV_CODEC_HW_CONFIG_METHOD_HW_DEVICE_CTX as i32;
#[cfg(unix)]
#[allow(clippy::unnecessary_cast)]
pub(crate) const MAP_READ: i32 = ffi::AV_HWFRAME_MAP_READ as i32;
#[allow(clippy::unnecessary_cast)]
pub(crate) const MAP_READ_DIRECT: i32 =
    (ffi::AV_HWFRAME_MAP_READ | ffi::AV_HWFRAME_MAP_DIRECT) as i32;
#[allow(clippy::unnecessary_cast)]
pub(crate) const BUFFERSRC_KEEP_PUSH: i32 =
    (ffi::AV_BUFFERSRC_FLAG_KEEP_REF | ffi::AV_BUFFERSRC_FLAG_PUSH) as i32;
