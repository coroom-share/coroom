use coroom_codec::picture::{Format, Picture, prepare};
use coroom_transport::proto::control::{
    CHAT_ANIMATION_MAX_BYTES, CHAT_IMAGE_MAX_BYTES, CHAT_TAG_LEN, ChatImageFormat,
};

use super::super::{
    ChatImageFailure, ChatImageId, ChatImageState, ChatPicture, ChatPreview, check_picture,
    is_announced, picture_of, wire_image,
};
use super::sample;
use crate::remote::ChatError;

#[test]
fn an_identifier_reads_back_from_its_text() {
    let id = ChatImageId([0xab; 16]);
    let text = id.to_string();
    assert_eq!(text, "ab".repeat(16));
    assert_eq!(text.parse::<ChatImageId>(), Ok(id));
    assert_eq!(text.to_uppercase().parse::<ChatImageId>(), Ok(id));
    for wrong in ["", "abcd", "zz", &"ab".repeat(17), &"g".repeat(32)] {
        assert_eq!(
            wrong.parse::<ChatImageId>(),
            Err(ChatError::ImageInvalid),
            "{wrong:?}"
        );
    }
}

#[test]
fn a_picture_goes_out_only_as_what_its_file_says() {
    let good = sample();
    let len = good.bytes.len();
    assert_eq!(check_picture(&good), Ok(()));
    let image = wire_image(&good, [3; 16], [4; 32]);
    assert!(image.within_limits());
    assert_eq!(image.sealed_len as usize, len + CHAT_TAG_LEN);
    assert!(is_announced(&image, &good.bytes));
    let shown = picture_of(&image);
    assert_eq!(
        (shown.id, shown.bytes as usize),
        (ChatImageId([3; 16]), len)
    );
    assert_eq!((shown.width, shown.height), (64, 48));
    assert_eq!(shown.preview.rgb, good.preview.rgb);

    let mut large = good.clone();
    large.bytes.resize(CHAT_IMAGE_MAX_BYTES + 1, 0);
    assert_eq!(
        check_picture(&large),
        Err(ChatError::ImageTooLarge {
            bytes: CHAT_IMAGE_MAX_BYTES + 1
        })
    );
    let mut disguised = good.clone();
    disguised.format = match good.format {
        Format::Png => Format::Jpeg,
        Format::Jpeg | Format::Gif => Format::Png,
    };
    let mut wider = good.clone();
    wider.width += 1;
    let mut flat = good.clone();
    flat.height = 0;
    let mut torn = good.clone();
    torn.preview.rgb.pop();
    let mut cut = good.clone();
    cut.bytes.truncate(12);
    let mut other = good;
    other.bytes = b"GIF89a\x40\0\x30\0".to_vec();
    for (wrong, why) in [
        (disguised, "another container"),
        (wider, "another width"),
        (flat, "no height"),
        (torn, "a preview that is not its size"),
        (cut, "a file cut short"),
        (other, "a file of another kind"),
    ] {
        assert_eq!(check_picture(&wrong), Err(ChatError::ImageInvalid), "{why}");
    }
}

const TWO_FRAMES: [u8; 87] = [
    0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 0x02, 0x00, 0x02, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00,
    0xff, 0xff, 0xff, 0x21, 0xff, 0x0b, 0x4e, 0x45, 0x54, 0x53, 0x43, 0x41, 0x50, 0x45, 0x32, 0x2e,
    0x30, 0x03, 0x01, 0x00, 0x00, 0x00, 0x21, 0xf9, 0x04, 0x00, 0x0a, 0x00, 0x00, 0x00, 0x2c, 0x00,
    0x00, 0x00, 0x00, 0x02, 0x00, 0x02, 0x00, 0x00, 0x02, 0x03, 0x0c, 0x10, 0x05, 0x00, 0x21, 0xf9,
    0x04, 0x00, 0x14, 0x00, 0x00, 0x00, 0x2c, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00, 0x02, 0x00, 0x00,
    0x02, 0x03, 0x44, 0x02, 0x05, 0x00, 0x3b,
];

fn heavy_animation() -> Picture {
    let mut codes = Vec::new();
    for part in vec![5; 2048 * 512].chunks(126) {
        codes.push(0x80);
        codes.extend(part);
    }
    codes.push(0x81);
    let mut source = b"GIF89a\0\x08\0\x02\xe6\0\0".to_vec();
    source.extend([9; 3 * 128]);
    for _ in 0..2 {
        source.extend([0x21, 0xf9, 4, 0, 5, 0, 0, 0]);
        source.extend([0x2c, 0, 0, 0, 0, 0, 8, 0, 2, 0, 7]);
        for block in codes.chunks(255) {
            source.push(block.len() as u8);
            source.extend(block);
        }
        source.push(0);
    }
    source.push(0x3b);
    prepare(&source).expect("animation")
}

#[test]
fn an_animation_goes_out_as_a_gif_with_its_own_limit() {
    let animation = prepare(&TWO_FRAMES).expect("animation");
    assert_eq!(
        (animation.format, animation.width, animation.height),
        (Format::Gif, 2, 2)
    );
    assert_eq!(check_picture(&animation), Ok(()));
    let image = wire_image(&animation, [5; 16], [6; 32]);
    assert_eq!(image.format, ChatImageFormat::Gif);
    assert!(image.within_limits() && is_announced(&image, &animation.bytes));
    let mut still = image.clone();
    still.format = ChatImageFormat::Png;
    assert!(!is_announced(&still, &animation.bytes));
    let mut large = heavy_animation();
    assert!(large.bytes.len() > CHAT_IMAGE_MAX_BYTES);
    assert_eq!(check_picture(&large), Ok(()), "over a still, under a GIF");
    large.bytes.resize(CHAT_ANIMATION_MAX_BYTES + 1, 0);
    assert_eq!(
        check_picture(&large),
        Err(ChatError::ImageTooLarge {
            bytes: CHAT_ANIMATION_MAX_BYTES + 1
        })
    );
}

#[test]
fn a_picture_is_named_by_kind_size_and_identifier() {
    let shown = ChatPicture {
        id: ChatImageId([3; 16]),
        format: ChatImageFormat::Png,
        width: 640,
        height: 480,
        bytes: 2000,
        preview: ChatPreview {
            width: 1,
            height: 1,
            rgb: vec![0; 3],
        },
    };
    assert_eq!(
        shown.label(),
        format!("[image PNG 640x480 2 KB {}]", "03".repeat(16))
    );
}

#[test]
fn every_state_reads_as_a_sentence() {
    let states = [
        (
            ChatImageState::Sending {
                sent: 2048,
                total: 4000,
            },
            "sending, 2 of 4 KB",
        ),
        (ChatImageState::Waiting, "not downloaded yet"),
        (
            ChatImageState::Fetching {
                received: 1024,
                total: 1025,
            },
            "receiving, 1 of 2 KB",
        ),
        (ChatImageState::Ready, "ready"),
        (
            ChatImageState::Failed(ChatImageFailure::Send),
            "failed, it could not be sent",
        ),
        (
            ChatImageState::Failed(ChatImageFailure::Fetch),
            "failed, it could not be received",
        ),
        (
            ChatImageState::Failed(ChatImageFailure::Invalid),
            "failed, what arrived is not the image that was announced",
        ),
        (ChatImageState::Gone, "no longer available"),
    ];
    for (state, text) in states {
        assert_eq!(state.to_string(), text);
    }
}
