use pipewire::spa;
use spa::param::video::VideoFormat;
use spa::pod::{ChoiceValue, Object, Pod, Property, Value};
use spa::utils::{Choice, ChoiceEnum, ChoiceFlags, Id};

use super::format::{ModifierOffer, video_format};
use super::{CURSOR_BITMAP_SIDE, backend};
use crate::{CURSOR_MAX_SIDE, CaptureError, CaptureOptions};

pub(super) type BufferParams = (Vec<u8>, Vec<u8>, Vec<u8>);

pub(super) fn serialize(value: Value) -> Result<Vec<u8>, CaptureError> {
    spa::pod::serialize::PodSerializer::serialize(std::io::Cursor::new(Vec::new()), &value)
        .map(|(cursor, _)| cursor.into_inner())
        .map_err(|err| backend(format!("PipeWire parameters: {err:?}")))
}

pub(super) fn format_params(
    modifiers: Option<&[u64]>,
    options: CaptureOptions,
) -> Result<Vec<Vec<u8>>, CaptureError> {
    let fps = options.max_fps;
    let mut params = Vec::with_capacity(3);
    if options.hdr {
        params.push(serialize(Value::Object(video_format(
            &[VideoFormat::RGBA_F16],
            ModifierOffer::None,
            fps,
        )))?);
    }
    if let Some(modifiers) = modifiers.filter(|m| !m.is_empty() && !options.hdr) {
        params.push(serialize(Value::Object(video_format(
            &[VideoFormat::BGRx, VideoFormat::BGRA],
            ModifierOffer::Choice(modifiers),
            fps,
        )))?);
    }
    params.push(serialize(Value::Object(shm_format(fps)))?);
    Ok(params)
}

pub(super) fn shm_format(fps: u32) -> Object {
    video_format(
        &[
            VideoFormat::BGRx,
            VideoFormat::BGRA,
            VideoFormat::RGBx,
            VideoFormat::RGBA,
        ],
        ModifierOffer::None,
        fps,
    )
}

pub(super) fn fixated_params(
    format: VideoFormat,
    modifier: u64,
    options: CaptureOptions,
) -> Result<Vec<Vec<u8>>, CaptureError> {
    let fps = options.max_fps;
    Ok(vec![
        serialize(Value::Object(video_format(
            &[format],
            ModifierOffer::Fixed(modifier),
            fps,
        )))?,
        serialize(Value::Object(shm_format(fps)))?,
    ])
}

pub(super) fn cursor_meta_size(side: usize) -> i32 {
    let bytes = std::mem::size_of::<spa::sys::spa_meta_cursor>()
        + std::mem::size_of::<spa::sys::spa_meta_bitmap>()
        + side * side * 4;
    i32::try_from(bytes).unwrap_or(i32::MAX)
}

fn meta(kind: u32, size: Value) -> Object {
    Object {
        type_: spa::sys::SPA_TYPE_OBJECT_ParamMeta,
        id: spa::sys::SPA_PARAM_Meta,
        properties: vec![
            Property::new(spa::sys::SPA_PARAM_META_type, Value::Id(Id(kind))),
            Property::new(spa::sys::SPA_PARAM_META_size, size),
        ],
    }
}

pub(super) fn buffer_params(dmabuf: bool) -> Result<BufferParams, CaptureError> {
    let data_type = if dmabuf {
        1 << spa::sys::SPA_DATA_DmaBuf
    } else {
        (1 << spa::sys::SPA_DATA_MemPtr) | (1 << spa::sys::SPA_DATA_MemFd)
    };
    let int_range = |default, min, max| {
        Value::Choice(ChoiceValue::Int(Choice(
            ChoiceFlags::empty(),
            ChoiceEnum::Range { default, min, max },
        )))
    };
    let buffers = Object {
        type_: spa::sys::SPA_TYPE_OBJECT_ParamBuffers,
        id: spa::sys::SPA_PARAM_Buffers,
        properties: vec![
            Property::new(spa::sys::SPA_PARAM_BUFFERS_buffers, int_range(6, 4, 16)),
            Property::new(spa::sys::SPA_PARAM_BUFFERS_dataType, Value::Int(data_type)),
        ],
    };
    let cursor = meta(
        spa::sys::SPA_META_Cursor,
        int_range(
            cursor_meta_size(CURSOR_BITMAP_SIDE),
            cursor_meta_size(1),
            cursor_meta_size(CURSOR_MAX_SIDE as usize),
        ),
    );
    let header_size = std::mem::size_of::<spa::sys::spa_meta_header>();
    let header = meta(
        spa::sys::SPA_META_Header,
        Value::Int(i32::try_from(header_size).unwrap_or(i32::MAX)),
    );
    Ok((
        serialize(Value::Object(buffers))?,
        serialize(Value::Object(cursor))?,
        serialize(Value::Object(header))?,
    ))
}

pub(super) fn has_modifier(param: &Pod) -> bool {
    param.as_object().is_ok_and(|object| {
        object
            .find_prop(Id(spa::sys::SPA_FORMAT_VIDEO_modifier))
            .is_some()
    })
}
