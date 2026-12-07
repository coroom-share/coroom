use std::time::{Duration, Instant};

use coroom_session::remote::SessionEvent;
use coroom_session::{Session, SessionError};
use coroom_transport::crypto::ChatKind;

use crate::common::TestServer;
use crate::support::{
    LIMIT, chat_history, chat_messages, guest, guest_id, host, room_code, serial, texts,
};

const BEFORE_KICK: &str = "they are about to kick me";
const HOST_BEFORE: &str = "before the kick";
const HOST_AFTER: &str = "after the kick";

#[test]
fn c_a_kicked_guest_cannot_read_what_comes_after() {
    let _serial = serial();
    let server = TestServer::start();
    let mut host = host(server.config());
    let host_events = host.events();
    let code = room_code(&host);
    let mut stays = guest(server.config(), &code);
    let stays_events = stays.events();
    let mut kicked = guest(server.config(), &code);
    let kicked_events = kicked.events();
    assert!(chat_history(&stays_events).is_empty());
    assert!(chat_history(&kicked_events).is_empty());

    kicked.send_chat(BEFORE_KICK).expect("send");
    assert_eq!(texts(&chat_messages(&host_events, 1)), [BEFORE_KICK]);
    host.send_chat(HOST_BEFORE).expect("send");
    assert_eq!(texts(&chat_messages(&host_events, 1)), [HOST_BEFORE]);
    for events in [&stays_events, &kicked_events] {
        assert_eq!(texts(&chat_messages(events, 2)), [BEFORE_KICK, HOST_BEFORE]);
    }
    let before = host.chat_epoch().expect("epoch");
    assert_eq!(kicked.chat_epoch(), Some(before));

    host.kick(guest_id(&host, "Player 3")).expect("kick");
    assert!(kicked.wait(LIMIT), "the kicked guest is still running");
    assert_eq!(kicked.end_reason(), Some(SessionError::Removed));
    let deadline = Instant::now() + LIMIT;
    while host.chat_epoch() == Some(before) || !host.guests().iter().all(|g| g.name != "Player 3") {
        assert!(Instant::now() < deadline, "the chat epoch did not change");
        std::thread::sleep(Duration::from_millis(20));
    }
    host.send_chat(HOST_AFTER).expect("send");
    assert_eq!(texts(&chat_messages(&stays_events, 1)), [HOST_AFTER]);
    let late: Vec<SessionEvent> = kicked_events.try_iter().collect();
    assert!(
        !late
            .iter()
            .any(|event| matches!(event, SessionEvent::ChatMessage(_))),
        "the kicked guest receives nothing: {late:?}"
    );
    assert!(kicked.send_chat("am I still here?").is_err());

    let new = host.chat_key().expect("key");
    assert!(new.epoch() > before);
    assert_eq!(stays.chat_epoch(), Some(new.epoch()));
    let old = kicked.chat_key().expect("its last key");
    assert_eq!(old.epoch(), before);
    let host_leaf = host.own_leaf().expect("the host's leaf");
    let sealed = new
        .seal(ChatKind::Message, host_leaf, u64::MAX, b"secret")
        .expect("seal");
    assert!(
        old.open(ChatKind::Message, host_leaf, u64::MAX, &sealed)
            .is_err()
    );
    let stays_key = stays.chat_key().expect("key");
    assert_eq!(
        stays_key
            .open(ChatKind::Message, host_leaf, u64::MAX, &sealed)
            .expect("the one who stays can")
            .as_slice(),
        b"secret"
    );

    let mut newcomer = guest(server.config(), &code);
    let history = chat_history(&newcomer.events());
    assert_eq!(texts(&history), [BEFORE_KICK, HOST_BEFORE, HOST_AFTER]);
    assert_eq!(history[0].author.name, "Player 3");

    newcomer.close();
    kicked.close();
    stays.close();
    host.close();
    drop(server);
}
