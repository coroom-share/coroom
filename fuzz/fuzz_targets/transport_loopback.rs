#![no_main]

use coroom_fuzz::Bytes;
use coroom_transport::loopback::{MAX_FRAMES_IN_FLIGHT, Reassembler};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let mut input = Bytes::new(data);
    let mut reassembler = Reassembler::new();
    while !input.is_empty() {
        let _ = reassembler.push(input.chunk());
        assert!(reassembler.in_flight() <= MAX_FRAMES_IN_FLIGHT);
    }
});
