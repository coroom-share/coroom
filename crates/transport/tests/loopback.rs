use std::time::Duration;

use coroom_transport::loopback::{Fragmenter, MAX_FRAMES_IN_FLIGHT, Reassembler, UdpLoopback};
use coroom_transport::proto::media::{ObjectHeader, ProtoError, Track};

fn payload(len: usize, seed: u8) -> Vec<u8> {
    (0..len)
        .map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed))
        .collect()
}

fn shuffle<T>(items: &mut [T], mut state: u64) {
    for i in (1..items.len()).rev() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let j = (state % (i as u64 + 1)) as usize;
        items.swap(i, j);
    }
}

#[test]
fn fragments_respect_the_packet_limit() {
    let data = payload(ObjectHeader::MAX_PAYLOAD * 3 + 10, 1);
    let packets = Fragmenter::fragment(7, true, &data).unwrap();
    assert_eq!(packets.len(), 4);
    for (i, packet) in packets.iter().enumerate() {
        assert!(packet.len() <= ObjectHeader::MAX_PACKET);
        let header = ObjectHeader::parse(packet).unwrap();
        assert_eq!(header.track, Track::Video);
        assert_eq!(header.group, 7);
        assert_eq!(usize::from(header.object), i);
        assert_eq!(header.object_count, 4);
        assert!(header.is_keyframe());
        assert!(!header.is_repair());
        assert_eq!(header.is_last_object(), i == 3);
    }
    assert_eq!(packets[3].len(), ObjectHeader::LEN + 10);

    let empty = Fragmenter::fragment(1, false, &[]).unwrap();
    assert_eq!(empty.len(), 1);
    assert_eq!(empty[0].len(), ObjectHeader::LEN);
}

#[test]
fn shuffled_fragments_reassemble() {
    let data = payload(20_000, 9);
    let mut packets = Fragmenter::fragment(42, false, &data).unwrap();
    shuffle(&mut packets, 0x9E37_79B9_7F4A_7C15);
    let mut reassembler = Reassembler::new();
    let mut done = None;
    for (i, packet) in packets.iter().enumerate() {
        let result = reassembler.push(packet).unwrap();
        if i + 1 < packets.len() {
            assert!(result.is_none());
        } else {
            done = result;
        }
    }
    let frame = done.expect("complete frame");
    assert_eq!(frame.frame_id, 42);
    assert!(!frame.keyframe);
    assert_eq!(frame.data, data);
    assert_eq!(reassembler.dropped(), 0);
    assert_eq!(reassembler.in_flight(), 0);
}

#[test]
fn a_lost_fragment_drops_the_frame_when_the_next_one_completes() {
    let first = Fragmenter::fragment(1, true, &payload(5_000, 1)).unwrap();
    let second = Fragmenter::fragment(2, false, &payload(3_000, 2)).unwrap();
    let mut reassembler = Reassembler::new();
    for packet in first.iter().skip(1) {
        assert_eq!(reassembler.push(packet).unwrap(), None);
    }
    let mut completed = Vec::new();
    for packet in &second {
        if let Some(frame) = reassembler.push(packet).unwrap() {
            completed.push(frame.frame_id);
        }
    }
    assert_eq!(completed, vec![2]);
    assert_eq!(reassembler.dropped(), 1);
    assert_eq!(reassembler.in_flight(), 0);
    assert_eq!(reassembler.push(&first[0]).unwrap(), None);
    assert_eq!(reassembler.dropped(), 1);
    assert_eq!(reassembler.in_flight(), 0);
}

#[test]
fn at_most_eight_frames_stay_in_flight() {
    let mut reassembler = Reassembler::new();
    for id in 0..12u32 {
        let packets = Fragmenter::fragment(id, false, &payload(3_000, id as u8)).unwrap();
        assert_eq!(reassembler.push(&packets[0]).unwrap(), None);
    }
    assert_eq!(reassembler.in_flight(), MAX_FRAMES_IN_FLIGHT);
    assert_eq!(reassembler.dropped(), 4);
}

#[test]
fn malformed_packets_are_rejected() {
    let mut reassembler = Reassembler::new();
    let mut packet = Fragmenter::fragment(1, false, &payload(100, 0))
        .unwrap()
        .remove(0);
    packet.pop();
    assert!(matches!(
        reassembler.push(&packet),
        Err(ProtoError::Truncated { .. })
    ));
    packet[0] = 1;
    assert!(matches!(
        reassembler.push(&packet),
        Err(ProtoError::UnsupportedVersion(1))
    ));
}

#[test]
fn frames_round_trip_through_real_sockets() {
    let (sender, mut receiver) = UdpLoopback::new().unwrap();
    assert_ne!(sender.local_addr().unwrap(), receiver.local_addr().unwrap());
    for id in 0..5u32 {
        let data = payload(10_000 + id as usize * 100, id as u8);
        sender.send_frame(id, id == 0, &data).unwrap();
        let frame = receiver
            .recv_frame(Duration::from_secs(5))
            .unwrap()
            .expect("frame received");
        assert_eq!(frame.frame_id, id);
        assert_eq!(frame.keyframe, id == 0);
        assert_eq!(frame.data, data);
    }
    assert_eq!(receiver.dropped(), 0);
    assert_eq!(
        receiver.recv_frame(Duration::from_millis(20)).unwrap(),
        None
    );
}
