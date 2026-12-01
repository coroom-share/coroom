use pipewire::spa;
use spa::param::video::VideoFormat;
use spa::pod::Pod;
use spa::utils::Id;

use crate::CaptureOptions;
use crate::pipewire::cursor::bitmap_channels;
use crate::pipewire::format::delivery_cap;
use crate::pipewire::params::{buffer_params, format_params, has_modifier};
use crate::pipewire::pixels::{
    channel_order, copy_frame, copy_half_float, drm_fourcc, is_half_float,
};

#[test]
fn frames_are_copied_to_compact_bgra() {
    let row_a = [1, 2, 3, 0, 4, 5, 6, 0, 9, 9, 9, 9];
    let row_b = [7, 8, 9, 0, 10, 11, 12, 0, 9, 9, 9, 9];
    let src = [row_a, row_b].concat();
    let bgra = copy_frame(&src, 2, 2, 12, true).unwrap();
    assert_eq!(
        bgra,
        vec![3, 2, 1, 0, 6, 5, 4, 0, 9, 8, 7, 0, 12, 11, 10, 0]
    );
    let same = copy_frame(&src, 2, 2, 12, false).unwrap();
    assert_eq!(&same[..8], &src[..8]);
    assert!(copy_frame(&src[..10], 2, 2, 12, false).is_none());
    assert_eq!(channel_order(VideoFormat::BGRx), Some(false));
    assert_eq!(channel_order(VideoFormat::RGBA), Some(true));
    assert_eq!(channel_order(VideoFormat::I420), None);
    assert_eq!(
        bitmap_channels(VideoFormat::RGBA),
        Some(([0, 1, 2], Some(3)))
    );
    assert_eq!(bitmap_channels(VideoFormat::BGRx), Some(([2, 1, 0], None)));
    assert_eq!(bitmap_channels(VideoFormat::I420), None);
}

#[test]
fn the_parameters_serialize() {
    let shm = format_params(None, CaptureOptions::default()).unwrap();
    assert_eq!(shm.len(), 1, "shared memory only");
    let hdr = CaptureOptions {
        max_fps: 120,
        hdr: true,
        max_size: None,
    };
    let params = format_params(Some(&[0]), hdr).unwrap();
    assert_eq!(
        params.len(),
        2,
        "RGBA_F16 and the 8-bit ones, without DMA-BUF"
    );
    let object = Pod::from_bytes(&params[0]).unwrap().as_object().unwrap();
    assert!(
        object
            .find_prop(Id(spa::sys::SPA_FORMAT_VIDEO_maxFramerate))
            .is_some()
    );
    assert!(is_half_float(VideoFormat::RGBA_F16));
    assert_eq!(
        copy_half_float(&[7u8; 40], 2, 2, 20).map(|d| d.len()),
        Some(32)
    );
    let pod = Pod::from_bytes(&shm[0]).unwrap();
    assert!(!has_modifier(pod));
    for dmabuf in [false, true] {
        let (buffers, meta, header) = buffer_params(dmabuf).unwrap();
        assert!(Pod::from_bytes(&buffers).is_some());
        assert!(Pod::from_bytes(&meta).is_some());
        assert!(Pod::from_bytes(&header).is_some());
    }
}

#[test]
fn the_compositor_is_asked_for_more_than_the_cadence() {
    assert_eq!(delivery_cap(30), 240);
    assert_eq!(delivery_cap(60), 240);
    assert_eq!(delivery_cap(120), 480);
    assert_eq!(delivery_cap(500), 1000);
}

#[test]
fn dmabuf_formats_carry_mandatory_unfixated_modifiers() {
    let modifiers = [0x0100_0000_0000_0002u64, 0];
    let params = format_params(Some(&modifiers), CaptureOptions::default()).unwrap();
    assert_eq!(
        params.len(),
        2,
        "DMA-BUF first and shared memory as fallback"
    );
    let pod = Pod::from_bytes(&params[0]).unwrap();
    assert!(has_modifier(pod));
    let object = pod.as_object().unwrap();
    let prop = object
        .find_prop(Id(spa::sys::SPA_FORMAT_VIDEO_modifier))
        .expect("modifier property");
    let flags = prop.flags();
    assert!(flags.contains(spa::pod::PodPropFlags::MANDATORY));
    assert!(flags.contains(spa::pod::PodPropFlags::DONT_FIXATE));
    assert!(!has_modifier(Pod::from_bytes(&params[1]).unwrap()));
    assert_eq!(
        format_params(Some(&[]), CaptureOptions::default())
            .unwrap()
            .len(),
        1
    );
    assert_eq!(drm_fourcc(VideoFormat::BGRx), Some(0x3432_5258));
    assert_eq!(drm_fourcc(VideoFormat::I420), None);
}

#[test]
fn shared_memory_only_params_carry_no_modifier() {
    let params = format_params(None, CaptureOptions::default()).unwrap();
    assert_eq!(params.len(), 1);
    assert!(
        !has_modifier(Pod::from_bytes(&params[0]).unwrap()),
        "shared memory only"
    );
}
