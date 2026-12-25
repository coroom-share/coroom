use coroom_codec::picture::{Format, PictureError, is_animation, prepare};

use super::animations::varied;
use super::gifs::{Animation, frame};

#[test]
fn only_a_gif_with_a_second_frame_is_an_animation() {
    let moving = varied().bytes();
    let still = Animation::new(40, 30, vec![frame(1, (0, 0), (40, 30), 16)]).bytes();
    assert!(is_animation(&moving));
    assert!(!is_animation(&still));
    assert!(!is_animation(&[still, moving].concat()), "after the end");
    assert!(!is_animation(b"\x89PNG\r\n\x1a\n"));
}

#[test]
fn an_animation_over_a_limit_is_still_an_animation() {
    let dot = frame(1, (0, 0), (1, 1), 4);
    let long = Animation::new(1, 1, vec![dot.clone(); 2001]).bytes();
    let wide = Animation::new(8193, 1, vec![dot; 2]).bytes();
    for source in [long, wide] {
        assert_eq!(prepare(&source), Err(PictureError::TooLarge));
        assert!(is_animation(&source));
    }
}

#[test]
fn a_second_frame_that_is_cut_short_does_not_make_an_animation() {
    let moving = varied().bytes();
    let whole = (0..moving.len()).find(|&end| is_animation(&moving[..end]));
    let whole = whole.unwrap();
    assert!(prepare(&moving[..whole]).unwrap().format == Format::Gif);
    assert!(prepare(&moving[..whole - 1]).unwrap().format != Format::Gif);
}
