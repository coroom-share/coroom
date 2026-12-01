use super::SyntheticCapturer;

pub const HDR_BLOCK_SCRGB: f32 = 12.5;

const SDR_WHITE_SCRGB: f32 = 203.0 / 80.0;

pub(super) fn half_bits(value: f32) -> u16 {
    if value <= 0.0 {
        return 0;
    }
    let bits = value.to_bits();
    let exponent = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    if exponent <= 0 {
        return 0;
    }
    let mantissa = ((bits & 0x7f_ffff) + 0x1000) >> 13;
    (((exponent as u32) << 10) + mantissa).min(0x7bff) as u16
}

pub(super) fn hdr_table() -> [u16; 256] {
    std::array::from_fn(|i| {
        let v = i as f32 / 255.0;
        let linear = if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        };
        half_bits(linear * SDR_WHITE_SCRGB)
    })
}

impl SyntheticCapturer {
    pub(super) fn to_hdr(&self, table: &[u16; 256], bgra: &[u8], frame_id: u64) -> Vec<u8> {
        let w = self.width as usize;
        let h = self.height as usize;
        let mut out = Vec::with_capacity(w * h * 8);
        for px in bgra.as_chunks::<4>().0 {
            for c in [px[2], px[1], px[0]] {
                out.extend_from_slice(&table[usize::from(c)].to_le_bytes());
            }
            out.extend_from_slice(&half_bits(1.0).to_le_bytes());
        }
        let side = (h / 6).max(1);
        let (bx, by) = self.block_position(frame_id, side);
        let bright = half_bits(HDR_BLOCK_SCRGB).to_le_bytes();
        for y in by..(by + side).min(h) {
            for x in bx..(bx + side).min(w) {
                let at = (y * w + x) * 8;
                for c in 0..3 {
                    out[at + 2 * c..at + 2 * c + 2].copy_from_slice(&bright);
                }
            }
        }
        out
    }
}
