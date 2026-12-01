use super::*;

#[test]
fn the_state_is_kept_alive_while_something_is_pressed() {
    let (link, mut sender, mut host) = pair();
    let start = Instant::now();
    sender.send(InputEvent::Key {
        code: 30,
        pressed: true,
    });
    let sent = || link.datagrams.lock().unwrap().len();
    std::thread::sleep(Duration::from_millis(250));
    let deadline = Instant::now() + Duration::from_secs(20);
    while sent() < 2 + REPEATS.len() {
        assert!(
            Instant::now() < deadline,
            "no keepalive goes out: {}",
            sent()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    let released = Instant::now();
    sender.send(InputEvent::Key {
        code: 30,
        pressed: false,
    });
    std::thread::sleep(Duration::from_millis(300));
    let released_packets = || {
        let mut host = InputCipher::from_pairwise(&secret(), Role::Host).unwrap();
        open_all(&link, &mut host)
            .into_iter()
            .filter(|(at, packet)| *at >= released && packet.state.keys.is_empty())
            .collect::<Vec<_>>()
    };
    let deadline = Instant::now() + Duration::from_secs(20);
    while released_packets().len() < 1 + REPEATS.len() {
        assert!(
            Instant::now() < deadline,
            "the release is not repeated: {:?}",
            released_packets()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    sender.stop();
    let packets = open_all(&link, &mut host);
    let pressed: Vec<&(Instant, InputPacket)> = packets
        .iter()
        .filter(|(_, packet)| packet.state.keys == vec![30])
        .collect();
    assert!(
        pressed.len() > REPEATS.len(),
        "{} packets with the key held",
        pressed.len()
    );
    timing_assert!(
        (5..=7).contains(&pressed.len()),
        "{} packets with the key held",
        pressed.len()
    );
    let keepalives = pressed
        .iter()
        .filter(|(at, _)| *at - start > REPEATS[2] + Duration::from_millis(30))
        .count();
    assert!(keepalives >= 1, "no keepalive with the key held");
    timing_assert!((1..=3).contains(&keepalives), "{keepalives} keepalives");
    for (index, pair) in pressed.windows(2).enumerate() {
        let gap = pair[1].0 - pair[0].0;
        timing_assert!(
            gap <= KEEPALIVE_PRESSED + Duration::from_millis(40),
            "gap {index} of {gap:?} with the key held"
        );
    }
    let empty: Vec<&(Instant, InputPacket)> = packets
        .iter()
        .filter(|(at, packet)| *at >= released && packet.state.keys.is_empty())
        .collect();
    assert!(empty.len() > REPEATS.len(), "{empty:?}");
    assert_eq!(
        empty[0].1.events,
        vec![InputEvent::Key {
            code: 30,
            pressed: false
        }],
        "the first without the key is the release: {empty:?}"
    );
    assert!(
        empty[1..=REPEATS.len()]
            .iter()
            .all(|(_, packet)| packet.events == empty[0].1.events),
        "then its repeats, the release again: {empty:?}"
    );
    assert!(
        empty[1 + REPEATS.len()..]
            .iter()
            .all(|(at, _)| *at - released >= KEEPALIVE_IDLE),
        "something else goes out before the idle keepalive: {empty:?}"
    );
    timing_assert!(
        empty
            .iter()
            .filter(|(at, _)| *at - released < KEEPALIVE_IDLE / 2)
            .count()
            == 1 + REPEATS.len(),
        "the release and its repeats did not go out in {:?}: {empty:?}",
        KEEPALIVE_IDLE / 2
    );
    let after: Vec<&(Instant, InputPacket)> =
        packets.iter().filter(|(at, _)| *at >= released).collect();
    assert!(after.len() > REPEATS.len(), "{after:?}");
    assert!(
        after.last().unwrap().1.state.keys.is_empty(),
        "the key is still held: {after:?}"
    );
    timing_assert!(
        after.len() == 1 + REPEATS.len()
            && after.iter().all(|(_, packet)| packet.state.keys.is_empty()),
        "after releasing: {after:?}"
    );
    let last = after.last().unwrap().0 - released;
    timing_assert!(
        last < Duration::from_millis(100),
        "the last repeat of the release at {last:?}"
    );
}
