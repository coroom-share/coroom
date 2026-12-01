use std::ffi::{c_int, c_uint, c_void};

use ash::vk;

pub(crate) const AV_NUM_DATA_POINTERS: usize = 8;

#[cfg_attr(not(unix), allow(dead_code))]
pub(crate) const AV_DRM_MAX_PLANES: usize = 4;

#[cfg_attr(not(unix), allow(dead_code))]
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct AVDRMObjectDescriptor {
    pub fd: c_int,
    pub size: usize,
    pub format_modifier: u64,
}

#[cfg_attr(not(unix), allow(dead_code))]
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct AVDRMPlaneDescriptor {
    pub object_index: c_int,
    pub offset: isize,
    pub pitch: isize,
}

#[cfg_attr(not(unix), allow(dead_code))]
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct AVDRMLayerDescriptor {
    pub format: u32,
    pub nb_planes: c_int,
    pub planes: [AVDRMPlaneDescriptor; AV_DRM_MAX_PLANES],
}

#[cfg_attr(not(unix), allow(dead_code))]
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct AVDRMFrameDescriptor {
    pub nb_objects: c_int,
    pub objects: [AVDRMObjectDescriptor; AV_DRM_MAX_PLANES],
    pub nb_layers: c_int,
    pub layers: [AVDRMLayerDescriptor; AV_DRM_MAX_PLANES],
}

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct AVVulkanDeviceQueueFamily {
    pub idx: c_int,
    pub num: c_int,
    pub flags: vk::QueueFlags,
    pub video_caps: vk::VideoCodecOperationFlagsKHR,
}

pub(crate) type QueueLockFn =
    Option<unsafe extern "C" fn(ctx: *mut rsmpeg::ffi::AVHWDeviceContext, family: u32, index: u32)>;

#[repr(C)]
pub(crate) struct AVVulkanDeviceContext {
    pub alloc: *const vk::AllocationCallbacks<'static>,
    pub get_proc_addr: Option<vk::PFN_vkGetInstanceProcAddr>,
    pub inst: vk::Instance,
    pub phys_dev: vk::PhysicalDevice,
    pub act_dev: vk::Device,
    pub device_features: vk::PhysicalDeviceFeatures2<'static>,
    pub enabled_inst_extensions: *const *const std::ffi::c_char,
    pub nb_enabled_inst_extensions: c_int,
    pub enabled_dev_extensions: *const *const std::ffi::c_char,
    pub nb_enabled_dev_extensions: c_int,
    pub queue_family_index: c_int,
    pub nb_graphics_queues: c_int,
    pub queue_family_tx_index: c_int,
    pub nb_tx_queues: c_int,
    pub queue_family_comp_index: c_int,
    pub nb_comp_queues: c_int,
    pub queue_family_encode_index: c_int,
    pub nb_encode_queues: c_int,
    pub queue_family_decode_index: c_int,
    pub nb_decode_queues: c_int,
    pub lock_queue: QueueLockFn,
    pub unlock_queue: QueueLockFn,
    pub qf: [AVVulkanDeviceQueueFamily; 64],
    pub nb_qf: c_int,
}

pub(crate) type FrameLockFn =
    Option<unsafe extern "C" fn(fc: *mut rsmpeg::ffi::AVHWFramesContext, vkf: *mut AVVkFrame)>;

#[repr(C)]
pub(crate) struct AVVulkanFramesContext {
    pub tiling: vk::ImageTiling,
    pub usage: vk::ImageUsageFlags,
    pub create_pnext: *mut c_void,
    pub alloc_pnext: [*mut c_void; AV_NUM_DATA_POINTERS],
    pub flags: c_uint,
    pub img_flags: vk::ImageCreateFlags,
    pub format: [vk::Format; AV_NUM_DATA_POINTERS],
    pub nb_layers: c_int,
    pub lock_frame: FrameLockFn,
    pub unlock_frame: FrameLockFn,
}

#[repr(C)]
pub(crate) struct AVVkFrame {
    pub img: [vk::Image; AV_NUM_DATA_POINTERS],
    pub tiling: vk::ImageTiling,
    pub mem: [vk::DeviceMemory; AV_NUM_DATA_POINTERS],
    pub size: [usize; AV_NUM_DATA_POINTERS],
    pub flags: vk::MemoryPropertyFlags,
    pub access: [vk::AccessFlags; AV_NUM_DATA_POINTERS],
    pub layout: [vk::ImageLayout; AV_NUM_DATA_POINTERS],
    pub sem: [vk::Semaphore; AV_NUM_DATA_POINTERS],
    pub sem_value: [u64; AV_NUM_DATA_POINTERS],
    pub internal: *mut c_void,
    pub offset: [isize; AV_NUM_DATA_POINTERS],
    pub queue_family: [u32; AV_NUM_DATA_POINTERS],
}

#[repr(C)]
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) struct AVD3D11VADeviceContext {
    pub device: *mut c_void,
    pub device_context: *mut c_void,
    pub video_device: *mut c_void,
    pub video_context: *mut c_void,
    pub lock: Option<unsafe extern "C" fn(lock_ctx: *mut c_void)>,
    pub unlock: Option<unsafe extern "C" fn(lock_ctx: *mut c_void)>,
    pub lock_ctx: *mut c_void,
    pub bind_flags: c_uint,
    pub misc_flags: c_uint,
}

#[repr(C)]
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy)]
pub(crate) struct AVD3D11FrameDescriptor {
    pub texture: *mut c_void,
    pub index: isize,
}

#[repr(C)]
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) struct AVD3D11VAFramesContext {
    pub texture: *mut c_void,
    pub bind_flags: c_uint,
    pub misc_flags: c_uint,
    pub texture_infos: *mut AVD3D11FrameDescriptor,
}

#[cfg(all(test, target_pointer_width = "64"))]
mod tests;
