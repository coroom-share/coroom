use coroom_codec::picture::is_animation;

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
