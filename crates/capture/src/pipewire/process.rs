use std::os::fd::{BorrowedFd, OwnedFd};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use pipewire as pw;
use pw::spa::buffer::{ChunkFlags, Data, DataType};

use super::buffer::Dequeued;
use super::cursor::track_cursor;
use super::pixels::{
    channel_order, copy_frame, copy_half_float, drm_fourcc, instant_from_monotonic, is_half_float,
};
use super::state::StreamState;
use crate::{CapturedFrame, DmaBufFrame, DmaBufPlane, FramePacer, FramePixels};

fn dmabuf_planes(datas: &[Data]) -> Option<Vec<DmaBufPlane>> {
    let mut planes = Vec::with_capacity(datas.len());
    for data in datas {
        if data.type_() != DataType::DmaBuf {
            return None;
        }
        let raw = i32::try_from(data.as_raw().fd).ok().filter(|fd| *fd >= 0)?;
        let fd: OwnedFd = unsafe { BorrowedFd::borrow_raw(raw) }
            .try_clone_to_owned()
            .ok()?;
        let chunk = data.chunk();
        planes.push(DmaBufPlane {
            fd,
            offset: chunk.offset(),
            stride: u32::try_from(chunk.stride()).ok()?,
        });
    }
    (!planes.is_empty()).then_some(planes)
}

fn dmabuf_pixels(state: &StreamState, buffer: Dequeued) -> Option<(FramePixels, u32)> {
    let fourcc = drm_fourcc(state.format.format())?;
    let planes = dmabuf_planes(buffer.datas())?;
    let release: crate::Release = Arc::new(buffer.retain()?);
    let size = state.format.size();
    Some((
        FramePixels::DmaBuf(Arc::new(DmaBufFrame {
            planes,
            modifier: state.format.modifier(),
            fourcc,
            width: size.width,
            height: size.height,
            release: Some(release),
        })),
        0,
    ))
}

fn shm_pixels(state: &StreamState, data: &Data, swap_rb: bool) -> Option<(FramePixels, u32)> {
    let size = state.format.size();
    let half_float = is_half_float(state.format.format());
    let chunk = data.chunk();
    let (offset, len) = (chunk.offset() as usize, chunk.size() as usize);
    let bytes_per_pixel = if half_float { 8 } else { 4 };
    let stride = match usize::try_from(chunk.stride()) {
        Ok(stride) if stride > 0 => stride,
        _ => size.width as usize * bytes_per_pixel,
    };
    let bytes = unsafe {
        let raw = data.as_raw();
        if raw.data.is_null() {
            return None;
        }
        std::slice::from_raw_parts(raw.data as *const u8, raw.maxsize as usize)
    };
    let src = bytes.get(offset..offset.saturating_add(len))?;
    let pixels = if half_float {
        FramePixels::Rgba16F {
            data: copy_half_float(src, size.width, size.height, stride)?,
            stride: size.width * 8,
        }
    } else {
        FramePixels::Bgra {
            data: copy_frame(src, size.width, size.height, stride, swap_rb)?,
            stride: size.width * 4,
        }
    };
    Some((pixels, 1))
}

pub(super) fn process(stream: &pw::stream::Stream, state: &mut StreamState) {
    let Some(buffer) = Dequeued::next(stream, &state.release) else {
        return;
    };
    let arrived = Instant::now();
    let cursor = track_cursor(state, buffer.cursor());
    let size = state.format.size();
    let swap_rb = match channel_order(state.format.format()) {
        Some(swap_rb) => swap_rb,
        None if is_half_float(state.format.format()) => false,
        None => return,
    };
    let Some(data) = buffer.datas().first() else {
        return;
    };
    let chunk = data.chunk();
    if chunk.size() == 0
        || chunk.flags().contains(ChunkFlags::CORRUPTED)
        || size.width == 0
        || size.height == 0
    {
        crate::counters::record_empty();
        return;
    }
    crate::counters::record_arrived();
    let pts = buffer.pts();
    let compositor = *state.compositor_pts.get_or_insert(pts.is_some());
    let at = match pts {
        Some(pts) if compositor => pts,
        _ => arrived.saturating_duration_since(state.epoch),
    };
    let captured_at = pts
        .and_then(|pts| instant_from_monotonic(pts, arrived))
        .unwrap_or(arrived);
    if let Some(fps) = state.mailbox.take_max_fps() {
        state.pacer = FramePacer::new(fps);
    }
    if !state.pacer.accept(at) {
        crate::counters::record_paced_out();
        return;
    }
    let taken = if state.dmabuf && data.type_() == DataType::DmaBuf {
        dmabuf_pixels(state, buffer)
    } else {
        shm_pixels(state, data, swap_rb)
    };
    let Some((pixels, cpu_copies)) = taken else {
        return;
    };
    let frame_id = state.next_id;
    state.next_id += 1;
    if state.diag.frames.fetch_add(1, Ordering::Relaxed) == 0 {
        tracing::info!(
            width = size.width,
            height = size.height,
            dmabuf = cpu_copies == 0,
            compositor_pts = compositor,
            "PipeWire: first frame"
        );
    }
    state.mailbox.put(CapturedFrame {
        frame_id,
        width: size.width,
        height: size.height,
        captured_at,
        cursor,
        cursor_shape: state.cursor_shape.clone(),
        pixels,
        cpu_copies,
    });
}
