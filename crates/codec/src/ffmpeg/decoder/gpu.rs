use std::sync::Arc;
use std::time::Instant;

use rsmpeg::avutil::{AVFrame, AVHWDeviceContext};
use rsmpeg::ffi;

use super::{FfmpegDecoder, FrameKeep, GPU_WAIT_NS, PendingGpu};
use crate::ffmpeg::vulkan::{SemaphoreWaiter, VkFrameAccess, buffer_key, handles};
use crate::gpu::{GpuImage, OpaqueImage, SharedVulkanDevice, VulkanFrameAccess, VulkanImage};
use crate::{CodecError, DecodeOutput, RawFrame};

impl FfmpegDecoder {
    pub(super) fn output_frame(
        &mut self,
        frame: AVFrame,
        frame_id: u64,
    ) -> Result<RawFrame, CodecError> {
        if self.on_gpu(&frame)
            && let DecodeOutput::Gpu { vulkan } = self.output.clone()
        {
            let size = (
                u32::try_from(frame.width).unwrap_or(0),
                u32::try_from(frame.height).unwrap_or(0),
            );
            match vulkan {
                Some(shared) => {
                    if let Some(image) = self.vulkan_image(frame.clone(), &shared, size)? {
                        self.count_gpu_frame();
                        return Ok(RawFrame::gpu(frame_id, size, image));
                    }
                }
                None => {
                    self.count_gpu_frame();
                    if frame.format == ffi::AV_PIX_FMT_VULKAN
                        && let Some(device) = self.device.clone()
                        && let Some((access, _)) = VkFrameAccess::new(frame.clone())
                    {
                        self.track_gpu(&device, &access)?;
                    }
                    let kind = rsmpeg::avutil::get_pix_fmt_name(frame.format).map_or_else(
                        || "gpu".to_owned(),
                        |name| name.to_string_lossy().into_owned(),
                    );
                    let image = GpuImage::Opaque(Arc::new(OpaqueImage {
                        kind,
                        keepalive: Arc::new(FrameKeep(frame)),
                    }));
                    return Ok(RawFrame::gpu(frame_id, size, image));
                }
            }
        }
        self.download(&frame, frame_id)
    }

    fn count_gpu_frame(&mut self) {
        self.hw_frames += 1;
        self.gpu_frames += 1;
        self.copies = 0;
    }

    fn vulkan_image(
        &mut self,
        frame: AVFrame,
        shared: &Arc<SharedVulkanDevice>,
        size: (u32, u32),
    ) -> Result<Option<GpuImage>, CodecError> {
        let frame = if frame.format == ffi::AV_PIX_FMT_VULKAN && self.device_is_shared {
            frame
        } else {
            let Some(mapped) = self.map_to_vulkan(&frame, shared) else {
                return Ok(None);
            };
            mapped
        };
        let device = if self.device_is_shared {
            self.device.clone()
        } else {
            self.map_device.clone()
        };
        let Some(device) = device else {
            return Ok(None);
        };
        let Some((access, info)) = VkFrameAccess::new(frame) else {
            return Ok(None);
        };
        self.track_gpu(&device, &access)?;
        let (instance, device) = handles(&device);
        Ok(Some(GpuImage::Vulkan(Arc::new(VulkanImage {
            width: size.0,
            height: size.1,
            image_width: info.extent.0,
            image_height: info.extent.1,
            format: info.format,
            instance,
            device,
            access,
        }))))
    }

    fn track_gpu(
        &mut self,
        device: &AVHWDeviceContext,
        access: &VkFrameAccess,
    ) -> Result<(), CodecError> {
        let key = buffer_key(device.as_ptr());
        if !self.waiters.iter().any(|(known, _)| *known == key)
            && let Some(waiter) = SemaphoreWaiter::new(device)
        {
            self.waiters.push((key, waiter));
        }
        let Some((_, waiter)) = self.waiters.iter().find(|(known, _)| *known == key) else {
            return Ok(());
        };
        if let Some(pending) = self.pending_gpu.take()
            && pending.device == key
            && !waiter.wait(pending.semaphore, pending.value, 0)
        {
            if pending.since.elapsed().as_nanos() > u128::from(GPU_WAIT_NS) {
                return Err(self.gpu_timeout());
            }
            self.pending_gpu = Some(pending);
            let state = VulkanFrameAccess::lock(access);
            VulkanFrameAccess::unlock(access, None);
            if state.semaphore == 0 {
                return Ok(());
            }
            if let Some(pending) = self.pending_gpu.as_mut()
                && state.semaphore == pending.semaphore
                && state.semaphore_value != pending.value
            {
                pending.value = state.semaphore_value;
                pending.since = Instant::now();
            }
            return Ok(());
        }
        let state = VulkanFrameAccess::lock(access);
        VulkanFrameAccess::unlock(access, None);
        if state.semaphore != 0 {
            self.pending_gpu = Some(PendingGpu {
                device: key,
                semaphore: state.semaphore,
                value: state.semaphore_value,
                since: Instant::now(),
            });
        }
        Ok(())
    }

    fn gpu_timeout(&self) -> CodecError {
        CodecError::Backend(format!(
            "the GPU did not finish decoding with {} within {} ms",
            self.backend,
            GPU_WAIT_NS / 1_000_000
        ))
    }
}
