use super::pq::hdr_row;
use crate::RawFrame;
use crate::color::Matrix;

pub(super) enum Band<'a> {
    P010 {
        y: &'a mut [u8],
        uv: &'a mut [u8],
    },
    Planar {
        y: &'a mut [u8],
        u: &'a mut [u8],
        v: &'a mut [u8],
    },
}

fn ycbcr10(matrix: Matrix, [r, g, b]: [f32; 3]) -> (f32, f32, f32) {
    let (kr, kb) = matrix.coefficients();
    let y = kr * r + (1.0 - kr - kb) * g + kb * b;
    let cb = (b - y) / (2.0 * (1.0 - kb));
    let cr = (r - y) / (2.0 * (1.0 - kr));
    (64.0 + 876.0 * y, 512.0 + 896.0 * cb, 512.0 + 896.0 * cr)
}

#[inline]
fn code10(value: f32) -> u16 {
    (value.clamp(0.0, 1023.0) + 0.5) as u16
}

fn put_word(plane: &mut [u8], stride: usize, x: usize, y: usize, value: u16) {
    let at = y * stride + 2 * x;
    plane[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

pub(super) fn hdr_band(
    frame: &RawFrame,
    band: Band<'_>,
    strides: [usize; 3],
    first: usize,
    rows: usize,
) {
    let (w, h) = (frame.width as usize, frame.height as usize);
    let cw = w.div_ceil(2);
    let matrix = Matrix::Bt2020;
    let mut top = vec![[0.0f32; 3]; w];
    let mut bottom = vec![[0.0f32; 3]; w];
    let msb = matches!(band, Band::P010 { .. });
    let shift = |code: u16| if msb { code << 6 } else { code };
    let mut band = band;
    for local in 0..rows {
        let cy = first + local;
        let (y0, y1) = (2 * cy, (2 * cy + 1).min(h - 1));
        hdr_row(frame, y0, &mut top);
        if y1 != y0 {
            hdr_row(frame, y1, &mut bottom);
        } else {
            bottom.copy_from_slice(&top);
        }
        let luma_plane = match &mut band {
            Band::P010 { y, .. } | Band::Planar { y, .. } => &mut **y,
        };
        for (line, pixels) in [(0, &top), (1, &bottom)] {
            if 2 * cy + line >= h {
                break;
            }
            for (x, rgb) in pixels.iter().enumerate() {
                let (yv, _, _) = ycbcr10(matrix, *rgb);
                put_word(
                    luma_plane,
                    strides[0],
                    x,
                    2 * local + line,
                    shift(code10(yv)),
                );
            }
        }
        for cx in 0..cw {
            let (x0, x1) = (2 * cx, (2 * cx + 1).min(w - 1));
            let mut sum = [0.0f32; 3];
            for px in [top[x0], top[x1], bottom[x0], bottom[x1]] {
                for c in 0..3 {
                    sum[c] += px[c] * 0.25;
                }
            }
            let (_, cb, cr) = ycbcr10(matrix, sum);
            let (cb, cr) = (shift(code10(cb)), shift(code10(cr)));
            match &mut band {
                Band::P010 { uv, .. } => {
                    put_word(uv, strides[1], 2 * cx, local, cb);
                    put_word(uv, strides[1], 2 * cx + 1, local, cr);
                }
                Band::Planar { u, v, .. } => {
                    put_word(u, strides[1], cx, local, cb);
                    put_word(v, strides[2], cx, local, cr);
                }
            }
        }
    }
}
