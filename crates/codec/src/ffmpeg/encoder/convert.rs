mod ten_bit;

use rsmpeg::avutil::{AVFrame, get_pix_fmt_name};
use rsmpeg::ffi;

use super::fill::{Plane, copy_plane, frame_planes, gpu_in_cpu_path};
use crate::convert::{
    bgra_to_i420_planes, bgra_to_i444_planes, bgra_to_nv12_planes, bgra_to_nv24_planes,
    i420_to_nv12_planes,
};
use crate::{CodecError, PixelFormat, RawFrame};

struct Source<'a> {
    frame: &'a RawFrame,
    sw_format: ffi::AVPixelFormat,
    w: usize,
    h: usize,
    cw: usize,
    ch: usize,
    stride: usize,
}

impl Source<'_> {
    fn mismatch(&self) -> CodecError {
        let target = get_pix_fmt_name(self.sw_format).map_or_else(
            || "?".to_owned(),
            |name| name.to_string_lossy().into_owned(),
        );
        CodecError::Unsupported(format!(
            "the encoder does not convert {:?} to {target}",
            self.frame.format
        ))
    }
}

fn short() -> CodecError {
    CodecError::Unsupported("frame buffer shorter than its size".into())
}

fn planes<const N: usize>(
    dst: &mut AVFrame,
    rows: [usize; 3],
) -> Result<[Plane<'_>; N], CodecError> {
    let count = if N == 2 { "two" } else { "three" };
    frame_planes(dst, rows)
        .try_into()
        .map_err(|_| CodecError::Backend(format!("the frame does not have {count} planes")))
}

pub(super) fn convert_into(
    dst: &mut AVFrame,
    sw_format: ffi::AVPixelFormat,
    frame: &RawFrame,
) -> Result<(), CodecError> {
    if frame.format == PixelFormat::Gpu {
        return Err(gpu_in_cpu_path());
    }
    let (cw, ch) = RawFrame::chroma_size(frame.width, frame.height);
    let s = Source {
        frame,
        sw_format,
        w: frame.width as usize,
        h: frame.height as usize,
        cw: cw as usize,
        ch: ch as usize,
        stride: frame.stride as usize,
    };
    let (h, ch) = (s.h, s.ch);
    match sw_format {
        ffi::AV_PIX_FMT_YUV420P => yuv420p(&s, planes(dst, [h, ch, ch])?),
        ffi::AV_PIX_FMT_NV12 => nv12(&s, planes(dst, [h, ch, 0])?),
        ffi::AV_PIX_FMT_YUV444P => yuv444p(&s, planes(dst, [h, h, h])?),
        ffi::AV_PIX_FMT_NV24 => nv24(&s, planes(dst, [h, h, 0])?),
        ffi::AV_PIX_FMT_P010LE => ten_bit::p010(&s, planes(dst, [h, ch, 0])?),
        ffi::AV_PIX_FMT_YUV420P10LE => ten_bit::yuv420p10(&s, planes(dst, [h, ch, ch])?),
        _ => Err(s.mismatch()),
    }
}

fn yuv420p(s: &Source, [mut y, mut u, mut v]: [Plane<'_>; 3]) -> Result<(), CodecError> {
    let frame = s.frame;
    match frame.format {
        PixelFormat::Bgra => bgra_to_i420_planes(frame, [y, u, v]),
        PixelFormat::I420 => {
            let (sy, su, sv) = frame.i420_planes().ok_or_else(short)?;
            copy_plane(sy, s.stride, &mut y, s.w, s.h)?;
            copy_plane(su, s.cw, &mut u, s.cw, s.ch)?;
            copy_plane(sv, s.cw, &mut v, s.cw, s.ch)
        }
        PixelFormat::Nv12 => {
            let (sy, suv) = frame.nv12_planes().ok_or_else(short)?;
            copy_plane(sy, s.stride, &mut y, s.w, s.h)?;
            for row in 0..s.ch {
                let src = suv
                    .get(row * 2 * s.cw..(row + 1) * 2 * s.cw)
                    .ok_or_else(short)?;
                let du = &mut u.0[row * u.1 as usize..][..s.cw];
                let dv = &mut v.0[row * v.1 as usize..][..s.cw];
                for (x, &[pu, pv]) in src.as_chunks::<2>().0.iter().enumerate() {
                    du[x] = pu;
                    dv[x] = pv;
                }
            }
            Ok(())
        }
        _ => Err(s.mismatch()),
    }
}

fn nv12(s: &Source, [mut y, mut uv]: [Plane<'_>; 2]) -> Result<(), CodecError> {
    let frame = s.frame;
    match frame.format {
        PixelFormat::Bgra => bgra_to_nv12_planes(frame, [y, uv]),
        PixelFormat::I420 => i420_to_nv12_planes(frame, [y, uv]),
        PixelFormat::Nv12 => {
            let (sy, suv) = frame.nv12_planes().ok_or_else(short)?;
            copy_plane(sy, s.stride, &mut y, s.w, s.h)?;
            copy_plane(suv, 2 * s.cw, &mut uv, 2 * s.cw, s.ch)
        }
        _ => Err(s.mismatch()),
    }
}

fn yuv444p(s: &Source, [mut y, mut u, mut v]: [Plane<'_>; 3]) -> Result<(), CodecError> {
    let frame = s.frame;
    match frame.format {
        PixelFormat::Bgra => bgra_to_i444_planes(frame, [y, u, v]),
        PixelFormat::I444 => {
            let (sy, su, sv) = frame.i444_planes().ok_or_else(short)?;
            copy_plane(sy, s.stride, &mut y, s.w, s.h)?;
            copy_plane(su, s.w, &mut u, s.w, s.h)?;
            copy_plane(sv, s.w, &mut v, s.w, s.h)
        }
        _ => Err(s.mismatch()),
    }
}

fn nv24(s: &Source, [mut y, mut uv]: [Plane<'_>; 2]) -> Result<(), CodecError> {
    let frame = s.frame;
    match frame.format {
        PixelFormat::Bgra => bgra_to_nv24_planes(frame, [y, uv]),
        PixelFormat::Nv24 => {
            let (sy, suv) = frame.nv24_planes().ok_or_else(short)?;
            copy_plane(sy, s.stride, &mut y, s.w, s.h)?;
            copy_plane(suv, 2 * s.w, &mut uv, 2 * s.w, s.h)
        }
        _ => Err(s.mismatch()),
    }
}
