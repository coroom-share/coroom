use std::fmt;
use std::sync::Arc;

use super::device::open_video_device;
use super::{AdapterSummary, VideoImporter, request_device, select_adapter};
use crate::{RenderError, VulkanDeviceShare};

pub struct GpuContext {
    pub adapter: ::wgpu::Adapter,
    pub device: ::wgpu::Device,
    pub queue: ::wgpu::Queue,
    summary: AdapterSummary,
    share: Option<Arc<VulkanDeviceShare>>,
    importer: Option<VideoImporter>,
}

impl fmt::Debug for GpuContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GpuContext")
            .field("adapter", &self.summary)
            .field("vulkan_share", &self.share.is_some())
            .finish_non_exhaustive()
    }
}

impl GpuContext {
    pub fn new(
        instance: &::wgpu::Instance,
        surface: Option<&::wgpu::Surface<'_>>,
    ) -> Result<Self, RenderError> {
        let adapter = pollster::block_on(select_adapter(instance, surface))?;
        let (device, queue, share, importer) = match open_video_device(&adapter) {
            Some((device, queue, share, importer)) => (
                device,
                queue,
                Some(Arc::new(share)),
                Some(VideoImporter(Arc::new(importer))),
            ),
            None => {
                let (device, queue) = pollster::block_on(request_device(&adapter))?;
                (device, queue, None, None)
            }
        };
        Ok(Self {
            summary: AdapterSummary::from_info(&adapter.get_info()),
            adapter,
            device,
            queue,
            share,
            importer,
        })
    }

    pub fn adapter_summary(&self) -> &AdapterSummary {
        &self.summary
    }

    pub fn vulkan_share(&self) -> Option<Arc<VulkanDeviceShare>> {
        self.share.clone()
    }

    pub fn importer(&self) -> Option<VideoImporter> {
        self.importer.clone()
    }
}
