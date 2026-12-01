use std::time::Duration;

use coroom_transport::lossy::{LossyConfig, PROFILES, UdpLossy};
use tokio::net::UdpSocket;
use tokio::time::Instant;

#[test]
fn every_profile_exists_and_matches_netem_sh() {
    for name in PROFILES {
        assert!(LossyConfig::profile(name).is_some(), "{name}");
    }
    assert!(LossyConfig::profile("other").is_none());
    let script = include_str!("../../../tools/netem.sh");
    for name in PROFILES {
        assert!(
            script.contains(&format!("{name})")),
            "tools/netem.sh lacks {name}"
        );
    }
    let bad = LossyConfig::profile("bad").expect("bad");
    assert_eq!(bad.loss, 0.05);
    assert_eq!(bad.delay, Duration::from_millis(60));
    assert_eq!(bad.jitter, Duration::from_millis(20));
    assert_eq!(
        LossyConfig::profile("bottleneck").and_then(|c| c.rate_bps),
        Some(8_000_000)
    );
}

#[tokio::test]
async fn proxy_forwards_both_ways_with_delay_and_loss() {
    let server = UdpSocket::bind("127.0.0.1:0").await.expect("server");
    let target = server.local_addr().expect("address");
    let proxy = UdpLossy::start(
        target,
        LossyConfig {
            loss: 0.5,
            delay: Duration::from_millis(5),
            jitter: Duration::ZERO,
            rate_bps: None,
            queue_limit: Duration::from_millis(100),
            seed: 42,
            outages: None,
        },
    )
    .await
    .expect("proxy");
    let client = UdpSocket::bind("127.0.0.1:0").await.expect("client");
    let start = Instant::now();
    for i in 0..200u8 {
        client.send_to(&[i], proxy.addr()).await.expect("send");
    }
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut received = 0u64;
    let mut buffer = [0u8; 16];
    while proxy.stats().forwarded() + proxy.stats().dropped() < 200
        || received < proxy.stats().forwarded()
    {
        assert!(
            Instant::now() < deadline,
            "after 20 s: {received} received, {} forwarded, {} dropped",
            proxy.stats().forwarded(),
            proxy.stats().dropped()
        );
        if let Ok(result) =
            tokio::time::timeout(Duration::from_millis(20), server.recv_from(&mut buffer)).await
        {
            let (_, from) = result.expect("receive");
            assert_eq!(from, proxy.addr());
            received += 1;
        }
    }
    assert!(start.elapsed() >= Duration::from_millis(5));
    assert_eq!(proxy.stats().forwarded() + proxy.stats().dropped(), 200);
    assert_eq!(received, proxy.stats().forwarded());
    assert!((60..140).contains(&received), "{received}");

    for _ in 0..16 {
        server.send_to(b"ok", proxy.addr()).await.expect("reply");
    }
    let got = tokio::time::timeout(Duration::from_millis(500), client.recv_from(&mut buffer))
        .await
        .map(|result| result.is_ok());
    assert_eq!(got, Ok(true));
}
