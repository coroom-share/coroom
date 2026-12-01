use std::ffi::CString;
use std::ptr::NonNull;

use rsmpeg::avcodec::AVCodecContext;
use rsmpeg::avutil::AVDictionary;
use rsmpeg::error::RsmpegError;
use rsmpeg::ffi;

use crate::CodecError;

pub(crate) fn describe(err: &RsmpegError) -> String {
    let code = match err {
        RsmpegError::AVError(code)
        | RsmpegError::SendPacketError(code)
        | RsmpegError::ReceiveFrameError(code)
        | RsmpegError::SendFrameError(code)
        | RsmpegError::ReceivePacketError(code) => Some(*code),
        _ => None,
    };
    match code.and_then(rsmpeg::avutil::err2str) {
        Some(text) => format!("{err} ({text})"),
        None => err.to_string(),
    }
}

pub(crate) fn open_codec(
    ctx: &mut AVCodecContext,
    options: &[(&str, String)],
) -> Result<Vec<String>, RsmpegError> {
    let mut dict: Option<AVDictionary> = None;
    for (key, value) in options {
        let (Ok(key), Ok(value)) = (CString::new(*key), CString::new(value.as_str())) else {
            continue;
        };
        dict = Some(match dict {
            Some(dict) => dict.set(&key, &value, 0),
            None => AVDictionary::new(&key, &value, 0),
        });
    }
    let mut raw: *mut ffi::AVDictionary =
        dict.map_or(std::ptr::null_mut(), |dict| dict.into_raw().as_ptr());
    let ret = unsafe { ffi::avcodec_open2(ctx.as_mut_ptr(), std::ptr::null(), &mut raw) };
    let rest = NonNull::new(raw).map(|raw| unsafe { AVDictionary::from_raw(raw) });
    let unused = rest
        .map(|rest| {
            rest.iter()
                .map(|entry| entry.key().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    if ret < 0 {
        Err(RsmpegError::AVError(ret))
    } else {
        Ok(unused)
    }
}

pub(crate) fn describe_code(code: i32) -> String {
    match rsmpeg::avutil::err2str(code) {
        Some(text) => format!("{text} ({code})"),
        None => format!("error {code}"),
    }
}

pub(crate) fn backend_error(what: &str, err: &RsmpegError) -> CodecError {
    CodecError::Backend(format!("FFmpeg, {what}: {}", describe(err)))
}
