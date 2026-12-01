use super::*;

fn key(pressed: bool) -> InputEvent {
    InputEvent::Key { code: 30, pressed }
}

#[test]
fn a_tap_goes_out_whole_in_every_datagram_of_its_repeats() {
    let (link, mut sender, mut host) = pair();
    sender.send(key(true));
    sender.send(key(false));
    let deadline = Instant::now() + Duration::from_secs(20);
    while sender.stats().repeats < REPEATS.len() as u64 {
        assert!(Instant::now() < deadline, "the tap is not repeated");
        std::thread::sleep(Duration::from_millis(1));
    }
    sender.send(InputEvent::MouseMove { dx: 1, dy: 0 });
    sender.stop();
    let packets = open_all(&link, &mut host);
    assert!(packets.len() > REPEATS.len(), "{packets:?}");
    let mut copies = [0usize; 2];
    for (_, packet) in &packets {
        assert!(packet.state.keys.is_empty() || packet.events == [key(true)]);
        let edges = packet.events.iter().filter(|event| !event.is_continuous());
        for (index, event) in edges.enumerate() {
            let number = usize::from(packet.edge_seq) + index;
            assert_eq!(*event, key(number == 0), "{packets:?}");
            copies[number] += 1;
        }
    }
    assert!(
        copies.iter().all(|count| *count > REPEATS.len()),
        "press and release went out in {copies:?} datagrams: {packets:?}"
    );
    let last = &packets[packets.len() - 1].1;
    assert_eq!(last.events, vec![InputEvent::MouseMove { dx: 1, dy: 0 }]);
    assert_eq!(last.edge_seq, 2, "both numbers are done: {packets:?}");
}
