use super::MIN_PSNR_DB;
use crate::{EncodedSlice, PixelFormat, RawFrame};

pub(crate) fn test_pattern(side: u32, frame_id: u64) -> RawFrame {
    let side_usize = side as usize;
    let mut data = vec![0u8; side_usize * side_usize * 4];
    for (i, pixel) in data.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (i % side_usize, i / side_usize);
        let shift = frame_id as usize * 3;
        *pixel = [
            ((x + shift) * 255 / side_usize) as u8,
            (y * 255 / side_usize) as u8,
            (((x + y) / 2 + shift) % 256) as u8,
            255,
        ];
    }
    RawFrame {
        frame_id,
        width: side,
        height: side,
        format: PixelFormat::Bgra,
        stride: side * 4,
        data,
        gpu: None,
        color: crate::ColorSpace::SDR,
        pool: None,
    }
}

pub(super) fn split_frames(slices: Vec<EncodedSlice>) -> Vec<Vec<EncodedSlice>> {
    let mut frames: Vec<Vec<EncodedSlice>> = Vec::new();
    for slice in slices {
        match frames.last_mut() {
            Some(frame) if frame[0].frame_id == slice.frame_id => frame.push(slice),
            _ => frames.push(vec![slice]),
        }
    }
    frames
}

pub(super) fn check_image(image: &RawFrame) -> Result<(), String> {
    match luma_psnr(image) {
        Some(psnr) if psnr < MIN_PSNR_DB => Err(format!(
            "its image does not match the original (frame {}: PSNR {psnr:.1} dB, minimum \
             {MIN_PSNR_DB:.0})",
            image.frame_id
        )),
        _ => Ok(()),
    }
}

pub(crate) fn luma_psnr(image: &RawFrame) -> Option<f64> {
    if image.width != image.height || image.width == 0 {
        return None;
    }
    let pattern = test_pattern(image.width, image.frame_id);
    let expected = match image.format {
        PixelFormat::I420 | PixelFormat::Nv12 => crate::convert::bgra_to_i420(&pattern).ok()?,
        PixelFormat::I444 => crate::convert::bgra_to_i444(&pattern).ok()?,
        _ => return None,
    };
    let side = image.width as usize;
    let stride = image.stride as usize;
    let mut squared = 0f64;
    for y in 0..side {
        let got = image.data.get(y * stride..y * stride + side)?;
        let want = expected.data.get(y * side..(y + 1) * side)?;
        for (a, b) in got.iter().zip(want) {
            let d = f64::from(*a) - f64::from(*b);
            squared += d * d;
        }
    }
    let mse = squared / (side * side) as f64;
    Some(if mse == 0.0 {
        f64::INFINITY
    } else {
        10.0 * (255.0 * 255.0 / mse).log10()
    })
}
