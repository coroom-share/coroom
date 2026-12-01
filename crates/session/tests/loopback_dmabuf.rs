#![cfg(unix)]

use std::os::fd::{AsRawFd, OwnedFd};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use coroom_session::capture::{CapturedFrame, DmaBufFrame, DmaBufPlane, FramePixels};
use coroom_session::codec::{GpuImage, PixelFormat};
use coroom_session::loopback::to_raw_frame;

struct Release(Arc<AtomicBool>);

impl Drop for Release {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

#[test]
fn dmabuf_frames_move_into_the_encoder_input() {
    let fd: OwnedFd = std::fs::File::open("/dev/null").unwrap().into();
    let raw_fd = fd.as_raw_fd();
    let released = Arc::new(AtomicBool::new(false));
    let frame = CapturedFrame {
        frame_id: 9,
        width: 101,
        height: 50,
        captured_at: Instant::now(),
        cursor: None,
        cursor_shape: None,
        pixels: FramePixels::DmaBuf(Arc::new(DmaBufFrame {
            planes: vec![DmaBufPlane {
                fd,
                offset: 0,
                stride: 512,
            }],
            modifier: 3,
            fourcc: 0x3432_5258,
            width: 101,
            height: 50,
            release: Some(Arc::new(Release(Arc::clone(&released)))),
        })),
        cpu_copies: 0,
    };
    let raw = to_raw_frame(frame);
    assert_eq!(
        (raw.width, raw.height, raw.format),
        (100, 50, PixelFormat::Gpu)
    );
    assert!(raw.data.is_empty());
    let Some(GpuImage::DmaBuf(image)) = &raw.gpu else {
        panic!("expected a DMA-BUF");
    };
    assert_eq!(
        image.planes[0].fd.as_raw_fd(),
        raw_fd,
        "the descriptor is moved"
    );
    assert_eq!((image.modifier, image.width), (3, 100));
    assert!(!released.load(Ordering::SeqCst));
    drop(raw);
    assert!(
        released.load(Ordering::SeqCst),
        "the buffer comes back when the image is dropped"
    );
}
