use std::time::{Duration, Instant};

use coroom_proto::control::ControlMessage;
use coroom_proto::media::{ObjectHeader, Track};

use super::ReceiverCore;
use crate::fec;
use crate::media::datagram;
use crate::media::limits::{RECENT_GROUPS, nack_wait};

mod hostile;
mod surplus;

const INTERVAL: Duration = Duration::from_micros(16_667);

fn header(group: u32, flags: u8, object: usize, count: usize, len: usize) -> ObjectHeader {
    ObjectHeader {
        track: Track::Video,
        flags,
        group,
        object: object as u16,
        object_count: count as u16,
        payload_len: len as u16,
        epoch_hint: 0,
    }
}

fn packetize(group: u32, payload: &[u8], symbol_size: usize, repairs: usize) -> Vec<Vec<u8>> {
    let mut data = (payload.len() as u32).to_be_bytes().to_vec();
    data.extend_from_slice(payload);
    let count = data.len().div_ceil(symbol_size);
    let mut packets: Vec<Vec<u8>> = data
        .chunks(symbol_size)
        .enumerate()
        .map(|(i, chunk)| {
            let flags = if i + 1 == count {
                ObjectHeader::LAST_OBJECT
            } else {
                0
            };
            datagram(header(group, flags, i, count, chunk.len()), chunk).to_vec()
        })
        .collect();
    data.resize(count * symbol_size, 0);
    if repairs > 0 {
        let symbols = fec::encode_repairs(&data, symbol_size, repairs as u32).expect("repair");
        packets.extend(symbols.iter().enumerate().map(|(i, symbol)| {
            let header = header(group, ObjectHeader::REPAIR, i, count, symbol.len());
            datagram(header, symbol).to_vec()
        }));
    }
    packets
}

fn payload(len: usize, seed: u8) -> Vec<u8> {
    (0..len)
        .map(|i| (i as u8).wrapping_mul(29) ^ seed)
        .collect()
}

#[test]
fn fec_recovers_lost_sources() {
    let mut core = ReceiverCore::new(INTERVAL);
    let now = Instant::now();
    let data = payload(20_000, 3);
    let packets = packetize(0, &data, 1184, 4);
    let (sources, repairs) = packets.split_at(packets.len() - 4);
    for (i, packet) in sources.iter().enumerate() {
        if ![0, 5, sources.len() - 1].contains(&i) {
            core.push(packet, now, None);
        }
    }
    assert!(core.pop_frame().is_none());
    for packet in repairs {
        core.push(packet, now, None);
    }
    let frame = core.pop_frame().expect("recovered by FEC");
    assert_eq!(frame.payload, data);
    assert_eq!(core.stats().recovered_fec, 1);
    let (late, surplus) = (core.stats().late, core.stats().surplus);
    core.push(&sources[5], now, None);
    assert_eq!(
        (core.stats().late, core.stats().surplus),
        (late, surplus + 1),
        "the frame was already whole: surplus, not late"
    );
    assert_eq!(core.stats().lost_objects, 0, "it may still arrive late");
    for group in 1..=RECENT_GROUPS as u32 {
        core.push(&packetize(group, &payload(10, 0), 1184, 0)[0], now, None);
    }
    assert_eq!(core.stats().lost_objects, 2);
}

#[test]
fn video_waits_for_the_retransmission_when_the_rtt_is_long() {
    let interval = Duration::from_micros(33_333);
    let rtt = Duration::from_millis(120);
    let mut core = ReceiverCore::new(INTERVAL);
    core.set_track_interval(Track::Video, interval);
    assert_eq!(core.track_interval(Track::Video), interval);
    assert_eq!(core.track_interval(Track::Audio), INTERVAL);
    let start = Instant::now();
    let sources = packetize(1, &payload(5000, 6), 1184, 0);
    for packet in sources.iter().skip(1) {
        core.push(packet, start, None);
    }
    core.poll(start + Duration::from_millis(26), rtt);
    assert_eq!(core.take_messages().len(), 1, "Nack at half deadline");
    core.poll(start + Duration::from_millis(150), rtt);
    assert!(
        !core
            .take_messages()
            .contains(&ControlMessage::KeyframeRequest { group: 1 }),
        "not dropped before the retransmission arrives"
    );
    core.push(&sources[0], start + Duration::from_millis(155), None);
    assert!(core.pop_frame().is_some());
    assert_eq!(core.stats().dropped, 0);
    assert_eq!(core.stats().recovered_nack, 1);

    assert_eq!(
        nack_wait(Track::Audio, Duration::from_millis(20), rtt),
        Duration::from_millis(80)
    );
    assert_eq!(
        nack_wait(Track::Video, interval, rtt),
        rtt * 3 + interval,
        "3 RTT + 1 interval"
    );
    assert_eq!(
        nack_wait(Track::Video, interval, Duration::from_secs(2)),
        crate::media::MAX_VIDEO_NACK_WAIT
    );
    assert_eq!(
        nack_wait(Track::Video, interval, Duration::from_millis(10)),
        interval * 4,
        "with a short RTT, the usual 4 intervals"
    );
}

#[test]
fn jitter_late_originals_after_a_nack_are_not_counted_as_lost() {
    let rtt = Duration::from_millis(120);
    for (arrival_ms, lost) in [(40u64, 0u64), (90, 1)] {
        let mut core = ReceiverCore::new(INTERVAL);
        let start = Instant::now();
        let sources = packetize(1, &payload(5000, 5), 1184, 0);
        for packet in sources.iter().skip(1) {
            core.push(packet, start, None);
        }
        core.poll(start + Duration::from_millis(13), rtt);
        assert_eq!(core.take_messages().len(), 1, "Nack");
        let arrival = start + Duration::from_millis(arrival_ms);
        core.push(&sources[0], arrival, None);
        assert!(core.pop_frame().is_some());
        for group in 2..=(RECENT_GROUPS as u32 + 2) {
            core.push(
                &packetize(group, &payload(10, 0), 1184, 0)[0],
                arrival,
                None,
            );
        }
        assert_eq!(
            core.stats().lost_objects,
            lost,
            "arrival at {arrival_ms} ms"
        );
    }
}
