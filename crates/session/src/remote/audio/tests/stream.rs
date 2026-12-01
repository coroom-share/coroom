use std::time::{Duration, Instant};

use coroom_audio::DeviceCounters;
use coroom_audio::codec::{OpusEncoder, Profile};
use coroom_transport::proto::audio::{AUDIO_HEADER_LEN, AudioHeader};

use super::super::Packet;
use super::super::links::{DeviceStats, publish};
use super::super::stream::Stream;
use crate::latency::{AudioTrack, LatencyLedger};

#[test]
fn the_flags_agree_with_the_jitter_buffer() {
    assert_eq!(AudioHeader::DTX, coroom_audio::jitter::DTX);
    assert_eq!(AudioHeader::FEC, coroom_audio::jitter::FEC);
    assert_eq!(AudioHeader::DRED, coroom_audio::jitter::DRED);
}

#[test]
fn packets_parse_from_the_plaintext() {
    let header = AudioHeader {
        seq: 4,
        capture_us: 99,
        frames: 1,
        flags: 0,
    };
    let mut plain = header.to_bytes().to_vec();
    plain.extend_from_slice(&[1, 2, 3]);
    let packet = Packet::parse(AudioTrack::Voice, 7, &plain, Instant::now()).expect("packet");
    assert_eq!((packet.header, packet.len, packet.source), (header, 3, 7));
    let short = &plain[..AUDIO_HEADER_LEN];
    assert!(Packet::parse(AudioTrack::Voice, 7, short, Instant::now()).is_none());
}

#[test]
fn output_underruns_are_published_with_the_jitter_counters() {
    let ledger = LatencyLedger::new();
    let game = Stream::new(AudioTrack::Game, 1).expect("stream");
    let device = DeviceStats::default();
    device.store(DeviceCounters {
        underruns: 7,
        overruns: 2,
    });
    publish(
        &ledger,
        std::iter::once((game.track, game.jitter.stats())),
        device.load(),
    );
    let summary = ledger.audio_summary().expect("summary");
    let counters = summary
        .tracks
        .iter()
        .find(|track| track.track == AudioTrack::Game)
        .expect("game")
        .counters;
    assert_eq!(
        (counters.device_underruns, counters.device_overruns),
        (7, 2)
    );
    assert!(
        summary.to_string().contains("output without audio 7"),
        "{summary}"
    );
}

#[test]
fn streams_decode_twenty_millisecond_packets_in_two_ticks() {
    let mut encoder = OpusEncoder::new(Profile::Voice).expect("encoder");
    let mut stream = Stream::new(AudioTrack::Voice, 1).expect("stream");
    let pcm: Vec<i16> = (0..960)
        .map(|n| ((n as f64 * 0.04).sin() * 8_000.0) as i16)
        .collect();
    let mut packet = [0u8; coroom_audio::codec::MAX_PACKET];
    let base = Instant::now();
    for seq in 0..5u32 {
        let len = encoder.encode(&pcm, &mut packet).expect("encode");
        stream.jitter.push_frames(
            seq,
            seq * 20_000,
            0,
            2,
            &packet[..len],
            base + Duration::from_millis(u64::from(seq) * 20),
        );
    }
    let mut sounded = 0;
    let mut seconds = 0;
    for tick in 0..12u64 {
        if let Some((offset, heard)) = stream.tick(base + Duration::from_millis(30 + tick * 10)) {
            sounded += 1;
            if offset == 480 {
                assert!(heard.arrived.is_none());
                if heard.capture_us.is_some() {
                    seconds += 1;
                }
            }
            assert!(offset <= 480);
        }
    }
    assert!(sounded >= 9, "{sounded}");
    assert!(
        seconds >= 4,
        "each 20 ms packet gives two frames: {seconds}"
    );
}
