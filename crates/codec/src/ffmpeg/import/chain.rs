use rsmpeg::ffi;

use super::{ImportMode, SourceKind};
use crate::Backend;

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn pix_fmt_for_fourcc(fourcc: u32) -> Option<ffi::AVPixelFormat> {
    use crate::gpu::{
        DRM_FORMAT_ABGR8888, DRM_FORMAT_ARGB8888, DRM_FORMAT_XBGR8888, DRM_FORMAT_XRGB8888,
    };
    Some(match fourcc {
        DRM_FORMAT_XRGB8888 => ffi::AV_PIX_FMT_BGR0,
        DRM_FORMAT_ARGB8888 => ffi::AV_PIX_FMT_BGRA,
        DRM_FORMAT_XBGR8888 => ffi::AV_PIX_FMT_RGB0,
        DRM_FORMAT_ABGR8888 => ffi::AV_PIX_FMT_RGBA,
        _ => return None,
    })
}

pub(crate) fn conversion_chain(
    backend: Backend,
    source: SourceKind,
    scale: Option<(u32, u32)>,
) -> Option<String> {
    let size = scale.map_or_else(String::new, |(w, h)| format!(":w={w}:h={h}"));
    Some(match (source, backend) {
        (SourceKind::DmaBuf, Backend::VulkanVideo) => {
            format!("scale_vulkan=format=nv12:out_range=limited{size}")
        }
        (SourceKind::DmaBuf, Backend::Vaapi) => {
            format!("scale_vaapi=format=nv12:out_color_matrix=bt709:out_range=limited{size}")
        }
        (SourceKind::DmaBuf, Backend::Qsv) => format!(
            "scale_vaapi=format=nv12:out_color_matrix=bt709:out_range=limited{size},\
             hwmap=derive_device=qsv,format=qsv"
        ),
        (SourceKind::D3D11, Backend::Qsv) => {
            format!("hwmap=derive_device=qsv,scale_qsv=format=nv12{size}")
        }
        (SourceKind::D3D11, Backend::VulkanVideo) => {
            format!("hwmap=derive_device=vulkan,scale_vulkan=format=nv12:out_range=limited{size}")
        }
        (SourceKind::D3D11, Backend::Nvenc | Backend::Amf) => match scale {
            Some((w, h)) => format!("scale_d3d11={w}:{h}:format=nv12"),
            None => String::new(),
        },
        _ => return None,
    })
}

pub(crate) fn filter_chain(
    backend: Backend,
    source: SourceKind,
    mode: ImportMode,
    scale: Option<(u32, u32)>,
) -> Option<String> {
    let conversion = conversion_chain(backend, source, scale)?;
    Some(match (mode, conversion.is_empty()) {
        (ImportMode::Zero, _) => conversion,
        (ImportMode::Download, false) => {
            let base = conversion
                .split(",hwmap=derive_device=qsv")
                .next()
                .unwrap_or(conversion.as_str());
            format!("{base},hwdownload,format=nv12")
        }
        (ImportMode::Download, true) => "hwdownload,format=bgra".to_owned(),
    })
}
