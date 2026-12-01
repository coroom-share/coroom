use crate::{PixelFormat, RawFrame};

pub fn synthetic_frame(width: u32, height: u32, frame_id: u64) -> RawFrame {
    let (w, h) = (width as usize, height as usize);
    let stride = width * 4;
    let mut data = vec![0u8; w * h * 4];
    let shift = frame_id as usize * 3;
    for (y, row) in data.chunks_exact_mut(w * 4).enumerate() {
        for (x, px) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            *px = [
                ((x + shift) * 255 / w.max(1)) as u8,
                (y * 255 / h.max(1)) as u8,
                (((x + y) / 2 + shift) % 256) as u8,
                255,
            ];
        }
    }
    RawFrame::cpu(frame_id, (width, height), PixelFormat::Bgra, stride, data)
}

pub fn hard_frame(width: u32, height: u32, frame_id: u64) -> RawFrame {
    const BLOCK: usize = 16;
    let (w, h) = (width as usize, height as usize);
    let stride = width * 4;
    let mut data = vec![0u8; w * h * 4];
    let blocks_x = w.div_ceil(BLOCK);
    let mut state = frame_id.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let shades: Vec<[u8; 4]> = (0..blocks_x * h.div_ceil(BLOCK))
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let [b, g, r, ..] = state.to_le_bytes();
            [b, g, r, 255]
        })
        .collect();
    for (y, row) in data.chunks_exact_mut(w * 4).enumerate() {
        for (x, px) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            *px = shades[(y / BLOCK) * blocks_x + x / BLOCK];
        }
    }
    RawFrame::cpu(frame_id, (width, height), PixelFormat::Bgra, stride, data)
}
