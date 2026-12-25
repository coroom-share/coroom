use coroom_transport::crypto::chat::seal_image;
use coroom_transport::proto::control::{ChatImage, ChatImageFormat};

use super::super::arrival::{Mismatch, open_announced};
use super::super::wire_image;
use super::sample;

#[test]
fn what_arrives_opens_only_as_the_picture_that_was_announced() {
    let picture = sample();
    let sealed = seal_image(&picture.bytes).expect("seal");
    let image = wire_image(&picture, sealed.id, *sealed.key);
    let opened = open_announced(&image, &sealed.sealed);
    assert_eq!(opened.as_deref(), Ok(&picture.bytes[..]));

    let mut longer = sealed.sealed.clone();
    longer.push(0);
    assert_eq!(open_announced(&image, &longer), Err(Mismatch::Size));
    let shorter = &sealed.sealed[1..];
    assert_eq!(open_announced(&image, shorter), Err(Mismatch::Size));

    let mut changed = sealed.sealed.clone();
    changed[10] ^= 1;
    assert_eq!(open_announced(&image, &changed), Err(Mismatch::Key));
    let other_key = ChatImage {
        key: [9; 32],
        ..image.clone()
    };
    let refused = open_announced(&other_key, &sealed.sealed);
    assert_eq!(refused, Err(Mismatch::Key));
    let other_id = ChatImage {
        id: [9; 16],
        ..image.clone()
    };
    let refused = open_announced(&other_id, &sealed.sealed);
    assert_eq!(refused, Err(Mismatch::Key), "sealed for another identifier");

    let wider = ChatImage {
        width: image.width + 1,
        ..image.clone()
    };
    let refused = open_announced(&wider, &sealed.sealed);
    assert_eq!(refused, Err(Mismatch::Picture));
    let other_kind = ChatImage {
        format: ChatImageFormat::Gif,
        ..image.clone()
    };
    let refused = open_announced(&other_kind, &sealed.sealed);
    assert_eq!(refused, Err(Mismatch::Picture));
    let text = seal_image(b"not a picture").expect("seal");
    let lie = ChatImage {
        id: text.id,
        key: *text.key,
        sealed_len: text.sealed.len() as u32,
        ..image.clone()
    };
    assert_eq!(open_announced(&lie, &text.sealed), Err(Mismatch::Picture));
    for mismatch in [Mismatch::Size, Mismatch::Key, Mismatch::Picture] {
        assert!(mismatch.to_string().starts_with("its image"));
    }
}
