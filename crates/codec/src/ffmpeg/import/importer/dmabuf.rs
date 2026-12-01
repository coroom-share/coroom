#[cfg(target_os = "linux")]
use std::sync::Arc;

#[cfg(target_os = "linux")]
use rsmpeg::avutil::AVFrame;
use rsmpeg::avutil::AVHWDeviceContext;
#[cfg(target_os = "linux")]
use rsmpeg::ffi;

use super::GpuImporter;
use crate::Backend;
#[cfg(target_os = "linux")]
use crate::ffmpeg::filter::HwFilter;
use crate::ffmpeg::import::ImportMode;
#[cfg(target_os = "linux")]
use crate::ffmpeg::import::cache::{DmaBufKey, MAPPED_CACHE, MAPPED_IDLE_FRAMES, MappedCache};
#[cfg(target_os = "linux")]
use crate::ffmpeg::import::{SourceKind, chain, drm};
use crate::gpu::GpuImage;

#[cfg(target_os = "linux")]
fn check(what: &str, ret: i32) -> Result<(), String> {
    if ret < 0 {
        Err(format!("{what}: {}", crate::ffmpeg::describe_code(ret)))
    } else {
        Ok(())
    }
}

impl GpuImporter {
    #[cfg(target_os = "linux")]
    pub(super) fn new_dmabuf(
        backend: Backend,
        device: Option<&AVHWDeviceContext>,
        image: &GpuImage,
        size: (u32, u32),
        output: (u32, u32),
        mode: ImportMode,
    ) -> Result<Self, String> {
        let GpuImage::DmaBuf(dmabuf) = image else {
            return Err("expected a DMA-BUF".to_owned());
        };
        let sw_format = chain::pix_fmt_for_fourcc(dmabuf.fourcc).ok_or_else(|| {
            format!(
                "unsupported DMA-BUF format: {}",
                crate::gpu::fourcc_name(dmabuf.fourcc)
            )
        })?;
        let scale = (output != size).then_some(output);
        let chain = chain::filter_chain(backend, SourceKind::DmaBuf, mode, scale)
            .ok_or_else(|| format!("{backend} does not import DMA-BUF in FFmpeg 8.1"))?;
        let device = device.ok_or_else(|| format!("the {backend} encoder has no device"))?;
        let mut devices = Vec::new();
        let (landing_device, landing_format) = match backend {
            Backend::VulkanVideo => (device.clone(), ffi::AV_PIX_FMT_VULKAN),
            Backend::Vaapi => (device.clone(), ffi::AV_PIX_FMT_VAAPI),
            Backend::Qsv => {
                let vaapi = device
                    .create_derived(ffi::AV_HWDEVICE_TYPE_VAAPI)
                    .map_err(|err| format!("VA-API from QSV: {}", crate::ffmpeg::describe(&err)))?;
                devices.push(vaapi.clone());
                (vaapi, ffi::AV_PIX_FMT_VAAPI)
            }
            other => return Err(format!("{other} does not import DMA-BUF in FFmpeg 8.1")),
        };
        let mut landing = landing_device.hwframe_ctx_alloc();
        {
            let data = landing.data();
            data.format = landing_format;
            data.sw_format = sw_format;
            data.width = i32::try_from(size.0).unwrap_or(i32::MAX);
            data.height = i32::try_from(size.1).unwrap_or(i32::MAX);
            data.initial_pool_size = 0;
        }
        if landing_format == ffi::AV_PIX_FMT_VULKAN {
            unsafe {
                let vkfc = landing
                    .data()
                    .hwctx
                    .cast::<crate::ffmpeg::hw::AVVulkanFramesContext>();
                (*vkfc).usage =
                    ash::vk::ImageUsageFlags::SAMPLED | ash::vk::ImageUsageFlags::TRANSFER_SRC;
            }
        }
        landing
            .init()
            .map_err(|err| format!("target frames: {}", crate::ffmpeg::describe(&err)))?;
        let filter = HwFilter::new(&landing, landing_format, size, &chain)?;
        devices.push(landing_device);
        Ok(Self {
            source: SourceKind::DmaBuf,
            size,
            output,
            mode,
            landing,
            landing_format,
            filter: Some(filter),
            copies: 0,
            mapped: MappedCache::new(MAPPED_CACHE, MAPPED_IDLE_FRAMES),
            _devices: devices,
        })
    }

    #[cfg(not(target_os = "linux"))]
    pub(super) fn new_dmabuf(
        backend: Backend,
        _device: Option<&AVHWDeviceContext>,
        _image: &GpuImage,
        _size: (u32, u32),
        _output: (u32, u32),
        _mode: ImportMode,
    ) -> Result<Self, String> {
        Err(format!("{backend}: DMA-BUFs are imported only on Linux"))
    }

    #[cfg(target_os = "linux")]
    pub(super) fn map_dmabuf(
        &mut self,
        image: &Arc<crate::gpu::DmaBufImage>,
    ) -> Result<AVFrame, String> {
        let key = DmaBufKey::of(image);
        self.mapped.tick();
        if let Some(key) = &key
            && let Some(frame) = self.mapped.get(key)
        {
            return Ok(frame.clone());
        }
        let mapped = self.map_dmabuf_fresh(image)?;
        if let Some(key) = key {
            self.mapped.insert(key, mapped.clone());
        }
        Ok(mapped)
    }

    #[cfg(target_os = "linux")]
    fn map_dmabuf_fresh(
        &mut self,
        image: &Arc<crate::gpu::DmaBufImage>,
    ) -> Result<AVFrame, String> {
        let source = drm::drm_frame(image)?;
        let mut mapped = AVFrame::new();
        mapped.set_format(self.landing_format);
        let ret = unsafe {
            let raw = mapped.as_mut_ptr();
            (*raw).hw_frames_ctx = ffi::av_buffer_ref(self.landing.as_ptr());
            if (*raw).hw_frames_ctx.is_null() {
                return Err("out of memory for the mapping".to_owned());
            }
            ffi::av_hwframe_map(raw, source.as_ptr(), crate::ffmpeg::MAP_READ)
        };
        check("DMA-BUF mapping", ret)?;
        Ok(mapped)
    }
}
