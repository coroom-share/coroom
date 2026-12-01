use coroom_codec::{PixelFormat, RawFrame};

pub fn downscale_bgra(
    data: &[u8],
    stride: u32,
    (width, height): (u32, u32),
    max_width: u32,
    frame_id: u64,
) -> Option<RawFrame> {
    if width == 0 || height == 0 || (stride as usize) < width as usize * 4 {
        return None;
    }
    if data.len() < stride as usize * (height as usize - 1) + width as usize * 4 {
        return None;
    }
    let even = |value: u32| (value.max(2) / 2) * 2;
    let out_w = even(width.min(max_width));
    let out_h =
        even(((u64::from(height) * u64::from(out_w)) / u64::from(width.max(1))).max(2) as u32);
    let mut out = vec![0u8; out_w as usize * out_h as usize * 4];
    for oy in 0..out_h {
        let y0 = (u64::from(oy) * u64::from(height) / u64::from(out_h)) as usize;
        let y1 = ((u64::from(oy + 1) * u64::from(height) / u64::from(out_h)) as usize)
            .max(y0 + 1)
            .min(height as usize);
        for ox in 0..out_w {
            let x0 = (u64::from(ox) * u64::from(width) / u64::from(out_w)) as usize;
            let x1 = ((u64::from(ox + 1) * u64::from(width) / u64::from(out_w)) as usize)
                .max(x0 + 1)
                .min(width as usize);
            let mut sum = [0u32; 4];
            for y in y0..y1 {
                let row = y * stride as usize;
                for x in x0..x1 {
                    let at = row + x * 4;
                    for (channel, value) in sum.iter_mut().zip(&data[at..at + 4]) {
                        *channel += u32::from(*value);
                    }
                }
            }
            let count = ((y1 - y0) * (x1 - x0)) as u32;
            let at = (oy as usize * out_w as usize + ox as usize) * 4;
            for (dst, channel) in out[at..at + 4].iter_mut().zip(sum) {
                *dst = (channel / count.max(1)) as u8;
            }
        }
    }
    Some(RawFrame::cpu(
        frame_id,
        (out_w, out_h),
        PixelFormat::Bgra,
        out_w * 4,
        out,
    ))
}
