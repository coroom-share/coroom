use coroom_codec::picture::{
    Format, PictureError, decode, is_animation, prepare, prepare_rgba, probe,
};
use gif::{DisposalMethod, Frame, Repeat};

use super::files::SECRET;
use super::gifs::{Animation, application, comment, frame, frames, palette};

pub fn varied() -> Animation {
    let still = frame(1, (0, 0), (40, 30), 16);
    let patch = Frame {
        palette: Some(palette(9, 4)),
        transparent: Some(2),
        dispose: DisposalMethod::Previous,
        delay: 0,
        ..frame(2, (5, 7), (20, 11), 4)
    };
    let woven = Frame {
        interlaced: true,
        dispose: DisposalMethod::Background,
        delay: 300,
        needs_user_input: true,
        ..frame(3, (10, 0), (30, 29), 16)
    };
    let last = Frame {
        palette: Some(palette(5, 256)),
        dispose: DisposalMethod::Any,
        delay: u16::MAX,
        ..frame(4, (39, 29), (1, 1), 256)
    };
    Animation::new(40, 30, vec![still, patch, woven, last])
}

fn assert_same(a: &[Frame<'_>], b: &[Frame<'_>]) {
    assert_eq!(a.len(), b.len());
    for (index, (a, b)) in a.iter().zip(b).enumerate() {
        let place = |frame: &Frame<'_>| (frame.left, frame.top, frame.width, frame.height);
        assert_eq!(place(a), place(b), "frame {index}");
        assert_eq!((a.delay, a.dispose), (b.delay, b.dispose), "frame {index}");
        assert_eq!(a.transparent, b.transparent, "frame {index}");
        assert!(a.palette == b.palette, "palette of frame {index}");
        assert!(a.buffer == b.buffer, "pixels of frame {index}");
    }
}

#[test]
fn a_rebuilt_animation_is_identical_frame_by_frame() {
    for repeat in [Repeat::Infinite, Repeat::Finite(0), Repeat::Finite(7)] {
        let source = Animation { repeat, ..varied() }.bytes();
        let picture = prepare(&source).unwrap();
        assert_eq!(picture.format, Format::Gif);
        assert_eq!((picture.width, picture.height), (40, 30));
        assert_eq!(probe(&picture.bytes), Ok((Format::Gif, 40, 30)));
        let (before, after) = (frames(&source), frames(&picture.bytes));
        assert_eq!(before.0, after.0);
        assert_same(&before.1, &after.1);
        assert!(after.1.iter().all(|frame| !frame.needs_user_input));
        assert!(picture.bytes.len() <= source.len());
        let first = decode(&picture.bytes, None).unwrap();
        let still = prepare_rgba(40, 30, &first.rgba).unwrap();
        assert_eq!(picture.preview, still.preview);
    }
}

#[test]
fn rebuilding_twice_changes_nothing() {
    let once = prepare(&varied().bytes()).unwrap();
    assert_eq!(prepare(&once.bytes), Ok(once));
}

#[test]
fn comments_text_and_metadata_blocks_are_dropped() {
    let clean = prepare(&varied().bytes()).unwrap();
    let long = SECRET.repeat(100);
    let before = vec![
        comment(SECRET),
        application(b"XMP DataXMP", &long),
        application(b"ICCRGBG1012", &long),
        application(b"MGK8BIM0000", SECRET),
        (0x01, vec![vec![0; 12], SECRET.to_vec()]),
    ];
    let source = Animation { before, ..varied() }.bytes();
    let trailing = [&source[..], SECRET].concat();
    for source in [source, trailing] {
        assert!(source.windows(SECRET.len()).any(|part| part == SECRET));
        assert_eq!(prepare(&source), Ok(clean.clone()));
    }
}

