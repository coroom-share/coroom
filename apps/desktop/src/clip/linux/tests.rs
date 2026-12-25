mod bench;
mod copies;
mod drags;
mod drops;
mod fake;
mod parts;
mod session;
mod texts;

use std::io::Cursor;

use image::{ImageFormat, Rgba, RgbaImage};

fn picture(format: ImageFormat) -> Vec<u8> {
    let mut bytes = Vec::new();
    let image = RgbaImage::from_pixel(2, 1, Rgba([10, 20, 30, 255]));
    image
        .write_to(&mut Cursor::new(&mut bytes), format)
        .expect("picture");
    bytes
}

fn uri(path: &std::path::Path) -> String {
    format!("file://{}\r\n", path.display())
}
