use std::ffi::CString;
use std::fmt;
use std::sync::Arc;

use super::KeepAlive;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VulkanFrameState {
    pub image: u64,
    pub layout: i32,
    pub access: u32,
    pub semaphore: u64,
    pub semaphore_value: u64,
    pub queue_family: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VulkanFrameUpdate {
    pub layout: i32,
    pub access: u32,
    pub semaphore_value: u64,
    pub queue_family: u32,
}

pub trait VulkanFrameAccess: Send + Sync {
    fn lock(&self) -> VulkanFrameState;
    fn unlock(&self, update: Option<VulkanFrameUpdate>);
}

#[derive(Clone)]
pub struct VulkanImage {
    pub width: u32,
    pub height: u32,
    pub image_width: u32,
    pub image_height: u32,
    pub format: i32,
    pub instance: u64,
    pub device: u64,
    pub access: Arc<dyn VulkanFrameAccess>,
}

impl fmt::Debug for VulkanImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VulkanImage")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("format", &self.format)
            .field("device", &format_args!("{:#x}", self.device))
            .finish_non_exhaustive()
    }
}

pub struct OpaqueImage {
    pub kind: String,
    pub keepalive: KeepAlive,
}

impl fmt::Debug for OpaqueImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpaqueImage")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SharedQueueFamily {
    pub index: u32,
    pub count: u32,
    pub flags: u32,
    pub video_caps: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SharedFeatures {
    pub timeline_semaphore: bool,
    pub synchronization2: bool,
    pub sampler_ycbcr_conversion: bool,
}

pub struct SharedVulkanDevice {
    pub get_instance_proc_addr: usize,
    pub instance: u64,
    pub physical_device: u64,
    pub device: u64,
    pub instance_extensions: Vec<CString>,
    pub device_extensions: Vec<CString>,
    pub queue_families: Vec<SharedQueueFamily>,
    pub features: SharedFeatures,
    pub keepalive: KeepAlive,
}

impl fmt::Debug for SharedVulkanDevice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SharedVulkanDevice")
            .field("device", &format_args!("{:#x}", self.device))
            .field("device_extensions", &self.device_extensions)
            .field("queue_families", &self.queue_families)
            .field("features", &self.features)
            .finish_non_exhaustive()
    }
}
