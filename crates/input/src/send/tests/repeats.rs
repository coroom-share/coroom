use super::*;

#[test]
fn a_state_change_is_repeated_when_nothing_else_goes_out() {
    let (link, mut sender, mut host) = pair();
    let pressed_at = Instant::now();
    sender.send(InputEvent::Key {
        code: 30,
        pressed: true,
    });
    std::thread::sleep(Duration::from_millis(60));
    let deadline = Instant::now() + Duration::from_secs(20);
    while sender.stats().repeats == 0 {
        assert!(Instant::now() < deadline, "the state is not repeated");
        std::thread::sleep(Duration::from_millis(1));
    }
    sender.send(InputEvent::MouseMove { dx: 1, dy: 0 });
    std::thread::sleep(Duration::from_millis(60));
    sender.stop();
    let packets = open_all(&link, &mut host);
    assert_eq!(
        packets[0].1.events,
        vec![InputEvent::Key {
            code: 30,
            pressed: true
        }]
    );
    let moved = packets
        .iter()
        .position(|(_, packet)| {
            packet
                .events
                .iter()
                .any(|event| matches!(event, InputEvent::MouseMove { .. }))
        })
        .expect("the motion goes out");
    assert_eq!(
        packets[moved].1.events,
        vec![InputEvent::MouseMove { dx: 1, dy: 0 }]
    );
    assert_eq!(packets[moved].1.state.motion, (1, 0));
    assert!(moved >= 2, "no repeat before the motion: {packets:?}");
    for (index, (_, packet)) in packets.iter().enumerate().skip(1) {
        if index <= REPEATS.len() {
            assert_eq!(packet.events, packets[0].1.events, "repeat {index}");
            assert_eq!(packet.edge_seq, packets[0].1.edge_seq, "repeat {index}");
        } else if index != moved {
            assert!(packet.events.is_empty(), "repeat {index}: {packet:?}");
        }
        assert_eq!(packet.state.keys, vec![30]);
    }
    for (index, (at, _)) in packets
        .iter()
        .enumerate()
        .take(moved.min(REPEATS.len() + 1))
        .skip(1)
    {
        let since = *at - packets[0].0;
        let expected = REPEATS[index - 1];
        let since_pressed = *at - pressed_at;
        assert!(
            since_pressed >= expected,
            "repeat {index} too early, {since_pressed:?} after the key (expected \
             {expected:?})"
        );
        timing_assert!(
            since < expected + Duration::from_millis(15),
            "repeat {index} at {since:?} (expected {expected:?})"
        );
    }
    timing_assert!(
        packets.len() == 1 + REPEATS.len() + 1 && moved == REPEATS.len() + 1,
        "{} datagrams, the motion in number {moved}: {packets:?}",
        packets.len()
    );
    let repeats = sender.stats().repeats;
    timing_assert!(
        repeats == REPEATS.len() as u64,
        "{repeats} repeats, {} expected",
        REPEATS.len()
    );
}

#[test]
fn texts_are_repeated_with_their_numbers() {
    let (link, mut sender, mut host) = pair();
    sender.send(InputEvent::Text { ch: '\u{f1}' });
    let deadline = Instant::now() + Duration::from_secs(20);
    while sender.stats().repeats < REPEATS.len() as u64 {
        assert!(Instant::now() < deadline, "the text is not repeated");
        std::thread::sleep(Duration::from_millis(1));
    }
    sender.send(InputEvent::Text { ch: 'a' });
    sender.send(InputEvent::Key {
        code: 30,
        pressed: true,
    });
    let deadline = Instant::now() + Duration::from_secs(20);
    while sender.stats().repeats < 2 * REPEATS.len() as u64 {
        assert!(Instant::now() < deadline, "the second text is not repeated");
        std::thread::sleep(Duration::from_millis(1));
    }
    sender.stop();
    let packets = open_all(&link, &mut host);
    let mut by_seq = BTreeMap::new();
    let mut copies = BTreeMap::new();
    for (_, packet) in &packets {
        let texts = packet.events.iter().filter_map(|event| match event {
            InputEvent::Text { ch } => Some(*ch),
            _ => None,
        });
        for (index, ch) in texts.enumerate() {
            let seq = packet.edge_seq.wrapping_add(index as u16);
            assert_eq!(*by_seq.entry(seq).or_insert(ch), ch, "{packets:?}");
            *copies.entry(seq).or_insert(0usize) += 1;
        }
    }
    assert_eq!(
        by_seq.into_iter().collect::<Vec<_>>(),
        vec![(0, '\u{f1}'), (1, 'a')]
    );
    for (seq, count) in copies {
        assert!(
            count > REPEATS.len(),
            "text {seq} went out in {count} datagrams: {packets:?}"
        );
    }
    assert_eq!(packets[0].1.events, vec![InputEvent::Text { ch: '\u{f1}' }]);
    let with_key = packets
        .iter()
        .find(|(_, packet)| {
            packet
                .events
                .iter()
                .any(|e| matches!(e, InputEvent::Key { .. }))
        })
        .expect("the key goes out");
    let a = with_key
        .1
        .events
        .iter()
        .position(|e| *e == InputEvent::Text { ch: 'a' })
        .expect("the \"a\" with the key");
    let key = with_key
        .1
        .events
        .iter()
        .position(|e| matches!(e, InputEvent::Key { .. }))
        .expect("key");
    assert!(a < key, "{with_key:?}");
}
