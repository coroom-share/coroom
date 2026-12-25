use coroom_session::codec::picture::{Format, Picture, prepare, prepare_rgba};
use coroom_session::remote::{ChatImageId, ChatImageState, ChatLine, RemoteSession, SessionEvent};
use crossbeam_channel::Receiver;

use crate::support::wait_event;

pub fn picture(width: u32, height: u32, seed: u32) -> Picture {
    let mut value = seed;
    let rgba: Vec<u8> = (0..width * height * 4)
        .map(|index| {
            if index % 4 == 3 {
                return u8::MAX;
            }
            value = value.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (value >> 24) as u8
        })
        .collect();
    prepare_rgba(width, height, &rgba).expect("picture")
}

const TWO_FRAMES: [u8; 87] = [
    0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 0x02, 0x00, 0x02, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00,
    0xff, 0xff, 0xff, 0x21, 0xff, 0x0b, 0x4e, 0x45, 0x54, 0x53, 0x43, 0x41, 0x50, 0x45, 0x32, 0x2e,
    0x30, 0x03, 0x01, 0x00, 0x00, 0x00, 0x21, 0xf9, 0x04, 0x00, 0x0a, 0x00, 0x00, 0x00, 0x2c, 0x00,
    0x00, 0x00, 0x00, 0x02, 0x00, 0x02, 0x00, 0x00, 0x02, 0x03, 0x0c, 0x10, 0x05, 0x00, 0x21, 0xf9,
    0x04, 0x00, 0x14, 0x00, 0x00, 0x00, 0x2c, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00, 0x02, 0x00, 0x00,
    0x02, 0x03, 0x44, 0x02, 0x05, 0x00, 0x3b,
];

pub fn animation() -> Picture {
    let animation = prepare(&TWO_FRAMES).expect("animation");
    assert_eq!(animation.format, Format::Gif);
    animation
}

pub fn message_with(events: &Receiver<SessionEvent>, id: ChatImageId) -> ChatLine {
    wait_event(events, "the message with the image", |event| match event {
        SessionEvent::ChatMessage(line)
            if line.image.as_ref().is_some_and(|image| image.id == id) =>
        {
            Some(line)
        }
        _ => None,
    })
}

pub fn ready(events: &Receiver<SessionEvent>, id: ChatImageId) -> Vec<ChatImageState> {
    let mut seen = Vec::new();
    wait_event(events, "the image to be ready", |event| match event {
        SessionEvent::ChatImage { id: other, state } if other == id => {
            seen.push(state);
            (state == ChatImageState::Ready).then_some(())
        }
        _ => None,
    });
    seen
}

pub fn has(session: &RemoteSession, id: ChatImageId, picture: &Picture) {
    assert_eq!(session.chat_image_state(id), Some(ChatImageState::Ready));
    assert_eq!(
        session.chat_image(id).as_deref(),
        Some(&picture.bytes),
        "the bytes that were sent"
    );
}
