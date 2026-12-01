use super::super::fill::{Plane, copy_plane};
use super::{Source, short};
use crate::convert::{TenBitPlanes, to_hdr10_planes};
use crate::{CodecError, PixelFormat};

pub(super) fn p010(s: &Source, [mut y, mut uv]: [Plane<'_>; 2]) -> Result<(), CodecError> {
    let frame = s.frame;
    match frame.format {
        PixelFormat::Bgra | PixelFormat::Rgba16F => {
            to_hdr10_planes(frame, TenBitPlanes::P010 { y, uv })
        }
        PixelFormat::P010 => {
            let (sy, suv) = frame.p010_planes().ok_or_else(short)?;
            copy_plane(sy, s.stride, &mut y, 2 * s.w, s.h)?;
            copy_plane(suv, 4 * s.cw, &mut uv, 4 * s.cw, s.ch)
        }
        _ => Err(s.mismatch()),
    }
}

fn word(src: &[u8], at: usize) -> Result<[u8; 2], CodecError> {
    let bytes = src.get(at..at + 2).ok_or_else(short)?;
    Ok((u16::from_le_bytes([bytes[0], bytes[1]]) >> 6).to_le_bytes())
}

pub(super) fn yuv420p10(s: &Source, [y, u, v]: [Plane<'_>; 3]) -> Result<(), CodecError> {
    let frame = s.frame;
    match frame.format {
        PixelFormat::Bgra | PixelFormat::Rgba16F => {
            to_hdr10_planes(frame, TenBitPlanes::Planar { y, u, v })
        }
        PixelFormat::P010 => {
            let (sy, suv) = frame.p010_planes().ok_or_else(short)?;
            for row in 0..s.h {
                for x in 0..s.w {
                    let value = word(sy, row * s.stride + 2 * x)?;
                    y.0[row * y.1 as usize + 2 * x..][..2].copy_from_slice(&value);
                }
            }
            for row in 0..s.ch {
                for x in 0..s.cw {
                    let cb = word(suv, row * 4 * s.cw + 4 * x)?;
                    let cr = word(suv, row * 4 * s.cw + 4 * x + 2)?;
                    u.0[row * u.1 as usize + 2 * x..][..2].copy_from_slice(&cb);
                    v.0[row * v.1 as usize + 2 * x..][..2].copy_from_slice(&cr);
                }
            }
            Ok(())
        }
        _ => Err(s.mismatch()),
    }
}
