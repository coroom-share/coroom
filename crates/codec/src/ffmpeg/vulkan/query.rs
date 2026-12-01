use std::ffi::CStr;

use ash::vk::{self, Handle};
use rsmpeg::avutil::AVHWDeviceContext;
use rsmpeg::ffi;

use super::vulkan_hwctx;
use crate::ffmpeg::hw::AVVulkanDeviceContext;

pub(crate) fn handles(device: &AVHWDeviceContext) -> (u64, u64) {
    let Some(hw) = vulkan_hwctx(device) else {
        return (0, 0);
    };
    unsafe { ((*hw).inst.as_raw(), (*hw).act_dev.as_raw()) }
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
unsafe fn has_extension(hw: *const AVVulkanDeviceContext, name: &CStr) -> bool {
    unsafe {
        let count = usize::try_from((*hw).nb_enabled_dev_extensions).unwrap_or(0);
        let list = (*hw).enabled_dev_extensions;
        if list.is_null() {
            return false;
        }
        (0..count).any(|i| {
            let entry = *list.add(i);
            !entry.is_null() && CStr::from_ptr(entry) == name
        })
    }
}

unsafe fn load_instance(hw: *const AVVulkanDeviceContext) -> Option<ash::Instance> {
    unsafe {
        let static_fn = ash::StaticFn {
            get_instance_proc_addr: (*hw).get_proc_addr?,
        };
        Some(ash::Instance::load(&static_fn, (*hw).inst))
    }
}

pub(crate) fn adapter_identity() -> Option<String> {
    let device = crate::ffmpeg::create_device(ffi::AV_HWDEVICE_TYPE_VULKAN).ok()?;
    let hw = vulkan_hwctx(&device)?;
    let props = unsafe {
        let instance = load_instance(hw)?;
        instance.get_physical_device_properties((*hw).phys_dev)
    };
    let name = props
        .device_name_as_c_str()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|_| {
            format!(
                "vendor {:#x} device {:#x}",
                props.vendor_id, props.device_id
            )
        });
    Some(format!(
        "{name} / driver {} / vulkan {}.{}.{}",
        driver_version_text(props.vendor_id, props.driver_version),
        vk::api_version_major(props.api_version),
        vk::api_version_minor(props.api_version),
        vk::api_version_patch(props.api_version)
    ))
}

fn driver_version_text(vendor_id: u32, version: u32) -> String {
    if vendor_id == 0x10DE {
        format!(
            "{}.{}.{}.{}",
            version >> 22,
            (version >> 14) & 0xff,
            (version >> 6) & 0xff,
            version & 0x3f
        )
    } else {
        format!(
            "{}.{}.{}",
            vk::api_version_major(version),
            vk::api_version_minor(version),
            vk::api_version_patch(version)
        )
    }
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn drm_modifiers(device: &AVHWDeviceContext) -> Vec<u64> {
    let Some(hw) = vulkan_hwctx(device) else {
        return Vec::new();
    };
    let mut modifiers: Vec<u64> = unsafe {
        if (*hw).get_proc_addr.is_none()
            || !has_extension(hw, ash::ext::image_drm_format_modifier::NAME)
            || !has_extension(hw, ash::ext::external_memory_dma_buf::NAME)
        {
            return Vec::new();
        }
        let Some(instance) = load_instance(hw) else {
            return Vec::new();
        };
        let format = vk::Format::B8G8R8A8_UNORM;
        let mut list = vk::DrmFormatModifierPropertiesListEXT::default();
        {
            let mut props = vk::FormatProperties2::default().push_next(&mut list);
            instance.get_physical_device_format_properties2((*hw).phys_dev, format, &mut props);
        }
        let count = list.drm_format_modifier_count as usize;
        if count == 0 {
            return Vec::new();
        }
        let mut entries = vec![vk::DrmFormatModifierPropertiesEXT::default(); count];
        list.p_drm_format_modifier_properties = entries.as_mut_ptr();
        {
            let mut props = vk::FormatProperties2::default().push_next(&mut list);
            instance.get_physical_device_format_properties2((*hw).phys_dev, format, &mut props);
        }
        let filled = (list.drm_format_modifier_count as usize).min(count);
        entries[..filled]
            .iter()
            .filter(|entry| {
                entry.drm_format_modifier_plane_count == 1
                    && entry
                        .drm_format_modifier_tiling_features
                        .contains(vk::FormatFeatureFlags::SAMPLED_IMAGE)
            })
            .map(|entry| entry.drm_format_modifier)
            .collect()
    };
    if let Some(at) = modifiers
        .iter()
        .position(|m| *m == crate::gpu::DRM_FORMAT_MOD_LINEAR)
    {
        let linear = modifiers.remove(at);
        modifiers.push(linear);
    }
    modifiers
}
