mod device;
mod frame;
mod query;
mod semaphore;

use rsmpeg::avutil::AVHWDeviceContext;
use rsmpeg::ffi;

use super::hw::AVVulkanDeviceContext;

pub(crate) use device::device_from_shared;
pub(crate) use frame::VkFrameAccess;
#[cfg_attr(not(target_os = "linux"), allow(unused_imports))]
pub(crate) use query::drm_modifiers;
pub(crate) use query::{adapter_identity, handles};
pub(crate) use semaphore::{SemaphoreWaiter, buffer_key};

fn vulkan_hwctx(device: &AVHWDeviceContext) -> Option<*mut AVVulkanDeviceContext> {
    unsafe {
        let ctx = (*device.as_ptr()).data.cast::<ffi::AVHWDeviceContext>();
        ((*ctx).type_ == ffi::AV_HWDEVICE_TYPE_VULKAN)
            .then(|| (*ctx).hwctx.cast::<AVVulkanDeviceContext>())
    }
}
