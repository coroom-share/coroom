use gif::{DisposalMethod, Frame};

use super::gifs::{Animation, frame, frames, palette};
use super::players::player;
use super::samples::hash;

#[test]
fn any_mix_of_frames_plays_as_a_plain_painter_draws_it() {
    let disposals = [
        DisposalMethod::Any,
        DisposalMethod::Keep,
        DisposalMethod::Background,
        DisposalMethod::Previous,
    ];
    for seed in 0..40 {
        let pick = |salt: u32, below: u32| hash(seed * 97 + salt, 5) % below;
        let frames: Vec<_> = (0..6)
            .map(|at| {
                let (left, top) = (pick(at * 9, 12) as u16, pick(at * 9 + 1, 9) as u16);
                let size = (
                    1 + pick(at * 9 + 2, 12 - u32::from(left)) as u16,
                    1 + pick(at * 9 + 3, 9 - u32::from(top)) as u16,
                );
                Frame {
                    dispose: disposals[pick(at * 9 + 4, 4) as usize],
                    transparent: (pick(at * 9 + 5, 3) > 0).then_some(pick(at * 9 + 6, 8) as u8),
                    palette: (pick(at * 9 + 7, 2) > 0).then(|| palette(seed, 4)),
                    ..frame(seed * 31 + at, (left, top), size, 8)
                }
            })
            .collect();
        let source = Animation::new(12, 9, frames);
        let painted = painted(&source);
        let mut player = player(&source, None);
        for round in 0..2 {
            for (at, expected) in painted.iter().enumerate() {
                let shown = player.next_frame().unwrap().pixels;
                assert!(
                    shown.rgba == *expected,
                    "seed {seed}, frame {at}, round {round}"
                );
            }
        }
    }
}

fn painted(source: &Animation) -> Vec<Vec<u8>> {
    let width = usize::from(source.width);
    let mut canvas = vec![[0; 4]; width * usize::from(source.height)];
    let mut shown = Vec::new();
    for frame in frames(&source.bytes()).1 {
        let before = canvas.clone();
        let colours = frame.palette.as_deref().unwrap_or_default();
        for (at, &index) in frame.buffer.iter().enumerate() {
            let (x, y) = (at % usize::from(frame.width), at / usize::from(frame.width));
            let target = (y + usize::from(frame.top)) * width + x + usize::from(frame.left);
            let colour = colours.as_chunks::<3>().0.get(usize::from(index));
            let [r, g, b] = colour.copied().unwrap_or_default();
            if frame.transparent != Some(index) {
                canvas[target] = [r, g, b, 255];
            }
        }
        shown.push(canvas.concat());
        match frame.dispose {
            DisposalMethod::Previous => canvas = before,
            DisposalMethod::Background => {
                for y in 0..usize::from(frame.height) {
                    let start = (y + usize::from(frame.top)) * width + usize::from(frame.left);
                    canvas[start..start + usize::from(frame.width)].fill([0; 4]);
                }
            }
            _ => {}
        }
    }
    shown
}
