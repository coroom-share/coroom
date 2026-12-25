use clipboard_win::formats::{CF_BITMAP, CF_DIB, CF_DIBV5, CF_HDROP, CF_UNICODETEXT};
use clipboard_win::raw;

use super::clipboard::{Clipboard, registered};
use super::*;

const PIXELS: [u32; 4] = [0x8003_0201, 0x0006_0504, 0xFF09_0807, 0x400C_0B0A];

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

fn place(formats: &[(u32, &[u8])]) {
    let _open = Clipboard::open().unwrap();
    raw::empty().unwrap();
    for (format, bytes) in formats {
        if *format == CF_BITMAP {
            raw::set_bitmap(bytes).unwrap();
        } else {
            raw::set_without_clear(*format, bytes).unwrap();
        }
    }
}

fn wide(text: &str) -> Vec<u8> {
    let units = text.encode_utf16().chain([0]);
    units.flat_map(u16::to_le_bytes).collect()
}

fn files(paths: &[&str]) -> Vec<u8> {
    let mut list = [20_u32, 0, 0, 0, 1].map(u32::to_le_bytes).concat();
    list.extend(paths.iter().flat_map(|path| wide(path)));
    list.extend([0, 0]);
    list
}

fn dib(size: u32, alpha: u32) -> Vec<u8> {
    let mut words = vec![size, 2, 2, 1 | (32 << 16), 0, 0, 0, 0, 0, 0];
    words.resize(size as usize / 4, 0);
    if let Some(mask) = words.get_mut(13) {
        *mask = alpha;
    }
    words.extend(PIXELS);
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}

fn paste() -> Vec<Offered> {
    let mut runtime = tokio::runtime::Builder::new_current_thread();
    runtime.build().unwrap().block_on(super::paste())
}

fn drawn(alpha: [u8; 4]) -> Vec<Offered> {
    let rows = [[9, 8, 7], [12, 11, 10], [3, 2, 1], [6, 5, 4]];
    let pixels = rows
        .iter()
        .zip(alpha)
        .flat_map(|([red, green, blue], alpha)| [*red, *green, *blue, alpha]);
    vec![Offered::Rgba {
        width: 2,
        height: 2,
        data: pixels.collect(),
    }]
}

fn encoded(pasted: &[Offered], start: &[u8]) -> bool {
    matches!(pasted, [Offered::Encoded(bytes)] if bytes.starts_with(start))
}

#[test]
fn every_kind_of_picture_is_read_from_the_system_clipboard() {
    let [png, gif, rich, firefox] = [
        "PNG",
        "GIF",
        "Rich Text Format",
        "application/x-moz-nativeimage",
    ]
    .map(registered);
    let plain = dib(40, 0);
    place(&[]);
    assert_eq!(paste(), []);
    let text = wide("name\tprice");
    place(&[(CF_UNICODETEXT, &text)]);
    assert_eq!(paste(), []);
    place(&[
        (CF_DIB, &plain),
        (CF_UNICODETEXT, &text),
        (rich, b"{\\rtf1}"),
    ]);
    assert_eq!(paste(), [], "the cells of a sheet are text");
    place(&[(CF_DIB, &plain), (CF_UNICODETEXT, &text)]);
    assert_eq!(paste(), drawn([255; 4]));
    place(&[(CF_DIBV5, &dib(124, 0xFF00_0000))]);
    assert_eq!(paste(), drawn([255, 64, 128, 0]));
    place(&[(CF_DIB, &plain), (png, PNG)]);
    assert!(encoded(&paste(), PNG));

    let screen = [b"BM\0\0\0\0\0\0\0\0\x36\0\0\0", &plain[..]].concat();
    place(&[(CF_BITMAP, &screen)]);
    assert_eq!(paste(), drawn([255; 4]));
    place(&[(CF_BITMAP, &screen)]);
    let other = Clipboard::open().unwrap();
    raw::size(CF_DIBV5).unwrap();
    drop(other);
    assert_eq!(paste(), drawn([255; 4]), "the long one was asked for first");

    let long = format!("C:\\{}\\ñandú 🎮.gif", "x".repeat(300));
    let list = ["C:\\notes.txt", "C:\\a b.PNG", &long];
    let copied = files(&list);
    place(&[(CF_HDROP, &copied), (png, PNG), (CF_UNICODETEXT, &text)]);
    let offered = list.map(|path| Offered::File(path.into()));
    assert_eq!(paste(), offered);
    place(&[(CF_HDROP, &copied), (png, PNG), (firefox, &[0])]);
    assert!(encoded(&paste(), PNG), "Firefox only promises its file");

    let start = b"GIF89a\x01\0\x01\0\x80\0\0\0\0\0\xFF\xFF\xFF";
    let frame = [0x2C, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 2, 0x44, 1, 0];
    let still = [&start[..], &frame].concat();
    place(&[(png, PNG), (gif, &still)]);
    assert!(encoded(&paste(), PNG));
    let moving = [&still[..], &frame, &[0x3B]].concat();
    place(&[(png, PNG), (gif, &moving)]);
    assert!(encoded(&paste(), &moving));
    place(&[]);

    let held = Clipboard::open().unwrap();
    let other = std::thread::spawn(|| clipboard_win::Clipboard::new().is_err());
    assert!(other.join().unwrap(), "nobody gets in while it is open");
    drop(held);
}
