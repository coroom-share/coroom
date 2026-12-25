use std::sync::Mutex;

use iced_core::image::Handle;

use super::*;

fn two_colors(color: u8) -> Vec<u8> {
    let color = u128::from(color);
    let two_pixels = 0b100 | color << 3 | color << 6;
    let half: u128 = (0..8).map(|n| two_pixels << (9 * n)).sum();
    let half = &half.to_le_bytes()[..9];
    [half, half, &[0b101]].concat()
}

fn animation() -> Vec<u8> {
    let mut bytes = b"GIF89a\x08\0\x04\0\x80\0\0\0\0\0\xff\0\0".to_vec();
    for color in [0, 1] {
        let pixels = two_colors(color);
        bytes.extend(b"\x21\xf9\x04\0\x05\0\0\0\x2c\0\0\0\0\x08\0\x04\0\0\x02");
        bytes.push(u8::try_from(pixels.len()).expect("one block"));
        bytes.extend(pixels);
        bytes.push(0);
    }
    bytes.push(b';');
    bytes
}

#[test]
fn a_file_is_prepared_off_the_window_and_answers_by_ticket() {
    let dir = tempfile::tempdir().expect("folder");
    let path = dir.path().join("sample.gif");
    std::fs::write(&path, animation()).expect("file");
    let offers = [
        Offered::File(path),
        Offered::Encoded(b"not an image".to_vec()),
        Offered::Rgba {
            width: 2,
            height: 2,
            data: vec![255; 16],
        },
        Offered::File(dir.path().to_owned()),
    ];
    let sources: Vec<Source> = (1..)
        .zip(offers)
        .map(|(ticket, offered)| Source {
            ticket,
            offered: Arc::new(offered),
        })
        .collect();
    let answers = Mutex::new(Vec::new());
    for source in sources {
        prepare(source, &|msg| {
            let PictureMsg::Prepared(ticket, ready) = msg else {
                panic!("{msg:?}");
            };
            let ready = ready.map(|ready| (ready.is_animated(), ready.still.width));
            answers.lock().expect("answers").push((ticket, ready));
        });
    }
    let answers = answers.into_inner().expect("answers");
    assert_eq!(answers[0], (1, Ok((true, 8))));
    let unsupported = LoadError::Picture(PictureError::Unsupported);
    assert_eq!(answers[1], (2, Err(unsupported)));
    assert_eq!(answers[2], (3, Ok((false, 2))));
    assert!(
        matches!(answers[3], (4, Err(LoadError::Unreadable(_)))),
        "a folder"
    );
}

#[test]
fn what_is_transparent_has_the_grey_of_the_previews_behind() {
    let data = [
        [0, 0, 0, 255],
        [0, 0, 0, 0],
        [255, 255, 255, 128],
        [9, 9, 9, 255],
    ];
    let picture = crate::clip::load(Offered::Rgba {
        width: 2,
        height: 2,
        data: data.concat(),
    });
    let copy = decode(&picture.expect("pixels").bytes, 2).expect("decoded");
    let Handle::Rgba { pixels, .. } = &copy.handle else {
        panic!("{copy:?}");
    };
    let grey = |value: u8| [value, value, value, 255];
    assert_eq!(
        pixels[..],
        [grey(0), grey(128), grey(192), grey(9)].concat()
    );
}

#[test]
fn the_player_keeps_a_few_frames_ahead_and_ends_when_nobody_looks() {
    let (sender, answers) = crossbeam_channel::unbounded();
    let bytes = Arc::new(animation());
    let thread = std::thread::spawn(move || {
        play(id(1), Spot::Chat, 8, bytes, &|msg| {
            let _ = sender.send(msg);
        });
    });
    let wait = Duration::from_secs(20);
    let msg = answers.recv_timeout(wait).expect("frames");
    let PictureMsg::Reel(_, Spot::Chat, Some(frames)) = msg else {
        panic!("{msg:?}");
    };
    assert_eq!(frames.shots.capacity(), Some(FRAMES_AHEAD));
    for _ in 0..5 {
        let shot = frames.shots.recv_timeout(wait).expect("it repeats");
        assert_eq!(shot.delay, Duration::from_millis(50));
        assert_eq!((shot.still.width, shot.still.height), (8, 4));
    }
    frames.awaited.store(true, Ordering::SeqCst);
    let _ = frames.shots.recv_timeout(wait).expect("one more");
    let told = answers.recv_timeout(wait).expect("the window is told");
    assert!(matches!(told, PictureMsg::Rolled));
    drop(frames);
    thread.join().expect("the thread ends");
}

#[test]
fn a_broken_animation_answers_without_frames() {
    let answers = Mutex::new(Vec::new());
    let bytes = Arc::new(b"GIF89a".to_vec());
    play(id(1), Spot::Viewer, 8, bytes, &|msg| {
        answers.lock().expect("answers").push(msg);
    });
    assert!(matches!(
        answers.into_inner().expect("answers").as_slice(),
        [PictureMsg::Reel(_, Spot::Viewer, None)]
    ));
}
