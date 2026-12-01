use coroom_capture::{
    CaptureError, CaptureOptions, CaptureTarget, CapturedFrame, Capturer, GpuFrames,
};

struct NullCapturer;

impl Capturer for NullCapturer {
    fn targets(&self) -> Result<Vec<CaptureTarget>, CaptureError> {
        Ok(Vec::new())
    }

    fn start(&mut self, _target: &CaptureTarget) -> Result<(), CaptureError> {
        Err(CaptureError::Unsupported("test".into()))
    }

    fn next_frame(&mut self) -> Result<CapturedFrame, CaptureError> {
        Err(CaptureError::TargetLost)
    }

    fn stop(&mut self) {}
}

fn assert_send<T: Send + ?Sized>() {}

#[test]
fn capturer_is_send_and_object_safe() {
    assert_send::<dyn Capturer>();
    let mut capturer: Box<dyn Capturer> = Box::new(NullCapturer);
    assert_eq!(capturer.targets(), Ok(Vec::new()));
    assert_eq!(capturer.next_frame(), Err(CaptureError::TargetLost));
    assert_eq!(capturer.set_gpu_frames(GpuFrames::D3D11), GpuFrames::Off);
    let asked = CaptureOptions {
        max_fps: 120,
        hdr: true,
        max_size: None,
    };
    assert_eq!(
        capturer.set_options(asked),
        CaptureOptions {
            max_fps: 120,
            hdr: false,
            max_size: None,
        },
        "no HDR by default"
    );
    capturer.stop();
}

#[cfg(unix)]
#[test]
fn dmabuf_frames_compare_by_descriptor() {
    use std::sync::Arc;

    use coroom_capture::{DmaBufFrame, DmaBufPlane, FramePixels};

    let fd =
        |path: &str| -> std::os::fd::OwnedFd { std::fs::File::open(path).expect("file").into() };
    let frame = |fd| DmaBufFrame {
        planes: vec![DmaBufPlane {
            fd,
            offset: 0,
            stride: 64,
        }],
        modifier: 0,
        fourcc: 0x3432_5258,
        width: 16,
        height: 16,
        release: None,
    };
    let a = Arc::new(frame(fd("/dev/null")));
    let b = Arc::new(frame(fd("/dev/null")));
    assert_eq!(
        FramePixels::DmaBuf(Arc::clone(&a)),
        FramePixels::DmaBuf(Arc::clone(&a))
    );
    assert_ne!(
        FramePixels::DmaBuf(a),
        FramePixels::DmaBuf(b),
        "another descriptor"
    );
    assert!(
        !FramePixels::Bgra {
            data: Vec::new(),
            stride: 0
        }
        .is_gpu()
    );
}
