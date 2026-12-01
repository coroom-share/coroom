#![cfg(all(feature = "wgc", target_os = "windows"))]

use std::time::Duration;

use coroom_capture::wgc::{WgcCapturer, support_status};
use coroom_capture::{Capturer, FramePixels};

fn assert_send<T: Send>() {}

#[test]
fn capturer_is_send() {
    assert_send::<WgcCapturer>();
}

#[test]
#[ignore = "needs a Windows desktop with a monitor"]
fn captures_the_primary_monitor() {
    if std::env::var_os("COROOM_REAL_CAPTURE").is_none() {
        eprintln!("NOTE: set COROOM_REAL_CAPTURE=1 for the real capture");
        return;
    }
    println!("{}", support_status().unwrap());
    let mut capturer = WgcCapturer::new();
    let targets = capturer.targets().unwrap();
    println!("monitors: {targets:?}");
    capturer.start(&targets[0]).unwrap();
    for _ in 0..10 {
        let frame = capturer
            .next_frame_timeout(Duration::from_secs(5))
            .unwrap()
            .expect("a frame within 5 s (move something on the screen)");
        let FramePixels::Bgra { data, stride } = &frame.pixels else {
            panic!("expected BGRA in CPU memory");
        };
        assert_eq!(data.len(), *stride as usize * frame.height as usize);
        assert_eq!(frame.cpu_copies, 1);
        println!(
            "frame {} of {}×{}, cursor {:?}",
            frame.frame_id, frame.width, frame.height, frame.cursor
        );
    }
    capturer.stop();
}
