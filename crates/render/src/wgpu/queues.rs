use ash::vk;

use crate::SharedQueueFamily;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueFamilyInfo {
    pub index: u32,
    pub flags: u32,
    pub count: u32,
    pub video_caps: u32,
}

pub fn plan_queue_families(
    families: &[QueueFamilyInfo],
    graphics: u32,
) -> Option<Vec<SharedQueueFamily>> {
    let has = |family: &QueueFamilyInfo, flag: vk::QueueFlags| {
        vk::QueueFlags::from_raw(family.flags).contains(flag)
    };
    let others = || {
        families
            .iter()
            .filter(|f| f.index != graphics && f.count > 0)
    };
    let decode =
        others().find(|f| has(f, vk::QueueFlags::VIDEO_DECODE_KHR) && f.video_caps != 0)?;
    let compute = others().find(|f| f.index != decode.index && has(f, vk::QueueFlags::COMPUTE));
    let transfer = others().find(|f| {
        f.index != decode.index
            && Some(f.index) != compute.map(|c| c.index)
            && has(f, vk::QueueFlags::TRANSFER)
    });
    let transfer_covered = transfer.is_some()
        || compute.is_some_and(|c| has(c, vk::QueueFlags::TRANSFER))
        || has(decode, vk::QueueFlags::TRANSFER);
    if compute.is_none() || !transfer_covered {
        return None;
    }
    let entry = |family: &QueueFamilyInfo| SharedQueueFamily {
        index: family.index,
        count: 1,
        flags: family.flags,
        video_caps: family.video_caps,
    };
    let mut plan: Vec<SharedQueueFamily> = [Some(decode), compute, transfer]
        .into_iter()
        .flatten()
        .map(entry)
        .collect();
    if let Some(graphics) = families.iter().find(|f| f.index == graphics) {
        plan.push(entry(graphics));
    }
    Some(plan)
}

pub(super) unsafe fn queue_families(
    instance: &ash::Instance,
    physical_device: vk::PhysicalDevice,
) -> Vec<QueueFamilyInfo> {
    unsafe {
        let count = instance.get_physical_device_queue_family_properties2_len(physical_device);
        let mut video = vec![vk::QueueFamilyVideoPropertiesKHR::default(); count];
        let basics: Vec<(vk::QueueFlags, u32)> = {
            let mut properties: Vec<vk::QueueFamilyProperties2> = video
                .iter_mut()
                .map(|video| vk::QueueFamilyProperties2::default().push_next(video))
                .collect();
            instance.get_physical_device_queue_family_properties2(physical_device, &mut properties);
            properties
                .iter()
                .map(|p| {
                    (
                        p.queue_family_properties.queue_flags,
                        p.queue_family_properties.queue_count,
                    )
                })
                .collect()
        };
        basics
            .into_iter()
            .zip(&video)
            .enumerate()
            .map(|(index, ((flags, count), video))| QueueFamilyInfo {
                index: index as u32,
                flags: flags.as_raw(),
                count,
                video_caps: if flags.contains(vk::QueueFlags::VIDEO_DECODE_KHR) {
                    video.video_codec_operations.as_raw()
                } else {
                    0
                },
            })
            .collect()
    }
}
