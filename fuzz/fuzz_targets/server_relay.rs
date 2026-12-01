#![no_main]

use std::sync::OnceLock;

use coroom_fuzz::Bytes;
use coroom_server::fuzzing::Harness;
use libfuzzer_sys::fuzz_target;

fn harness() -> &'static Harness {
    static HARNESS: OnceLock<Harness> = OnceLock::new();
    HARNESS.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("coroom-fuzz-relay-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Harness::new(&dir).expect("server harness")
    })
}

fuzz_target!(|data: &[u8]| {
    let harness = harness();
    let mut input = Bytes::new(data);
    while !input.is_empty() {
        let op = input.u8();
        let from = op >> 4;
        match op % 4 {
            0 => harness.relay_bind(from, false),
            1 => harness.relay_bind(from, true),
            _ => {
                let frame = input.chunk();
                let relay = harness.relay_frame(from, frame);
                if frame.first().is_some_and(|first| first & 0x40 != 0) {
                    assert!(!relay, "a QUIC packet is not a relay frame");
                }
            }
        }
        assert!(
            harness.relay_bound() <= 2,
            "only the two room peers get bound"
        );
    }
});
