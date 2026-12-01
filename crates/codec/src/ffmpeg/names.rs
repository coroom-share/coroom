use std::ffi::CStr;

use rsmpeg::ffi;

use crate::{Backend, Codec, DecoderBackend};

pub(crate) fn encoder_name(codec: Codec, backend: Backend) -> Option<&'static CStr> {
    Some(match (codec, backend) {
        (Codec::Av1, Backend::VulkanVideo) => c"av1_vulkan",
        (Codec::Av1, Backend::Nvenc) => c"av1_nvenc",
        (Codec::Av1, Backend::Amf) => c"av1_amf",
        (Codec::Av1, Backend::Qsv) => c"av1_qsv",
        (Codec::Av1, Backend::Vaapi) => c"av1_vaapi",
        (Codec::Av1, Backend::Software) => c"libsvtav1",
        (Codec::Hevc, Backend::VulkanVideo) => c"hevc_vulkan",
        (Codec::Hevc, Backend::Nvenc) => c"hevc_nvenc",
        (Codec::Hevc, Backend::Amf) => c"hevc_amf",
        (Codec::Hevc, Backend::Qsv) => c"hevc_qsv",
        (Codec::Hevc, Backend::Vaapi) => c"hevc_vaapi",
        (Codec::H264, Backend::VulkanVideo) => c"h264_vulkan",
        (Codec::H264, Backend::Nvenc) => c"h264_nvenc",
        (Codec::H264, Backend::Amf) => c"h264_amf",
        (Codec::H264, Backend::Qsv) => c"h264_qsv",
        (Codec::H264, Backend::Vaapi) => c"h264_vaapi",
        (Codec::Hevc | Codec::H264, Backend::Software) => return None,
    })
}

pub(crate) fn decoder_name(codec: Codec, backend: DecoderBackend) -> &'static CStr {
    match (codec, backend) {
        (Codec::Av1, DecoderBackend::Software) => c"libdav1d",
        (Codec::Av1, _) => c"av1",
        (Codec::Hevc, _) => c"hevc",
        (Codec::H264, _) => c"h264",
    }
}

pub(crate) fn encoder_device(backend: Backend) -> Option<ffi::AVHWDeviceType> {
    match backend {
        Backend::VulkanVideo => Some(ffi::AV_HWDEVICE_TYPE_VULKAN),
        Backend::Nvenc => Some(ffi::AV_HWDEVICE_TYPE_CUDA),
        Backend::Qsv => Some(ffi::AV_HWDEVICE_TYPE_QSV),
        Backend::Vaapi => Some(ffi::AV_HWDEVICE_TYPE_VAAPI),
        Backend::Amf | Backend::Software => None,
    }
}

pub(crate) fn decoder_device(backend: DecoderBackend) -> Option<ffi::AVHWDeviceType> {
    match backend {
        DecoderBackend::Vulkan => Some(ffi::AV_HWDEVICE_TYPE_VULKAN),
        DecoderBackend::Nvdec => Some(ffi::AV_HWDEVICE_TYPE_CUDA),
        DecoderBackend::D3D12va => Some(ffi::AV_HWDEVICE_TYPE_D3D12VA),
        DecoderBackend::D3D11va => Some(ffi::AV_HWDEVICE_TYPE_D3D11VA),
        DecoderBackend::Vaapi => Some(ffi::AV_HWDEVICE_TYPE_VAAPI),
        DecoderBackend::Software | DecoderBackend::MediaCodec => None,
    }
}

pub(crate) fn hw_pixel_format(device: ffi::AVHWDeviceType) -> ffi::AVPixelFormat {
    match device {
        ffi::AV_HWDEVICE_TYPE_VULKAN => ffi::AV_PIX_FMT_VULKAN,
        ffi::AV_HWDEVICE_TYPE_CUDA => ffi::AV_PIX_FMT_CUDA,
        ffi::AV_HWDEVICE_TYPE_QSV => ffi::AV_PIX_FMT_QSV,
        ffi::AV_HWDEVICE_TYPE_VAAPI => ffi::AV_PIX_FMT_VAAPI,
        ffi::AV_HWDEVICE_TYPE_D3D11VA => ffi::AV_PIX_FMT_D3D11,
        ffi::AV_HWDEVICE_TYPE_D3D12VA => ffi::AV_PIX_FMT_D3D12,
        _ => ffi::AV_PIX_FMT_NONE,
    }
}
