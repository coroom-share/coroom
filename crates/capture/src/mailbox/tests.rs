use std::time::{Duration, Instant};

use super::Mailbox;
use crate::{CaptureError, CapturedFrame, CursorState, CursorUpdate, FramePixels};

fn frame(frame_id: u64) -> CapturedFrame {
    CapturedFrame {
        frame_id,
        width: 1,
        height: 1,
        captured_at: Instant::now(),
        cursor: None,
        cursor_shape: None,
        pixels: FramePixels::Bgra {
            data: vec![0; 4],
            stride: 4,
        },
        cpu_copies: 0,
    }
}

fn update(x: i32) -> CursorUpdate {
    CursorUpdate {
        cursor: CursorState {
            x,
            y: 0,
            visible: true,
            shape_id: 0,
        },
        shape: None,
    }
}

#[test]
fn a_new_cadence_is_taken_once() {
    let mailbox = Mailbox::default();
    assert_eq!(mailbox.take_max_fps(), None);
    mailbox.set_max_fps(0);
    assert_eq!(mailbox.take_max_fps(), Some(1), "at least 1");
    mailbox.set_max_fps(30);
    mailbox.set_max_fps(60);
    assert_eq!(mailbox.take_max_fps(), Some(60), "the last one wins");
    assert_eq!(mailbox.take_max_fps(), None);
}

#[test]
fn shared_memory_once_requested_stays_requested() {
    let mailbox = Mailbox::default();
    assert!(!mailbox.shm_only());
    mailbox.request_shm();
    assert!(mailbox.shm_only());
    assert!(
        mailbox.shm_only(),
        "not consumed: holds for the whole capture"
    );
}

#[test]
fn the_newest_frame_wins_and_errors_stick() {
    let mailbox = Mailbox::default();
    assert_eq!(mailbox.take(Some(Duration::from_millis(5))), Ok(None));
    mailbox.put(frame(1));
    mailbox.put(frame(2));
    let taken = mailbox.take(Some(Duration::ZERO)).unwrap().unwrap();
    assert_eq!(taken.frame_id, 2);
    mailbox.fail(CaptureError::TargetLost);
    assert_eq!(mailbox.take(None), Err(CaptureError::TargetLost));
}

#[test]
fn a_cursor_update_without_an_image_ends_the_wait_and_is_taken_once() {
    let mailbox = Mailbox::default();
    mailbox.put_cursor(update(1));
    mailbox.put_cursor(update(2));
    let started = Instant::now();
    let frame = mailbox.take(Some(Duration::from_secs(5)));
    assert!(matches!(frame, Ok(None)));
    assert!(started.elapsed() < Duration::from_secs(1));
    assert_eq!(mailbox.take_cursor(), Some(update(2)));
    assert_eq!(mailbox.take_cursor(), None);
}
