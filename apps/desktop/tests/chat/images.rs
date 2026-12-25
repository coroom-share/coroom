use coroom_session::Session;
use coroom_session::remote::{ChatImageId, ChatImageState, SessionEvent};
use coroom_session::transport::Path;

use crate::common::TestServer;
use crate::pictures::{animation, has, message_with, picture, ready};
use crate::support::{chat_history, guest, host, room_code, serial, wait_event};

fn exchange(relayed: bool) {
    let _serial = serial();
    let server = TestServer::start();
    let mut host = host(server.config());
    let host_events = host.events();
    let code = room_code(&host);
    let mut account = server.config();
    account.force_relay = relayed;
    let mut first = guest(account, &code);
    let first_events = first.events();
    assert!(chat_history(&first_events).is_empty());
    if relayed {
        let path = host.guests().first().and_then(|status| status.path);
        assert_eq!(path, Some(Path::Relayed));
    }

    let still = picture(320, 240, 1);
    assert!(still.bytes.len() > 40_000, "{}", still.bytes.len());
    let id = first.send_chat_image(&still, "  look  ").expect("send");
    let line = message_with(&first_events, id);
    assert!(line.own);
    assert_eq!(line.text, "look");
    let shown = line.image.expect("image");
    assert_eq!((shown.width, shown.height), (320, 240));
    assert_eq!(shown.bytes as usize, still.bytes.len());
    assert_eq!(shown.preview.rgb, still.preview.rgb);
    ready(&first_events, id);
    has(&first, id, &still);
    let at_host = message_with(&host_events, id);
    assert!(!at_host.own && at_host.author.name == "Player 2");
    ready(&host_events, id);
    has(&host, id, &still);

    let moving = animation();
    let gif = first.send_chat_image(&moving, "").expect("send");
    assert_eq!(
        message_with(&first_events, gif)
            .image
            .map(|image| image.format.to_string()),
        Some("GIF".to_owned())
    );
    ready(&host_events, gif);
    has(&host, gif, &moving);

    let second = picture(400, 300, 2);
    let from_host = host.send_chat_image(&second, "").expect("send");
    assert!(message_with(&host_events, from_host).own);
    has(&host, from_host, &second);
    let line = message_with(&first_events, from_host);
    assert_eq!((line.text.as_str(), line.own), ("", false));
    let states = ready(&first_events, from_host);
    assert!(
        matches!(
            states.first(),
            Some(ChatImageState::Fetching { received: 0, .. })
        ),
        "{states:?}"
    );
    has(&first, from_host, &second);

    let mut late = guest(server.config(), &code);
    let late_events = late.events();
    let history = chat_history(&late_events);
    let ids: Vec<ChatImageId> = history
        .iter()
        .filter_map(|line| line.image.as_ref().map(|image| image.id))
        .collect();
    assert_eq!(ids, [id, gif, from_host]);
    let mut waiting = vec![id, gif, from_host];
    while !waiting.is_empty() {
        wait_event(&late_events, "the images of the history", |event| {
            match event {
                SessionEvent::ChatImage {
                    id,
                    state: ChatImageState::Ready,
                } => waiting.retain(|other| *other != id),
                SessionEvent::ChatImage { state, .. } => assert!(
                    matches!(state, ChatImageState::Fetching { .. }),
                    "{state:?}"
                ),
                _ => return None,
            }
            Some(())
        });
    }
    has(&late, id, &still);
    has(&late, from_host, &second);
    has(&late, gif, &moving);

    assert_eq!(host.clear_chat(), Ok(()));
    for (session, events) in [(&first, &first_events), (&late, &late_events)] {
        wait_event(events, "the chat to be cleared", |event| {
            matches!(event, SessionEvent::ChatCleared).then_some(())
        });
        assert_eq!(session.chat_image(id), None);
        assert_eq!(session.chat_image_state(from_host), None);
    }
    wait_event(&host_events, "the chat to be cleared", |event| {
        matches!(event, SessionEvent::ChatCleared).then_some(())
    });
    assert_eq!(host.chat_image(id), None);
    assert_eq!(host.chat_image_state(id), None);

    late.close();
    first.close();
    host.close();
    drop(server);
}

#[test]
fn c_images_reach_everyone_and_late_guests_bring_them() {
    exchange(false);
}

#[test]
fn c_images_cross_the_relay_too() {
    exchange(true);
}
