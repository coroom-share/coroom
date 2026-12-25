use coroom_session::codec::picture::Format;
use coroom_session::remote::{ChatError, ChatImageId, SessionEvent};
use coroom_session::{Session, SessionError};

use crate::common::TestServer;
use crate::pictures::{message_with, picture};
use crate::support::{chat_history, guest, host, room_code, serial, wait_event};

#[test]
fn c_what_is_not_an_image_within_the_limits_is_not_sent() {
    let _serial = serial();
    let server = TestServer::start();
    let mut host = host(server.config());
    let host_events = host.events();
    let code = room_code(&host);
    let mut first = guest(server.config(), &code);
    let first_events = first.events();
    assert!(chat_history(&first_events).is_empty());

    let small = picture(48, 32, 6);
    let mut large = small.clone();
    large.bytes.resize((2 << 20) + 1, 0);
    let mut disguised = small.clone();
    disguised.format = match small.format {
        Format::Png => Format::Jpeg,
        Format::Jpeg | Format::Gif => Format::Png,
    };
    for session in [&host, &first] {
        assert_eq!(
            session.send_chat_image(&large, ""),
            Err(SessionError::Chat(ChatError::ImageTooLarge {
                bytes: (2 << 20) + 1
            }))
        );
        assert_eq!(
            session.send_chat_image(&disguised, ""),
            Err(SessionError::Chat(ChatError::ImageInvalid))
        );
        let long = "a".repeat(2001);
        assert_eq!(
            session.send_chat_image(&small, &long),
            Err(SessionError::Chat(ChatError::TooLong { chars: 2001 }))
        );
    }
    let mut sent = Vec::new();
    for _ in 0..8 {
        sent.push(first.send_chat_image(&small, "").expect("send"));
    }
    match first.send_chat_image(&small, "") {
        Err(SessionError::Chat(ChatError::TooManyImages { wait_secs })) => {
            assert!((1..=60).contains(&wait_secs), "{wait_secs}");
        }
        other => panic!("expected the image limit: {other:?}"),
    }
    for id in &sent {
        let line = message_with(&host_events, *id);
        assert_eq!(line.author.name, "Player 2");
    }
    let mut arrived: Vec<ChatImageId> = Vec::new();
    while arrived.len() < sent.len() {
        arrived.push(wait_event(
            &first_events,
            "my own images back",
            |event| match event {
                SessionEvent::ChatMessage(line) => line.image.map(|image| image.id),
                _ => None,
            },
        ));
    }
    assert_eq!(arrived, sent, "in the order they were sent");

    first.close();
    host.close();
    drop(server);
}
