use std::fmt;
use std::sync::Arc;

use ash::vk::{self, Handle};

use super::plan::{VideoPlan, video_plan};
use crate::VulkanDeviceShare;

pub(super) struct VulkanImporter {
    pub(super) device: ash::Device,
    pub(super) graphics_family: u32,
}

impl fmt::Debug for VulkanImporter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VulkanImporter")
            .field(
                "device",
                &format_args!("{:#x}", self.device.handle().as_raw()),
            )
            .field("graphics_family", &self.graphics_family)
            .finish()
    }
}

pub(super) fn open_video_device(
    adapter: &::wgpu::Adapter,
) -> Option<(
    ::wgpu::Device,
    ::wgpu::Queue,
    VulkanDeviceShare,
    VulkanImporter,
)> {
    let VideoPlan {
        features,
        limits,
        extensions,
        families: plan,
        unused_video_extensions,
        ..
    } = video_plan(adapter).ok()?;
    let extra_families: Vec<u32> = plan
        .iter()
        .map(|family| family.index)
        .filter(|index| *index != 0)
        .collect();
    let hal_adapter = unsafe { adapter.as_hal::<::wgpu::hal::api::Vulkan>() }?;

    let mut sync2 = vk::PhysicalDeviceSynchronization2Features::default().synchronization2(true);
    let priorities: &[f32] = &[1.0];
    let sync2_ref = &mut sync2;
    let callback: Box<::wgpu::hal::vulkan::CreateDeviceCallback<'_>> = Box::new(move |args| {
        for name in extensions {
            if !args.extensions.contains(&name) {
                args.extensions.push(name);
            }
        }
        for family in extra_families {
            args.queue_create_infos.push(
                vk::DeviceQueueCreateInfo::default()
                    .queue_family_index(family)
                    .queue_priorities(priorities),
            );
        }
        *args.create_info = std::mem::take(args.create_info).push_next(sync2_ref);
    });
    let open = unsafe {
        hal_adapter.open_with_callback(
            features,
            &limits,
            &::wgpu::MemoryHints::Performance,
            Some(callback),
        )
    }
    .ok()?;
    drop(hal_adapter);
    let (device, queue) = unsafe {
        adapter.create_device_from_hal(
            open,
            &::wgpu::DeviceDescriptor {
                label: Some("coroom"),
                required_features: features,
                required_limits: limits,
                memory_hints: ::wgpu::MemoryHints::Performance,
                ..Default::default()
            },
        )
    }
    .ok()?;
    let (share, importer) = unsafe {
        let hal_device = device.as_hal::<::wgpu::hal::api::Vulkan>()?;
        if hal_device.queue_family_index() != 0 {
            return None;
        }
        let shared = hal_device.shared_instance();
        let share = VulkanDeviceShare {
            get_instance_proc_addr: shared.entry().static_fn().get_instance_proc_addr as usize,
            instance: shared.raw_instance().handle().as_raw(),
            physical_device: hal_device.raw_physical_device().as_raw(),
            device: hal_device.raw_device().handle().as_raw(),
            instance_extensions: shared
                .extensions()
                .iter()
                .map(|name| (*name).to_owned())
                .collect(),
            device_extensions: hal_device
                .enabled_device_extensions()
                .iter()
                .map(|name| (*name).to_owned())
                .collect(),
            queue_families: plan,
            timeline_semaphore: true,
            synchronization2: true,
            sampler_ycbcr_conversion: false,
            unused_video_extensions,
            keepalive: Arc::new(device.clone()),
        };
        let importer = VulkanImporter {
            device: hal_device.raw_device().clone(),
            graphics_family: hal_device.queue_family_index(),
        };
        (share, importer)
    };
    Some((device, queue, share, importer))
}
