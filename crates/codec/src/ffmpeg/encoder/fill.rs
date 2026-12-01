use rsmpeg::avutil::AVFrame;

use super::super::backend_error;
use super::super::scale::{Scaler, tag_color};
use super::convert::convert_into;
use super::{Session, c_dim};
use crate::{CodecError, PixelFormat, RawFrame};

pub(super) type Plane<'a> = (&'a mut [u8], u32);

pub(super) fn fill(session: &mut Session, frame: &RawFrame) -> Result<u32, CodecError> {
    session
        .sw
        .make_writable()
        .map_err(|err| backend_error("writable frame", &err))?;
    if frame.format == PixelFormat::Gpu {
        return Err(gpu_in_cpu_path());
    }
    let sw_format = session.sw_format;
    if (frame.width, frame.height) == (session.width, session.height) {
        if let Some(scaler) = session.scaler.as_mut() {
            scaler.clear_last();
        }
        convert_into(&mut session.sw, sw_format, frame)?;
        return Ok(1);
    }
    if frame.width < session.width || frame.height < session.height {
        return Err(CodecError::Unsupported(format!(
            "the {}×{} frame is smaller than the {}×{} session",
            frame.width, frame.height, session.width, session.height
        )));
    }
    let scaler = match session.scaler.as_mut() {
        Some(scaler) => scaler,
        None => session.scaler.insert(Scaler::new()?),
    };
    let from_rgb = matches!(frame.format, PixelFormat::Bgra | PixelFormat::Rgba16F);
    if !(session.hdr && from_rgb) {
        scaler.scale(frame, &mut session.sw)?;
        return Ok(1);
    }
    let size = (c_dim(frame.width), c_dim(frame.height));
    let stale = session
        .converted
        .as_ref()
        .is_none_or(|c| (c.width, c.height) != size || c.format != sw_format);
    if stale {
        let mut converted = AVFrame::new();
        converted.set_format(sw_format);
        converted.set_width(size.0);
        converted.set_height(size.1);
        converted
            .alloc_buffer()
            .map_err(|err| backend_error("HDR conversion buffer", &err))?;
        tag_color(&mut converted, true, false);
        session.converted = Some(converted);
    }
    let Some(converted) = session.converted.as_mut() else {
        return Err(CodecError::Backend("no HDR conversion buffer".into()));
    };
    converted
        .make_writable()
        .map_err(|err| backend_error("writable frame", &err))?;
    convert_into(converted, sw_format, frame)?;
    scaler.scale_frame(converted, &mut session.sw)?;
    Ok(2)
}

pub(super) fn frame_planes(frame: &mut AVFrame, rows: [usize; 3]) -> Vec<Plane<'_>> {
    let linesize = *frame.linesize_mut();
    let data = *frame.data_mut();
    let mut planes = Vec::with_capacity(3);
    for (plane, rows) in rows.into_iter().enumerate() {
        let (ptr, stride) = (data[plane], linesize[plane]);
        if ptr.is_null() || stride <= 0 || rows == 0 {
            break;
        }
        let stride = stride as usize;
        let slice = unsafe { std::slice::from_raw_parts_mut(ptr, stride * rows) };
        planes.push((slice, stride as u32));
    }
    planes
}

pub(super) fn gpu_in_cpu_path() -> CodecError {
    CodecError::Unsupported("a GPU image cannot be copied through the CPU path".into())
}

pub(super) fn copy_plane(
    src: &[u8],
    src_stride: usize,
    (dst, dst_stride): &mut Plane<'_>,
    width: usize,
    rows: usize,
) -> Result<(), CodecError> {
    let dst_stride = *dst_stride as usize;
    for row in 0..rows {
        let from = src
            .get(row * src_stride..row * src_stride + width)
            .ok_or_else(|| CodecError::Unsupported("incomplete input plane".into()))?;
        dst[row * dst_stride..][..width].copy_from_slice(from);
    }
    Ok(())
}
