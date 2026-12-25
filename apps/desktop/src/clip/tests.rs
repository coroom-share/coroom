use super::*;

#[test]
fn what_is_offered_becomes_a_picture_or_says_why_not() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let offered = Offered::Rgba {
        width: 8,
        height: 6,
        data: vec![200; 8 * 6 * 4],
    };
    let picture = load(offered).expect("pixels");
    assert_eq!((picture.width, picture.height), (8, 6));
    let again = load(Offered::Encoded(picture.bytes.clone())).expect("encoded");
    assert_eq!((again.width, again.height), (8, 6));
    let file = dir.path().join("a picture with no extension");
    std::fs::write(&file, &picture.bytes).expect("write");
    let read = load(Offered::File(file)).expect("file");
    assert_eq!((read.width, read.height), (8, 6));

    let missing = load(Offered::File(dir.path().join("nothing here")));
    assert!(
        matches!(missing, Err(LoadError::Unreadable(_))),
        "{missing:?}"
    );
    let text = dir.path().join("notes.png");
    std::fs::write(&text, "not a picture").expect("write");
    assert_eq!(
        load(Offered::File(text)),
        Err(LoadError::Picture(PictureError::Unsupported))
    );
    let huge = dir.path().join("huge.png");
    File::create(&huge)
        .and_then(|file| file.set_len(SOURCE_MAX_BYTES as u64 + 1024))
        .expect("a file over the limit");
    let refused = load(Offered::File(huge));
    assert_eq!(refused, Err(LoadError::Picture(PictureError::TooLarge)));
    let said = refused.expect_err("refused").to_string();
    assert_eq!(said, "the picture is too large");
}
