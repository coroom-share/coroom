use std::mem::{offset_of, size_of};

use super::*;

#[test]
fn layouts_match_the_c_headers() {
    assert_eq!(size_of::<AVDRMObjectDescriptor>(), 24);
    assert_eq!(offset_of!(AVDRMObjectDescriptor, format_modifier), 16);
    assert_eq!(size_of::<AVDRMPlaneDescriptor>(), 24);
    assert_eq!(size_of::<AVDRMLayerDescriptor>(), 104);
    assert_eq!(offset_of!(AVDRMLayerDescriptor, planes), 8);
    assert_eq!(size_of::<AVDRMFrameDescriptor>(), 528);
    assert_eq!(offset_of!(AVDRMFrameDescriptor, objects), 8);
    assert_eq!(offset_of!(AVDRMFrameDescriptor, nb_layers), 104);
    assert_eq!(offset_of!(AVDRMFrameDescriptor, layers), 112);

    assert_eq!(size_of::<AVVulkanDeviceQueueFamily>(), 16);
    assert_eq!(offset_of!(AVVulkanDeviceQueueFamily, video_caps), 12);
    assert_eq!(size_of::<AVVulkanDeviceContext>(), 1400);
    assert_eq!(offset_of!(AVVulkanDeviceContext, get_proc_addr), 8);
    assert_eq!(offset_of!(AVVulkanDeviceContext, inst), 16);
    assert_eq!(offset_of!(AVVulkanDeviceContext, device_features), 40);
    assert_eq!(
        offset_of!(AVVulkanDeviceContext, enabled_inst_extensions),
        280
    );
    assert_eq!(
        offset_of!(AVVulkanDeviceContext, nb_enabled_dev_extensions),
        304
    );
    assert_eq!(offset_of!(AVVulkanDeviceContext, queue_family_index), 308);
    assert_eq!(offset_of!(AVVulkanDeviceContext, nb_decode_queues), 344);
    assert_eq!(offset_of!(AVVulkanDeviceContext, lock_queue), 352);
    assert_eq!(offset_of!(AVVulkanDeviceContext, unlock_queue), 360);
    assert_eq!(offset_of!(AVVulkanDeviceContext, qf), 368);
    assert_eq!(offset_of!(AVVulkanDeviceContext, nb_qf), 1392);

    assert_eq!(size_of::<AVVulkanFramesContext>(), 144);
    assert_eq!(offset_of!(AVVulkanFramesContext, create_pnext), 8);
    assert_eq!(offset_of!(AVVulkanFramesContext, alloc_pnext), 16);
    assert_eq!(offset_of!(AVVulkanFramesContext, flags), 80);
    assert_eq!(offset_of!(AVVulkanFramesContext, img_flags), 84);
    assert_eq!(offset_of!(AVVulkanFramesContext, format), 88);
    assert_eq!(offset_of!(AVVulkanFramesContext, nb_layers), 120);
    assert_eq!(offset_of!(AVVulkanFramesContext, lock_frame), 128);
    assert_eq!(offset_of!(AVVulkanFramesContext, unlock_frame), 136);

    assert_eq!(size_of::<AVVkFrame>(), 504);
    assert_eq!(offset_of!(AVVkFrame, tiling), 64);
    assert_eq!(offset_of!(AVVkFrame, mem), 72);
    assert_eq!(offset_of!(AVVkFrame, size), 136);
    assert_eq!(offset_of!(AVVkFrame, flags), 200);
    assert_eq!(offset_of!(AVVkFrame, access), 204);
    assert_eq!(offset_of!(AVVkFrame, layout), 236);
    assert_eq!(offset_of!(AVVkFrame, sem), 272);
    assert_eq!(offset_of!(AVVkFrame, sem_value), 336);
    assert_eq!(offset_of!(AVVkFrame, internal), 400);
    assert_eq!(offset_of!(AVVkFrame, offset), 408);
    assert_eq!(offset_of!(AVVkFrame, queue_family), 472);

    assert_eq!(size_of::<AVD3D11VADeviceContext>(), 64);
    assert_eq!(offset_of!(AVD3D11VADeviceContext, bind_flags), 56);
    assert_eq!(size_of::<AVD3D11FrameDescriptor>(), 16);
    assert_eq!(size_of::<AVD3D11VAFramesContext>(), 24);
    assert_eq!(offset_of!(AVD3D11VAFramesContext, texture_infos), 16);
}
