use std::time::{Duration, Instant};

use coroom_testkit::timing_assert;
use coroom_transport::EndpointOptions;
use coroom_transport::media::{MediaSender, MediaSenderConfig, STALE_QUEUE};
use coroom_transport::proto::control::Feedback;
use coroom_transport::proto::media::Track;

use crate::common::{connected_pair, frame_payload};
use crate::{SIZE, TIMEOUT};

const QUEUE: Duration = Duration::from_millis(400);

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_measured_queue_stops_stalling_the_link_once_nothing_measures_it() {
    let (_host, host_conn, _guest, _guest_conn) =
        connected_pair(EndpointOptions::default(), None).await;
    let sender = MediaSender::new(host_conn, MediaSenderConfig::default());
    for group in 0..2 {
        sender
            .send_frame(Track::Video, group, group == 0, &frame_payload(group, SIZE))
            .await
            .expect("send");
    }
    let sent_us = sender.clock_us(Instant::now()) as i64;
    let report = |highest_group, received_bytes, owd_us: Option<i64>| Feedback {
        highest_group,
        received_bytes,
        lost_objects: 0,
        owd_samples: owd_us
            .map(|owd| (highest_group, (sent_us + owd) as i32))
            .into_iter()
            .collect(),
        ecn_ce: 0,
    };
    sender.on_feedback(&report(0, 1, Some(0)));
    assert!(!sender.stalled(), "an empty path is not stalled");
    sender.on_feedback(&report(1, 2, Some(QUEUE.as_micros() as i64)));
    let measured = Instant::now();
    assert!(sender.stalled(), "a queue over STALE_QUEUE stalls the link");

    let mut received_bytes = 2;
    let cleared = loop {
        received_bytes += 1;
        sender.on_feedback(&report(1, received_bytes, None));
        if !sender.stalled() {
            break measured.elapsed();
        }
        assert!(
            measured.elapsed() < TIMEOUT,
            "the link stays stalled with no delay sample"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    };
    assert!(
        cleared >= QUEUE - STALE_QUEUE - Duration::from_millis(50),
        "cleared after {cleared:?}, before the queue could drain"
    );
    timing_assert!(
        cleared < Duration::from_millis(500),
        "cleared after {cleared:?}"
    );
}
