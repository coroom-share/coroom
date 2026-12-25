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
    let encoded = Offered::Encoded(picture.bytes.clone());
    assert_eq!(read(Offered::File(file.clone())), Ok(encoded.clone()));
    assert_eq!(read(encoded.clone()), Ok(encoded), "nothing to read");
    let loaded = load(Offered::File(file)).expect("file");
    assert_eq!((loaded.width, loaded.height), (8, 6));

    let nothing = dir.path().join("nothing here");
    let missing = load(Offered::File(nothing.clone())).expect_err("missing");
    let said = missing.to_string();
    assert!(matches!(missing, LoadError::Unreadable(_)), "{missing:?}");
    assert!(
        said.contains("nothing here"),
        "the path that was tried: {said}"
    );
    let folder = load(Offered::File(dir.path().to_owned())).expect_err("a folder");
    assert!(folder.to_string().ends_with("is not a file"), "{folder}");
    let text = dir.path().join("notes.png");
    std::fs::write(&text, "not a picture").expect("write");
    assert_eq!(
        load(Offered::File(text)),
        Err(LoadError::Picture(PictureError::Unsupported))
    );
    let huge = dir.path().join("huge.png");
    let file = File::create(&huge).expect("create");
    if file.set_len(1 << 40).is_err() {
        file.set_len(SOURCE_MAX_BYTES as u64 + 1024)
            .expect("a file over the limit");
    }
    let refused = load(Offered::File(huge));
    assert_eq!(refused, Err(LoadError::Picture(PictureError::TooLarge)));
    let said = refused.expect_err("refused").to_string();
    assert_eq!(said, "the picture is too large");
}
