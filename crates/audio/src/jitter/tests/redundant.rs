use super::*;

fn lossy(redundant: bool) -> JitterStats {
    let mut buffer = JitterBuffer::new();
    let base = Instant::now();
    let lost = |seq: u32| seq > 20 && seq.is_multiple_of(19);
    let wobble = |seq: u32| MS * ((seq * 7) % 5);
    let mut seq = 0;
    for tick in 0..1000u32 {
        let now = base + FRAME_DURATION * tick + 5 * MS;
        loop {
            let at = base + FRAME_DURATION * seq + 3 * MS + wobble(seq);
            if at > now {
                break;
            }
            if !lost(seq) {
                buffer.push(seq, seq * 10_000, 0, &packet(seq), at);
                if redundant && seq > 0 {
                    let previous = seq - 1;
                    buffer.push_redundant(
                        previous,
                        previous * 10_000,
                        0,
                        1,
                        &packet(previous),
                        at - FRAME_DURATION,
                    );
                }
            }
            seq += 1;
        }
        if let Pop::Frame(frame) = buffer.pop(now) {
            assert_eq!(frame.data, packet(frame.seq));
        }
    }
    buffer.stats()
}

#[test]
fn a_redundant_copy_plays_instead_of_concealing_the_lost_packet() {
    let plain = lossy(false);
    let protected = lossy(true);
    let losses = (21..1000u32).filter(|seq| seq.is_multiple_of(19)).count() as u64;
    assert!(plain.concealed >= losses - 2, "{plain:?}");
    assert_eq!(plain.recovered_redundant, 0);
    assert!(
        protected.recovered_redundant >= losses - 2,
        "{losses} lost: {protected:?}"
    );
    assert!(protected.concealed <= 2, "{protected:?}");
    assert_eq!(protected.duplicates, plain.duplicates);
    assert_eq!(
        protected.jitter_p95_ms, plain.jitter_p95_ms,
        "copies do not count as arrivals"
    );
    assert_eq!(
        protected.target_ms,
        plain.target_ms + 10.0,
        "one more packet of lead to wait for the copy"
    );
}

#[test]
fn a_redundant_copy_never_replaces_or_precedes_a_packet() {
    let mut buffer = JitterBuffer::new();
    let at = Instant::now();
    assert!(!buffer.push_redundant(0, 0, 0, 1, &packet(9), at));
    assert!(buffer.push(1, 10_000, 0, &packet(1), at));
    assert!(!buffer.push_redundant(1, 10_000, 0, 1, &packet(9), at));
    assert!(!buffer.push_redundant(2, 20_000, 0, 1, &packet(9), at));
    assert!(!buffer.push_redundant(0, 0, 0, 1, &[], at));
    assert_eq!(buffer.stats().received, 1);
}

#[test]
fn the_extra_lead_lasts_while_copies_keep_coming() {
    let mut buffer = JitterBuffer::new();
    let at = Instant::now();
    let plain = buffer.target();
    buffer.push(0, 0, 0, &packet(0), at);
    buffer.push(1, 10_000, 0, &packet(1), at);
    buffer.push_redundant(0, 0, 0, 1, &packet(0), at);
    assert_eq!(buffer.target(), plain + FRAME_DURATION);
    for seq in 2..=REDUNDANCY_HOLD + 1 {
        buffer.take(seq - 2);
        buffer.next = Some(seq - 1);
        buffer.push(seq, seq * 10_000, 0, &packet(seq), at);
    }
    assert_eq!(buffer.target(), plain + FRAME_DURATION);
    buffer.take(REDUNDANCY_HOLD);
    buffer.next = Some(REDUNDANCY_HOLD + 1);
    buffer.push(REDUNDANCY_HOLD + 2, 0, 0, &packet(1), at);
    assert_eq!(
        buffer.target(),
        plain,
        "no copy for {REDUNDANCY_HOLD} packets"
    );
}