#[test]
fn a_gif_with_one_frame_becomes_a_still() {
    let only = Frame {
        transparent: Some(0),
        ..frame(6, (3, 2), (20, 10), 16)
    };
    let picture = prepare(&Animation::new(32, 16, vec![only]).bytes()).unwrap();
    assert_eq!(picture.format, Format::Png);
    assert_eq!((picture.width, picture.height), (32, 16));
    let pixels = decode(&picture.bytes, None).unwrap();
    assert_eq!(pixels.rgba[..4], [0; 4], "outside the frame it is clear");
}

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
fn the_canvas_holds_the_first_frame_and_later_ones_are_cut_to_it() {
    let wide = frame(1, (0, 0), (30, 20), 16);
    let outside = frame(2, (25, 15), (30, 20), 16);
    for (width, height) in [(0, 0), (8, 8), (30, 20)] {
        let source = Animation::new(width, height, vec![wide.clone(), outside.clone()]);
        let picture = prepare(&source.bytes()).unwrap();
        assert_eq!((picture.width, picture.height), (30, 20));
        let (_, after) = frames(&picture.bytes);
        let cut = &after[1];
        assert_eq!((cut.left, cut.top, cut.width, cut.height), (25, 15, 5, 5));
        for row in 0..5 {
            assert_eq!(cut.buffer[row * 5..][..5], outside.buffer[row * 30..][..5]);
        }
    }
}

#[test]
fn a_frame_outside_the_canvas_only_keeps_its_time() {
    let late = Frame {
        delay: 40,
        ..frame(2, (30, 3), (4, 4), 16)
    };
    let whole = frame(1, (0, 0), (30, 20), 16);
    let source = Animation::new(30, 20, vec![whole.clone(), late, whole]);
    let picture = prepare(&source.bytes()).unwrap();
    let (_, after) = frames(&picture.bytes);
    assert_eq!(
        after.iter().map(|frame| frame.delay).collect::<Vec<_>>(),
        [5, 40, 5]
    );
    let dot = &after[1];
    assert_eq!((dot.left, dot.top, dot.width, dot.height), (0, 0, 1, 1));
    assert_eq!(dot.transparent, Some(dot.buffer[0]));
}

#[test]
fn an_empty_frame_only_keeps_its_time() {
    let whole = || frame(1, (0, 0), (8, 8), 4);
    for (at, size) in [(0, (0, 0)), (1, (0, 5)), (2, (5, 0))] {
        let mut shown = vec![whole(), whole(), whole()];
        shown[at] = frame(2, (1, 1), size, 4);
        let picture = prepare(&Animation::new(8, 8, shown).bytes()).unwrap();
        assert_eq!((picture.width, picture.height), (8, 8));
        let (_, after) = frames(&picture.bytes);
        assert_eq!(after.len(), 3);
        assert_eq!((after[at].width, after[at].height), (1, 1));
        assert_eq!(after[at].transparent, Some(after[at].buffer[0]));
    }
}

#[test]
fn small_interlaced_frames_are_read_whole() {
    for seed in 0..300 {
        let size = (1 + (seed % 23) as u16, 1 + (seed % 29) as u16);
        let shown = [seed, seed + 1].map(|seed| Frame {
            interlaced: true,
            ..frame(seed, (0, 0), size, 4)
        });
        let straight = shown.clone().map(|frame| Frame {
            interlaced: false,
            ..frame
        });
        let [woven, straight] = [shown, straight].map(|frames| {
            let source = Animation::new(size.0, size.1, frames.to_vec()).bytes();
            let picture = prepare(&source).unwrap_or_else(|error| panic!("{size:?}: {error}"));
            decode(&picture.bytes, None).unwrap()
        });
        assert_eq!(woven, straight);
    }
}

#[test]
fn animations_over_a_limit_are_refused() {
    let dot = || frame(1, (0, 0), (1, 1), 4);
    let many = |count| Animation::new(1, 1, (0..count).map(|_| dot()).collect()).bytes();
    assert!(prepare(&many(2000)).is_ok());
    assert_eq!(prepare(&many(2001)), Err(PictureError::TooLarge));
    for (width, height, allowed) in [
        (2048, 1024, true),
        (2049, 1024, false),
        (8192, 1, true),
        (8193, 1, false),
    ] {
        let source = Animation::new(width, height, vec![dot(), dot()]).bytes();
        let expected = if allowed {
            Ok(Format::Gif)
        } else {
            Err(PictureError::TooLarge)
        };
        assert_eq!(prepare(&source).map(|picture| picture.format), expected);
        let expected = expected.map(|format| (format, width, height));
        assert_eq!(probe(&source), expected);
    }
}
