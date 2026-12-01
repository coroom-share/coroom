mod dmabuf;
mod texture;

use rsmpeg::avutil::{AVFrame, AVHWDeviceContext, AVHWFramesContext};
use rsmpeg::ffi;

#[cfg(target_os = "linux")]
use super::cache::{DmaBufKey, MappedCache};
use super::{ImportMode, Prepared, SourceKind};
use crate::ffmpeg::filter::HwFilter;
use crate::gpu::GpuImage;
use crate::{Backend, PixelFormat, RawFrame};

pub(crate) struct GpuImporter {
    source: SourceKind,
    size: (u32, u32),
    output: (u32, u32),
    mode: ImportMode,
    landing: AVHWFramesContext,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    landing_format: ffi::AVPixelFormat,
    filter: Option<HwFilter>,
    copies: u32,
    #[cfg(target_os = "linux")]
    mapped: MappedCache<DmaBufKey, AVFrame>,
    #[cfg(windows)]
    d3d11: super::d3d11::Device,
    _devices: Vec<AVHWDeviceContext>,
}

impl std::fmt::Debug for GpuImporter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GpuImporter")
            .field("source", &self.source)
            .field("size", &self.size)
            .field("output", &self.output)
            .field("mode", &self.mode)
            .field("filter", &self.filter)
            .finish_non_exhaustive()
    }
}

impl GpuImporter {
    pub(crate) fn new(
        backend: Backend,
        device: Option<&AVHWDeviceContext>,
        image: &GpuImage,
        size: (u32, u32),
        output: (u32, u32),
        mode: ImportMode,
    ) -> Result<Self, String> {
        let source = SourceKind::of(image)
            .ok_or_else(|| format!("{} images are not imported", image.kind()))?;
        match source {
            SourceKind::DmaBuf => Self::new_dmabuf(backend, device, image, size, output, mode),
            SourceKind::D3D11 => Self::new_d3d11(backend, image, size, output, mode),
        }
    }

    pub(crate) fn mode(&self) -> ImportMode {
        self.mode
    }

    pub(crate) fn matches(&self, image: &GpuImage, size: (u32, u32), output: (u32, u32)) -> bool {
        SourceKind::of(image) == Some(self.source) && self.size == size && self.output == output
    }

    pub(crate) fn encoder_frames(&self) -> Option<AVHWFramesContext> {
        if self.mode != ImportMode::Zero {
            return None;
        }
        match &self.filter {
            Some(filter) => filter.output_frames(),
            None => Some(self.landing.clone()),
        }
    }

    pub(crate) fn copies(&self) -> u32 {
        self.copies
    }

    pub(crate) fn prepare(
        &mut self,
        image: &GpuImage,
        frame_id: u64,
        pts: i64,
    ) -> Result<Vec<Prepared>, String> {
        let mut landed = self.land(image)?;
        landed.set_pts(pts);
        unsafe {
            let raw = landed.as_mut_ptr();
            (*raw).colorspace = ffi::AVCOL_SPC_BT709;
            (*raw).color_range = ffi::AVCOL_RANGE_JPEG;
        }
        let outputs = match self.filter.as_mut() {
            Some(filter) => filter.run(&mut landed)?,
            None => vec![landed],
        };
        self.copies = 0;
        let mut prepared = Vec::with_capacity(outputs.len());
        for mut out in outputs {
            out.set_pts(pts);
            if self.mode == ImportMode::Zero {
                prepared.push(Prepared::Hw(out));
            } else {
                self.copies = 2;
                prepared.push(Prepared::Cpu(to_raw_frame(&out, frame_id)?));
            }
        }
        Ok(prepared)
    }

    fn land(&mut self, image: &GpuImage) -> Result<AVFrame, String> {
        match image {
            #[cfg(target_os = "linux")]
            GpuImage::DmaBuf(dmabuf) => self.map_dmabuf(dmabuf),
            #[cfg(windows)]
            GpuImage::D3D11(texture) => self.d3d11.copy_into_pool(&mut self.landing, texture),
            other => Err(format!("{} images are not imported", other.kind())),
        }
    }
}

fn to_raw_frame(frame: &AVFrame, frame_id: u64) -> Result<RawFrame, String> {
    let format = match frame.format {
        ffi::AV_PIX_FMT_NV12 => PixelFormat::Nv12,
        ffi::AV_PIX_FMT_BGRA | ffi::AV_PIX_FMT_BGR0 => PixelFormat::Bgra,
        other => {
            return Err(format!(
                "the conversion delivered an unexpected format ({other})"
            ));
        }
    };
    let (Ok(width), Ok(height)) = (u32::try_from(frame.width), u32::try_from(frame.height)) else {
        return Err("image size out of range".to_owned());
    };
    let len = frame
        .image_get_buffer_size(1)
        .map_err(|err| crate::ffmpeg::describe(&err))?;
    let mut data = vec![0u8; len];
    frame
        .image_copy_to_buffer(&mut data, 1)
        .map_err(|err| crate::ffmpeg::describe(&err))?;
    let stride = if format == PixelFormat::Bgra {
        width * 4
    } else {
        width
    };
    Ok(RawFrame::cpu(
        frame_id,
        (width, height),
        format,
        stride,
        data,
    ))
}
