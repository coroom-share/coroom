use crate::{CodecError, RawFrame};

pub fn planar10_to_p010(
    (width, height): (u32, u32),
    [(y, ys), (u, us), (v, vs)]: [(&[u8], usize); 3],
) -> Result<Vec<u8>, CodecError> {
    let (w, h) = (width as usize, height as usize);
    let (cw, ch) = RawFrame::chroma_size(width, height);
    let (cw, ch) = (cw as usize, ch as usize);
    let short = || CodecError::Backend("incomplete 10-bit planes".into());
    let word = |plane: &[u8], stride: usize, x: usize, row: usize| -> Result<u16, CodecError> {
        let at = row * stride + 2 * x;
        let bytes = plane.get(at..at + 2).ok_or_else(short)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]) << 6)
    };
    let mut out = Vec::with_capacity(RawFrame::p010_len(width, height));
    for row in 0..h {
        for x in 0..w {
            out.extend_from_slice(&word(y, ys, x, row)?.to_le_bytes());
        }
    }
    for row in 0..ch {
        for x in 0..cw {
            out.extend_from_slice(&word(u, us, x, row)?.to_le_bytes());
            out.extend_from_slice(&word(v, vs, x, row)?.to_le_bytes());
        }
    }
    Ok(out)
}

pub fn i420_to_nv12_planes(
    frame: &RawFrame,
    [(y_plane, y_stride), (uv_plane, uv_stride)]: [(&mut [u8], u32); 2],
) -> Result<(), CodecError> {
    let Some((y, u, v)) = frame.i420_planes() else {
        return Err(CodecError::Unsupported(format!(
            "expected I420 but got {:?}",
            frame.format
        )));
    };
    let (w, h) = (frame.width as usize, frame.height as usize);
    let (cw, ch) = RawFrame::chroma_size(frame.width, frame.height);
    let (cw, ch) = (cw as usize, ch as usize);
    let (ys, uvs) = (y_stride as usize, uv_stride as usize);
    if ys < w
        || uvs < 2 * cw
        || y_plane.len() < ys * (h - 1) + w
        || uv_plane.len() < uvs * (ch - 1) + 2 * cw
    {
        return Err(CodecError::Unsupported("NV12 planes too small".into()));
    }
    for row in 0..h {
        let src = &y[row * frame.stride as usize..][..w];
        y_plane[row * ys..][..w].copy_from_slice(src);
    }
    for row in 0..ch {
        let dst = &mut uv_plane[row * uvs..][..2 * cw];
        for (x, pair) in dst.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            pair[0] = u[row * cw + x];
            pair[1] = v[row * cw + x];
        }
    }
    Ok(())
}
