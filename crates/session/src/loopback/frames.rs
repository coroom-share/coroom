use std::sync::Arc;

use coroom_capture::{CapturedFrame, CursorShape, CursorState, FramePixels, GpuFrames};
use coroom_codec::{
    Decoder, Encoder, GpuInput, PixelFormat, RawFrame, decoder_label, encoder_label,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedFrame {
    pub frame: RawFrame,
    pub cursor: Option<CursorState>,
    pub cursor_shape: Option<Arc<CursorShape>>,
}

pub fn video_label(encoder: Option<&dyn Encoder>, decoder: Option<&dyn Decoder>) -> String {
    let codec = encoder
        .map(|e| e.codec())
        .or_else(|| decoder.map(|d| d.codec()));
    let Some(codec) = codec else {
        return String::new();
    };
    let encoder = encoder.map_or_else(|| "?".to_owned(), |e| encoder_label(codec, e.backend()));
    let decoder = decoder.map_or_else(|| "?".to_owned(), |d| decoder_label(codec, d.backend()));
    format!("{codec} · {encoder} → {decoder}")
}

pub fn capture_gpu_frames(input: &GpuInput) -> GpuFrames {
    match input {
        GpuInput::None => GpuFrames::Off,
        GpuInput::DmaBuf { modifiers } => GpuFrames::DmaBuf {
            modifiers: modifiers.clone(),
        },
        GpuInput::D3D11 => GpuFrames::D3D11,
    }
}

pub fn capture_frames_for(capture: &GpuFrames, input: &GpuInput) -> Option<GpuFrames> {
    match (capture, input) {
        (GpuFrames::Off, _) => None,
        (_, GpuInput::None) => Some(GpuFrames::Off),
        _ => None,
    }
}

pub fn to_raw_frame(frame: CapturedFrame) -> RawFrame {
    let size = (frame.width & !1, frame.height & !1);
    match frame.pixels {
        FramePixels::Bgra { data, stride } => {
            RawFrame::cpu(frame.frame_id, size, PixelFormat::Bgra, stride, data)
        }
        FramePixels::Rgba16F { data, stride } => {
            RawFrame::cpu(frame.frame_id, size, PixelFormat::Rgba16F, stride, data)
        }
        #[cfg(unix)]
        FramePixels::DmaBuf(dmabuf) => dmabuf_frame(frame.frame_id, size, dmabuf),
        #[cfg(windows)]
        FramePixels::D3D11(texture) => {
            let image = coroom_codec::gpu::D3D11Image {
                texture: texture.texture.clone(),
                subresource: texture.subresource,
                device: texture.device.clone(),
                width: size.0,
                height: size.1,
                keepalive: texture.release.clone(),
            };
            RawFrame::gpu(
                frame.frame_id,
                size,
                coroom_codec::GpuImage::D3D11(Arc::new(image)),
            )
        }
    }
}

#[cfg(unix)]
fn dmabuf_frame(
    frame_id: u64,
    size: (u32, u32),
    dmabuf: Arc<coroom_capture::DmaBufFrame>,
) -> RawFrame {
    use coroom_codec::gpu::{DmaBufImage, DmaBufPlane};
    let (planes, modifier, fourcc, release) = match Arc::try_unwrap(dmabuf) {
        Ok(owned) => (
            owned
                .planes
                .into_iter()
                .map(|plane| DmaBufPlane {
                    fd: plane.fd,
                    offset: plane.offset,
                    stride: plane.stride,
                })
                .collect::<Vec<_>>(),
            owned.modifier,
            owned.fourcc,
            owned.release,
        ),
        Err(shared) => (
            shared
                .planes
                .iter()
                .filter_map(|plane| {
                    Some(DmaBufPlane {
                        fd: plane.fd.try_clone().ok()?,
                        offset: plane.offset,
                        stride: plane.stride,
                    })
                })
                .collect(),
            shared.modifier,
            shared.fourcc,
            shared.release.clone(),
        ),
    };
    let image = DmaBufImage {
        planes,
        modifier,
        fourcc,
        width: size.0,
        height: size.1,
        keepalive: release,
    };
    RawFrame::gpu(
        frame_id,
        size,
        coroom_codec::GpuImage::DmaBuf(Arc::new(image)),
    )
}
