use std::sync::Arc;

use coroom_codec::gpu::{
    DRM_FORMAT_ABGR8888, DRM_FORMAT_ARGB8888, DRM_FORMAT_XBGR8888, DRM_FORMAT_XRGB8888,
    OpaqueImage, fourcc_name,
};
use coroom_codec::{DecodeOutput, GpuImage, GpuInput};

#[test]
fn fourcc_codes_match_drm_fourcc_h() {
    assert_eq!(DRM_FORMAT_XRGB8888, 0x3432_5258);
    assert_eq!(DRM_FORMAT_ARGB8888, 0x3432_5241);
    assert_eq!(DRM_FORMAT_XBGR8888, 0x3432_4258);
    assert_eq!(DRM_FORMAT_ABGR8888, 0x3432_4241);
    assert_eq!(fourcc_name(DRM_FORMAT_XRGB8888), "XR24");
    assert_eq!(fourcc_name(0), "????");
}

#[test]
fn gpu_images_compare_by_identity() {
    let a = GpuImage::Opaque(Arc::new(OpaqueImage {
        kind: "cuda".into(),
        keepalive: Arc::new(()),
    }));
    let b = GpuImage::Opaque(Arc::new(OpaqueImage {
        kind: "cuda".into(),
        keepalive: Arc::new(()),
    }));
    assert_eq!(a, a.clone());
    assert_ne!(a, b);
    assert_eq!(a.kind(), "cuda");
    assert!(GpuInput::D3D11.is_gpu() && !GpuInput::None.is_gpu());
    assert!(!DecodeOutput::default().is_gpu());
}
