use super::fake::{Fake, Mode};
use super::{open, slice, surface_frame};
use crate::mediacodec::info::KEY_MAX_INPUT_SIZE;
use crate::mediacodec::surface::{OutputSurface, PresentOutcome, SurfaceSlot};
use crate::{CodecError, Decoder};

#[test]
fn frames_from_before_a_flush_never_touch_the_codec() {
    let fake = Fake::new(Mode::Prompt);
    let slot = SurfaceSlot::new();
    slot.set(OutputSurface::fake(1));
    let mut decoder = open(&fake, &slot, None);
    let stale = decoder.decode(&[slice(0, true, 10)]).unwrap().unwrap();
    decoder.reset();
    assert_eq!(fake.lock().flushes, 1);
    assert_eq!(surface_frame(&stale).present(), PresentOutcome::Stale);
    drop(decoder);
    let state = fake.lock();
    assert!(state.released.is_empty(), "{:?}", state.released);
}

#[test]
fn codec_errors_surface_and_reset_recovers() {
    let fake = Fake::new(Mode::Prompt);
    let slot = SurfaceSlot::new();
    slot.set(OutputSurface::fake(1));
    let mut decoder = open(&fake, &slot, None);
    {
        let mut state = fake.lock();
        state.fail_dequeue = true;
        state.fail_flush = true;
    }
    assert!(matches!(
        decoder.decode(&[slice(0, true, 10)]),
        Err(CodecError::Backend(_))
    ));
    decoder.reset();
    assert_eq!(fake.lock().reconfigures.len(), 1);
    assert!(decoder.decode(&[slice(1, true, 10)]).unwrap().is_some());
}

#[test]
fn an_access_unit_too_large_grows_the_input_buffer() {
    let fake = Fake::new(Mode::Prompt);
    let slot = SurfaceSlot::new();
    slot.set(OutputSurface::fake(1));
    let mut decoder = open(&fake, &slot, None);
    let big = [slice(0, true, 600), slice(0, true, 600)];
    assert!(decoder.decode(&big).is_err());
    decoder.reset();
    let params = fake
        .lock()
        .reconfigures
        .last()
        .cloned()
        .expect("reconfigures");
    assert_eq!(params.i32(KEY_MAX_INPUT_SIZE), Some(2048));
    assert!(decoder.decode(&big).unwrap().is_some());
    assert_eq!(fake.lock().queued.last().map(|q| q.1), Some(1200));
}

#[test]
fn empty_input_gives_no_frame() {
    let fake = Fake::new(Mode::Prompt);
    let slot = SurfaceSlot::new();
    let mut decoder = open(&fake, &slot, None);
    assert_eq!(decoder.decode(&[]), Ok(None));
    assert_eq!(decoder.decode(&[slice(0, true, 0)]), Ok(None));
    assert!(fake.lock().queued.is_empty());
}
