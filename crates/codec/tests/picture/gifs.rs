use std::borrow::Cow;

use gif::{AnyExtension, Encoder, EncodingError, Extension, Frame, Repeat};

use super::samples::hash;

pub type Block = (u8, Vec<Vec<u8>>);

type Written = Result<(), EncodingError>;

#[derive(Clone)]
pub struct Animation {
    pub width: u16,
    pub height: u16,
    pub palette: Vec<u8>,
    pub repeat: Repeat,
    pub before: Vec<Block>,
    pub frames: Vec<Frame<'static>>,
}

pub fn palette(seed: u32, colours: u32) -> Vec<u8> {
    let colour = |index| hash(index, seed).to_le_bytes().into_iter().take(3);
    (0..colours).flat_map(colour).collect()
}

pub fn frame(
    seed: u32,
    (left, top): (u16, u16),
    (width, height): (u16, u16),
    colours: u32,
) -> Frame<'static> {
    let index = |at: u32| (hash(at / 3, seed) % colours) as u8;
    let pixels = u32::from(width) * u32::from(height);
    Frame {
        left,
        top,
        width,
        height,
        delay: 5,
        buffer: (0..pixels).map(index).collect::<Vec<u8>>().into(),
        ..Frame::default()
    }
}

pub fn literal(at: (u16, u16), (width, height): (u16, u16)) -> Frame<'static> {
    let mut codes = vec![7];
    for part in vec![5; usize::from(width) * usize::from(height)].chunks(126) {
        codes.push(0x80);
        codes.extend(part);
    }
    codes.push(0x81);
    Frame {
        buffer: codes.into(),
        ..frame(0, at, (width, height), 1)
    }
}

pub fn application(name: &[u8; 11], body: &[u8]) -> Block {
    let blocks = body.chunks(255).map(<[u8]>::to_vec);
    let blocks = std::iter::once(name.to_vec()).chain(blocks);
    (Extension::Application as u8, blocks.collect())
}

pub fn comment(text: &[u8]) -> Block {
    (Extension::Comment as u8, vec![text.to_vec()])
}

impl Animation {
    pub fn new(width: u16, height: u16, frames: Vec<Frame<'static>>) -> Self {
        Self {
            width,
            height,
            palette: palette(1, 16),
            repeat: Repeat::Infinite,
            before: Vec::new(),
            frames,
        }
    }

    pub fn bytes(&self) -> Vec<u8> {
        self.written(|encoder, frame| encoder.write_frame(frame))
    }

    pub fn packed(&self) -> Vec<u8> {
        self.written(|encoder, frame| encoder.write_lzw_pre_encoded_frame(frame))
    }

    fn written(&self, write: impl Fn(&mut Encoder<Vec<u8>>, &Frame<'_>) -> Written) -> Vec<u8> {
        let mut encoder =
            Encoder::new(Vec::new(), self.width, self.height, &self.palette).expect("a header");
        for (kind, blocks) in &self.before {
            let blocks: Vec<&[u8]> = blocks.iter().map(Vec::as_slice).collect();
            encoder
                .write_raw_extension(AnyExtension(*kind), &blocks)
                .expect("a block");
        }
        encoder.set_repeat(self.repeat).expect("a loop count");
        for frame in &self.frames {
            let mut frame = frame.clone();
            if frame.interlaced {
                frame.buffer = Cow::Owned(interlaced(&frame));
            }
            write(&mut encoder, &frame).expect("a frame");
        }
        encoder.into_inner().expect("a trailer")
    }
}

fn interlaced(frame: &Frame<'_>) -> Vec<u8> {
    let height = usize::from(frame.height);
    let passes = [(0, 8), (4, 8), (2, 4), (1, 2)];
    let rows = passes
        .into_iter()
        .flat_map(|(first, step)| (first..height).step_by(step));
    let width = usize::from(frame.width);
    rows.flat_map(|row| &frame.buffer[row * width..][..width])
        .copied()
        .collect()
}

pub fn frames(bytes: &[u8]) -> (Repeat, Vec<Frame<'static>>) {
    let mut decoder = gif::Decoder::new(bytes).expect("a header");
    let repeat = decoder.repeat();
    let mut frames = Vec::new();
    while let Some(frame) = decoder.read_next_frame().expect("a frame") {
        let mut frame = frame.clone();
        if frame.palette.is_none() {
            frame.palette = decoder.global_palette().map(<[u8]>::to_vec);
        }
        frames.push(frame);
    }
    (repeat, frames)
}
