use rsmpeg::avutil::AVFrame;
use rsmpeg::ffi;

use crate::{CodecError, ColorSpace, PixelFormat, RawFrame};

pub(crate) fn tag_color(frame: &mut AVFrame, hdr: bool, rgb: bool) {
    unsafe {
        let raw = frame.as_mut_ptr();
        (*raw).colorspace = if rgb {
            ffi::AVCOL_SPC_RGB
        } else if hdr {
            ffi::AVCOL_SPC_BT2020_NCL
        } else {
            ffi::AVCOL_SPC_BT709
        };
        (*raw).color_range = if rgb {
            ffi::AVCOL_RANGE_JPEG
        } else {
            ffi::AVCOL_RANGE_MPEG
        };
        (*raw).color_primaries = if hdr {
            ffi::AVCOL_PRI_BT2020
        } else {
            ffi::AVCOL_PRI_BT709
        };
        (*raw).color_trc = if hdr {
            ffi::AVCOL_TRC_SMPTE2084
        } else {
            ffi::AVCOL_TRC_BT709
        };
    }
}

pub(super) fn view(view: &mut AVFrame, frame: &RawFrame) -> Result<(), CodecError> {
    let short = || CodecError::Unsupported("frame buffer shorter than its size".into());
    let (w, h) = (frame.width as usize, frame.height as usize);
    let cw = RawFrame::chroma_size(frame.width, frame.height).0 as usize;
    let stride = frame.stride as usize;
    let null: (*const u8, usize) = (std::ptr::null(), 0);
    let (format, planes, rgb) = match frame.format {
        PixelFormat::Bgra => {
            if stride < 4 * w || frame.data.len() < stride * h.saturating_sub(1) + 4 * w {
                return Err(short());
            }
            (
                ffi::AV_PIX_FMT_BGRA,
                [(frame.data.as_ptr(), stride), null, null],
                true,
            )
        }
        PixelFormat::I420 => {
            let (y, u, v) = frame.i420_planes().ok_or_else(short)?;
            (
                ffi::AV_PIX_FMT_YUV420P,
                [(y.as_ptr(), stride), (u.as_ptr(), cw), (v.as_ptr(), cw)],
                false,
            )
        }
        PixelFormat::Nv12 => {
            let (y, uv) = frame.nv12_planes().ok_or_else(short)?;
            (
                ffi::AV_PIX_FMT_NV12,
                [(y.as_ptr(), stride), (uv.as_ptr(), 2 * cw), null],
                false,
            )
        }
        PixelFormat::I444 => {
            let (y, u, v) = frame.i444_planes().ok_or_else(short)?;
            (
                ffi::AV_PIX_FMT_YUV444P,
                [(y.as_ptr(), stride), (u.as_ptr(), w), (v.as_ptr(), w)],
                false,
            )
        }
        PixelFormat::Nv24 => {
            let (y, uv) = frame.nv24_planes().ok_or_else(short)?;
            (
                ffi::AV_PIX_FMT_NV24,
                [(y.as_ptr(), stride), (uv.as_ptr(), 2 * w), null],
                false,
            )
        }
        PixelFormat::P010 => {
            let (y, uv) = frame.p010_planes().ok_or_else(short)?;
            (
                ffi::AV_PIX_FMT_P010LE,
                [(y.as_ptr(), stride), (uv.as_ptr(), 4 * cw), null],
                false,
            )
        }
        PixelFormat::Rgba16F | PixelFormat::Gpu => {
            return Err(CodecError::Unsupported(format!(
                "CPU scaling does not read {:?} (the HDR conversion runs first)",
                frame.format
            )));
        }
    };
    view.set_format(format);
    view.set_width(i32::try_from(frame.width).unwrap_or(i32::MAX));
    view.set_height(i32::try_from(frame.height).unwrap_or(i32::MAX));
    for (slot, (ptr, _)) in view.data_mut().iter_mut().zip(planes) {
        *slot = ptr.cast_mut();
    }
    for (slot, (_, stride)) in view.linesize_mut().iter_mut().zip(planes) {
        *slot = i32::try_from(stride).unwrap_or(i32::MAX);
    }
    tag_color(view, frame.color == ColorSpace::HDR10, rgb);
    Ok(())
}

pub(super) fn clear_view(view: &mut AVFrame) {
    for slot in view.data_mut().iter_mut() {
        *slot = std::ptr::null_mut();
    }
    for slot in view.linesize_mut().iter_mut() {
        *slot = 0;
    }
    view.set_width(0);
    view.set_height(0);
}
