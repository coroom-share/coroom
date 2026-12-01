use std::any::Any;
use std::ffi::CString;
use std::fmt;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExternalImageState {
    pub image: u64,
    pub layout: i32,
    pub access: u32,
    pub semaphore: u64,
    pub semaphore_value: u64,
    pub queue_family: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExternalImageUpdate {
    pub layout: i32,
    pub access: u32,
    pub semaphore_value: u64,
    pub queue_family: u32,
}

pub trait ExternalVulkanImage: Send + Sync {
    fn lock(&self) -> ExternalImageState;
    fn unlock(&self, update: Option<ExternalImageUpdate>);
}

#[derive(Clone)]
pub struct VulkanFrame {
    pub width: u32,
    pub height: u32,
    pub image_width: u32,
    pub image_height: u32,
    pub format: i32,
    pub device: u64,
    pub image: Arc<dyn ExternalVulkanImage>,
}

impl fmt::Debug for VulkanFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VulkanFrame")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("image_width", &self.image_width)
            .field("image_height", &self.image_height)
            .field("format", &self.format)
            .finish_non_exhaustive()
    }
}

impl PartialEq for VulkanFrame {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.image, &other.image)
    }
}

impl Eq for VulkanFrame {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SharedQueueFamily {
    pub index: u32,
    pub count: u32,
    pub flags: u32,
    pub video_caps: u32,
}

pub struct VulkanDeviceShare {
    pub get_instance_proc_addr: usize,
    pub instance: u64,
    pub physical_device: u64,
    pub device: u64,
    pub instance_extensions: Vec<CString>,
    pub device_extensions: Vec<CString>,
    pub queue_families: Vec<SharedQueueFamily>,
    pub timeline_semaphore: bool,
    pub synchronization2: bool,
    pub sampler_ycbcr_conversion: bool,
    pub unused_video_extensions: Vec<String>,
    pub keepalive: Arc<dyn Any + Send + Sync>,
}

impl fmt::Debug for VulkanDeviceShare {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VulkanDeviceShare")
            .field("device", &format_args!("{:#x}", self.device))
            .field("device_extensions", &self.device_extensions)
            .field("queue_families", &self.queue_families)
            .finish_non_exhaustive()
    }
}
