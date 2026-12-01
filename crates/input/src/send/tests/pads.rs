use super::*;

#[test]
fn a_pad_declaration_goes_on_the_stream_and_reports_by_datagram() {
    let (link, mut sender, mut host) = pair();
    let device = coroom_proto::input::GamepadDevice {
        name: "Gamepad".to_owned(),
        vendor: 1,
        product: 2,
        version: 3,
        bus: 3,
        transport: coroom_proto::input::GamepadTransport::XInput,
    };
    sender.send_pad(PadData::Device { slot: 1, device });
    sender.send_pad(PadData::Report {
        slot: 1,
        data: vec![1, 2, 3],
    });
    std::thread::sleep(Duration::from_millis(20));
    sender.stop();
    let frames = link.frames.lock().unwrap();
    assert_eq!(frames.len(), 1);
    let mut buffer = coroom_proto::input::StreamFrames::new();
    buffer.extend(&frames[0]);
    let sealed = buffer.next_frame().unwrap().unwrap();
    let mut out = Vec::new();
    let opened = host.open(&sealed, &mut out).unwrap();
    assert_eq!(opened.channel, Channel::Stream);
    let message = InputMessage::from_bytes(opened.plaintext).unwrap();
    assert!(matches!(
        message.pads[..],
        [PadData::Device { slot: 1, .. }]
    ));
    drop(frames);
    let packets = open_all(&link, &mut host);
    let report = vec![PadData::Report {
        slot: 1,
        data: vec![1, 2, 3],
    }];
    assert!(packets.len() <= 1 + REPORT_REPEATS.len(), "{packets:?}");
    assert!(packets.iter().all(|(_, packet)| packet.pads == report));
}

#[test]
fn a_lone_report_is_repeated_and_a_stream_of_reports_is_not() {
    let (link, mut sender, mut host) = pair();
    let report = |byte| PadData::Report {
        slot: 1,
        data: vec![byte; 10],
    };
    let sent = Instant::now();
    sender.send_pad(report(1));
    let last = REPORT_REPEATS[REPORT_REPEATS.len() - 1];
    let deadline = Instant::now() + Duration::from_secs(20);
    while sender.stats().datagrams < 1 + REPORT_REPEATS.len() as u64 {
        assert!(Instant::now() < deadline, "the report is not repeated");
        std::thread::sleep(Duration::from_millis(1));
    }
    std::thread::sleep(last);
    let lone = sender.stats().datagrams;
    let stream_start = Instant::now();
    for byte in 2..=40 {
        sender.send_pad(report(byte));
        std::thread::sleep(Duration::from_millis(2));
    }
    let streamed = stream_start.elapsed();
    sender.stop();
    let packets = open_all(&link, &mut host);
    assert_eq!(lone, 1 + REPORT_REPEATS.len() as u64, "{packets:?}");
    for (_, packet) in &packets[..lone as usize] {
        assert_eq!(packet.pads, vec![report(1)]);
    }
    for (index, (at, _)) in packets[1..lone as usize].iter().enumerate() {
        assert!(*at - sent >= REPORT_REPEATS[index], "repeat {index} early");
    }
    let extra = packets.len() - lone as usize - 39;
    timing_assert!(
        extra <= 1 + streamed.as_millis() as usize / 6 / 4,
        "{extra} extra datagrams for 39 reports every 2 ms in {streamed:?}"
    );
    let reports: Vec<_> = packets
        .iter()
        .flat_map(|(_, packet)| &packet.pads)
        .collect();
    assert_eq!(reports.last(), Some(&&report(40)), "the newest goes last");
}

#[test]
fn absolute_positions_and_axes_keep_the_last_value() {
    let stats = SenderStats::default();
    let mut batch = Batch::default();
    let now = Instant::now();
    batch.push(InputEvent::MouseMoveAbsolute { x: 1, y: 1 }, now, &stats);
    batch.push(InputEvent::MouseMoveAbsolute { x: 2, y: 2 }, now, &stats);
    batch.push(
        InputEvent::GamepadAxis {
            slot: 1,
            axis: crate::GamepadAxis::LeftX,
            value: 5,
        },
        now,
        &stats,
    );
    batch.push(
        InputEvent::GamepadAxis {
            slot: 1,
            axis: crate::GamepadAxis::LeftX,
            value: 6,
        },
        now,
        &stats,
    );
    assert_eq!(
        batch.events,
        vec![
            InputEvent::MouseMoveAbsolute { x: 2, y: 2 },
            InputEvent::GamepadAxis {
                slot: 1,
                axis: crate::GamepadAxis::LeftX,
                value: 6
            }
        ]
    );
    assert!(!batch.urgent);
    let mut full = Batch::default();
    for _ in 0..MAX_EVENTS + 5 {
        assert!(full.push(InputEvent::MouseMove { dx: 1, dy: 2 }, now, &stats));
    }
    assert_eq!(full.events.len(), MAX_EVENTS);
    assert_eq!(
        full.events.last(),
        Some(&InputEvent::MouseMove { dx: 6, dy: 12 })
    );
    assert_eq!(stats.snapshot().merged, 5);
    assert!(!full.push(
        InputEvent::Key {
            code: 1,
            pressed: true
        },
        now,
        &stats
    ));
}
