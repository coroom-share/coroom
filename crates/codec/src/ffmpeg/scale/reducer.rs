use rsmpeg::avutil::AVFrame;
use rsmpeg::ffi;

use super::{Scaler, tag_color};
use crate::{CodecError, CpuScale, RawFrame};

pub(crate) struct I420Planes<'a> {
    pub(crate) y: &'a [u8],
    pub(crate) u: &'a [u8],
    pub(crate) v: &'a [u8],
    pub(crate) y_stride: usize,
    pub(crate) chroma_stride: usize,
    pub(crate) scale: CpuScale,
}

pub(crate) struct I420Reducer {
    scaler: Scaler,
    dst: Option<AVFrame>,
}

impl I420Reducer {
    pub(crate) fn new() -> Result<Self, CodecError> {
        Ok(Self {
            scaler: Scaler::new()?,
            dst: None,
        })
    }

    pub(crate) fn reduce(
        &mut self,
        frame: &RawFrame,
        (width, height): (u32, u32),
    ) -> Result<I420Planes<'_>, CodecError> {
        let size = (
            i32::try_from(width).unwrap_or(i32::MAX),
            i32::try_from(height).unwrap_or(i32::MAX),
        );
        if self
            .dst
            .as_ref()
            .is_none_or(|dst| (dst.width, dst.height) != size)
        {
            let mut dst = AVFrame::new();
            dst.set_format(ffi::AV_PIX_FMT_YUV420P);
            dst.set_width(size.0);
            dst.set_height(size.1);
            dst.alloc_buffer()
                .map_err(|err| crate::ffmpeg::backend_error("scaling buffer", &err))?;
            tag_color(&mut dst, false, false);
            self.dst = Some(dst);
        }
        let Some(dst) = self.dst.as_mut() else {
            return Err(CodecError::Backend("no scaling buffer".into()));
        };
        dst.make_writable()
            .map_err(|err| crate::ffmpeg::backend_error("writable frame", &err))?;
        self.scaler.scale(frame, dst)?;
        let scale = self
            .scaler
            .last()
            .ok_or_else(|| CodecError::Backend("the scaling measured nothing".into()))?;
        let (h, ch) = (height as usize, height.div_ceil(2) as usize);
        let planes = planes(dst, [h, ch, ch]);
        let [(y, y_stride), (u, chroma_stride), (v, _)] = planes.as_slice() else {
            return Err(CodecError::Backend(
                "the scaled frame does not have three planes".into(),
            ));
        };
        Ok(I420Planes {
            y,
            u,
            v,
            y_stride: *y_stride,
            chroma_stride: *chroma_stride,
            scale,
        })
    }
}

fn planes(frame: &AVFrame, rows: [usize; 3]) -> Vec<(&[u8], usize)> {
    let mut out = Vec::with_capacity(3);
    for (plane, rows) in rows.into_iter().enumerate() {
        let (ptr, stride) = (frame.data[plane], frame.linesize[plane]);
        if ptr.is_null() || stride <= 0 || rows == 0 {
            break;
        }
        let stride = stride as usize;
        let slice = unsafe { std::slice::from_raw_parts(ptr, stride * rows) };
        out.push((slice, stride));
    }
    out
}
