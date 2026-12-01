use super::*;

pub(crate) fn wait_move(
    events: &crossbeam_channel::Receiver<SessionEvent>,
    who: &str,
) -> (String, String) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if let Ok(SessionEvent::MoveToRoom { code, host_name }) =
            events.recv_timeout(Duration::from_millis(100))
        {
            return (code, host_name);
        }
    }
    panic!("{who} did not get the room change");
}

#[test]
pub(crate) fn r_the_host_hands_the_room_over() {
    use coroom_session::capture::idle::IdleCapturer;
    let _serial = serial();
    let server = TestServer::start();
    let mut a = host(server.config());
    let a_events = a.events();
    let code = room_code(&a);
    let mut b = guest(server.config(), &code, None);
    let b_events = b.events();
    let mut c = guest(server.config(), &code, None);
    let c_events = c.events();
    wait_until("both guests", Duration::from_secs(15), || {
        a.guests().iter().filter(|g| g.path.is_some()).count() == 2
    });
    let b_id = a
        .guests()
        .iter()
        .find(|status| status.fingerprint == b.fingerprint())
        .map(|status| status.guest)
        .expect("B");
    a.offer_handoff(b_id).expect("ofrecer");
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        assert!(Instant::now() < deadline, "B did not get the offer");
        if let Ok(SessionEvent::HandoffOffered) = b_events.recv_timeout(Duration::from_millis(100))
        {
            break;
        }
    }
    let b_account = server.config();
    let mut new_host = RemoteSession::host(
        b_account.identity,
        b_account.config,
        Box::new(IdleCapturer::new()),
        EncoderSet::openh264(),
        video(None),
        Arc::new(LatencyLedger::new()),
    );
    new_host.start().expect("B's room");
    let new_code = room_code(&new_host);
    b.reply_handoff(Some(new_code.clone())).expect("contestar");
    let deadline = Instant::now() + Duration::from_secs(20);
    let reply = loop {
        assert!(Instant::now() < deadline, "A did not get the answer");
        if let Ok(SessionEvent::HandoffReply { guest, code }) =
            a_events.recv_timeout(Duration::from_millis(100))
        {
            break (guest, code);
        }
    };
    assert_eq!(reply, (b_id, Some(new_code.clone())));
    let waiter = a.move_to_room(&new_code, "Bea").expect("mover");
    let moved = (new_code.clone(), "Bea".to_owned());
    assert_eq!(wait_move(&c_events, "C"), moved);
    assert_eq!(wait_move(&b_events, "B"), moved);
    let mut d = guest(server.config(), &code, None);
    let d_events = d.events();
    assert_eq!(wait_move(&d_events, "D"), moved);
    assert!(
        !waiter.wait(Duration::from_millis(300)),
        "there are still guests"
    );
    c.close();
    b.close();
    d.close();
    assert!(
        waiter.wait(Duration::from_secs(15)),
        "the guests left A's room"
    );
    a.close();
    let mut c2 = guest(server.config(), &new_code, None);
    let mut a2 = guest(server.config(), &new_code, None);
    wait_until("A and C in B's room", Duration::from_secs(15), || {
        new_host
            .guests()
            .iter()
            .filter(|g| g.path.is_some())
            .count()
            == 2
    });
    c2.close();
    a2.close();
    new_host.close();
    drop(server);
}
