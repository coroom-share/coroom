use super::band::{Band, hdr_band};
use super::{check_bgra, check_rgba16f};
use crate::color::{SCRGB_NITS, SDR_WHITE_NITS, f16_to_f32, linear_to_srgb, tone_map};
use crate::{CodecError, ColorSpace, PixelFormat, RawFrame};

#[derive(Debug)]
pub enum TenBitPlanes<'a> {
    P010 {
        y: (&'a mut [u8], u32),
        uv: (&'a mut [u8], u32),
    },
    Planar {
        y: (&'a mut [u8], u32),
        u: (&'a mut [u8], u32),
        v: (&'a mut [u8], u32),
    },
}

pub fn to_hdr10_planes(frame: &RawFrame, out: TenBitPlanes<'_>) -> Result<(), CodecError> {
    match frame.format {
        PixelFormat::Bgra => check_bgra(frame)?,
        PixelFormat::Rgba16F => check_rgba16f(frame)?,
        other => {
            return Err(CodecError::Unsupported(format!(
                "the HDR conversion expects BGRA or floating-point RGBA, not {other:?}"
            )));
        }
    }
    let (w, h) = (frame.width as usize, frame.height as usize);
    let (cw, ch) = RawFrame::chroma_size(frame.width, frame.height);
    let (cw, ch) = (cw as usize, ch as usize);
    let too_small = || CodecError::Unsupported("10-bit planes too small".into());
    let fits = |plane: &[u8], stride: u32, row: usize, rows: usize| {
        stride as usize >= row && plane.len() >= stride as usize * (rows - 1) + row
    };
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .clamp(1, 8);
    let per = ch.div_ceil(threads).max(1);
    let mut bands: Vec<(Band<'_>, usize, usize)> = Vec::with_capacity(threads);
    let strides;
    match out {
        TenBitPlanes::P010 { y, uv } => {
            if !fits(y.0, y.1, 2 * w, h) || !fits(uv.0, uv.1, 4 * cw, ch) {
                return Err(too_small());
            }
            strides = [y.1 as usize, uv.1 as usize, 0];
            let luma = y.0.chunks_mut(2 * per * strides[0]);
            let chroma = uv.0.chunks_mut(per * strides[1]);
            for (index, (y, uv)) in luma.zip(chroma).enumerate() {
                let first = index * per;
                if first < ch {
                    bands.push((Band::P010 { y, uv }, first, per.min(ch - first)));
                }
            }
        }
        TenBitPlanes::Planar { y, u, v } => {
            if !fits(y.0, y.1, 2 * w, h)
                || !fits(u.0, u.1, 2 * cw, ch)
                || !fits(v.0, v.1, 2 * cw, ch)
            {
                return Err(too_small());
            }
            strides = [y.1 as usize, u.1 as usize, v.1 as usize];
            let luma = y.0.chunks_mut(2 * per * strides[0]);
            let us = u.0.chunks_mut(per * strides[1]);
            let vs = v.0.chunks_mut(per * strides[2]);
            for (index, ((y, u), v)) in luma.zip(us).zip(vs).enumerate() {
                let first = index * per;
                if first < ch {
                    bands.push((Band::Planar { y, u, v }, first, per.min(ch - first)));
                }
            }
        }
    }
    std::thread::scope(|scope| {
        for (band, first, rows) in bands {
            scope.spawn(move || hdr_band(frame, band, strides, first, rows));
        }
    });
    Ok(())
}

pub fn to_p010(frame: &RawFrame) -> Result<RawFrame, CodecError> {
    let (cw, _) = RawFrame::chroma_size(frame.width, frame.height);
    let y_len = 2 * frame.width as usize * frame.height as usize;
    let mut data = vec![0u8; RawFrame::p010_len(frame.width, frame.height)];
    let (y, uv) = data.split_at_mut(y_len);
    to_hdr10_planes(
        frame,
        TenBitPlanes::P010 {
            y: (y, 2 * frame.width),
            uv: (uv, 4 * cw),
        },
    )?;
    Ok(RawFrame::cpu(
        frame.frame_id,
        (frame.width, frame.height),
        PixelFormat::P010,
        2 * frame.width,
        data,
    )
    .with_color(ColorSpace::HDR10))
}

pub fn rgba16f_to_bgra(frame: &RawFrame) -> Result<RawFrame, CodecError> {
    check_rgba16f(frame)?;
    let (w, h) = (frame.width as usize, frame.height as usize);
    let mut data = Vec::with_capacity(w * h * 4);
    let scale = SCRGB_NITS / SDR_WHITE_NITS;
    let byte = |c: f32| (linear_to_srgb(c.clamp(0.0, 1.0)) * 255.0).round() as u8;
    for row in frame.data.chunks(frame.stride as usize).take(h) {
        for px in row[..w * 8].as_chunks::<8>().0 {
            let half = |i: usize| f16_to_f32(u16::from_le_bytes([px[i], px[i + 1]])) * scale;
            let [r, g, b] = tone_map([half(0), half(2), half(4)]);
            data.extend_from_slice(&[byte(b), byte(g), byte(r), 255]);
        }
    }
    Ok(RawFrame::cpu(
        frame.frame_id,
        (frame.width, frame.height),
        PixelFormat::Bgra,
        frame.width * 4,
        data,
    ))
}
