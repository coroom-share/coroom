#![no_main]

use std::io::Cursor;
use std::sync::Arc;

use coroom_codec::picture::{
    Format, Picture, Pixels, Player, Preview, decode, prepare, preview_rgba, probe,
};
use coroom_fuzz::Bytes;
use libfuzzer_sys::fuzz_target;

const SOURCE_MAX_BYTES: usize = 16 * 1024;

const SOURCE_MAX_SIDE: u32 = 256;

const FRAMES: usize = 8;

fuzz_target!(|data: &[u8]| {
    placeholder(data);
    received(data);
    if is_small(data)
        && let Ok(picture) = prepare(data)
    {
        prepared(&picture);
    }
});

fn placeholder(data: &[u8]) {
    let mut input = Bytes::new(data);
    let side = u32::from(input.u8());
    let preview = Preview {
        width: input.u8(),
        height: input.u8(),
        rgb: input.rest().to_vec(),
    };
    let pixels = preview_rgba(&preview, side);
    assert!(pixels.width.max(pixels.height) <= side.max(1));
    whole(&pixels);
}

fn received(data: &[u8]) {
    let header = probe(data);
    let inside = |pixels: &Pixels, most: u32| {
        let (_, width, height) = header.expect("what opens has a valid header");
        assert!(pixels.width <= u32::from(width).min(most));
        assert!(pixels.height <= u32::from(height).min(most));
        whole(pixels);
    };
    if let Ok(pixels) = decode(data, Some(64)) {
        inside(&pixels, 64);
    }
    if let Ok(mut player) = Player::open(Arc::new(data.to_vec()), None) {
        assert!(matches!(header, Ok((Format::Gif, ..))));
        for frame in (0..FRAMES).map_while(|_| player.next_frame().ok()) {
            assert!(!frame.delay.is_zero());
            inside(&frame.pixels, u32::MAX);
        }
    }
}

fn prepared(picture: &Picture) {
    let size = (picture.format, picture.width, picture.height);
    assert_eq!(probe(&picture.bytes), Ok(size));
    let pixels = decode(&picture.bytes, None).expect("a prepared picture opens");
    assert_eq!(pixels.width, u32::from(picture.width));
    assert_eq!(pixels.height, u32::from(picture.height));
    let preview = &picture.preview;
    assert!((1..=16).contains(&preview.width.max(preview.height)));
    let count = usize::from(preview.width) * usize::from(preview.height);
    assert_eq!(preview.rgb.len(), count * 3);
    let player = Player::open(Arc::new(picture.bytes.clone()), None);
    assert_eq!(player.is_ok(), picture.format == Format::Gif);
}

fn whole(pixels: &Pixels) {
    let bytes = pixels.width as usize * pixels.height as usize * 4;
    assert_eq!(pixels.rgba.len(), bytes);
}

fn is_small(data: &[u8]) -> bool {
    data.len() <= SOURCE_MAX_BYTES && longest(data).unwrap_or_default() <= SOURCE_MAX_SIDE
}

fn longest(data: &[u8]) -> Option<u32> {
    if !data.starts_with(b"GIF8") {
        let reader = image::ImageReader::new(Cursor::new(data));
        let (width, height) = reader.with_guessed_format().ok()?.into_dimensions().ok()?;
        return Some(width.max(height));
    }
    let mut options = gif::DecodeOptions::new();
    options.skip_frame_decoding(true);
    let mut file = options.read_info(data).ok()?;
    let canvas = file.width().max(file.height());
    let first = file.next_frame_info().ok()??;
    let reach = |start: u16, length: u16| u32::from(start) + u32::from(length);
    let frame = reach(first.left, first.width).max(reach(first.top, first.height));
    Some(frame.max(canvas.into()))
}
