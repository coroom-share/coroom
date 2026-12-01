use std::ffi::{CStr, CString};

use ash::vk;

use super::queues::{plan_queue_families, queue_families};
use super::{create_instance, optional_features, select_adapter};
use crate::SharedQueueFamily;

const VIDEO_MAINTENANCE: [&CStr; 2] = [
    ash::khr::video_maintenance1::NAME,
    c"VK_KHR_video_maintenance2",
];

const EXTERNAL_MEMORY: [&CStr; 4] = [
    ash::khr::external_memory_fd::NAME,
    ash::ext::external_memory_dma_buf::NAME,
    ash::ext::image_drm_format_modifier::NAME,
    ash::khr::external_semaphore_fd::NAME,
];

pub(super) struct VideoPlan {
    pub(super) features: ::wgpu::Features,
    pub(super) limits: ::wgpu::Limits,
    pub(super) extensions: Vec<&'static CStr>,
    pub(super) families: Vec<SharedQueueFamily>,
    pub(super) codecs: Vec<&'static str>,
    pub(super) unused_video_extensions: Vec<String>,
}

fn zero_copy_disabled() -> bool {
    std::env::var("COROOM_ZERO_COPY").is_ok_and(|value| {
        matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "0" | "off" | "no" | "false"
        )
    })
}

pub(super) fn video_plan(adapter: &::wgpu::Adapter) -> Result<VideoPlan, String> {
    if zero_copy_disabled() {
        return Err("disabled with COROOM_ZERO_COPY=0".into());
    }
    if adapter.get_info().backend != ::wgpu::Backend::Vulkan {
        return Err("the adapter does not use Vulkan".into());
    }
    let features = adapter.features() & ::wgpu::Features::TEXTURE_FORMAT_NV12;
    if features.is_empty() {
        return Err("the adapter cannot sample NV12 textures".into());
    }
    let features = features | optional_features(adapter);
    let limits = ::wgpu::Limits::default().using_resolution(adapter.limits());
    let hal_adapter = unsafe { adapter.as_hal::<::wgpu::hal::api::Vulkan>() }
        .ok_or_else(|| "the adapter is not a Vulkan adapter".to_owned())?;
    let instance = hal_adapter.shared_instance().raw_instance();
    let physical_device = hal_adapter.raw_physical_device();
    let (api_version, available, sync2) = unsafe {
        let properties = instance.get_physical_device_properties(physical_device);
        let available: Vec<CString> = instance
            .enumerate_device_extension_properties(physical_device)
            .map_err(|err| format!("could not read the extensions: {err}"))?
            .iter()
            .filter_map(|ext| ext.extension_name_as_c_str().ok().map(CStr::to_owned))
            .collect();
        let mut v13 = vk::PhysicalDeviceVulkan13Features::default();
        if properties.api_version >= vk::API_VERSION_1_3 {
            let mut features2 = vk::PhysicalDeviceFeatures2::default().push_next(&mut v13);
            instance.get_physical_device_features2(physical_device, &mut features2);
        }
        (
            properties.api_version,
            available,
            v13.synchronization2 == vk::TRUE,
        )
    };
    if api_version < vk::API_VERSION_1_3 || !sync2 {
        return Err("the device lacks Vulkan 1.3 with synchronization2".into());
    }
    let has = |name: &CStr| available.iter().any(|ext| ext.as_c_str() == name);
    if !has(ash::khr::video_queue::NAME) || !has(ash::khr::video_decode_queue::NAME) {
        return Err("the driver does not expose VK_KHR_video_decode_queue".into());
    }
    let codecs: Vec<(&'static CStr, &'static str)> = [
        (ash::khr::video_decode_h264::NAME, "H.264"),
        (ash::khr::video_decode_h265::NAME, "HEVC"),
        (ash::khr::video_decode_av1::NAME, "AV1"),
    ]
    .into_iter()
    .filter(|(name, _)| has(name))
    .collect();
    if codecs.is_empty() {
        return Err("the driver decodes neither H.264, HEVC nor AV1 with Vulkan Video".into());
    }
    let mut extensions: Vec<&'static CStr> = vec![
        ash::khr::video_queue::NAME,
        ash::khr::video_decode_queue::NAME,
    ];
    extensions.extend(codecs.iter().map(|(name, _)| *name));
    extensions.extend(EXTERNAL_MEMORY.into_iter().filter(|name| has(name)));
    let families = unsafe { queue_families(instance, physical_device) };
    let families = plan_queue_families(&families, 0).ok_or_else(|| {
        "there is no decode family and separate compute family besides the wgpu one".to_owned()
    })?;
    let unused_video_extensions = VIDEO_MAINTENANCE
        .iter()
        .filter(|name| has(name) && !extensions.contains(name))
        .map(|name| name.to_string_lossy().into_owned())
        .collect();
    Ok(VideoPlan {
        features,
        limits,
        extensions,
        families,
        codecs: codecs.into_iter().map(|(_, label)| label).collect(),
        unused_video_extensions,
    })
}

pub fn probe_zero_copy() -> String {
    let instance = create_instance(None);
    match pollster::block_on(select_adapter(&instance, None)) {
        Ok(adapter) => match video_plan(&adapter) {
            Ok(plan) => format!(
                "Vulkan device shared with the decoder (Vulkan Video: {}; queues {:?}; offered \
                 but not enabled: {})",
                plan.codecs.join(", "),
                plan.families.iter().map(|f| f.index).collect::<Vec<_>>(),
                unused_label(&plan.unused_video_extensions)
            ),
            Err(reason) => format!("no Vulkan image import: {reason}"),
        },
        Err(err) => format!("no graphics adapter ({err})"),
    }
}

pub fn unused_label(names: &[String]) -> String {
    if names.is_empty() {
        "none".to_owned()
    } else {
        names.join(", ")
    }
}
