use std::any::Any;
use std::fmt;
use std::sync::Arc;

mod capture;
mod vulkan;

#[cfg(windows)]
pub use capture::D3D11Image;
pub use capture::fourcc_name;
#[cfg(unix)]
pub use capture::{DmaBufImage, DmaBufPlane};
pub use vulkan::{
    OpaqueImage, SharedFeatures, SharedQueueFamily, SharedVulkanDevice, VulkanFrameAccess,
    VulkanFrameState, VulkanFrameUpdate, VulkanImage,
};

pub const DRM_FORMAT_MOD_LINEAR: u64 = 0;

pub const DRM_FORMAT_MOD_INVALID: u64 = 0x00ff_ffff_ffff_ffff;

pub const fn fourcc(code: &[u8; 4]) -> u32 {
    (code[0] as u32) | ((code[1] as u32) << 8) | ((code[2] as u32) << 16) | ((code[3] as u32) << 24)
}

pub const DRM_FORMAT_XRGB8888: u32 = fourcc(b"XR24");
pub const DRM_FORMAT_ARGB8888: u32 = fourcc(b"AR24");
pub const DRM_FORMAT_XBGR8888: u32 = fourcc(b"XB24");
pub const DRM_FORMAT_ABGR8888: u32 = fourcc(b"AB24");

pub type KeepAlive = Arc<dyn Any + Send + Sync>;

#[derive(Clone)]
pub enum GpuImage {
    #[cfg(unix)]
    DmaBuf(Arc<DmaBufImage>),
    #[cfg(windows)]
    D3D11(Arc<D3D11Image>),
    Vulkan(Arc<VulkanImage>),
    Opaque(Arc<OpaqueImage>),
    #[cfg(feature = "mediacodec")]
    MediaCodec(Arc<crate::mediacodec::SurfaceFrame>),
}

impl GpuImage {
    pub fn kind(&self) -> &str {
        match self {
            #[cfg(unix)]
            GpuImage::DmaBuf(_) => "DMA-BUF",
            #[cfg(windows)]
            GpuImage::D3D11(_) => "D3D11",
            GpuImage::Vulkan(_) => "Vulkan",
            GpuImage::Opaque(image) => &image.kind,
            #[cfg(feature = "mediacodec")]
            GpuImage::MediaCodec(_) => "MediaCodec",
        }
    }

    fn ptr(&self) -> *const () {
        match self {
            #[cfg(unix)]
            GpuImage::DmaBuf(image) => Arc::as_ptr(image).cast(),
            #[cfg(windows)]
            GpuImage::D3D11(image) => Arc::as_ptr(image).cast(),
            GpuImage::Vulkan(image) => Arc::as_ptr(image).cast(),
            GpuImage::Opaque(image) => Arc::as_ptr(image).cast(),
            #[cfg(feature = "mediacodec")]
            GpuImage::MediaCodec(image) => Arc::as_ptr(image).cast(),
        }
    }
}

impl fmt::Debug for GpuImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            #[cfg(unix)]
            GpuImage::DmaBuf(image) => image.fmt(f),
            #[cfg(windows)]
            GpuImage::D3D11(image) => image.fmt(f),
            GpuImage::Vulkan(image) => image.fmt(f),
            GpuImage::Opaque(image) => image.fmt(f),
            #[cfg(feature = "mediacodec")]
            GpuImage::MediaCodec(image) => image.fmt(f),
        }
    }
}

impl PartialEq for GpuImage {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.ptr(), other.ptr())
    }
}

impl Eq for GpuImage {}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum GpuInput {
    #[default]
    None,
    DmaBuf {
        modifiers: Vec<u64>,
    },
    D3D11,
}

impl GpuInput {
    pub fn is_gpu(&self) -> bool {
        !matches!(self, GpuInput::None)
    }
}

#[derive(Debug, Clone, Default)]
pub enum DecodeOutput {
    #[default]
    Cpu,
    Gpu {
        vulkan: Option<Arc<SharedVulkanDevice>>,
    },
}

impl DecodeOutput {
    pub fn is_gpu(&self) -> bool {
        matches!(self, DecodeOutput::Gpu { .. })
    }
}

fn zero_copy_env_is(values: [&str; 4]) -> bool {
    std::env::var("COROOM_ZERO_COPY")
        .is_ok_and(|value| values.contains(&value.trim().to_ascii_lowercase().as_str()))
}

pub fn zero_copy_forced() -> bool {
    zero_copy_env_is(["1", "on", "yes", "true"])
}

pub fn zero_copy_disabled() -> bool {
    zero_copy_env_is(["0", "off", "no", "false"])
}
