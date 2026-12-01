use std::cmp::Ordering;

use coroom_session::transport::TransportError;
use coroom_session::transport::proto::signal::ErrorCode;
use coroom_session::update::{
    ProtocolGap, Version, due, is_protocol_rejection, parse_digest, protocol_gap_with,
};

fn v(text: &str) -> Version {
    Version::parse(text).expect("valid version")
}

#[test]
fn versions_parse_like_semver() {
    assert_eq!(
        v("v1.2.3"),
        Version {
            major: 1,
            minor: 2,
            patch: 3,
            pre: Vec::new()
        }
    );
    assert_eq!(v("1.2.3-rc.1+abc").pre, vec!["rc", "1"]);
    assert_eq!(v("0.1.0").to_string(), "0.1.0");
    assert_eq!(v("2.0.0-beta.2").to_string(), "2.0.0-beta.2");
    for bad in [
        "",
        "1.2",
        "1.2.3.4",
        "01.2.3",
        "1.x.3",
        "1.2.3-",
        "1.2.3-a..b",
        "nightly",
    ] {
        assert!(Version::parse(bad).is_none(), "{bad}");
    }
}

#[test]
fn precedence_follows_the_spec() {
    let chain = [
        "1.0.0-alpha",
        "1.0.0-alpha.1",
        "1.0.0-alpha.beta",
        "1.0.0-beta",
        "1.0.0-beta.2",
        "1.0.0-beta.11",
        "1.0.0-rc.1",
        "1.0.0",
        "1.0.1",
        "1.1.0",
        "2.0.0",
    ];
    for pair in chain.windows(2) {
        assert!(v(pair[0]) < v(pair[1]), "{} < {}", pair[0], pair[1]);
    }
    assert_eq!(v("1.0.0+a").cmp(&v("1.0.0+b")), Ordering::Equal);
}

#[test]
fn digests_are_sha256_hex() {
    assert_eq!(
        parse_digest(&format!("sha256:{}", "0f".repeat(32))),
        Some([0x0f; 32])
    );
    assert_eq!(parse_digest(&format!("sha512:{}", "0f".repeat(32))), None);
    assert_eq!(parse_digest("sha256:abc"), None);
    assert_eq!(parse_digest(&format!("sha256:{}", "zz".repeat(32))), None);
}

#[test]
fn checks_are_due_once_per_interval() {
    let day = 24 * 3600;
    assert!(due(None, 1_000, 24));
    assert!(!due(Some(1_000), 1_000 + day - 1, 24));
    assert!(due(Some(1_000), 1_000 + day, 24));
    assert!(!due(Some(1_000), 1_000 + 2 * day, 168));
    assert!(due(Some(5_000), 1_000, 24), "clock moved backwards");
}

#[test]
fn protocol_gaps_say_who_is_behind() {
    assert_eq!(
        protocol_gap_with(23, 22),
        Some(ProtocolGap::ClientOlder {
            server: 23,
            client: 22
        })
    );
    assert_eq!(
        protocol_gap_with(21, 22),
        Some(ProtocolGap::ServerOlder {
            server: 21,
            client: 22
        })
    );
    assert_eq!(protocol_gap_with(22, 22), None);
    assert_eq!(protocol_gap_with(0, 22), None, "not reported");
    assert!(is_protocol_rejection(&TransportError::Rejected {
        code: ErrorCode::ProtocolVersion,
        message: String::new(),
    }));
    assert!(!is_protocol_rejection(&TransportError::Closed));
}
