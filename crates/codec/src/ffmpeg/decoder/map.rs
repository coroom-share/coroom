use std::ptr::NonNull;
use std::sync::Arc;

use rsmpeg::avutil::{AVFrame, AVHWFramesContext};
use rsmpeg::ffi;

use super::FfmpegDecoder;
use crate::ffmpeg::vulkan::{buffer_key, device_from_shared};
use crate::ffmpeg::{MAP_READ_DIRECT, log_warning};
use crate::gpu::SharedVulkanDevice;

impl FfmpegDecoder {
    pub(super) fn map_to_vulkan(
        &mut self,
        frame: &AVFrame,
        shared: &Arc<SharedVulkanDevice>,
    ) -> Option<AVFrame> {
        if self.map_failed
            || !matches!(
                frame.format,
                ffi::AV_PIX_FMT_VAAPI | ffi::AV_PIX_FMT_D3D11 | ffi::AV_PIX_FMT_DRM_PRIME
            )
            || frame.hw_frames_ctx.is_null()
        {
            return None;
        }
        let mapped = self.try_map(frame, shared);
        if mapped.is_none() {
            self.map_failed = true;
            log_warning(&format!(
                "the {} output could not be mapped to the presenter's Vulkan device: it is \
                 downloaded to the CPU",
                self.backend
            ));
        }
        mapped
    }

    fn try_map(&mut self, frame: &AVFrame, shared: &Arc<SharedVulkanDevice>) -> Option<AVFrame> {
        if self.map_device.is_none() {
            self.map_device = Some(device_from_shared(shared).ok()?);
        }
        let key = buffer_key(frame.hw_frames_ctx);
        if self
            .map_frames
            .as_ref()
            .is_none_or(|(known, _)| *known != key)
        {
            let device = self.map_device.as_ref()?;
            let mut derived: *mut ffi::AVBufferRef = std::ptr::null_mut();
            let ret = unsafe {
                ffi::av_hwframe_ctx_create_derived(
                    &mut derived,
                    ffi::AV_PIX_FMT_VULKAN,
                    device.as_ptr() as *mut ffi::AVBufferRef,
                    frame.hw_frames_ctx,
                    MAP_READ_DIRECT,
                )
            };
            if ret < 0 {
                return None;
            }
            let derived = unsafe { AVHWFramesContext::from_raw(NonNull::new(derived)?) };
            self.map_frames = Some((key, derived));
        }
        let (_, derived) = self.map_frames.as_ref()?;
        let mut mapped = AVFrame::new();
        mapped.set_format(ffi::AV_PIX_FMT_VULKAN);
        let ret = unsafe {
            let raw = mapped.as_mut_ptr();
            (*raw).hw_frames_ctx = ffi::av_buffer_ref(derived.as_ptr());
            if (*raw).hw_frames_ctx.is_null() {
                return None;
            }
            ffi::av_hwframe_map(raw, frame.as_ptr(), MAP_READ_DIRECT)
        };
        (ret >= 0).then_some(mapped)
    }
}
