use std::cell::RefCell;

use super::*;

mod dib;

#[derive(Default)]
struct Board {
    files: Vec<PathBuf>,
    writing: &'static str,
    formats: Vec<(Format, Vec<u8>)>,
    asked: RefCell<Vec<Format>>,
}

impl Contents for &Board {
    fn files(&self) -> Vec<PathBuf> {
        self.files.clone()
    }

    fn writing(&self) -> String {
        self.writing.to_owned()
    }

    fn copies(&self, format: Format) -> impl Iterator<Item = Vec<u8>> {
        self.asked.borrow_mut().push(format);
        let placed = self
            .formats
            .iter()
            .filter(move |(known, _)| *known == format);
        placed.map(|(_, bytes)| bytes.clone())
    }
}

fn gif(frames: usize) -> Vec<u8> {
    let start = b"GIF89a\x01\0\x01\0\x80\0\0\0\0\0\xFF\xFF\xFF";
    let frame = [0x2C, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 2, 0x44, 1, 0];
    [&start[..], &frame.repeat(frames), &[0x3B]].concat()
}

fn bitmap() -> Vec<u8> {
    let mut dib = vec![0; 44];
    (dib[0], dib[4], dib[8], dib[12], dib[14]) = (40, 1, 1, 1, 32);
    dib[40..].copy_from_slice(&[3, 2, 1, 0]);
    dib
}

#[test]
fn copied_files_win_over_every_rendering_of_them_if_one_is_a_picture() {
    let mut board = Board {
        files: vec!["notes.txt".into(), "cat.GIF".into(), "map.png".into()],
        formats: vec![(Format::Png, vec![1]), (Format::Bitmap, bitmap())],
        ..Board::default()
    };
    let copied = |board: &Board| -> Vec<Offered> {
        board.files.iter().cloned().map(Offered::File).collect()
    };
    assert_eq!(offered(&board), copied(&board));
    assert!(board.asked.borrow().is_empty(), "nothing else is read");
    board.files = vec!["photo.heic".into(), "album".into()];
    assert_eq!(offered(&board), [Offered::Encoded(vec![1])]);
    board.formats.clear();
    assert_eq!(offered(&board), copied(&board), "to say what they are not");
}

#[test]
fn an_animation_comes_first_and_a_still_gif_gives_way_to_the_png() {
    let mut board = Board {
        formats: vec![
            (Format::Gif, gif(2)),
            (Format::Png, vec![1, 2]),
            (Format::Bitmap, bitmap()),
        ],
        ..Board::default()
    };
    assert_eq!(offered(&board), [Offered::Encoded(gif(2))]);
    board.formats[0].1 = gif(1);
    assert_eq!(offered(&board), [Offered::Encoded(vec![1, 2])]);
}

#[test]
fn without_encoded_data_the_bitmap_is_converted() {
    let mut board = Board {
        formats: vec![(Format::Bitmap, bitmap())],
        ..Board::default()
    };
    let pixel = [Offered::Rgba {
        width: 1,
        height: 1,
        data: vec![1, 2, 3, 255],
    }];
    assert_eq!(offered(&board), pixel);
    let cut = bitmap()[..43].to_vec();
    board.formats.insert(0, (Format::Bitmap, cut));
    assert_eq!(offered(&board), pixel, "the first one is of no use");
    board
        .formats
        .push((Format::Png, vec![0; SOURCE_MAX_BYTES + 1]));
    assert_eq!(offered(&board), pixel, "an oversized PNG is skipped");
    board.formats.clear();
    assert_eq!(offered(&board), []);
}

#[test]
fn writing_that_carries_a_picture_of_itself_is_not_a_picture() {
    let mut board = Board {
        writing: "https://example.com",
        formats: vec![(Format::Png, vec![1])],
        ..Board::default()
    };
    assert_eq!(offered(&board), []);
    assert!(board.asked.borrow().is_empty(), "nothing is rendered");
    for blank in ["", " \r\n", "/"] {
        board.writing = blank;
        assert_eq!(offered(&board), [Offered::Encoded(vec![1])], "{blank}");
    }
}

#[test]
fn pictures_are_told_by_their_extension() {
    for name in ["a.png", "a.JPG", "a.b.jpeg", "a.jfif", "a.WebP", "a.gif"] {
        assert!(is_picture(name.as_ref()), "{name}");
    }
    for name in ["a", "png", "a.png.txt", "a.bmp", "a.svg", ".gif", "a."] {
        assert!(!is_picture(name.as_ref()), "{name}");
    }
}
