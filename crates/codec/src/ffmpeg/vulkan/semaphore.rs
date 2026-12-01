use ash::vk::{self, Handle};
use rsmpeg::avutil::AVHWDeviceContext;
use rsmpeg::ffi;

use super::vulkan_hwctx;

pub(crate) struct SemaphoreWaiter {
    device: vk::Device,
    wait: vk::PFN_vkWaitSemaphores,
}

impl SemaphoreWaiter {
    pub(crate) fn new(device: &AVHWDeviceContext) -> Option<Self> {
        let hw = vulkan_hwctx(device)?;
        unsafe {
            let get_instance_proc_addr = (*hw).get_proc_addr?;
            let get_device_proc_addr =
                get_instance_proc_addr((*hw).inst, c"vkGetDeviceProcAddr".as_ptr())?;
            let get_device_proc_addr: vk::PFN_vkGetDeviceProcAddr =
                std::mem::transmute(get_device_proc_addr);
            let wait = get_device_proc_addr((*hw).act_dev, c"vkWaitSemaphores".as_ptr())?;
            Some(Self {
                device: (*hw).act_dev,
                wait: std::mem::transmute::<unsafe extern "system" fn(), vk::PFN_vkWaitSemaphores>(
                    wait,
                ),
            })
        }
    }

    pub(crate) fn wait(&self, semaphore: u64, value: u64, timeout_ns: u64) -> bool {
        if semaphore == 0 {
            return true;
        }
        let semaphores = [vk::Semaphore::from_raw(semaphore)];
        let values = [value];
        let info = vk::SemaphoreWaitInfo::default()
            .semaphores(&semaphores)
            .values(&values);
        unsafe { (self.wait)(self.device, &info, timeout_ns) == vk::Result::SUCCESS }
    }
}

pub(crate) fn buffer_key(buffer: *const ffi::AVBufferRef) -> usize {
    if buffer.is_null() {
        0
    } else {
        unsafe { (*buffer).data as usize }
    }
}
