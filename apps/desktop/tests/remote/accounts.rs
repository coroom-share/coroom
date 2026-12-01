use super::*;

#[test]
pub(crate) fn h_accounts_name_the_members_and_friends_get_invitations() {
    let _serial = serial();
    let server = TestServer::start();
    let host_account = server.config();
    let guest_account = server.config();
    let friend = server.config();
    server.befriend(&host_account, &friend);
    let (guest_user, guest_name) = (guest_account.user, guest_account.username.clone());
    let friend_user = friend.user;
    let host = host(host_account);
    let code = room_code(&host);

    let (friend_endpoint, mut friend_signal) = server.runtime.block_on(async {
        let endpoint = coroom_transport::Endpoint::bind(
            &friend.identity,
            Some("127.0.0.1:0".parse().expect("address")),
            coroom_transport::EndpointOptions::default(),
        )
        .expect("endpoint");
        let signal = coroom_transport::SignalClient::connect(
            &friend.config.server_url,
            &friend.config.token,
            &endpoint,
            &friend.config.trust,
        )
        .await
        .expect("the friend's signaling");
        (endpoint, signal)
    });

    let guest = guest(guest_account, &code, Some(60));
    wait_until("the connection", Duration::from_secs(15), || {
        host.guests().first().is_some_and(|g| g.path.is_some())
    });
    let status = host.guests()[0].clone();
    assert_eq!(status.user, guest_user);
    assert_eq!(status.name, "Player 2", "display name of {guest_name}");
    let link = guest.link().expect("link");
    assert_eq!(link.peer_name, "Player 1");
    let events = host.events();
    host.invite(guest_user).expect("invite");
    host.invite(friend_user).expect("invite");
    let mut warned = false;
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline && !warned {
        warned = matches!(
            events.recv_timeout(Duration::from_millis(100)),
            Ok(SessionEvent::Warning(_))
        );
    }
    assert!(warned, "warning for inviting someone who is not a friend");
    let invited = server.runtime.block_on(async {
        loop {
            let message = tokio::time::timeout(Duration::from_secs(20), friend_signal.next_event())
                .await
                .expect("invitation in time")
                .expect("signaling")
                .expect("open");
            if let coroom_transport::proto::signal::SignalMessage::Invited {
                from_name, code, ..
            } = message
            {
                break (from_name, code);
            }
        }
    });
    assert_eq!(invited, ("Player 1".to_owned(), code));
    friend_signal.close();
    friend_endpoint.close();
    let (_summary, _guest, _host) = finish(guest, host);
    drop(server);
}

#[test]
pub(crate) fn i_the_dev_token_mode_still_works_without_accounts() {
    let _serial = serial();
    let server = TestServer::start_dev();
    let host = host(server.config());
    let code = room_code(&host);
    let guest = guest(server.config(), &code, Some(60));
    let (summary, guest, _host) = finish(guest, host);
    assert!(summary.frames_presented >= 60, "{summary}");
    assert_eq!(
        guest.link().map(|link| link.peer_name),
        Some("development".to_owned())
    );
    drop(server);
}

pub(crate) fn wait_members(
    events: &crossbeam_channel::Receiver<SessionEvent>,
    count: usize,
) -> Vec<coroom_session::remote::RoomMember> {
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if let Ok(SessionEvent::Members(members)) = events.recv_timeout(Duration::from_millis(100))
            && members.len() == count
        {
            return members;
        }
    }
    panic!("the list of {count} members did not arrive");
}

#[test]
pub(crate) fn o_guests_learn_who_is_in_the_room() {
    let _serial = serial();
    let server = TestServer::start();
    let mut host = host(server.config());
    let code = room_code(&host);
    let mut first = guest(server.config(), &code, None);
    let first_events = first.events();
    let members = wait_members(&first_events, 2);
    let names: Vec<(&str, bool)> = members.iter().map(|m| (m.name.as_str(), m.you)).collect();
    assert_eq!(names, [("Player 1", false), ("Player 2", true)]);
    assert_eq!(members[0].guest, 0, "the host is 0 in VoiceState");

    let mut second = guest(server.config(), &code, None);
    let members = wait_members(&first_events, 3);
    assert!(
        members
            .iter()
            .any(|m| m.name == "Player 3" && !m.you && m.guest != 0)
    );
    let third = members
        .iter()
        .find(|m| m.name == "Player 3")
        .expect("Player 3");
    first.audio().set_voice_muted(third.leaf, true);
    assert!(first.audio().voice_muted(third.leaf));
    assert!(!second.audio().voice_muted(third.leaf));

    second.close();
    let members = wait_members(&first_events, 2);
    assert!(members.iter().all(|m| m.name != "Player 3"));
    first.close();
    host.close();
    drop(server);
}
