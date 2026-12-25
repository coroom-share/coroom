use coroom_codec::picture::{Format, prepare};

use super::files::{
    chunk, chunk_names, exif, jpeg, jpeg_with, markers, png, png_with, segment, tiff, webp,
};
use super::samples::{Sample, interface, logo, photo};

const SECRET: &[u8] = b"49.2827 -123.1207 owner@example.com";

fn tagged_png(sample: &Sample) -> Vec<u8> {
    let text = [&b"Comment\0"[..], SECRET].concat();
    let xmp = [&b"XML:com.adobe.xmp\0\0\0\0\0"[..], SECRET].concat();
    let place = [tiff(1), SECRET.to_vec()].concat();
    png_with(
        png(sample),
        &[
            chunk(b"gAMA", &45_455u32.to_be_bytes()),
            chunk(b"pHYs", &[0, 0, 11, 19, 0, 0, 11, 19, 1]),
            chunk(b"tIME", &[7, 230, 12, 25, 1, 2, 3]),
            chunk(b"tEXt", &text),
            chunk(b"iTXt", &xmp),
            chunk(b"eXIf", &place),
            chunk(b"prVt", SECRET),
        ],
    )
}

fn tagged_jpeg(sample: &Sample) -> Vec<u8> {
    jpeg_with(
        jpeg(sample),
        &[
            segment(0xe1, &[exif(1), SECRET.to_vec()].concat()),
            segment(0xe1, &[b"http://ns.adobe.com/xap/1.0/\0", SECRET].concat()),
            segment(0xe2, &[b"ICC_PROFILE\0\x01\x01", SECRET].concat()),
            segment(0xed, &[b"Photoshop 3.0\0", SECRET].concat()),
            segment(0xfe, SECRET),
        ],
    )
}

fn holds(bytes: &[u8], secret: &[u8]) -> bool {
    bytes.windows(secret.len()).any(|window| window == secret)
}

#[test]
fn nothing_but_the_picture_leaves_in_a_png() {
    for sample in [interface(160, 90), logo(90)] {
        for source in [tagged_png(&sample), webp(&sample)] {
            let picture = prepare(&source).unwrap();
            assert_eq!(picture.format, Format::Png);
            assert_eq!(chunk_names(&picture.bytes), ["IHDR", "IDAT", "IEND"]);
            assert!(!holds(&picture.bytes, SECRET));
        }
    }
}

#[test]
fn nothing_but_the_picture_leaves_in_a_jpeg() {
    let sample = photo(160, 90);
    let sources = [tagged_png(&sample), tagged_jpeg(&sample), webp(&sample)];
    assert!(sources[..2].iter().all(|source| holds(source, SECRET)));
    for source in sources {
        let picture = prepare(&source).unwrap();
        assert_eq!(picture.format, Format::Jpeg);
        assert_eq!(markers(&picture.bytes), [0xe0, 0xc0, 0xdb, 0xc4, 0xda]);
        assert!(!holds(&picture.bytes, SECRET));
    }
}
