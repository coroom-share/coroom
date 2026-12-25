use std::sync::Arc;
use std::time::Duration;

use coroom_codec::picture::{PictureError, Pixels, Player, decode, prepare};
use gif::{DisposalMethod, Frame};

use super::files::png;
use super::gifs::{Animation, frame};
use super::samples::flat;

const PALETTE: [[u8; 4]; 4] = [
    [200, 0, 0, 255],
    [0, 200, 0, 255],
    [0, 0, 200, 255],
    [9, 9, 9, 255],
];

fn block(index: u8, at: (u16, u16), size: (u16, u16), dispose: DisposalMethod) -> Frame<'static> {
    Frame {
        dispose,
        transparent: Some(3),
        buffer: vec![index; usize::from(size.0) * usize::from(size.1)].into(),
        ..frame(0, at, size, 4)
    }
}

pub fn player(animation: &Animation, max_side: Option<u32>) -> Player {
    let picture = prepare(&animation.bytes()).expect("prepared");
    Player::open(Arc::new(picture.bytes), max_side).expect("playable")
}

fn animation(width: u16, height: u16, frames: Vec<Frame<'static>>) -> Animation {
    Animation {
        palette: PALETTE
            .iter()
            .flat_map(|colour| &colour[..3])
            .copied()
            .collect(),
        ..Animation::new(width, height, frames)
    }
}

fn row(pixels: &Pixels) -> Vec<Option<usize>> {
    let (pixels, _) = pixels.rgba.as_chunks::<4>();
    let index = |pixel| PALETTE.iter().position(|colour| colour == pixel);
    pixels.iter().map(index).collect()
}

#[test]
fn every_disposal_leaves_what_the_next_frame_expects() {
    use DisposalMethod::{Any, Background, Keep, Previous};
    let (r, g, b, none) = (Some(0), Some(1), Some(2), None);
    let cases = [
        (Keep, [r, g, g, r], [r, b, g, r]),
        (Any, [r, g, g, r], [r, b, g, r]),
        (Background, [r, g, g, r], [r, b, none, r]),
        (Previous, [r, g, g, r], [r, b, r, r]),
    ];
    for (dispose, second, third) in cases {
        let frames = vec![
            block(0, (0, 0), (4, 1), Keep),
            block(1, (1, 0), (2, 1), dispose),
            block(2, (1, 0), (1, 1), Keep),
            block(3, (0, 0), (4, 1), Keep),
        ];
        let mut player = player(&animation(4, 1, frames), None);
        for round in 0..3 {
            for expected in [[r; 4], second, third, third] {
                let shown = player.next_frame().unwrap();
                assert_eq!(row(&shown.pixels), expected, "{dispose:?}, round {round}");
            }
        }
    }
}

#[test]
fn a_restored_first_frame_leaves_a_clear_canvas() {
    let frames = vec![
        block(0, (0, 0), (2, 1), DisposalMethod::Previous),
        block(1, (1, 0), (1, 1), DisposalMethod::Previous),
    ];
    let mut player = player(&animation(3, 1, frames), None);
    for _ in 0..2 {
        assert_eq!(
            row(&player.next_frame().unwrap().pixels),
            [Some(0), Some(0), None]
        );
        assert_eq!(
            row(&player.next_frame().unwrap().pixels),
            [None, Some(1), None]
        );
    }
}

#[test]
fn delays_follow_the_file_except_the_shortest() {
    let ticks = [0, 1, 2, 7, 6000];
    let frames = ticks.map(|delay| Frame {
        delay,
        ..block(0, (0, 0), (2, 2), DisposalMethod::Keep)
    });
    let mut player = player(&animation(2, 2, frames.to_vec()), None);
    let mut shortest = [Duration::MAX; 5];
    for _ in 0..5 {
        for shortest in &mut shortest {
            *shortest = player.next_frame().unwrap().delay.min(*shortest);
        }
    }
    let expected = [100, 100, 20, 70, 60_000].map(Duration::from_millis);
    assert_eq!(shortest, expected);
}

#[test]
fn a_large_canvas_never_asks_for_more_than_its_share_of_pixels() {
    let dot = Frame {
        delay: 2,
        ..block(0, (0, 0), (1, 1), DisposalMethod::Keep)
    };
    let source = animation(2048, 1024, vec![dot.clone(), dot]);
    let mut player = player(&source, Some(64));
    for _ in 0..4 {
        assert!(player.next_frame().unwrap().delay >= Duration::from_micros(83_333));
    }
}

#[test]
fn the_first_frame_is_the_still_of_an_animation() {
    let source = Animation::new(
        90,
        40,
        (0..3)
            .map(|seed| frame(seed, (0, 0), (90, 40), 16))
            .collect(),
    );
    let bytes = Arc::new(prepare(&source.bytes()).unwrap().bytes);
    for side in [None, Some(30), Some(1000)] {
        let mut player = Player::open(bytes.clone(), side).unwrap();
        let first = player.next_frame().unwrap().pixels;
        assert_eq!(decode(&bytes, side), Ok(first.clone()));
        let expected = if side == Some(30) { (30, 13) } else { (90, 40) };
        assert_eq!((first.width, first.height), expected);
    }
}

#[test]
fn an_error_is_final_and_leaves_no_time_to_spin() {
    let frames = (0..3).map(|seed| frame(seed, (0, 0), (8, 8), 4)).collect();
    let mut bytes = Animation::new(8, 8, frames).bytes();
    let blocks: Vec<usize> = (0..bytes.len() - 9)
        .filter(|&at| bytes[at..at + 9] == [0x2c, 0, 0, 0, 0, 8, 0, 8, 0])
        .collect();
    bytes[blocks[1] + 12] = 0xff;
    let mut player = Player::open(Arc::new(bytes), None).unwrap();
    assert!(player.next_frame().is_ok());
    for _ in 0..5 {
        assert_eq!(player.next_frame(), Err(PictureError::Corrupt));
    }
}

#[test]
fn a_player_can_move_to_a_worker_thread() {
    fn assert_send<T: Send + std::fmt::Debug>() {}
    assert_send::<Player>();
}

#[test]
fn a_received_animation_must_be_whole_and_inside_its_canvas() {
    let good = Animation::new(
        8,
        8,
        vec![frame(1, (0, 0), (8, 8), 4), frame(2, (4, 4), (4, 4), 4)],
    );
    let open = |bytes: Vec<u8>| Player::open(Arc::new(bytes), None).map(|_| ());
    let bytes = good.bytes();
    assert_eq!(open(bytes.clone()), Ok(()));
    assert!((0..bytes.len()).all(|cut| open(bytes[..cut].to_vec()).is_err()));
    let mut outside = good.clone();
    outside.frames[1].left = 5;
    assert_eq!(open(outside.bytes()), Err(PictureError::Corrupt));
    let many = Animation::new(1, 1, vec![frame(1, (0, 0), (1, 1), 4); 2001]);
    assert_eq!(open(many.bytes()), Err(PictureError::TooLarge));
    assert_eq!(
        open(png(&flat(4, 4, [1, 2, 3, 255]))),
        Err(PictureError::Unsupported)
    );
}
