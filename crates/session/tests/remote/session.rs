use std::sync::Arc;

use coroom_session::capture::synthetic::SyntheticCapturer;
use coroom_session::codec::{DecoderSet, EncoderSet};
use coroom_session::latency::LatencyLedger;
use coroom_session::loopback::{LoopbackConfig, NullSink};
use coroom_session::remote::{
    MAX_RECONNECT_ATTEMPTS, RECONNECT_BASE_DELAY, RemoteConfig, RemoteSession, SessionEvent,
    UNLIMITED_KBPS, VideoChange, min_kbps, reconnect_delay, start_kbps,
};
use coroom_session::transport::ServerTrust;
use coroom_session::transport::crypto::Identity;
use coroom_session::{GuestId, Permissions, Role, Session, SessionError, SessionState};

#[test]
fn a_video_change_rounds_odd_sizes_down_and_rejects_empty_ones() {
    assert_eq!(VideoChange::default().validate(), Ok(()));
    let ok = VideoChange {
        max_size: Some((1280, 720)),
        fps: Some(120),
        ..VideoChange::default()
    };
    assert_eq!(ok.validate(), Ok(()));
    for (odd, rounded) in [((1281, 720), (1280, 720)), ((1199, 808), (1198, 808))] {
        let change = VideoChange {
            max_size: Some(odd),
            ..VideoChange::default()
        }
        .normalized();
        assert_eq!(change.max_size, Some(rounded));
        assert_eq!(change.validate(), Ok(()));
    }
    for size in [(0, 720), (1280, 0), (1, 1)] {
        let change = VideoChange {
            max_size: Some(size),
            ..VideoChange::default()
        };
        let err = change.validate().expect_err("invalid size");
        assert!(err.contains("2×2"), "{err}");
        assert!(change.normalized().validate().is_err());
    }
    let err = VideoChange {
        max_size: Some((1, 1)),
        ..VideoChange::default()
    }
    .validate()
    .expect_err("1×1");
    assert!(err.contains("1×1"), "{err}");
    let change = VideoChange {
        fps: Some(0),
        ..VideoChange::default()
    };
    assert!(change.validate().is_err());
}

#[test]
fn rate_limits_keep_the_usual_maxima_and_tame_unlimited() {
    assert_eq!((start_kbps(10_000), min_kbps(10_000)), (8_000, 500));
    assert_eq!((start_kbps(80_000), min_kbps(80_000)), (8_000, 500));
    assert_eq!((start_kbps(500), min_kbps(500)), (500, 100));
    assert_eq!(start_kbps(UNLIMITED_KBPS), 8_000);
    assert_eq!(min_kbps(UNLIMITED_KBPS), 500);
}

fn config() -> RemoteConfig {
    let mut config = RemoteConfig::new(
        "https://coroom.example.com",
        "change-me",
        ServerTrust::Fingerprint("00".repeat(32)),
    );
    config.port_mapping = false;
    config
}

fn host(video: LoopbackConfig) -> RemoteSession {
    RemoteSession::host(
        Identity::generate().expect("identity"),
        config(),
        Box::new(SyntheticCapturer::new(160, 90, 30)),
        EncoderSet::openh264(),
        video,
        Arc::new(LatencyLedger::new()),
    )
}

#[test]
fn remote_sessions_are_sessions() {
    fn assert_send<T: Send>() {}
    assert_send::<RemoteSession>();
    let mut guest = RemoteSession::guest(
        Identity::generate().unwrap(),
        config(),
        " abc234 ",
        DecoderSet::openh264(),
        Box::new(NullSink),
        Some(10),
        Arc::new(LatencyLedger::new()),
    );
    assert_eq!(guest.role(), Role::Guest);
    assert_eq!(guest.state(), SessionState::Idle);
    assert_eq!(guest.set_paused(true), Err(SessionError::HostOnly));
    assert_eq!(guest.kick(GuestId(1)), Err(SessionError::HostOnly));
    assert_eq!(
        guest.set_permissions(GuestId(1), Permissions::VIEW_ONLY),
        Err(SessionError::HostOnly)
    );
    assert!(guest.sframe());
    assert_eq!(guest.link(), None, "no link before joining");

    let mut host = host(LoopbackConfig {
        width: 160,
        height: 90,
        fps: 30,
        bitrate_kbps: 300,
        frames: None,
        yuv444: false,
        hdr: false,
    });
    assert_eq!(host.role(), Role::Host);
    assert_eq!(
        host.kick(GuestId(7)),
        Err(SessionError::UnknownGuest(GuestId(7)))
    );
    assert!(host.guests().is_empty());
}

#[test]
fn start_reports_media_errors_and_closes() {
    let mut session = host(LoopbackConfig {
        width: 0,
        ..LoopbackConfig::default()
    });
    assert!(matches!(session.start(), Err(SessionError::Media(_))));
    assert_eq!(session.state(), SessionState::Closed);
    assert!(session.start().is_err(), "a closed session does not resume");
    let events = session.events();
    assert!(
        events
            .try_iter()
            .any(|event| matches!(event, SessionEvent::Ended(Some(SessionError::Media(_))))),
        "the end is reported"
    );
}

#[test]
fn reconnect_waits_grow() {
    let waits: Vec<u128> = (1..=MAX_RECONNECT_ATTEMPTS)
        .map(|attempt| reconnect_delay(attempt).as_millis())
        .collect();
    assert_eq!(waits, [500, 1000, 2000, 4000, 8000]);
    assert_eq!(reconnect_delay(0), RECONNECT_BASE_DELAY);
    assert!(reconnect_delay(u32::MAX) >= reconnect_delay(5));
}

#[test]
fn hosts_cannot_reconnect() {
    let session = host(LoopbackConfig::default());
    assert_eq!(session.reconnect(), Err(SessionError::GuestOnly));
}
