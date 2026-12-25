use super::*;

#[test]
fn a_session_that_never_reached_the_room_has_no_summary() {
    let empty = LatencyLedger::new().summary();
    let failed = Ended::new(empty.clone(), Some("the room does not exist".to_owned()));
    assert!(failed.summary.is_none());
    assert_eq!(failed.error.as_deref(), Some("the room does not exist"));
    assert!(Ended::new(empty, None).summary.is_some());
    let closed = Ended::failed("the host closed the room".to_owned());
    assert!(closed.summary.is_none());
    assert_eq!(closed.error.as_deref(), Some("the host closed the room"));
}

#[test]
fn identities_persist_in_the_data_directory() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let (first, place) = load_identity(Some(dir.path()), true).expect("identity");
    assert!(place.ends_with("identity.p8"), "{place}");
    let (second, _) = load_identity(Some(dir.path()), true).expect("identity");
    assert_eq!(first.public_key(), second.public_key());
}

fn net() -> NetOptions {
    NetOptions {
        server: Some("https://coroom.example.com".to_owned()),
        dev_token: Some("change-me".to_owned()),
        trust_fingerprint: Some("AB:".repeat(31) + "AB"),
        force_relay: true,
        port_mapping: true,
        data_dir: None,
        headless: true,
        local_port: None,
        #[cfg(debug_assertions)]
        insecure_no_sframe: false,
    }
}

#[test]
fn fingerprints_are_normalised_and_checked() {
    let config = remote_config(&net()).expect("configuration");
    assert!(config.force_relay);
    match config.trust {
        coroom_transport::ServerTrust::Fingerprint(fingerprint) => {
            assert_eq!(fingerprint, "ab".repeat(32))
        }
        other => panic!("expected a fingerprint: {other:?}"),
    }
    let bad = NetOptions {
        trust_fingerprint: Some("1234".to_owned()),
        ..net()
    };
    assert!(remote_config(&bad).is_err());
    let dir = tempfile::tempdir().expect("temporary directory");
    let no_login = NetOptions {
        dev_token: None,
        data_dir: Some(dir.path().to_owned()),
        ..net()
    };
    let err = remote_config(&no_login).expect_err("no session");
    assert!(err.contains("coroom login"), "{err}");
}

#[test]
fn console_commands_parse_with_clear_errors() {
    assert_eq!(parse_console("   "), Ok(None));
    assert_eq!(parse_console("list"), Ok(Some(ConsoleCommand::List)));
    assert_eq!(parse_console("help"), Ok(Some(ConsoleCommand::Help)));
    assert_eq!(
        parse_console("allow 3 kbm"),
        Ok(Some(ConsoleCommand::Allow(3, Grant::KeyboardMouse)))
    );
    assert_eq!(
        parse_console("allow 3 pad 2"),
        Ok(Some(ConsoleCommand::Allow(3, Grant::Pad(2))))
    );
    assert_eq!(
        parse_console("deny 3 pad"),
        Ok(Some(ConsoleCommand::Deny(3, Revoke::Pad)))
    );
    assert_eq!(
        parse_console("deny 3 raw"),
        Ok(Some(ConsoleCommand::Deny(3, Revoke::Raw)))
    );
    assert_eq!(
        parse_console("allow 3 raw"),
        Ok(Some(ConsoleCommand::Allow(3, Grant::Raw)))
    );
    assert_eq!(
        parse_console("  kick 7 "),
        Ok(Some(ConsoleCommand::Kick(7)))
    );
    assert_eq!(parse_console("pause"), Ok(Some(ConsoleCommand::Pause)));
    assert_eq!(parse_console("resume"), Ok(Some(ConsoleCommand::Resume)));
    assert_eq!(parse_console("quit"), Ok(Some(ConsoleCommand::Quit)));
    let err = |line: &str| parse_console(line).expect_err(line);
    assert!(err("allow three kbm").contains("not a guest number"));
    assert!(err("allow 3 pad").contains("slot"));
    assert!(err("allow 3 fly").contains("kbm, pad, raw or voice"));
    assert!(err("dance").contains("help"));
    assert!(err("kick 1 2").contains("extra"));
    assert!(err("kick").contains("missing"));
    assert_eq!(
        parse_console("invite ana"),
        Ok(Some(ConsoleCommand::Invite("ana".to_owned())))
    );
    assert!(err("invite").contains("NAME"));
    assert!(CONSOLE_HELP.contains("allow N pad SLOT"));
    assert_eq!(
        parse_console("say  hi,   shall we start? 🎮 "),
        Ok(Some(ConsoleCommand::Say(
            "hi,   shall we start? 🎮".to_owned()
        )))
    );
    assert_eq!(
        parse_console("SAY kick 3"),
        Ok(Some(ConsoleCommand::Say("kick 3".to_owned())))
    );
    assert!(err("say").contains("say TEXT"));
    assert!(err("say    ").contains("the text is missing"));
    assert_eq!(
        parse_console("clear-chat"),
        Ok(Some(ConsoleCommand::ClearChat))
    );
    assert!(err("clear-chat now").contains("extra"));
    assert!(CONSOLE_HELP.contains("say TEXT") && CONSOLE_HELP.contains("clear-chat"));
}

#[test]
fn the_join_console_says_and_quits() {
    assert_eq!(
        parse_join_console("say buenas noches"),
        Ok(JoinCommand::Say("buenas noches".to_owned()))
    );
    assert_eq!(parse_join_console(""), Ok(JoinCommand::Quit));
    assert_eq!(parse_join_console("  quit "), Ok(JoinCommand::Quit));
    assert_eq!(parse_join_console("help"), Ok(JoinCommand::Help));
    assert!(
        parse_join_console("kick 2")
            .unwrap_err()
            .contains("unknown command")
    );
    assert!(parse_join_console("say").unwrap_err().contains("say TEXT"));
    assert!(JOIN_CONSOLE_HELP.contains("say TEXT"));
}

#[test]
fn chat_lines_carry_the_local_time() {
    use coroom_session::remote::ChatAuthor;
    let line = ChatLine {
        author: ChatAuthor {
            guest: 3,
            leaf: 2,
            name: "Bruno".to_owned(),
        },
        text: "text".to_owned(),
        at_unix_ms: 1_782_907_200_000,
        own: false,
        image: None,
    };
    let offset = crate::localtime::utc_offset(1_782_907_200);
    let expected = format!(
        "[{}] Bruno: text",
        crate::localtime::hhmm(1_782_907_200, offset)
    );
    assert_eq!(chat_line(&line), expected);
    assert_eq!(
        describe_event(&SessionEvent::ChatMessage(line.clone())),
        expected
    );
    let history = describe_event(&SessionEvent::ChatHistory {
        messages: vec![line.clone(), line],
    });
    assert_eq!(
        history,
        format!("Chat history (2 messages):\n  {expected}\n  {expected}")
    );
    assert_eq!(
        describe_event(&SessionEvent::ChatCleared),
        "The host cleared the chat."
    );
}

mod more;
mod picture;
