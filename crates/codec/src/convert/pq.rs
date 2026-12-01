use std::sync::OnceLock;

use crate::color::{
    BT709_TO_BT2020, PQ_MAX_NITS, SCRGB_NITS, SDR_WHITE_NITS, f16_to_f32, mul3, pq_from_nits,
    srgb_to_linear,
};
use crate::{PixelFormat, RawFrame};

#[cfg(test)]
mod tests;

pub(super) struct PqTable(Vec<f32>);

const PQ_TABLE_OCTAVES: u32 = 32;
const PQ_TABLE_STEP_SHIFT: u32 = 23 - 7;
const PQ_TABLE_MIN_BITS: u32 = (127 - PQ_TABLE_OCTAVES) << 23;
const PQ_TABLE_LEN: usize = (PQ_TABLE_OCTAVES << 7) as usize + 1;

impl PqTable {
    pub(super) fn get() -> &'static PqTable {
        static TABLE: OnceLock<PqTable> = OnceLock::new();
        TABLE.get_or_init(|| {
            PqTable(
                (0..PQ_TABLE_LEN as u32)
                    .map(|i| {
                        let y = f32::from_bits(PQ_TABLE_MIN_BITS + (i << PQ_TABLE_STEP_SHIFT));
                        pq_from_nits(y * PQ_MAX_NITS)
                    })
                    .collect(),
            )
        })
    }

    #[inline]
    pub(super) fn encode(&self, nits: f32) -> f32 {
        #[allow(clippy::manual_clamp)]
        let y = (nits * (1.0 / PQ_MAX_NITS)).max(0.0).min(1.0);
        let bits = y.to_bits();
        if bits < PQ_TABLE_MIN_BITS {
            return self.0[0] * y * (1u64 << PQ_TABLE_OCTAVES) as f32;
        }
        let rel = bits - PQ_TABLE_MIN_BITS;
        let index = (rel >> PQ_TABLE_STEP_SHIFT) as usize;
        let (Some(&low), Some(&high)) = (self.0.get(index), self.0.get(index + 1)) else {
            return self.0[PQ_TABLE_LEN - 1];
        };
        let frac = (rel & ((1 << PQ_TABLE_STEP_SHIFT) - 1)) as f32
            * (1.0 / (1u32 << PQ_TABLE_STEP_SHIFT) as f32);
        low + (high - low) * frac
    }
}

fn f16_table() -> &'static [f32; 65536] {
    static TABLE: OnceLock<Box<[f32; 65536]>> = OnceLock::new();
    TABLE.get_or_init(|| Box::new(std::array::from_fn(|bits| f16_to_f32(bits as u16))))
}

fn srgb_table() -> &'static [f32; 256] {
    static TABLE: OnceLock<[f32; 256]> = OnceLock::new();
    TABLE.get_or_init(|| std::array::from_fn(|i| srgb_to_linear(i as f32 / 255.0)))
}

pub(super) fn hdr_row(frame: &RawFrame, row: usize, out: &mut [[f32; 3]]) {
    let pq = PqTable::get();
    let w = frame.width as usize;
    let start = row * frame.stride as usize;
    let encode = |rgb709: [f32; 3], scale: f32| {
        let [r, g, b] = mul3(&BT709_TO_BT2020, rgb709);
        [
            pq.encode(r * scale),
            pq.encode(g * scale),
            pq.encode(b * scale),
        ]
    };
    if frame.format == PixelFormat::Bgra {
        let lut = srgb_table();
        let line = &frame.data[start..start + 4 * w];
        for (dst, px) in out.iter_mut().zip(line.as_chunks::<4>().0) {
            let rgb = [
                lut[usize::from(px[2])],
                lut[usize::from(px[1])],
                lut[usize::from(px[0])],
            ];
            *dst = encode(rgb, SDR_WHITE_NITS);
        }
    } else {
        let halves = f16_table();
        let line = &frame.data[start..start + 8 * w];
        for (dst, px) in out.iter_mut().zip(line.as_chunks::<8>().0) {
            let half = |i: usize| halves[usize::from(u16::from_le_bytes([px[i], px[i + 1]]))];
            *dst = encode([half(0), half(2), half(4)], SCRGB_NITS);
        }
    }
}
