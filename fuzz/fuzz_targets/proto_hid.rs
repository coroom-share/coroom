#![no_main]

use coroom_proto::hid::{self, MAX_DESCRIPTOR, MAX_REPORT_BYTES};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(summary) = hid::parse(data) {
        assert!(data.len() <= MAX_DESCRIPTOR);
        let max = MAX_REPORT_BYTES + 1;
        assert!(summary.max_input <= max);
        assert!(summary.max_output <= max);
        assert!(summary.features.iter().all(|&(_, len)| len <= max));
        if !summary.report_ids {
            assert!(summary.features.len() <= 1);
        }
    }
});
