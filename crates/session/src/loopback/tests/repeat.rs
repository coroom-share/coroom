use std::thread;
use std::time::Duration;

use coroom_testkit::timing_assert;

use super::encode_harness::{EncodeHarness, cpu_frame};

#[test]
fn a_keyframe_request_on_a_still_screen_repeats_the_last_frame() {
    let harness = EncodeHarness::start(true, 10_000);
    for frame in 0..3 {
        harness.frames.send(cpu_frame(frame)).unwrap();
        thread::sleep(Duration::from_millis(10));
    }
    harness.wait_encoded(2, 1);
    harness.shared.request_keyframe();
    harness.wait_encoded(2, 2);
    let (_, encoded) = harness.stop();
    assert_eq!(
        encoded.last(),
        Some(&(2, true)),
        "the last one again, as a keyframe"
    );
    timing_assert!(encoded.len() == 4, "the thread batched frames: {encoded:?}");
}

#[cfg(unix)]
#[test]
fn a_keyframe_request_on_a_still_dmabuf_screen_repeats_the_last_frame() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    use coroom_capture::{CapturedFrame, DmaBufFrame, DmaBufPlane, FramePixels};

    use super::encode_harness::wait_until;
    let released = Arc::new(AtomicU32::new(0));
    struct Release(Arc<AtomicU32>);
    impl Drop for Release {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    let dmabuf_frame = |frame_id| CapturedFrame {
        pixels: FramePixels::DmaBuf(Arc::new(DmaBufFrame {
            planes: vec![DmaBufPlane {
                fd: std::fs::File::open("/dev/null").unwrap().into(),
                offset: 0,
                stride: 16,
            }],
            modifier: 0,
            fourcc: coroom_codec::gpu::DRM_FORMAT_XRGB8888,
            width: 4,
            height: 4,
            release: Some(Arc::new(Release(Arc::clone(&released)))),
        })),
        ..cpu_frame(frame_id)
    };
    let harness = EncodeHarness::start(true, 10_000);
    for frame in 0..3 {
        harness.frames.send(dmabuf_frame(frame)).unwrap();
        thread::sleep(Duration::from_millis(10));
    }
    harness.wait_encoded(2, 1);
    wait_until("the previous buffers returned", || {
        released.load(Ordering::SeqCst) >= 2
    });
    assert_eq!(
        released.load(Ordering::SeqCst),
        2,
        "only the last one is kept"
    );
    harness.shared.request_keyframe();
    harness.wait_encoded(2, 2);
    let (_, encoded) = harness.stop();
    assert_eq!(
        encoded.last(),
        Some(&(2, true)),
        "the last one again, as a keyframe"
    );
    timing_assert!(encoded.len() == 4, "the thread batched frames: {encoded:?}");
    assert_eq!(released.load(Ordering::SeqCst), 3, "returned on stop");
}
