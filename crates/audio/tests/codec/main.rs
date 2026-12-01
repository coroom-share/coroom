mod support;

use coroom_audio::codec::*;
use coroom_audio::{AudioError, SAMPLES_PER_CHANNEL};
use support::{best_delay, encode_decode, noise, snr_db, tone};

#[test]
fn game_profile_round_trips_a_tone_with_low_delay() {
    let probe = noise(2, 48_000);
    let delay = best_delay(&probe, &encode_decode(Profile::Game, &probe), 2, 960);
    let delay_ms = delay as f64 / 48.0;
    let input = tone(440.0, 0.5, 2, 0, 48_000);
    let output = encode_decode(Profile::Game, &input);
    let snr = snr_db(&input, &output, 2, delay);
    println!("game: measured algorithmic delay {delay_ms:.2} ms, SNR {snr:.1} dB");
    assert!(delay_ms < 7.0, "delay {delay_ms:.2} ms");
    assert!(snr > 25.0, "SNR {snr:.1} dB");
    let mut encoder = OpusEncoder::new(Profile::Game).expect("encoder");
    assert_eq!(encoder.lookahead().expect("lookahead"), delay);
    assert!(!encoder.fec());
}

#[test]
fn voice_profile_round_trips_a_tone() {
    let probe = noise(1, 48_000);
    let delay = best_delay(&probe, &encode_decode(Profile::Voice, &probe), 1, 960);
    let input = tone(300.0, 0.4, 1, 0, 48_000);
    let output = encode_decode(Profile::Voice, &input);
    let snr = snr_db(&input, &output, 1, delay);
    println!(
        "voice: delay {:.2} ms, SNR {snr:.1} dB",
        delay as f64 / 48.0
    );
    assert!(snr > 5.0, "SNR {snr:.1} dB");
    assert!(delay < 7 * 48, "voice delay {delay}");
}

#[test]
fn bitrates_stay_in_the_profile_range() {
    let mut game = OpusEncoder::new(Profile::Game).expect("encoder");
    assert_eq!(game.bitrate(), 128_000);
    assert_eq!(game.set_bitrate(500_000), Ok(160_000));
    let mut voice = OpusEncoder::new(Profile::Voice).expect("encoder");
    assert_eq!(voice.set_bitrate(8_000), Ok(32_000));
    assert!(voice.fec());
    assert_eq!(voice.dred(), dred_available());
    assert!(!libopus_version().is_empty());
    assert!(libopus_version().starts_with("1."), "{}", libopus_version());
}

#[test]
fn plc_fec_and_dred_fill_a_lost_frame() {
    let mut encoder = OpusEncoder::new(Profile::Voice).expect("encoder");
    let mut decoder = OpusDecoder::new(Profile::Voice).expect("decoder");
    let mut packets = Vec::new();
    let mut packet = [0u8; MAX_PACKET];
    for frame in 0..60 {
        let mut pcm = tone(
            220.0,
            0.4,
            1,
            frame * SAMPLES_PER_CHANNEL,
            SAMPLES_PER_CHANNEL,
        );
        let envelope = 0.6 + 0.4 * ((frame as f64) * 0.7).sin();
        for s in &mut pcm {
            *s = (f64::from(*s) * envelope) as i16;
        }
        let len = encoder.encode(&pcm, &mut packet).expect("encode");
        packets.push(packet[..len].to_vec());
    }
    let mut out = [0i16; SAMPLES_PER_CHANNEL];
    let mut seen = std::collections::HashSet::new();
    for (index, packet) in packets.iter().enumerate() {
        if index > 20 && index % 7 == 0 {
            let next = packets.get(index + 1).map(Vec::as_slice);
            let how = decoder
                .recover(next, index % 2 == 0, index % 2 == 1, &mut out)
                .expect("recover");
            seen.insert(how);
            assert!(out.iter().any(|s| *s != 0), "{how:?} fills the frame");
        } else {
            decoder.decode(Some(packet), &mut out).expect("decode");
        }
    }
    decoder.recover(None, true, true, &mut out).expect("PLC");
    println!("recoveries: {seen:?}");
    assert!(seen.contains(&Recovery::Fec), "{seen:?}");
    if dred_available() {
        assert!(seen.contains(&Recovery::Dred), "{seen:?}");
    }
    assert_eq!(
        decoder.recover(None, false, false, &mut out),
        Ok(Recovery::Plc)
    );
}

#[test]
fn twenty_millisecond_packets_round_trip() {
    let mut encoder = OpusEncoder::new(Profile::Voice).expect("encoder");
    let mut decoder = OpusDecoder::new(Profile::Voice).expect("decoder");
    let pcm = tone(300.0, 0.3, 1, 0, 2 * SAMPLES_PER_CHANNEL);
    let mut packet = [0u8; MAX_PACKET];
    let len = encoder.encode(&pcm, &mut packet).expect("20 ms");
    assert_eq!(packet_samples(&packet[..len]), Some(960));
    let mut out = [0i16; 960];
    assert_eq!(
        decoder.decode_frames(Some(&packet[..len]), 2, &mut out),
        Ok(960)
    );
    assert_eq!(decoder.decode_frames(None, 1, &mut out), Ok(480));
}

#[test]
fn short_buffers_are_rejected() {
    let mut encoder = OpusEncoder::new(Profile::Game).expect("encoder");
    let mut packet = [0u8; MAX_PACKET];
    assert!(matches!(
        encoder.encode(&[0; 10], &mut packet),
        Err(AudioError::BufferTooSmall { needed: 960, .. })
    ));
    let mut decoder = OpusDecoder::new(Profile::Game).expect("decoder");
    let mut out = [0i16; 10];
    assert!(decoder.decode(None, &mut out).is_err());
    assert!(is_dtx_packet(1) && !is_dtx_packet(3));
    assert!(!is_silk_or_hybrid(&[]));
}
