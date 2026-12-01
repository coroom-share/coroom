use std::time::Duration;

use coroom_transport::EndpointOptions;
use coroom_transport::media::{
    DEFAULT_SOURCE, MediaSender, MediaSenderConfig, PROBE_MAX_PACE_KBPS, PROBE_PACKETS,
    ProbeOutcome, probe_pace_kbps,
};
use coroom_transport::rate::RateConfig;

use crate::common::connected_pair;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_pacing_follows_the_probe_above_the_bitrate_cap() {
    let (_host, host_conn, _guest, _guest_conn) =
        connected_pair(EndpointOptions::default(), None).await;
    let sender = MediaSender::new(
        host_conn,
        MediaSenderConfig {
            frame_interval: Duration::from_micros(16_667),
            rate: RateConfig {
                min_kbps: 1_000,
                max_kbps: 10_000,
                start_kbps: 8_000,
            },
            pacing: Default::default(),
        },
    );
    assert_eq!(sender.pacing_plan(), (10_000, false));

    let pace = probe_pace_kbps(10_000);
    assert_eq!(pace, PROBE_MAX_PACE_KBPS);
    let train = sender.send_probe(pace).await.expect("probe train");
    let outcome = ProbeOutcome {
        train,
        sent: PROBE_PACKETS,
        received: PROBE_PACKETS,
        bytes: 76_800,
        span: Duration::from_micros(6_048),
    };
    assert_eq!(outcome.kbps(), Some(100_000));
    assert_eq!(
        sender.on_probe_result(DEFAULT_SOURCE, outcome),
        Some(100_000)
    );
    assert_eq!(sender.target_kbps(), 10_000, "the target honours the cap");
    assert_eq!(
        sender.pacing_plan(),
        (70_000, true),
        "the pacing follows the measurement"
    );

    sender.set_max_kbps(4_000);
    assert_eq!(sender.target_kbps(), 4_000);
    assert_eq!(sender.pacing_plan(), (70_000, true));
    sender.set_max_kbps(20_000);
    assert_eq!(
        sender.target_kbps(),
        4_000,
        "raising the cap does not raise the target at once"
    );
    assert_eq!(sender.pacing_plan(), (70_000, true));
}
