use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::Ordering;
use std::task::Poll;
use std::time::Instant;

use coroom_transport::proto::control::ControlMessage;
use coroom_transport::proto::media::Track;
use crossbeam_channel::Receiver;
use tokio::runtime::Handle;
use tracing::debug;

use super::gate::KeyframeGate;
use super::links::Links;
use crate::latency::Stage;
use crate::loopback::{Compressed, PipelineError, recv_or_stop};
use crate::remote::{Core, lock};
use crate::stats::bump;

async fn join_all<F: Future>(futures: Vec<F>) -> Vec<F::Output> {
    let mut futures: Vec<Pin<Box<F>>> = futures.into_iter().map(Box::pin).collect();
    let mut outputs: Vec<Option<F::Output>> = futures.iter().map(|_| None).collect();
    std::future::poll_fn(|cx| {
        let mut pending = false;
        for (future, output) in futures.iter_mut().zip(outputs.iter_mut()) {
            if output.is_none() {
                match future.as_mut().poll(cx) {
                    Poll::Ready(value) => *output = Some(value),
                    Poll::Pending => pending = true,
                }
            }
        }
        if pending {
            Poll::Pending
        } else {
            Poll::Ready(())
        }
    })
    .await;
    outputs.into_iter().flatten().collect()
}

pub(super) fn send_loop(
    core: &Core,
    rx: &Receiver<Compressed>,
    links: &std::sync::Mutex<Links>,
    handle: &Handle,
    frames: Option<u64>,
    gate: &KeyframeGate,
) -> Result<(), PipelineError> {
    let shared = &core.shared;
    let ledger = &core.ledger;
    let mut encryptor = core.ring.encryptor(core.own_leaf.load(Ordering::Acquire));
    let mut sealed: Vec<u8> = Vec::new();
    let mut group: u32 = 0;
    let mut sent = 0u64;
    let mut held_since: Option<Instant> = None;
    while let Some(frame) = recv_or_stop(rx, shared) {
        let targets = {
            let mut links = lock(links);
            if frame.keyframe {
                links.admit_on_keyframe();
            }
            links.targets()
        };
        if targets.is_empty() {
            continue;
        }
        let payload: &[u8] = if core.sframe {
            match encryptor.encrypt_into(Track::Video as u8, &frame.data, &mut sealed) {
                Ok(_) => &sealed,
                Err(err) => {
                    debug!(error = %err, "could not encrypt the frame");
                    ledger.record_drop(Stage::Encrypted);
                    shared.request_keyframe();
                    continue;
                }
            }
        } else {
            &frame.data
        };
        ledger.mark(frame.frame_id, Stage::Encrypted, Instant::now());
        let (targets, stalled): (Vec<_>, Vec<_>) = targets
            .into_iter()
            .partition(|target| !target.sender.stalled());
        if !stalled.is_empty() {
            bump(&shared.counters.stalled_sends);
            shared.request_keyframe();
            if targets.is_empty() {
                if held_since.is_none() {
                    held_since = Some(Instant::now());
                    tracing::warn!(
                        group,
                        links = stalled.len(),
                        queue_ms = stalled[0].sender.send_queue_delay().as_millis() as u64,
                        "video output stopped: every guest link is stalled"
                    );
                }
                ledger.record_drop(Stage::Sent);
                group = group.wrapping_add(1);
                continue;
            }
        }
        if let Some(since) = held_since.take() {
            tracing::info!(
                group,
                held_ms = since.elapsed().as_millis() as u64,
                "video output resumed"
            );
        }
        let sends: Vec<_> = targets
            .iter()
            .map(|target| {
                target
                    .sender
                    .send_frame(Track::Video, group, frame.keyframe, payload)
            })
            .collect();
        let results: Vec<_> = if sends.len() == 1 {
            sends
                .into_iter()
                .map(|send| handle.block_on(send))
                .collect()
        } else {
            handle.block_on(join_all(sends))
        };
        let sent_at = Instant::now();
        ledger.mark(frame.frame_id, Stage::Sent, sent_at);
        bump(&shared.counters.sent);
        if frame.keyframe {
            gate.on_sent(group, sent_at);
            debug!(group, bytes = frame.data.len(), "keyframe sent");
        }
        for err in results.iter().filter_map(|result| result.as_ref().err()) {
            debug!(error = %err, group, "could not send the frame to a guest");
        }
        if let Some(timeline) = ledger.timeline(frame.frame_id)
            && let (Some(captured), Some(encoded), Some(encrypted)) = (
                timeline.at(Stage::Captured),
                timeline.at(Stage::Encoded),
                timeline.at(Stage::Encrypted),
            )
        {
            for target in &targets {
                let sender = &target.sender;
                let timing = ControlMessage::FrameTiming {
                    track: Track::Video,
                    group,
                    captured_us: sender.clock_us(captured),
                    encoded_us: sender.clock_us(encoded),
                    encrypted_us: sender.clock_us(encrypted),
                    sent_us: sender.clock_us(sent_at),
                };
                for control in &target.controls {
                    let _ = control.send(&timing);
                }
            }
        }
        group = group.wrapping_add(1);
        sent += 1;
        if frames.is_some_and(|limit| sent >= limit) {
            shared.finish(None);
            break;
        }
    }
    Ok(())
}
