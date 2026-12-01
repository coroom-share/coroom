use std::net::IpAddr;

use super::candidates::{is_link_local, is_private};

#[test]
fn link_local_and_private_ranges_are_detected() {
    let ip = |s: &str| s.parse::<IpAddr>().expect("ip");
    assert!(is_link_local(ip("169.254.1.1")));
    assert!(is_link_local(ip("fe80::1")));
    assert!(!is_link_local(ip("2001:db8::1")));
    assert!(is_private(ip("100.64.0.1")));
    assert!(is_private(ip("fd12::1")));
    assert!(!is_private(ip("198.51.100.1")));
}
