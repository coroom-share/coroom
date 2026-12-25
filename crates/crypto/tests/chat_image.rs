use coroom_crypto::chat::{
    ChatCryptoError, IMAGE_ID_LENGTH, IMAGE_KEY_LENGTH, IMAGE_LABEL, TAG_LEN, image_aad,
    open_image, seal_image,
};

fn picture() -> Vec<u8> {
    (0..5000u32).map(|i| (i * 31 % 251) as u8).collect()
}

#[test]
fn a_sealed_image_opens_only_with_its_key_and_id() {
    let plain = picture();
    let image = seal_image(&plain).expect("seal");
    assert_eq!(image.sealed.len(), plain.len() + TAG_LEN);
    assert!(
        !image.sealed.windows(16).any(|w| w == &plain[..16]),
        "is encrypted"
    );
    assert_eq!(
        open_image(&image.key, &image.id, &image.sealed).expect("opens"),
        plain
    );
    let mut other_key = *image.key;
    other_key[0] ^= 1;
    assert_eq!(
        open_image(&other_key, &image.id, &image.sealed),
        Err(ChatCryptoError::Corrupt)
    );
    let mut other_id = image.id;
    other_id[IMAGE_ID_LENGTH - 1] ^= 0x80;
    assert_eq!(
        open_image(&image.key, &other_id, &image.sealed),
        Err(ChatCryptoError::Corrupt)
    );
}

#[test]
fn any_change_to_the_sealed_bytes_is_detected() {
    let image = seal_image(&picture()).expect("seal");
    for position in [
        0,
        1,
        2499,
        image.sealed.len() - TAG_LEN,
        image.sealed.len() - 1,
    ] {
        let mut changed = image.sealed.clone();
        changed[position] ^= 0x01;
        assert_eq!(
            open_image(&image.key, &image.id, &changed),
            Err(ChatCryptoError::Corrupt),
            "{position}"
        );
    }
    for len in [0, 1, TAG_LEN - 1, TAG_LEN, image.sealed.len() - 1] {
        assert_eq!(
            open_image(&image.key, &image.id, &image.sealed[..len]),
            Err(ChatCryptoError::Corrupt),
            "{len}"
        );
    }
    let mut longer = image.sealed.clone();
    longer.push(0);
    assert_eq!(
        open_image(&image.key, &image.id, &longer),
        Err(ChatCryptoError::Corrupt)
    );
}

#[test]
fn every_seal_uses_a_fresh_key_and_id() {
    let plain = picture();
    let images: Vec<_> = (0..32).map(|_| seal_image(&plain).expect("seal")).collect();
    for (i, a) in images.iter().enumerate() {
        assert_ne!(*a.key, [0; IMAGE_KEY_LENGTH]);
        assert_ne!(a.id, [0; IMAGE_ID_LENGTH]);
        for b in &images[i + 1..] {
            assert_ne!(a.id, b.id);
            assert_ne!(*a.key, *b.key);
            assert_ne!(a.sealed, b.sealed);
        }
    }
}

#[test]
fn an_empty_image_is_only_its_tag() {
    let image = seal_image(&[]).expect("seal");
    assert_eq!(image.sealed.len(), TAG_LEN);
    assert_eq!(
        open_image(&image.key, &image.id, &image.sealed).expect("opens"),
        Vec::<u8>::new()
    );
}

#[test]
fn the_authenticated_data_is_the_label_and_the_id() {
    let id = [9; IMAGE_ID_LENGTH];
    let aad = image_aad(&id);
    assert_eq!(&aad[..IMAGE_LABEL.len()], IMAGE_LABEL);
    assert_eq!(&aad[IMAGE_LABEL.len()..], &id);
    assert_eq!(IMAGE_LABEL, b"coroom chat image v1");
}

#[test]
fn the_key_of_a_sealed_image_is_never_printed() {
    let image = seal_image(b"pixels").expect("seal");
    let printed = format!("{image:?}");
    assert!(!printed.contains("key"), "{printed}");
    assert!(printed.contains("sealed_len: 22"), "{printed}");
}
