use std::sync::Arc;
use std::time::Duration;

use coroom_session::codec::picture::{Frame, Pixels};

use super::*;
use crate::sentence::Sentence;

#[test]
fn pixels_change_between_straight_and_premultiplied_alpha() {
    let straight = [200, 100, 50, 128, 9, 8, 7, 255, 90, 80, 70, 0];
    let mut target = [0; 12];
    assert!(premultiply(&straight, &mut target));
    assert_eq!(target, [100, 50, 25, 128, 9, 8, 7, 255, 0, 0, 0, 0]);
    assert!(!premultiply(&straight, &mut [0; 8]), "another size");

    straighten(&mut target);
    assert_eq!(target, [199, 100, 50, 128, 9, 8, 7, 255, 0, 0, 0, 0]);
    let mut wrong = [255, 0, 0, 10];
    straighten(&mut wrong);
    assert_eq!(wrong, [255, 0, 0, 10], "never over the maximum");
    assert_eq!(argb(&[1, 2, 3, 4]), [0x0401_0203]);
}

#[test]
fn an_open_image_gives_its_frames_until_it_is_closed() {
    let reels = Reels::default();
    let frame = Frame {
        pixels: Pixels {
            width: 1,
            height: 1,
            rgba: vec![255, 0, 0, 255],
        },
        delay: Duration::ZERO,
    };
    let opened = reels.keep(frame, None);
    assert_eq!((opened.width, opened.height), (1, 1));
    let mut target = [0; 4];
    assert_eq!(
        reels.next_into(opened.handle, &mut target),
        Some(Duration::ZERO)
    );
    assert_eq!(target, [255, 0, 0, 255]);
    assert_eq!(
        reels.next_into(opened.handle, &mut target),
        None,
        "a still has one"
    );
    reels.close(opened.handle);
    assert_eq!(reels.next_into(opened.handle, &mut target), None);
    assert!(reels.still(&[1, 2, 3], 64).is_err());
    assert!(reels.moving(Arc::new(vec![1, 2, 3]), 64).is_err());
}

#[test]
fn what_rust_does_not_decode_goes_to_the_platform_except_animations() {
    let unknown = from_file(b"not an image").expect_err("unknown");
    assert_eq!(unknown.detail, UNDECODED);
    assert_eq!(unknown.sentence, Sentence::new("image_unreadable"));
    let gif = from_file(b"GIF89a broken").expect_err("broken");
    assert_ne!(gif.detail, UNDECODED);
    let mut premultiplied = [100, 50, 25, 128];
    let pixels = from_pixels(9, 9, &mut premultiplied).expect_err("one pixel is not 81");
    assert_ne!(pixels.detail, UNDECODED, "there is no third way");
    assert_eq!(premultiplied, [199, 100, 50, 128]);
}
