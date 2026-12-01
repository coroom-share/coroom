use std::time::Instant;

use super::fake::{Fake, Mode};
use super::{open, slice, surface_frame};
use crate::mediacodec::decoder::PIPELINE_EVIDENCE;
use crate::mediacodec::decoder::pts::Pending;
use crate::mediacodec::surface::{OutputSurface, PresentOutcome, Release, SurfaceSlot};
use crate::{Decoder, DecoderBackend, PixelFormat, StreamHint};

#[test]
fn a_prompt_decoder_returns_each_frame_in_its_own_call() {
    let fake = Fake::new(Mode::Prompt);
    let slot = SurfaceSlot::new();
    slot.set(OutputSurface::fake(1));
    let mut decoder = open(&fake, &slot, None);
    assert_eq!(decoder.component(), "c2.example.hevc.decoder");
    assert_eq!(decoder.backend(), DecoderBackend::MediaCodec);
    assert_eq!(decoder.cpu_copies(), 0);
    for id in 0..3 {
        let frame = decoder
            .decode(&[slice(id, id == 0, 100)])
            .unwrap()
            .expect("image");
        assert_eq!(frame.frame_id, id);
        assert_eq!(frame.format, PixelFormat::Gpu);
        assert_eq!(frame.data.len(), 0);
        assert!(surface_frame(&frame).present().shown());
    }
    let state = fake.lock();
    assert_eq!(state.queued.len(), 3);
    assert_eq!(
        state.released,
        vec![
            (0, Release::Render),
            (1, Release::Render),
            (2, Release::Render)
        ]
    );
    assert_eq!(state.surfaces, vec![Some(OutputSurface::fake(1))]);
}

#[test]
fn a_decoder_that_holds_a_frame_is_detected_and_not_waited_for() {
    let fake = Fake::new(Mode::HoldsOne);
    let slot = SurfaceSlot::new();
    slot.set(OutputSurface::fake(1));
    let mut decoder = open(
        &fake,
        &slot,
        Some(StreamHint {
            width: 1280,
            height: 720,
            fps: 60,
        }),
    );
    assert!(decoder.decode(&[slice(0, true, 10)]).unwrap().is_none());
    for id in 1..=(PIPELINE_EVIDENCE as u64 + 1) {
        let frame = decoder.decode(&[slice(id, false, 10)]).unwrap().unwrap();
        assert_eq!(frame.frame_id, id - 1, "the previous one comes out");
    }
    assert!(decoder.wait.pipelined());
    fake.lock().waits.clear();
    decoder.decode(&[slice(10, false, 10)]).unwrap();
    assert!(
        fake.lock().waits.iter().all(|wait| wait.is_zero()),
        "{:?}",
        fake.lock().waits
    );
}

#[test]
fn older_and_dropped_frames_are_released_without_rendering() {
    let fake = Fake::new(Mode::Prompt);
    let slot = SurfaceSlot::new();
    slot.set(OutputSurface::fake(1));
    let mut decoder = open(&fake, &slot, None);
    let first = decoder.decode(&[slice(0, true, 10)]).unwrap().unwrap();
    let injected = decoder.last_pts.unwrap() + 1;
    decoder.last_pts = Some(injected);
    decoder.book.push(Pending {
        pts_us: injected,
        frame_id: 100,
        queued_at: Instant::now(),
        keyframe: false,
    });
    {
        let mut state = fake.lock();
        Fake::emit(&mut state, injected);
    }
    let newest = decoder.decode(&[slice(1, false, 10)]).unwrap().unwrap();
    assert_eq!(newest.frame_id, 1);
    drop(first);
    drop(newest);
    let state = fake.lock();
    assert_eq!(
        state.released,
        vec![
            (1, Release::Discard),
            (0, Release::Discard),
            (2, Release::Discard)
        ]
    );
}

#[test]
fn surface_changes_reach_the_codec_without_recreating_it() {
    let fake = Fake::new(Mode::Prompt);
    let slot = SurfaceSlot::new();
    let mut decoder = open(&fake, &slot, None);
    let hidden = decoder.decode(&[slice(0, true, 10)]).unwrap().unwrap();
    assert_eq!(surface_frame(&hidden).present(), PresentOutcome::Hidden);
    slot.set(OutputSurface::fake(7));
    let shown = decoder.decode(&[slice(1, false, 10)]).unwrap().unwrap();
    assert!(surface_frame(&shown).present().shown());
    slot.clear();
    let state = fake.lock();
    assert_eq!(
        state.surfaces,
        vec![None, Some(OutputSurface::fake(7)), None],
        "opened on the placeholder, then surface 7, then the placeholder"
    );
    assert_eq!(
        state.released,
        vec![(0, Release::Discard), (1, Release::Render)]
    );
}
