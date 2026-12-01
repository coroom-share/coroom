mod convert {
    mod hdr;
    mod sdr;
}

use coroom_codec::color::f32_to_f16;
use coroom_codec::{ColorSpace, PixelFormat, RawFrame};

fn flat_bgra(width: u32, height: u32, stride: u32, [r, g, b]: [u8; 3]) -> RawFrame {
    let mut data = vec![0u8; stride as usize * height as usize];
    for y in 0..height as usize {
        for x in 0..width as usize {
            let at = y * stride as usize + x * 4;
            data[at..at + 4].copy_from_slice(&[b, g, r, 255]);
        }
    }
    RawFrame {
        frame_id: 3,
        width,
        height,
        format: PixelFormat::Bgra,
        stride,
        data,
        gpu: None,
        color: ColorSpace::SDR,
        pool: None,
    }
}

fn flat_rgba16f(width: u32, height: u32, [r, g, b]: [f32; 3]) -> RawFrame {
    let mut data = Vec::new();
    for _ in 0..width * height {
        for c in [r, g, b, 1.0] {
            data.extend_from_slice(&f32_to_f16(c).to_le_bytes());
        }
    }
    RawFrame::cpu(1, (width, height), PixelFormat::Rgba16F, width * 8, data)
}
