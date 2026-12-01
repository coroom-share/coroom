use coroom_testkit::timing_assert;
use coroom_transport::EndpointOptions;
use coroom_transport::media::{MediaSender, MediaSenderConfig};
use coroom_transport::proto::control::Feedback;
use coroom_transport::proto::media::Track;

use crate::common::{connected_pair, frame_payload, transmit};
use crate::{SERIAL, SIZE};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tiny_and_huge_frames_round_trip() {
    let _serial = SERIAL.lock().await;
    let (host, host_conn, guest, guest_conn) =
        connected_pair(EndpointOptions::default(), None).await;
    let sizes = [1, 2, 1180, 1181, 200_000, 4];
    let run = transmit(
        host_conn,
        guest_conn,
        &host,
        &guest,
        sizes.len() as u32,
        move |group| sizes[group as usize],
        10,
    )
    .await;
    assert!(
        run.frames.iter().any(|(frame, _)| frame.group == 4),
        "the 200 KB frame did not arrive"
    );
    assert!(
        run.frames.len() >= sizes.len() - 1,
        "{} of {} frames",
        run.frames.len(),
        sizes.len()
    );
    timing_assert!(
        run.frames.len() == sizes.len(),
        "{} of {} frames",
        run.frames.len(),
        sizes.len()
    );
    for (frame, _) in &run.frames {
        assert_eq!(
            frame.payload,
            frame_payload(frame.group, sizes[frame.group as usize])
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_shared_sender_follows_the_slowest_receiver() {
    let (_host, host_conn, _guest, _guest_conn) =
        connected_pair(EndpointOptions::default(), None).await;
    let sender = MediaSender::new(host_conn, MediaSenderConfig::default());
    let start = sender.target_kbps();
    for group in 0..10 {
        sender
            .send_frame(Track::Video, group, group == 0, &frame_payload(group, SIZE))
            .await
            .expect("send");
    }
    let report = |lost_objects| Feedback {
        highest_group: 9,
        received_bytes: 0,
        lost_objects,
        owd_samples: Vec::new(),
        ecn_ce: 0,
    };
    sender.on_feedback_from(1, &report(40));
    let target = sender.on_feedback_from(2, &report(0));
    let (slow, fast) = (
        sender.source_target_kbps(1).expect("guest 1"),
        sender.source_target_kbps(2).expect("guest 2"),
    );
    assert!(slow < start && start <= fast, "{slow} < {start} <= {fast}");
    assert_eq!(target, slow);
    assert_eq!(sender.target_kbps(), slow);
    assert!(sender.repair_ratio() > 0.0, "FEC follows the lossy guest");

    sender.forget_source(1);
    assert_eq!(sender.source_target_kbps(1), None);
    assert_eq!(sender.target_kbps(), fast);
}
