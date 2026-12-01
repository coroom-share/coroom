#[cfg(unix)]
mod drm;

use rsmpeg::ffi;

use super::cache::MappedCache;
use super::chain::{filter_chain, pix_fmt_for_fourcc};
use super::{ImportMode, SourceKind};
use crate::Backend;

#[test]
fn mapped_cache_evicts_idle_and_least_recent_entries() {
    let mut cache: MappedCache<u32, &str> = MappedCache::new(3, 4);
    cache.tick();
    cache.insert(1, "one");
    cache.tick();
    cache.insert(2, "two");
    assert_eq!(cache.get(&1), Some(&"one"), "hit by identity");
    assert_eq!(cache.get(&9), None);
    cache.tick();
    cache.insert(3, "three");
    cache.get(&1);
    cache.tick();
    cache.insert(4, "four");
    assert_eq!(cache.len(), 3);
    assert_eq!(cache.get(&2), None);
    assert!(cache.get(&1).is_some() && cache.get(&3).is_some());
    for _ in 0..5 {
        cache.tick();
        cache.get(&1);
        cache.get(&3);
    }
    assert_eq!(cache.len(), 2);
    assert_eq!(cache.get(&4), None);
    for _ in 0..5 {
        cache.tick();
    }
    assert_eq!(cache.len(), 0);
}

#[test]
fn every_import_path_has_its_chain() {
    assert_eq!(
        filter_chain(
            Backend::VulkanVideo,
            SourceKind::DmaBuf,
            ImportMode::Zero,
            None
        )
        .as_deref(),
        Some("scale_vulkan=format=nv12:out_range=limited")
    );
    assert_eq!(
        filter_chain(Backend::Qsv, SourceKind::DmaBuf, ImportMode::Download, None).as_deref(),
        Some(
            "scale_vaapi=format=nv12:out_color_matrix=bt709:out_range=limited,hwdownload,\
             format=nv12"
        )
    );
    assert_eq!(
        filter_chain(Backend::Nvenc, SourceKind::D3D11, ImportMode::Zero, None).as_deref(),
        Some("")
    );
    assert_eq!(
        filter_chain(Backend::Nvenc, SourceKind::DmaBuf, ImportMode::Zero, None),
        None,
        "FFmpeg 8.1 does not import DMA-BUF into NVENC"
    );
    assert_eq!(
        filter_chain(Backend::Software, SourceKind::D3D11, ImportMode::Zero, None),
        None
    );
    assert_eq!(
        pix_fmt_for_fourcc(crate::gpu::DRM_FORMAT_XRGB8888),
        Some(ffi::AV_PIX_FMT_BGR0)
    );
    assert_eq!(pix_fmt_for_fourcc(0), None);
}

#[test]
fn the_conversion_filter_scales_only_when_the_frame_exceeds_the_cap() {
    let scaled = |backend, source, mode| filter_chain(backend, source, mode, Some((1920, 1080)));
    assert_eq!(
        scaled(Backend::VulkanVideo, SourceKind::DmaBuf, ImportMode::Zero).as_deref(),
        Some("scale_vulkan=format=nv12:out_range=limited:w=1920:h=1080")
    );
    assert_eq!(
        scaled(Backend::Vaapi, SourceKind::DmaBuf, ImportMode::Zero).as_deref(),
        Some("scale_vaapi=format=nv12:out_color_matrix=bt709:out_range=limited:w=1920:h=1080")
    );
    assert_eq!(
        scaled(Backend::Qsv, SourceKind::DmaBuf, ImportMode::Zero).as_deref(),
        Some(
            "scale_vaapi=format=nv12:out_color_matrix=bt709:out_range=limited:w=1920:h=1080,\
             hwmap=derive_device=qsv,format=qsv"
        )
    );
    assert_eq!(
        scaled(Backend::Qsv, SourceKind::DmaBuf, ImportMode::Download).as_deref(),
        Some(
            "scale_vaapi=format=nv12:out_color_matrix=bt709:out_range=limited:w=1920:h=1080,\
             hwdownload,format=nv12"
        ),
        "the fallback downloads already scaled"
    );
    assert_eq!(
        scaled(Backend::Qsv, SourceKind::D3D11, ImportMode::Zero).as_deref(),
        Some("hwmap=derive_device=qsv,scale_qsv=format=nv12:w=1920:h=1080")
    );
    assert_eq!(
        scaled(Backend::Nvenc, SourceKind::D3D11, ImportMode::Zero).as_deref(),
        Some("scale_d3d11=1920:1080:format=nv12"),
        "NVENC and AMF filter only when scaling; `format` is mandatory in scale_d3d11"
    );
    assert_eq!(
        scaled(Backend::Amf, SourceKind::D3D11, ImportMode::Download).as_deref(),
        Some("scale_d3d11=1920:1080:format=nv12,hwdownload,format=nv12")
    );
    for backend in Backend::ALL {
        for source in [SourceKind::DmaBuf, SourceKind::D3D11] {
            for mode in [ImportMode::Zero, ImportMode::Download] {
                if let Some(chain) = filter_chain(backend, source, mode, None) {
                    assert!(
                        !chain.contains("w="),
                        "{backend} {source:?} {mode:?}: {chain}"
                    );
                    assert!(!chain.contains("scale_d3d11"), "{chain}");
                }
                if let Some(chain) = filter_chain(backend, source, mode, Some((1280, 720))) {
                    assert!(
                        chain.contains("w=1280:h=720")
                            || chain.contains("scale_d3d11=1280:720:format=nv12"),
                        "{backend} {source:?} {mode:?}: {chain}"
                    );
                }
            }
        }
    }
}

#[test]
fn the_conversion_filters_exist() {
    assert!(crate::ffmpeg::filter::exists(c"scale"));
    assert!(!crate::ffmpeg::filter::exists(c"scale_coroom_missing"));
    let mut names = vec![
        "scale_vulkan",
        "scale_vaapi",
        "hwmap",
        "hwdownload",
        "format",
    ];
    if cfg!(windows) {
        names.push("scale_qsv");
        names.push("scale_d3d11");
    }
    for name in names {
        let name = std::ffi::CString::new(name).unwrap_or_default();
        let found = unsafe { !ffi::avfilter_get_by_name(name.as_ptr()).is_null() };
        assert!(found, "missing filter {name:?}");
    }
}
