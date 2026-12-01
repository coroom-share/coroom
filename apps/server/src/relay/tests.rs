use std::net::SocketAddr;
use std::time::{Duration, Instant};

use coroom_transport::proto::control::Role;
use coroom_transport::proto::relay::TOKEN_ID_LEN;

use super::bucket::Bucket;
use super::{Grant, Relay};

#[test]
fn the_bucket_drops_over_the_limit_with_headroom() {
    let start = Instant::now();
    let mut bucket = Bucket::new(1_000);
    assert!(bucket.allow(90_000, start));
    assert!(!bucket.allow(10_000, start));
    assert!(bucket.allow(10_000, start + Duration::from_millis(100)));
}

#[test]
fn a_keyframe_burst_passes_a_stream_within_the_limit() {
    let start = Instant::now();
    for (limit_kbps, stream_kbps, keyframe) in [(30_000, 25_000, 600_000), (8_000, 7_000, 300_000)]
    {
        let mut bucket = Bucket::new(limit_kbps);
        let datagram = 1_200;
        let per_ms = f64::from(stream_kbps) * 125.0 / 1000.0;
        let mut sent = 0.0;
        for ms in 0..2_000u64 {
            let now = start + Duration::from_millis(ms);
            sent += per_ms;
            while sent >= datagram as f64 {
                sent -= datagram as f64;
                assert!(
                    bucket.allow(datagram, now),
                    "{limit_kbps}: steady at {ms} ms"
                );
            }
        }
        let burst_at = start + Duration::from_millis(2_000);
        for _ in 0..keyframe / datagram {
            assert!(
                bucket.allow(datagram, burst_at),
                "{limit_kbps}: a {keyframe} B keyframe is policed"
            );
        }
    }
}

#[test]
fn tokens_are_unique_and_revocable() {
    let relay = Relay::new();
    let grant = Grant {
        room: 1,
        peer: 2,
        role: Role::Guest,
        identity_pk: [9; 32],
        host_user: Some(1),
    };
    let a = relay.grant(grant).expect("token");
    let b = relay.grant(grant).expect("token");
    assert_ne!(a, b);
    relay.revoke_peer(1, 2);
    assert!(relay.inner.lock().expect("state").grants.is_empty());
}

#[test]
fn cookies_are_bound_to_the_address_and_expire() {
    let relay = Relay::new();
    let id = [3; TOKEN_ID_LEN];
    let a: SocketAddr = "192.0.2.1:5000".parse().expect("address");
    let b: SocketAddr = "192.0.2.1:5001".parse().expect("address");
    assert_eq!(relay.cookie(a, &id, 4), relay.cookie(a, &id, 4));
    assert_ne!(relay.cookie(a, &id, 4), relay.cookie(b, &id, 4));
    assert_ne!(relay.cookie(a, &id, 4), relay.cookie(a, &id, 6));
    assert_ne!(
        relay.cookie(a, &id, 4),
        Relay::new().cookie(a, &id, 4),
        "a different key on every start"
    );
}
