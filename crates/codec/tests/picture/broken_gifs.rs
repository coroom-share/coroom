use coroom_codec::picture::{Format, PictureError, prepare, probe};

use super::animations::varied;
use super::gifs::{Animation, frame, frames, literal};

#[test]
fn a_source_is_taken_up_to_its_last_whole_frame() {
    let animation = varied();
    let source = animation.bytes();
    let whole = prepare(&source).unwrap();
    let ends: Vec<usize> = (1..=4)
        .map(|count| {
            let frames = animation.frames[..count].to_vec();
            let part = Animation { frames, ..varied() };
            part.bytes().len() - 1
        })
        .collect();
    assert_eq!(prepare(&source[..ends[3]]), Ok(whole.clone()));
    assert_eq!(
        prepare(&[&source[..ends[3]], b"garbage"].concat()),
        Ok(whole.clone())
    );
    assert_eq!(
        frames(&prepare(&source[..ends[2]]).unwrap().bytes).1.len(),
        3
    );
    for cut in ends[1]..source.len() {
        let picture = prepare(&source[..cut]).unwrap();
        let kept = ends.iter().filter(|&&end| end <= cut).count();
        assert_eq!(frames(&picture.bytes).1.len(), kept, "cut at {cut}");
        assert!(probe(&source[..cut]).is_err(), "received, cut at {cut}");
    }
    for cut in ends[0]..ends[1] {
        assert_ne!(prepare(&source[..cut]).unwrap().format, Format::Gif);
    }
    assert!((0..ends[0]).all(|cut| prepare(&source[..cut]).is_err()));
}

#[test]
fn a_gif_that_lies_about_its_size_is_refused() {
    let two = vec![frame(1, (0, 0), (4, 4), 4), frame(2, (0, 0), (4, 4), 4)];
    let mut lying = Animation::new(4, 4, two).bytes();
    let block = lying.iter().rposition(|&byte| byte == 0x2c).unwrap();
    lying[block + 5] = 200;
    assert_eq!(prepare(&lying), Err(PictureError::Corrupt));
    let empty = Animation::new(4, 4, Vec::new()).bytes();
    assert_eq!(prepare(&empty), Err(PictureError::Corrupt));
    let nowhere = Animation::new(0, 0, vec![frame(1, (0, 0), (0, 0), 4)]).bytes();
    assert_eq!(prepare(&nowhere), Err(PictureError::Corrupt));
}

#[test]
fn a_frame_larger_than_any_canvas_is_refused_unread() {
    let huge = |width, height| {
        let mut shown = vec![literal((0, 0), (4, 4)); 3];
        (shown[2].width, shown[2].height) = (width, height);
        prepare(&Animation::new(4, 4, shown).packed())
    };
    assert_eq!(huge(2048, 1024), Err(PictureError::Corrupt));
    assert_eq!(huge(2048, 1025), Err(PictureError::TooLarge));
}
