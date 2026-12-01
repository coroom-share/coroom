use std::time::Duration;

use coroom_testkit::timing_assert;
use coroom_transport::EndpointOptions;
use coroom_transport::lossy::LossyConfig;

use crate::common::transmit;
use crate::{SERIAL, check_payloads, proxied_pair, summary};

const FRAMES: u32 = 300;
const SIZE: usize = 20 * 1024;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn nack_repairs_five_percent_loss_at_a_five_millisecond_rtt() {
    let _serial = SERIAL.lock().await;
    let config = LossyConfig {
        loss: 0.05,
        delay: Duration::from_micros(2_500),
        jitter: Duration::from_micros(500),
        rate_bps: None,
        queue_limit: Duration::from_millis(200),
        seed: 0x5EED_0005,
        outages: None,
    };
    let (proxy, host, host_conn, guest, guest_conn) =
        proxied_pair(EndpointOptions::default(), config).await;
    let run = transmit(host_conn, guest_conn, &host, &guest, FRAMES, |_| SIZE, 60).await;
    summary("5 % / 2.5 ± 0.5 ms", &run);
    eprintln!(
        "proxy: {} forwarded, {} dropped",
        proxy.stats().forwarded(),
        proxy.stats().dropped()
    );
    check_payloads(&run);
    let delivered = run.frames.len() as f64 / f64::from(FRAMES);
    assert!(delivered >= 0.5, "delivered {:.1} %", delivered * 100.0);
    assert!(run.stats.recovered_nack > 0, "{:?}", run.stats);
    assert!(
        run.stats.surplus > run.stats.late,
        "objects of frames already whole are surplus, not late: {:?}",
        run.stats
    );
    timing_assert!(
        run.stats.dropped <= u64::from(FRAMES) / 200,
        "{} of {FRAMES} groups lost with a 5 ms RTT: {:?}",
        run.stats.dropped,
        run.stats
    );
}
