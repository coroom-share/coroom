use yuv::{
    BufferStoreMut, YuvBiPlanarImageMut, YuvConversionMode, YuvError, YuvPlanarImageMut, YuvRange,
    YuvStandardMatrix, bgra_to_yuv_nv12, bgra_to_yuv_nv24, bgra_to_yuv420, bgra_to_yuv444,
};

use super::{MATRIX, RANGE, check_bgra};
use crate::{CodecError, ColorSpace, PixelFormat, RawFrame};

type Planar<'a> = YuvPlanarImageMut<'a, u8>;
type BiPlanar<'a> = YuvBiPlanarImageMut<'a, u8>;
type Convert<I> =
    fn(&mut I, &[u8], u32, YuvRange, YuvStandardMatrix, YuvConversionMode) -> Result<(), YuvError>;

pub fn bgra_to_i420(frame: &RawFrame) -> Result<RawFrame, CodecError> {
    let mut data = Vec::new();
    bgra_to_i420_into(frame, &mut data)?;
    Ok(RawFrame {
        frame_id: frame.frame_id,
        width: frame.width,
        height: frame.height,
        format: PixelFormat::I420,
        stride: frame.width,
        data,
        gpu: None,
        color: ColorSpace::SDR,
        pool: None,
    })
}

pub fn bgra_to_i420_into(frame: &RawFrame, out: &mut Vec<u8>) -> Result<(), CodecError> {
    check_bgra(frame)?;
    let (cw, ch) = RawFrame::chroma_size(frame.width, frame.height);
    let y_len = frame.width as usize * frame.height as usize;
    let c_len = cw as usize * ch as usize;
    out.resize(y_len + 2 * c_len, 0);
    let (y_plane, chroma) = out.split_at_mut(y_len);
    let (u_plane, v_plane) = chroma.split_at_mut(c_len);
    bgra_to_i420_planes(
        frame,
        [(y_plane, frame.width), (u_plane, cw), (v_plane, cw)],
    )
}

pub fn bgra_to_i420_planes(
    frame: &RawFrame,
    planes: [(&mut [u8], u32); 3],
) -> Result<(), CodecError> {
    planar(frame, planes, bgra_to_yuv420, "I420")
}

pub fn bgra_to_nv12_planes(
    frame: &RawFrame,
    planes: [(&mut [u8], u32); 2],
) -> Result<(), CodecError> {
    bi_planar(frame, planes, bgra_to_yuv_nv12, "NV12")
}

pub fn bgra_to_i444(frame: &RawFrame) -> Result<RawFrame, CodecError> {
    check_bgra(frame)?;
    let len = frame.width as usize * frame.height as usize;
    let mut data = vec![0u8; 3 * len];
    let (y_plane, chroma) = data.split_at_mut(len);
    let (u_plane, v_plane) = chroma.split_at_mut(len);
    let w = frame.width;
    bgra_to_i444_planes(frame, [(y_plane, w), (u_plane, w), (v_plane, w)])?;
    Ok(RawFrame::cpu(
        frame.frame_id,
        (frame.width, frame.height),
        PixelFormat::I444,
        frame.width,
        data,
    ))
}

pub fn bgra_to_i444_planes(
    frame: &RawFrame,
    planes: [(&mut [u8], u32); 3],
) -> Result<(), CodecError> {
    planar(frame, planes, bgra_to_yuv444, "I444")
}

pub fn bgra_to_nv24_planes(
    frame: &RawFrame,
    planes: [(&mut [u8], u32); 2],
) -> Result<(), CodecError> {
    bi_planar(frame, planes, bgra_to_yuv_nv24, "NV24")
}

fn planar<'a>(
    frame: &RawFrame,
    [
        (y_plane, y_stride),
        (u_plane, u_stride),
        (v_plane, v_stride),
    ]: [(&'a mut [u8], u32); 3],
    convert: Convert<Planar<'a>>,
    name: &str,
) -> Result<(), CodecError> {
    check_bgra(frame)?;
    let mut image = Planar {
        y_plane: BufferStoreMut::Borrowed(y_plane),
        y_stride,
        u_plane: BufferStoreMut::Borrowed(u_plane),
        u_stride,
        v_plane: BufferStoreMut::Borrowed(v_plane),
        v_stride,
        width: frame.width,
        height: frame.height,
    };
    run(frame, &mut image, convert, name)
}

fn bi_planar<'a>(
    frame: &RawFrame,
    [(y_plane, y_stride), (uv_plane, uv_stride)]: [(&'a mut [u8], u32); 2],
    convert: Convert<BiPlanar<'a>>,
    name: &str,
) -> Result<(), CodecError> {
    check_bgra(frame)?;
    let mut image = BiPlanar {
        y_plane: BufferStoreMut::Borrowed(y_plane),
        y_stride,
        uv_plane: BufferStoreMut::Borrowed(uv_plane),
        uv_stride,
        width: frame.width,
        height: frame.height,
    };
    run(frame, &mut image, convert, name)
}

fn run<I>(
    frame: &RawFrame,
    image: &mut I,
    convert: Convert<I>,
    name: &str,
) -> Result<(), CodecError> {
    convert(
        image,
        &frame.data,
        frame.stride,
        RANGE,
        MATRIX,
        YuvConversionMode::Balanced,
    )
    .map_err(|err| CodecError::Backend(format!("BGRA → {name} conversion: {err}")))
}
