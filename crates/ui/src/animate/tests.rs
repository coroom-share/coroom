use std::cell::Cell;
use std::time::Duration;

use iced_core::Rectangle;

use super::count::CountState;
use super::segments::thumb_bounds;
use super::shake::{SHAKE_DISTANCE, shake_offset};
use crate::motion::{Instant, Motion};

fn rect(x: f32, width: f32) -> Rectangle {
    Rectangle {
        x,
        y: 0.0,
        width,
        height: 20.0,
    }
}

#[test]
fn thumb_slides_between_segments_and_takes_their_width() {
    let segments = [rect(0.0, 40.0), rect(42.0, 80.0), rect(124.0, 60.0)];
    assert_eq!(thumb_bounds(&segments, 1.0), Some(segments[1]));
    let halfway = thumb_bounds(&segments, 0.5).unwrap();
    assert_eq!(halfway.x, 21.0);
    assert_eq!(halfway.width, 60.0);
    assert_eq!(thumb_bounds(&segments, 7.0), Some(segments[2]));
    assert_eq!(thumb_bounds(&segments, -1.0), Some(segments[0]));
    assert_eq!(thumb_bounds(&[], 0.0), None);
}

#[test]
fn a_count_goes_from_the_old_value_to_the_new_one_and_stops_there() {
    let start = Instant::now();
    let state = |motion: Motion, after_ms: u64| CountState {
        from: 10.0,
        to: 50.0,
        since: Some(start),
        now: Some(start + Duration::from_millis(after_ms)),
        motion: Cell::new(motion),
    };
    assert_eq!(state(Motion::FULL, 0).shown(), 10.0);
    let halfway = state(Motion::FULL, 150).shown();
    assert!(halfway > 10.0 && halfway < 50.0, "{halfway}");
    assert_eq!(state(Motion::FULL, 300).shown(), 50.0);
    assert_eq!(state(Motion::OFF, 0).shown(), 50.0);
}

#[test]
fn shake_swings_three_times_and_settles_in_place() {
    assert_eq!(shake_offset(0.0), 0.0);
    assert_eq!(shake_offset(1.0), 0.0);
    let samples: Vec<f32> = (0..240).map(|ms| shake_offset(ms as f32 / 240.0)).collect();
    assert!(
        samples
            .iter()
            .all(|x| x.abs() <= SHAKE_DISTANCE && x.fract() == 0.0)
    );
    let mut swings = 0;
    let mut side = 0.0_f32;
    for x in samples.into_iter().filter(|x| *x != 0.0) {
        if x.signum() != side {
            side = x.signum();
            swings += 1;
        }
    }
    assert_eq!(swings, 6);
}
