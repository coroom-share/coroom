use super::*;
use coroom_crypto::hpke::PairwiseSecret;
use coroom_crypto::input::Role;
use coroom_proto::input::{InputPacket, parse_datagram};
use coroom_testkit::timing_assert;
use std::collections::BTreeMap;

mod keepalive;
mod pads;
mod repeats;

#[derive(Default)]
struct Captured {
    datagrams: Mutex<Vec<(Instant, Vec<u8>)>>,
    frames: Mutex<Vec<Vec<u8>>>,
}

impl InputLink for Captured {
    fn send_datagram(&self, datagram: Vec<u8>) -> Result<(), String> {
        self.datagrams
            .lock()
            .map_err(|e| e.to_string())?
            .push((Instant::now(), datagram));
        Ok(())
    }

    fn send_stream(&self, frame: Vec<u8>) -> Result<(), String> {
        self.frames.lock().map_err(|e| e.to_string())?.push(frame);
        Ok(())
    }

    fn remote_clock_us(&self, _at: Instant) -> Option<u64> {
        Some(1234)
    }
}

fn secret() -> PairwiseSecret {
    PairwiseSecret::new([3u8; 32])
}

fn pair() -> (Arc<Captured>, InputSender, InputCipher) {
    let link = Arc::new(Captured::default());
    let guest = InputCipher::from_pairwise(&secret(), Role::Guest).unwrap();
    let host = InputCipher::from_pairwise(&secret(), Role::Host).unwrap();
    let sender = InputSender::spawn(
        Arc::clone(&link) as Arc<dyn InputLink>,
        Arc::new(Mutex::new(guest)),
    )
    .unwrap();
    (link, sender, host)
}

fn open_all(link: &Captured, host: &mut InputCipher) -> Vec<(Instant, InputPacket)> {
    let datagrams = link.datagrams.lock().unwrap();
    let mut out = Vec::new();
    let mut last_seq = None;
    datagrams
        .iter()
        .map(|(at, datagram)| {
            let (key_id, sealed) = parse_datagram(datagram).unwrap();
            assert_eq!(key_id, host.key_id());
            let opened = host.open(sealed, &mut out).unwrap();
            assert_eq!(opened.channel, Channel::Datagram);
            let packet = InputPacket::from_bytes(opened.plaintext).unwrap();
            assert_eq!(u64::from(packet.seq), opened.seq);
            assert!(last_seq.is_none_or(|last| packet.seq == last + 1));
            last_seq = Some(packet.seq);
            (*at, packet)
        })
        .collect()
}

fn assert_triangular_prefixes(moves: &[i32]) {
    let mut sum = 0i64;
    let mut last_n = 0i64;
    for (index, dx) in moves.iter().enumerate() {
        sum += i64::from(*dx);
        let n = ((((8 * sum + 1) as f64).sqrt() - 1.0) / 2.0).round() as i64;
        assert!(
            n * (n + 1) / 2 == sum && n > last_n,
            "move {index}: sum {sum} does not follow the previous one (n = {last_n}): {moves:?}"
        );
        last_n = n;
    }
}

#[test]
fn moves_are_batched_and_a_key_goes_at_once_with_the_state() {
    let (link, mut sender, mut host) = pair();
    let start = Instant::now();
    for i in 0..200 {
        sender.send(InputEvent::MouseMove { dx: i + 1, dy: 0 });
        if i == 100 {
            sender.send(InputEvent::Key {
                code: 30,
                pressed: true,
            });
        }
        let next = start + Duration::from_millis(u64::try_from(i).unwrap() + 1);
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
    sender.stop();
    let stats = sender.stats();
    assert_eq!(stats.events, 201);
    assert_eq!(stats.messages, 0, "nothing goes on the stream");
    timing_assert!(stats.merged == 0, "{} moves added to another", stats.merged);

    let packets = open_all(&link, &mut host);
    assert!(
        (1..=215).contains(&packets.len()),
        "{} datagrams",
        packets.len()
    );
    timing_assert!(
        packets.len() >= 100,
        "only {} datagrams in 200 ms of motion at 1000 Hz",
        packets.len()
    );
    let gaps: Vec<Duration> = packets
        .windows(2)
        .map(|pair| pair[1].0 - pair[0].0)
        .collect();
    let fast = gaps
        .iter()
        .filter(|gap| **gap < Duration::from_micros(700))
        .count();
    timing_assert!(
        fast <= 3,
        "{fast} datagrams less than 0.7 ms after the previous one"
    );

    let mut moves = Vec::new();
    let mut key_seen = false;
    for (_, packet) in &packets {
        assert_eq!(packet.sent_us, 1234);
        for event in &packet.events {
            match event {
                InputEvent::MouseMove { dx, .. } => moves.push(*dx),
                InputEvent::Key { code: 30, pressed } => {
                    assert!(*pressed);
                    key_seen = true;
                }
                other => panic!("unexpected event {other:?}"),
            }
        }
        assert_eq!(packet.state.keys, if key_seen { vec![30] } else { vec![] });
        assert_eq!(
            packet.state.motion.0,
            moves.iter().sum::<i32>(),
            "the accumulated state follows the events"
        );
    }
    assert_eq!(moves.iter().sum::<i32>(), 20_100, "sum of the moves");
    assert_eq!(
        packets.last().map(|(_, packet)| packet.state.motion.0),
        Some(20_100),
        "the final accumulated state"
    );
    assert!(key_seen);
    assert_triangular_prefixes(&moves);
    timing_assert!(
        moves == (1..=200).collect::<Vec<_>>(),
        "the moves did not go out one by one: {} motion packets",
        moves.len()
    );
    assert!(link.frames.lock().unwrap().is_empty());
}
