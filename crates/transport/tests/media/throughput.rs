use std::time::Duration;

use coroom_testkit::timing_assert;
use coroom_transport::EndpointOptions;
use coroom_transport::lossy::LossyConfig;
use coroom_transport::rate::RateConfig;

use crate::common::{frame_payload, percentile, transmit_with};
use crate::{SERIAL, proxied_pair};

const KBPS: u32 = 80_000;
const FPS: u32 = 60;
const SECONDS: u32 = 1;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn eighty_megabits_flow_at_lan_and_internet_rtt() {
    let _serial = SERIAL.lock().await;
    let size = (KBPS as usize * 1000 / 8) / FPS as usize;
    for one_way in [Duration::from_micros(500), Duration::from_millis(15)] {
        let options = EndpointOptions {
            initial_target_kbps: KBPS,
            ..EndpointOptions::default()
        };
        let link = LossyConfig {
            loss: 0.0,
            delay: one_way,
            jitter: Duration::ZERO,
            rate_bps: None,
            queue_limit: Duration::from_millis(200),
            seed: 1,
            outages: None,
        };
        let (_proxy, host, host_conn, guest, guest_conn) = proxied_pair(options, link).await;
        let started = std::time::Instant::now();
        let rate = RateConfig {
            min_kbps: KBPS,
            max_kbps: KBPS,
            start_kbps: KBPS,
        };
        let frames = FPS * SECONDS;
        let run = transmit_with(
            host_conn,
            guest_conn,
            &host,
            &guest,
            frames,
            move |_| size,
            FPS,
            rate,
        )
        .await;
        let elapsed = started.elapsed();
        let bytes: usize = run
            .frames
            .iter()
            .map(|(frame, _)| frame.payload.len())
            .sum();
        let mbps = bytes as f64 * 8.0 / elapsed.as_secs_f64() / 1e6;
        let latencies: Vec<Duration> = run.frames.iter().map(|(_, latency)| *latency).collect();
        let rtt = one_way * 2;
        eprintln!(
            "RTT ~{rtt:?}: {} of {frames} frames, {mbps:.1} Mbit/s in {elapsed:?}, latency p50 {:?} \
             p95 {:?}, dropped {}",
            run.frames.len(),
            percentile(&latencies, 0.5),
            percentile(&latencies, 0.95),
            run.stats.dropped,
        );
        assert!(!run.frames.is_empty(), "no frame arrived with RTT ~{rtt:?}");
        for (frame, _) in &run.frames {
            assert_eq!(
                frame.payload,
                frame_payload(frame.group, size),
                "group {}",
                frame.group
            );
        }
        let delivered = run.frames.len() as f64 / f64::from(frames);
        timing_assert!(
            delivered >= 0.97,
            "delivered {:.1} % with RTT ~{rtt:?}",
            delivered * 100.0
        );
        timing_assert!(mbps >= 70.0, "{mbps:.1} Mbit/s with RTT ~{rtt:?}");
        let p95 = percentile(&latencies, 0.95);
        timing_assert!(
            p95 < Duration::from_millis(60) + one_way * 4,
            "the queue grows: latency p95 {p95:?} with RTT ~{rtt:?}"
        );
    }
}
