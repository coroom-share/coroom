use coroom_session::remote::{CHAT_RATE_MESSAGES, ChatError, ChatLine, SessionEvent};
use coroom_session::{Session, SessionError};

use crate::common::TestServer;
use crate::support::{
    HISTORY, chat_history, chat_messages, guest, host, room_code, send_when_allowed, serial, texts,
    wait_event,
};

#[test]
fn b_late_guests_get_the_last_fifty_and_the_rate_limit_holds() {
    let _serial = serial();
    let server = TestServer::start();
    let mut host = host(server.config());
    let host_events = host.events();
    let code = room_code(&host);
    let mut first = guest(server.config(), &code);
    let first_events = first.events();
    let mut second = guest(server.config(), &code);
    let second_events = second.events();
    assert!(chat_history(&first_events).is_empty());
    assert!(chat_history(&second_events).is_empty());

    let senders = [("host", &host), ("two", &first), ("three", &second)];
    for (who, session) in senders {
        for i in 0..CHAT_RATE_MESSAGES {
            session
                .send_chat(&format!("{who} {i}"))
                .unwrap_or_else(|err| panic!("{who} {i}: {err}"));
        }
        match session.send_chat(&format!("{who} extra")) {
            Err(SessionError::Chat(ChatError::TooFast { wait_secs })) => {
                assert!(wait_secs >= 1, "{who}: wait {wait_secs} s");
            }
            other => panic!("{who}: expected the rate limit: {other:?}"),
        }
    }
    let first_round = chat_messages(&host_events, 3 * CHAT_RATE_MESSAGES);
    assert!(
        texts(&first_round)
            .iter()
            .all(|text| !text.contains("extra"))
    );

    let mut second_round = Vec::new();
    for (who, session) in senders {
        let count = if who == "three" {
            2
        } else {
            CHAT_RATE_MESSAGES
        };
        for i in 0..count {
            let text = format!("{who} again {i}");
            send_when_allowed(session, &text);
            second_round.push(text);
        }
    }
    let rest = chat_messages(&host_events, second_round.len());
    let mut all: Vec<ChatLine> = first_round;
    all.extend(rest);
    assert_eq!(all.len(), 52);
    assert!(texts(&all).iter().all(|text| !text.contains("extra")));
    for events in [&first_events, &second_events] {
        assert_eq!(texts(&chat_messages(events, all.len())), texts(&all));
    }

    let mut late = guest(server.config(), &code);
    let late_events = late.events();
    let history = chat_history(&late_events);
    assert_eq!(history.len(), HISTORY);
    assert_eq!(texts(&history), texts(&all[all.len() - HISTORY..]));
    for (got, sent) in history.iter().zip(&all[all.len() - HISTORY..]) {
        assert_eq!(got.author.guest, sent.author.guest);
        assert_eq!(got.at_unix_ms, sent.at_unix_ms);
        assert!(!got.own);
    }
    assert!(history.iter().any(|line| line.author.name == "Player 1"));
    assert!(history.iter().any(|line| line.author.name == "Player 2"));

    host.clear_chat().expect("clear");
    for events in [&host_events, &first_events, &second_events, &late_events] {
        wait_event(events, "the cleared chat", |event| {
            matches!(event, SessionEvent::ChatCleared).then_some(())
        });
    }
    let mut after = guest(server.config(), &code);
    assert!(chat_history(&after.events()).is_empty());

    after.close();
    late.close();
    second.close();
    first.close();
    host.close();
    drop(server);
}
