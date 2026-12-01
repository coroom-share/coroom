use std::time::Duration;

use coroom_session::Session;
use coroom_session::latency::{AudioTrack, AudioTrackSummary};
use coroom_testkit::timing_assert;

use crate::common::TestServer;
use crate::peers::{allow_voice, guest, host};
use crate::support::*;

fn print_spans(title: &str, track: &AudioTrackSummary) {
    println!("{title}:");
    for span in &track.spans {
        println!(
            "  {:<26} p50 {:>6.2} ms, p95 {:>6.2} ms",
            format!("{} -> {}", span.from.label(), span.to.label()),
            span.p50_us as f64 / 1000.0,
            span.p95_us as f64 / 1000.0
        );
    }
}

#[test]
fn d_mouth_to_ear_stays_under_80_ms() {
    let _serial = serial();
    let server = TestServer::start();
    let mut host = host(server.config(), false, None, true);
    let code = room_code(&host.session);
    let mut guest = guest(server.config(), &code, None, Some(GUEST_VOICE_HZ));
    allow_voice(&mut host.session, 1, true);
    poll_until(
        "300 voice frames at the host",
        WAIT,
        Duration::from_millis(250),
        || {
            host.session
                .summary()
                .audio
                .as_ref()
                .and_then(|audio| audio.track(AudioTrack::Voice))
                .is_some_and(|voice| voice.total.samples > 300)
        },
    );
    let host_summary = host.session.summary();
    let guest_summary = guest.session.summary();
    let heard = audio(&host_summary);
    let voice = heard.track(AudioTrack::Voice).expect("voice at the host");
    let sent = audio(&guest_summary);
    let sender = sent.track(AudioTrack::Voice).expect("voice at the guest");
    print_spans("Sender breakdown (guest)", sender);
    print_spans("Receiver breakdown (host)", voice);
    let (p50, p95) = (
        voice.total.p50_us as f64 / 1000.0,
        voice.total.p95_us as f64 / 1000.0,
    );
    println!(
        "mouth to ear: p50 {p50:.1} ms, p95 {p95:.1} ms ({} frames)",
        voice.total.samples
    );
    assert!(voice.total.samples > 300, "{voice:?}");
    timing_assert!(p95 < 80.0, "mouth to ear p95 {p95:.1} ms");
    guest.session.close();
    host.session.close();
    drop(server);
}
