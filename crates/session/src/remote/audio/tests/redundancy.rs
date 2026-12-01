use std::time::{Duration, Instant};

use coroom_audio::codec::Profile;
use coroom_audio::jitter::JitterStats;
use coroom_transport::proto::media::Track;

use super::super::Packet;
use super::super::redundancy::{History, MAX_REDUNDANT_BYTES, copies_for_loss};
use super::super::sealer::Sealer;
use super::super::stream::Stream;
use super::support::test_core;
use crate::latency::{AudioTimeline, AudioTrack};

const PACKETS: u32 = 1000;
const LOSS: f64 = 0.05;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn game_audio_at_five_percent_loss(copies: usize) -> (u32, JitterStats) {
    let core = test_core();
    let mut sealer = Sealer::new(&core, Profile::Game, Track::Audio, 128_000).expect("sealer");
    sealer.copies = copies;
    let mut stream = Stream::new(AudioTrack::Game, 2).expect("stream");
    let mut rng = Rng(0x5EED_C0DE);
    let base = Instant::now();
    let tick = coroom_audio::FRAME_DURATION;
    let mut lost = 0;
    let mut sent = 0;
    for step in 0..PACKETS + 20 {
        let now = base + tick * step;
        while sent < PACKETS && base + tick * sent + Duration::from_millis(6) <= now {
            let pcm: Vec<i16> = (0..960)
                .map(|n| ((f64::from(n + sent * 480) * 0.05).sin() * 9_000.0) as i16)
                .collect();
            let plain = sealer
                .seal(&pcm, 1, sent * 10_000, 0, &mut AudioTimeline::default())
                .expect("seal")
                .to_vec();
            let jitter = Duration::from_micros(3_000 + (rng.next() * 3_000.0) as u64);
            let arrived = base + tick * sent + jitter;
            if sent > 10 && rng.next() < LOSS {
                lost += 1;
            } else {
                for packet in Packet::parse_all(AudioTrack::Game, 1, &plain, arrived)
                    .into_iter()
                    .flatten()
                {
                    stream.push(&packet);
                }
            }
            sent += 1;
        }
        let _ = stream.tick(now);
    }
    (lost, stream.jitter.stats())
}

#[test]
fn game_audio_at_five_percent_loss_plays_the_redundant_copies() {
    let copies = copies_for_loss(Some(LOSS));
    assert_eq!(copies, 1, "5 % loss is protected by one copy");
    let (lost, plain) = game_audio_at_five_percent_loss(0);
    let (same, protected) = game_audio_at_five_percent_loss(copies);
    let (_, two) = game_audio_at_five_percent_loss(2);
    assert_eq!(lost, same, "same loss pattern");
    println!(
        "{lost} of {PACKETS} lost; without copies concealed {}; with {copies} concealed {}, \
         copies played {}, target {:.0} ms instead of {:.0} ms; with 2 concealed {}, target \
         {:.0} ms",
        plain.concealed,
        protected.concealed,
        protected.recovered_redundant,
        protected.target_ms,
        plain.target_ms,
        two.concealed,
        two.target_ms
    );
    assert!(two.target_ms > protected.target_ms, "{two:?}");
    assert!(lost >= 30, "{lost} lost");
    assert!(plain.concealed >= u64::from(lost), "{lost} lost: {plain:?}");
    assert_eq!(plain.recovered_redundant, 0);
    assert!(
        protected.recovered_redundant >= u64::from(lost) * 95 / 100,
        "{lost} lost: {protected:?}"
    );
    assert!(
        protected.concealed <= u64::from(lost) / 20,
        "{lost} lost: {protected:?}"
    );
}

#[test]
fn redundancy_follows_the_measured_loss() {
    assert_eq!(copies_for_loss(None), 1, "unmeasured: one copy");
    assert_eq!(copies_for_loss(Some(0.0)), 0);
    assert_eq!(copies_for_loss(Some(0.004)), 0);
    assert_eq!(copies_for_loss(Some(0.02)), 1);
    assert_eq!(copies_for_loss(Some(0.08)), 1);
    assert_eq!(copies_for_loss(Some(0.12)), 2);
}

#[test]
fn copies_stay_within_the_datagram_budget() {
    let mut history = History::default();
    history.push(&[1; 300]);
    history.push(&[2; 300]);
    let blocks = history.blocks(2, 300);
    assert_eq!(
        blocks,
        [&[2u8; 300][..]],
        "the newest first, the rest does not fit"
    );
    assert!(history.blocks(2, MAX_REDUNDANT_BYTES).is_empty());
    assert_eq!(history.blocks(2, 100).len(), 2);
}
