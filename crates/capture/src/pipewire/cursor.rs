use std::sync::Arc;

use pipewire::spa::buffer::meta::{MetaBitmap, MetaCursor};
use pipewire::spa::param::video::VideoFormat;

use super::state::StreamState;
use crate::{CURSOR_MAX_SIDE, CursorShape, CursorState, CursorUpdate};

pub(super) type Channels = ([usize; 3], Option<usize>);

pub(super) fn bitmap_channels(format: VideoFormat) -> Option<Channels> {
    Some(if format == VideoFormat::RGBA {
        ([0, 1, 2], Some(3))
    } else if format == VideoFormat::BGRA {
        ([2, 1, 0], Some(3))
    } else if format == VideoFormat::ARGB {
        ([1, 2, 3], Some(0))
    } else if format == VideoFormat::ABGR {
        ([3, 2, 1], Some(0))
    } else if format == VideoFormat::RGBx {
        ([0, 1, 2], None)
    } else if format == VideoFormat::BGRx {
        ([2, 1, 0], None)
    } else {
        return None;
    })
}

fn cursor_shape_from(hotspot: (i32, i32), bitmap: &MetaBitmap) -> Option<CursorShape> {
    let channels = bitmap_channels(bitmap.format())?;
    let size = bitmap.size();
    let stride = bitmap.stride().unsigned_abs() as usize;
    shape_from_pixels(
        (size.width, size.height),
        stride,
        bitmap.bitmap_data()?,
        channels,
        hotspot,
    )
}

pub(super) fn shape_from_pixels(
    size: (u32, u32),
    stride: usize,
    data: &[u8],
    (rgb, alpha): Channels,
    hotspot: (i32, i32),
) -> Option<CursorShape> {
    let width = size.0.min(CURSOR_MAX_SIDE);
    let height = size.1.min(CURSOR_MAX_SIDE);
    if width == 0 || height == 0 || stride < size.0 as usize * 4 {
        return None;
    }
    let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
    for row in data.chunks(stride).take(height as usize) {
        for px in row.get(..width as usize * 4)?.as_chunks::<4>().0 {
            rgba.extend_from_slice(&[
                px[rgb[0]],
                px[rgb[1]],
                px[rgb[2]],
                alpha.map_or(255, |a| px[a]),
            ]);
        }
    }
    let clamp = |value: i32, side: u32| u32::try_from(value).unwrap_or(0).min(side - 1);
    let (hotspot_x, hotspot_y) = (clamp(hotspot.0, width), clamp(hotspot.1, height));
    let shape = CursorShape {
        shape_id: shape_id_of(width, height, (hotspot_x, hotspot_y), &rgba),
        width,
        height,
        hotspot_x,
        hotspot_y,
        rgba,
    };
    shape.is_valid().then_some(shape)
}

fn shape_id_of(width: u32, height: u32, hotspot: (u32, u32), rgba: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (width, height, hotspot).hash(&mut hasher);
    rgba.hash(&mut hasher);
    hasher.finish() | 1
}

pub(super) fn cursor_state(
    position: Option<(i32, i32)>,
    hidden: bool,
    shape_id: Option<u64>,
    at: &mut Option<(i32, i32)>,
) -> Option<CursorState> {
    if let Some(position) = position {
        *at = Some(position);
    }
    let (x, y) = (*at)?;
    Some(CursorState {
        x,
        y,
        visible: position.is_some() && !hidden,
        shape_id: shape_id.unwrap_or(0),
    })
}

pub(super) fn track_cursor(
    state: &mut StreamState,
    meta: Option<&MetaCursor>,
) -> Option<CursorState> {
    if let Some(meta) = meta.filter(|cursor| cursor.is_valid())
        && let Some(bitmap) = meta.bitmap()
    {
        let hotspot = (meta.hotspot().x, meta.hotspot().y);
        match cursor_shape_from(hotspot, bitmap) {
            Some(shape) if shape.is_visible() => {
                state.cursor_hidden = false;
                state.cursor_shape = Some(Arc::new(shape));
            }
            _ => state.cursor_hidden = true,
        }
    }
    let cursor = meta.and_then(|cursor| {
        cursor_state(
            cursor
                .is_valid()
                .then(|| (cursor.position().x, cursor.position().y)),
            state.cursor_hidden,
            state.cursor_shape.as_ref().map(|shape| shape.shape_id),
            &mut state.cursor_at,
        )
    })?;
    state.mailbox.put_cursor(CursorUpdate {
        cursor,
        shape: state.cursor_shape.clone(),
    });
    Some(cursor)
}
