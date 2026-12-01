use super::{AndroidDecoderInfo, mime};
use crate::{Codec, StreamHint};

#[derive(Debug, Clone, PartialEq)]
pub enum ParamValue {
    I32(i32),
    F32(f32),
    Str(String),
}

pub const KEY_MIME: &str = "mime";
pub const KEY_WIDTH: &str = "width";
pub const KEY_HEIGHT: &str = "height";
pub const KEY_MAX_WIDTH: &str = "max-width";
pub const KEY_MAX_HEIGHT: &str = "max-height";
pub const KEY_PRIORITY: &str = "priority";
pub const KEY_LOW_LATENCY: &str = "low-latency";
pub const KEY_OPERATING_RATE: &str = "operating-rate";
pub const KEY_MAX_INPUT_SIZE: &str = "max-input-size";
pub const KEY_CROP_LEFT: &str = "crop-left";
pub const KEY_CROP_TOP: &str = "crop-top";
pub const KEY_CROP_RIGHT: &str = "crop-right";
pub const KEY_CROP_BOTTOM: &str = "crop-bottom";

#[derive(Debug, Clone, PartialEq, Default)]
pub struct FormatParams {
    entries: Vec<(&'static str, ParamValue)>,
}

impl FormatParams {
    pub fn set(&mut self, key: &'static str, value: ParamValue) {
        match self.entries.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = value,
            None => self.entries.push((key, value)),
        }
    }

    pub fn get(&self, key: &str) -> Option<&ParamValue> {
        self.entries
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, value)| value)
    }

    pub fn i32(&self, key: &str) -> Option<i32> {
        match self.get(key)? {
            ParamValue::I32(value) => Some(*value),
            _ => None,
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&'static str, &ParamValue)> {
        self.entries.iter().map(|(key, value)| (*key, value))
    }

    pub fn size(&self) -> Option<(u32, u32)> {
        let width = u32::try_from(self.i32(KEY_WIDTH)?).ok()?;
        let height = u32::try_from(self.i32(KEY_HEIGHT)?).ok()?;
        Some((width, height))
    }
}

fn to_i32(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

pub fn format_params(
    info: &AndroidDecoderInfo,
    codec: Codec,
    hint: Option<StreamHint>,
    max_input: Option<usize>,
) -> FormatParams {
    let mut params = FormatParams::default();
    params.set(KEY_MIME, ParamValue::Str(mime(codec).to_owned()));
    let (width, height) = hint
        .filter(|hint| hint.width >= 2 && hint.height >= 2)
        .map_or((info.max_width, info.max_height), |hint| {
            (
                hint.width.min(info.max_width),
                hint.height.min(info.max_height),
            )
        });
    params.set(KEY_WIDTH, ParamValue::I32(to_i32(width)));
    params.set(KEY_HEIGHT, ParamValue::I32(to_i32(height)));
    if info.adaptive_playback {
        params.set(KEY_MAX_WIDTH, ParamValue::I32(to_i32(info.max_width)));
        params.set(KEY_MAX_HEIGHT, ParamValue::I32(to_i32(info.max_height)));
    }
    params.set(KEY_PRIORITY, ParamValue::I32(0));
    if info.low_latency {
        params.set(KEY_LOW_LATENCY, ParamValue::I32(1));
    }
    if let Some(hint) = hint.filter(|hint| hint.fps > 0) {
        let fps = hint.fps.min(info.max_fps.max(1));
        params.set(KEY_OPERATING_RATE, ParamValue::F32(fps as f32));
    }
    if let Some(bytes) = max_input {
        params.set(
            KEY_MAX_INPUT_SIZE,
            ParamValue::I32(i32::try_from(bytes).unwrap_or(i32::MAX)),
        );
    }
    params
}

pub fn grown_input_size(needed: usize) -> usize {
    needed.checked_next_power_of_two().unwrap_or(needed)
}
