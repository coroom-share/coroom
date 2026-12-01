use std::sync::Arc;
use std::time::{Duration, Instant};

use coroom_transport::PeerConnection;
use coroom_transport::media::{MediaReceiver, MediaReceiverConfig, MediaSender, MediaSenderConfig};
use coroom_transport::proto::control::Role;
use coroom_transport::proto::media::Track;
use coroom_transport::rate::RateConfig;

use super::{Peer, Run, TIMEOUT, frame_payload, hello};

pub async fn transmit(
    host_conn: PeerConnection,
    guest_conn: PeerConnection,
    host: &Peer,
    guest: &Peer,
    frames: u32,
    size: impl Fn(u32) -> usize + Send + 'static,
    fps: u32,
) -> Run {
    transmit_with(
        host_conn,
        guest_conn,
        host,
        guest,
        frames,
        size,
        fps,
        RateConfig::default(),
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn transmit_with(
    host_conn: PeerConnection,
    guest_conn: PeerConnection,
    host: &Peer,
    guest: &Peer,
    frames: u32,
    size: impl Fn(u32) -> usize + Send + 'static,
    fps: u32,
    rate: RateConfig,
) -> Run {
    let interval = Duration::from_secs(1) / fps;
    let accept = {
        let host_conn = host_conn.clone();
        let host_hello = hello(host, Role::Host);
        tokio::spawn(async move { host_conn.accept_control(host_hello).await })
    };
    let guest_control = guest_conn
        .open_control(hello(guest, Role::Guest))
        .await
        .expect("guest control");
    let host_control = accept.await.expect("task").expect("host control");
    assert_eq!(host_control.peer_hello().role, Role::Guest);
    assert_eq!(guest_control.peer_hello().role, Role::Host);

    let sender = Arc::new(MediaSender::new(
        host_conn,
        MediaSenderConfig {
            frame_interval: interval,
            rate,
            pacing: Default::default(),
        },
    ));
    let receiver = Arc::new(MediaReceiver::new(
        guest_conn,
        guest_control.sender.clone(),
        MediaReceiverConfig {
            frame_interval: interval,
        },
    ));

    let (host_tx, mut host_rx, _) = host_control.split();
    let keyframes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let host_task = {
        let sender = Arc::clone(&sender);
        let keyframes = Arc::clone(&keyframes);
        tokio::spawn(async move {
            while let Ok(Some(message)) = host_rx.recv().await {
                if let Some(coroom_transport::proto::control::ControlMessage::KeyframeRequest {
                    ..
                }) = sender.handle_control(message, &host_tx)
                {
                    keyframes.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
            }
        })
    };
    let (_guest_tx, mut guest_rx, _) = guest_control.split();
    let guest_task = {
        let receiver = Arc::clone(&receiver);
        tokio::spawn(async move {
            while let Ok(Some(message)) = guest_rx.recv().await {
                receiver.handle_control(message);
            }
        })
    };

    let start = Instant::now();
    let send_times = Arc::new(std::sync::Mutex::new(vec![start; frames as usize]));
    let sent_all = Arc::new(std::sync::OnceLock::new());
    let send_task = {
        let sender = Arc::clone(&sender);
        let send_times = Arc::clone(&send_times);
        let sent_all = Arc::clone(&sent_all);
        tokio::spawn(async move {
            let t0 = tokio::time::Instant::now();
            for group in 0..frames {
                tokio::time::sleep_until(t0 + interval * group).await;
                if let Ok(mut times) = send_times.lock() {
                    times[group as usize] = Instant::now();
                }
                let payload = frame_payload(group, size(group));
                sender
                    .send_frame(Track::Video, group, group == 0, &payload)
                    .await
                    .expect("send");
            }
            let _ = sent_all.set(Instant::now());
        })
    };

    let mut received = Vec::new();
    let mut last = Instant::now();
    let mut max_gap = Duration::ZERO;
    let paced_end = start + interval * frames;
    let give_up = paced_end + TIMEOUT;
    let tail = Duration::from_secs(2);
    loop {
        let deadline = match sent_all.get() {
            Some(&sent) => sent.max(paced_end) + tail,
            None => (paced_end + tail).max(Instant::now() + Duration::from_millis(200)),
        }
        .min(give_up);
        let frame = match tokio::time::timeout_at(deadline.into(), receiver.recv_frame()).await {
            Ok(Ok(frame)) => frame,
            Ok(Err(_)) => break,
            Err(_) if sent_all.get().is_none() && Instant::now() < give_up => continue,
            Err(_) => break,
        };
        let now = Instant::now();
        if !received.is_empty() {
            max_gap = max_gap.max(now - last);
        }
        last = now;
        let sent = send_times
            .lock()
            .map(|times| times[frame.group as usize])
            .unwrap_or(start);
        let group = frame.group;
        received.push((frame, now - sent));
        if group + 1 == frames {
            break;
        }
    }
    send_task.await.expect("sending complete");
    host_task.abort();
    guest_task.abort();
    Run {
        frames: received,
        max_gap,
        stats: receiver.stats(),
        keyframe_requests: keyframes.load(std::sync::atomic::Ordering::Relaxed),
    }
}
