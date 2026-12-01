mod options;
mod rate;
mod streams;

use std::ffi::CString;

use rsmpeg::avcodec::{AVCodec, AVCodecContext};
use rsmpeg::ffi;

use crate::color::VideoFormat;
use crate::{Codec, EncoderConfig};

fn config(codec: Codec) -> EncoderConfig {
    EncoderConfig {
        codec,
        width: 1920,
        height: 1080,
        fps: 60,
        bitrate_kbps: 10_000,
        slices: 4,
        format: VideoFormat::SDR_420,
    }
}

fn option_exists(codec: &AVCodec, name: &str) -> bool {
    let Ok(name) = CString::new(name) else {
        return false;
    };
    let generic = AVCodecContext::new(codec);
    unsafe {
        let ctx = generic.as_ptr() as *mut std::ffi::c_void;
        if !ffi::av_opt_find(ctx, name.as_ptr(), std::ptr::null(), 0, 0).is_null() {
            return true;
        }
        let class = codec.priv_class;
        if class.is_null() {
            return false;
        }
        let fake = &class as *const *const ffi::AVClass as *mut std::ffi::c_void;
        !ffi::av_opt_find(
            fake,
            name.as_ptr(),
            std::ptr::null(),
            0,
            ffi::AV_OPT_SEARCH_FAKE_OBJ as i32,
        )
        .is_null()
    }
}
