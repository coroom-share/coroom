use crate::pipewire::CURSOR_BITMAP_SIDE;
use crate::pipewire::cursor::{cursor_state, shape_from_pixels};
use crate::pipewire::params::cursor_meta_size;
use crate::{CURSOR_MAX_SIDE, CursorShape};

fn bitmap(alpha: [u8; 4], red: u8) -> Vec<u8> {
    alpha.iter().flat_map(|a| [red, 0, 0, *a]).collect()
}

fn shape(alpha: [u8; 4], red: u8) -> Option<CursorShape> {
    shape_from_pixels((2, 2), 8, &bitmap(alpha, red), ([0, 1, 2], Some(3)), (0, 0))
}

#[test]
fn cursor_shapes_are_told_apart_by_their_image() {
    let arrow = shape([255; 4], 10).expect("shape");
    let hand = shape([255; 4], 20).expect("shape");
    assert_ne!(arrow.shape_id, hand.shape_id);
    assert_eq!(arrow.shape_id, shape([255; 4], 10).expect("shape").shape_id);
    assert_ne!(arrow.shape_id, 0);
    let moved = shape_from_pixels(
        (2, 2),
        8,
        &bitmap([255; 4], 10),
        ([0, 1, 2], Some(3)),
        (1, 1),
    )
    .expect("shape");
    assert_ne!(arrow.shape_id, moved.shape_id);
}

#[test]
fn empty_or_transparent_cursors_are_hidden() {
    assert!(!shape([0; 4], 10).expect("shape").is_visible());
    assert!(shape([0, 0, 0, 1], 10).expect("shape").is_visible());
    assert!(shape_from_pixels((0, 0), 0, &[], ([0, 1, 2], Some(3)), (0, 0)).is_none());
}

#[test]
fn the_cursor_state_follows_the_metadata() {
    let mut at = None;
    assert_eq!(
        cursor_state(None, false, Some(7), &mut at),
        None,
        "no position yet"
    );
    let shown = cursor_state(Some((10, 20)), false, Some(7), &mut at).expect("cursor");
    assert!(shown.visible);
    assert_eq!((shown.x, shown.y, shown.shape_id), (10, 20, 7));
    let away = cursor_state(None, false, Some(7), &mut at).expect("cursor");
    assert!(!away.visible);
    assert_eq!((away.x, away.y), (10, 20));
    assert!(
        !cursor_state(Some((30, 40)), true, Some(7), &mut at)
            .expect("cursor")
            .visible
    );
    assert_eq!(at, Some((30, 40)));
}

#[test]
fn the_cursor_metadata_accepts_shapes_up_to_the_largest_side_sent() {
    let small = cursor_meta_size(CURSOR_BITMAP_SIDE);
    let largest = cursor_meta_size(CURSOR_MAX_SIDE as usize);
    assert!(cursor_meta_size(1) < small);
    assert!(small < largest);
    let pixels = (CURSOR_MAX_SIDE * CURSOR_MAX_SIDE * 4) as i32;
    assert!(largest > pixels);
}
