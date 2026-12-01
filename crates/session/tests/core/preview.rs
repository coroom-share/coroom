use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use coroom_session::codec::gpu::{GpuImage, OpaqueImage};
use coroom_session::codec::{PixelFormat, RawFrame};
use coroom_session::preview::{PREVIEW_PERIOD, PreviewTap, downscale_bgra};

#[test]
fn a_hidden_preview_asks_for_nothing() {
    let tap = PreviewTap::new(Box::new(|_| {}));
    let frame = RawFrame::cpu(1, (2, 2), PixelFormat::Bgra, 8, vec![0; 16]);
    assert!(tap.wants(&frame));
    tap.set_enabled(false);
    let later = RawFrame::cpu(2, (2, 2), PixelFormat::Bgra, 8, vec![0; 16]);
    assert!(!tap.wants(&later), "hidden: the period is not even checked");
    tap.set_enabled(true);
    std::thread::sleep(PREVIEW_PERIOD + Duration::from_millis(5));
    assert!(tap.wants(&later), "visible again");
}

#[test]
fn downscaling_keeps_the_aspect_ratio_and_averages() {
    let (w, h) = (8u32, 4u32);
    let mut data = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in w / 2..w {
            let at = ((y * w + x) * 4) as usize;
            data[at..at + 4].copy_from_slice(&[255, 255, 255, 255]);
        }
    }
    let small = downscale_bgra(&data, w * 4, (w, h), 4, 7).expect("downscaled");
    assert_eq!((small.width, small.height, small.frame_id), (4, 2, 7));
    assert_eq!(small.data[0], 0, "black on the left");
    assert_eq!(small.data[(3 * 4) as usize], 255, "white on the right");
    let same = downscale_bgra(&data, w * 4, (w, h), 480, 1).expect("same size");
    assert_eq!((same.width, same.height), (8, 4));
    assert!(downscale_bgra(&data[..10], w * 4, (w, h), 4, 1).is_none());
}

#[test]
fn gpu_frames_are_reported_once_and_never_rendered() {
    let seen = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&seen);
    let tap = PreviewTap::with(
        Duration::ZERO,
        64,
        Box::new(move |frame| {
            assert!(frame.is_none());
            counter.fetch_add(1, Ordering::SeqCst);
        }),
    );
    let image = GpuImage::Opaque(Arc::new(OpaqueImage {
        kind: "x".into(),
        keepalive: Arc::new(()),
    }));
    let frame = RawFrame::gpu(1, (16, 8), image);
    assert!(!tap.wants(&frame));
    assert!(!tap.wants(&frame));
    assert_eq!(seen.load(Ordering::SeqCst), 1, "reports once");
}
