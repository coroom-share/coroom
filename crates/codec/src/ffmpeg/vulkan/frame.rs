use std::sync::{Arc, Mutex, PoisonError};

use ash::vk::{self, Handle};
use rsmpeg::avutil::AVFrame;
use rsmpeg::ffi;

use crate::ffmpeg::hw::{AVVkFrame, AVVulkanFramesContext};
use crate::gpu::{VulkanFrameAccess, VulkanFrameState, VulkanFrameUpdate};

pub(crate) struct VkFrameAccess {
    frame: AVFrame,
    locked: Mutex<bool>,
}

unsafe impl Send for VkFrameAccess {}
unsafe impl Sync for VkFrameAccess {}

impl std::fmt::Debug for VkFrameAccess {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VkFrameAccess").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct VkImageInfo {
    pub format: i32,
    pub extent: (u32, u32),
}

impl VkFrameAccess {
    pub(crate) fn new(frame: AVFrame) -> Option<(Arc<Self>, VkImageInfo)> {
        if frame.format != ffi::AV_PIX_FMT_VULKAN || frame.hw_frames_ctx.is_null() {
            return None;
        }
        let info = unsafe {
            let fc = (*frame.hw_frames_ctx).data.cast::<ffi::AVHWFramesContext>();
            let vkf = frame.data[0].cast::<AVVkFrame>();
            if vkf.is_null() || (*fc).sw_format != ffi::AV_PIX_FMT_NV12 {
                return None;
            }
            if (*vkf).img[0].as_raw() == 0 || (*vkf).img[1].as_raw() != 0 {
                return None;
            }
            let vkfc = (*fc).hwctx.cast::<AVVulkanFramesContext>();
            let format = match (*vkfc).format[0] {
                vk::Format::UNDEFINED => vk::Format::G8_B8R8_2PLANE_420_UNORM,
                format => format,
            };
            if format != vk::Format::G8_B8R8_2PLANE_420_UNORM {
                return None;
            }
            VkImageInfo {
                format: format.as_raw(),
                extent: (
                    u32::try_from((*fc).width).ok()?,
                    u32::try_from((*fc).height).ok()?,
                ),
            }
        };
        Some((
            Arc::new(Self {
                frame,
                locked: Mutex::new(false),
            }),
            info,
        ))
    }

    fn parts(
        &self,
    ) -> (
        *mut ffi::AVHWFramesContext,
        *mut AVVkFrame,
        *mut AVVulkanFramesContext,
    ) {
        unsafe {
            let fc = (*self.frame.hw_frames_ctx)
                .data
                .cast::<ffi::AVHWFramesContext>();
            (
                fc,
                self.frame.data[0].cast::<AVVkFrame>(),
                (*fc).hwctx.cast::<AVVulkanFramesContext>(),
            )
        }
    }
}

impl VulkanFrameAccess for VkFrameAccess {
    fn lock(&self) -> VulkanFrameState {
        let mut locked = self.locked.lock().unwrap_or_else(PoisonError::into_inner);
        let (fc, vkf, vkfc) = self.parts();
        unsafe {
            if !*locked {
                if let Some(lock_frame) = (*vkfc).lock_frame {
                    lock_frame(fc, vkf);
                }
                *locked = true;
            }
            VulkanFrameState {
                image: (*vkf).img[0].as_raw(),
                layout: (*vkf).layout[0].as_raw(),
                access: (*vkf).access[0].as_raw(),
                semaphore: (*vkf).sem[0].as_raw(),
                semaphore_value: (*vkf).sem_value[0],
                queue_family: (*vkf).queue_family[0],
            }
        }
    }

    fn unlock(&self, update: Option<VulkanFrameUpdate>) {
        let mut locked = self.locked.lock().unwrap_or_else(PoisonError::into_inner);
        if !*locked {
            return;
        }
        let (fc, vkf, vkfc) = self.parts();
        unsafe {
            if let Some(update) = update {
                (*vkf).layout[0] = vk::ImageLayout::from_raw(update.layout);
                (*vkf).access[0] = vk::AccessFlags::from_raw(update.access);
                (*vkf).sem_value[0] = update.semaphore_value;
                (*vkf).queue_family[0] = update.queue_family;
            }
            if let Some(unlock_frame) = (*vkfc).unlock_frame {
                unlock_frame(fc, vkf);
            }
        }
        *locked = false;
    }
}

impl Drop for VkFrameAccess {
    fn drop(&mut self) {
        self.unlock(None);
    }
}
