#![cfg(all(feature = "pipewire", target_os = "linux"))]

use std::time::Duration;

use coroom_capture::pipewire::{PipeWireCapturer, TARGET_NAME, portal_status};
use coroom_capture::{CaptureTarget, Capturer, FramePixels};

fn assert_send<T: Send>() {}

#[test]
fn capturer_is_send_and_offers_the_portal_target() {
    assert_send::<PipeWireCapturer>();
    let capturer = PipeWireCapturer::with_restore_token("test-token");
    assert_eq!(capturer.restore_token(), Some("test-token"));
    assert_eq!(
        capturer.targets().unwrap(),
        vec![CaptureTarget::Monitor {
            id: 0,
            name: TARGET_NAME.into()
        }]
    );
}

#[test]
#[ignore = "needs a desktop with a ScreenCast portal and the user's permission"]
fn captures_real_frames_through_the_portal() {
    if std::env::var_os("COROOM_REAL_CAPTURE").is_none() {
        eprintln!("NOTICE: set COROOM_REAL_CAPTURE=1 for the real capture");
        return;
    }
    println!("{}", portal_status().unwrap());
    let mut capturer = PipeWireCapturer::new();
    let target = capturer.targets().unwrap().remove(0);
    capturer.start(&target).unwrap();
    for _ in 0..10 {
        let frame = capturer
            .next_frame_timeout(Duration::from_secs(5))
            .unwrap()
            .expect("a frame within 5 s (move something on the screen)");
        match &frame.pixels {
            FramePixels::Bgra { data, stride } | FramePixels::Rgba16F { data, stride } => {
                assert_eq!(data.len(), *stride as usize * frame.height as usize);
            }
            FramePixels::DmaBuf(dmabuf) => println!("DMA-BUF {dmabuf:?}"),
        }
        println!(
            "frame {} of {}×{}, cursor {:?}",
            frame.frame_id, frame.width, frame.height, frame.cursor
        );
    }
    capturer.stop();
    println!("restore token: {:?}", capturer.restore_token());
}
