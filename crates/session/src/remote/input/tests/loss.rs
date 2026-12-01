use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use coroom_input::InputEvent;
use coroom_input::inject::RecordingSink;
use coroom_input::send::{InputLink, InputSender, REPEATS};
use coroom_testkit::timing_assert;
use coroom_transport::crypto::hpke::PairwiseSecret;
use coroom_transport::crypto::input::{InputCipher, Role};
use coroom_transport::proto::input::{InputPacket, InputState, MouseButton, parse_datagram};

use super::{kbm, key, texts, worker};
use crate::GuestId;
use crate::remote::input::Job;

const TAPS: u16 = 300;

#[derive(Default)]
struct LossyLink {
    kept: Mutex<Vec<(Instant, Vec<u8>)>>,
    sent: AtomicU64,
}

impl InputLink for LossyLink {
    fn send_datagram(&self, datagram: Vec<u8>) -> Result<(), String> {
        let n = self.sent.fetch_add(1, Ordering::Relaxed);
        let draw = n.wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(23) % 10;
        if draw != 0 {
            self.kept.lock().unwrap().push((Instant::now(), datagram));
        }
        Ok(())
    }

    fn send_stream(&self, _: Vec<u8>) -> Result<(), String> {
        Ok(())
    }

    fn remote_clock_us(&self, _: Instant) -> Option<u64> {
        None
    }
}

fn dx(event: &InputEvent) -> i32 {
    match event {
        InputEvent::MouseMove { dx, .. } => *dx,
        _ => 0,
    }
}

fn cipher(role: Role) -> InputCipher {
    InputCipher::from_pairwise(&PairwiseSecret::new([7u8; 32]), role).unwrap()
}

#[test]
fn every_edge_arrives_once_and_in_order_with_a_tenth_of_the_datagrams_lost() {
    let link = Arc::new(LossyLink::default());
    let mut sender = InputSender::spawn(
        Arc::clone(&link) as Arc<dyn InputLink>,
        Arc::new(Mutex::new(cipher(Role::Guest))),
    )
    .unwrap();
    let mut pressed_at = Vec::new();
    let mut expected = Vec::new();
    for tap in 0..TAPS {
        let code = 30 + tap % 4;
        pressed_at.push(Instant::now());
        for event in [key(code, true), key(code, false)] {
            sender.send(event);
            expected.push(event);
        }
        sender.send(InputEvent::MouseMove { dx: 1, dy: 0 });
        std::thread::sleep(Duration::from_millis(2));
    }
    let tail = Instant::now() + 2 * REPEATS[REPEATS.len() - 1];
    while Instant::now() < tail {
        sender.send(InputEvent::MouseMove { dx: 1, dy: 0 });
        std::thread::sleep(Duration::from_millis(1));
    }
    sender.stop();
    let sent = link.sent.load(Ordering::Relaxed);
    let kept = std::mem::take(&mut *link.kept.lock().unwrap());
    let lost = sent - kept.len() as u64;
    assert!(lost * 20 >= sent, "only {lost} of {sent} datagrams lost");

    let sink = RecordingSink::new();
    let mut worker = worker(&sink);
    let guest = GuestId(1);
    worker.handle(Job::Permissions {
        guest,
        permissions: kbm(),
    });
    let mut host = cipher(Role::Host);
    let mut out = Vec::new();
    let mut arrived: Vec<Option<Instant>> = vec![None; expected.len()];
    let (mut moved, mut before_first) = (0, None);
    for (at, datagram) in &kept {
        let (_, sealed) = parse_datagram(datagram).unwrap();
        let opened = host.open(sealed, &mut out).unwrap();
        let packet = InputPacket::from_bytes(opened.plaintext).unwrap();
        let edges = packet.events.iter().filter(|event| !event.is_continuous());
        for (index, _) in edges.enumerate() {
            arrived[usize::from(packet.edge_seq) + index].get_or_insert(*at);
        }
        let own: i32 = packet.events.iter().map(dx).sum();
        let before = *before_first.get_or_insert(packet.state.motion.0 - own);
        moved = packet.state.motion.0 - before;
        worker.handle(Job::Packet {
            guest,
            seq: packet.seq,
            received: *at,
            queued_us: packet.queued_us,
            network_us: None,
            events: packet.events,
            edge_seq: packet.edge_seq,
            state: packet.state,
            pads: packet.pads,
        });
    }
    let injected = sink.events_of(guest);
    let edges: Vec<InputEvent> = injected
        .iter()
        .copied()
        .filter(|event| !event.is_continuous())
        .collect();
    assert_eq!(edges, expected, "{lost} of {sent} datagrams lost");
    let motion: i32 = injected.iter().map(dx).sum();
    assert_eq!(motion, moved, "the motion of lost datagrams is recovered");
    assert!(worker.guests[&guest].repaired > 0, "no gap was repaired");
    let worst = arrived
        .iter()
        .zip(pressed_at.iter().flat_map(|at| [at, at]))
        .map(|(arrived, pressed)| arrived.expect("checked above").duration_since(*pressed))
        .max()
        .expect("there are taps");
    timing_assert!(
        worst <= REPEATS[REPEATS.len() - 1] + Duration::from_millis(15),
        "the slowest edge took {worst:?} to get through"
    );
}

#[test]
fn a_tap_inside_lost_datagrams_is_injected_from_its_repeats() {
    let sink = RecordingSink::new();
    let mut worker = worker(&sink);
    let guest = GuestId(1);
    worker.handle(Job::Permissions {
        guest,
        permissions: kbm(),
    });
    let s0 = texts(
        &mut worker,
        guest,
        0,
        &InputState::default(),
        vec![key(30, true)],
        0,
    );
    let click = |pressed| InputEvent::MouseButton {
        button: MouseButton::Left,
        pressed,
    };
    let repeated = vec![
        key(30, false),
        click(true),
        click(false),
        key(48, true),
        InputEvent::MouseMove { dx: 2, dy: 0 },
    ];
    let s3 = texts(&mut worker, guest, 3, &s0, repeated.clone(), 1);
    assert_eq!(
        sink.events_of(guest),
        [vec![key(30, true)], repeated.clone()].concat(),
        "the click of the lost datagrams is not skipped"
    );
    texts(&mut worker, guest, 4, &s3, repeated[..4].to_vec(), 1);
    assert_eq!(sink.events_of(guest).len(), 6, "repeats are applied once");
    assert_eq!(worker.guests[&guest].repaired, 1);
}
