use std::ffi::{c_char, c_int};
use std::sync::Arc;

use ash::vk::{self, Handle};
use rsmpeg::avutil::AVHWDeviceContext;
use rsmpeg::ffi;

use crate::ffmpeg::hw::{AVVulkanDeviceContext, AVVulkanDeviceQueueFamily};
use crate::gpu::SharedVulkanDevice;

struct SharedKeep {
    _shared: Arc<SharedVulkanDevice>,
    _instance_extensions: Vec<*const c_char>,
    _device_extensions: Vec<*const c_char>,
    _v11: Box<vk::PhysicalDeviceVulkan11Features<'static>>,
    _v12: Box<vk::PhysicalDeviceVulkan12Features<'static>>,
    _v13: Box<vk::PhysicalDeviceVulkan13Features<'static>>,
}

unsafe extern "C" fn free_shared(ctx: *mut ffi::AVHWDeviceContext) {
    unsafe {
        let keep = (*ctx).user_opaque.cast::<SharedKeep>();
        if !keep.is_null() {
            drop(Box::from_raw(keep));
            (*ctx).user_opaque = std::ptr::null_mut();
        }
    }
}

fn check_shared(shared: &SharedVulkanDevice) -> Result<(), String> {
    if shared.get_instance_proc_addr == 0 || shared.device == 0 {
        return Err("the shared Vulkan device is incomplete".to_owned());
    }
    if !shared.features.timeline_semaphore || !shared.features.synchronization2 {
        return Err(
            "the shared Vulkan device lacks timeline semaphores and synchronization2, which \
             FFmpeg needs"
                .to_owned(),
        );
    }
    if shared.queue_families.is_empty() || shared.queue_families.len() > 64 {
        return Err("the shared Vulkan device has no queues for FFmpeg".to_owned());
    }
    Ok(())
}

fn extension_pointers(names: &[std::ffi::CString]) -> Vec<*const c_char> {
    names.iter().map(|name| name.as_ptr()).collect()
}

pub(crate) fn device_from_shared(
    shared: &Arc<SharedVulkanDevice>,
) -> Result<AVHWDeviceContext, String> {
    check_shared(shared)?;
    crate::ffmpeg::init_logging();
    let mut v13 = Box::new(vk::PhysicalDeviceVulkan13Features::default().synchronization2(true));
    let mut v12 = Box::new(vk::PhysicalDeviceVulkan12Features::default().timeline_semaphore(true));
    let mut v11 = Box::new(
        vk::PhysicalDeviceVulkan11Features::default()
            .sampler_ycbcr_conversion(shared.features.sampler_ycbcr_conversion),
    );
    v12.p_next = (&mut *v13 as *mut vk::PhysicalDeviceVulkan13Features<'static>).cast();
    v11.p_next = (&mut *v12 as *mut vk::PhysicalDeviceVulkan12Features<'static>).cast();
    let instance_extensions = extension_pointers(&shared.instance_extensions);
    let device_extensions = extension_pointers(&shared.device_extensions);

    let mut device = AVHWDeviceContext::alloc(ffi::AV_HWDEVICE_TYPE_VULKAN);
    let get_proc_addr = unsafe {
        std::mem::transmute::<usize, vk::PFN_vkGetInstanceProcAddr>(shared.get_instance_proc_addr)
    };
    unsafe {
        let ctx = (*device.as_ptr()).data.cast::<ffi::AVHWDeviceContext>();
        let hw = (*ctx).hwctx.cast::<AVVulkanDeviceContext>();
        (*hw).alloc = std::ptr::null();
        (*hw).get_proc_addr = Some(get_proc_addr);
        (*hw).inst = vk::Instance::from_raw(shared.instance);
        (*hw).phys_dev = vk::PhysicalDevice::from_raw(shared.physical_device);
        (*hw).act_dev = vk::Device::from_raw(shared.device);
        (*hw).device_features = vk::PhysicalDeviceFeatures2::default();
        (*hw).device_features.p_next =
            (&mut *v11 as *mut vk::PhysicalDeviceVulkan11Features<'static>).cast();
        (*hw).enabled_inst_extensions = instance_extensions.as_ptr();
        (*hw).nb_enabled_inst_extensions = c_int::try_from(instance_extensions.len()).unwrap_or(0);
        (*hw).enabled_dev_extensions = device_extensions.as_ptr();
        (*hw).nb_enabled_dev_extensions = c_int::try_from(device_extensions.len()).unwrap_or(0);
        (*hw).queue_family_index = -1;
        (*hw).queue_family_tx_index = -1;
        (*hw).queue_family_comp_index = -1;
        (*hw).queue_family_encode_index = -1;
        (*hw).queue_family_decode_index = -1;
        (*hw).nb_graphics_queues = 0;
        (*hw).nb_tx_queues = 0;
        (*hw).nb_comp_queues = 0;
        (*hw).nb_encode_queues = 0;
        (*hw).nb_decode_queues = 0;
        for (slot, family) in (*hw).qf.iter_mut().zip(&shared.queue_families) {
            *slot = AVVulkanDeviceQueueFamily {
                idx: c_int::try_from(family.index).unwrap_or(0),
                num: c_int::try_from(family.count).unwrap_or(1),
                flags: vk::QueueFlags::from_raw(family.flags),
                video_caps: vk::VideoCodecOperationFlagsKHR::from_raw(family.video_caps),
            };
        }
        (*hw).nb_qf = c_int::try_from(shared.queue_families.len()).unwrap_or(0);
        let keep = Box::new(SharedKeep {
            _shared: Arc::clone(shared),
            _instance_extensions: instance_extensions,
            _device_extensions: device_extensions,
            _v11: v11,
            _v12: v12,
            _v13: v13,
        });
        (*ctx).user_opaque = Box::into_raw(keep).cast();
        (*ctx).free = Some(free_shared);
    }
    device.init().map_err(|err| {
        format!(
            "FFmpeg rejected the presenter's Vulkan device: {}",
            crate::ffmpeg::describe(&err)
        )
    })?;
    Ok(device)
}
