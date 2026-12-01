mod cache;
mod chain;
#[cfg(windows)]
mod d3d11;
#[cfg(unix)]
mod drm;
mod importer;
#[cfg(test)]
mod tests;

use rsmpeg::avutil::{AVFrame, AVHWDeviceContext};
#[cfg(target_os = "linux")]
use rsmpeg::ffi;

pub(crate) use importer::GpuImporter;

use crate::gpu::{GpuImage, GpuInput};
use crate::{Backend, RawFrame};

pub(crate) fn gpu_input_for(backend: Backend, device: Option<&AVHWDeviceContext>) -> GpuInput {
    let _ = device;
    #[cfg(target_os = "linux")]
    {
        use crate::gpu::{DRM_FORMAT_MOD_INVALID, DRM_FORMAT_MOD_LINEAR};
        match backend {
            Backend::VulkanVideo => {
                let owned;
                let device = match device {
                    Some(device) => device,
                    None => match super::create_device(ffi::AV_HWDEVICE_TYPE_VULKAN) {
                        Ok(device) => {
                            owned = device;
                            &owned
                        }
                        Err(_) => return GpuInput::None,
                    },
                };
                let modifiers = super::vulkan::drm_modifiers(device);
                if modifiers.is_empty() {
                    GpuInput::None
                } else {
                    GpuInput::DmaBuf { modifiers }
                }
            }
            Backend::Vaapi | Backend::Qsv => GpuInput::DmaBuf {
                modifiers: vec![DRM_FORMAT_MOD_INVALID, DRM_FORMAT_MOD_LINEAR],
            },
            Backend::Nvenc | Backend::Amf | Backend::Software => GpuInput::None,
        }
    }
    #[cfg(target_os = "windows")]
    {
        match backend {
            Backend::Nvenc | Backend::Amf | Backend::Qsv => GpuInput::D3D11,
            Backend::VulkanVideo if crate::gpu::zero_copy_forced() => GpuInput::D3D11,
            Backend::VulkanVideo => GpuInput::None,
            Backend::Vaapi | Backend::Software => GpuInput::None,
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = backend;
        GpuInput::None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImportMode {
    Zero,
    Download,
}

pub(crate) enum Prepared {
    Hw(AVFrame),
    Cpu(RawFrame),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SourceKind {
    #[cfg_attr(not(unix), allow(dead_code))]
    DmaBuf,
    #[cfg_attr(not(windows), allow(dead_code))]
    D3D11,
}

impl SourceKind {
    pub(crate) fn of(image: &GpuImage) -> Option<SourceKind> {
        match image {
            #[cfg(unix)]
            GpuImage::DmaBuf(_) => Some(SourceKind::DmaBuf),
            #[cfg(windows)]
            GpuImage::D3D11(_) => Some(SourceKind::D3D11),
            _ => None,
        }
    }
}
