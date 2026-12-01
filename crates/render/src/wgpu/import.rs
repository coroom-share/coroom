use std::fmt;
use std::sync::Arc;

use ash::vk::{self, Handle};

use super::device::VulkanImporter;
use crate::video::VideoPipeline;
use crate::{ExternalImageState, ExternalImageUpdate, RenderError, VulkanFrame};

#[derive(Clone)]
pub struct VideoImporter(pub(super) Arc<VulkanImporter>);

impl fmt::Debug for VideoImporter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

fn wrap_texture(
    device: &::wgpu::Device,
    frame: &VulkanFrame,
    image: vk::Image,
) -> Result<::wgpu::Texture, RenderError> {
    let size = ::wgpu::Extent3d {
        width: frame.image_width,
        height: frame.image_height,
        depth_or_array_layers: 1,
    };
    let keepalive = Arc::clone(&frame.image);
    let hal_desc = ::wgpu::hal::TextureDescriptor {
        label: Some("coroom-vulkan"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: ::wgpu::TextureDimension::D2,
        format: ::wgpu::TextureFormat::NV12,
        usage: ::wgpu::TextureUses::RESOURCE,
        memory_flags: ::wgpu::hal::MemoryFlags::empty(),
        view_formats: Vec::new(),
    };
    let hal_texture = unsafe {
        let hal_device = device
            .as_hal::<::wgpu::hal::api::Vulkan>()
            .ok_or_else(|| RenderError::Backend("the device is not Vulkan".into()))?;
        hal_device.texture_from_raw(
            image,
            &hal_desc,
            Some(Box::new(move || drop(keepalive))),
            ::wgpu::hal::vulkan::TextureMemory::External,
        )
    };
    Ok(unsafe {
        device.create_texture_from_hal::<::wgpu::hal::api::Vulkan>(
            hal_texture,
            &::wgpu::TextureDescriptor {
                label: Some("coroom-vulkan"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: ::wgpu::TextureDimension::D2,
                format: ::wgpu::TextureFormat::NV12,
                usage: ::wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            ::wgpu::TextureUses::RESOURCE,
        )
    })
}

impl VideoImporter {
    pub(crate) fn import(
        &self,
        device: &::wgpu::Device,
        queue: &::wgpu::Queue,
        video: &mut VideoPipeline,
        frame: &VulkanFrame,
    ) -> Result<(), RenderError> {
        if frame.device != self.0.device.handle().as_raw()
            || frame.format != vk::Format::G8_B8R8_2PLANE_420_UNORM.as_raw()
        {
            return Err(RenderError::Unsupported(
                "the decoded image is not NV12 on the window device".into(),
            ));
        }
        let state = frame.image.lock();
        let result = self.submit_import(device, queue, video, frame, &state);
        frame.image.unlock(result.as_ref().ok().copied());
        result.map(drop)
    }

    fn submit_import(
        &self,
        device: &::wgpu::Device,
        queue: &::wgpu::Queue,
        video: &mut VideoPipeline,
        frame: &VulkanFrame,
        state: &ExternalImageState,
    ) -> Result<ExternalImageUpdate, RenderError> {
        if state.image == 0 || state.semaphore == 0 {
            return Err(RenderError::Backend(
                "Vulkan image without a handle or without a semaphore".into(),
            ));
        }
        let image = vk::Image::from_raw(state.image);
        let texture = wrap_texture(device, frame, image)?;
        video.show_imported(
            device,
            texture,
            (frame.width, frame.height),
            (frame.image_width, frame.image_height),
        );
        let mut encoder = device.create_command_encoder(&::wgpu::CommandEncoderDescriptor {
            label: Some("coroom-import"),
        });
        let barrier = vk::ImageMemoryBarrier::default()
            .src_access_mask(vk::AccessFlags::MEMORY_WRITE)
            .dst_access_mask(vk::AccessFlags::SHADER_READ)
            .old_layout(vk::ImageLayout::from_raw(state.layout))
            .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(image)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            });
        let raw_device = self.0.device.clone();
        let recorded = unsafe {
            encoder.as_hal_mut::<::wgpu::hal::api::Vulkan, _, _>(|hal| {
                let Some(hal) = hal else {
                    return false;
                };
                raw_device.cmd_pipeline_barrier(
                    hal.raw_handle(),
                    vk::PipelineStageFlags::ALL_COMMANDS,
                    vk::PipelineStageFlags::FRAGMENT_SHADER,
                    vk::DependencyFlags::empty(),
                    &[],
                    &[],
                    &[barrier],
                );
                true
            })
        };
        if !recorded {
            return Err(RenderError::Backend(
                "could not record the barrier of the imported image".into(),
            ));
        }
        let semaphore = vk::Semaphore::from_raw(state.semaphore);
        let signal = state.semaphore_value + 1;
        let not_vulkan = || RenderError::Backend("the queue is not Vulkan".into());
        unsafe {
            let hal_queue = queue
                .as_hal::<::wgpu::hal::api::Vulkan>()
                .ok_or_else(not_vulkan)?;
            hal_queue.add_wait_semaphore(
                semaphore,
                Some(state.semaphore_value),
                vk::PipelineStageFlags::ALL_COMMANDS,
            );
        }
        queue.submit([encoder.finish()]);
        unsafe {
            let hal_queue = queue
                .as_hal::<::wgpu::hal::api::Vulkan>()
                .ok_or_else(not_vulkan)?;
            hal_queue.add_signal_semaphore(semaphore, Some(signal));
        }
        Ok(ExternalImageUpdate {
            layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL.as_raw(),
            access: vk::AccessFlags::SHADER_READ.as_raw(),
            semaphore_value: signal,
            queue_family: self.0.graphics_family,
        })
    }
}
