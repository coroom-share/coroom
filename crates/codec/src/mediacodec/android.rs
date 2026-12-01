#![allow(unsafe_code)]

mod events;
mod ops;

use std::sync::{Arc, Mutex, PoisonError};

use ndk::hardware_buffer::HardwareBufferUsage;
use ndk::media::image_reader::{AcquireResult, ImageFormat, ImageReader};
use ndk::media::media_codec::{MediaCodec, MediaCodecDirection};
use ndk::media::media_format::MediaFormat;
use ndk::native_window::NativeWindow;

use super::decoder::{Factory, MediaCodecDecoder};
use super::info::{AndroidDecoderInfo, FormatParams, ParamValue};
use super::surface::{OutputSurface, SurfaceSlot};
use crate::{Codec, CodecError, Decoder, StreamHint};
use events::{Shared, callbacks};

const PLACEHOLDER_IMAGES: i32 = 2;

pub(super) fn open(
    codec: Codec,
    info: AndroidDecoderInfo,
    hint: Option<StreamHint>,
    slot: &SurfaceSlot,
) -> Result<Box<dyn Decoder>, CodecError> {
    let name = info.name.clone();
    let factory: Factory<NdkCodec> =
        Box::new(move |params, surface| NdkCodec::create(&name, params, surface));
    Ok(Box::new(MediaCodecDecoder::open(
        codec, info, hint, slot, factory,
    )?))
}

fn media_format(params: &FormatParams) -> MediaFormat {
    let mut format = MediaFormat::new();
    for (key, value) in params.iter() {
        match value {
            ParamValue::I32(value) => format.set_i32(key, *value),
            ParamValue::F32(value) => format.set_f32(key, *value),
            ParamValue::Str(value) => format.set_str(key, value),
        }
    }
    format
}

pub(super) struct NdkCodec {
    codec: MediaCodec,
    shared: Arc<Shared>,
    placeholder: Mutex<Option<ImageReader>>,
    size: (i32, i32),
}

unsafe impl Send for NdkCodec {}
unsafe impl Sync for NdkCodec {}

impl NdkCodec {
    fn create(
        name: &str,
        params: &FormatParams,
        surface: Option<&OutputSurface>,
    ) -> Result<Self, String> {
        let codec = MediaCodec::from_codec_name(name)
            .ok_or_else(|| format!("MediaCodec cannot create the component {name}"))?;
        let mut this = Self {
            codec,
            shared: Arc::default(),
            placeholder: Mutex::new(None),
            size: (0, 0),
        };
        this.configure(params, surface)?;
        this.codec.start().map_err(|err| format!("start: {err}"))?;
        Ok(this)
    }

    fn configure(
        &mut self,
        params: &FormatParams,
        surface: Option<&OutputSurface>,
    ) -> Result<(), String> {
        self.shared.reset();
        self.codec
            .set_async_notify_callback(Some(callbacks(&self.shared)))
            .map_err(|err| format!("setAsyncNotifyCallback: {err}"))?;
        let (width, height) = params.size().unwrap_or((0, 0));
        self.size = (
            i32::try_from(width).unwrap_or(i32::MAX),
            i32::try_from(height).unwrap_or(i32::MAX),
        );
        let format = media_format(params);
        let window = self.window_for(surface)?;
        self.codec
            .configure(&format, Some(&window), MediaCodecDirection::Decoder)
            .map_err(|err| format!("configure ({format}): {err}"))
    }

    fn window_for(&self, surface: Option<&OutputSurface>) -> Result<NativeWindow, String> {
        match surface {
            Some(surface) => Ok(surface.window().clone()),
            None => self.placeholder_window(),
        }
    }

    fn placeholder_window(&self) -> Result<NativeWindow, String> {
        let mut placeholder = self
            .placeholder
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if placeholder.is_none() {
            let (width, height) = (self.size.0.max(2), self.size.1.max(2));
            let mut reader = ImageReader::new_with_usage(
                width,
                height,
                ImageFormat::PRIVATE,
                HardwareBufferUsage::GPU_SAMPLED_IMAGE,
                PLACEHOLDER_IMAGES,
            )
            .map_err(|err| format!("placeholder AImageReader: {err}"))?;
            reader
                .set_image_listener(Box::new(|reader| {
                    while let Ok(AcquireResult::Image(image)) = reader.acquire_next_image() {
                        drop(image);
                    }
                }))
                .map_err(|err| format!("placeholder AImageReader: {err}"))?;
            *placeholder = Some(reader);
        }
        placeholder
            .as_ref()
            .map(ImageReader::window)
            .transpose()
            .map_err(|err| format!("placeholder window: {err}"))?
            .ok_or_else(|| "no placeholder window".to_owned())
    }
}
