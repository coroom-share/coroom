use std::sync::{Arc, Mutex};

use crate::pipewire::PipeWireCapturer;
use crate::pipewire::capturer::zero_copy_disabled;
use crate::{Capturer, GpuFrames};

#[test]
fn the_token_sink_hears_only_what_changes() {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&heard);
    let mut capturer = PipeWireCapturer::with_restore_token("saved").reporting_token(Some(
        Box::new(move |token| sink.lock().unwrap().push(token)),
    ));
    capturer.adopt_token(false, Some("saved".to_owned()));
    assert!(heard.lock().unwrap().is_empty());
    capturer.adopt_token(false, Some("renewed".to_owned()));
    assert_eq!(capturer.restore_token(), Some("renewed"));
    capturer.adopt_token(true, Some("new".to_owned()));
    assert_eq!(capturer.restore_token(), Some("new"));
    capturer.adopt_token(true, None);
    assert_eq!(capturer.restore_token(), None);
    capturer.adopt_token(true, None);
    assert_eq!(
        *heard.lock().unwrap(),
        vec![
            Some("renewed".to_owned()),
            None,
            Some("new".to_owned()),
            None,
        ]
    );
}

#[test]
fn gpu_frames_need_modifiers() {
    let mut capturer = PipeWireCapturer::new();
    assert_eq!(capturer.set_gpu_frames(GpuFrames::D3D11), GpuFrames::Off);
    assert_eq!(
        capturer.set_gpu_frames(GpuFrames::DmaBuf {
            modifiers: Vec::new()
        }),
        GpuFrames::Off
    );
    let asked = GpuFrames::DmaBuf { modifiers: vec![0] };
    let expected = if zero_copy_disabled() {
        GpuFrames::Off
    } else {
        asked.clone()
    };
    assert_eq!(capturer.set_gpu_frames(asked), expected);
}
