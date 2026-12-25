use coroom_session::Session;
use coroom_session::remote::ChatImageState;

use crate::common::TestServer;
use crate::pictures::{has, message_with, picture, ready};
use crate::support::{chat_history, guest, host, room_code, serial};

#[test]
fn c_an_old_image_of_the_history_waits_until_it_is_asked_for() {
    let _serial = serial();
    let server = TestServer::start();
    let mut host = host(server.config());
    let host_events = host.events();
    let code = room_code(&host);
    let mut first = guest(server.config(), &code);
    let first_events = first.events();
    assert!(chat_history(&first_events).is_empty());

    let small = picture(48, 32, 9);
    let mut sent = Vec::new();
    for _ in 0..8 {
        sent.push(first.send_chat_image(&small, "").expect("send"));
    }
    for id in &sent {
        message_with(&host_events, *id);
    }
    let newest = host.send_chat_image(&small, "").expect("send");
    message_with(&host_events, newest);

    let mut late = guest(server.config(), &code);
    let late_events = late.events();
    assert_eq!(chat_history(&late_events).len(), 9);
    let (oldest, second) = (sent[0], sent[1]);
    ready(&late_events, second);
    assert_eq!(late.chat_image_state(newest), Some(ChatImageState::Ready));
    assert_eq!(late.chat_image_state(oldest), Some(ChatImageState::Waiting));
    assert!(late.chat_image(oldest).is_none(), "not brought by itself");

    assert!(late.fetch_chat_image(oldest));
    let seen = ready(&late_events, oldest);
    assert_eq!(seen.first(), Some(&ChatImageState::Waiting), "{seen:?}");
    has(&late, oldest, &small);
    assert!(!late.fetch_chat_image(oldest), "it is here");

    late.close();
    first.close();
    host.close();
    drop(server);
}
