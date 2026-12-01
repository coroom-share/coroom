use super::SyntheticCapturer;
use crate::{CursorShape, CursorState};

pub const CURSOR_SHAPE_ID: u64 = 1;

pub const CURSOR_SIDE: u32 = 12;

const BANDS: usize = 8;
const PERIOD: usize = 256;
const COUNTER_BITS: usize = 32;

pub fn cursor_shape() -> CursorShape {
    let side = CURSOR_SIDE as usize;
    let mut rgba = vec![0u8; side * side * 4];
    for y in 0..side {
        for x in 0..side {
            if x > y || (y >= side - 1 && x > 0) {
                continue;
            }
            let edge = x == 0 || x == y || y == side - 2;
            let colour = if edge { 0 } else { 255 };
            rgba[(y * side + x) * 4..][..4].copy_from_slice(&[colour, colour, colour, 255]);
        }
    }
    CursorShape {
        shape_id: CURSOR_SHAPE_ID,
        width: CURSOR_SIDE,
        height: CURSOR_SIDE,
        hotspot_x: 0,
        hotspot_y: 0,
        rgba,
    }
}

fn bounce(step: u64, span: usize) -> usize {
    if span == 0 {
        return 0;
    }
    let span = span as u64;
    let phase = step % (2 * span);
    (if phase < span {
        phase
    } else {
        2 * span - phase
    }) as usize
}

pub(super) fn band_rows(width: u32) -> Vec<Vec<u8>> {
    let row_len = width as usize + PERIOD;
    (0..BANDS)
        .map(|band| {
            let tint = (band * 255 / (BANDS - 1)) as u8;
            (0..row_len)
                .flat_map(|x| {
                    let t = (x % PERIOD) as u8;
                    [tint, 255 - t, t, 255]
                })
                .collect()
        })
        .collect()
}

impl SyntheticCapturer {
    pub(super) fn block_position(&self, frame_id: u64, side: usize) -> (usize, usize) {
        let w = self.width as usize;
        let h = self.height as usize;
        (
            bounce(frame_id * 7, w.saturating_sub(side)),
            bounce(frame_id * 5, h.saturating_sub(side)),
        )
    }

    fn cursor_position(&self, frame_id: u64) -> (usize, usize) {
        let w = self.width as usize;
        let h = self.height as usize;
        (
            bounce(frame_id * 11 + 40, w.saturating_sub(1)),
            bounce(frame_id * 3 + 90, h.saturating_sub(1)),
        )
    }

    pub fn render(&self, frame_id: u64) -> (Vec<u8>, CursorState) {
        let w = self.width as usize;
        let h = self.height as usize;
        let stride = w * 4;
        let mut data = crate::pool::take(stride * h);

        for (y, row) in data.chunks_exact_mut(stride).enumerate() {
            let band = y * BANDS / h;
            let speed = band as u64 + 1;
            let shift = ((frame_id * speed * 2) % PERIOD as u64) as usize;
            row.copy_from_slice(&self.band_rows[band][shift * 4..(shift + w) * 4]);
        }

        let fill = |data: &mut [u8], x0: usize, y0: usize, x1: usize, y1: usize, src: &[u8]| {
            let (x1, y1) = (x1.min(w), y1.min(h));
            if x0 >= x1 {
                return;
            }
            for y in y0..y1 {
                let at = y * stride + x0 * 4;
                data[at..at + (x1 - x0) * 4].copy_from_slice(&src[..(x1 - x0) * 4]);
            }
        };

        let side = (h / 6).max(1);
        let (bx, by) = self.block_position(frame_id, side);
        fill(&mut data, bx, by, bx + side, by + side, &self.white_row);

        let bar_w = (w / 64).max(1);
        let bar_h = (h / 16).max(1);
        for bit in 0..COUNTER_BITS {
            let src = if frame_id >> (COUNTER_BITS - 1 - bit) & 1 == 1 {
                &self.white_row
            } else {
                &self.black_row
            };
            let x0 = bit * bar_w;
            fill(
                &mut data,
                x0,
                0,
                x0 + bar_w.saturating_sub(1).max(1),
                bar_h,
                src,
            );
        }

        let (cx, cy) = self.cursor_position(frame_id);
        let cursor = CursorState {
            x: cx as i32,
            y: cy as i32,
            visible: true,
            shape_id: CURSOR_SHAPE_ID,
        };
        (data, cursor)
    }
}
