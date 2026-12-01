#![no_main]

use std::time::{Duration, Instant};

use coroom_fuzz::Bytes;
use coroom_transport::media::{MAX_OPEN_GROUPS, MAX_PENDING_OBJECTS, ReceiverCore};
use coroom_transport::proto::media::Track;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let mut input = Bytes::new(data);
    let mut core = ReceiverCore::new(Duration::from_micros(16_667));
    let mut now = Instant::now();
    while !input.is_empty() {
        let op = input.u8();
        if op.is_multiple_of(4) {
            now += Duration::from_millis(u64::from(input.u8()));
            core.poll(now, Duration::from_millis((u64::from(op) / 4 + 1) * 4));
        } else if op == 0xFF {
            let interval = Duration::from_micros(u64::from(input.u16()) * 10);
            core.set_track_interval(Track::Video, interval);
        } else {
            let datagram = input.chunk();
            core.push(datagram, now, Some(i32::from(op)));
        }
        while core.pop_frame().is_some() {}
        let _ = core.take_messages();
        let _ = core.next_timer();
        assert!(core.pending_objects() <= MAX_PENDING_OBJECTS);
        assert!(core.open_group_count() <= MAX_OPEN_GROUPS * Track::ALL.len());
    }
    let _ = core.feedback();
});
