use std::time::{Duration, Instant};

use coroom_audio::codec::OpusEncoder;

use super::super::links::links;
use super::super::playout::Playout;
use super::super::stream::{Stream, profile_of};
use super::super::{AudioControl, Packet};
use crate::latency::AudioTrack;

fn mixed_peak(gain: f32, amplitude: f64) -> i16 {
    let control = AudioControl::default();
    control.set_voice_gain(3, gain);
    mixed_peak_of(AudioTrack::Voice, &control, amplitude)
}

fn game_peak(control: &AudioControl, amplitude: f64) -> i16 {
    mixed_peak_of(AudioTrack::Game, control, amplitude)
}

fn mixed_peak_of(track: AudioTrack, control: &AudioControl, amplitude: f64) -> i16 {
    let profile = profile_of(track);
    let channels = usize::from(profile.format().channels);
    let mut encoder = OpusEncoder::new(profile).expect("encoder");
    let mut stream = Stream::new(track, 3).expect("stream");
    let pcm: Vec<i16> = (0..960)
        .flat_map(|n| {
            let sample = ((n as f64 * 0.04).sin() * amplitude) as i16;
            std::iter::repeat_n(sample, channels)
        })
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
    let (_packets_tx, packets) = crossbeam_channel::bounded::<Packet>(1);
    let (links, _housekeeper) = links();
    let mut playout = Playout::new(control.clone(), None, packets, Box::new(|_| None), 1, links);
    match track {
        AudioTrack::Game => playout.game = Some(stream),
        AudioTrack::Voice => playout.voices.push(stream),
    }
    let mut out = [0i16; coroom_audio::SAMPLES_PER_CHANNEL];
    let mut peak = 0i16;
    for tick in 0..12u64 {
        assert!(playout.fill(&mut out, base + Duration::from_millis(30 + tick * 10)));
        peak = peak.max(out.iter().map(|s| s.saturating_abs()).max().unwrap_or(0));
    }
    peak
}

#[test]
fn the_voice_gain_scales_the_mix_without_hard_clipping() {
    let normal = mixed_peak(1.0, 8_000.0);
    assert!((6_000..=10_000).contains(&normal), "{normal}");
    let double = mixed_peak(2.0, 8_000.0);
    let half = mixed_peak(0.5, 8_000.0);
    let ratio = f64::from(double) / f64::from(normal);
    assert!((1.9..=2.1).contains(&ratio), "doubled: {normal} → {double}");
    let ratio = f64::from(half) / f64::from(normal);
    assert!((0.45..=0.55).contains(&ratio), "halved: {normal} → {half}");
    let loud = mixed_peak(2.0, 20_000.0);
    assert!(loud > 30_000, "{loud}");
    assert_eq!(mixed_peak(0.0, 20_000.0), 0, "silent at zero");
}

#[test]
fn the_game_gain_scales_the_game_and_leaves_the_voices_alone() {
    let control = AudioControl::default();
    let normal = game_peak(&control, 8_000.0);
    assert!((6_000..=10_000).contains(&normal), "{normal}");
    control.set_game_gain(2.0);
    let double = game_peak(&control, 8_000.0);
    let ratio = f64::from(double) / f64::from(normal);
    assert!((1.9..=2.1).contains(&ratio), "doubled: {normal} → {double}");
    control.set_game_gain(0.5);
    let half = game_peak(&control, 8_000.0);
    let ratio = f64::from(half) / f64::from(normal);
    assert!((0.45..=0.55).contains(&ratio), "halved: {normal} → {half}");
    control.set_game_gain(0.0);
    assert_eq!(game_peak(&control, 8_000.0), 0, "silent at zero");
    control.set_game_gain(2.0);
    control.set_game_muted(true);
    assert_eq!(game_peak(&control, 8_000.0), 0, "silent when muted");
    control.set_game_muted(false);
    let again = game_peak(&control, 8_000.0);
    assert!(
        (f64::from(again) / f64::from(normal) - 2.0).abs() <= 0.1,
        "{again}"
    );
    let voice = mixed_peak_of(AudioTrack::Voice, &AudioControl::default(), 8_000.0);
    control.set_game_gain(0.5);
    let with_quiet_game = mixed_peak_of(AudioTrack::Voice, &control, 8_000.0);
    control.set_game_gain(2.0);
    let with_loud_game = mixed_peak_of(AudioTrack::Voice, &control, 8_000.0);
    assert_eq!(
        (with_quiet_game, with_loud_game),
        (voice, voice),
        "the voices do not change"
    );
}
