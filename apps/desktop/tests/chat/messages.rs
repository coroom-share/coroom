use std::time::Duration;

use coroom_session::remote::ChatError;
use coroom_session::{Session, SessionError};

use crate::common::TestServer;
use crate::support::{
    chat_history, chat_messages, guest, guest_id, host, now_ms, room_code, serial, texts,
};

const GREETING: &str = "hi, can anyone read me? 👋";
const FROM_TWO: &str = "hi from two";
const FROM_THREE: &str = "and me from three\non two lines";
const WELCOME: &str = "welcome";

#[test]
fn a_messages_reach_everyone_with_the_right_author() {
    let _serial = serial();
    let server = TestServer::start();
    let mut host = host(server.config());
    let host_events = host.events();
    let code = room_code(&host);

    let mut first_account = server.config();
    first_account.quality_probe = Duration::from_secs(30);
    let mut first = guest(first_account, &code);
    let first_events = first.events();
    assert!(chat_history(&first_events).is_empty());
    let before = now_ms();
    host.send_chat(GREETING).expect("send");
    let waiting = chat_messages(&first_events, 1);
    assert_eq!(
        first.summary().frames_presented,
        0,
        "arrived before the video"
    );
    assert_eq!(waiting[0].text, GREETING);
    assert_eq!(
        (waiting[0].author.guest, waiting[0].author.name.as_str()),
        (0, "Player 1")
    );
    assert!(!waiting[0].own);
    let mine = chat_messages(&host_events, 1);
    assert!(mine[0].own && mine[0].author.guest == 0);
    assert_eq!(mine[0].at_unix_ms, waiting[0].at_unix_ms);
    assert!((before..=now_ms()).contains(&waiting[0].at_unix_ms));

    let mut second = guest(server.config(), &code);
    let second_events = second.events();
    let history = chat_history(&second_events);
    assert_eq!(texts(&history), [GREETING]);
    assert_eq!(history[0].author.name, "Player 1");
    let first_id = guest_id(&host, "Player 2");
    let second_id = guest_id(&host, "Player 3");

    first.send_chat(&format!("  {FROM_TWO}  ")).expect("send");
    second.send_chat(FROM_THREE).expect("send");
    host.send_chat(WELCOME).expect("send");
    let sent = [FROM_TWO, FROM_THREE, WELCOME];
    let at_host = chat_messages(&host_events, 3);
    let at_first = chat_messages(&first_events, 3);
    let at_second = chat_messages(&second_events, 3);
    let order = texts(&at_host);
    assert_eq!(texts(&at_first), order);
    assert_eq!(texts(&at_second), order);
    let mut sorted = order.clone();
    sorted.sort_unstable();
    let mut expected = sent.to_vec();
    expected.sort_unstable();
    assert_eq!(sorted, expected);
    for (index, line) in at_host.iter().enumerate() {
        let (guest, name) = match line.text.as_str() {
            FROM_TWO => (first_id.0, "Player 2"),
            FROM_THREE => (second_id.0, "Player 3"),
            _ => (0, ""),
        };
        assert_eq!(
            (line.author.guest, line.author.name.as_str()),
            (guest, name)
        );
        assert_eq!(line.own, guest == 0, "{line:?}");
        for (copy, me) in [
            (&at_first[index], first_id.0),
            (&at_second[index], second_id.0),
        ] {
            assert_eq!(copy.author.guest, guest);
            assert_eq!(copy.at_unix_ms, line.at_unix_ms);
            assert_eq!(copy.own, guest == me, "{copy:?}");
            let shown = if guest == 0 { "Player 1" } else { name };
            assert_eq!(copy.author.name, shown);
        }
    }
    assert!(
        at_host
            .windows(2)
            .all(|pair| pair[0].at_unix_ms <= pair[1].at_unix_ms)
    );

    for (text, reason) in [
        ("   ", ChatError::Empty),
        (&"a".repeat(2001)[..], ChatError::TooLong { chars: 2001 }),
    ] {
        assert_eq!(first.send_chat(text), Err(SessionError::Chat(reason)));
    }
    assert_eq!(host.clear_chat(), Ok(()));
    assert_eq!(first.clear_chat(), Err(SessionError::HostOnly));

    second.close();
    first.close();
    host.close();
    drop(server);
}
