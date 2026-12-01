#[derive(Debug, Default)]
pub(super) struct Watch {
    pub(super) frames: u64,
    pub(super) content: bool,
}

pub(super) fn has_content(
    data: &[u8],
    width: u32,
    height: u32,
    stride: usize,
    bytes_per_pixel: usize,
) -> bool {
    const GRID: u32 = 8;
    for gy in 0..GRID {
        let y = (height - 1) * gy / (GRID - 1).max(1);
        for gx in 0..GRID {
            let x = (width - 1) * gx / (GRID - 1).max(1);
            let at = y as usize * stride + x as usize * bytes_per_pixel;
            let Some(px) = data.get(at..at + bytes_per_pixel) else {
                continue;
            };
            let lit = if bytes_per_pixel == 4 {
                px[..3].iter().any(|&c| c > 8)
            } else {
                px[..6]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .any(|c| u16::from_le_bytes(*c) & 0x7fff > 0x2000)
            };
            if lit {
                return true;
            }
        }
    }
    false
}

pub(super) fn signature(
    data: &[u8],
    width: u32,
    height: u32,
    stride: usize,
    bytes_per_pixel: usize,
) -> u64 {
    const GRID: u32 = 32;
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for gy in 0..GRID {
        let y = (height.saturating_sub(1)) * gy / (GRID - 1);
        for gx in 0..GRID {
            let x = (width.saturating_sub(1)) * gx / (GRID - 1);
            let at = y as usize * stride + x as usize * bytes_per_pixel;
            for &byte in data.get(at..at + bytes_per_pixel).unwrap_or(&[]) {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
            }
        }
    }
    hash
}
