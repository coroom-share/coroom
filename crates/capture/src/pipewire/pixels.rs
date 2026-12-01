use std::time::{Duration, Instant};

use pipewire::spa::param::video::VideoFormat;

use super::MAX_PTS_AGE;

pub(super) fn is_half_float(format: VideoFormat) -> bool {
    format == VideoFormat::RGBA_F16
}

fn copy_rows(src: &[u8], row: usize, height: u32, src_stride: usize) -> Option<Vec<u8>> {
    if src_stride < row || src.len() < src_stride * (height as usize - 1) + row {
        return None;
    }
    let mut data = crate::pool::take(row * height as usize);
    for (dst, line) in data.chunks_exact_mut(row).zip(src.chunks(src_stride)) {
        dst.copy_from_slice(line.get(..row)?);
    }
    Some(data)
}

pub(super) fn copy_half_float(
    src: &[u8],
    width: u32,
    height: u32,
    src_stride: usize,
) -> Option<Vec<u8>> {
    copy_rows(src, width as usize * 8, height, src_stride)
}

pub(super) fn channel_order(format: VideoFormat) -> Option<bool> {
    if format == VideoFormat::BGRx || format == VideoFormat::BGRA {
        Some(false)
    } else if format == VideoFormat::RGBx || format == VideoFormat::RGBA {
        Some(true)
    } else {
        None
    }
}

pub(super) fn copy_frame(
    src: &[u8],
    width: u32,
    height: u32,
    src_stride: usize,
    swap_rb: bool,
) -> Option<Vec<u8>> {
    let mut data = copy_rows(src, width as usize * 4, height, src_stride)?;
    if swap_rb {
        for px in data.as_chunks_mut::<4>().0 {
            px.swap(0, 2);
        }
    }
    Some(data)
}

pub(super) fn instant_from_monotonic(pts: Duration, now: Instant) -> Option<Instant> {
    let ts = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
    let mono = Duration::new(
        u64::try_from(ts.tv_sec).ok()?,
        u32::try_from(ts.tv_nsec).ok()?,
    );
    let age = mono.checked_sub(pts)?;
    (age <= MAX_PTS_AGE).then(|| now.checked_sub(age)).flatten()
}

pub(super) fn drm_fourcc(format: VideoFormat) -> Option<u32> {
    Some(if format == VideoFormat::BGRx {
        0x3432_5258
    } else if format == VideoFormat::BGRA {
        0x3432_5241
    } else if format == VideoFormat::RGBx {
        0x3432_4258
    } else if format == VideoFormat::RGBA {
        0x3432_4241
    } else {
        return None;
    })
}
