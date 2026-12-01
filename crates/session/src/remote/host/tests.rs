use std::time::{Duration, Instant};

use coroom_transport::media::MAX_REPAIR_RATIO;
use coroom_transport::proto::media::Track;

use super::gate::{KeyframeDecision, KeyframeGate, MAX_KEYFRAME_SPACING};
use super::relay_video_max_kbps;
use super::sound::track_flows;
use super::stall::{CAPTURE_STALL, CaptureStall};

const RTT: Duration = Duration::from_millis(20);
const INTERVAL: Duration = Duration::from_micros(16_667);

#[test]
fn the_relay_cap_bounds_the_video_with_its_repair() {
    assert_eq!(relay_video_max_kbps(80_000, 0), 80_000);
    let max = relay_video_max_kbps(80_000, 30_000);
    assert!(f64::from(max) * (1.0 + MAX_REPAIR_RATIO) <= 30_000.0);
    assert!(max > 23_000, "leaves no more margin than the FEC's: {max}");
    assert_eq!(relay_video_max_kbps(10_000, 30_000), 10_000);
    assert_eq!(relay_video_max_kbps(10_000, 1), 1);
}

#[test]
fn keyframe_requests_are_coalesced_and_spaced() {
    let gate = KeyframeGate::default();
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    assert_eq!(
        gate.on_request(10, RTT, INTERVAL, at(0)),
        KeyframeDecision::Now
    );
    for group in 11..20 {
        assert_eq!(
            gate.on_request(group, RTT, INTERVAL, at(5)),
            KeyframeDecision::Ignore
        );
    }
    gate.on_sent(20, at(10));
    assert_eq!(
        gate.on_request(18, RTT, INTERVAL, at(30)),
        KeyframeDecision::Ignore
    );
    let decision = gate.on_request(21, RTT, INTERVAL, at(40));
    let KeyframeDecision::Later(wait) = decision else {
        unreachable!("deferred: {decision:?}");
    };
    assert!(
        wait > Duration::ZERO && wait < Duration::from_millis(200),
        "{wait:?}"
    );
    assert_eq!(
        gate.on_request(22, RTT, INTERVAL, at(41)),
        KeyframeDecision::Ignore
    );
    gate.fire_deferred(at(40) + wait);
    let sent = at(40) + wait + Duration::from_millis(5);
    gate.on_sent(30, sent);
    let decision = gate.on_request(31, RTT, INTERVAL, sent + Duration::from_millis(70));
    assert!(
        matches!(decision, KeyframeDecision::Later(_)),
        "{decision:?}"
    );
    gate.fire_deferred(at(400));
    gate.on_sent(40, at(410));
    assert_eq!(
        gate.on_request(41, RTT, INTERVAL, at(2_000)),
        KeyframeDecision::Now
    );
}

#[test]
fn resume_keyframes_are_spaced_like_requests() {
    let gate = KeyframeGate::default();
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    gate.on_sent(100, at(0));
    assert_eq!(
        gate.on_request(90, RTT, INTERVAL, at(500)),
        KeyframeDecision::Ignore
    );
    assert_eq!(
        gate.on_resume(RTT, INTERVAL, at(500)),
        KeyframeDecision::Now
    );
    assert_eq!(
        gate.on_resume(RTT, INTERVAL, at(505)),
        KeyframeDecision::Ignore
    );
    gate.on_sent(130, at(510));
    let decision = gate.on_resume(RTT, INTERVAL, at(520));
    let KeyframeDecision::Later(first) = decision else {
        unreachable!("deferred: {decision:?}");
    };
    assert_eq!(
        gate.on_resume(RTT, INTERVAL, at(521)),
        KeyframeDecision::Ignore
    );
    gate.fire_deferred(at(520) + first);
    let sent = at(520) + first + Duration::from_millis(5);
    gate.on_sent(140, sent);
    let decision = gate.on_resume(RTT, INTERVAL, sent + Duration::from_millis(1));
    let KeyframeDecision::Later(second) = decision else {
        unreachable!("deferred: {decision:?}");
    };
    assert!(second > first, "backoff: {first:?} → {second:?}");
}

#[test]
fn a_stalled_capture_warns_once_per_stall() {
    let start = Instant::now();
    let mut stall = CaptureStall::default();
    assert!(!stall.check(5, true, start));
    assert!(!stall.check(5, true, start + Duration::from_secs(9)));
    assert!(stall.check(5, true, start + CAPTURE_STALL), "warns at 10 s");
    assert!(
        !stall.check(5, true, start + Duration::from_secs(30)),
        "only once"
    );
    assert!(!stall.check(6, true, start + Duration::from_secs(31)));
    assert!(stall.check(6, true, start + Duration::from_secs(41)));
    let mut idle = CaptureStall::default();
    assert!(!idle.check(0, false, start));
    assert!(!idle.check(0, false, start + Duration::from_secs(60)));
}

#[test]
fn game_audio_only_flows_while_sharing() {
    assert!(track_flows(Track::Audio, true));
    assert!(!track_flows(Track::Audio, false));
    assert!(track_flows(Track::Voice, true));
    assert!(track_flows(Track::Voice, false));
}

#[test]
fn a_keyframe_that_never_left_does_not_block_later_requests() {
    let gate = KeyframeGate::default();
    let start = Instant::now();
    assert_eq!(
        gate.on_request(0, RTT, INTERVAL, start),
        KeyframeDecision::Now
    );
    assert_eq!(
        gate.on_request(0, RTT, INTERVAL, start + Duration::from_millis(100)),
        KeyframeDecision::Ignore
    );
    assert_eq!(
        gate.on_request(0, RTT, INTERVAL, start + MAX_KEYFRAME_SPACING),
        KeyframeDecision::Now
    );
}

#[test]
fn independent_losses_get_a_keyframe_at_once_however_close_together() {
    let gate = KeyframeGate::default();
    let start = Instant::now();
    for loss in 0..12u32 {
        let asked = start + Duration::from_millis(300) * loss;
        assert_eq!(
            gate.on_request(loss * 20, RTT, INTERVAL, asked),
            KeyframeDecision::Now,
            "loss {loss}: a keyframe that arrived fixed the previous one"
        );
        gate.on_sent(loss * 20 + 1, asked + Duration::from_millis(20));
    }
}

#[test]
fn a_loss_right_after_each_keyframe_still_backs_off() {
    let gate = KeyframeGate::default();
    let start = Instant::now();
    let mut now = start;
    let mut waits = Vec::new();
    for group in 0..6u32 {
        match gate.on_request(group * 10, RTT, INTERVAL, now) {
            KeyframeDecision::Now => {}
            KeyframeDecision::Later(wait) => {
                waits.push(wait);
                now += wait;
                gate.fire_deferred(now);
            }
            KeyframeDecision::Ignore => unreachable!("nothing pending"),
        }
        now += Duration::from_millis(5);
        gate.on_sent(group * 10 + 1, now);
        now += Duration::from_millis(10);
    }
    assert!(waits.windows(2).all(|pair| pair[1] > pair[0]), "{waits:?}");
    assert!(
        waits
            .last()
            .is_some_and(|wait| *wait > Duration::from_millis(400)),
        "{waits:?}"
    );
}
