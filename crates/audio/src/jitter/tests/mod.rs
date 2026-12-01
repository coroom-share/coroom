use super::*;

mod delay;
mod packets;
mod redundant;
mod stall;
mod steady;

const MS: Duration = Duration::from_millis(1);

fn packet(seq: u32) -> [u8; 4] {
    seq.to_be_bytes()
}

fn run(frames: u32, delay: impl Fn(u32) -> Option<Duration>) -> (Vec<String>, JitterStats) {
    let mut buffer = JitterBuffer::new();
    let base = Instant::now();
    let mut arrivals: Vec<(Instant, u32)> = (0..frames)
        .filter_map(|seq| delay(seq).map(|d| (base + FRAME_DURATION * seq + d, seq)))
        .collect();
    arrivals.sort();
    let mut out = Vec::new();
    let mut arrivals = arrivals.into_iter().peekable();
    let last = frames - 1;
    for tick in 0..frames + 20 {
        if out
            .last()
            .is_some_and(|s: &String| *s == format!("F{last}") || *s == format!("L{last}"))
        {
            break;
        }
        let now = base + FRAME_DURATION * tick + Duration::from_micros(500);
        while let Some((at, seq)) = arrivals.peek().copied() {
            if at > now {
                break;
            }
            arrivals.next();
            let capture = (seq * 10_000).wrapping_add(7);
            buffer.push(seq, capture, 0, &packet(seq), at);
        }
        out.push(match buffer.pop(now) {
            Pop::Frame(frame) => {
                assert_eq!(frame.data, packet(frame.seq));
                format!("F{}", frame.seq)
            }
            Pop::Plc(lost) if lost.stretch => "S".to_owned(),
            Pop::Plc(lost) => format!("L{}", lost.seq),
            Pop::Wait => "W".to_owned(),
        });
    }
    (out, buffer.stats())
}

fn hold(delay: Duration, wobble: impl Fn(u32) -> Duration, extra: i32) -> (f64, JitterStats) {
    let mut buffer = JitterBuffer::new();
    let base = Instant::now();
    let mut held = Vec::new();
    let mut seq = 0;
    for tick in 0..600u32 {
        let now = base + FRAME_DURATION * tick + 5 * MS;
        loop {
            let at = base + FRAME_DURATION * seq + delay + wobble(seq);
            if at > now {
                break;
            }
            buffer.push(seq, seq * 10_000, 0, &packet(seq), at);
            seq += 1;
        }
        if tick >= 50 && tick % 10 == 0 {
            let (min, _) = buffer.extra_delay_range_ms();
            buffer.set_extra_delay(extra.max(min));
        }
        if let Pop::Frame(frame) = buffer.pop(now)
            && tick >= 450
        {
            held.push((now - (base + FRAME_DURATION * frame.seq)).as_secs_f64() * 1000.0);
        }
    }
    (held.iter().sum::<f64>() / held.len() as f64, buffer.stats())
}
