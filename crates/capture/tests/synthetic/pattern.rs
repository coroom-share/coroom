use std::sync::Arc;

use coroom_capture::Capturer;
use coroom_capture::synthetic::{CURSOR_SHAPE_ID, CURSOR_SIDE, SyntheticCapturer, cursor_shape};

fn pixel(data: &[u8], width: u32, x: usize, y: usize) -> [u8; 4] {
    let at = (y * width as usize + x) * 4;
    [data[at], data[at + 1], data[at + 2], data[at + 3]]
}

#[test]
fn the_whole_frame_moves() {
    let capturer = SyntheticCapturer::new(256, 128, 60);
    let (a, _) = capturer.render(10);
    let (b, _) = capturer.render(11);
    let stride = 256 * 4;
    let changed_rows = a
        .chunks_exact(stride)
        .zip(b.chunks_exact(stride))
        .filter(|(x, y)| x != y)
        .count();
    assert_eq!(changed_rows, 128);
}

#[test]
fn counter_bars_encode_the_frame_id() {
    let capturer = SyntheticCapturer::new(640, 360, 60);
    let id = 0b1011u64;
    let (data, cursor) = capturer.render(id);
    let bar_w = 640 / 64;
    let bit = |b: usize| pixel(&data, 640, b * bar_w, 2) == [255, 255, 255, 255];
    let read: u64 = (0..32).fold(0, |acc, b| (acc << 1) | u64::from(bit(b)));
    assert_eq!(read, id);
    assert!(cursor.visible);
    assert!((0..640).contains(&cursor.x) && (0..360).contains(&cursor.y));
    let (_, next) = capturer.render(id + 1);
    assert_ne!((cursor.x, cursor.y), (next.x, next.y), "the cursor moves");
    assert_eq!(cursor.shape_id, CURSOR_SHAPE_ID);
}

#[test]
fn frames_carry_a_small_fixed_cursor_shape() {
    let shape = cursor_shape();
    assert!(shape.is_valid());
    assert_eq!((shape.hotspot_x, shape.hotspot_y), (0, 0));
    assert_eq!(&shape.rgba[..4], &[0, 0, 0, 255]);
    assert_eq!(shape.rgba[(CURSOR_SIDE as usize - 1) * 4 + 3], 0);
    let inner = (6 * CURSOR_SIDE as usize + 3) * 4;
    assert_eq!(&shape.rgba[inner..inner + 4], &[255, 255, 255, 255]);
    let mut capturer = SyntheticCapturer::new(64, 64, 100);
    let target = capturer.targets().unwrap().remove(0);
    capturer.start(&target).unwrap();
    let a = capturer.next_frame().unwrap();
    let b = capturer.next_frame().unwrap();
    let (sa, sb) = (a.cursor_shape.unwrap(), b.cursor_shape.unwrap());
    assert!(Arc::ptr_eq(&sa, &sb), "the same shape in every frame");
    assert_eq!(a.cursor.unwrap().shape_id, sa.shape_id);
}
