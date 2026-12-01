use std::net::SocketAddr;

use coroom_transport::connect::{candidate_class, order_candidates};
use coroom_transport::{CandidateOutcome, CandidateReport, DirectAttempt};

#[test]
fn candidates_are_ordered_ipv6_public_then_local() {
    let addrs: Vec<SocketAddr> = [
        "192.168.1.10:5000",
        "[fd00::1]:5000",
        "203.0.113.7:6000",
        "[2001:db8::1]:5000",
        "10.0.0.2:5000",
        "203.0.113.7:6000",
        "100.64.3.4:4000",
        "[::ffff:198.51.100.2]:7000",
    ]
    .iter()
    .map(|s| s.parse().expect("address"))
    .collect();
    let ordered: Vec<String> = order_candidates(&addrs)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        ordered,
        [
            "[2001:db8::1]:5000",
            "203.0.113.7:6000",
            "198.51.100.2:7000",
            "100.64.3.4:4000",
            "192.168.1.10:5000",
            "[fd00::1]:5000",
            "10.0.0.2:5000",
        ]
    );
}

#[test]
fn the_relay_reason_explains_what_failed() {
    let addr = |s: &str| s.parse::<SocketAddr>().expect("address");
    let report = |addr: SocketAddr, outcome| CandidateReport {
        addr,
        class: candidate_class(addr),
        outcome,
    };
    let attempt = |candidates| DirectAttempt {
        connection: None,
        candidates,
    };
    assert_eq!(
        attempt(vec![]).relay_reason(),
        "the other end announced no addresses"
    );
    let cgnat = attempt(vec![
        report(addr("203.0.113.7:6000"), CandidateOutcome::NoResponse),
        report(addr("192.168.1.10:5000"), CandidateOutcome::NoResponse),
    ]);
    assert!(
        cgnat.relay_reason().contains("CGNAT"),
        "{}",
        cgnat.relay_reason()
    );
    let local = attempt(vec![report(
        addr("10.0.0.2:5000"),
        CandidateOutcome::NoResponse,
    )]);
    assert!(
        local.relay_reason().contains("local network"),
        "{}",
        local.relay_reason()
    );
    let carrier = attempt(vec![
        report(addr("203.0.113.7:6000"), CandidateOutcome::NoResponse),
        report(addr("100.64.3.4:4000"), CandidateOutcome::NoResponse),
    ]);
    assert!(
        carrier.relay_reason().contains("carrier"),
        "{}",
        carrier.relay_reason()
    );
    assert_eq!(
        carrier.candidates[1].to_string(),
        "100.64.3.4:4000 (carrier IPv4 (CGNAT)): no response"
    );
    let failed = attempt(vec![
        report(
            addr("203.0.113.7:6000"),
            CandidateOutcome::Failed("identity".into()),
        ),
        report(addr("192.168.1.10:5000"), CandidateOutcome::NoResponse),
    ]);
    assert_eq!(failed.relay_reason(), "1 of 2 addresses failed");
    assert_eq!(
        failed.candidates[0].to_string(),
        "203.0.113.7:6000 (public IPv4): failed: identity"
    );
}
