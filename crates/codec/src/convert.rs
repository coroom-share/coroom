mod band;
mod hdr;
mod pq;
mod repack;
mod sdr;

use yuv::{YuvRange, YuvStandardMatrix};

use crate::{CodecError, PixelFormat, RawFrame};

pub use hdr::{TenBitPlanes, rgba16f_to_bgra, to_hdr10_planes, to_p010};
pub use repack::{i420_to_nv12_planes, planar10_to_p010};
pub use sdr::{
    bgra_to_i420, bgra_to_i420_into, bgra_to_i420_planes, bgra_to_i444, bgra_to_i444_planes,
    bgra_to_nv12_planes, bgra_to_nv24_planes,
};

pub const MATRIX: YuvStandardMatrix = YuvStandardMatrix::Bt709;

pub const RANGE: YuvRange = YuvRange::Limited;

fn check_rgba16f(frame: &RawFrame) -> Result<(), CodecError> {
    check_frame(
        frame,
        PixelFormat::Rgba16F,
        "floating-point RGBA",
        "RGBA",
        8,
    )
}

fn check_bgra(frame: &RawFrame) -> Result<(), CodecError> {
    check_frame(frame, PixelFormat::Bgra, "BGRA", "BGRA", 4)
}

fn check_frame(
    frame: &RawFrame,
    format: PixelFormat,
    expected: &str,
    name: &str,
    bytes_per_pixel: usize,
) -> Result<(), CodecError> {
    if frame.format != format {
        return Err(CodecError::Unsupported(format!(
            "expected {expected} but got {:?}",
            frame.format
        )));
    }
    if frame.width == 0 || frame.height == 0 {
        return Err(CodecError::Unsupported("empty frame".into()));
    }
    let row = frame.width as usize * bytes_per_pixel;
    let needed = frame.stride as usize * (frame.height as usize - 1) + row;
    if (frame.stride as usize) < row || frame.data.len() < needed {
        return Err(CodecError::Unsupported(format!(
            "{name} buffer of {} bytes with a {}-byte row is too small for {}×{}",
            frame.data.len(),
            frame.stride,
            frame.width,
            frame.height
        )));
    }
    Ok(())
}
