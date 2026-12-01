use std::time::Instant;

use super::*;

#[derive(Default)]
struct Recorder {
    seen: Mutex<Vec<Option<u64>>>,
    released: Mutex<Vec<(usize, u64, Release)>>,
}

impl SurfaceUser for Recorder {
    fn surface_changed(&self, surface: Option<&OutputSurface>) {
        self.seen.lock().unwrap().push(surface.map(|s| s.id));
    }
}

impl OutputOwner for Recorder {
    fn release(&self, index: usize, generation: u64, how: Release) -> PresentOutcome {
        self.released.lock().unwrap().push((index, generation, how));
        PresentOutcome::Shown
    }
}

#[test]
fn the_slot_tells_its_users_once_per_change() {
    let slot = SurfaceSlot::new();
    assert!(!slot.is_visible() && slot.surface().is_none());
    let recorder = Arc::new(Recorder::default());
    let user: Arc<dyn SurfaceUser> = recorder.clone();
    let configured: Result<Option<u64>, ()> =
        slot.attach_with(|surface| Ok((surface.map(|s| s.id), Arc::clone(&user))));
    assert_eq!(configured, Ok(None));
    slot.set(OutputSurface::fake(1));
    assert!(slot.is_visible());
    slot.set(OutputSurface::fake(1));
    slot.set(OutputSurface::fake(2));
    slot.clear();
    assert!(!slot.is_visible());
    slot.clear();
    assert_eq!(*recorder.seen.lock().unwrap(), vec![Some(1), Some(2), None]);
    drop(user);
    drop(recorder);
    slot.set(OutputSurface::fake(3));
    assert_eq!(slot.with_surface(|s| s.map(|s| s.id)), Some(3));
    assert!(slot.same(&slot.clone()) && !slot.same(&SurfaceSlot::new()));
}

#[test]
fn a_frame_is_released_exactly_once() {
    let owner = Arc::new(Recorder::default());
    let frame = SurfaceFrame::new(owner.clone(), 3, 7, (1920, 1080), 42, Instant::now());
    assert!(frame.present().shown());
    assert_eq!(frame.present(), PresentOutcome::Stale, "already released");
    drop(frame);
    let dropped = SurfaceFrame::new(owner.clone(), 4, 7, (1920, 1080), 43, Instant::now());
    drop(dropped);
    let at = SurfaceFrame::new(owner.clone(), 5, 7, (1920, 1080), 44, Instant::now());
    at.present_at(1_000);
    drop(at);
    assert_eq!(
        *owner.released.lock().unwrap(),
        vec![
            (3, 7, Release::Render),
            (4, 7, Release::Discard),
            (5, 7, Release::RenderAt(1_000))
        ]
    );
}
